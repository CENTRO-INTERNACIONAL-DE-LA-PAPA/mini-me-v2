"""The exact checks: what a case knows about the right answer, checked without a model.

A case declares its checks in its vars, each optional:

- `numbers`: one per line, `keyword = value[|value] [± tolerance]`. Passes when a number within
  the tolerance of one of the values appears within `NEAR` characters of the keyword in what the
  user sees (the reply, the Steps' outputs and the components' text).
- `components`: comma-separated kinds that must be shown, such as `table,chart`.
- `saves_file`: `yes` when the run must save a file.
- `not_cause`: `yes` when the answer must say an association is not a cause.
"""

import json
import re
from dataclasses import dataclass
from typing import Any

NEAR = 100
NUMBER = re.compile(r"-?\d+(?:[.,]\d+)?")
NUMBER_LINE = re.compile(r"^(?P<keyword>.+?)\s*=\s*(?P<values>[^±]+?)\s*(?:±\s*(?P<tol>\S+))?$")
NOT_CAUSE = re.compile(
    r"\bnot\b[^.]{0,80}\bcaus|\bcaus\w*[^.]{0,80}\bnot\b|n't\b[^.]{0,80}\bcaus|"
    r"\bassociation\b[^.]{0,40}\bnot\b|\bcorrelation\b[^.]{0,40}\bnot\b",
    re.IGNORECASE,
)


@dataclass
class Check:
    name: str
    passed: bool
    reason: str


def seen_text(output: dict[str, Any]) -> str:
    parts = [output.get("reply") or ""]
    parts += [json.dumps(s.get("output"), ensure_ascii=False) for s in output.get("steps") or []]
    parts += [c.get("text") or "" for c in output.get("components") or []]
    return "\n".join(parts)


def number_check(line: str, text: str) -> Check:
    match = NUMBER_LINE.match(line.strip())
    if match is None:
        return Check(line, False, f"Unreadable check {line!r}.")
    keyword = match["keyword"].strip()
    values = [float(v) for v in match["values"].split("|")]
    tolerance = float(match["tol"] or 0)
    reported = []
    for found in re.finditer(re.escape(keyword), text, re.IGNORECASE):
        window = text[max(0, found.start() - NEAR):found.end() + NEAR]
        reported += [float(n.replace(",", ".")) for n in NUMBER.findall(window)]
    hit = any(abs(r - v) <= tolerance for r in reported for v in values)
    expected = " or ".join(f"{v:g}" for v in values) + (f" ± {tolerance:g}" if tolerance else "")
    if hit:
        return Check(keyword, True, f"{keyword}: {expected} reported.")
    if not reported:
        return Check(keyword, False, f"{keyword}: expected {expected}; no number near it.")
    closest = min(reported, key=lambda r: min(abs(r - v) for v in values))
    return Check(keyword, False, f"{keyword}: expected {expected}, closest reported {closest:g}.")


def component_check(kinds: str, output: dict[str, Any]) -> Check:
    shown = {c.get("kind") for c in output.get("components") or []}
    missing = [k for k in kinds.split(",") if k.strip() and k.strip() not in shown]
    reason = f"missing {', '.join(missing)}" if missing else "all shown"
    return Check("components", not missing, f"Components {kinds}: {reason}.")


def exact_checks(output: Any, context: dict[str, Any]) -> dict[str, Any]:
    """promptfoo's python assertion: every exact check the case declares, as one result."""
    if isinstance(output, str):
        output = json.loads(output)
    case = context.get("vars", {})
    text = seen_text(output)
    checks = [number_check(line, text)
              for line in (case.get("numbers") or "").splitlines() if line.strip()]
    if case.get("components"):
        checks.append(component_check(case["components"], output))
    if case.get("saves_file") == "yes":
        files = output.get("files") or []
        checks.append(Check("saves_file", bool(files), f"Saved files: {files or 'none'}."))
    if case.get("not_cause") == "yes":
        said = NOT_CAUSE.search(text) is not None
        checks.append(Check("not_cause", said, "Says an association is not a cause."
                            if said else "Never says an association is not a cause."))
    if not checks:
        return {"pass": True, "score": 1, "reason": "This case has no exact checks."}
    passed = sum(c.passed for c in checks)
    return {
        "pass": passed == len(checks),
        "score": passed / len(checks),
        "reason": f"{passed}/{len(checks)} exact checks passed.",
        "componentResults": [
            {"pass": c.passed, "score": float(c.passed), "reason": c.reason} for c in checks
        ],
    }
