"""The promptfoo provider for the data Mini-Me evaluation: runs one case against one variant
through the sidecar, with `stand_in.StandIn` playing the core, and returns what the run made."""

import asyncio
import json
import time
import uuid
from collections.abc import Iterator
from contextlib import contextmanager
from pathlib import Path
from typing import Any

from mini_me_sidecar.workflow import summary

from library import Plan
from stand_in import Asset, StandIn, anthropic_key, check_protocol
from variants import plan_for

RUN_MODEL = {"provider": "anthropic", "model": "claude-sonnet-5-5"}

# USD per million tokens, input then output.
PRICES = {"claude-sonnet-5-5": (2.0, 10.0), "claude-opus-5-5": (4.0, 20.0)}

REPO = Path(__file__).parents[2]
RUNS = Path(__file__).parent / "results" / "runs"

# Asks the sidecar for each model call's model and token counts, which carry no prompt text.
DEBUG = {"input": False, "details": True, "tools": True}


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


def run_start(run_id: str, plan: Plan, text: str, context: dict[str, Any]) -> dict[str, Any]:
    return {
        "type": "run.start",
        "run_id": run_id,
        "mini_me": plan.mini_me,
        "workflow": plan.workflow,
        "traits": plan.traits,
        "input": {"text": text},
        "context": context,
        "model": RUN_MODEL,
    }


async def drive(stand_in: StandIn, start: dict[str, Any], answer: str | None) -> list[dict]:
    """Every frame of the run. An approval is answered with the case's `answer`; without one
    the run stops at its first pause."""
    frames = await stand_in.run(start)
    while frames[-1]["type"] == "run.paused" and answer is not None:
        paused = frames[-1]
        resume = {"state": paused["state"], "step_id": paused["step_id"], "approved": True,
                  "text": answer}
        frames += await stand_in.run({**start, "resume": resume})
        answer = None
    return frames


def cost(calls: list[dict[str, Any]]) -> float:
    total = 0.0
    for call in calls:
        price_in, price_out = PRICES.get(call.get("model") or "", (0.0, 0.0))
        total += (call.get("tokens_in") or 0) * price_in + (call.get("tokens_out") or 0) * price_out
    return total / 1_000_000


def collect(stand_in: StandIn, frames: list[dict], seconds: float) -> dict[str, Any]:
    """What the run made, from its frames and from what the stand-in kept."""
    names = {f["step_id"]: f["name"] for f in frames if f["type"] == "step.started"}
    calls = [f["entry"] for f in frames
             if f["type"] == "run.debug" and f["entry"].get("type") == "model_call"]
    end = frames[-1]
    return {
        "reply": "".join(f["text"] for f in frames if f["type"] == "run.delta"),
        "steps": [{"id": f["step_id"], "name": names.get(f["step_id"]), "output": f["output"]}
                  for f in frames if f["type"] == "step.completed"],
        "path": [f["step_id"] for f in frames if f["type"] == "step.started"],
        "questions": [f["prompt"] for f in frames if f["type"] == "run.paused"],
        "components": [{"kind": c.kind, "text": c.text} for c in stand_in.components],
        "files": [a.name for a in stand_in.assets.values()
                  if a not in stand_in.declared and not a.hidden],
        "code_runs": [{"code": r.code, "inputs": r.inputs, "printed": r.printed,
                       "error": r.error, "saved": r.saved, "dropped": r.dropped}
                      for r in stand_in.code_runs],
        "end": end["type"],
        "error": end.get("error"),
        "seconds": round(seconds, 1),
        "tokens_in": sum(c.get("tokens_in") or 0 for c in calls),
        "tokens_out": sum(c.get("tokens_out") or 0 for c in calls),
        "cost_usd": round(cost(calls), 4),
        "folder": str(stand_in.folder),
    }


def shown(result: dict[str, Any]) -> str:
    """What the user would see of the run, as one text: what the rubric grader reads and what
    the exact checks search."""
    parts = [f"Questions asked: {q}" for q in result["questions"]]
    for step in result["steps"]:
        output = step["output"]
        text = output if isinstance(output, str) else json.dumps(output, ensure_ascii=False)
        parts.append(f"Step {step['name']}:\n{text}")
    parts += [f"Shown {c['kind']}:\n{c['text']}" for c in result["components"]]
    if result["files"]:
        parts.append(f"Saved files: {', '.join(result['files'])}")
    if result["error"]:
        parts.append(f"The run stopped with an error: {json.dumps(result['error'])}")
    parts.append(f"Reply:\n{result['reply']}")
    return "\n\n".join(parts)


@contextmanager
def summary_prompt(preface: str) -> Iterator[None]:
    """The app's Workflow summary prompt with `preface` before it, in this process only, until
    the block ends."""
    app_prompt = summary.SYSTEM
    if preface:
        summary.SYSTEM = f"{preface}\n\n---\n\n{app_prompt}"
    try:
        yield
    finally:
        summary.SYSTEM = app_prompt


def recording(stand_in: StandIn) -> dict[str, Any]:
    """The run as `frames.json` keeps it, for loading into the app: the first `run.start`, the
    `resume` that continued it after an approval (or null), and every other frame in order."""
    starts = [f for f in stand_in.exchange if f["type"] == "run.start"]
    resumes = [f["resume"] for f in starts[1:]]
    return {
        "start": starts[0],
        "resume": resumes[0] if resumes else None,
        "exchange": [f for f in stand_in.exchange if f["type"] != "run.start"],
    }


def call_api(prompt: str, options: dict[str, Any], context: dict[str, Any]) -> dict[str, Any]:
    case = context.get("vars", {})
    plan = plan_for(options.get("config", {}).get("variant", "fixed"), case["mini_me"])
    run_id = str(uuid.uuid4())
    # One repo-relative path per line: promptfoo would turn a list into one case per item.
    files = [REPO / line.strip() for line in case.get("files", "").splitlines() if line.strip()]
    stand_in = StandIn(RUNS / run_id, files)
    start = run_start(run_id, plan, prompt,
                      {"message": message(prompt, stand_in.declared), "debug": DEBUG})
    began = time.monotonic()
    with summary_prompt(plan.summary_preface):
        frames = asyncio.run(drive(stand_in, start, case.get("answer")))
    result = collect(stand_in, frames, time.monotonic() - began)
    result["shown"] = shown(result)
    stand_in.folder.mkdir(parents=True, exist_ok=True)
    (stand_in.folder / "result.json").write_text(
        json.dumps(result, indent=2, ensure_ascii=False), encoding="utf-8"
    )
    (stand_in.folder / "frames.json").write_text(
        json.dumps(recording(stand_in), ensure_ascii=False), encoding="utf-8"
    )
    return {
        "output": result,
        "cost": result["cost_usd"],
        "tokenUsage": {"prompt": result["tokens_in"], "completion": result["tokens_out"],
                       "total": result["tokens_in"] + result["tokens_out"]},
    }
