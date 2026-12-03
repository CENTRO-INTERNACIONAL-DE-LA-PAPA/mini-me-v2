"""The evaluation's stand-in for the Rust core: drives one run through the sidecar's own frame
handlers, in this process, and answers the requests the run sends to the core."""

import asyncio
from collections.abc import Callable
from typing import Any

from mini_me_sidecar.adapters import load_adapters
from mini_me_sidecar.app import frame_handlers
from mini_me_sidecar.context import Requests
from mini_me_sidecar.documents import Documents
from mini_me_sidecar.routing import Router
from mini_me_sidecar.runs import Runs
from mini_me_sidecar.summary import Summarizer

Frame = dict[str, Any]

END_FRAMES = {"run.done", "run.paused", "run.error", "run.cancelled"}


class CoreError(Exception):
    def __init__(self, code: str, message: str) -> None:
        super().__init__(message)
        self.code = code


class Inbox:
    """The sidecar's link: keeps every frame sent to the core, in order, and wakes the loop."""

    def __init__(self, loop: asyncio.AbstractEventLoop) -> None:
        self.sent: list[Frame] = []
        self._loop = loop
        self._queue: asyncio.Queue[Frame] = asyncio.Queue()

    def send(self, frame: Frame) -> None:
        self._loop.call_soon_threadsafe(self._receive, frame)

    def _receive(self, frame: Frame) -> None:
        self.sent.append(frame)
        self._queue.put_nowait(frame)

    async def next(self) -> Frame:
        return await self._queue.get()


class StandIn:
    def __init__(self) -> None:
        self._methods: dict[str, Callable[[Frame], Frame]] = {
            "features.active": lambda params: {"features": []},
            "conversation.history": lambda params: {"messages": [], "truncated": False},
            "conversation.results": lambda params: {"assets": [], "components": []},
        }

    def answer(self, request: Frame) -> Frame:
        """The `core.response` to a `core.request`; an unknown method is an error naming it, in
        the core's words."""
        response: Frame = {"type": "core.response", "request_id": request["request_id"]}
        method = request.get("method")
        try:
            handler = self._methods.get(method)
            if handler is None:
                raise CoreError(
                    "unknown_method", f"The core has no request method called '{method}'."
                )
            response["result"] = handler(request.get("params") or {})
        except CoreError as error:
            response["error"] = {"code": error.code, "message": str(error)}
        return response

    async def run(self, start: Frame) -> list[Frame]:
        """Every frame the sidecar sent for the `run.start` frame `start`, ending with its end
        frame."""
        inbox = Inbox(asyncio.get_running_loop())
        requests = Requests(inbox)
        adapters = load_adapters()
        runs = Runs(inbox, adapters, requests)
        handle = frame_handlers(
            inbox,
            adapters,
            runs,
            Router(inbox, requests),
            Summarizer(inbox, requests),
            Documents(inbox, requests),
            stop=lambda: None,
        )
        handle["run.start"](start)
        try:
            while (frame := await inbox.next())["type"] not in END_FRAMES:
                if frame["type"] == "core.request":
                    handle["core.response"](self.answer(frame))
        finally:
            await runs.close()
        return inbox.sent
