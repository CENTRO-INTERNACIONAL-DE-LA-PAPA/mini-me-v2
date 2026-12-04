"""The app's built-in library, read at run time so the fixed variant is always the app's own."""

import json
from dataclasses import dataclass
from pathlib import Path
from typing import Any

BUILTIN = Path(__file__).parents[2] / "src-tauri" / "library" / "builtin.json"


@dataclass
class Plan:
    """What a `run.start` carries for one Mini-Me: its Workflow and each Trait it uses, once."""

    mini_me: dict[str, str]
    workflow: dict[str, Any]
    traits: list[dict[str, Any]]
    # Text set before the app's Workflow summary prompt for this run only; empty keeps the app's.
    summary_preface: str = ""


def all_steps(steps: list[dict[str, Any]]) -> list[dict[str, Any]]:
    """Every Step, nested ones included, depth first in Workflow order."""
    found = []
    for step in steps:
        found.append(step)
        found.extend(all_steps(step.get("steps") or []))
        for branch in step.get("branches") or []:
            found.extend(all_steps(branch.get("steps") or []))
    return found


def builtin_plan(name: str) -> Plan:
    library = json.loads(BUILTIN.read_text(encoding="utf-8"))
    mini_me = next((m for m in library["mini_mes"] if m["name"] == name), None)
    if mini_me is None:
        raise ValueError(f"builtin.json has no Mini-Me called {name!r}.")
    traits = {t["id"]: t for t in library["traits"]}
    used: list[str] = []
    for step in all_steps(mini_me["workflow"]["steps"]):
        if "trait" in step and step["trait"] not in used:
            used.append(step["trait"])
    return Plan(
        mini_me={"id": mini_me["id"], "name": mini_me["name"]},
        workflow=mini_me["workflow"],
        traits=[
            {k: traits[i].get(k) for k in ("id", "name", "instructions", "adapter")}
            for i in used
        ],
    )
