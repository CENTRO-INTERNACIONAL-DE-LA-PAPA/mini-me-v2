"""How each data Trait answers: reads the tables, has the model pick from the catalogue when
needed, computes, and replies with text, `table` or `chart` components and saved files."""

import re
from collections.abc import Sequence
from dataclasses import dataclass
from typing import Any, Literal

import pandas as pd
from pydantic import BaseModel

from mini_me_sidecar.adapters.data.catalogue import (
    CheckPlan,
    CleanPlan,
    ClusterPlan,
    ColumnsPlan,
    ConfoundersPlan,
    CorrelationPlan,
    DriversPlan,
    GroupsPlan,
    JoinPlan,
    OutlierPlan,
    TrendsPlan,
    describe_entry,
    pick_columns,
    problem,
    role_problem,
)
from mini_me_sidecar.adapters.data.charts import ChartDescription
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
from mini_me_sidecar.adapters.data.choose import UnusableAnswer, choose
from mini_me_sidecar.adapters.data.clean import apply_actions, log_frame
from mini_me_sidecar.adapters.data.clusters import cluster
from mini_me_sidecar.adapters.data.confounders import check
from mini_me_sidecar.adapters.data.correlations import compared, correlations
from mini_me_sidecar.adapters.data.describe import describe
from mini_me_sidecar.adapters.data.drivers import regress
from mini_me_sidecar.adapters.data.groups import compare
from mini_me_sidecar.adapters.data.join import join, join_assumptions, shared_key
from mini_me_sidecar.adapters.data.outliers import detect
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
from mini_me_sidecar.adapters.data.trends import analyze
from mini_me_sidecar.adapters.data.validate import results_frame, run_checks
from mini_me_sidecar.adapters.data.variables import KINDS, MAX_CHARTS, chart_columns, summaries
from mini_me_sidecar.adapters.data.worker import WORKERS
from mini_me_sidecar.context import CallContext, CoreRequestError, TraitError
from mini_me_sidecar.tools.base import ToolError
from mini_me_sidecar.tools.components import show_chart
from mini_me_sidecar.tools.files import MAX_FILE_BYTES, save_file
from mini_me_sidecar.tools.tables import read_table, show_frame


_NAMES_PEARSON = re.compile(r"\bpearson\b", re.IGNORECASE)
_NAMES_IQR_15 = re.compile(r"\b1\.5\b")
_NAMES_KMEANS = re.compile(r"\bk[\s-]?means\b", re.IGNORECASE)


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

    def __enter__(self) -> "_Logic":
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


async def describe_variables(ctx: CallContext, text: str) -> None:
    with _Logic(ctx) as logic:
        tables = await read_tables(ctx, text, logic=logic, limit=1)
        table = tables[0]
        plan, malformed = await choose(ctx, ColumnsPlan, text, [describe(table)])
        columns, left_out = pick_columns(table.frame, plan.columns, KINDS)
        if not columns:
            raise TraitError("no_columns", f"None of the columns named are in `{table.name}`.")
        ctx.progress(f"Describing {table.name}")
        found = await WORKERS.run(ctx, summaries, table.frame, columns)
        charted, uncharted = await WORKERS.run(ctx, chart_columns, table.frame, columns)
        kinds = [f"{len(frame)} {kind}" for kind, frame in found.items()]
        ctx.write(
            _table_note(tables)
            + f"Described {len(columns)} column{'s' if len(columns) != 1 else ''} of "
            + f"`{table.name}`: {listed(kinds)}.\n\n"
        )
        charts_note = f" and drew {plural(len(charted), 'chart')}" if charted else ""
        logic.action(
            f"Described {plural(len(columns), 'column')} of {table.name} ({listed(kinds)})"
            f"{charts_note}"
        )
        if not plan.columns:
            logic.assumption(
                f"Used all {plural(len(columns), 'column')} (no columns named)",
                f"Describe only specific columns of {table.name}: ",
            )
        for kind, frame in found.items():
            logic.add_component(
                await show_frame(
                    ctx,
                    frame,
                    f"{kind.capitalize()} columns of {table.name}",
                    results_name=f"{table.stem}-{kind}-columns.csv",
                )
            )
        for column, template in charted:
            title = (
                f"Distribution of {column}" if template == "histogram" else f"Rows per {column}"
            )
            slot = "value" if template == "histogram" else "category"
            choice = ChartChoice.model_validate(
                {"template": template, "title": title, slot: column}
            )
            source = table.name if table.source_id else None
            logic.add_component(
                await _draw(ctx, table.frame, choice, source, table.source_id, logic=logic)
            )
        _write_ignored(ctx, [(f"`{c}`", why) for c, why in uncharted], "I didn't chart:")
        _write_ignored(ctx, malformed + left_out, "I left these out:")


