import asyncio
from collections.abc import Callable
from typing import Any

import httpx
import pytest

from mini_me_sidecar.adapters.pdf_library import replies as pdf_replies
from mini_me_sidecar.adapters.pdf_library import search as pdf_search
from mini_me_sidecar.adapters.pdf_library.fetch import PaperRef, fetch_open_access_pdf
from mini_me_sidecar.adapters.pdf_library.search import LibraryRanking, RankedMatch, SearchLibrary
from mini_me_sidecar.adapters.pdf_library.sections import extract_relevant_sections
from mini_me_sidecar.adapters.providers import Streamed
from mini_me_sidecar.context import CallContext, CoreRequestError, Requests, Secret, TraitError
from mini_me_sidecar.tools.files import MAX_FILE_BYTES


@pytest.mark.parametrize(
    ("status_code", "headers", "body", "expected_status"),
    [
        (200, {"content-type": "text/html"}, b"<html><body>Sign in</body></html>", "no_oa"),
        (200, {"content-type": "application/pdf"}, b'{"error":"forbidden"}', "no_oa"),
        (200, {"content-type": "application/pdf"}, b"", "no_oa"),
        (
            200,
            {
                "content-type": "application/pdf",
                "content-length": str(MAX_FILE_BYTES + 1),
            },
            b"%PDF-1.7 fake",
            "fetch_failed",
        ),
    ],
)
def test_non_pdf_or_oversized_downloads_are_rejected(
    status_code: int, headers: dict[str, str], body: bytes, expected_status: str
) -> None:
    transport = httpx.MockTransport(
        lambda request: httpx.Response(status_code, headers=headers, content=body)
    )
    ref = PaperRef(kind="arxiv", value="2005.14165", label="arXiv:2005.14165")

    async def go():
        async with httpx.AsyncClient(transport=transport) as client:
            return await fetch_open_access_pdf(ref, client)

    result = asyncio.run(go())
    assert result.status == expected_status
    assert result.data is None


@pytest.mark.parametrize(
    ("s2_body", "expected_status"),
    [
        (b"not json at all", "fetch_failed"),
        (b"[1, 2, 3]", "fetch_failed"),
        (b'{"title": "Paper", "openAccessPdf": {"url": "file:///etc/passwd"}}', "no_oa"),
    ],
)
def test_malformed_s2_lookup_responses_do_not_crash(s2_body: bytes, expected_status: str) -> None:
    transport = httpx.MockTransport(
        lambda request: httpx.Response(
            200, headers={"content-type": "application/json"}, content=s2_body
        )
    )
    ref = PaperRef(kind="doi", value="10.1000/test", label="DOI:10.1000/test", doi="10.1000/test")

    async def go():
        async with httpx.AsyncClient(transport=transport) as client:
            return await fetch_open_access_pdf(ref, client)

    result = asyncio.run(go())
    assert result.status == expected_status
    assert result.data is None


def _doc(doc_id: str, title: str, *, extracted_asset_id: str | None = None) -> dict[str, Any]:
    return {
        "id": doc_id,
        "asset_id": f"asset-{doc_id}",
        "asset_name": f"{doc_id}.pdf",
        "extracted_asset_id": extracted_asset_id,
        "title": title,
        "summary": f"Summary of {title}.",
        "tags": ["potato"],
        "source_url": None,
        "doi": None,
        "page_count": 10,
        "created_at": 1,
        "updated_at": 1,
    }


