"""PDF indexing pipeline and `IndexSources` (`pdf-index`) adapter."""

import json
import re
import sys
from dataclasses import dataclass
from pathlib import PurePosixPath
from typing import Any

import httpx
from langchain_core.messages import HumanMessage, SystemMessage
from pydantic import BaseModel, Field

from mini_me_sidecar.adapters.base import Adapter, AdapterInfo, require_model
from mini_me_sidecar.adapters.pdf_library.fetch import (
    PaperRef,
    extract_paper_references,
    extract_quoted_titles,
    fetch_open_access_pdf,
    is_pdf_bytes,
    paper_ref_from_source,
)
from mini_me_sidecar.adapters.pdf_library.ocr import (
    AI2,
    MAX_OCR_PAGES,
    ai2_token,
    extract_pdf_markdown,
)
from mini_me_sidecar.adapters.pdf_library.replies import (
    IndexOutcome,
    SkippedItem,
    component_doc,
    index_reply,
    no_targets_reply,
    parse_json_object,
    plural,
    show_library_component,
    skipped_only_reply,
)
from mini_me_sidecar.adapters.providers import (
    PROVIDER_NAMES,
    ask_structured,
    chat_model,
    log_error,
    provider_error,
    reported_stream,
)
from mini_me_sidecar.context import CallContext, TraitError
from mini_me_sidecar.tools.base import ToolError
from mini_me_sidecar.tools.files import save_file

MAX_COMPONENT_PAPERS = 5
MAX_BATCH_PDFS = 10
MAX_TAGS = 12
SUMMARY_HEAD_CHARS = 24_000
SUMMARY_TAIL_CHARS = 4_000

PAPER_REF_HINT_RE = re.compile(
    r"\b(?:papers?|results?|above|these|those|them|sources?|artículos?|articulos?|resultados?|"
    r"anteriores|estos|estas|esos|esas|fuentes?)\b",
    re.IGNORECASE,
)
PLURAL_PDF_HINT_RE = re.compile(
    r"\b(?:all|pdfs|files|reports|documents|papers|these|those|them|"
    r"todos|todas|archivos|informes|reportes|documentos|estos|estas)\b",
    re.IGNORECASE,
)
PAPER_NUMBER_RE = re.compile(r"(?:#|paper\s*|number\s*|no\.?\s*|número\s*)(\d+)\b", re.IGNORECASE)
TITLE_BOILERPLATE_RE = re.compile(
    r"\b(?:index|reindex|add|download|fetch|save|store|put|please|to|into|my|the|this|that|"
    r"project|pdf|pdfs|paper|papers|source|sources|library|document|documents|file|files|and|"
    r"for|me|in|it|them|indexa|indexar|guarda|guardar|agrega|agregar|añade|añadir|anade|anadir|"
    r"descarga|descargar|por|favor|en|a|mi|mis|la|el|los|las|este|esta|estos|estas|ese|esa|"
    r"proyecto|biblioteca|documento|documentos|archivo|archivos|fuente|fuentes|y|para|lo|la)\b",
    re.IGNORECASE,
)


class DocumentMetadata(BaseModel):
    """Structured metadata extracted from a PDF's text."""

    title: str = Field(description="A clear, accurate title for the document.")
    summary: str = Field(
        description="A substantive 3 to 6 sentence summary grounded in the text: topic, methods, "
        "domain or location, and key findings."
    )
    tags: list[str] = Field(
        default_factory=list,
        description="3 to 8 concise lowercase keyword tags describing the document's topics.",
    )


@dataclass
class _PendingPdf:
    asset_id: str
    asset_name: str
    data: bytes
    doi: str | None = None
    source_url: str | None = None
    fallback_title: str | None = None


class IndexSources(Adapter):
    info = AdapterInfo(id="pdf-index", providers=(*PROVIDER_NAMES, AI2))

    async def run(self, ctx: CallContext, input: dict[str, Any]) -> None:
        text = str(input.get("text", "")).strip()
        asset_targets, paper_refs = await discover_targets(ctx, text)
        if not asset_targets and not paper_refs:
            ctx.write(no_targets_reply())
            return
        await run_index(ctx, asset_targets, paper_refs)