STRONGEST = 3


async def find_correlations(ctx: CallContext, text: str) -> None:
    with _Logic(ctx) as logic:
        tables = await read_tables(ctx, text, logic=logic, limit=1)
        table = tables[0]
        plan, malformed = await choose(ctx, CorrelationPlan, text, [describe(table)])
        columns, left_out = pick_columns(table.frame, plan.columns, ("number",))
        if len(columns) < 2:
            ctx.write(
                _table_note(tables)
                + f"Correlations need at least two number columns, and I found {len(columns)} to "
                + f"use in `{table.name}`, so there is nothing to correlate.\n\n"
            )
            _write_ignored(ctx, malformed + left_out, "I left these out:")
            return
        ctx.progress(f"Correlating {table.name}")
        pairs = await WORKERS.run(ctx, correlations, table.frame, columns, plan.method)
        strongest = pairs.dropna(subset=["Coefficient"]).head(STRONGEST)
        named = [
            f"`{p['Column A']}` and `{p['Column B']}` ({p['Coefficient']:.2f})"
            for _, p in strongest.iterrows()
        ]
        coefficient = "Pearson's" if plan.method == "pearson" else "Spearman's rank"
        ctx.write(
            _table_note(tables)
            + f"Correlated {len(columns)} number columns of `{table.name}` pairwise with "
            + f"{coefficient} coefficient."
            + (f" The strongest: {listed(named)}." if named else " No pair has a coefficient.")
            + " A correlation shows that two columns move together, not that one causes the other."
            + "\n\n"
        )
        valid_pairs = int(pairs["Coefficient"].notna().sum())
        logic.action(
            f"Computed {coefficient} correlations across {plural(len(columns), 'number column')} "
            f"of {table.name} ({plural(valid_pairs, 'pair')} with a coefficient)"
        )
        if not plan.columns:
            logic.assumption(
                f"Used all {plural(len(columns), 'number column')} (no columns named)",
                f"Correlate only specific columns of {table.name}: ",
            )
        if plan.method == "pearson" and not _NAMES_PEARSON.search(text):
            logic.assumption(
                "Used Pearson's correlation coefficient (no method named)",
                "Use Spearman's rank correlation instead of Pearson's.",
            )
        incomplete = int(table.frame[columns].isna().any(axis=1).sum())
        if incomplete:
            logic.assumption(
                f"Left out missing values pairwise across {plural(incomplete, 'incomplete row')}",
                "Clean or fill missing values before computing correlations.",
            )
        logic.add_component(
            await show_frame(
                ctx,
                pairs,
                f"Correlations in {table.name}",
                results_name=f"{table.stem}-correlations.csv",
            )
        )
        source = table.name if table.source_id else None
        values = await WORKERS.run(ctx, compared, table.frame, columns, plan.method)
        heatmap = ChartChoice.model_validate(
            {
                "template": "correlation_heatmap",
                "title": f"{coefficient.split()[0]} correlations",
                "correlated_columns": columns,
            }
        )
        logic.add_component(
            await _draw(
                ctx, values, heatmap, source, table.source_id, logic=logic, record_missing=False
            )
        )
        for _, pair in strongest.iterrows():
            a, b = pair["Column A"], pair["Column B"]
            scatter = ChartChoice.model_validate(
                {"template": "scatter_trend", "title": f"{b} against {a}", "x": a, "y": b}
            )
            logic.add_component(
                await _draw(
                    ctx,
                    table.frame,
                    scatter,
                    source,
                    table.source_id,
                    logic=logic,
                    record_missing=False,
                )
            )
        _write_ignored(ctx, malformed + left_out, "I left these out:")


