"""The promptfoo provider for the data Mini-Me evaluation.

Answers every case with a fixed reply naming the sidecar's link protocol, which shows that
promptfoo runs it with the sidecar's own Python environment.
"""

from typing import Any

from mini_me_sidecar.link import PROTOCOL


def call_api(prompt: str, options: dict[str, Any], context: dict[str, Any]) -> dict[str, Any]:
    return {"output": f"pong (sidecar protocol {PROTOCOL})"}
