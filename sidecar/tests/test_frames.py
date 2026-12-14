import asyncio

from mini_me_sidecar.adapters import load_adapters
from mini_me_sidecar.app import frame_handlers
from mini_me_sidecar.context import CallContext, Requests
from mini_me_sidecar.documents import Documents
from mini_me_sidecar.routing import Router
from mini_me_sidecar.runs import Runs
from mini_me_sidecar.summary import Summarizer

MODEL = {"provider": "anthropic", "model": "claude-sonnet-5-5"}


def handlers_for(link):
    requests = Requests(link)
    adapters = load_adapters()
    return frame_handlers(
        link,
        adapters,
        Runs(link, adapters, requests),
        Router(link, requests),
        Summarizer(link, requests),
        Documents(link, requests),
        stop=lambda: None,
    )


def test_the_sidecar_handles_every_frame_the_core_sends(link, frames) -> None:
    assert set(handlers_for(link)) == {frame["type"] for frame in frames["core_to_sidecar"]}


def test_the_sidecar_sends_frames_the_fixture_describes(link) -> None:
    ends = {"run.done", "route.error", "summary.error", "draft.error"}

    async def go() -> None:
        handle = handlers_for(link)
        handle["ping"]({"type": "ping", "nonce": "1"})
        handle["adapters.list"]({"type": "adapters.list"})
        handle["run.start"](
            {
                "type": "run.start",
                "run_id": "r",
                "workflow": {"steps": [{"id": "echo", "trait": "t"}]},
                "traits": [{"id": "t", "name": "Echo", "adapter": "echo"}],
                "input": {"text": "hi"},
            }
        )
        handle["route.start"](
            {
                "type": "route.start",
                "route_id": "q",
                "state": {"message": "hi"},
                "mini_mes": [],
                "files": [],
                "components": [],
                "ask": ["reaction"],
                "jev_timeout_ms": 1000,
            }
        )
        handle["summary.start"]({"type": "summary.start", "summary_id": "s", "model": MODEL})
        handle["draft.start"]({"type": "draft.start", "draft_id": "d", "model": MODEL})
        answered: set[str] = set()
        while not ends <= {f["type"] for f in link.sent}:
            for frame in link.sent:
                if frame["type"] == "core.request" and frame["request_id"] not in answered:
                    answered.add(frame["request_id"])
                    handle["core.response"](
                        {
                            "type": "core.response",
                            "request_id": frame["request_id"],
                            "error": {"code": "secret_unavailable", "message": "No key."},
                        }
                    )
            await asyncio.sleep(0.01)

    asyncio.run(asyncio.wait_for(go(), 5))
    sent = {frame["type"] for frame in link.sent}
    assert {
        "pong",
        "adapters",
        "step.started",
        "run.delta",
        "step.completed",
        "core.request",
    } <= sent


def test_logic_frames_match_the_shared_fixture(link) -> None:
    ctx = CallContext(link, Requests(link), "c1", {}, run_id="r1")
    ctx.logic("action", "  Read trial.csv (10 rows, 2 columns)  ", component_ids=["a", "a"])
    ctx.logic(
        "assumption",
        'Used sheet "2024" of harvest.xlsx as the first sheet',
        component_ids=["a"],
        correction='Use a different sheet of harvest.xlsx instead of "2024": ',
    )
    ctx.logic("action", "   ")
    ctx.ended = True
    ctx.logic("action", "Ignored after end")

    assert link.sent == [
        {
            "type": "run.logic",
            "run_id": "r1",
            "call_id": "c1",
            "kind": "action",
            "text": "Read trial.csv (10 rows, 2 columns)",
            "component_ids": ["a"],
        },
        {
            "type": "run.logic",
            "run_id": "r1",
            "call_id": "c1",
            "kind": "assumption",
            "text": 'Used sheet "2024" of harvest.xlsx as the first sheet',
            "component_ids": ["a"],
            "correction": 'Use a different sheet of harvest.xlsx instead of "2024": ',
        },
    ]
