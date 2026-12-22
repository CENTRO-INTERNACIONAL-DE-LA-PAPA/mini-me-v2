"""Hybrid semantic search, full-text grounded streaming, and `SearchLibrary` (`pdf-search`)."""

import re
import sys
from collections.abc import Sequence
from typing import Any

from langchain_core.messages import HumanMessage, SystemMessage
from pydantic import BaseModel, Field

from mini_me_sidecar.adapters.base import Adapter, AdapterInfo, require_model
from mini_me_sidecar.adapters.pdf_library.replies import (
    component_doc,
    empty_library_reply,
    listed,
    plural,
    short_query,
    show_library_component,
)
from mini_me_sidecar.adapters.pdf_library.sections import (
    MAX_FULLTEXT_DOCS,
    DocumentText,
    build_fulltext_context,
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

FTS_LIMIT = 30
RECENT_LIMIT = 40
LIST_LIMIT = 50
MAX_CANDIDATES = 50
CATALOG_SUMMARY_CHARS = 600

LIST_INTENT_PATTERNS = (
    re.compile(
        r"^(?:list|show|view|display)\s+(?:all\s+)?(?:my\s+|the\s+|this\s+project'?s?\s+)?"
        r"(?:indexed\s+)?(?:pdf\s+)?(?:library|pdfs|papers|documents|sources)(?:\s+please)?[.?!]?$",
        re.IGNORECASE,
    ),
    re.compile(
        r"^what(?:'s|\s+is|\s+are)?\s+(?:in\s+)?(?:my\s+|the\s+|this\s+project'?s?\s+)?"
        r"(?:pdf\s+)?library[.?!]?$",
        re.IGNORECASE,
    ),
    re.compile(
        r"^what\s+(?:pdfs|papers|documents|sources)\s+"
        r"(?:do\s+i\s+have|are\s+(?:indexed|in\s+(?:my\s+|the\s+)?(?:pdf\s+)?library))[.?!]?$",
        re.IGNORECASE,
    ),
    re.compile(r"^(?:my\s+)?(?:pdf\s+)?library[.?!]?$", re.IGNORECASE),
    re.compile(
        r"^(?:lista|listar|muestra|mostrar|muéstrame|muestrame|ver|enseña|ensena|enseñame|"
        r"ensename)\s+(?:todos\s+)?(?:los\s+|las\s+|mis\s+|mi\s+|la\s+)?"
        r"(?:biblioteca(?:\s+de\s+pdfs?)?|pdfs?|papers?|documentos?|fuentes?)"
        r"(?:\s+indexad[oa]s?)?(?:\s+por\s+favor)?[.?!]?$",
        re.IGNORECASE,
    ),
    re.compile(
        r"^[¿]?(?:qué|que)\s+(?:hay\s+en\s+(?:mi|la)\s+biblioteca(?:\s+de\s+pdfs?)?|"
        r"(?:pdfs?|papers?|documentos?|fuentes?)\s+(?:tengo|hay(?:\s+indexad[oa]s?)?"
        r"(?:\s+en\s+(?:mi|la)\s+biblioteca)?|est[áa]n\s+indexad[oa]s?))[.?!]?$",
        re.IGNORECASE,
    ),
    re.compile(
        r"^(?:mi\s+biblioteca(?:\s+de\s+pdfs?)?|mis\s+(?:pdfs?|papers?|documentos?))[.?!]?$",
        re.IGNORECASE,
    ),
)


class RankedMatch(BaseModel):
    """One library document matching the user's query."""

    id: str = Field(description="Exact document ID copied from the catalog.")
    reason: str = Field(
        description="One concise sentence explaining why this document answers the user's query."
    )


class LibraryRanking(BaseModel):
    """Semantic ranking of library documents for a user query."""

    matches: list[RankedMatch] = Field(
        default_factory=list,
        description="Relevant documents ordered from most to least relevant.",
    )
    answer: str = Field(
        default="",
        description="A brief 1 to 3 sentence answer grounded only in the matched documents.",
    )


class SearchLibrary(Adapter):
    info = AdapterInfo(id="pdf-search", providers=tuple(PROVIDER_NAMES))

    async def run(self, ctx: CallContext, input: dict[str, Any]) -> None:
        query = str(input.get("text", "")).strip()
        if is_list_intent(query):
            await run_list(ctx)
            return
        await run_search(ctx, query)


def is_list_intent(query: str) -> bool:
    return not query or any(pattern.match(query) for pattern in LIST_INTENT_PATTERNS)


async def run_list(ctx: CallContext) -> None:
    """Lists indexed PDFs directly from the Rust core with zero LLM calls."""
    ctx.progress("Listing Project PDF library…")
    listed_result = await ctx.library_list(limit=LIST_LIMIT)
    docs = listed_result.get("documents") or []
    total_count = int(listed_result.get("total_count") or len(docs))
    ctx.logic("action", f"Listed Project PDF library ({plural(total_count, 'document')})")
    if total_count == 0 or not docs:
        ctx.write(empty_library_reply())
        return
    ctx.write(f"Your Project PDF library has {plural(total_count, 'indexed document')}.")
    preview_docs = [component_doc(doc, reason=None) for doc in docs]
    await show_library_component(ctx, "list", total_count, preview_docs)


async def run_search(
    ctx: CallContext, query: str, *, fallback_docs: Sequence[dict[str, Any]] = ()
) -> None:
    """Runs hybrid FTS5 + semantic ranking, reads extracted full text, streams a grounded answer,
    and shows the `library-documents` v1 card."""
    ctx.progress("Searching Project PDF library…")
    fts = await ctx.library_search(query, limit=FTS_LIMIT)
    recent = await ctx.library_list(limit=RECENT_LIMIT)
    fts_docs = fts.get("documents") or []
    candidates = _merge_candidates(
        fts_docs, [*fallback_docs, *(recent.get("documents") or [])], MAX_CANDIDATES
    )
    total_count = int(recent.get("total_count") or fts.get("total_count") or len(candidates))

    shown_query = short_query(query)
    if total_count == 0 or not candidates:
        ctx.logic("action", f'Searched Project PDF library for "{shown_query}" (library is empty)')
        ctx.write(empty_library_reply())
        return

    ctx.progress("Ranking matching PDFs…")
    fallback_pool = fts_docs or list(fallback_docs)
    matched_docs, ranking_answer = await _rank_candidates(ctx, query, candidates, fallback_pool)
    if ctx.cancelled.is_set():
        return

    match_label = f"{len(matched_docs):,} {'match' if len(matched_docs) == 1 else 'matches'}"
    ctx.logic("action", f'Searched Project PDF library for "{shown_query}" ({match_label})')
    if not matched_docs:
        ctx.write(
            f"I searched {plural(total_count, 'document')} in this Project's PDF library for "
            f'"{shown_query}", but found no matching documents.'
        )
        return

    by_id = {str(doc["id"]): doc for doc in candidates if doc.get("id")}
    loaded_texts, read_names = await _load_extracted_texts(ctx, matched_docs, by_id)
    if ctx.cancelled.is_set():
        return
    if read_names:
        ctx.logic("action", f"Read extracted full text of {listed(read_names)}")

    wrote = await _stream_grounded_answer(ctx, query, loaded_texts)
    if ctx.cancelled.is_set():
        return
    if not wrote:
        ctx.write(
            ranking_answer
            or f"Found {plural(len(matched_docs), 'matching document')} in your Project PDF "
            f"library ({total_count:,} total)."
        )
    await show_library_component(ctx, "search", total_count, matched_docs, query=query)


def _merge_candidates(
    fts_docs: Sequence[dict[str, Any]], list_docs: Sequence[dict[str, Any]], limit: int
) -> list[dict[str, Any]]:
    merged: list[dict[str, Any]] = []
    seen: set[str] = set()
    for doc in (*fts_docs, *list_docs):
        doc_id = str(doc.get("id") or "")
        if doc_id and doc_id not in seen:
            seen.add(doc_id)
            merged.append(doc)
            if len(merged) >= limit:
                break
    return merged


async def _rank_candidates(
    ctx: CallContext,
    query: str,
    candidates: list[dict[str, Any]],
    fallback_docs: list[dict[str, Any]],
) -> tuple[list[dict[str, Any]], str]:
    """Ranks `candidates` with the configured model, filtering hallucinated IDs and falling back
    to `fallback_docs` if structured output fails or yields only invalid IDs."""
    by_id = {str(doc["id"]): doc for doc in candidates if doc.get("id")}
    system = (
        "You search a scientist's Project PDF library. Select only documents from the catalog "
        "that genuinely help answer the user's question, ordered from most to least relevant. "
        "Copy each document ID verbatim from the catalog. Never invent document IDs or claims "
        "not supported by the catalog. If no document matches, return an empty matches list."
    )
    human = f"Query: {query}\n\nLibrary catalog:\n{_format_catalog(candidates)}"

    try:
        ranking = await ask_structured(ctx, LibraryRanking, [("system", system), ("human", human)])
    except TraitError as error:
        if error.code != "tools_unsupported":
            raise
        ranking = None

    if not isinstance(ranking, LibraryRanking):
        return [component_doc(doc, reason=None) for doc in fallback_docs], ""

    valid_docs: list[dict[str, Any]] = []
    seen_ids: set[str] = set()
    for match in ranking.matches:
        doc_id = str(match.id or "").strip()
        if doc_id in by_id and doc_id not in seen_ids:
            seen_ids.add(doc_id)
            reason = " ".join(str(match.reason or "").split()) or None
            valid_docs.append(component_doc(by_id[doc_id], reason=reason))

    if ranking.matches and not valid_docs:
        return [component_doc(doc, reason=None) for doc in fallback_docs], ""

    answer = " ".join(str(ranking.answer or "").split()) if valid_docs else ""
    return valid_docs, answer


def _format_catalog(candidates: list[dict[str, Any]]) -> str:
    entries: list[str] = []
    for doc in candidates:
        summary = " ".join(str(doc.get("summary") or "").split())
        if len(summary) > CATALOG_SUMMARY_CHARS:
            summary = summary[: CATALOG_SUMMARY_CHARS - 1].rstrip() + "…"
        tags = ", ".join(str(t) for t in (doc.get("tags") or []))
        lines = [
            f"- ID: {doc.get('id')}",
            f"  Title: {doc.get('title')}",
            f"  File: {doc.get('asset_name') or ''}",
        ]
        if tags:
            lines.append(f"  Tags: {tags}")
        lines.append(f"  Summary: {summary}")
        entries.append("\n".join(lines))
    return "\n".join(entries)


async def _load_extracted_texts(
    ctx: CallContext, matched_docs: list[dict[str, Any]], by_id: dict[str, dict[str, Any]]
) -> tuple[list[DocumentText], list[str]]:
    """Reads extracted Markdown Assets for up to `MAX_FULLTEXT_DOCS` matched documents, falling
    back gracefully to catalog summaries when missing or unreadable."""
    loaded: list[DocumentText] = []
    read_names: list[str] = []

    for doc in matched_docs[:MAX_FULLTEXT_DOCS]:
        if ctx.cancelled.is_set():
            break
        raw_doc = by_id.get(doc["id"]) or {}
        extracted_id = str(raw_doc.get("extracted_asset_id") or "")
        asset_name = doc.get("asset_name") or doc.get("title") or "PDF"
        markdown: str | None = None
        if extracted_id:
            ctx.progress(f"Reading extracted text of {asset_name}…")
            try:
                decoded = (await ctx.read_asset(extracted_id)).decode("utf-8", errors="replace")
                if decoded.strip():
                    markdown = decoded.strip()
                    read_names.append(asset_name)
            except TraitError as error:
                print(
                    f"[pdf-library] could not read extracted text for {asset_name}: {error}",
                    file=sys.stderr,
                    flush=True,
                )
        loaded.append(
            DocumentText(
                title=doc["title"],
                asset_name=doc.get("asset_name") or "",
                markdown=markdown,
                summary=doc.get("summary") or "",
            )
        )
    return loaded, read_names


async def _stream_grounded_answer(
    ctx: CallContext, query: str, loaded_texts: list[DocumentText]
) -> bool:
    """Streams a detailed, excerpt-grounded answer in the user's language; returns whether any
    text was written."""
    if ctx.model is None or not ctx.model.model:
        return False
    model = require_model(ctx)
    key = await ctx.secret(model.provider)
    context_block = build_fulltext_context(loaded_texts, query)
    system = (
        "You are PDF Librarian answering a scientist's question strictly from the extracted text "
        "of PDFs in their Project library. Reply in the same language as the user's question "
        "(for example, Spanish if asked in Spanish, English if asked in English). Start directly "
        "with your answer, without restating the request. Cite exact section details, methods, "
        "figures, and percentages present in the excerpts, and render mathematical formulas or "
        "equations in LaTeX ($...$ inline, $$...$$ for display equations) when present. Never "
        "invent numbers, equations, or claims not supported by the excerpts; if a specific detail "
        "is not present in the provided excerpts, say so honestly."
    )
    messages = [
        SystemMessage(system),
        HumanMessage(f"Question: {query}\n\nRelevant document excerpts:\n\n{context_block}"),
    ]

    ctx.progress("Writing grounded answer…")
    try:
        streamed = await reported_stream(
            chat_model(model, key.reveal()), messages, ctx.write, ctx, model
        )
    except TraitError:
        raise
    except Exception as error:
        log_error(error, model, key.reveal())
        raise provider_error(error, model) from None
    return streamed.wrote
