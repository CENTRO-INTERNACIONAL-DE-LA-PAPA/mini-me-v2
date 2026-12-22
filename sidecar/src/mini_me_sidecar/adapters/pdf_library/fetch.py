"""Open-access PDF lookup and download from arXiv, Semantic Scholar and direct PDF URLs."""

import asyncio
import re
import sys
from dataclasses import dataclass
from typing import Any, Literal
from urllib.parse import quote, urlparse

import httpx

from mini_me_sidecar.tools.files import MAX_FILE_BYTES

S2_PAPER_URL = "https://api.semanticscholar.org/graph/v1/paper/{paper_id}"
S2_SEARCH_URL = "https://api.semanticscholar.org/graph/v1/paper/search"
S2_FIELDS = "title,externalIds,openAccessPdf,url"

FETCH_TIMEOUT_S = 30.0
RETRY_DELAYS_S = (1.0, 2.5)
MAX_FILENAME_STEM = 72
PDF_MAGIC = b"%PDF-"
USER_AGENT = "Mini-Me/2.0 (open-access PDF lookup)"

ARXIV_ID_PART = r"(?:\d{4}\.\d{4,5}(?:v\d+)?|[a-z-]+(?:\.[A-Z]{2})?/\d{7}(?:v\d+)?)"
ARXIV_URL_RE = re.compile(
    rf"https?://(?:www\.)?arxiv\.org/(?:abs|pdf)/({ARXIV_ID_PART})(?:\.pdf)?", re.IGNORECASE
)
ARXIV_PREFIX_RE = re.compile(rf"\barxiv\s*:\s*({ARXIV_ID_PART})\b", re.IGNORECASE)
DOI_URL_RE = re.compile(r"https?://(?:dx\.)?doi\.org/(10\.\d{4,9}/[^\s<>\"']+)", re.IGNORECASE)
DOI_RE = re.compile(r"(?:\bdoi\s*:\s*)?(10\.\d{4,9}/[^\s<>\"']+)", re.IGNORECASE)
S2_CORPUS_URL_RE = re.compile(r"https?://(?:www\.)?semanticscholar\.org/p/(\d+)", re.IGNORECASE)
S2_PAPER_URL_RE = re.compile(
    r"https?://(?:www\.)?semanticscholar\.org/paper/(?:[^/\s]+/)?([0-9a-f]{40})", re.IGNORECASE
)
DIRECT_PDF_URL_RE = re.compile(r"https?://[^\s<>\"']+\.pdf(?:\?[^\s<>\"']*)?", re.IGNORECASE)
QUOTED_TITLE_RE = re.compile(r'["“]([^"”]{8,240})["”]')
SAFE_NAME_RE = re.compile(r"[^A-Za-z0-9._-]+")


@dataclass(frozen=True)
class PaperRef:
    kind: Literal["arxiv", "doi", "s2", "url", "title"]
    value: str
    label: str
    title: str | None = None
    doi: str | None = None
    source_url: str | None = None


@dataclass(frozen=True)
class FetchResult:
    status: Literal["downloaded", "no_oa", "unresolved", "fetch_failed"]
    query: str
    data: bytes | None = None
    filename: str | None = None
    title: str | None = None
    doi: str | None = None
    source_url: str | None = None
    detail: str = ""


@dataclass(frozen=True)
class _DownloadOutcome:
    data: bytes | None
    status: Literal["downloaded", "no_oa", "fetch_failed"]
    detail: str = ""


def is_pdf_bytes(data: bytes) -> bool:
    """Whether `data` begins with the `%PDF-` header and is non-empty."""
    return len(data) >= len(PDF_MAGIC) and data.startswith(PDF_MAGIC)


def is_http_url(url: str) -> bool:
    parsed = urlparse(url)
    return parsed.scheme in {"http", "https"} and bool(parsed.netloc)


def safe_pdf_filename(stem: str) -> str:
    """A plain `.pdf` filename safe for `save_file`, with no path separators."""
    cleaned = stem.strip()
    if cleaned.lower().endswith(".pdf"):
        cleaned = cleaned[:-4]
    cleaned = SAFE_NAME_RE.sub("_", cleaned).strip("._-") or "paper"
    return f"{cleaned[:MAX_FILENAME_STEM]}.pdf"


def _clean_trailing(token: str) -> str:
    return token.rstrip(".,;:)]}'\"")


def _failed(
    ref: PaperRef,
    status: Literal["no_oa", "unresolved", "fetch_failed"],
    detail: str,
    *,
    title: str | None = None,
    doi: str | None = None,
    source_url: str | None = None,
) -> FetchResult:
    return FetchResult(
        status=status,
        query=ref.label,
        title=title if title is not None else ref.title,
        doi=doi if doi is not None else ref.doi,
        source_url=source_url if source_url is not None else ref.source_url,
        detail=detail,
    )


