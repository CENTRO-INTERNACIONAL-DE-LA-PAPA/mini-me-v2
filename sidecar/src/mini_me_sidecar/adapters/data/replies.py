"""How each data Trait answers: reads the tables, has the model pick from the catalogue when
needed, computes, and replies with text, `table` or `chart` components and saved files."""

from collections.abc import Sequence
from dataclasses import dataclass
from typing import Any, Literal, Self

import pandas as pd
from pydantic import BaseModel

from mini_me_sidecar.adapters.data.catalogue import (
    CheckPlan,
    CleanPlan,
    JoinPlan,
    describe_entry,
    problem,
)
from mini_me_sidecar.adapters.data.charts import ChartDescription
from mini_me_sidecar.adapters.data.choose import UnusableAnswer, choose
from mini_me_sidecar.adapters.data.clean import apply_actions, log_frame
from mini_me_sidecar.adapters.data.describe import describe
from mini_me_sidecar.adapters.data.join import join, join_assumptions, shared_key
from mini_me_sidecar.adapters.data.plot import (
    ChartResult,
    build_chart,
    chart_assumptions,
    chart_text,
)
from mini_me_sidecar.adapters.data.profile import profile as profile_frame
from mini_me_sidecar.adapters.data.profile import summary
from mini_me_sidecar.adapters.data.tables import (
    NO_TABLE,
    Table,
    column_type,
    default_sheet_assumption,
    fallback_source,
    listed,
    plural,
    table_file,
    table_sources,
)
from mini_me_sidecar.adapters.data.templates import (
    ChartChoice,
    ChartPlan,
    choice_problem,
    fill_template,
    slots_text,
    suggestions,
    templates_text,
    unplaced_columns,
)
from mini_me_sidecar.adapters.data.validate import results_frame, run_checks
from mini_me_sidecar.adapters.data.worker import WORKERS
from mini_me_sidecar.context import CallContext, CoreRequestError, TraitError
from mini_me_sidecar.tools.base import ToolError
from mini_me_sidecar.tools.components import show_chart
from mini_me_sidecar.tools.files import MAX_FILE_BYTES, save_file
from mini_me_sidecar.tools.tables import read_table, show_frame


@dataclass
class _LogicEntry:
    kind: Literal["action", "assumption"]
    text: str
    correction: str | None = None
    component_ids: list[str] | None = None
    group: int | None = None


class _Logic:
    """Collects a data Trait call's logic entries and flushes them once component IDs exist."""

    def __init__(self, ctx: CallContext) -> None:
        self._ctx = ctx
        self._entries: list[_LogicEntry] = []
        self._components: list[str] = []
        self._groups: dict[int, list[str]] = {}
        self._flushed = False

    def __enter__(self) -> Self:
        return self

    def __exit__(self, *_: object) -> None:
        self.flush()

    def action(
        self,
        text: str,
        *,
        component_ids: Sequence[str] | None = None,
        group: int | None = None,
    ) -> None:
        ids = list(component_ids) if component_ids is not None else None
        self._entries.append(_LogicEntry("action", text, component_ids=ids, group=group))

    def assumption(
        self,
        text: str,
        correction: str,
        *,
        component_ids: Sequence[str] | None = None,
        group: int | None = None,
    ) -> None:
        ids = list(component_ids) if component_ids is not None else None
        self._entries.append(
            _LogicEntry("assumption", text, correction, component_ids=ids, group=group)
        )

    def add_component(self, component_id: str | None, *, group: int | None = None) -> str | None:
        if component_id:
            self._components.append(component_id)
            if group is not None:
                self._groups.setdefault(group, []).append(component_id)
        return component_id

    def flush(self) -> None:
        if self._flushed:
            return
        self._flushed = True
        for entry in self._entries:
            if entry.component_ids is not None:
                ids = entry.component_ids
            elif entry.group is not None:
                ids = self._groups.get(entry.group, [])
            else:
                ids = self._components
            self._ctx.logic(entry.kind, entry.text, component_ids=ids, correction=entry.correction)