async def run_index(
    ctx: CallContext, asset_targets: list[dict[str, Any]], paper_refs: list[PaperRef]
) -> None:
    """Indexes targets, writes each document's title/pages/tags/summary, and shows the card."""
    outcome = await execute_index(ctx, asset_targets, paper_refs)
    if outcome is None or ctx.cancelled.is_set():
        return
    if not outcome.indexed:
        ctx.write(skipped_only_reply(outcome.skipped))
        return
    ctx.write(index_reply(outcome))
    docs = [component_doc(doc, reason=None) for doc in outcome.indexed]
    await show_library_component(ctx, "index", outcome.total_count, docs)


async def execute_index(
    ctx: CallContext, asset_targets: list[dict[str, Any]], paper_refs: list[PaperRef]
) -> IndexOutcome | None:
    """Downloads OA PDFs, runs Ai2 remote OCR, summarizes, and persists records to the library."""
    pending: list[_PendingPdf] = []
    skipped: list[SkippedItem] = []

    async with httpx.AsyncClient() as client:
        if paper_refs:
            await _download_paper_refs(ctx, paper_refs, client, pending, skipped)
            if ctx.cancelled.is_set():
                return None
        if asset_targets:
            await _load_asset_pdfs(ctx, asset_targets, pending, skipped)
            if ctx.cancelled.is_set():
                return None
        if not pending:
            return IndexOutcome([], 0, "", skipped)

        require_model(ctx)
        token = await ai2_token(ctx)
        indexed, total_count, truncated_names = await _extract_and_index(
            ctx, pending, token, client, skipped
        )
        if ctx.cancelled.is_set():
            return None

    truncated_note = (
        f"Note: only the first {MAX_OCR_PAGES} pages were extracted from "
        f"{', '.join(truncated_names)}."
        if truncated_names
        else ""
    )
    return IndexOutcome(indexed, total_count, truncated_note, skipped)


def is_pdf_asset(asset: dict[str, Any]) -> bool:
    media = str(asset.get("media_type") or "").lower()
    name = str(asset.get("name") or "").lower()
    return media == "application/pdf" or name.endswith(".pdf")


async def discover_targets(
    ctx: CallContext, text: str
) -> tuple[list[dict[str, Any]], list[PaperRef]]:
    """Finds PDF Assets and open-access paper references in priority order."""
    results = await ctx.results()
    assets = results.get("assets") or []
    by_id = {str(a["id"]): a for a in assets if a.get("id")}

    asset_targets = _message_pdf_assets(ctx, assets, by_id)
    paper_refs = extract_paper_references(text)

    if not asset_targets and not paper_refs:
        paper_refs = await _component_paper_refs(ctx, results.get("components") or [], text)
    if not asset_targets and not paper_refs:
        asset_targets = _conversation_pdf_assets(assets, text)
    if not asset_targets and not paper_refs:
        paper_refs = extract_quoted_titles(text) or _plain_title_ref(text)
    return asset_targets, paper_refs


def attached_pdf_assets(
    ctx: CallContext, assets: list[dict[str, Any]], by_id: dict[str, dict[str, Any]]
) -> list[dict[str, Any]]:
    found: list[dict[str, Any]] = []
    seen: set[str] = set()

    def add(asset: dict[str, Any] | None) -> None:
        if asset is None or not is_pdf_asset(asset):
            return
        aid = str(asset.get("id") or "")
        if aid and aid not in seen:
            seen.add(aid)
            found.append(asset)

    for asset in assets:
        if asset.get("current"):
            add(asset)
    for attachment in ctx.message.get("attachments") or []:
        aid = (
            attachment
            if isinstance(attachment, str)
            else str(attachment.get("id") or attachment.get("asset_id") or "")
            if isinstance(attachment, dict)
            else ""
        )
        add(by_id.get(aid))
    return found


def referenced_pdf_assets(
    ctx: CallContext, by_id: dict[str, dict[str, Any]], *, exclude: set[str]
) -> list[dict[str, Any]]:
    found: list[dict[str, Any]] = []
    seen = set(exclude)
    for item in ctx.message.get("text_components") or []:
        if not isinstance(item, dict) or item.get("kind") != "asset":
            continue
        asset = by_id.get(str(item.get("id") or ""))
        if asset is None or not is_pdf_asset(asset):
            continue
        aid = str(asset.get("id") or "")
        if aid and aid not in seen:
            seen.add(aid)
            found.append(asset)
    return found