def extract_paper_references(text: str) -> list[PaperRef]:
    """Finds explicit arXiv IDs/URLs, DOIs, Semantic Scholar URLs and direct PDF URLs in `text`."""
    refs: list[PaperRef] = []
    seen: set[tuple[str, str]] = set()
    consumed_urls: set[str] = set()

    def add(ref: PaperRef) -> None:
        key = (ref.kind, ref.value.lower())
        if key not in seen:
            seen.add(key)
            refs.append(ref)

    def add_arxiv(raw_id: str) -> None:
        arxiv_id = _clean_trailing(raw_id)
        add(
            PaperRef(
                kind="arxiv",
                value=arxiv_id,
                label=f"arXiv:{arxiv_id}",
                source_url=f"https://arxiv.org/abs/{arxiv_id}",
            )
        )

    for match in ARXIV_URL_RE.finditer(text):
        consumed_urls.add(match.group(0).lower())
        add_arxiv(match.group(1))
    for match in ARXIV_PREFIX_RE.finditer(text):
        add_arxiv(match.group(1))
    for pattern, consume in ((DOI_URL_RE, True), (DOI_RE, False)):
        for match in pattern.finditer(text):
            if consume:
                consumed_urls.add(match.group(0).lower())
            doi = _clean_trailing(match.group(1))
            add(PaperRef(kind="doi", value=doi, label=f"DOI:{doi}", doi=doi))
    for pattern, prefix in ((S2_CORPUS_URL_RE, "CorpusId:"), (S2_PAPER_URL_RE, "")):
        for match in pattern.finditer(text):
            url = _clean_trailing(match.group(0))
            consumed_urls.add(url.lower())
            add(PaperRef(kind="s2", value=f"{prefix}{match.group(1)}", label=url, source_url=url))
    for match in DIRECT_PDF_URL_RE.finditer(text):
        url = _clean_trailing(match.group(0))
        if url.lower() not in consumed_urls and is_http_url(url):
            add(PaperRef(kind="url", value=url, label=url, source_url=url))
    return refs


def paper_ref_from_source(paper: dict[str, Any]) -> PaperRef | None:
    """Turns a `paper-sources` entry into a `PaperRef`, preferring structured IDs over title."""
    title = str(paper.get("title") or "").strip() or None
    url = str(paper.get("url") or "").strip()
    if url and (extracted := extract_paper_references(url)):
        first = extracted[0]
        return PaperRef(
            kind=first.kind,
            value=first.value,
            label=title or first.label,
            title=title,
            doi=first.doi,
            source_url=first.source_url or url,
        )
    if title:
        return PaperRef(
            kind="title",
            value=title,
            label=title,
            title=title,
            source_url=url if url and is_http_url(url) else None,
        )
    return None


def extract_quoted_titles(text: str) -> list[PaperRef]:
    """Finds quoted paper titles in `text` when no explicit identifiers were given."""
    refs: list[PaperRef] = []
    seen: set[str] = set()
    for match in QUOTED_TITLE_RE.finditer(text):
        title = " ".join(match.group(1).split())
        key = title.lower()
        if title and key not in seen:
            seen.add(key)
            refs.append(PaperRef(kind="title", value=title, label=title, title=title))
    return refs


async def fetch_open_access_pdf(
    ref: PaperRef,
    client: httpx.AsyncClient,
    *,
    cancelled: asyncio.Event | None = None,
) -> FetchResult:
    """Resolves `ref` to an open-access PDF and validates its bytes and size cap."""
    if ref.kind == "arxiv":
        return await _fetch_arxiv(ref, client, cancelled)
    if ref.kind == "url":
        return await _fetch_direct_url(ref, client, cancelled)
    if ref.kind in {"doi", "s2"}:
        paper_id = f"DOI:{ref.value}" if ref.kind == "doi" else ref.value
        return await _fetch_s2_by_id(ref, paper_id, client, cancelled)
    return await _fetch_s2_by_title(ref, client, cancelled)


async def _fetch_arxiv(
    ref: PaperRef, client: httpx.AsyncClient, cancelled: asyncio.Event | None
) -> FetchResult:
    arxiv_id = ref.value.removesuffix(".pdf")
    source_url = ref.source_url or f"https://arxiv.org/abs/{arxiv_id}"
    outcome = await _download_pdf(f"https://arxiv.org/pdf/{arxiv_id}.pdf", client, cancelled)
    if outcome.data is None:
        return _failed(ref, outcome.status, outcome.detail, source_url=source_url)
    return FetchResult(
        status="downloaded",
        query=ref.label,
        data=outcome.data,
        filename=safe_pdf_filename(ref.title or f"arxiv_{arxiv_id}"),
        title=ref.title,
        doi=ref.doi,
        source_url=source_url,
    )


