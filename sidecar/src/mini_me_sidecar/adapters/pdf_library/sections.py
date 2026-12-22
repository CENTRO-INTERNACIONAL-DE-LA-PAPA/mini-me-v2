"""Heading-aware Markdown section extraction for full-text grounded PDF answers."""

import re
import unicodedata
from collections.abc import Sequence
from dataclasses import dataclass

FULLTEXT_BUDGET_CHARS = 24_000
MAX_SECTION_CHARS = 4_000
MAX_FULLTEXT_DOCS = 3
MIN_TAIL_CHARS = 400

HEADING_RE = re.compile(r"^(#{1,6})\s+(.+?)\s*#*\s*$")
FENCE_RE = re.compile(r"^\s*(```|~~~)")
QUOTED_PHRASE_RE = re.compile(r'["“]([^"”]{3,160})["”]')
WORD_RE = re.compile(r"[a-z0-9]+")

# Short English and Spanish filler words ignored when scoring section relevance.
STOP_WORDS = frozenset(
    (
        "the and for are but not you all can had her was one our out has his how its may who "
        "did get use what when where which with from this that they them their have been were "
        "will would could should about into over does tell explain describe show give paper "
        "papers pdf pdfs document documents section article que del los las una uno unos unas "
        "con por para como sobre esta este esto estos estas ese esa eso son fue hay mas pero "
        "sin sus mis tus cual cuales donde cuando quien explica explicame dime dice dicen habla "
        "hablan seccion articulo documento documentos guarda guardar indexa indexar biblioteca"
    ).split()
)


@dataclass(frozen=True)
class SectionChunk:
    order: int
    heading: str
    text: str


@dataclass(frozen=True)
class DocumentText:
    title: str
    asset_name: str
    markdown: str | None
    summary: str


def _fold(text: str) -> str:
    """Lowercases and strips combining diacritics so Spanish and English terms match cleanly."""
    decomposed = unicodedata.normalize("NFKD", text)
    return "".join(ch for ch in decomposed if unicodedata.category(ch) != "Mn").lower()


def _words(text: str) -> list[str]:
    return [w for w in WORD_RE.findall(_fold(text)) if len(w) >= 2]


def _query_signals(query: str) -> tuple[list[str], list[str]]:
    """Extracts normalized quoted phrases and distinct content terms from `query`."""
    phrases = list(
        dict.fromkeys(
            phrase
            for match in QUOTED_PHRASE_RE.finditer(query)
            if (phrase := " ".join(_words(match.group(1))))
        )
    )
    all_words = _words(query)
    terms = list(dict.fromkeys(w for w in all_words if w not in STOP_WORDS))
    if not terms:
        terms = list(dict.fromkeys(all_words))
    return phrases, terms


def split_markdown_sections(markdown: str) -> list[SectionChunk]:
    """Splits Markdown by headings into bounded chunks, preserving heading breadcrumbs and
    keeping fenced code or display-math blocks intact."""
    chunks: list[SectionChunk] = []
    for heading, body in _collect_heading_sections(markdown):
        text = body.strip()
        if not text:
            continue
        for piece in _split_long_section(text, MAX_SECTION_CHARS):
            chunks.append(SectionChunk(order=len(chunks), heading=heading, text=piece))
    return chunks


def _collect_heading_sections(markdown: str) -> list[tuple[str, str]]:
    sections: list[tuple[str, str]] = []
    stack: list[tuple[int, str]] = []
    current_heading = ""
    current_lines: list[str] = []
    in_fence = False

    for line in markdown.splitlines():
        if FENCE_RE.match(line):
            in_fence = not in_fence
            current_lines.append(line)
            continue
        match = None if in_fence else HEADING_RE.match(line)
        if match:
            if current_lines:
                sections.append((current_heading, "\n".join(current_lines)))
            level = len(match.group(1))
            title = " ".join(match.group(2).split())
            while stack and stack[-1][0] >= level:
                stack.pop()
            stack.append((level, title))
            current_heading = " > ".join(item[1] for item in stack)
            current_lines = [line]
        else:
            current_lines.append(line)

    if current_lines:
        sections.append((current_heading, "\n".join(current_lines)))
    return sections


def _split_long_section(text: str, max_chars: int) -> list[str]:
    if len(text) <= max_chars:
        return [text]
    pieces: list[str] = []
    current: list[str] = []
    current_len = 0

    for block in _atomic_blocks(text):
        if len(block) > max_chars:
            if current:
                pieces.append("\n\n".join(current))
                current, current_len = [], 0
            pieces.extend(block[i : i + max_chars].strip() for i in range(0, len(block), max_chars))
            continue
        added = len(block) + (2 if current else 0)
        if current and current_len + added > max_chars:
            pieces.append("\n\n".join(current))
            current, current_len = [block], len(block)
        else:
            current.append(block)
            current_len += added

    if current:
        pieces.append("\n\n".join(current))
    return pieces