async def profile(ctx: CallContext, text: str) -> None:
    with _Logic(ctx) as logic:
        tables = await read_tables(ctx, text, logic=logic, per_table=True)
        for index, table in enumerate(tables):
            ctx.progress(f"Profiling {table.name}")
            columns = await WORKERS.run(ctx, profile_frame, table.frame)
            ctx.write(_sheet_note(table) + summary(table.name, table.frame) + "\n\n")
            cid = await show_frame(
                ctx, columns, f"Columns of {table.name}", results_name=f"{table.stem}-profile.csv"
            )
            logic.add_component(cid, group=index)
            logic.action(_profile_logic(table), group=index)


async def validate(ctx: CallContext, text: str) -> None:
    with _Logic(ctx) as logic:
        tables = await read_tables(ctx, text, logic=logic, per_table=True)
        plan, malformed = await choose(ctx, CheckPlan, text, [describe(t) for t in tables])
        usable = {id(c) for t in tables for c in plan.checks if not problem(c, _columns(t))}
        ignored = [c for c in plan.checks if id(c) not in usable]
        for index, table in enumerate(tables):
            ctx.progress(f"Checking {table.name}")
            checks = [c for c in plan.checks if not problem(c, _columns(table))]
            results, report = await WORKERS.run(ctx, run_checks, table.frame, table.name, checks)
            failed = sum(r.result != "Passed" for r in results)
            passed = len(results) - failed
            ctx.write(
                _sheet_note(table)
                + f"Ran {len(results)} checks on `{table.name}`: "
                + (f"{failed} failed." if failed else "all passed.")
                + "\n\n"
            )
            cid = await show_frame(
                ctx,
                results_frame(results),
                f"Checks on {table.name}",
                results_name=f"{table.stem}-checks.csv",
            )
            logic.add_component(cid, group=index)
            outcome = f"{passed:,} passed, {failed:,} failed" if failed else "all passed"
            logic.action(
                f"Ran {plural(len(results), 'check')} on {table.name} ({outcome})",
                group=index,
            )
            saved_report = await save_file(
                ctx, f"{table.stem}-validation.html", "text/html", report.encode()
            )
            logic.action(
                f"Saved validation report as {saved_report['name']}",
                component_ids=[],
            )
        left_out = malformed + [(describe_entry(c), _why(c, tables)) for c in ignored]
        _write_ignored(ctx, left_out, "I didn't run these checks:")


async def clean(ctx: CallContext, text: str) -> None:
    with _Logic(ctx) as logic:
        table = (await read_tables(ctx, text, logic=logic, limit=1))[0]
        plan, malformed = await choose(ctx, CleanPlan, text, [describe(table)])
        ctx.progress(f"Cleaning {table.name}")
        cleaned, log = await WORKERS.run(ctx, apply_actions, table.frame, plan.actions)
        applied = [a for a in log if not a.note]
        ctx.write(
            _sheet_note(table)
            + f"Applied {len(applied)} of {len(log)} actions to `{table.name}`. "
            + f"The result has {len(cleaned):,} rows and {cleaned.shape[1]:,} columns.\n\n"
        )
        for entry in log:
            if entry.note:
                ctx.write(f"- {entry.action}: {entry.note}\n")
        _write_ignored(ctx, malformed, "I didn't apply these actions:")
        total_changed = sum(a.changed or 0 for a in applied)
        size = f"{plural(len(cleaned), 'row')}, {plural(cleaned.shape[1], 'column')}"
        detail = f"{plural(total_changed, 'change')}, {size}" if total_changed else size
        logic.action(
            f"Applied {len(applied)} of {plural(len(log), 'cleaning action')} to {table.name} "
            f"({detail})"
        )
        for entry in log:
            if entry.held_back:
                reason = entry.note.removeprefix("Held back: ")
                logic.assumption(
                    f"Held back {entry.action} ({reason})",
                    f"Apply {entry.action} on {table.name} even though it drops more than half "
                    "of the rows.",
                )
        source = await _save(ctx, table, cleaned, "cleaned")
        logic.add_component(
            await show_frame(
                ctx,
                log_frame(log),
                "Cleaning actions",
                results_name=f"{table.stem}-cleaning-log.csv",
            )
        )
        cleaned_id = logic.add_component(
            await show_frame(ctx, cleaned, f"Cleaned {table.name}", source)
        )
        if source:
            logic.action(
                f"Saved cleaned table as {source['name']}",
                component_ids=[cleaned_id] if cleaned_id else [],
            )