def _run_search(
    monkeypatch: pytest.MonkeyPatch,
    link: Any,
    *,
    query: str,
    fts_docs: list[dict[str, Any]],
    list_docs: list[dict[str, Any]],
    ranking_outcome: Any,
    with_model: bool = False,
    read_asset: Callable[[str], bytes] | None = None,
    stream_reply: str = "",
) -> tuple[CallContext, list[dict[str, Any]], list[str]]:
    start = {"model": {"provider": "openai", "model": "gpt-test"}} if with_model else {}
    ctx = CallContext(link, Requests(link), "call-1", start, run_id="run-1")
    total = len({d["id"] for d in (*fts_docs, *list_docs)})

    async def fake_search(_query: str, limit: int = 30) -> dict[str, Any]:
        return {"documents": fts_docs, "total_count": total}

    async def fake_list(limit: int = 50) -> dict[str, Any]:
        return {"documents": list_docs, "total_count": total}

    async def fake_ask_structured(*args: Any, **kwargs: Any) -> Any:
        if isinstance(ranking_outcome, Exception):
            raise ranking_outcome
        return ranking_outcome

    prompts: list[str] = []
    shown: list[dict[str, Any]] = []

    async def fake_reported_stream(
        chat: Any, messages: list[Any], write: Any, _ctx: CallContext, model: Any
    ) -> Streamed:
        prompts.append(str(messages[-1].content))
        if stream_reply:
            write(stream_reply)
        return Streamed(wrote=bool(stream_reply))

    async def fake_show_results(
        _ctx: CallContext, kind: str, filename: str, results: Any, preview: Any, text: str
    ) -> str:
        shown.append({"kind": kind, "filename": filename, "preview": preview})
        return "comp-1"

    monkeypatch.setattr(ctx, "library_search", fake_search)
    monkeypatch.setattr(ctx, "library_list", fake_list)
    if read_asset is not None:

        async def fake_read_asset(asset_id: str) -> bytes:
            return read_asset(asset_id)

        monkeypatch.setattr(ctx, "read_asset", fake_read_asset)
    if with_model:

        async def fake_secret(provider: str) -> Secret:
            return Secret("test-key")

        monkeypatch.setattr(ctx, "secret", fake_secret)
        monkeypatch.setattr(pdf_search, "chat_model", lambda model, key: object())
        monkeypatch.setattr(pdf_search, "reported_stream", fake_reported_stream)
    monkeypatch.setattr(pdf_search, "ask_structured", fake_ask_structured)
    monkeypatch.setattr(pdf_replies, "show_results", fake_show_results)

    asyncio.run(SearchLibrary().run(ctx, {"text": query}))
    return ctx, shown, prompts


@pytest.mark.parametrize(
    ("ranking_outcome", "expected_ids"),
    [
        (None, ["doc-1"]),
        (TraitError("tools_unsupported", "no tools"), ["doc-1"]),
        (
            LibraryRanking(
                matches=[
                    RankedMatch(id="hallucinated-99", reason="Made up"),
                    RankedMatch(id="doc-2", reason="Matches drought tolerance"),
                ],
                answer="See doc-2.",
            ),
            ["doc-2"],
        ),
        (
            LibraryRanking(
                matches=[RankedMatch(id="hallucinated-99", reason="Made up")],
                answer="Made up answer.",
            ),
            ["doc-1"],
        ),
    ],
)
def test_search_library_recovers_from_malformed_or_hallucinated_ranking(
    monkeypatch: pytest.MonkeyPatch,
    link: Any,
    ranking_outcome: Any,
    expected_ids: list[str],
) -> None:
    fts_doc = _doc("doc-1", "Andean potato drought trials")
    recent_doc = _doc("doc-2", "Water deficit tolerance in tubers")

    _, shown, _ = _run_search(
        monkeypatch,
        link,
        query="drought in potato",
        fts_docs=[fts_doc],
        list_docs=[recent_doc, fts_doc],
        ranking_outcome=ranking_outcome,
    )

    assert len(shown) == 1
    assert shown[0]["kind"] == "library-documents"
    assert shown[0]["preview"]["action"] == "search"
    assert [doc["id"] for doc in shown[0]["preview"]["documents"]] == expected_ids