async def _fetch_direct_url(
    ref: PaperRef, client: httpx.AsyncClient, cancelled: asyncio.Event | None
) -> FetchResult:
    if not is_http_url(ref.value):
        return _failed(ref, "fetch_failed", "Only http and https PDF URLs can be downloaded.")
    source_url = ref.source_url or ref.value
    outcome = await _download_pdf(ref.value, client, cancelled)
    if outcome.data is None:
        return _failed(ref, outcome.status, outcome.detail, source_url=source_url)
    url_stem = urlparse(ref.value).path.rstrip("/").rsplit("/", 1)[-1]
    return FetchResult(
        status="downloaded",
        query=ref.label,
        data=outcome.data,
        filename=safe_pdf_filename(ref.title or url_stem or "paper"),
        title=ref.title,
        doi=ref.doi,
        source_url=source_url,
    )


async def _fetch_s2_by_id(
    ref: PaperRef,
    paper_id: str,
    client: httpx.AsyncClient,
    cancelled: asyncio.Event | None,
) -> FetchResult:
    url = S2_PAPER_URL.format(paper_id=quote(paper_id, safe=":"))
    payload, error_status, detail = await _get_json(url, {"fields": S2_FIELDS}, client, cancelled)
    if payload is None:
        return _failed(ref, error_status, detail)
    return await _download_from_s2_paper(ref, payload, client, cancelled)


async def _fetch_s2_by_title(
    ref: PaperRef, client: httpx.AsyncClient, cancelled: asyncio.Event | None
) -> FetchResult:
    params = {"query": ref.value, "limit": 3, "fields": S2_FIELDS}
    payload, error_status, detail = await _get_json(S2_SEARCH_URL, params, client, cancelled)
    if payload is None:
        return _failed(ref, error_status, detail)
    results = payload.get("data")
    first = (
        next((item for item in results if isinstance(item, dict)), None)
        if isinstance(results, list)
        else None
    )
    if first is None:
        return _failed(ref, "unresolved", "No matching paper was found on Semantic Scholar.")
    return await _download_from_s2_paper(ref, first, client, cancelled)


async def _download_from_s2_paper(
    ref: PaperRef,
    paper: dict[str, Any],
    client: httpx.AsyncClient,
    cancelled: asyncio.Event | None,
) -> FetchResult:
    title = str(paper.get("title") or "").strip() or ref.title
    external_ids = paper.get("externalIds") if isinstance(paper.get("externalIds"), dict) else {}
    doi = str(external_ids.get("DOI") or "").strip() or ref.doi
    arxiv_id = str(external_ids.get("ArXiv") or "").strip()
    source_url = (
        str(paper.get("url") or "").strip()
        or ref.source_url
        or (f"https://doi.org/{doi}" if doi else None)
    )

    candidates = _s2_pdf_urls(paper, arxiv_id)
    if not candidates:
        return _failed(
            ref,
            "no_oa",
            "No open-access PDF is available for this paper.",
            title=title,
            doi=doi,
            source_url=source_url,
        )

    last_detail = "The open-access link did not return a valid PDF."
    last_status: Literal["no_oa", "fetch_failed"] = "no_oa"
    for candidate_url in candidates:
        outcome = await _download_pdf(candidate_url, client, cancelled)
        if outcome.data is not None:
            stem = title or (f"arxiv_{arxiv_id}" if arxiv_id else ref.value)
            return FetchResult(
                status="downloaded",
                query=ref.label,
                data=outcome.data,
                filename=safe_pdf_filename(stem),
                title=title,
                doi=doi,
                source_url=source_url or candidate_url,
            )
        last_detail = outcome.detail
        if outcome.status == "fetch_failed":
            last_status = "fetch_failed"

    return _failed(ref, last_status, last_detail, title=title, doi=doi, source_url=source_url)


def _s2_pdf_urls(paper: dict[str, Any], arxiv_id: str) -> list[str]:
    candidates: list[str] = []
    oa = paper.get("openAccessPdf")
    if isinstance(oa, dict):
        oa_url = str(oa.get("url") or "").strip()
        if oa_url and is_http_url(oa_url):
            candidates.append(oa_url)
    if arxiv_id:
        arxiv_url = f"https://arxiv.org/pdf/{arxiv_id.removesuffix('.pdf')}.pdf"
        if arxiv_url not in candidates:
            candidates.append(arxiv_url)
    return candidates


