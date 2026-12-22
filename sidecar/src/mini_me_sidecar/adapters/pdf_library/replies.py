"""Shared formatting, preview construction, and component emission for the PDF library."""

import json
import re
from collections.abc import Sequence
from dataclasses import dataclass
from typing import Any, Literal

from mini_me_sidecar.adapters.base import component_or_text
from mini_me_sidecar.context import CallContext
from mini_me_sidecar.tools.components import show_results

CODE_FENCE_RE = re.compile(r"```(?:json)?\s*(.*?)\s*```", re.DOTALL | re.IGNORECASE)


@dataclass(frozen=True)
class SkippedItem:
    label: str
    status: str
    detail: str


@dataclass(frozen=True)
class IndexOutcome:
    indexed: list[dict[str, Any]]
    total_count: int
    truncated_note: str
    skipped: list[SkippedItem]


def component_doc(doc: dict[str, Any], *, reason: str | None) -> dict[str, Any]:
    """One document entry matching the `library-documents` v1 preview contract."""
    return {
        "id": str(doc.get("id") or ""),
        "title": str(doc.get("title") or "Untitled"),
        "summary": str(doc.get("summary") or ""),
        "tags": [str(tag) for tag in (doc.get("tags") or [])],
        "asset_id": str(doc.get("asset_id") or ""),
        "asset_name": str(doc.get("asset_name") or ""),
        "page_count": doc.get("page_count"),
        "doi": doc.get("doi"),
        "source_url": doc.get("source_url"),
        "reason": reason,
    }


def documents_markdown(documents: list[dict[str, Any]]) -> str:
    """Plain Markdown fallback when the `library-documents` component is refused."""
    lines: list[str] = []
    for number, doc in enumerate(documents, start=1):
        meta = [
            plural(doc["page_count"], "page") if doc.get("page_count") else "",
            f"DOI: {doc['doi']}" if doc.get("doi") else "",
            doc.get("asset_name") or "",
        ]
        details = ", ".join(item for item in meta if item)
        heading = f"{number}. **{doc['title']}**"
        lines.append(heading + (f" ({details})" if details else ""))
        if doc.get("reason"):
            lines.append(f"   {doc['reason']}")
        if doc.get("summary"):
            lines.append(f"   {doc['summary']}")
        if doc.get("tags"):
            lines.append(f"   Tags: {', '.join(doc['tags'])}")
    return "\n".join(lines)


async def show_library_component(
    ctx: CallContext,
    action: Literal["index", "search", "list"],
    total_count: int,
    documents: list[dict[str, Any]],
    *,
    query: str | None = None,
) -> None:
    """Emits a `library-documents` v1 Interactive Component, falling back to Markdown if refused."""
    preview = {
        "action": action,
        "total_count": total_count,
        "query": query,
        "documents": documents,
    }
    fallback = documents_markdown(documents)
    await component_or_text(
        ctx,
        lambda: show_results(
            ctx, "library-documents", "library-documents.json", preview, preview, fallback
        ),
        fallback,
        "pdf-library",
    )


def index_reply(outcome: IndexOutcome) -> str:
    header = (
        f"Indexed {plural(len(outcome.indexed), 'PDF')} "
        f"({outcome.total_count:,} in the Project library)."
    )
    parts = [header, *(_format_indexed_doc(doc) for doc in outcome.indexed)]
    if outcome.truncated_note:
        parts.append(outcome.truncated_note)
    if outcome.skipped:
        parts.append(skipped_notes(outcome.skipped))
    return "\n\n".join(parts)


def brief_index_note(outcome: IndexOutcome) -> str:
    if len(outcome.indexed) == 1:
        doc = outcome.indexed[0]
        details = _doc_details(doc)
        line = f"Indexed **{doc.get('title') or 'Untitled'}**" + (
            f" ({details})." if details else "."
        )
    else:
        line = (
            f"Indexed {plural(len(outcome.indexed), 'PDF')} "
            f"({outcome.total_count:,} in the Project library)."
        )
    notes = [line]
    if outcome.truncated_note:
        notes.append(outcome.truncated_note)
    if outcome.skipped:
        notes.append(skipped_notes(outcome.skipped))
    return "\n\n".join(notes)


def _doc_details(doc: dict[str, Any]) -> str:
    meta = [
        plural(int(doc["page_count"]), "page") if doc.get("page_count") else "",
        str(doc.get("asset_name") or ""),
    ]
    return ", ".join(item for item in meta if item)


def _format_indexed_doc(doc: dict[str, Any]) -> str:
    title = str(doc.get("title") or "Untitled")
    details = _doc_details(doc)
    lines = [f"**{title}**" + (f" ({details})" if details else "")]
    if summary := str(doc.get("summary") or "").strip():
        lines.append(summary)
    tags = [str(tag) for tag in (doc.get("tags") or []) if tag]
    if tags:
        lines.append(f"Tags: {', '.join(tags)}")
    return "\n".join(lines)


def no_targets_reply() -> str:
    return (
        "I couldn't find any PDFs or paper references to index. Attach a PDF, mention "
        "one with `#`, or share a DOI, arXiv ID, or paper title."
    )


def skipped_only_reply(skipped: list[SkippedItem]) -> str:
    return "No PDFs were added to the Project library.\n\n" + skipped_notes(skipped)


def skipped_notes(skipped: list[SkippedItem]) -> str:
    lines: list[str] = []
    for item in skipped:
        if item.status == "no_oa":
            lines.append(
                f"- **{item.label}**: {item.detail} Please upload the PDF directly if you have it."
            )
        else:
            lines.append(f"- **{item.label}**: {item.detail}")
    return "\n".join(lines)


def empty_library_reply() -> str:
    return (
        "This Project's PDF library has no indexed documents yet. Attach a PDF, mention one "
        "with `#`, or share a DOI, arXiv ID, or paper title and ask me to index it."
    )


def parse_json_object(raw: str) -> dict[str, Any] | None:
    if not raw:
        return None
    fenced = CODE_FENCE_RE.search(raw)
    try:
        parsed = json.loads(fenced.group(1) if fenced else raw)
    except ValueError:
        return None
    return parsed if isinstance(parsed, dict) else None


def short_query(query: str, limit: int = 200) -> str:
    collapsed = " ".join(query.split())
    if len(collapsed) <= limit:
        return collapsed
    return collapsed[: limit - 1].rstrip() + "…"


def plural(count: int, singular: str) -> str:
    return f"{count:,} {singular if count == 1 else singular + 's'}"


def listed(items: Sequence[str]) -> str:
    if not items:
        return ""
    return ", ".join(items[:-1]) + (" and " if len(items) > 1 else "") + items[-1]
