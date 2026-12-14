"""The evaluation's stand-in for the Rust core: drives one run through the sidecar's own frame
handlers, in this process, and answers the requests the run sends to the core."""

import asyncio
import base64
import json
import mimetypes
import os
import uuid
from collections.abc import Callable
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

from mini_me_sidecar.adapters import load_adapters
from mini_me_sidecar.app import frame_handlers
from mini_me_sidecar.context import Requests
from mini_me_sidecar.documents import Documents
from mini_me_sidecar.link import PROTOCOL
from mini_me_sidecar.routing import Router
from mini_me_sidecar.runs import Runs
from mini_me_sidecar.summary import Summarizer

from code_runs import CodeRunRefused, run_code

Frame = dict[str, Any]

# The protocol version whose requests and frame shapes this stand-in answers.
STAND_IN_PROTOCOL = 26

FIXTURE = Path(__file__).parents[2] / "src-tauri" / "fixtures" / "sidecar-frames.json"

END_FRAMES = {"run.done", "run.paused", "run.error", "run.cancelled"}

ASSET_CHUNK_BYTES = 1024 * 1024

KEY_VARIABLE = "ANTHROPIC_API_KEY"

NOT_RECORDED = "<not recorded>"

# Python's own table only: the module-level functions also read the Windows registry, which
# calls a CSV file `application/vnd.ms-excel` on machines with Excel.
MEDIA_TYPES = mimetypes.MimeTypes()
MEDIA_TYPES.add_type("text/markdown", ".qmd")


class CoreError(Exception):
    def __init__(self, code: str, message: str) -> None:
        super().__init__(message)
        self.code = code


class HarnessError(Exception):
    """The evaluation is not set up to run, so no answer it gave could be trusted."""


def anthropic_key() -> str:
    key = os.environ.get(KEY_VARIABLE, "").strip()
    if not key:
        raise HarnessError(
            f"Set {KEY_VARIABLE} to an Anthropic API key: the variants run on Anthropic models."
        )
    return key


def check_protocol() -> None:
    if STAND_IN_PROTOCOL != PROTOCOL:
        raise HarnessError(
            f"The stand-in answers protocol {STAND_IN_PROTOCOL}, but the sidecar speaks protocol "
            f"{PROTOCOL}. Update sidecar/evals/stand_in.py to the sidecar's protocol."
        )


def fixture_fields() -> dict[str, set[str]]:
    """The fields each frame type the sidecar sends may carry, from the fixture the core and the
    sidecar's tests share."""
    frames = json.loads(FIXTURE.read_text(encoding="utf-8"))
    fields: dict[str, set[str]] = {}
    for example in frames["sidecar_to_core"]:
        fields.setdefault(example["type"], set()).update(example)
    return fields


def check_shape(frame: Frame, fields: dict[str, set[str]]) -> None:
    allowed = fields.get(frame["type"])
    if allowed is None:
        raise HarnessError(f"The sidecar sent {frame['type']}, which {FIXTURE.name} lacks.")
    unknown = set(frame) - allowed
    if unknown:
        raise HarnessError(
            f"The sidecar sent {frame['type']} with {sorted(unknown)}, not in {FIXTURE.name}."
        )


def recorded(request: Frame, response: Frame) -> Frame:
    """The response as the exchange keeps it: a `secret.get` answer without its value."""
    if request.get("method") == "secret.get" and "result" in response:
        return {**response, "result": {"value": NOT_RECORDED}}
    return response


@dataclass
class Asset:
    id: str
    name: str
    media_type: str
    path: Path
    hidden: bool

    def listed(self) -> Frame:
        return {
            "id": self.id,
            "name": self.name,
            "media_type": self.media_type,
            "size_bytes": self.path.stat().st_size,
            "message_id": "",
            "current": True,
            "hidden": self.hidden,
        }

    def reference(self) -> Frame:
        """The Asset as `asset.write` and `code.run` return it."""
        listed = self.listed()
        return {k: listed[k] for k in ("id", "name", "media_type", "size_bytes")}


@dataclass
class Component:
    id: str
    kind: str
    version: int
    preview: Any
    text: str
    source_asset_id: str | None