def test_heading_aware_section_extraction_finds_formula_section_in_long_paper() -> None:
    filler = "Background text describing experimental setup and sequencing libraries. " * 120
    methods = (
        "## Methods\n\n"
        "### Gene-wise dispersion estimates\n\n"
        "We maximize the Cox-Reid adjusted profile likelihood:\n\n"
        "$$\\alpha_i^{\\text{gw}} = \\arg\\max_{\\alpha} \\ell_{\\text{CR}}(\\alpha)$$\n\n"
        "This estimate is subsequently shrunk toward the fitted trend."
    )
    markdown = "\n\n".join(
        [
            f"# DESeq2\n\n## Introduction\n\n{filler}",
            f"## Model and normalization\n\n{filler}",
            methods,
            f"## Results\n\n{filler}",
            f"## Discussion\n\n{filler}",
        ]
    )
    query = 'Explícame la sección "Gene-wise dispersion estimates" con sus fórmulas'
    extracted = extract_relevant_sections(markdown, query, budget_chars=2_500)

    assert "Gene-wise dispersion estimates" in extracted
    assert "\\ell_{\\text{CR}}(\\alpha)" in extracted
    assert len(extracted) <= 2_600


def test_search_library_reads_extracted_full_text_and_streams_answer(
    monkeypatch: pytest.MonkeyPatch, link: Any
) -> None:
    deseq_doc = _doc(
        "doc-deseq",
        "Moderated estimation of fold change and dispersion with DESeq2",
        extracted_asset_id="asset-ext-deseq",
    )

    def read_deseq(asset_id: str) -> bytes:
        assert asset_id == "asset-ext-deseq"
        return (
            b"## Gene-wise dispersion estimates\n\n"
            b"Maximizes Cox-Reid likelihood $$\\ell_{\\text{CR}}(\\alpha)$$."
        )

    ctx, shown, prompts = _run_search(
        monkeypatch,
        link,
        query='Explícame "Gene-wise dispersion estimates"',
        fts_docs=[deseq_doc],
        list_docs=[deseq_doc],
        ranking_outcome=LibraryRanking(
            matches=[RankedMatch(id="doc-deseq", reason="Contains dispersion equations.")],
            answer="Short catalog answer.",
        ),
        with_model=True,
        read_asset=read_deseq,
        stream_reply="La estimación maximiza $$\\ell_{\\text{CR}}(\\alpha)$$.",
    )

    assert prompts
    assert "\\ell_{\\text{CR}}(\\alpha)" in prompts[0]
    assert "\\ell_{\\text{CR}}(\\alpha)" in ctx.output
    assert len(shown) == 1
    assert shown[0]["preview"]["documents"][0]["id"] == "doc-deseq"
    logic_texts = [f["text"] for f in link.sent if f["type"] == "run.logic"]
    assert any("Read extracted full text of doc-deseq.pdf" in text for text in logic_texts)


@pytest.mark.parametrize("extracted_id", [None, "missing-asset"])
def test_search_library_falls_back_when_extracted_text_is_missing_or_unreadable(
    monkeypatch: pytest.MonkeyPatch, link: Any, extracted_id: str | None
) -> None:
    doc = _doc("doc-1", "Field trial report", extracted_asset_id=extracted_id)

    def fail_read(asset_id: str) -> bytes:
        raise CoreRequestError("not_found", "Asset was deleted.")

    ctx, shown, prompts = _run_search(
        monkeypatch,
        link,
        query="field trial yield",
        fts_docs=[doc],
        list_docs=[doc],
        ranking_outcome=LibraryRanking(
            matches=[RankedMatch(id="doc-1", reason="Covers field trial results.")],
            answer="",
        ),
        with_model=True,
        read_asset=fail_read,
        stream_reply="Grounded in catalog summary.",
    )

    assert prompts
    assert "Summary of Field trial report." in prompts[0]
    assert "Full extracted text unavailable" in prompts[0]
    assert ctx.output == "Grounded in catalog summary."
    assert len(shown) == 1
