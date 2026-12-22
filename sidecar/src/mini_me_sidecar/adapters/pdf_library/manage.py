"""Single-step `ManageLibrary` (`pdf-library`) adapter routing index, search, list, and both."""

import re
from typing import Any, Literal

from pydantic import BaseModel, Field

from mini_me_sidecar.adapters.base import Adapter, AdapterInfo
from mini_me_sidecar.adapters.pdf_library.fetch import PaperRef, extract_paper_references
from mini_me_sidecar.adapters.pdf_library.index import (
    TITLE_BOILERPLATE_RE,
    attached_pdf_assets,
    discover_targets,
    execute_index,
    referenced_pdf_assets,
    run_index,
)
from mini_me_sidecar.adapters.pdf_library.ocr import AI2
from mini_me_sidecar.adapters.pdf_library.replies import (
    brief_index_note,
    no_targets_reply,
    skipped_only_reply,
)
from mini_me_sidecar.adapters.pdf_library.search import (
    LIST_LIMIT,
    is_list_intent,
    run_list,
    run_search,
)
from mini_me_sidecar.adapters.providers import PROVIDER_NAMES, ask_structured
from mini_me_sidecar.context import CallContext, TraitError

INDEX_VERB_RE = re.compile(
    r"\b(?:index|reindex|re-index|save|store|download|fetch|import|"
    r"indexa|indexar|reindexa|reindexar|guarda|guardar|almacena|almacenar|"
    r"agrega|agregar|añade|añadir|anade|anadir|descarga|descargar|incorpora|incorporar)\b"
    r"|\badd\b.{0,40}\b(?:library|biblioteca)\b",
    re.IGNORECASE,
)
QUESTION_HINT_RE = re.compile(
    r"\?|\b(?:what|how|why|when|where|which|who|explain|summarize|compare|describe|tell|find|"
    r"quote|extract|formula|formulas|equation|equations|method|methods|result|results|"
    r"qué|que|cómo|como|por\s+qué|por\s+que|cuál|cual|dónde|donde|explica|explícame|explicame|"
    r"resume|resúmeme|resumeme|compara|describe|dime|busca|encuentra|fórmula|fórmulas|formula|"
    r"formulas|ecuación|ecuaciones|ecuacion|sección|seccion|método|métodos|metodo|metodos|"
    r"resultado|resultados)\b",
    re.IGNORECASE,
)
HASH_REF_RE = re.compile(r"#\S+")
URL_RE = re.compile(r"https?://\S+", re.IGNORECASE)


class ManageIntent(BaseModel):
    """Whether a message with PDFs/paper refs only asks to index them, or also asks a question."""

    mode: Literal["index", "both"] = Field(
        description="'index' if the user only wants to save/index the PDF(s) into the library; "
        "'both' if they also ask a question or ask for an explanation/analysis of their contents."
    )


class ManageLibrary(Adapter):
    info = AdapterInfo(id="pdf-library", providers=(*PROVIDER_NAMES, AI2))

    async def run(self, ctx: CallContext, input: dict[str, Any]) -> None:
        text = str(input.get("text", "")).strip()
        asset_targets, paper_refs = await _direct_targets(ctx, text)

        if not asset_targets and not paper_refs:
            if is_list_intent(text):
                await run_list(ctx)
                return
            if INDEX_VERB_RE.search(text):
                asset_targets, paper_refs = await discover_targets(ctx, text)
                if not asset_targets and not paper_refs:
                    ctx.write(no_targets_reply())
                    return
            else:
                await run_search(ctx, text)
                return

        mode = await _classify_intent(ctx, text)
        if ctx.cancelled.is_set():
            return
        if mode == "index":
            await run_index(ctx, asset_targets, paper_refs)
            return

        outcome = await execute_index(ctx, asset_targets, paper_refs)
        if outcome is None or ctx.cancelled.is_set():
            return
        if not outcome.indexed:
            ctx.write(skipped_only_reply(outcome.skipped))
            return
        ctx.write(brief_index_note(outcome) + "\n\n")
        await run_search(ctx, text, fallback_docs=outcome.indexed)


async def _direct_targets(
    ctx: CallContext, text: str
) -> tuple[list[dict[str, Any]], list[PaperRef]]:
    """Finds PDFs directly attached or newly `#`-referenced in the current message, plus explicit
    DOI/arXiv/URL references. Already-indexed `#`-referenced PDFs without an explicit index verb
    are left for search rather than re-indexed."""
    results = await ctx.results()
    assets = results.get("assets") or []
    by_id = {str(a["id"]): a for a in assets if a.get("id")}

    attached = attached_pdf_assets(ctx, assets, by_id)
    referenced = referenced_pdf_assets(ctx, by_id, exclude={str(a["id"]) for a in attached})
    if referenced and not INDEX_VERB_RE.search(text):
        listed_docs = (await ctx.library_list(limit=LIST_LIMIT)).get("documents") or []
        indexed_ids = {str(d.get("asset_id") or "") for d in listed_docs}
        referenced = [a for a in referenced if str(a["id"]) not in indexed_ids]

    return [*attached, *referenced], extract_paper_references(text)


async def _classify_intent(ctx: CallContext, text: str) -> Literal["index", "both"]:
    """Decides whether a message with PDFs/paper refs only indexes them or also asks a question."""
    stripped = _strip_index_boilerplate(text)
    if not stripped or (len(stripped.split()) < 2 and "?" not in text):
        return "index"

    heuristic: Literal["index", "both"] = "both" if QUESTION_HINT_RE.search(text) else "index"
    if ctx.model is None or not ctx.model.model:
        return heuristic

    system = (
        "Classify the user's message accompanying one or more PDFs or paper references. "
        "Choose 'index' if they only want to save/index the paper(s) into their library. "
        "Choose 'both' if they also ask a question or request an explanation, summary of a "
        "specific section, formulas, comparison, or analysis of the paper's content."
    )
    try:
        decision = await ask_structured(ctx, ManageIntent, [("system", system), ("human", text)])
    except TraitError as error:
        if error.code != "tools_unsupported":
            raise
        return heuristic
    return decision.mode if isinstance(decision, ManageIntent) else heuristic


def _strip_index_boilerplate(text: str) -> str:
    cleaned = URL_RE.sub(" ", text)
    cleaned = HASH_REF_RE.sub(" ", cleaned)
    cleaned = TITLE_BOILERPLATE_RE.sub(" ", cleaned)
    return " ".join(cleaned.split()).strip(" .,:;!'\"")