async def join_tables(ctx: CallContext, text: str) -> None:
    # Joining needs two tables the user chose, so one guessed table would not help.
    with _Logic(ctx) as logic:
        tables = await read_tables(ctx, text, fallback=False, logic=logic, limit=2)
        if len(tables) < 2:
            raise TraitError("two_tables", "Reference or attach two tables to join.")
        left, right = tables[0], tables[1]
        used_shared_key = False
        if ctx.model is not None and ctx.model.model:
            descriptions = [describe(left, values=False), describe(right, values=False)]
            plan, _ = await choose(ctx, JoinPlan, text, descriptions)
        elif (plan := shared_key(left.frame, right.frame)) is None:
            raise TraitError(
                "model_not_set",
                "Choose an AI model in Settings first: the tables don't share exactly one "
                "column to join on.",
            )
        else:
            used_shared_key = True
        ctx.progress(f"Joining {left.name} and {right.name}")
        result, stats = await WORKERS.run(ctx, join, left.frame, right.frame, plan, right.stem)
        keys = ", ".join(f"`{k}`" for k in plan.left_on)
        ctx.write(
            f"Joined `{left.name}` ({stats.left_rows:,} rows) with `{right.name}` "
            f"({stats.right_rows:,} rows) on {keys}, as a {plan.how} join: "
            f"{stats.rows:,} rows.\n\n"
            f"- Keys in `{left.name}` without a match: {stats.left_unmatched:,}\n"
            f"- Keys in `{right.name}` without a match: {stats.right_unmatched:,}\n"
        )
        plain_keys = listed(
            [a if a == b else f"{a} and {b}" for a, b in zip(plan.left_on, plan.right_on)]
        )
        unmatched = (
            f"{stats.left_unmatched:,} unmatched in {left.name}, "
            f"{stats.right_unmatched:,} unmatched in {right.name}"
        )
        logic.action(
            f"Joined {left.name} and {right.name} on {plain_keys} with a {plan.how} join "
            f"({plural(stats.rows, 'row')}, {unmatched})"
        )
        for text_a, corr_a in join_assumptions(plan, stats, text, used_shared_key=used_shared_key):
            logic.assumption(text_a, corr_a)
        source = await _save(ctx, left, result, "joined", csv_only=True)
        if source:
            logic.action(f"Saved joined table as {source['name']}")
        logic.add_component(
            await show_frame(ctx, result, f"{left.stem} joined with {right.stem}", source)
        )


PICKED_CHART = "The chart the message refers to, which the new chart is based on:\n"