@dataclass
class CodeRun:
    code: str
    inputs: list[str]
    folder: Path
    printed: str = ""
    error: dict[str, Any] | None = None
    saved: list[str] = field(default_factory=list)
    dropped: list[dict[str, str]] = field(default_factory=list)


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
    """Plays the core for one run. Serves only the files the case declares, from fresh copies in
    `folder`, and keeps what the run writes there too, so nothing outside `folder` is read or
    written."""

    def __init__(self, folder: Path, files: list[Path], flags: list[str]) -> None:
        self.folder = folder
        self.assets: dict[str, Asset] = {}
        self.components: list[Component] = []
        self.code_runs: list[CodeRun] = []
        # Every frame between the core and the sidecar, in order: each `run.start` (a resumed run
        # starts again with `resume`), what the sidecar sent and the stand-in's responses.
        self.exchange: list[Frame] = []
        self._methods: dict[str, Callable[[Frame], Frame]] = {
            "features.active": lambda params: {"features": flags},
            "conversation.history": lambda params: {"messages": [], "truncated": False},
            "conversation.results": self._results,
            "asset.read": self._read_asset,
            "asset.write": self._write_asset,
            "document.write": self._write_document,
            "component.add": self._add_component,
            "component.read": self._read_component,
            "secret.get": self._secret,
            "code.run": self._run_code,
        }
        self.declared = [
            self._keep(file.name, file.read_bytes(), "input", hidden=False) for file in files
        ]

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
        frame. Raises `HarnessError` when a frame does not match the shared fixture."""
        fields = fixture_fields()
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
        self.exchange.append(start)
        handle["run.start"](start)
        # Code runs take up to two minutes, so they are answered in a thread while the loop
        # keeps answering the run's other requests, as the core does.
        code_runs: set[asyncio.Task[None]] = set()

        def respond(request: Frame, response: Frame) -> None:
            self.exchange.append(recorded(request, response))
            handle["core.response"](response)

        async def answer_in_thread(request: Frame) -> None:
            respond(request, await asyncio.to_thread(self.answer, request))

        try:
            while True:
                frame = await inbox.next()
                self.exchange.append(frame)
                check_shape(frame, fields)
                if frame["type"] in END_FRAMES:
                    return inbox.sent
                if frame["type"] != "core.request":
                    continue
                if frame.get("method") == "code.run":
                    task = asyncio.create_task(answer_in_thread(frame))
                    code_runs.add(task)
                    task.add_done_callback(code_runs.discard)
                else:
                    respond(frame, self.answer(frame))
        finally:
            for task in code_runs:
                task.cancel()
            await runs.close()

    def _keep(self, name: str, data: bytes, kind: str, hidden: bool) -> Asset:
        """Saves `data` under `folder/kind/` as a new Asset. The name is reduced to its last
        part, so a written name cannot leave the folder."""
        asset_id = str(uuid.uuid4())
        safe_name = Path(name).name or "file"
        path = self.folder / kind / asset_id / safe_name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
        media_type = MEDIA_TYPES.guess_type(safe_name)[0] or "application/octet-stream"
        asset = Asset(asset_id, safe_name, media_type, path, hidden)
        self.assets[asset_id] = asset
        return asset

    def _asset(self, asset_id: str) -> Asset:
        asset = self.assets.get(asset_id)
        if asset is None:
            raise CoreError("not_found", "That file is not part of this Project.")
        return asset

    def _results(self, params: Frame) -> Frame:
        return {
            "assets": [a.listed() for a in reversed(self.assets.values())],
            "components": [
                {
                    "id": c.id,
                    "kind": c.kind,
                    "version": c.version,
                    "message_id": "",
                    "author": "mini_me",
                }
                for c in reversed(self.components)
            ],
        }

    def _read_asset(self, params: Frame) -> Frame:
        data = self._asset(str(params.get("asset_id"))).path.read_bytes()
        offset = min(int(params.get("offset", 0)), len(data))
        length = min(int(params.get("length", ASSET_CHUNK_BYTES)), ASSET_CHUNK_BYTES)
        chunk = data[offset : offset + length]
        return {
            "data": base64.b64encode(chunk).decode(),
            "size_bytes": len(data),
            "eof": offset + len(chunk) >= len(data),
        }

    def _write_asset(self, params: Frame) -> Frame:
        data = base64.b64decode(str(params.get("data", "")))
        asset = self._keep(
            str(params.get("name", "")), data, "written", hidden=bool(params.get("hidden"))
        )
        return {"asset": asset.reference()}

    def _write_document(self, params: Frame) -> Frame:
        body = str(params.get("body", ""))
        asset = self._keep(f"{params.get('title', '')}.qmd", body.encode(), "written", hidden=False)
        return {"asset": asset.reference()}

    def _add_component(self, params: Frame) -> Frame:
        component = Component(
            id=str(uuid.uuid4()),
            kind=str(params.get("kind")),
            version=int(params.get("version", 1)),
            preview=params.get("preview"),
            text=str(params.get("text", "")),
            source_asset_id=params.get("source_asset_id"),
        )
        self.components.append(component)
        return {"component_id": component.id}

    def _secret(self, params: Frame) -> Frame:
        """The key is read from the environment on each request and never kept, so it cannot
        reach the run's saved frames or files."""
        provider = params.get("provider")
        if provider != "anthropic":
            raise CoreError(
                "secret_unavailable", f"The evaluation has no {provider} key, only Anthropic's."
            )
        return {"value": anthropic_key()}

    def _run_code(self, params: Frame) -> Frame:
        """Runs with the app's runner and limits, approved without asking. Inputs are limited to
        the case's files and files this run wrote."""
        inputs = [self._input(str(i)) for i in params.get("inputs") or []]
        record = CodeRun(
            code=str(params.get("code", "")),
            inputs=[a.name for a in inputs],
            folder=self.folder / "sandboxes" / str(uuid.uuid4()),
        )
        self.code_runs.append(record)
        try:
            outcome = run_code(
                record.folder,
                record.code,
                [(a.name, a.path.read_bytes()) for a in inputs],
                private=self.folder.parent,
            )
        except CodeRunRefused as refused:
            record.error = {"type": refused.code, "message": str(refused), "traceback": ""}
            raise CoreError(refused.code, str(refused)) from None
        saved = [
            self._keep(f.name, f.path.read_bytes(), "written", hidden=False) for f in outcome.saved
        ]
        record.printed, record.error = outcome.printed, outcome.error
        record.saved, record.dropped = [a.name for a in saved], outcome.dropped
        return {
            "printed": outcome.printed,
            "error": outcome.error,
            "saved": [a.reference() for a in saved],
            "dropped": outcome.dropped,
        }

    def _input(self, asset_id: str) -> Asset:
        asset = self.assets.get(asset_id)
        if asset is None:
            raise CoreError(
                "input_not_available",
                f"The file {asset_id} is not referenced by the message or made by this reply.",
            )
        return asset

    def _read_component(self, params: Frame) -> Frame:
        wanted = params.get("component_id")
        for component in self.components:
            if component.id == wanted:
                return {
                    "kind": component.kind,
                    "version": component.version,
                    "text": component.text,
                    "source_asset_id": component.source_asset_id,
                }
        raise CoreError("not_found", "That component is not part of this Conversation.")
