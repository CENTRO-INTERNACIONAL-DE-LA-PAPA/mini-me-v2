"""Variant 3: the code variant with agency-agents' personas. The Statistician leads every analysis
Step and the Workflow summary; the Data Visualization Engineer leads *Plot* (design decisions 9,
10 and 17)."""

import re
from pathlib import Path

from library import Plan
from variants.code import CHART_ADAPTER, code_plan

TEXTS = Path(__file__).parents[1] / "texts"

# The source and license comment each copied text starts with.
HEADER = re.compile(r"\A<!--.*?-->\s*", re.DOTALL)


def text(name: str) -> str:
    return HEADER.sub("", (TEXTS / f"{name}.md").read_text(encoding="utf-8")).strip()


def led_by(persona: str, instructions: str | None) -> str:
    return f"{persona}\n\n---\n\n{instructions}" if instructions else persona


def persona_plan(mini_me: str) -> Plan:
    plan = code_plan(mini_me)
    statistician = text("statistician")
    visualizer = text("data-visualization-engineer")
    traits = [
        {**t, "instructions": led_by(visualizer if t["adapter"] == CHART_ADAPTER else statistician,
                                     t.get("instructions"))}
        for t in plan.traits
    ]
    return Plan(plan.mini_me, plan.workflow, traits, summary_preface=statistician)
