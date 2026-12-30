import asyncio
import socket
from typing import Any

import httpx
import pytest

from mini_me_sidecar.adapters.pdf_library import search as pdf_search
from mini_me_sidecar.adapters.pdf_library.fetch import PaperRef, fetch_open_access_pdf
from mini_me_sidecar.adapters.pdf_library.replies import component_doc
from mini_me_sidecar.adapters.pdf_library.search import LibraryRanking, RankedMatch
from mini_me_sidecar.adapters.pdf_library.sections import (
    build_fulltext_context,
    extract_relevant_sections,
)
from mini_me_sidecar.context import CallContext, CoreRequestError, Requests, TraitError
from mini_me_sidecar.tools.files import MAX_FILE_BYTES

PUBLIC_DNS_IPS = {
    "arxiv.org": "93.184.216.34",
    "api.semanticscholar.org": "93.184.216.34",
    "example.org": "93.184.216.34",
    "private-dns.example": "10.0.0.5",
}


def _stub_dns(monkeypatch: pytest.MonkeyPatch) -> None:
    def fake_getaddrinfo(
        host: str, port: Any, *_args: Any, **_kwargs: Any
    ) -> list[tuple[Any, ...]]:
        ip = PUBLIC_DNS_IPS.get(str(host).lower())
        if ip is None:
            raise socket.gaierror(f"unmapped test host: {host}")
        return [(socket.AF_INET, socket.SOCK_STREAM, socket.IPPROTO_TCP, "", (ip, int(port or 0)))]

    monkeypatch.setattr(socket, "getaddrinfo", fake_getaddrinfo)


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
    monkeypatch: pytest.MonkeyPatch,
    status_code: int,
    headers: dict[str, str],
    body: bytes,
    expected_status: str,
) -> None:
    _stub_dns(monkeypatch)
    transport = httpx.MockTransport(
        lambda request: httpx.Response(status_code, headers=headers, content=body)
    )
    ref = PaperRef(kind="arxiv", value="2005.14165", label="arXiv:2005.14165")

    async def go():
        async with httpx.AsyncClient(transport=transport) as client:
            return await fetch_open_access_pdf(ref, client, cancelled=asyncio.Event())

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
def test_malformed_s2_lookup_responses_do_not_crash(
    monkeypatch: pytest.MonkeyPatch, s2_body: bytes, expected_status: str
) -> None:
    _stub_dns(monkeypatch)
    transport = httpx.MockTransport(
        lambda request: httpx.Response(
            200, headers={"content-type": "application/json"}, content=s2_body
        )
    )
    ref = PaperRef(kind="doi", value="10.1000/test", label="DOI:10.1000/test", doi="10.1000/test")

    async def go():
        async with httpx.AsyncClient(transport=transport) as client:
            return await fetch_open_access_pdf(ref, client, cancelled=asyncio.Event())

    result = asyncio.run(go())
    assert result.status == expected_status
    assert result.data is None


@pytest.mark.parametrize(
    "blocked_url",
    [
        "http://127.0.0.1/a.pdf",
        "http://localhost/a.pdf",
        "http://169.254.169.254/a.pdf",
        "http://10.0.0.1/a.pdf",
        "http://user:pass@example.org/a.pdf",
        "https://private-dns.example/a.pdf",
    ],
)
def test_ssrf_urls_are_blocked_before_connecting(
    monkeypatch: pytest.MonkeyPatch, blocked_url: str
) -> None:
    _stub_dns(monkeypatch)
    requested: list[str] = []

    def handler(request: httpx.Request) -> httpx.Response:
        requested.append(str(request.url))
        return httpx.Response(200, content=b"%PDF-1.7 secret")

    ref = PaperRef(kind="url", value=blocked_url, label=blocked_url, source_url=blocked_url)

    async def go():
        async with httpx.AsyncClient(transport=httpx.MockTransport(handler)) as client:
            return await fetch_open_access_pdf(ref, client, cancelled=asyncio.Event())

    result = asyncio.run(go())
    assert result.status == "fetch_failed"
    assert result.data is None
    assert requested == []


def test_redirect_from_public_url_to_private_address_is_blocked(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    _stub_dns(monkeypatch)
    requested: list[str] = []

    def handler(request: httpx.Request) -> httpx.Response:
        requested.append(str(request.url))
        if request.url.host == "example.org":
            return httpx.Response(302, headers={"location": "http://127.0.0.1/secret.pdf"})
        return httpx.Response(200, content=b"%PDF-1.7 secret")

    url = "https://example.org/paper.pdf"
    ref = PaperRef(kind="url", value=url, label=url, source_url=url)

    async def go():
        async with httpx.AsyncClient(transport=httpx.MockTransport(handler)) as client:
            return await fetch_open_access_pdf(ref, client, cancelled=asyncio.Event())

    result = asyncio.run(go())
    assert result.status == "fetch_failed"
    assert result.data is None
    assert requested == [url]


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
def test_rank_candidates_recovers_from_malformed_or_hallucinated_ranking(
    monkeypatch: pytest.MonkeyPatch,
    link: Any,
    ranking_outcome: Any,
    expected_ids: list[str],
) -> None:
    ctx = CallContext(link, Requests(link), "call-1", {}, run_id="run-1")
    fts_doc = _doc("doc-1", "Andean potato drought trials")
    recent_doc = _doc("doc-2", "Water deficit tolerance in tubers")

    async def fake_ask_structured(*args: Any, **kwargs: Any) -> Any:
        if isinstance(ranking_outcome, Exception):
            raise ranking_outcome
        return ranking_outcome

    monkeypatch.setattr(pdf_search, "ask_structured", fake_ask_structured)
    matched, _ = asyncio.run(
        pdf_search._rank_candidates(
            ctx,
            "drought in potato",
            candidates=[fts_doc, recent_doc],
            fallback_docs=[fts_doc],
        )
    )
    assert [doc["id"] for doc in matched] == expected_ids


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


@pytest.mark.parametrize("extracted_id", [None, "missing-asset"])
def test_load_extracted_texts_falls_back_when_asset_is_missing_or_unreadable(
    monkeypatch: pytest.MonkeyPatch, link: Any, extracted_id: str | None
) -> None:
    ctx = CallContext(link, Requests(link), "call-1", {}, run_id="run-1")
    doc = _doc("doc-1", "Field trial report", extracted_asset_id=extracted_id)

    async def fail_read(asset_id: str) -> bytes:
        raise CoreRequestError("not_found", "Asset was deleted.")

    monkeypatch.setattr(ctx, "read_asset", fail_read)
    matched = [component_doc(doc, reason="Covers field trial results.")]
    loaded, read_names = asyncio.run(pdf_search._load_extracted_texts(ctx, matched, {"doc-1": doc}))

    assert read_names == []
    assert len(loaded) == 1
    assert loaded[0].markdown is None
    context = build_fulltext_context(loaded, "field trial yield")
    assert "Summary of Field trial report." in context
    assert "Full extracted text unavailable" in context
