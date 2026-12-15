import pytest
from pydantic import ValidationError

from mini_me_sidecar.adapters.data.templates import (
    ChartChoice,
    choice_problem,
    unplaced_columns,
)

TYPES = {
    "variety": "text",
    "season": "text",
    "site": "text",
    "yield": "number",
    "height": "number",
    "day": "date",
    "ok": "boolean",
    "block": "number",
}


def choose(**fields) -> ChartChoice:
    return ChartChoice(title="t", **fields)


def test_slots_must_name_columns_of_the_types_they_take():
    def problem(**fields) -> str | None:
        return choice_problem(choose(**fields), TYPES)

    assert problem(template="pie", category="variety")
    assert problem(template="bar", category="variety")
    assert problem(template="bar", category="variety", value="variety")
    assert problem(template="bar", category="variety", value="heigth")
    assert problem(template="correlation_heatmap", correlated_columns=["yield", "yield"])
    assert problem(template="scatter", x="yield", y="height", facet="day")
    assert problem(template="line", x="day", y="yield") is None

    stray = {"correlated_columns": [{"name": "yield"}], "aggregate": "average"}
    choice = ChartChoice.model_validate(
        {"template": "histogram", "title": "t", "value": "yield", **stray}
    )
    assert choice.correlated_columns == []
    assert choice.aggregate is None
    assert choice_problem(choice, TYPES) is None

    misplaced = {"correlated_columns": ["yield", "block"], "facet": "site"}
    choice = choose(template="scatter", x="yield", y="height", **misplaced)
    assert unplaced_columns(choice) == ["block"]

    with pytest.raises(ValidationError):
        ChartChoice.model_validate({"template": "correlation_heatmap", "title": "t", **stray})
