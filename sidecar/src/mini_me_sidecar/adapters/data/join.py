"""Join Data: joins two tables on key columns and counts the keys without a match."""

import re
from dataclasses import dataclass, field

import pandas as pd

from mini_me_sidecar.adapters.data.catalogue import JoinPlan
from mini_me_sidecar.adapters.data.tables import as_text, listed
from mini_me_sidecar.context import TraitError

_NAMES_LEFT = re.compile(r"\bleft\b", re.IGNORECASE)


@dataclass
class JoinStats:
    left_rows: int
    right_rows: int
    rows: int
    # Distinct keys of each table that the other table lacks.
    left_unmatched: int
    right_unmatched: int
    coerced_keys: list[str] = field(default_factory=list)


def shared_key(left: pd.DataFrame, right: pd.DataFrame) -> JoinPlan | None:
    """A left join on the one shared column; None when the tables share none or several."""
    shared = [c for c in left.columns if c in right.columns]
    if len(shared) != 1:
        return None
    return JoinPlan(left_on=[str(shared[0])], right_on=[str(shared[0])], how="left")


def join(
    left: pd.DataFrame, right: pd.DataFrame, plan: JoinPlan, right_name: str
) -> tuple[pd.DataFrame, JoinStats]:
    if len(plan.left_on) != len(plan.right_on) or not plan.left_on:
        raise TraitError("join_keys", "The two tables need the same number of key columns.")
    missing = [c for c in plan.left_on if c not in left.columns]
    missing += [c for c in plan.right_on if c not in right.columns]
    if missing:
        names = ", ".join(f"`{c}`" for c in missing)
        raise TraitError("join_keys", f"The tables have no key column {names}.")
    left, right = left.copy(), right.copy()
    # Keys read as numbers from one file and as text from another would never match.
    coerced: list[str] = []
    for a, b in zip(plan.left_on, plan.right_on):
        if left[a].dtype != right[b].dtype:
            left[a], right[b] = as_text(left[a]), as_text(right[b])
            coerced.append(a if a == b else f"{a} and {b}")
    left_keys = set(map(tuple, left[plan.left_on].dropna().itertuples(False)))
    right_keys = set(map(tuple, right[plan.right_on].dropna().itertuples(False)))
    result = left.merge(
        right,
        how=plan.how,
        left_on=plan.left_on,
        right_on=plan.right_on,
        suffixes=("", f"_{right_name}"),
    )
    stats = JoinStats(
        left_rows=len(left),
        right_rows=len(right),
        rows=len(result),
        left_unmatched=len(left_keys - right_keys),
        right_unmatched=len(right_keys - left_keys),
        coerced_keys=coerced,
    )
    return result, stats


def join_assumptions(
    plan: JoinPlan, stats: JoinStats, text: str = "", *, used_shared_key: bool = False
) -> list[tuple[str, str]]:
    """Deterministic assumptions and correction drafts for a join."""
    assumptions: list[tuple[str, str]] = []
    if used_shared_key and plan.left_on:
        key = plan.left_on[0]
        assumptions.append(
            (
                f"Matched on the only shared column {key} (no AI model configured)",
                f"Join on different columns instead of {key}: ",
            )
        )
    if plan.how == "left" and (used_shared_key or not _NAMES_LEFT.search(text)):
        assumptions.append(
            (
                "Used a left join (no join type named)",
                "Use an inner join instead of a left join.",
            )
        )
    if stats.coerced_keys:
        noun = "key column" if len(stats.coerced_keys) == 1 else "key columns"
        keys = listed(stats.coerced_keys)
        assumptions.append(
            (
                f"Converted {noun} {keys} to text so mismatched types could match",
                (
                    f"Clean the type of {stats.coerced_keys[0]} before joining instead of converting "
                    "it to text."
                ),
            )
        )
    return assumptions