async def detect_outliers(ctx: CallContext, text: str) -> None:
    with _Logic(ctx) as logic:
        tables = await read_tables(ctx, text, logic=logic, limit=1)
        table = tables[0]
        plan, malformed = await choose(ctx, OutlierPlan, text, [describe(table)])
        columns, left_out = pick_columns(table.frame, plan.columns, ("number",))
        if not columns:
            ctx.write(
                _table_note(tables)
                + f"I found no number columns to check in `{table.name}`, so there are no outliers "
                + "to look for.\n\n"
            )
            _write_ignored(ctx, malformed + left_out, "I left these out:")
            return
        multiple = 3 if plan.extreme else 1.5
        ctx.progress(f"Checking {table.name} for outliers")
        found = await WORKERS.run(ctx, detect, table.frame, columns, multiple)
        outside = found.bounds[found.bounds["Below"] + found.bounds["Above"] > 0]
        values = int(outside["Below"].sum() + outside["Above"].sum())
        ctx.write(
            _table_note(tables)
            + f"Checked {len(columns)} number column{'s' if len(columns) != 1 else ''} of "
            + f"`{table.name}` for values more than {multiple:g} interquartile ranges beyond the "
            + f"quartiles: {values:,} value{'s' if values != 1 else ''} in {len(outside)} "
            + f"column{'s' if len(outside) != 1 else ''}."
        )
        if len(columns) > 1 and not found.notes:
            ctx.write(
                f" An Isolation Forest found {found.unusual_rows:,} row"
                + f"{'s' if found.unusual_rows != 1 else ''} unusual across the columns."
            )
        ctx.write(
            f" {len(found.flagged):,} row{'s are' if len(found.flagged) != 1 else ' is'} flagged "
            + "in all; the table is unchanged.\n\n"
            + "".join(f"{note}\n\n" for note in found.notes)
        )
        detail = (
            f"{plural(values, 'value')} beyond {multiple:g} IQR, "
            f"{plural(len(found.flagged), 'flagged row')}"
        )
        if found.forest_ran:
            detail += f", {plural(found.unusual_rows, 'row')} unusual across columns"
        logic.action(
            f"Checked {plural(len(columns), 'number column')} of {table.name} for outliers "
            f"({detail})"
        )
        if not plan.columns:
            logic.assumption(
                f"Checked all {plural(len(columns), 'number column')} (no columns named)",
                f"Check only specific columns of {table.name} for outliers: ",
            )
        if not plan.extreme and not _NAMES_IQR_15.search(text):
            logic.assumption(
                "Used 1.5 interquartile ranges beyond the quartiles as the outlier threshold",
                "Check only extreme outliers (3 interquartile ranges beyond the quartiles).",
            )
        if len(columns) > 1 and found.forest_ran and found.forest_skipped_rows:
            logic.assumption(
                f"Left out {plural(found.forest_skipped_rows, 'incomplete row')} from the "
                "Isolation Forest check across columns",
                "Fill missing values before checking for outliers across columns.",
            )
        elif len(columns) > 1 and not found.forest_ran:
            logic.assumption(
                "Skipped the Isolation Forest check across columns (fewer than 10 complete rows)",
                "Check fewer columns or fill missing values so at least 10 rows are complete.",
            )
        logic.add_component(
            await show_frame(
                ctx,
                found.bounds,
                f"Outlier bounds in {table.name}",
                results_name=f"{table.stem}-outlier-bounds.csv",
            )
        )
        if len(found.flagged):
            logic.add_component(
                await show_frame(
                    ctx,
                    found.flagged,
                    f"Flagged rows of {table.name}",
                    results_name=f"{table.stem}-outliers.csv",
                )
            )
        source = table.name if table.source_id else None
        for column in list(outside["Column"])[:MAX_CHARTS]:
            spread = pd.DataFrame({"Column": column, column: table.frame[column]})
            box = ChartChoice.model_validate(
                {
                    "template": "box",
                    "title": f"Spread of {column}",
                    "category": "Column",
                    "value": column,
                }
            )
            logic.add_component(
                await _draw(ctx, spread, box, source, table.source_id, logic=logic)
            )
        _write_ignored(ctx, malformed + left_out, "I left these out:")


