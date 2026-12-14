import io

import pandas as pd

from mini_me_sidecar.adapters.data.catalogue import JoinPlan
from mini_me_sidecar.adapters.data.join import join, join_assumptions, shared_key
from mini_me_sidecar.adapters.data.plot import build_chart, chart_assumptions
from mini_me_sidecar.adapters.data.tables import default_sheet_assumption, parse_table
from mini_me_sidecar.adapters.data.templates import ChartChoice, fill_template


def _workbook(sheets: dict[str, pd.DataFrame]) -> bytes:
    buffer = io.BytesIO()
    with pd.ExcelWriter(buffer, engine="openpyxl") as writer:
        for name, frame in sheets.items():
            frame.to_excel(writer, sheet_name=name, index=False)
    return buffer.getvalue()


def test_parse_table_marks_defaulted_excel_sheet() -> None:
    two_sheets = _workbook(
        {"2024": pd.DataFrame({"yield": [10]}), "2025": pd.DataFrame({"yield": [12]})}
    )
    defaulted = parse_table("harvest.xlsx", two_sheets, "profile harvest")
    assert defaulted.sheet == "2024"
    assert defaulted.sheets == ["2024", "2025"]
    assert defaulted.sheet_defaulted is True
    text, correction = default_sheet_assumption(defaulted.name, defaulted.sheet, defaulted.sheets)
    assert '"2024"' in text
    assert '"2025"' in text
    assert "harvest.xlsx" in correction

    named = parse_table("harvest.xlsx", two_sheets, "profile sheet 2025")
    assert named.sheet == "2025"
    assert named.sheet_defaulted is False

    named_first = parse_table("harvest.xlsx", two_sheets, "profile sheet 2024")
    assert named_first.sheet == "2024"
    assert named_first.sheet_defaulted is False

    one_sheet = _workbook({"2024": pd.DataFrame({"yield": [10]})})
    single = parse_table("single.xlsx", one_sheet, "profile single")
    assert single.sheet == "2024"
    assert single.sheet_defaulted is False


def test_join_assumptions_cover_shared_key_default_left_and_type_coercion() -> None:
    harvest = pd.DataFrame({"plot_id": [1, 2], "kg": [5, 6]})
    plots = pd.DataFrame({"plot_id": ["1", "2"], "site": ["A", "B"]})
    plan = shared_key(harvest, plots)
    assert plan == JoinPlan(left_on=["plot_id"], right_on=["plot_id"], how="left")

    _, stats = join(harvest, plots, plan, "plots")
    assert stats.coerced_keys == ["plot_id"]

    auto = join_assumptions(plan, stats, "join harvest and plots", used_shared_key=True)
    assert len(auto) == 3
    assert all(text and correction for text, correction in auto)
    assert any("shared column plot_id" in text for text, _ in auto)
    assert any("left join" in text for text, _ in auto)
    assert any("Converted key column plot_id" in text for text, _ in auto)

    explicit = join_assumptions(plan, stats, "left join on plot_id", used_shared_key=False)
    assert len(explicit) == 1
    assert "Converted key column plot_id" in explicit[0][0]

    same_type = pd.DataFrame({"plot_id": [1, 2], "site": ["A", "B"]})
    inner = JoinPlan(left_on=["plot_id"], right_on=["plot_id"], how="inner")
    _, inner_stats = join(harvest, same_type, inner, "plots")
    assert join_assumptions(inner, inner_stats, "inner join on plot_id") == []


def test_chart_assumptions_cover_default_mean_missing_rows_and_log_scale() -> None:
    frame = pd.DataFrame({"variety": ["A", "B", "A"], "yield": [0.0, 5.0, None]})
    choice = ChartChoice(
        template="bar", title="Yield by variety", category="variety", value="yield", log_y=True
    )
    chart, _ = fill_template(choice, frame)
    result = build_chart(frame, chart)
    assumptions = chart_assumptions(choice, result, "plot yield by variety")
    assert len(assumptions) == 3
    assert all(text and correction for text, correction in assumptions)
    assert any("mean of yield" in text for text, _ in assumptions)
    assert any("1 row with missing values" in text for text, _ in assumptions)
    assert any("linear y scale" in text for text, _ in assumptions)

    clean = pd.DataFrame({"variety": ["A", "B"], "yield": [2.0, 5.0]})
    explicit = ChartChoice(
        template="bar",
        title="Median yield",
        category="variety",
        value="yield",
        aggregate="median",
    )
    clean_chart, _ = fill_template(explicit, clean)
    clean_result = build_chart(clean, clean_chart)
    assert chart_assumptions(explicit, clean_result, "plot median yield by variety") == []
