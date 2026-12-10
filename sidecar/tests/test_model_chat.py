import asyncio
from typing import Any

from mini_me_sidecar.adapters import model_chat
from mini_me_sidecar.context import CallContext, Model, Requests, Secret

MODEL = Model(provider="anthropic", model="claude-sonnet-5-5")

CALL_ID = "0199d0a0-0000-7000-8000-000000000311"

TOOL_CALL = {"name": "read_file", "args": {}, "id": "tc-1"}


class Chunk:
    """The least of a LangChain chunk that `providers.stream()` and `model_chat` read."""

    def __init__(self, text: str = "", tool_calls: list[dict[str, Any]] | None = None) -> None:
        self.text = text
        self.tool_calls = tool_calls or []
        self.tool_call_chunks = self.tool_calls
        self.invalid_tool_calls: list[dict[str, Any]] = []
        self.response_metadata = {"stop_reason": "end_turn"}
        self.usage_metadata = {"input_tokens": 10, "output_tokens": 3}

    def __add__(self, other: "Chunk") -> "Chunk":
        return Chunk(self.text + other.text, self.tool_calls + other.tool_calls)


class Rounds:
    """A chat model answering each `astream` with the next prepared round of chunks."""

    def __init__(self, rounds: list[list[Chunk]]) -> None:
        self._rounds = list(rounds)
        self.asked: list[list[Any]] = []

    async def astream(self, messages: list[Any]) -> Any:
        self.asked.append(list(messages))
        for chunk in self._rounds.pop(0):
            yield chunk


class ReadFile:
    name = "read_file"

    async def call(self, ctx: CallContext, args: dict[str, Any]) -> Any:
        return {"text": "ok"}


def talking(link: Any, chat: Rounds) -> None:
    """Runs `chat`'s prepared rounds as one Trait call reporting its invocations."""
    ctx = CallContext(link, Requests(link), CALL_ID, {"context": {"metrics": True}}, "run-1")
    asyncio.run(model_chat.converse(ctx, chat, [], MODEL, {"read_file": ReadFile()}, Secret("k")))


def test_each_round_of_a_tool_calling_loop_is_its_own_invocation(link) -> None:
    talking(link, Rounds([[Chunk(tool_calls=[TOOL_CALL])], [Chunk("Here it is.")]]))

    started = [f for f in link.sent if f["type"] == "model_call.started"]
    finished = [f for f in link.sent if f["type"] == "model_call.finished"]
    assert len({f["id"] for f in started}) == 2
    assert {f["call_id"] for f in started} == {CALL_ID}
    assert [f["id"] for f in finished] == [f["id"] for f in started]
    assert [f["status"] for f in finished] == ["success", "success"]
    assert all(f["ttft_ms"] is not None for f in finished)


def test_the_forced_last_round_is_one_more_invocation_not_two(link, monkeypatch) -> None:
    monkeypatch.setattr(model_chat, "MAX_TOOL_ROUNDS", 1)
    chat = Rounds([[Chunk(tool_calls=[TOOL_CALL])], [Chunk("Done.")]])
    talking(link, chat)

    last_round = [m for m in chat.asked[-1] if getattr(m, "content", "") == model_chat.LAST_ROUND]
    assert len(last_round) == 1
    assert sum(f["type"] == "model_call.started" for f in link.sent) == 2