MAX_CLUSTERS = 20


async def find_clusters(ctx: CallContext, text: str) -> None:
    with _Logic(ctx) as logic:
        tables = await read_tables(ctx, text, logic=logic, limit=1)
        table = tables[0]
        plan, malformed = await choose(ctx, ClusterPlan, text, [describe(table)])
        columns, left_out = pick_columns(table.frame, plan.columns, ("number",))
        if len(columns) < 2:
            raise TraitError(
                "too_few_columns",
                f"Clustering needs at least two number columns, and I found {len(columns)} "
                f"to use in `{table.name}`.",
            )
        clusters = plan.clusters
        if clusters is not None and not 2 <= clusters <= MAX_CLUSTERS:
            left_out.append(
                (f"{clusters} clusters", f"a number from 2 to {MAX_CLUSTERS} is needed")
            )
            clusters = None
        ctx.progress(f"Clustering {table.name}")
        found = await WORKERS.run(ctx, cluster, table.frame, columns, plan.method, clusters)
        saved = await _save(ctx, table, found.table, "clusters", csv_only=True)
        missing = len(table.frame) - found.clustered
        ctx.write(
            _table_note(tables)
            + f"Grouped {found.clustered:,} rows of `{table.name}` by {len(columns)} columns "
            + f"into {found.clusters} clusters with {found.method}."
            + (f" {missing:,} rows weren't clustered." if missing else "")
            + "".join(f" {note}" for note in found.notes)
            + f" The first two principal components explain {found.explained[0]:g}% and "
            + f"{found.explained[1]:g}% of the variation."
            + (
                f" I saved `{saved['name']}`, which adds the columns `cluster`, `pc1` and `pc2`."
                if saved
                else ""
            )
            + "\n\n"
        )
        detail = f"PC1 {found.explained[0]:g}%, PC2 {found.explained[1]:g}%"
        if found.noise_rows:
            detail += f", {plural(found.noise_rows, 'row')} unclustered"
        logic.action(
            f"Grouped {plural(found.clustered, 'row')} of {table.name} into "
            f"{plural(found.clusters, 'cluster')} with {found.method} ({detail})"
        )
        if saved:
            logic.action(f"Saved clustered table as {saved['name']}")
        if not plan.columns:
            logic.assumption(
                f"Used all {plural(len(columns), 'number column')} (no columns named)",
                f"Cluster {table.name} using only specific columns: ",
            )
        if found.method_fallback:
            logic.assumption(
                "Used k-means instead of HDBSCAN (more than 20,000 complete rows)",
                "Filter or sample the table to 20,000 rows or fewer to run HDBSCAN.",
            )
        elif plan.method == "kmeans" and not _NAMES_KMEANS.search(text):
            logic.assumption(
                "Used k-means clustering (no method named)",
                "Use HDBSCAN instead of k-means clustering.",
            )
        if clusters is None and found.method == "k-means":
            if found.k_range and found.silhouette is not None:
                low_k, high_k = found.k_range
                k_text = (
                    f"Chose {found.clusters} clusters automatically by silhouette score "
                    f"(tried {low_k} to {high_k}, score {found.silhouette:.2f})"
                )
            else:
                k_text = f"Chose {found.clusters} clusters automatically (no cluster count named)"
            logic.assumption(
                k_text,
                f"Group {table.name} into a specific number of clusters instead of "
                f"{found.clusters}: ",
            )
        if found.incomplete_rows:
            logic.assumption(
                f"Left out {plural(found.incomplete_rows, 'incomplete row')} missing a clustered "
                "column",
                "Fill missing values before clustering so every row is included.",
            )
        logic.add_component(
            await show_frame(
                ctx,
                found.summary,
                f"Clusters of {table.name}",
                results_name=f"{table.stem}-cluster-summary.csv",
            )
        )
        points = found.table[["pc1", "pc2", "cluster"]]
        scatter = ChartChoice.model_validate(
            {
                "template": "scatter",
                "title": "Clusters on the first two principal components",
                "x": "pc1",
                "y": "pc2",
                "group": "cluster",
            }
        )
        source, source_id = (saved["name"], saved["asset_id"]) if saved else (None, None)
        logic.add_component(
            await _draw(
                ctx, points, scatter, source, source_id, logic=logic, record_missing=False
            )
        )
        _write_ignored(ctx, malformed + left_out, "I left these out:")


