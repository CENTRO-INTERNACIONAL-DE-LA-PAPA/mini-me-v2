"""The sidecar's main loop: handshake, frame dispatch and exit on stdin EOF."""

import asyncio
import os
import platform
import sys
import threading
from collections.abc import Callable
from typing import BinaryIO

from mini_me_sidecar import __version__
from mini_me_sidecar.adapters.data.worker import WORKERS
from mini_me_sidecar.context import Requests
from mini_me_sidecar.documents import Documents
from mini_me_sidecar.link import PROTOCOL, Frame, Link, log, parse
from mini_me_sidecar.routing import Router
from mini_me_sidecar.runs import Runs
from mini_me_sidecar.summary import Summarizer
from mini_me_sidecar.adapters import Adapter, load_adapters

Handler = Callable[[Frame], None]


def run(link_out: BinaryIO) -> None:
    link = Link(link_out)
    try:
        asyncio.run(_main(link))
    finally:
        # `os._exit` skips `multiprocessing`'s own clean-up of child processes.
        WORKERS.close()
        # Threads started with `asyncio.to_thread` by a Trait that ignored cancellation would
        # otherwise keep the interpreter alive after the core has gone.
        sys.stderr.flush()
        os._exit(0)


def _read_stdin(loop: asyncio.AbstractEventLoop, inbox: asyncio.Queue[bytes | None]) -> None:
    # A blocking reader thread: asyncio cannot read pipe stdin on every platform's event loop.
    for line in sys.stdin.buffer:
        loop.call_soon_threadsafe(inbox.put_nowait, line)
    loop.call_soon_threadsafe(inbox.put_nowait, None)


async def _main(link: Link) -> None:
    adapters = load_adapters()
    requests = Requests(link)
    runs = Runs(link, adapters, requests)
    router = Router(link, requests)
    summarizer = Summarizer(link, requests)
    documents = Documents(link, requests)
    loop = asyncio.get_running_loop()
    inbox: asyncio.Queue[bytes | None] = asyncio.Queue()
    threading.Thread(target=_read_stdin, args=(loop, inbox), daemon=True).start()

    link.send(
        {
            "type": "hello",
            "protocol": PROTOCOL,
            "sidecar_version": __version__,
            "python_version": platform.python_version(),
        }
    )

    stopping = asyncio.Event()
    handlers = frame_handlers(
        link, adapters, runs, router, summarizer, documents, stop=stopping.set
    )
    while not stopping.is_set() and (line := await inbox.get()) is not None:
        frame = parse(line)
        if frame is None:
            continue
        link.received(frame)
        handler = handlers.get(frame["type"])
        if handler is None:
            log(f"ignoring unknown frame type {frame['type']!r}")
        else:
            handler(frame)

    await runs.close()
    await router.close()
    await summarizer.close()
    await documents.close()


def frame_handlers(
    link: Link,
    adapters: dict[str, Adapter],
    runs: Runs,
    router: Router,
    summarizer: Summarizer,
    documents: Documents,
    stop: Callable[[], None],
) -> dict[str, Handler]:
    def adapters_list(frame: Frame) -> None:
        infos = [a.info.to_json() for a in adapters.values()]
        link.send({"type": "adapters", "adapters": infos})

    return {
        "ping": lambda frame: link.send({"type": "pong", "nonce": frame.get("nonce")}),
        "adapters.list": adapters_list,
        "run.start": runs.start,
        "route.start": router.start,
        "summary.start": summarizer.start,
        "draft.start": documents.start_draft,
        "draft.cancel": lambda frame: documents.cancel_draft(frame.get("draft_id")),
        "run.cancel": lambda frame: runs.cancel(frame.get("run_id")),
        "core.response": runs.resolve,
        "shutdown": lambda frame: stop(),
    }
