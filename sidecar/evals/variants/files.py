"""Variant 4: the persona variant with the context files AI harnesses read (OpenClaw's
`IDENTITY.md`; `SOUL.md`, `USER.md` and `MEMORY.md` from OpenClaw and Hermes Agent), written for
a made-up researcher, before every Trait's instructions (design decision 6)."""

from pathlib import Path

from library import Plan
from variants.persona import led_by, persona_plan

HARNESS = Path(__file__).parents[1] / "texts" / "harness"
FILES = ("IDENTITY.md", "SOUL.md", "USER.md", "MEMORY.md")


def harness_files() -> str:
    """The four files, each under its file name, read fresh for every case and never written."""
    return "\n\n".join(
        f"<file name=\"{name}\">\n{(HARNESS / name).read_text(encoding='utf-8').strip()}\n</file>"
        for name in FILES
    )


def files_plan(mini_me: str) -> Plan:
    plan = persona_plan(mini_me)
    files = harness_files()
    traits = [{**t, "instructions": led_by(files, t["instructions"])} for t in plan.traits]
    return Plan(plan.mini_me, plan.workflow, traits, summary_preface=plan.summary_preface)
