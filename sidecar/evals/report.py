"""Writes an evaluation's report: one HTML page with a row per case and a column per variant,
linking to each run's folder in `results/runs/`. With an earlier evaluation's output, each answer
also shows the earlier score, so two runs can be compared.

    python report.py results/<eval>.json [results/<earlier eval>.json]

The page is written next to the first file, as `<eval>.html`.
"""

import html
import json
import os
import sys
from dataclasses import dataclass
from pathlib import Path
from typing import Any

VARIANT_ORDER = ["code", "persona", "files"]
REPO = Path(__file__).parents[2]
PREVIEW_LINES = 8


@dataclass
class Answer:
    case: str
    variant: str
    output: dict[str, Any]
    score: float | None
    checks: list[dict[str, Any]]
    vars: dict[str, Any]


def answers(eval_file: Path) -> list[Answer]:
    found = []
    for row in json.loads(eval_file.read_text(encoding="utf-8"))["results"]["results"]:
        grading = row.get("gradingResult") or {}
        found.append(
            Answer(
                case=row["testCase"].get("description") or row["vars"].get("message", ""),
                variant=row["provider"].get("label") or row["provider"].get("id", ""),
                output=(row.get("response") or {}).get("output") or {},
                score=grading.get("score"),
                checks=grading.get("componentResults") or [],
                vars=row.get("vars") or {},
            )
        )
    return found


def link(target: Path, page: Path, text: str) -> str:
    href = Path(os.path.relpath(target, page.parent)).as_posix()
    return f'<a href="{html.escape(href)}">{html.escape(text)}</a>'


def folder_links(folder: Path, page: Path) -> list[str]:
    """The run's result, the files it wrote and the code it ran, as links."""
    links = [link(folder / "result.json", page, "result.json")]
    links += [link(f, page, f.name) for f in sorted(folder.glob("written/*/*"))]
    links += [
        link(f, page, f"code run {i}")
        for i, f in enumerate(
            sorted(folder.glob("sandboxes/*/run.py"), key=lambda p: p.stat().st_mtime), start=1
        )
    ]
    return links


def check_lines(checks: list[dict[str, Any]]) -> str:
    """Each assertion's result; the exact checks' own parts are listed under theirs. promptfoo
    also lists those parts again at the top level, where they are skipped."""
    nested = {p.get("reason") for c in checks for p in c.get("componentResults") or []}
    lines = []
    for check in checks:
        kind = (check.get("assertion") or {}).get("type")
        if kind is None or (not check.get("componentResults") and check.get("reason") in nested):
            continue
        mark = "✓" if check.get("pass") else "✗"
        lines.append(
            f"<li>{mark} <b>{html.escape(kind)}</b> {check.get('score', 0):.2f}: "
            f"{html.escape(check.get('reason') or '')}"
        )
        parts = [p for p in check.get("componentResults") or [] if p.get("reason")]
        if parts:
            lines.append(
                "<ul>"
                + "".join(
                    f"<li>{'✓' if p.get('pass') else '✗'} {html.escape(p['reason'])}</li>"
                    for p in parts
                )
                + "</ul>"
            )
        lines.append("</li>")
    return "<ul>" + "".join(lines) + "</ul>"


def preview(path: Path) -> str:
    """The first lines of a text table; other files are only linked."""
    try:
        with path.open(encoding="utf-8", errors="replace") as table:
            lines = [next(table, "") for _ in range(PREVIEW_LINES)]
    except OSError:
        return ""
    return f"<pre>{html.escape(''.join(lines))}</pre>" if path.suffix in (".csv", ".txt") else ""


def context(case: str, case_vars: dict[str, Any], page: Path) -> str:
    """What the case asked, of which Mini-Me, with which table, and how it is judged."""
    parts = [
        f"<b>{html.escape(case)}</b>",
        f"<p><i>{html.escape(case_vars.get('mini_me', ''))}</i></p>",
        f"<p>Message: <q>{html.escape(case_vars.get('message', ''))}</q></p>",
    ]
    if case_vars.get("answer"):
        parts.append(f"<p>Answer to its questions: <q>{html.escape(case_vars['answer'])}</q></p>")
    for name in (case_vars.get("files") or "").splitlines():
        if name.strip():
            table = REPO / name.strip()
            parts.append(
                f"<details><summary>Table {link(table, page, table.name)}</summary>"
                f"{preview(table)}</details>"
            )
    expected = [
        f"reaches {case_vars['reaches']}" if case_vars.get("reaches") else "",
        f"avoids {case_vars['avoids']}" if case_vars.get("avoids") else "",
    ]
    if any(expected):
        parts.append(
            f"<p><small>Steps: {html.escape('; '.join(e for e in expected if e))}</small></p>"
        )
    if case_vars.get("rubric"):
        parts.append(
            f"<details><summary>Rubric</summary><pre>"
            f"{html.escape(case_vars['rubric'])}</pre></details>"
        )
    return "".join(parts)


