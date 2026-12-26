"""Ai2's Asta Paper Finder and Theorizer. Both use the Ai2 access token the core refreshes,
never Asta's own token storage or CLI."""

import asyncio
import json
import math
import re
import sys
from collections.abc import Awaitable, Callable
from functools import partial
from typing import Any

from mini_me_sidecar.adapters.base import Adapter, AdapterInfo, component_or_text
from mini_me_sidecar.context import CallContext, CoreRequestError, TraitError
from mini_me_sidecar.tools.components import show_results

AI2 = "ai2"

MAX_PAPERS = 20
# The most papers a `paper-sources` component holds, which keeps its data small.
MAX_SOURCES = 50
PAPER_FINDER_TIMEOUT_S = 300

# The end-to-end skill. Ai2 documents 3–8 minutes a run, but real runs take 15–25 minutes.
THEORIZER_SKILL = "literature-theory-generation"

# Poll the Theorizer's task this often, and give up after this long.
THEORIZER_POLL_S = 5.0
THEORIZER_LIMIT_S = 60 * 60

# Retry delays for a failure that may pass: a dropped connection, a 5xx or a 429.
RETRY_DELAYS_S = (2.0, 5.0)


# What the progress line says for a Theorizer task state that comes without status text.
STATE_LABELS = {"submitted": "Queued at Ai2", "working": "Working"}

# Paper Finder uses this single placeholder when no query-specific criteria were extracted.
DEFAULT_CRITERION_NAME = "Relevance Criterion"
RELEVANCE_LEVELS = {
    "not relevant": 0,
    "somewhat relevant": 1,
    "highly relevant": 2,
    "perfectly relevant": 3,
}


class FindPapers(Adapter):
    info = AdapterInfo(
        id="asta-paper-finder",
        providers=(AI2,),
    )

    async def run(self, ctx: CallContext, input: dict[str, Any]) -> None:
        # Imported here so the sidecar starts quickly and sessions without Asta never load it.
        from asta.literature.client import AstaPaperFinder
        from asta.utils.config import get_api_config

        token = await _token(ctx)
        query = str(input.get("text", "")).strip()
        finder = AstaPaperFinder(
            base_url=get_api_config("paper_finder")["base_url"], access_token=token
        )
        ctx.progress("Searching papers…")
        result = await _until_cancelled(
            ctx,
            lambda: _call(
                ctx,
                finder.find_papers,
                query,
                timeout=PAPER_FINDER_TIMEOUT_S,
                operation_mode="infer",
            ),
        )
        if result is None:
            return
        widget = result.get("widget") or {}
        papers = widget.get("results") or []
        narrative = _summary(str(widget.get("response_text") or ""))
        count = len(papers)
        shown = _short_query(query)
        prefix = (
            f'Searched Ai2 Paper Finder for "{shown}"' if shown else "Searched Ai2 Paper Finder"
        )
        ctx.logic("action", f"{prefix} ({count:,} {'paper' if count == 1 else 'papers'} found)")
        if not papers:
            ctx.write(papers_reply([]))
            return
        ctx.write(narrative or f"Found {count} paper{'' if count == 1 else 's'}.")
        preview = papers_data(papers)
        await component_or_text(
            ctx,
            lambda: show_results(
                ctx,
                "paper-sources",
                "papers.json",
                preview,
                preview,
                papers_reply(papers),
                version=2,
            ),
            papers_reply(papers),
            "asta",
        )


class Theorize(Adapter):
    info = AdapterInfo(
        id="asta-theorizer",
        providers=(AI2,),
    )

    async def run(self, ctx: CallContext, input: dict[str, Any]) -> None:
        # Imported here for the same reason as in `FindPapers.run`.
        from asta.utils.config import get_api_config
        from asta_agent.a2a.client import A2AClient

        token = await _token(ctx)
        client = A2AClient(get_api_config("theorizer")["base_url"], api_key=token)
        ctx.progress("Starting the Theorizer (this can take 20 minutes or more)…")

        # Naming the skill keeps the request from going to a narrower skill with the same input.
        query = str(input.get("text", "")).strip()
        envelope = {
            "kind": THEORIZER_SKILL,
            "data": {"theory_query": str(input.get("text", ""))},
        }
        # Sending is never repeated: a retry after a lost answer would start a second task.
        task = await _until_cancelled(
            ctx, lambda: _call(ctx, client.send_message, json.dumps(envelope), retry=False)
        )
        if task is None:
            return
        _log_task(task)

        finished = await _poll_theorizer(ctx, client, task)
        if finished is not None:
            await _finish_theorizer(ctx, finished, query)