ASSOCIATION = "This shows an association, not a cause."

GROUPING = ("text", "boolean", "number")


async def compare_groups(ctx: CallContext, text: str) -> None:
    with _Logic(ctx) as logic:
        tables = await read_tables(ctx, text, logic=logic, limit=1)
        table = tables[0]
        plan, _ = await choose(ctx, GroupsPlan, text, [describe(table)])
        _check_roles(
            table, [(plan.value, "value", ("number",)), (plan.groups, "groups", GROUPING)]
        )
        ctx.progress(f"Comparing groups in {table.name}")
        found = await WORKERS.run(ctx, compare, table.frame, plan.value, plan.groups, plan.reference)
        others = found.table.iloc[1:]
        top = others.iloc[0]
        ctx.write(
            _table_note(tables)
            + f"Compared `{plan.value}` between {len(found.table)} groups of `{plan.groups}`, "
            + f"each against `{found.reference}`. The largest difference is `{top['Group']}`'s, "
            + f"{top['Difference']:+.3g} (95% interval {top['Low']:.3g} to {top['High']:.3g}, "
            + f"p = {top['p-value']:.2g})."
            + (
                " Left out for having fewer than two values: "
                + ", ".join(f"`{g}`" for g in found.left_out)
                + "."
                if found.left_out
                else ""
            )
            + f" {ASSOCIATION}\n\n"
        )
        logic.action(
            f"Compared {plan.value} across {plural(len(found.table), 'group')} of {plan.groups} "
            f"against {found.reference}"
        )
        if found.reference_defaulted:
            logic.assumption(
                f"Used {found.reference} as the reference group "
                f"(largest group, {plural(found.reference_count, 'row')})",
                f"Use a different reference group of {plan.groups} instead of {found.reference}: ",
            )
        if found.missing_rows:
            logic.assumption(
                f"Left out {plural(found.missing_rows, 'row')} missing {plan.value} or "
                f"{plan.groups}",
                f"Clean missing values in {plan.value} or {plan.groups} before comparing groups.",
            )
        if found.left_out:
            noun = "group" if len(found.left_out) == 1 else "groups"
            logic.assumption(
                f"Left out {noun} with fewer than 2 values ({listed(found.left_out)})",
                f"Combine or filter small groups in {plan.groups} before comparing.",
            )
        logic.add_component(
            await show_frame(
                ctx,
                found.table,
                f"{plan.value} by {plan.groups}",
                results_name=f"{table.stem}-group-comparison.csv",
            )
        )
        source = table.name if table.source_id else None
        axis = f"Difference in {plan.value}"
        title = f"{axis} from {found.reference}"
        logic.add_component(
            await _draw_estimates(ctx, others, "Group", "Difference", axis, title, table, logic)
        )
        box = ChartChoice.model_validate(
            {
                "template": "box",
                "title": f"{plan.value} by {plan.groups}",
                "category": plan.groups,
                "value": plan.value,
            }
        )
        logic.add_component(
            await _draw(
                ctx, table.frame, box, source, table.source_id, logic=logic, record_missing=False
            )
        )