async def plot(ctx: CallContext, text: str) -> None:
    with _Logic(ctx) as logic:
        tables = await read_tables(ctx, text, logic=logic, limit=1)
        table = tables[0]
        picked = await _picked_chart_text(ctx)
        extra = templates_text() + (f"\n\n{PICKED_CHART}{picked}" if picked else "")
        types = {str(c): column_type(table.frame[c]) for c in table.frame.columns}
        try:
            plan, malformed = await choose(ctx, ChartPlan, text, [describe(table)], extra)
        except UnusableAnswer as error:
            ctx.write(_sheet_note(table) + _unusable_text(table.name))
            ctx.write("".join(f"{line}.\n\n" for line in suggestions(None, types)))
            _write_ignored(ctx, error.malformed, "I left these out:")
            return
        drawn, ignored = _fill_choices(plan.charts, table.frame, types)
        ignored = malformed + ignored
        _write_plot_intro(ctx, tables, len(drawn))
        results = []
        for choice, chart in drawn:
            result = await _build(ctx, table.frame, chart, table.name if table.source_id else None)
            drew = f"{choice.template} chart, {slots_text(choice)}"
            notes = "".join(f"; {note}" for note in result.notes)
            ctx.write(f"- {result.data['title']}: {drew}{notes}\n")
            ignored += result.ignored
            results.append((choice, result))
        if drawn:
            ctx.write("\n")
        for choice, result in results:
            cid = await _show_chart(ctx, result, chart_text(result.data, choice), table.source_id)
            logic.add_component(cid)
            target = [cid] if cid else []
            kind = choice.template.replace("_", " ")
            logic.action(
                f'Built {kind} chart "{result.data["title"]}" ({slots_text(choice)})',
                component_ids=target,
            )
            for text_a, corr_a in chart_assumptions(choice, result, text):
                logic.assumption(text_a, corr_a, component_ids=target)
        heading = f"I couldn't draw this from `{table.name}`:" if not drawn else "I left these out:"
        _write_ignored(ctx, ignored, heading)


async def _build(
    ctx: CallContext, frame: pd.DataFrame, chart: ChartDescription, source: str | None
) -> ChartResult:
    """The chart's data, computed in a worker; `source` names the file it was drawn from."""
    ctx.progress(f"Drawing {chart.title or 'a chart'}")
    result = await WORKERS.run(ctx, build_chart, frame, chart)
    if source:
        result.data.update(source=source)
    return result


def _fill_choices(
    choices: list[ChartChoice], frame: pd.DataFrame, types: dict[str, str]
) -> tuple[list[tuple[ChartChoice, ChartDescription]], list[tuple[str, str]]]:
    """Each choice whose slots fit the table, as its filled chart, and what was ignored with
    the reasons."""
    drawn, ignored = [], []
    for choice in choices:
        reason = choice_problem(choice, types)
        if reason is not None:
            offered = "".join(f"\n  - {line}" for line in suggestions(choice, types))
            ignored.append((f'"{choice.title}"', reason + offered))
            continue
        chart, styles = fill_template(choice, frame)
        ignored += styles + [
            (f"Column `{column}`", f"a {choice.template} chart has no place for it")
            for column in unplaced_columns(choice)
            if column in types
        ]
        drawn.append((choice, chart))
    return drawn, ignored


async def _picked_chart_text(ctx: CallContext) -> str | None:
    """The text of the chart Jev picked for this reply, if it picked one."""
    if not ctx.picked_component:
        return None
    try:
        component = await ctx.read_component(str(ctx.picked_component.get("component_id")))
    except CoreRequestError:
        return None
    return str(component.get("text") or "") if component.get("kind") == "chart" else None


def _unusable_text(table_name: str) -> str:
    return (
        f"I couldn't make a chart of `{table_name}` from this request. Try again, perhaps "
        "naming the kind of chart and the columns to show.\n\n"
    )


def _table_note(tables: list[Table]) -> str:
    """The sheet read, and the tables not used by a Trait that reads only the first."""
    table = tables[0]
    unused = [t.name for t in tables[1:]]
    if not unused:
        return _sheet_note(table)
    return (
        _sheet_note(table)
        + f"I use one table at a time, so this reply uses `{table.name}` and not "
        + ", ".join(f"`{name}`" for name in unused)
        + ".\n\n"
    )


def _write_plot_intro(ctx: CallContext, tables: list[Table], drawn: int) -> None:
    table = tables[0]
    ctx.write(_table_note(tables))
    if drawn:
        ctx.write(f"Drew {drawn} chart{'s' if drawn > 1 else ''} of `{table.name}`:\n")


async def _show_chart(
    ctx: CallContext, result: ChartResult, text: str, source_id: str | None
) -> str | None:
    """Shows the chart and returns its component ID, or writes its text and returns None."""
    if result.fits:
        try:
            return await show_chart(ctx, result.data, text, source_id)
        except ToolError:
            pass
    ctx.write(text + "\n\n")
    return None


