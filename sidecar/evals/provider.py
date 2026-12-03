"""The promptfoo provider for the data Mini-Me evaluation: runs each case through the sidecar with
`stand_in.StandIn` playing the core."""

import asyncio
import uuid
from typing import Any

from stand_in import StandIn

MODEL = {"provider": "anthropic", "model": "claude-sonnet-5-5"}


def call_api(prompt: str, options: dict[str, Any], context: dict[str, Any]) -> dict[str, Any]:
    adapter = context.get("vars", {}).get("adapter", "echo")
    start = {
        "type": "run.start",
        "run_id": str(uuid.uuid4()),
        "workflow": {"steps": [{"id": "only", "trait": "t"}]},
        "traits": [{"id": "t", "name": adapter, "adapter": adapter}],
        "input": {"text": prompt},
        "model": MODEL,
    }
    frames = asyncio.run(StandIn().run(start))
    end = frames[-1]
    if end["type"] == "run.error":
        return {"output": f"run.error {end['error']['code']}: {end['error']['message']}"}
    return {"output": "".join(f["text"] for f in frames if f["type"] == "run.delta")}
