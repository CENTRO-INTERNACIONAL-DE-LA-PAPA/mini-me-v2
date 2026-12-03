"""The promptfoo provider for the data Mini-Me evaluation: runs each case through the sidecar with
`stand_in.StandIn` playing the core."""

import asyncio
import uuid
from pathlib import Path
from typing import Any

from stand_in import Asset, StandIn, anthropic_key, check_protocol

MODEL = {"provider": "anthropic", "model": "claude-sonnet-5-5"}

REPO = Path(__file__).parents[2]
RUNS = Path(__file__).parent / "results" / "runs"


def extension_hook(hook_name: str, context: dict[str, Any]) -> None:
    """promptfoo's hook; a failure before the first case stops the whole evaluation."""
    if hook_name == "beforeAll":
        check_protocol()
        anthropic_key()


def message(text: str, assets: list[Asset]) -> dict[str, Any]:
    """The user's message, with each `#name` of a declared file as a reference to it."""
    references = []
    for asset in assets:
        label = f"#{asset.name}"
        start = text.find(label)
        if start >= 0:
            references.append(
                {"kind": "asset", "id": asset.id, "label": label,
                 "start": start, "end": start + len(label)}
            )
    return {"content": text, "attachments": [], "text_components": references}


def call_api(prompt: str, options: dict[str, Any], context: dict[str, Any]) -> dict[str, Any]:
    case = context.get("vars", {})
    adapter = case.get("adapter", "echo")
    run_id = str(uuid.uuid4())
    # One repo-relative path per line: promptfoo would turn a list into one case per item.
    files = [REPO / line.strip() for line in case.get("files", "").splitlines() if line.strip()]
    stand_in = StandIn(RUNS / run_id, files)
    start = {
        "type": "run.start",
        "run_id": run_id,
        "workflow": {"steps": [{"id": "only", "trait": "t"}]},
        "traits": [{"id": "t", "name": adapter, "adapter": adapter,
                    "instructions": case.get("instructions")}],
        "input": {"text": prompt},
        "context": {"message": message(prompt, stand_in.declared)},
        "model": MODEL,
    }
    frames = asyncio.run(stand_in.run(start))
    end = frames[-1]
    return {
        "output": {
            "reply": "".join(f["text"] for f in frames if f["type"] == "run.delta"),
            "error": end.get("error"),
            "components": [c.kind for c in stand_in.components],
            "folder": str(stand_in.folder),
        }
    }