MAX_VIF = 5


async def find_drivers(ctx: CallContext, text: str) -> None:
    with _Logic(ctx) as logic:
        tables = await read_tables(ctx, text, logic=logic, limit=1)
        table = tables[0]
        plan, _ = await choose(ctx, DriversPlan, text, [describe(table)])
        drivers = [d for d in dict.fromkeys(plan.drivers) if d != plan.outcome]
        if not drivers:
            raise TraitError(
                "no_drivers", "Name at least one column that might go with the outcome."
            )
        roles = [(plan.outcome, "outcome", ("number",))]
        roles += [(d, "drivers", ("number", "text", "boolean")) for d in drivers]
        _check_roles(table, roles)
        ctx.progress(f"Fitting {plan.outcome} in {table.name}")
        found = await WORKERS.run(ctx, regress, table.frame, plan.outcome, drivers)
        terms = found.terms
        clear = terms[(terms["Low"] > 0) | (terms["High"] < 0)]
        tangled = {
            term.split(" = ")[0]: vif
            for term, vif in zip(terms["Term"], terms["VIF"])
            if vif > MAX_VIF
        }
        ctx.write(
            _table_note(tables)
            + f"Regressed `{plan.outcome}` on {listed([f'`{d}`' for d in drivers])} over "
            + f"{found.rows:,} rows (R² = {found.r_squared:.2f})."
            + (
                f" {found.left_out:,} rows missing a value were left out."
                if found.left_out
                else ""
            )
            + (
                " Terms whose 95% interval excludes zero: "
                + listed(
                    [f"`{t}` ({c:+.3g})" for t, c in zip(clear["Term"], clear["Coefficient"])]
                )
                + "."
                if len(clear)
                else " No term's 95% interval excludes zero."
            )
            + (
                " Hard to tell apart (VIF above 5): "
                + listed([f"`{driver}` ({vif:.0f})" for driver, vif in tangled.items()])
                + "."
                if tangled
                else ""
            )
            + f" {ASSOCIATION}\n\n"
        )
        logic.action(
            f"Regressed {plan.outcome} on {listed(drivers)} across {plural(found.rows, 'row')} "
            f"(R² = {found.r_squared:.2f})"
        )
        if found.left_out:
            logic.assumption(
                f"Left out {plural(found.left_out, 'incomplete row')} missing the outcome or a "
                "driver",
                "Fill missing values or use fewer drivers so more rows are included.",
            )
        logic.add_component(
            await show_frame(
                ctx, terms, f"Drivers of {plan.outcome}", results_name=f"{table.stem}-drivers.csv"
            )
        )
        title = f"Coefficients for {plan.outcome}"
        logic.add_component(
            await _draw_estimates(
                ctx, terms, "Term", "Coefficient", "Coefficient", title, table, logic
            )
        )


HELD_PERCENT = 10


