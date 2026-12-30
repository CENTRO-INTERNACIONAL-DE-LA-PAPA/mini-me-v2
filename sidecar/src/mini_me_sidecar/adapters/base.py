"""The adapter interface; a Trait's definition comes from the core with each call."""

import asyncio
import inspect
import sys
from abc import ABC, abstractmethod
from collections.abc import Awaitable, Callable
from dataclasses import dataclass, field
from typing import Any

from mini_me_sidecar.context import CallContext, Model, TraitError
from mini_me_sidecar.tools.base import ToolError

# Errors with which the core refuses a component, or its results file is too large to save; the
# reply then falls back to its text.
COMPONENT_REFUSED = {"component_not_allowed", "invalid_component", "file_too_large"}


@dataclass(frozen=True)
class AdapterInfo:
    """What discovery reports; `providers` are those the adapter may request secrets for."""

    id: str
    providers: tuple[str, ...] = field(default=())

    def to_json(self) -> dict[str, Any]:
        return {
            "id": self.id,
            "providers": list(self.providers),
        }


class Adapter(ABC):
    info: AdapterInfo

    @abstractmethod
    async def run(self, ctx: CallContext, input: dict[str, Any]) -> None:
        """Produces the reply through `ctx`. Returning ends the call as done (or cancelled,
        if `ctx.cancelled` is set); raising ends it as an error."""


def require_model(ctx: CallContext) -> Model:
    model = ctx.model
    if model is None or not model.model:
        raise TraitError("model_not_set", "Choose an AI model in Settings first.")
    return model


async def component_or_text(
    ctx: CallContext, show: Callable[[], Awaitable[str]], text: str, label: str
) -> None:
    """Shows a component with `show`, or writes `text` when it is refused."""
    try:
        await show()
    except ToolError as error:
        if error.code not in COMPONENT_REFUSED:
            raise
        print(f"[{label}] component refused: {error}", file=sys.stderr, flush=True)
        ctx.write("\n\n" + text)


async def cancelled_within(cancelled: asyncio.Event, seconds: float) -> bool:
    """Waits up to `seconds`; True when `cancelled` fires meanwhile."""
    try:
        await asyncio.wait_for(cancelled.wait(), seconds)
        return True
    except TimeoutError:
        return False


async def until_cancelled[T](cancelled: asyncio.Event, work: Awaitable[T]) -> T | None:
    """`work`'s result, or None as soon as `cancelled` is set."""
    if cancelled.is_set():
        if inspect.iscoroutine(work):
            work.close()
        return None
    job = asyncio.ensure_future(work)
    stop = asyncio.ensure_future(cancelled.wait())
    try:
        done, _ = await asyncio.wait({job, stop}, return_when=asyncio.FIRST_COMPLETED)
    except BaseException:
        job.cancel()
        stop.cancel()
        job.add_done_callback(_consume_task_result)
        stop.add_done_callback(_consume_task_result)
        raise
    if job in done:
        stop.cancel()
        stop.add_done_callback(_consume_task_result)
        return job.result()
    job.cancel()
    job.add_done_callback(_consume_task_result)
    return None


def short_query(query: str, limit: int = 200) -> str:
    collapsed = " ".join(query.split())
    if len(collapsed) <= limit:
        return collapsed
    return collapsed[: limit - 1].rstrip() + "…"


def _consume_task_result(task: asyncio.Task[Any]) -> None:
    if not task.cancelled():
        task.exception()