def _message_pdf_assets(
    ctx: CallContext, assets: list[dict[str, Any]], by_id: dict[str, dict[str, Any]]
) -> list[dict[str, Any]]:
    attached = attached_pdf_assets(ctx, assets, by_id)
    seen = {str(a["id"]) for a in attached}
    found = [*attached, *referenced_pdf_assets(ctx, by_id, exclude=seen)]
    seen.update(str(a["id"]) for a in found)
    if ctx.file:
        picked = by_id.get(str(ctx.file.get("asset_id") or ""))
        if picked is not None and is_pdf_asset(picked) and str(picked["id"]) not in seen:
            found.append(picked)
    return found


async def _component_paper_refs(
    ctx: CallContext, components: list[dict[str, Any]], text: str
) -> list[PaperRef]:
    picked_id = str((ctx.picked_component or {}).get("component_id") or "")
    paper_components = [c for c in components if c.get("kind") == "paper-sources"]
    if not paper_components:
        return []
    target = next((c for c in paper_components if str(c.get("id")) == picked_id), None)
    if target is None and PAPER_REF_HINT_RE.search(text):
        target = paper_components[0]
    if target is None:
        return []
    try:
        comp = await ctx.read_component(str(target["id"]))
        source_id = comp.get("source_asset_id")
        if not source_id:
            return []
        raw = await ctx.read_asset(str(source_id))
        parsed = json.loads(raw.decode("utf-8"))
    except TraitError, ValueError, UnicodeDecodeError:
        return []
    papers = parsed.get("papers") if isinstance(parsed, dict) else None
    if not isinstance(papers, list) or not papers:
        return []
    selected = _select_component_papers(papers, text)
    return [ref for paper in selected if (ref := paper_ref_from_source(paper)) is not None]


def _select_component_papers(papers: list[Any], text: str) -> list[dict[str, Any]]:
    dict_papers = [p for p in papers if isinstance(p, dict)]
    numbers = [int(m.group(1)) for m in PAPER_NUMBER_RE.finditer(text)]
    if numbers:
        chosen = []
        seen: set[int] = set()
        for num in numbers:
            if 1 <= num <= len(dict_papers) and num not in seen:
                seen.add(num)
                chosen.append(dict_papers[num - 1])
        if chosen:
            return chosen[:MAX_COMPONENT_PAPERS]
    return dict_papers[:MAX_COMPONENT_PAPERS]


def _conversation_pdf_assets(assets: list[dict[str, Any]], text: str) -> list[dict[str, Any]]:
    visible = [a for a in assets if not a.get("hidden") and is_pdf_asset(a)]
    if not visible:
        return []
    lowered = text.lower()
    named = [a for a in visible if str(a.get("name") or "").lower() in lowered]
    if named:
        return named[:MAX_BATCH_PDFS]
    if extract_quoted_titles(text):
        return []
    if PLURAL_PDF_HINT_RE.search(text):
        return visible[:MAX_BATCH_PDFS]
    return [visible[0]]


def _plain_title_ref(text: str) -> list[PaperRef]:
    cleaned = " ".join(TITLE_BOILERPLATE_RE.sub(" ", text).split()).strip(" .,:;?!'\"")
    if len(cleaned.split()) >= 3 and len(cleaned) >= 12:
        return [PaperRef(kind="title", value=cleaned, label=cleaned, title=cleaned)]
    return []