async def check_confounders(ctx: CallContext, text: str) -> None:
    with _Logic(ctx) as logic:
        tables = await read_tables(ctx, text, logic=logic, limit=1)
        table = tables[0]
        plan, _ = await choose(ctx, ConfoundersPlan, text, [describe(table)])
        controls = [c for c in dict.fromkeys(plan.controls) if c not in (plan.outcome, plan.focus)]
        roles = [
            (plan.outcome, "outcome", ("number",)),
            (plan.focus, "focus", ("number", "boolean")),
        ]
        roles += [(c, "controls", ("number", "text", "boolean")) for c in controls]
        if plan.subgroups:
            roles.append((plan.subgroups, "subgroups", GROUPING))
        _check_roles(table, roles)
        ctx.progress(f"Checking {plan.focus} in {table.name}")
        found = await WORKERS.run(
            ctx, check, table.frame, plan.outcome, plan.focus, controls, plan.subgroups
        )
        alone = f"{found.alone:+.3g}"
        ctx.write(
            _table_note(tables)
            + f"Alone, `{plan.focus}` goes with a change of {alone} in `{plan.outcome}` per unit. "
            + (
                _verdict(found.alone, found.adjusted, controls)
                if found.adjusted is not None
                else ""
            )
            + f"{ASSOCIATION}\n\n"
        )
        scope = f"with {listed(controls)} controlled" if controls else "alone"
        if plan.subgroups:
            scope += f" and within {plan.subgroups}"
        logic.action(
            f"Estimated the effect of {plan.focus} on {plan.outcome} {scope} "
            f"({plural(found.rows, 'row')})"
        )
        if found.missing_rows:
            logic.assumption(
                f"Left out {plural(found.missing_rows, 'incomplete row')} missing a checked "
                "column",
                "Fill missing values or use fewer control columns so more rows are included.",
            )
        if found.skipped_subgroups and plan.subgroups:
            noun = "subgroup" if len(found.skipped_subgroups) == 1 else "subgroups"
            logic.assumption(
                f"Left out {noun} of {plan.subgroups} with fewer than 10 rows "
                f"({listed(found.skipped_subgroups)})",
                f"Combine smaller groups in {plan.subgroups} or check confounders without "
                "subgroups.",
            )
        estimates = found.estimates
        logic.add_component(
            await show_frame(
                ctx,
                estimates,
                f"{plan.focus} and {plan.outcome}",
                results_name=f"{table.stem}-confounders.csv",
            )
        )
        title = f"Estimates for {plan.focus}"
        logic.add_component(
            await _draw_estimates(
                ctx,
                estimates,
                "Estimate",
                "Coefficient",
                f"Coefficient of {plan.focus}",
                title,
                table,
                logic,
            )
        )


async def analyze_trends(ctx: CallContext, text: str) -> None:
    with _Logic(ctx) as logic:
        tables = await read_tables(ctx, text, logic=logic, limit=1)
        table = tables[0]
        plan, _ = await choose(ctx, TrendsPlan, text, [describe(table)])
        roles = [(plan.value, "value", ("number",)), (plan.time, "time", ("date", "number"))]
        if plan.group:
            roles.append((plan.group, "group", GROUPING))
        _check_roles(table, roles)
        ctx.progress(f"Following {plan.value} in {table.name}")
        found = await WORKERS.run(
            ctx, analyze, table.frame, plan.value, plan.time, plan.group, plan.change_date
        )
        overall = found.trends.iloc[0]
        text_parts = [
            f"`{plan.value}` changed by {overall['Slope']:+.3g} {found.unit} over `{plan.time}` "
            + f"(95% interval {overall['Low']:.3g} to {overall['High']:.3g}, "
            + f"p = {overall['p-value']:.2g}, {overall['Rows']:,} rows)."
        ]
        if found.change is not None:
            after = found.change.iloc[1]
            text_parts.append(
                f"From {plan.change_date}, its mean was {after['Difference']:+.3g} from before "
                + f"(95% interval {after['Low']:.3g} to {after['High']:.3g}, "
                + f"p = {after['p-value']:.2g})."
            )
        ctx.write(_table_note(tables) + " ".join(text_parts) + f" {ASSOCIATION}\n\n")
        extras = []
        if plan.group:
            extras.append(f"by {plan.group}")
        if plan.change_date:
            extras.append(f"around {plan.change_date}")
        extra_text = f" {' '.join(extras)}" if extras else ""
        logic.action(
            f"Analyzed trend of {plan.value} over {plan.time}{extra_text} "
            f"({plural(found.rows, 'row')})"
        )
        if found.missing_rows:
            checked_cols = [plan.value, plan.time, *([plan.group] if plan.group else [])]
            logic.assumption(
                f"Left out {plural(found.missing_rows, 'incomplete row')} missing "
                f"{listed(checked_cols)}",
                "Fill missing values before analyzing the trend.",
            )
        if found.skipped_groups and plan.group:
            noun = "group" if len(found.skipped_groups) == 1 else "groups"
            logic.assumption(
                f"Left out {noun} of {plan.group} with fewer than 10 rows "
                f"({listed(found.skipped_groups)})",
                f"Analyze the overall trend without grouping by {plan.group}.",
            )
        logic.add_component(
            await show_frame(
                ctx,
                found.trends,
                f"Trends of {plan.value}",
                results_name=f"{table.stem}-trends.csv",
            )
        )
        if found.change is not None:
            logic.add_component(
                await show_frame(
                    ctx,
                    found.change,
                    f"{plan.value} around {plan.change_date}",
                    results_name=f"{table.stem}-change.csv",
                )
            )
        line = ChartChoice.model_validate(
            {
                "template": "line",
                "title": f"Mean {plan.value} over {plan.time}",
                "x": plan.time,
                "y": plan.value,
                "group": plan.group,
            }
        )
        source = table.name if table.source_id else None
        logic.add_component(
            await _draw(
                ctx, table.frame, line, source, table.source_id, logic=logic, record_missing=False
            )
        )


