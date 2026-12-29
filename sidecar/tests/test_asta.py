import math

from mini_me_sidecar.adapters.asta import papers_data


def test_papers_data_handles_mixed_and_malformed_paper_finder_payloads():
    raw = [
        {
            "title": "Andean field trials",
            "authors": [{"name": "V. Vleeshouwers"}],
            "year": 2024,
            "venue": "Nature Genetics",
            "corpus_id": 123,
            "relevance_score": 0.96,
            "relevance_judgement": {
                "relevance": 3,
                "relevance_summary": "Matches all criteria.",
                "relevance_criteria_judgements": [
                    {"name": "Late blight resistance", "relevance": 3},
                    {"name": "Field trials", "relevance": "Somewhat Relevant"},
                    {"name": "Field trials", "relevance": 0},
                    {"name": "", "relevance": 3},
                    {"name": "Invalid grade", "relevance": 9},
                    "not-a-dict",
                ],
            },
        },
        {
            "title": "CamelCase A2A shape",
            "authors": ["S. Foster"],
            "year": "2022",
            "relevanceScore": 0.82,
            "relevanceJudgement": {
                "relevance": "Highly Relevant",
                "summary": "Matches field trials.",
                "criteria": [
                    {"name": "Field trials", "relevance": 3},
                    {"name": "Wild potato", "relevance": 0},
                ],
            },
        },
        {
            "title": "Fast mode score only",
            "relevance_score": 0.71,
            "relevance_judgement": None,
        },
        {
            "title": "Malformed judgement and score",
            "relevance_score": math.nan,
            "relevance_judgement": "unexpected",
        },
        {
            "title": "Unjudged and boolean score",
            "relevance_score": True,
            "relevance_judgement": {"relevance": -1, "relevance_score": 0.4},
        },
    ]

    data = papers_data(raw)

    assert data["criteria"] == ["Late blight resistance", "Field trials", "Wild potato"]
    assert len(data["papers"]) == 5

    first, second, fast, malformed, unjudged = data["papers"]
    assert first["relevance"] == 3
    assert first["relevance_score"] == 0.96
    assert first["reason"] == "Matches all criteria."
    assert first["criteria"] == [
        {"name": "Late blight resistance", "relevance": 3},
        {"name": "Field trials", "relevance": 1},
    ]

    assert second["relevance"] == 2
    assert second["relevance_score"] == 0.82
    assert second["reason"] == "Matches field trials."
    assert second["criteria"] == [
        {"name": "Field trials", "relevance": 3},
        {"name": "Wild potato", "relevance": 0},
    ]

    assert fast["relevance"] is None
    assert fast["relevance_score"] == 0.71
    assert fast["criteria"] == []

    assert malformed["relevance"] is None
    assert malformed["relevance_score"] is None
    assert malformed["criteria"] == []

    assert unjudged["relevance"] is None
    assert unjudged["relevance_score"] == 0.4


def test_papers_data_drops_sole_generic_relevance_criterion():
    raw = [
        {
            "title": "Single criterion paper",
            "relevance_score": 0.9,
            "relevance_judgement": {
                "relevance": 3,
                "relevanceCriteriaJudgements": [
                    {"name": "Relevance Criterion", "relevance": 3},
                ],
            },
        }
    ]

    data = papers_data(raw)

    assert data["criteria"] == []
    assert data["papers"][0]["relevance"] == 3
    assert data["papers"][0]["criteria"] == []
