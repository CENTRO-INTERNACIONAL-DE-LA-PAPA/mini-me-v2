"""Records a run's model and tool calls as `run.debug` entries.
A callback that `chat_model()` attaches catches every model call; tools call `record_tool`."""

import json
import sys
import time
import uuid
from collections.abc import Callable, Iterator
from contextlib import contextmanager
from contextvars import ContextVar
from typing import Any

from langchain_core.callbacks import BaseCallbackHandler
from langchain_core.messages import AIMessage, BaseMessage, ToolMessage
from langchain_core.outputs import LLMResult

from mini_me_sidecar.context import Model

ROLES = {"system": "system", "human": "user", "ai": "assistant", "tool": "tool"}


class Recorder:
    """Sends the model and tool calls of one Trait call or decision as entries."""

    def __init__(
        self, send: Callable[[dict[str, Any]], None], step: str, trait: str | None
    ) -> None:
        self.step = step
        self.trait = trait
        self._send = send
        # The previous model call's ID and whole input, which a call continuing it starts with.
        self._previous: tuple[str, list[dict[str, Any]]] | None = None
        # The ID of the latest model call, which asked for the tool calls that follow it.
        self._last_call: str | None = None

    def model_call(
        self,
        messages: list[BaseMessage],
        model: Model,
        duration_ms: int,
        answer: BaseMessage | None,
    ) -> None:
        call_id = str(uuid.uuid4())
        self._last_call = call_id
        read = [_serialised(m) for m in messages]
        continues, new = None, read
        if self._previous is not None:
            previous_id, previous = self._previous
            if read[: len(previous)] == previous:
                continues, new = previous_id, read[len(previous) :]
        self._previous = (call_id, read)
        usage = getattr(answer, "usage_metadata", None) or {}
        self._send(
            {
                "type": "model_call",
                "id": call_id,
                "step": self.step,
                "trait": self.trait,
                "continues": continues,
                "messages": new,
                "provider": model.provider,
                "model": model.model,
                "duration_ms": duration_ms,
                "tokens_in": usage.get("input_tokens"),
                "tokens_out": usage.get("output_tokens"),
            }
        )

    def tool_call(self, name: str, args: Any, result: str) -> None:
        self._send(
            {
                "type": "tool_call",
                "call": self._last_call,
                "name": name,
                "args": _json(args),
                "result": result,
            }
        )


_recorder: ContextVar[Recorder | None] = ContextVar("debug_recorder", default=None)


@contextmanager
def recording(
    send: Callable[[dict[str, Any]], None], step: str, trait: str | None
) -> Iterator[None]:
    """Records the model calls made inside the block. Each asyncio task has its own copy of the
    recorder, so parallel Steps record apart."""
    token = _recorder.set(Recorder(send, step, trait))
    try:
        yield
    finally:
        _recorder.reset(token)


def callbacks(model: Model) -> list[BaseCallbackHandler]:
    """Handlers for a chat model built now: a recorder inside `recording`, none outside."""
    recorder = _recorder.get()
    return [] if recorder is None else [_Handler(recorder, model)]


def record_tool(name: str, args: Any, result: str) -> None:
    """Records a tool call and the `result` its model was given, inside `recording`."""
    if (recorder := _recorder.get()) is not None:
        recorder.tool_call(name, args, result)


class _Handler(BaseCallbackHandler):
    # Called in the event loop's own thread, in order, rather than in a thread pool.
    run_inline = True

    def __init__(self, recorder: Recorder, model: Model) -> None:
        self._recorder = recorder
        self._model = model
        # LangChain's run ID of each call under way → its input and start time.
        self._started: dict[uuid.UUID, tuple[list[BaseMessage], float]] = {}

    def on_chat_model_start(
        self,
        serialized: dict[str, Any],
        messages: list[list[BaseMessage]],
        *,
        run_id: uuid.UUID,
        **kwargs: Any,
    ) -> None:
        self._started[run_id] = (messages[0] if messages else [], time.monotonic())

    def on_llm_end(self, response: LLMResult, *, run_id: uuid.UUID, **kwargs: Any) -> None:
        started = self._started.pop(run_id, None)
        if started is None:
            return
        messages, began = started
        try:
            generation = response.generations[0][0] if response.generations else None
            answer = getattr(generation, "message", None)
            duration_ms = round((time.monotonic() - began) * 1000)
            self._recorder.model_call(messages, self._model, duration_ms, answer)
        except Exception as error:
            # A recording fault must never fail the model call it records.
            print(f"[debug] could not record a model call: {error!r}", file=sys.stderr, flush=True)

    def on_llm_error(self, error: BaseException, *, run_id: uuid.UUID, **kwargs: Any) -> None:
        self._started.pop(run_id, None)


def _serialised(message: BaseMessage) -> dict[str, Any]:
    """`{ role, content }`, plus an AI message's `tool_calls` or a tool result's `tool_call_id`."""
    entry: dict[str, Any] = {
        "role": ROLES.get(message.type, message.type),
        "content": _json(message.content),
    }
    if isinstance(message, AIMessage) and message.tool_calls:
        entry["tool_calls"] = _json(message.tool_calls)
    if isinstance(message, ToolMessage):
        entry["tool_call_id"] = message.tool_call_id
    return entry


def _json(value: Any) -> Any:
    """`value` as plain JSON, with anything else written as text."""
    return json.loads(json.dumps(value, ensure_ascii=False, default=str))