def cell(answer: Answer | None, earlier: Answer | None, page: Path) -> str:
    if answer is None:
        return "<td>not run</td>"
    out = answer.output
    score = "–" if answer.score is None else f"{answer.score:.2f}"
    was = "" if earlier is None or earlier.score is None else f" (earlier {earlier.score:.2f})"
    end = out.get("end", "no output")
    error = out.get("error")
    head = f"<b>{score}</b>{was} - {html.escape(end)}"
    if error:
        head += f"<br><span class=error>{html.escape(json.dumps(error, ensure_ascii=False))}</span>"
    usage = (
        f"{out.get('seconds', '?')} s - {out.get('tokens_in', 0):,} in / "
        f"{out.get('tokens_out', 0):,} out - ${out.get('cost_usd', 0)}"
    )
    folder = Path(out["folder"]) if out.get("folder") else None
    links = " - ".join(folder_links(folder, page)) if folder and folder.exists() else ""
    return (
        f"<td>{head}<br><small>{usage}</small><br><small>path: "
        f"{html.escape(' → '.join(out.get('path') or []))}</small>"
        f"{check_lines(answer.checks)}"
        f"<details><summary>What the user saw</summary><pre>"
        f"{html.escape(out.get('shown') or '')}</pre></details>"
        f"<small>{links}</small></td>"
    )


def page(current: list[Answer], earlier: list[Answer], path: Path) -> str:
    variants = [v for v in VARIANT_ORDER if any(a.variant == v for a in current)]
    variants += sorted({a.variant for a in current} - set(variants))
    cases = list(dict.fromkeys(a.case for a in current))
    now = {(a.case, a.variant): a for a in current}
    before = {(a.case, a.variant): a for a in earlier}
    rows = []
    for case in cases:
        cells = "".join(cell(now.get((case, v)), before.get((case, v)), path) for v in variants)
        first = next(a for a in current if a.case == case)
        rows.append(f"<tr><th>{context(case, first.vars, path)}</th>{cells}</tr>")
    means = "".join(f"<td><b>{mean_score(current, v):.2f}</b> mean score</td>" for v in variants)
    header = "".join(f"<th>{html.escape(v)}</th>" for v in variants)
    return f"""<!DOCTYPE html>
<html lang="en"><head><meta charset="utf-8"><title>{html.escape(path.stem)}</title>
<style>
body {{ font-family: system-ui, sans-serif; margin: 1rem; }}
table {{ border-collapse: collapse; table-layout: fixed; width: 100%; }}
tbody th {{ font-weight: normal; width: 18rem; }}
th, td {{ border: 1px solid #ccc; padding: .5rem; vertical-align: top; text-align: left; }}
thead th {{ position: sticky; top: 0; background: #f4f4f4; }}
pre {{ white-space: pre-wrap; max-height: 30rem; overflow: auto; font-size: .8rem; }}
ul {{ padding-left: 1.1rem; margin: .3rem 0; }}
.error {{ color: #a00; }}
</style></head><body>
<h1>Data Mini-Me evaluation: {html.escape(path.stem)}</h1>
<table><thead><tr><th>Case</th>{header}</tr></thead>
<tbody>{"".join(rows)}<tr><th>All cases</th>{means}</tr></tbody></table>
</body></html>
"""


def mean_score(found: list[Answer], variant: str) -> float:
    scores = [a.score for a in found if a.variant == variant and a.score is not None]
    return sum(scores) / len(scores) if scores else 0.0


def main(arguments: list[str]) -> None:
    if not 1 <= len(arguments) <= 2:
        sys.exit(__doc__)
    current_file = Path(arguments[0]).resolve()
    earlier = answers(Path(arguments[1])) if len(arguments) == 2 else []
    report = current_file.with_suffix(".html")
    report.write_text(page(answers(current_file), earlier, report), encoding="utf-8")
    print(report)


if __name__ == "__main__":
    main(sys.argv[1:])