async def _download_paper_refs(
    ctx: CallContext,
    refs: list[PaperRef],
    client: httpx.AsyncClient,
    pending: list[_PendingPdf],
    skipped: list[SkippedItem],
) -> None:
    for ref in refs:
        if ctx.cancelled.is_set():
            return
        ctx.progress(f"Looking up {ref.label}…")
        result = await fetch_open_access_pdf(ref, client, cancelled=ctx.cancelled)
        if ctx.cancelled.is_set():
            return
        if result.status != "downloaded" or result.data is None or not result.filename:
            skipped.append(SkippedItem(result.query, result.status, result.detail))
            continue
        try:
            saved = await save_file(ctx, result.filename, "application/pdf", result.data, False)
        except ToolError as error:
            skipped.append(SkippedItem(result.query, "fetch_failed", str(error)))
            continue
        ctx.logic("action", f"Downloaded open-access PDF {saved['name']}")
        pending.append(
            _PendingPdf(
                asset_id=saved["asset_id"],
                asset_name=saved["name"],
                data=result.data,
                doi=result.doi,
                source_url=result.source_url,
                fallback_title=result.title,
            )
        )


async def _load_asset_pdfs(
    ctx: CallContext,
    assets: list[dict[str, Any]],
    pending: list[_PendingPdf],
    skipped: list[SkippedItem],
) -> None:
    seen_ids = {item.asset_id for item in pending}
    for asset in assets:
        if ctx.cancelled.is_set():
            return
        asset_id = str(asset.get("id") or "")
        asset_name = str(asset.get("name") or "document.pdf")
        if not asset_id or asset_id in seen_ids:
            continue
        seen_ids.add(asset_id)
        ctx.progress(f"Reading {asset_name}…")
        data = await ctx.read_asset(asset_id)
        if not is_pdf_bytes(data):
            skipped.append(
                SkippedItem(asset_name, "invalid_pdf", "File does not appear to be a valid PDF.")
            )
            continue
        pending.append(_PendingPdf(asset_id=asset_id, asset_name=asset_name, data=data))


async def _extract_and_index(
    ctx: CallContext,
    pending: list[_PendingPdf],
    token: str,
    client: httpx.AsyncClient,
    skipped: list[SkippedItem],
) -> tuple[list[dict[str, Any]], int, list[str]]:
    indexed: list[dict[str, Any]] = []
    truncated_names: list[str] = []
    total_count = 0

    for item in pending:
        if ctx.cancelled.is_set():
            return indexed, total_count, truncated_names
        ocr = await extract_pdf_markdown(ctx, item.data, item.asset_name, token, client)
        if ocr is None or ctx.cancelled.is_set():
            return indexed, total_count, truncated_names
        ctx.logic(
            "action", f"Extracted text from {item.asset_name} ({plural(ocr.page_count, 'page')})"
        )
        if ocr.truncated:
            truncated_names.append(item.asset_name)
        if not ocr.markdown.strip():
            skipped.append(
                SkippedItem(
                    item.asset_name, "empty_ocr", "No readable text was extracted from this PDF."
                )
            )
            continue

        extracted_asset_id = await _save_extracted_markdown(ctx, item.asset_name, ocr.markdown)
        ctx.progress(f"Summarizing {item.asset_name}…")
        meta = await _summarize_document(ctx, item.asset_name, ocr.markdown, item.fallback_title)
        if ctx.cancelled.is_set():
            return indexed, total_count, truncated_names

        added = await ctx.library_add(
            item.asset_id,
            meta.title,
            meta.summary,
            meta.tags,
            extracted_asset_id=extracted_asset_id,
            source_url=item.source_url,
            doi=item.doi,
            page_count=ocr.page_count or None,
        )
        doc = added.get("document") or {}
        total_count = int(added.get("total_count") or len(indexed) + 1)
        ctx.logic("action", f'Indexed "{doc.get("title") or meta.title}" ({item.asset_name})')
        indexed.append(doc)

    return indexed, total_count, truncated_names


async def _save_extracted_markdown(ctx: CallContext, asset_name: str, markdown: str) -> str | None:
    name = f"{PurePosixPath(asset_name).stem or 'document'}_extracted.md"
    try:
        saved = await save_file(ctx, name, "text/markdown", markdown.encode("utf-8"), hidden=True)
        return str(saved["asset_id"])
    except ToolError as error:
        print(
            f"[pdf-library] could not save extracted Markdown for {asset_name}: {error}",
            file=sys.stderr,
            flush=True,
        )
        return None