async def _poll_theorizer(
    ctx: CallContext, client: Any, task: dict[str, Any]
) -> dict[str, Any] | None:
    """Polls `task` until it finishes, reporting progress; None when the call is cancelled."""
    loop = asyncio.get_running_loop()
    started = loop.time()
    deadline = started + THEORIZER_LIMIT_S
    seen: set[str] = set()
    while not _finished(task):
        if loop.time() > deadline:
            raise TraitError("asta_unavailable", "The Theorizer took too long. Try again later.")
        try:
            await asyncio.wait_for(ctx.cancelled.wait(), THEORIZER_POLL_S)
            return None
        except TimeoutError:
            pass
        previous = task
        task_id = task.get("id") or ""
        polled = await _until_cancelled(ctx, partial(_call, ctx, client.get_task, task_id))
        if polled is None:
            return None
        task = polled
        if _task_summary(task) != _task_summary(previous):
            _log_task(task)
        minutes = int((loop.time() - started) // 60)
        state = (task.get("status") or {}).get("state")
        label = _status_text(task) or STATE_LABELS.get(str(state), "Working")
        for artifact in task.get("artifacts") or []:
            name = str(artifact.get("name") or "")
            if name and name not in seen:
                seen.add(name)
                label = f"Got {name.replace('_', ' ')}"
        ctx.progress(f"{label[:140]} ({minutes} min)" if minutes else label[:140])
    return task


async def _finish_theorizer(ctx: CallContext, task: dict[str, Any], query: str = "") -> None:
    state = (task.get("status") or {}).get("state")
    if state != "completed":
        detail = _status_text(task)
        raise TraitError(
            "asta_unavailable",
            f"The Theorizer stopped ({state}){': ' + detail if detail else ''}.",
        )
    artifacts = task.get("artifacts") or []
    store, texts = theory_store(artifacts)
    data = theories_data(store)
    theory_count = len(data["theories"]) if data else 0
    cited_count = len(data["references"]) if data else 0
    shown = _short_query(query)
    prefix = f'Queried Ai2 Theorizer for "{shown}"' if shown else "Queried Ai2 Theorizer"
    t_word = "theory" if theory_count == 1 else "theories"
    p_word = "paper" if cited_count == 1 else "papers"
    ctx.logic("action", f"{prefix} ({theory_count:,} {t_word}, {cited_count:,} {p_word} cited)")
    if data is None:
        ctx.write(_without_theories(texts))
    else:
        ctx.write(theories_summary(data, store))
        text = theories_markdown(data)
        await component_or_text(
            ctx,
            lambda: show_results(ctx, "theories", "theory-store.json", artifacts, data, text),
            text,
            "asta",
        )


def _short_query(query: str, limit: int = 200) -> str:
    collapsed = " ".join(query.split())
    if len(collapsed) <= limit:
        return collapsed
    return collapsed[: limit - 1].rstrip() + "…"


async def _token(ctx: CallContext) -> str:
    try:
        return (await ctx.secret(AI2)).reveal()
    except CoreRequestError as error:
        if error.code == "secret_unavailable":
            raise TraitError(
                "secret_unavailable",
                "Sign in to your Ai2 account in Settings to use Researcher and Theorist.",
            ) from None
        raise


async def _call[T](
    ctx: CallContext, function: Callable[..., T], *args: Any, retry: bool = True, **kwargs: Any
) -> T:
    """Runs a blocking Asta call in a thread, failing with an error the user can act on. With
    `retry`, a failure that may pass is retried after each `RETRY_DELAYS_S`, unless cancelled."""
    for delay in (*(RETRY_DELAYS_S if retry else ()), None):
        try:
            return await asyncio.to_thread(function, *args, **kwargs)
        except TraitError:
            raise
        except Exception as error:
            again = delay is not None and _transient(error)
            # The message names the request and the HTTP status, never the token.
            detail = f"{type(error).__name__}: {str(error)[:300]}"
            note = f"; trying again in {delay:g} s" if again else ""
            print(f"[asta] request failed: {detail}{note}", file=sys.stderr, flush=True)
            if not again or await _cancelled_within(ctx, delay):
                raise _asta_error(error) from None
    raise AssertionError("unreachable")


async def _cancelled_within(ctx: CallContext, seconds: float) -> bool:
    """Waits up to `seconds`; True when the call is cancelled meanwhile."""
    try:
        await asyncio.wait_for(ctx.cancelled.wait(), seconds)
        return True
    except TimeoutError:
        return False


def _status(error: BaseException) -> int | None:
    """The int `code` of `error` or its cause, as urllib's HTTPError carries the status."""
    for source in (error, error.__cause__):
        code = getattr(source, "code", None)
        if isinstance(code, int):
            return code
    return None


def _transient(error: BaseException) -> bool:
    """Whether trying again may help: a dropped connection, a server error or a rate limit,
    but not a timeout (Paper Finder already waits minutes) or a refused request."""
    if _timed_out(error):
        return False
    status = _status(error)
    return status is None or status == 429 or status >= 500


def _timed_out(error: BaseException) -> bool:
    """Whether `error`, the error it wraps, or urllib's `reason` for it is a timeout."""
    causes = (error, error.__cause__, getattr(error, "reason", None))
    return any(isinstance(cause, TimeoutError) for cause in causes)


async def _until_cancelled[T](ctx: CallContext, work: Callable[[], Awaitable[T]]) -> T | None:
    """`work`'s result, or None as soon as the call is cancelled. A blocking request already
    sent finishes in its thread and its result is dropped."""
    job = asyncio.ensure_future(work())
    stop = asyncio.ensure_future(ctx.cancelled.wait())
    done, _ = await asyncio.wait({job, stop}, return_when=asyncio.FIRST_COMPLETED)
    if job in done:
        stop.cancel()
        return job.result()
    job.add_done_callback(lambda finished: finished.exception())
    return None


def _asta_error(error: Exception) -> TraitError:
    if _status(error) in (401, 403):
        return TraitError(
            "ai2_auth",
            "Ai2 did not accept your sign-in. Sign in to your Ai2 account again in Settings.",
        )
    return TraitError(
        "asta_unavailable",
        "Ai2's Asta service could not be reached or failed. Try again later.",
    )


def _finished(task: dict[str, Any]) -> bool:
    state = (task.get("status") or {}).get("state")
    return state in {"completed", "failed", "canceled", "rejected", "input-required"}


def _status_text(task: dict[str, Any]) -> str:
    parts = ((task.get("status") or {}).get("message") or {}).get("parts") or []
    texts = []
    for part in parts:
        if not isinstance(part, dict):
            continue
        if isinstance(part.get("text"), str):
            texts.append(part["text"])
        elif isinstance(part.get("data"), dict) and "message" in part["data"]:
            texts.append(str(part["data"]["message"]))
    return " ".join(t for t in texts if t).strip()


def _get(data: dict[str, Any], *keys: str) -> Any:
    """The first of `keys` present in `data`: Asta answers in snake_case or camelCase."""
    for key in keys:
        if data.get(key) is not None:
            return data[key]
    return None


def _summary(narrative: str) -> str:
    """Paper Finder's verdict, before the `---` line that precedes a restated query."""
    return re.split(r"(?m)^\s*---+\s*$", narrative, maxsplit=1)[0].strip()


def _judgement(paper: dict[str, Any]) -> dict[str, Any]:
    raw = _get(paper, "relevance_judgement", "relevanceJudgement")
    return raw if isinstance(raw, dict) else {}


def _relevance_level(value: Any) -> int | None:
    """A Paper Finder relevance level in 0..3, accepting integer grades or level labels."""
    if isinstance(value, int) and not isinstance(value, bool) and 0 <= value <= 3:
        return value
    if isinstance(value, str):
        return RELEVANCE_LEVELS.get(" ".join(value.lower().split()))
    return None


def _finite_number(value: Any) -> float | None:
    if isinstance(value, (int, float)) and not isinstance(value, bool) and math.isfinite(value):
        return float(value)
    return None


def _relevance_score(paper: dict[str, Any], judgement: dict[str, Any]) -> float | None:
    for source in (paper, judgement):
        score = _finite_number(_get(source, "relevance_score", "relevanceScore"))
        if score is not None:
            return score
    return None


def _criterion_judgements(judgement: dict[str, Any]) -> list[dict[str, Any]]:
    raw = _get(
        judgement,
        "relevance_criteria_judgements",
        "relevanceCriteriaJudgements",
        "criteria",
    )
    if not isinstance(raw, list):
        return []
    seen: set[str] = set()
    criteria: list[dict[str, Any]] = []
    for entry in raw:
        if not isinstance(entry, dict):
            continue
        name = str(_get(entry, "name") or "").strip()
        level = _relevance_level(_get(entry, "relevance"))
        if not name or level is None or name in seen:
            continue
        seen.add(name)
        criteria.append({"name": name, "relevance": level})
    return criteria


def _search_criteria(items: list[dict[str, Any]]) -> list[str]:
    """Ordered criterion names across `items`, dropping Paper Finder's sole generic placeholder."""
    names = list(dict.fromkeys(c["name"] for item in items for c in item["criteria"]))
    if len(names) == 1 and names[0].lower() == DEFAULT_CRITERION_NAME.lower():
        return []
    return names


def _paper(paper: dict[str, Any]) -> dict[str, Any]:
    """One Paper Finder result in the fields of a `paper-sources` v2 paper."""
    authors = [
        str(a.get("name") if isinstance(a, dict) else a) for a in (paper.get("authors") or [])
    ]
    year = _get(paper, "year")
    corpus_id = _get(paper, "corpus_id", "corpusId")
    link = _get(paper, "url") or (
        f"https://www.semanticscholar.org/p/{corpus_id}" if corpus_id else None
    )
    judgement = _judgement(paper)
    return {
        "title": str(_get(paper, "title") or "Untitled"),
        "authors": authors,
        "year": int(year) if str(year or "").isdigit() else None,
        "venue": str(_get(paper, "venue") or "") or None,
        "url": str(link) if link else None,
        "reason": _relevance(paper) or None,
        "relevance": _relevance_level(_get(judgement, "relevance")),
        "relevance_score": _relevance_score(paper, judgement),
        "criteria": _criterion_judgements(judgement),
    }


def papers_data(papers: list[dict[str, Any]]) -> dict[str, Any]:
    """The `paper-sources` version 2 data for Paper Finder's results, most relevant first."""
    items = [_paper(paper) for paper in papers[:MAX_SOURCES]]
    criteria = _search_criteria(items)
    if not criteria:
        for item in items:
            item["criteria"] = []
    return {"criteria": criteria, "papers": items}


def papers_reply(papers: list[dict[str, Any]]) -> str:
    """Markdown for Paper Finder's results, most relevant first."""
    if not papers:
        return "No papers were found. Try rephrasing the topic or making it more specific."
    lines: list[str] = []
    for number, paper in enumerate(map(_paper, papers[:MAX_PAPERS]), start=1):
        authors = paper["authors"]
        names = ", ".join(authors[:3]) + (" et al." if len(authors) > 3 else "")
        year = f" ({paper['year']})" if paper["year"] else ""
        heading = f"{number}. **{paper['title']}**{year}"
        details = ", ".join(str(d) for d in (names, paper["venue"], paper["url"]) if d)
        lines.append(heading + (f" — {details}" if details else ""))
        if paper["reason"]:
            lines.append(f"   {paper['reason']}")
    if len(papers) > MAX_PAPERS:
        lines.append("")
        lines.append(f"…and {len(papers) - MAX_PAPERS} more.")
    return "\n".join(lines)


def _relevance(paper: dict[str, Any]) -> str:
    """Why the paper matches: Paper Finder's most relevant passage with its section, or a
    written judgement or the abstract's first sentence when there is no passage."""
    snippets = _get(paper, "relevant_snippets", "snippets") or []
    first = snippets[0] if snippets and isinstance(snippets[0], dict) else {}
    if text := str(first.get("text") or "").strip():
        section = first.get("section_title")
        return f"“{text}”" + (f" ({section})" if section else "")
    judgement = _judgement(paper)
    if summary := _get(judgement, "relevanceSummary", "relevance_summary", "summary"):
        return str(summary)
    abstract = str(_get(paper, "abstract") or "").strip()
    return abstract.split(". ")[0].rstrip(".") + "." if abstract else ""


def theory_store(artifacts: list[dict[str, Any]]) -> tuple[dict[str, list[Any]], list[str]]:
    """The Theory Store's entries by `_norm`ed section name, and the artifacts' text parts.
    A section recurs across parts as it updates, so entries merge by ID, a later part winning."""
    sections: dict[str, dict[str, dict[str, Any]]] = {}
    texts: list[str] = []
    for artifact in artifacts:
        for part in artifact.get("parts") or []:
            if not isinstance(part, dict):
                continue
            if isinstance(part.get("text"), str) and part["text"].strip():
                texts.append(part["text"].strip())
            if isinstance(part.get("data"), dict):
                for key, value in part["data"].items():
                    if isinstance(value, dict):
                        items = list(value.items())
                    elif isinstance(value, list):
                        items = [(None, entry) for entry in value]
                    else:
                        continue
                    section = sections.setdefault(_norm(key), {})
                    for entry_id, entry in items:
                        if not isinstance(entry, dict):
                            continue
                        # An entry without any ID is kept as a new one rather than merged.
                        found = _field(entry, "id") or _field(entry, "uuid") or entry_id
                        section[str(found) if found else f"#{len(section)}"] = entry
    return {name: list(entries.values()) for name, entries in sections.items()}, texts


def theories_data(store: dict[str, list[Any]]) -> dict[str, Any] | None:
    """`theories` version 1 data, `refs` numbering papers in `references` by first citation.
    None when the store holds no theories."""
    if not store.get("theories"):
        return None
    paper_of_evidence = {
        str(_field(item, "uuid")): _paper_key(_field(result, "paper_id"))
        for result in store.get("extractionresults") or []
        for item in _entries(_field(result, "extracted_data"))
        if _field(item, "uuid") is not None
    }
    papers = {_paper_key(_field(p, "id")): p for p in store.get("paperstore") or []}
    cited: list[str] = []

    def refs(uuids: Any) -> list[int]:
        numbers: list[int] = []
        for uuid in uuids if isinstance(uuids, list) else []:
            paper = paper_of_evidence.get(str(uuid))
            if paper in papers:
                if paper not in cited:
                    cited.append(paper)
                if cited.index(paper) + 1 not in numbers:
                    numbers.append(cited.index(paper) + 1)
        return sorted(numbers)

    theories = []
    for number, theory in enumerate(store["theories"], start=1):
        # The theory's own wording sits in `components`, next to its bookkeeping.
        components = _field(theory, "components")
        if isinstance(components, list):
            components = (_entries(components)[:1] or [{}])[0]
        details = {**theory, **(components if isinstance(components, dict) else {})}
        name = _wording(details, "theory_name") or {
            "plain": str(_field(details, "name") or f"Theory {number}"),
            "technical": None,
        }
        statements = []
        for statement in map(_unwrapped, _entries(_field(details, "theory_statements"))):
            text = _wording(statement, "theory_statement")
            if not text:
                continue
            evidence = [
                {"text": str(_field(item, "text")).strip(), "refs": refs(_field(item, "uuids"))}
                for item in _entries(_field(statement, "supporting_evidence"))
                if str(_field(item, "text") or "").strip()
            ]
            statements.append({"text": text, "evidence": evidence})
        theories.append(
            {
                "name": name,
                "description": _wording(details, "theory_description"),
                "statements": statements,
            }
        )
    return {"theories": theories, "references": [_reference(papers[key]) for key in cited]}


def theories_markdown(data: dict[str, Any]) -> str:
    """Plain-language Markdown: theories, statements with numbered citations, then references."""
    lines: list[str] = []
    for number, theory in enumerate(data["theories"], start=1):
        lines += [f"## {number}. {theory['name']['plain']}"]
        if theory["description"]:
            lines += ["", theory["description"]["plain"]]
        for statement in theory["statements"]:
            lines += ["", f"- **{statement['text']['plain']}**"]
            for evidence in statement["evidence"]:
                cites = f" [{', '.join(map(str, evidence['refs']))}]" if evidence["refs"] else ""
                lines.append(f"  - {evidence['text']}{cites}")
        lines.append("")
    if data["references"]:
        lines += ["**References**", ""]
        for number, reference in enumerate(data["references"], start=1):
            year = f" ({reference['year']})" if reference["year"] else ""
            link = f" — {reference['url']}" if reference["url"] else ""
            lines.append(f"{number}. **{reference['title']}**{year}{link}")
    return "\n".join(lines).strip()


def _without_theories(texts: list[str]) -> str:
    """The reply when the Theory Store holds no theories: its text parts, if any."""
    return "\n\n".join(texts) or "The Theorizer finished without theories."


def theories_summary(data: dict[str, Any], store: dict[str, list[Any]]) -> str:
    count = len(data["theories"])
    papers = len(store.get("paperstore") or [])
    from_papers = f" from {papers} paper{'' if papers == 1 else 's'}" if papers else ""
    return f"The Theorizer formed {count} theor{'y' if count == 1 else 'ies'}{from_papers}."


def _norm(key: Any) -> str:
    """Lowercase letters and digits only, so `paper_id`, `paperId` and `Paper ID` match."""
    return "".join(c for c in str(key).lower() if c.isalnum())


def _field(data: Any, name: str) -> Any:
    if not isinstance(data, dict):
        return None
    wanted = _norm(name)
    return next((v for k, v in data.items() if _norm(k) == wanted and v is not None), None)


def _unwrapped(statement: dict[str, Any]) -> dict[str, Any]:
    """A theory statement without the one-key wrapper naming its kind, such as `{"law": …}`."""
    if _field(statement, "theory_statement") is None and len(statement) == 1:
        inner = next(iter(statement.values()))
        if isinstance(inner, dict):
            return inner
    return statement


def _entries(value: Any) -> list[dict[str, Any]]:
    """The records in a Theory Store section, which is either a list or a dict keyed by ID."""
    items = value.values() if isinstance(value, dict) else value if isinstance(value, list) else []
    return [item for item in items if isinstance(item, dict)]


def _wording(data: dict[str, Any], name: str) -> dict[str, str | None] | None:
    """A field's `{ plain, technical }` wording; `plain` falls back to the technical text,
    and `technical` is None when only one version exists. None when the field is empty."""
    technical = str(_field(data, name) or "").strip()
    plain = str(_field(data, f"{name}_plain_language") or "").strip() or technical
    if not plain:
        return None
    return {"plain": plain, "technical": technical if technical and technical != plain else None}


def _paper_key(paper_id: Any) -> str:
    """Paper IDs appear both as `paper-<sha>` and as the bare SHA."""
    key = _norm(paper_id)
    return key.removeprefix("paper")


def _reference(paper: dict[str, Any]) -> dict[str, Any]:
    """A `theories` reference: title, year and a DOI or Semantic Scholar link."""
    metadata = _field(paper, "s2_metadata") or {}
    title = str(_field(paper, "title") or _field(metadata, "title") or "Untitled").strip()
    year = _field(paper, "publication_year") or _field(metadata, "year")
    doi = _field(_field(metadata, "external_ids"), "doi") or _field(paper, "doi")
    corpus_id = _field(paper, "corpus_id") or _field(metadata, "corpus_id")
    link = (
        f"https://doi.org/{doi}"
        if doi
        else _field(metadata, "url")
        or (f"https://www.semanticscholar.org/p/{corpus_id}" if corpus_id else None)
    )
    return {
        "title": title,
        "year": int(year) if str(year or "").isdigit() else None,
        "url": str(link) if link else None,
    }


def _task_summary(task: dict[str, Any]) -> tuple[Any, str, tuple[str, ...]]:
    """What identifies a change in a Theorizer task: its state, status text and artifacts."""
    names = tuple(str(a.get("name") or "") for a in task.get("artifacts") or [])
    return ((task.get("status") or {}).get("state"), _status_text(task), names)


def _log_task(task: dict[str, Any]) -> None:
    """Logs a Theorizer task's ID, state, status text and artifact names, never its results."""
    state, text, names = _task_summary(task)
    print(
        f"[asta] theorizer task {task.get('id')} kind={task.get('kind')} state={state} "
        f"status={text[:120]!r} artifacts={list(names)}",
        file=sys.stderr,
        flush=True,
    )