async def _download_pdf(
    url: str, client: httpx.AsyncClient, cancelled: asyncio.Event | None
) -> _DownloadOutcome:
    headers = {"User-Agent": USER_AGENT, "Accept": "application/pdf,*/*;q=0.8"}
    for delay in (*RETRY_DELAYS_S, None):
        if cancelled is not None and cancelled.is_set():
            return _DownloadOutcome(None, "fetch_failed", "Cancelled.")
        try:
            async with client.stream(
                "GET", url, headers=headers, timeout=FETCH_TIMEOUT_S, follow_redirects=True
            ) as response:
                status = response.status_code
                if status == 429 or status >= 500:
                    if delay is not None and not await _wait_retry(cancelled, delay):
                        continue
                    return _DownloadOutcome(
                        None, "fetch_failed", f"The PDF server returned HTTP {status}."
                    )
                if status in (401, 403, 404):
                    return _DownloadOutcome(
                        None, "no_oa", f"No open-access PDF was downloadable (HTTP {status})."
                    )
                if not response.is_success:
                    return _DownloadOutcome(
                        None, "fetch_failed", f"Could not download PDF (HTTP {status})."
                    )
                return await _read_bounded_pdf(response, cancelled)
        except httpx.HTTPError as error:
            print(
                f"[pdf-library] PDF download failed ({type(error).__name__})",
                file=sys.stderr,
                flush=True,
            )
            if delay is not None and not await _wait_retry(cancelled, delay):
                continue
            return _DownloadOutcome(
                None, "fetch_failed", "The PDF download timed out or failed to connect."
            )
    return _DownloadOutcome(None, "fetch_failed", "Could not download the PDF.")


async def _read_bounded_pdf(
    response: httpx.Response, cancelled: asyncio.Event | None
) -> _DownloadOutcome:
    raw_length = response.headers.get("content-length")
    if raw_length and raw_length.isdigit() and int(raw_length) > MAX_FILE_BYTES:
        return _DownloadOutcome(None, "fetch_failed", "The PDF is larger than 32 MiB.")

    chunks: list[bytes] = []
    total = 0
    async for chunk in response.aiter_bytes():
        if cancelled is not None and cancelled.is_set():
            return _DownloadOutcome(None, "fetch_failed", "Cancelled.")
        total += len(chunk)
        if total > MAX_FILE_BYTES:
            return _DownloadOutcome(None, "fetch_failed", "The PDF is larger than 32 MiB.")
        chunks.append(chunk)
    data = b"".join(chunks)
    if not is_pdf_bytes(data):
        return _DownloadOutcome(
            None,
            "no_oa",
            "The link did not return a valid PDF file (it may require a publisher login).",
        )
    return _DownloadOutcome(data, "downloaded")


async def _get_json(
    url: str,
    params: dict[str, Any],
    client: httpx.AsyncClient,
    cancelled: asyncio.Event | None,
) -> tuple[dict[str, Any] | None, Literal["unresolved", "fetch_failed"], str]:
    headers = {"User-Agent": USER_AGENT, "Accept": "application/json"}
    for delay in (*RETRY_DELAYS_S, None):
        if cancelled is not None and cancelled.is_set():
            return None, "fetch_failed", "Cancelled."
        try:
            response = await client.get(
                url, params=params, headers=headers, timeout=FETCH_TIMEOUT_S, follow_redirects=True
            )
        except httpx.HTTPError as error:
            print(
                f"[pdf-library] lookup failed ({type(error).__name__})",
                file=sys.stderr,
                flush=True,
            )
            if delay is not None and not await _wait_retry(cancelled, delay):
                continue
            return None, "fetch_failed", "Could not reach Semantic Scholar to look up the paper."

        status = response.status_code
        if status == 404:
            return None, "unresolved", "Paper was not found on Semantic Scholar."
        if status == 429 or status >= 500:
            if delay is not None and not await _wait_retry(cancelled, delay):
                continue
            reason = (
                "Semantic Scholar rate-limited the lookup. Try again shortly or upload the PDF."
                if status == 429
                else f"Semantic Scholar returned HTTP {status}."
            )
            return None, "fetch_failed", reason
        if not response.is_success:
            return None, "fetch_failed", f"Semantic Scholar lookup failed (HTTP {status})."
        try:
            data = response.json()
        except ValueError:
            return None, "fetch_failed", "Semantic Scholar returned an unreadable response."
        if not isinstance(data, dict):
            return None, "fetch_failed", "Semantic Scholar returned an unexpected response."
        return data, "fetch_failed", ""
    return None, "fetch_failed", "Could not reach Semantic Scholar."


async def _wait_retry(cancelled: asyncio.Event | None, seconds: float) -> bool:
    """Sleeps `seconds`; returns True if `cancelled` fired during the wait."""
    if cancelled is None:
        await asyncio.sleep(seconds)
        return False
    try:
        await asyncio.wait_for(cancelled.wait(), seconds)
        return True
    except TimeoutError:
        return False