def _excerpt_for_summary(markdown: str) -> str:
    if len(markdown) <= SUMMARY_HEAD_CHARS + SUMMARY_TAIL_CHARS:
        return markdown
    head = markdown[:SUMMARY_HEAD_CHARS].rstrip()
    tail = markdown[-SUMMARY_TAIL_CHARS:].lstrip()
    return f"{head}\n\n[... middle section omitted for length ...]\n\n{tail}"


async def _summarize_document(
    ctx: CallContext, asset_name: str, markdown: str, fallback_title: str | None
) -> DocumentMetadata:
    excerpt = _excerpt_for_summary(markdown)
    system = (
        "You summarize PDF documents for a scientist's searchable Project library. "
        "Base the title, summary, and tags strictly on the extracted text; never invent findings "
        "or details not present in the text."
    )
    human = (
        f"File name: {asset_name}\n"
        + (f"Known paper title: {fallback_title}\n" if fallback_title else "")
        + f"\nExtracted text:\n{excerpt}"
    )
    turns = [("system", system), ("human", human)]
    try:
        answer = await ask_structured(ctx, DocumentMetadata, turns)
    except TraitError as error:
        if error.code != "tools_unsupported":
            raise
        answer = await _plain_summary_fallback(ctx, turns, asset_name, fallback_title, excerpt)
    if isinstance(answer, DocumentMetadata):
        return _clean_metadata(answer, asset_name, fallback_title, excerpt)
    return _fallback_metadata(asset_name, fallback_title, excerpt)


async def _plain_summary_fallback(
    ctx: CallContext,
    turns: list[tuple[str, str]],
    asset_name: str,
    fallback_title: str | None,
    excerpt: str,
) -> DocumentMetadata | None:
    model = require_model(ctx)
    key = await ctx.secret(model.provider)
    messages = [
        SystemMessage(
            turns[0][1]
            + ' Reply with a JSON object only: {"title": "...", "summary": "...", "tags": ["..."]}.'
        ),
        HumanMessage(turns[1][1]),
    ]
    chunks: list[str] = []
    try:
        await reported_stream(chat_model(model, key.reveal()), messages, chunks.append, ctx, model)
    except TraitError:
        raise
    except Exception as error:
        log_error(error, model, key.reveal())
        raise provider_error(error, model) from None

    raw = "".join(chunks).strip()
    if parsed := parse_json_object(raw):
        return DocumentMetadata(
            title=str(parsed.get("title") or ""),
            summary=str(parsed.get("summary") or ""),
            tags=[str(t) for t in parsed.get("tags") or []]
            if isinstance(parsed.get("tags"), list)
            else [],
        )
    if raw:
        return DocumentMetadata(
            title=fallback_title or _title_from_filename(asset_name), summary=raw[:1500], tags=[]
        )
    return _fallback_metadata(asset_name, fallback_title, excerpt)


def _clean_metadata(
    meta: DocumentMetadata, asset_name: str, fallback_title: str | None, excerpt: str
) -> DocumentMetadata:
    title = " ".join(meta.title.split()) or fallback_title or _title_from_filename(asset_name)
    summary = " ".join(meta.summary.split()) or _excerpt_summary(excerpt)
    return DocumentMetadata(title=title, summary=summary, tags=_normalize_tags(meta.tags))


def _fallback_metadata(
    asset_name: str, fallback_title: str | None, excerpt: str
) -> DocumentMetadata:
    return DocumentMetadata(
        title=fallback_title or _title_from_filename(asset_name),
        summary=_excerpt_summary(excerpt),
        tags=[],
    )


def _normalize_tags(tags: list[str]) -> list[str]:
    cleaned: list[str] = []
    seen: set[str] = set()
    for raw in tags:
        tag = " ".join(str(raw).lower().split()).strip("#,.;:")
        if tag and tag not in seen:
            seen.add(tag)
            cleaned.append(tag)
            if len(cleaned) >= MAX_TAGS:
                break
    return cleaned


def _title_from_filename(asset_name: str) -> str:
    stem = PurePosixPath(asset_name).stem
    return " ".join(re.sub(r"[_-]+", " ", stem).split()) or asset_name


def _excerpt_summary(excerpt: str) -> str:
    text = " ".join(excerpt.split())
    return text[:600].rstrip() + ("…" if len(text) > 600 else "")