async def read_tables(
    ctx: CallContext,
    text: str,
    fallback: bool = True,
    *,
    logic: _Logic | None = None,
    limit: int | None = None,
    per_table: bool = False,
) -> list[Table]:
    """The tables the message points to, in order, or with `fallback` the picked or newest
    table, named in the reply. Raises `no_table` when there is none."""
    sources = table_sources(ctx.message)
    fallback_entry: tuple[str, str] | None = None
    if not sources and fallback:
        found = fallback_source(ctx.file, (await ctx.results()).get("assets") or [])
        if found is not None:
            ctx.write(found.note + "\n\n")
            sources = [found.source]
            fallback_entry = (found.assumption, found.correction)
    tables: list[Table] = []
    for index, source in enumerate(sources):
        table = await read_table(ctx, source.asset_id, source.name, text)
        tables.append(table)
        if logic is not None and (limit is None or index < limit):
            group = index if per_table else None
            logic.action(_read_logic(table), group=group)
            if fallback_entry is not None and index == 0:
                logic.assumption(fallback_entry[0], fallback_entry[1], group=group)
            if table.sheet_defaulted and table.sheet is not None:
                text_a, corr_a = default_sheet_assumption(table.name, table.sheet, table.sheets)
                logic.assumption(text_a, corr_a, group=group)
    if not tables:
        raise TraitError("no_table", NO_TABLE)
    if logic is not None and limit is not None and len(tables) > limit:
        ignored = [t.name for t in tables[limit:]]
        kept = listed([t.name for t in tables[:limit]])
        noun = "one table" if limit == 1 else f"{limit} tables"
        logic.assumption(
            f"Used {kept} and ignored {listed(ignored)} (this Trait uses {noun} at a time)",
            f"Use {ignored[0]} instead of {tables[0].name}.",
        )
    return tables


def _read_logic(table: Table) -> str:
    rows, cols = table.frame.shape
    size = f"{plural(rows, 'row')}, {plural(cols, 'column')}"
    if table.sheet is not None:
        return f'Read sheet "{table.sheet}" of {table.name} ({size})'
    return f"Read {table.name} ({size})"


def _profile_logic(table: Table) -> str:
    duplicates = int(table.frame.duplicated().sum())
    empty = [str(c) for c in table.frame.columns if table.frame[c].isna().all()]
    details = [plural(duplicates, "duplicate row") if duplicates else "no duplicate rows"]
    if empty:
        details.append(plural(len(empty), "empty column"))
    return (
        f"Profiled {plural(table.frame.shape[1], 'column')} of {table.name} ({', '.join(details)})"
    )


async def _save(
    ctx: CallContext, table: Table, frame: pd.DataFrame, suffix: str, csv_only: bool = False
) -> dict[str, Any] | None:
    """Saves `frame` as a new Asset: its `{ asset_id, name }`, or None when over 32 MiB."""
    name, media, data = await WORKERS.run(ctx, table_file, table, frame, suffix, csv_only)
    if len(data) > MAX_FILE_BYTES:
        ctx.write(f"\nThe result is larger than 32 MiB, so `{name}` could not be saved.\n")
        return None
    return await save_file(ctx, name, media, data)


def _sheet_note(table: Table) -> str:
    if table.sheet is None:
        return ""
    others = [s for s in table.sheets if s != table.sheet]
    note = f'Read the sheet "{table.sheet}" of `{table.name}`'
    if others:
        note += " (it also has " + ", ".join(f'"{s}"' for s in others) + ")"
    return note + ". "


def _write_ignored(ctx: CallContext, ignored: list[tuple[str, str]], heading: str) -> None:
    if ignored:
        ctx.write(f"{heading}\n")
        for label, reason in ignored:
            ctx.write(f"- {label}: {reason}\n")
        ctx.write("\n")


def _why(entry: BaseModel, tables: list[Table]) -> str:
    return problem(entry, _columns(tables[0])) or "it fits none of the tables"


def _columns(table: Table) -> list[str]:
    return [str(c) for c in table.frame.columns]
