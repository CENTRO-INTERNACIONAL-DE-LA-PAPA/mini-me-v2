import asyncio
from typing import Any

from mini_me_sidecar.context import CallContext
from mini_me_sidecar.workflow import summary

MODEL = {"provider": "anthropic", "model": "claude-sonnet-5-5"}

CALL_ID = "0199d0a0-0000-7000-8000-000000000311"


class Chunk:
    """The least of a LangChain chunk that `providers.stream()` reads."""

    def __init__(self, text: str) -> None:
        self.text = text
        self.response_metadata = {"stop_reason": "end_turn"}
        self.usage_metadata = {"input_tokens": 10, "output_tokens": 3}


class Chat:
    async def astream(self, messages: list[Any]) -> Any:
        yield Chunk("Both Steps found the same trend.")


class Keys:
    """The core answering the `secret.get` the summary asks for."""

    async def send(self, call_id: str, kind: str, payload: dict[str, Any]) -> dict[str, Any]:
        return {"value": "k"}


def test_a_workflow_summary_is_one_invocation_of_the_replys_call(link, monkeypatch) -> None:
    monkeypatch.setattr(summary, "chat_model", lambda model, key: Chat())
    ctx = CallContext(
        link, Keys(), CALL_ID, {"model": MODEL, "context": {"metrics": True}}, "run-1"
    )

    asyncio.run(summary.summarize(ctx, "What did the Steps find?", []))

    started = [f for f in link.sent if f["type"] == "model_call.started"]
    finished = [f for f in link.sent if f["type"] == "model_call.finished"]
    assert [f["call_id"] for f in started] == [CALL_ID]
    assert [f["id"] for f in finished] == [f["id"] for f in started]
    assert [f["status"] for f in finished] == ["success"]