def _atomic_blocks(text: str) -> list[str]:
    """Groups lines into paragraphs while keeping fenced blocks and `$$...$$` math together."""
    blocks: list[str] = []
    buf: list[str] = []
    in_fence = False
    in_math = False

    for line in text.splitlines():
        stripped = line.strip()
        if FENCE_RE.match(line):
            in_fence = not in_fence
            buf.append(line)
            continue
        if not in_fence and stripped.startswith("$$"):
            if stripped == "$$" or not stripped.endswith("$$"):
                in_math = not in_math
            buf.append(line)
            continue
        if not in_fence and not in_math and not stripped:
            if buf:
                blocks.append("\n".join(buf))
                buf = []
        else:
            buf.append(line)

    if buf:
        blocks.append("\n".join(buf))
    return blocks


def _score_chunk(chunk: SectionChunk, phrases: list[str], terms: list[str]) -> float:
    heading_norm = " ".join(_words(chunk.heading))
    body_norm = " ".join(_words(chunk.text))
    heading_words = set(heading_norm.split())
    body_word_list = body_norm.split()
    body_words = set(body_word_list)

    score = 0.0
    for phrase in phrases:
        if phrase in heading_norm:
            score += 40.0
        elif phrase in body_norm:
            score += 15.0

    heading_hits = 0
    for term in terms:
        if term in heading_words:
            score += 8.0
            heading_hits += 1
        elif len(term) >= 4 and any(
            w.startswith(term) or term.startswith(w) for w in heading_words
        ):
            score += 4.0
            heading_hits += 1

        if term in body_words:
            score += 3.0 + min(body_word_list.count(term), 5) * 0.5
        elif len(term) >= 4 and any(w.startswith(term) for w in body_words):
            score += 1.5

    if len(terms) >= 2 and heading_hits == len(terms):
        score += 15.0
    return score


def extract_relevant_sections(markdown: str, query: str, budget_chars: int) -> str:
    """Returns the most relevant Markdown sections for `query` within `budget_chars`, preserving
    document order and giving strong priority to heading matches."""
    cleaned = markdown.strip()
    if not cleaned or budget_chars <= 0:
        return ""
    if len(cleaned) <= budget_chars:
        return cleaned

    chunks = split_markdown_sections(cleaned)
    if not chunks:
        return cleaned[:budget_chars].rstrip()

    phrases, terms = _query_signals(query)
    scored = [(_score_chunk(chunk, phrases, terms), chunk) for chunk in chunks]
    ordered = (
        [chunk for _, chunk in sorted(scored, key=lambda item: (-item[0], item[1].order))]
        if any(score > 0 for score, _ in scored)
        else chunks
    )

    chosen = _pack_chunks(ordered, budget_chars)
    chosen.sort(key=lambda item: item[0].order)
    return "\n\n[...]\n\n".join(_format_chunk(chunk, text) for chunk, text in chosen)


def _pack_chunks(
    ordered: Sequence[SectionChunk], budget_chars: int
) -> list[tuple[SectionChunk, str]]:
    chosen: list[tuple[SectionChunk, str]] = []
    used = 0
    for chunk in ordered:
        overhead = len(chunk.heading) + 24 if chunk.heading else 8
        remaining = budget_chars - used - overhead
        if remaining < MIN_TAIL_CHARS:
            break
        if len(chunk.text) <= remaining:
            chosen.append((chunk, chunk.text))
            used += len(chunk.text) + overhead
        else:
            chosen.append((chunk, chunk.text[:remaining].rstrip() + "…"))
            break
    return chosen


def _format_chunk(chunk: SectionChunk, text: str) -> str:
    if chunk.heading and not text.lstrip().startswith("#"):
        return f"[Section: {chunk.heading}]\n{text}"
    return text


def build_fulltext_context(docs: Sequence[DocumentText], query: str) -> str:
    """Packs relevant full-text excerpts (or catalog summary fallbacks) across `docs` within
    `FULLTEXT_BUDGET_CHARS`, redistributing unused budget from shorter documents."""
    budgets = _allocate_budgets(docs, FULLTEXT_BUDGET_CHARS)
    blocks: list[str] = []
    for doc, budget in zip(docs, budgets, strict=True):
        header = f"### {doc.title} ({doc.asset_name})" if doc.asset_name else f"### {doc.title}"
        if doc.markdown and doc.markdown.strip():
            excerpts = extract_relevant_sections(doc.markdown, query, budget)
            blocks.append(f"{header}\n{excerpts}")
        else:
            blocks.append(
                f"{header}\n[Full extracted text unavailable; catalog summary only]\n{doc.summary}"
            )
    return "\n\n".join(blocks)


def _allocate_budgets(docs: Sequence[DocumentText], max_total_chars: int) -> list[int]:
    if not docs:
        return []
    lengths = [len(doc.markdown.strip()) if doc.markdown else 0 for doc in docs]
    budgets = [0] * len(docs)
    remaining_indices = [i for i, length in enumerate(lengths) if length > 0]
    remaining_budget = max_total_chars

    while remaining_indices and remaining_budget > 0:
        share = remaining_budget // len(remaining_indices)
        if share <= 0:
            break
        short = [i for i in remaining_indices if lengths[i] <= share]
        if not short:
            for i in remaining_indices:
                budgets[i] = share
            break
        for i in short:
            budgets[i] = lengths[i]
            remaining_budget -= lengths[i]
        remaining_indices = [i for i in remaining_indices if i not in short]

    return budgets