def _verdict(alone: float, adjusted: float, controls: list[str]) -> str:
    change = (adjusted - alone) / abs(alone) * 100 if alone else 0.0
    if alone and adjusted and (alone > 0) != (adjusted > 0):
        held = "changed sign"
    elif abs(change) < HELD_PERCENT:
        held = "held"
    elif abs(adjusted) < abs(alone):
        held = f"shrank by {abs(change):.0f}%"
    else:
        held = f"grew by {abs(change):.0f}%"
    with_ = listed([f"`{c}`" for c in controls])
    return f"With {with_} accounted for, it is {adjusted:+.3g}: the estimate {held}. "


def _check_roles(table: Table, roles: list[tuple[str, str, tuple[str, ...]]]) -> None:
    for column, role, kinds in roles:
        if reason := role_problem(table.frame, column, role, kinds):
            raise TraitError("column_role", reason)


async def _draw_estimates(
    ctx: CallContext,
    rows: pd.DataFrame,
    label: str,
    value: str,
    axis: str,
    title: str,
    table: Table,
    logic: _Logic | None = None,
) -> str | None:
    estimates = pd.DataFrame(
        {
            "term": rows[label].to_numpy(),
            axis: rows[value].to_numpy(),
            f"{axis}_low": rows["Low"].to_numpy(),
            f"{axis}_high": rows["High"].to_numpy(),
        }
    )
    choice = ChartChoice.model_validate(
        {"template": "estimates", "title": title, "category": "term", "value": axis}
    )
    source = table.name if table.source_id else None
    return await _draw(
        ctx, estimates, choice, source, table.source_id, logic=logic, record_missing=False
    )


async def _draw(
    ctx: CallContext,
    frame: pd.DataFrame,
    choice: ChartChoice,
    source: str | None,
    source_id: str | None,
    *,
    logic: _Logic | None = None,
    record_missing: bool = True,
) -> str | None:
    """Draws a chart the Trait chose itself, with a line for its notes when it has any; returns
    the chart's component ID or None on text fallback."""
    chart, _ = fill_template(choice, frame)
    result = await _build(ctx, frame, chart, source)
    if result.notes:
        ctx.write(f"- {choice.title}: {'; '.join(result.notes)}\n")
    cid = await _show_chart(ctx, result, chart_text(result.data, choice), source_id)
    if logic is not None:
        target = [cid] if cid else []
        for text_a, corr_a in chart_assumptions(
            choice, result, include_aggregate=False, include_missing=record_missing
        ):
            logic.assumption(text_a, corr_a, component_ids=target)
    return cid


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
    return f"Profiled {plural(table.frame.shape[1], 'column')} of {table.name} ({', '.join(details)})"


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
