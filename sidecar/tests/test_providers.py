import asyncio
import json
from typing import Any

import pytest
from pydantic import BaseModel

from mini_me_sidecar.adapters.providers import provider_error, structured_arguments
from mini_me_sidecar.context import CallContext, Model, Requests

MODEL = Model(provider="openrouter", model="some/model")

CALL_ID = "0199d0a0-0000-7000-8000-000000000311"

NO_FORCED_TOOL_TEXT = "tool_choice is not supported by this model, key sk-secret123"


class StatusError(Exception):
    def __init__(self, status_code: int, text: str):
        super().__init__(text)
        self.status_code = status_code


@pytest.mark.parametrize(
    "text",
    [
        "No endpoints found that support tool use, key sk-secret123",
        "maximum context length exceeded for key sk-secret123",
        "Incorrect API key provided: sk-secret123",
        "boom sk-secret123",
    ],
)
def test_no_message_carries_provider_text(text):
    assert "sk-secret123" not in str(provider_error(StatusError(400, text), MODEL))


class Answer(BaseModel):
    ok: bool


class Reply:
    """The least of an AI message that `structured_arguments` reads."""

    def __init__(self) -> None:
        self.tool_calls = [{"name": "Answer", "args": {"ok": True}}]
        self.usage_metadata = {"input_tokens": 5, "output_tokens": 2}


class Forced:
    def __init__(self, error: Exception | None) -> None:
        self._error = error

    async def ainvoke(self, turns: list[Any]) -> Any:
        if self._error is not None:
            raise self._error
        return {"raw": Reply(), "parsed": None, "parsing_error": None}


class Offered:
    async def ainvoke(self, turns: list[Any]) -> Any:
        return Reply()


class Chat:
    """A chat model whose forced tool choice fails with `forced_error`, if it is given one."""

    def __init__(self, forced_error: Exception | None = None) -> None:
        self._forced_error = forced_error

    def with_structured_output(self, schema: Any, *, method: str, include_raw: bool) -> Forced:
        return Forced(self._forced_error)

    def bind_tools(self, schemas: list[Any], *, tool_choice: str) -> Offered:
        return Offered()


def asking(link: Any, chat: Chat) -> Any:
    ctx = CallContext(link, Requests(link), CALL_ID, {"context": {"metrics": True}}, "run-1")
    return asyncio.run(structured_arguments(chat, Answer, [], ctx=ctx, model=MODEL))


def test_a_structured_call_the_model_takes_is_one_invocation(link) -> None:
    assert asking(link, Chat()) == {"ok": True}

    assert [f["type"] for f in link.sent] == ["model_call.started", "model_call.finished"]
    assert link.sent[1]["status"] == "success"
    assert link.sent[1]["ttft_ms"] is None


def test_falling_back_to_an_offered_tool_is_a_second_invocation(link) -> None:
    assert asking(link, Chat(StatusError(400, NO_FORCED_TOOL_TEXT))) == {"ok": True}

    started = [f for f in link.sent if f["type"] == "model_call.started"]
    finished = [f for f in link.sent if f["type"] == "model_call.finished"]
    assert len({f["id"] for f in started}) == 2
    assert {f["call_id"] for f in started} == {CALL_ID}
    assert [f["status"] for f in finished] == ["failed", "success"]
    assert finished[0]["error_code"] == "tools_unsupported"
    assert "sk-secret123" not in json.dumps(link.sent)
