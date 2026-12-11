"""A Trait's conversation with its AI model: instructions as system prompt, the message and a
list of the Conversation's files and components as user prompt, then rounds of tool calls until
the model answers."""

import json
import sys
import traceback
from collections.abc import Collection, Sequence
from typing import Any

from langchain_core.messages import (
    AIMessage,
    BaseMessage,
    HumanMessage,
    SystemMessage,
    ToolMessage,
)

from mini_me_sidecar import debug
from mini_me_sidecar.adapters.base import require_model
from mini_me_sidecar.adapters.providers import (
    PROVIDER_NAMES,
    filtered,
    log_error,
    provider_error,
    reported_stream,
)
from mini_me_sidecar.context import CallContext, CoreRequestError, Model, Secret, TraitError
from mini_me_sidecar.routing import mini_me_text
from mini_me_sidecar.workflow.model import earlier_outputs_text

MAX_MATERIAL_CHARS = 400_000

# Who the model works for, as some Traits' instructions name only their task. It is no way past
# a provider's safety filter: some models still decline plant-pathogen requests with it.
RESEARCH_CONTEXT = (
    "You work for scientists at the International Potato Center (CIP), a CGIAR research "
    "centre. Their work is agricultural research on potato, sweetpotato and other root and "
    "tuber crops: breeding, agronomy, soil and climate, food security, and plant health, "
    "including plant diseases, their pathogens and pests and how to control them."
)

# Without it, models tend to open with a title restating the request.
REPLY_RULE = (
    "Start directly with your answer, with no title, heading or introduction that restates "
    "the request."
)

# For a later Step: without it, a Step such as Experiment says the message has no hypothesis
# even when an earlier Step's output states one.
WORKFLOW_RULE = (
    "You are one Step of {name}'s Workflow. The outputs of its earlier Steps come before the "
    "user's message: treat them together with the message as your material, and write your "
    "part of the answer from them. Do not comment on what the user's message alone lacks."
)

FILES_RULE = (
    "The files and Interactive Components of this Conversation are listed after the user's "
    "message, newest first, with their IDs but without their content. When the answer depends "
    "on one, read it with read_file or read_component first; never guess what it contains."
)

# How many times to ask before giving up on a model that answers with no text at all.
EMPTY_ANSWER_TRIES = 2

# The most rounds of a call in which the model calls tools; the next round must answer.
MAX_TOOL_ROUNDS = 8

# Tool-result characters one call sends, across rounds: three full reads of a file or component.
MAX_TOOL_RESULT_CHARS = 300_000

# Sent after the last tool round. Tools stay offered, since some providers reject a chat with
# tool calls but no tools; further tool calls are ignored.
LAST_ROUND = (
    "You have used all the tool calls this reply may make. Answer now with what you have, "
    "without calling tools."
)

# Between rounds' texts, so Markdown in a later round still starts on its own line.
PARAGRAPH_BREAK = "\n\n"

# The most files, and the most components, listed for the model.
MAX_LISTED = 50


def chat_model_of(ctx: CallContext) -> Model:
    model = require_model(ctx)
    if model.provider not in PROVIDER_NAMES:
        raise TraitError("provider_unavailable", f"Unknown provider {model.provider!r}.")
    return model


async def opening_messages(
    ctx: CallContext, input: dict[str, Any], offered: Collection[str], rule: str = ""
) -> list[BaseMessage]:
    text = str(input.get("text", ""))
    if len(text) > MAX_MATERIAL_CHARS:
        raise TraitError(
            "input_too_large",
            f"This is {len(text):,} characters; the limit is {MAX_MATERIAL_CHARS:,}.",
        )
    material = _material(
        f"{_to_answer(ctx)}\n{text}",
        await ctx.results(),
        ctx.document,
        ctx.file,
        _hand_offs(ctx.mini_mes, ctx.recommended_hand_off, ctx.later_traits),
        component=ctx.picked_component,
        tools=[name for name in ctx.tools if name in offered],
    )
    earlier = await _earlier_turns(ctx) if ctx.needs_context is not False else []
    instructions = _system_prompt(ctx.mini_me_name, bool(ctx.steps), ctx.trait.instructions)
    if rule:
        instructions = f"{instructions}\n\n{rule}"
    return _messages(_merged(_turns(instructions, earlier, ctx.steps, material)))


async def converse(
    ctx: CallContext,
    chat: Any,
    messages: list[BaseMessage],
    model: Model,
    offered: dict[str, Any],
    key: Secret,
) -> None:
    """Asks until the model answers without tools, running its calls for `MAX_TOOL_ROUNDS`."""
    tool_rounds = 0
    wrote = False
    results_size = 0
    while not ctx.cancelled.is_set():
        last = tool_rounds >= MAX_TOOL_ROUNDS
        if last:
            messages.append(HumanMessage(LAST_ROUND))
        reply = await _answer(ctx, chat, messages, model, key, separate=wrote)
        if reply is None:
            return
        said = bool(str(reply.text))
        wrote = wrote or said
        if not _has_calls(reply):
            return
        if last:
            if said:
                return
            raise TraitError(
                "tool_rounds_used",
                f"{model.model} kept calling tools after using all {MAX_TOOL_ROUNDS} rounds "
                "of tool calls, without answering. Try again, or choose another model in "
                "Settings.",
            )
        tool_rounds += 1
        messages.append(reply)
        for call in reply.tool_calls:
            if ctx.cancelled.is_set():
                return
            result = await run_tool(ctx, offered, call)
            if results_size + len(result) > MAX_TOOL_RESULT_CHARS:
                result = _over_budget(len(result), MAX_TOOL_RESULT_CHARS - results_size)
            results_size += len(result)
            debug.record_tool(str(call.get("name")), call.get("args"), result)
            messages.append(ToolMessage(content=result, tool_call_id=call["id"]))
        # Providers expect a result for every call the reply holds, malformed ones included.
        for call in reply.invalid_tool_calls:
            if call.get("id"):
                messages.append(ToolMessage(content=_malformed(call), tool_call_id=call["id"]))


def _over_budget(size: int, left: int) -> str:
    """Told to the model instead of a result of `size` characters, more than the `left` ones."""
    return json.dumps(
        {
            "error": f"This result has {size:,} characters, more than the {max(left, 0):,} "
            "left for tool results in this reply. Answer with what you have read, or read a "
            "smaller part."
        }
    )


def _has_calls(reply: AIMessage) -> bool:
    return bool(reply.tool_calls or reply.invalid_tool_calls)


def _malformed(call: dict[str, Any]) -> str:
    """The result told to the model for a tool call whose arguments are not a JSON object."""
    detail = f" ({call['error']})" if call.get("error") else ""
    return json.dumps(
        {
            "error": f"The arguments for {call.get('name')} were not a JSON object{detail}. "
            "Call it again with a JSON object as its arguments."
        },
        ensure_ascii=False,
    )


async def _answer(
    ctx: CallContext,
    chat: Any,
    messages: list[BaseMessage],
    model: Model,
    key: Secret,
    separate: bool = False,
) -> AIMessage | None:
    """One round: streams text into the call and returns the whole message, or None if cancelled.
    Asks again on an empty answer; with `separate`, the text starts a new paragraph."""
    name = PROVIDER_NAMES[model.provider]
    for _ in range(EMPTY_ANSWER_TRIES):
        started = False

        def write(text: str) -> None:
            nonlocal started
            if separate and not started:
                ctx.write(PARAGRAPH_BREAK)
            started = True
            ctx.write(text)

        try:
            streamed = await reported_stream(chat, messages, write, ctx, model)
        except TraitError:
            raise
        except Exception as error:
            log_error(error, model, key.reveal())
            raise provider_error(error, model) from None
        if streamed.cancelled:
            return None
        wrote, ending, reply = streamed.wrote, streamed.ending, streamed.reply
        if wrote and filtered(ending):
            print(f"[model] {name} stopped an answer: {ending}", file=sys.stderr, flush=True)
            raise TraitError(
                "provider_refused",
                f"{name}'s content filter stopped {model.model} partway through this "
                "answer. Rephrase it, ask in a new Conversation, or choose another model "
                "in Settings.",
            )
        if wrote or (reply is not None and _has_calls(reply)):
            return reply
        # Some providers end a stream empty, reporting a failure only in the finish reason.
        print(f"[model] {name} sent an empty answer: {ending}", file=sys.stderr, flush=True)
        if filtered(ending):
            raise TraitError(
                "provider_refused",
                f"{model.model} declined to answer: {name}'s content filter stopped it. "
                "Rephrase it, ask in a new Conversation, or choose another model in "
                "Settings.",
            )
    raise TraitError(
        "provider_empty",
        f"{name} sent an empty answer twice. Try again, or choose another model in Settings.",
    )


async def run_tool(ctx: CallContext, offered: dict[str, Any], call: dict[str, Any]) -> str:
    """Runs one tool call and returns its result, or its failure, as JSON for the model."""
    name = str(call.get("name"))
    tool = offered.get(name)
    if tool is None:
        return json.dumps({"error": f"There is no tool called {call.get('name')!r}."})
    args = call.get("args") or {}
    asset_id = str(args.get("asset_id") or "")
    was_table_cached = ctx is not None and bool(asset_id) and ("table", asset_id) in ctx.reads
    try:
        result = await tool.call(ctx, args)
    except TraitError as error:
        # The reply ended: nothing further can be saved or shown.
        if error.code == "call_not_active":
            raise
        return json.dumps({"error": str(error)}, ensure_ascii=False)
    except Exception:
        # A fault in the tool: logged, and the model is told only that it failed.
        print(f"[model] {tool.name} failed:", file=sys.stderr, flush=True)
        traceback.print_exc(file=sys.stderr)
        return json.dumps({"error": f"{tool.name} failed unexpectedly."})
    if ctx is not None:
        await _record_tool_logic(ctx, name, args, result, was_table_cached=was_table_cached)
    return json.dumps(result, ensure_ascii=False, default=str)


async def _record_tool_logic(
    ctx: CallContext,
    name: str,
    args: dict[str, Any],
    result: dict[str, Any],
    *,
    was_table_cached: bool,
) -> None:
    if name == "read_file":
        _record_read_file(ctx, args, result, was_table_cached=was_table_cached)
    elif name == "read_component":
        kind = str(result.get("kind") or "component").replace("-", " ").replace("_", " ")
        author = await _component_author(ctx, str(args.get("component_id") or ""))
        ctx.logic("action", f"Read {kind} component from {author}" if author else f"Read {kind} component")
    elif name == "save_file":
        saved_name = str(result.get("name") or args.get("name") or "")
        if saved_name:
            ctx.logic("action", f"Saved {saved_name}")
    elif name == "show_table":
        await _record_show_table(ctx, args, result)
    elif name == "show_image":
        image_name = await _asset_name(ctx, str(args.get("asset_id") or ""))
        ctx.logic("action", f"Showed image {image_name}" if image_name else "Showed an image")
    elif name == "write_document":
        title = str(args.get("title") or "").strip()
        doc_name = str(result.get("name") or "")
        if title and doc_name:
            ctx.logic("action", f'Created document "{title}" ({doc_name})')
        elif title:
            ctx.logic("action", f'Created document "{title}"')
        elif doc_name:
            ctx.logic("action", f"Created document {doc_name}")
    elif name == "suggest":
        doc_id = str(args.get("document_id") or "")
        doc_name = (
            str(ctx.document.get("name") or "")
            if ctx.document and str(ctx.document.get("asset_id") or "") == doc_id
            else ""
        )
        if not doc_name:
            doc_name = await _asset_name(ctx, doc_id)
        ctx.logic(
            "action",
            f"Suggested an edit to {doc_name}" if doc_name else "Suggested an edit to a document",
        )
    elif name == "hand_off":
        target = str(result.get("handed_to") or args.get("mini_me") or "")
        if target:
            file_id = str(args.get("file") or "")
            file_name = await _asset_name(ctx, file_id) if file_id else ""
            detail = f" with {file_name}" if file_name else ""
            ctx.logic("action", f"Handed off follow-up to {target}{detail}")
    elif name == "run_python":
        await _record_run_python(ctx, args, result)


def _record_read_file(
    ctx: CallContext,
    args: dict[str, Any],
    result: dict[str, Any],
    *,
    was_table_cached: bool,
) -> None:
    file_name = str(result.get("name") or "")
    if not file_name:
        return
    start = int(result.get("start") or 0)
    if "total_rows" in result:
        total_rows = int(result["total_rows"])
        table = ctx.reads.get(("table", str(args.get("asset_id") or "")))
        cols = table.frame.shape[1] if table is not None else None
        if start > 0:
            ctx.logic(
                "action",
                f"Read more rows of {file_name} from row {start + 1:,} "
                f"({_plural(total_rows, 'row')} total)",
            )
        else:
            size = (
                f"{_plural(total_rows, 'row')}, {_plural(cols, 'column')}"
                if cols is not None
                else _plural(total_rows, "row")
            )
            if table is not None and table.sheet is not None:
                ctx.logic("action", f'Read sheet "{table.sheet}" of {file_name} ({size})')
            else:
                ctx.logic("action", f"Read {file_name} ({size})")
        if not was_table_cached and table is not None and table.sheet_defaulted and table.sheet:
            _record_default_sheet(ctx, table)
    else:
        total_chars = int(result.get("total_characters") or 0)
        if start > 0:
            ctx.logic(
                "action",
                f"Read more of {file_name} from character {start + 1:,} "
                f"({_plural(total_chars, 'character')} total)",
            )
        else:
            ctx.logic("action", f"Read {file_name} ({_plural(total_chars, 'character')})")


async def _record_show_table(
    ctx: CallContext, args: dict[str, Any], result: dict[str, Any]
) -> None:
    cid = str(result.get("component_id") or "")
    target = [cid] if cid else []
    total_rows = int(result.get("total_rows") or 0)
    asset_id = str(args.get("asset_id") or "")
    if asset_id:
        table = ctx.reads.get(("table", asset_id))
        file_name = table.name if table is not None else await _asset_name(ctx, asset_id)
        if table is not None and table.sheet is not None:
            ctx.logic(
                "action",
                f'Showed sheet "{table.sheet}" of {file_name} as a table '
                f"({_plural(total_rows, 'row')})",
                component_ids=target,
            )
        else:
            label = file_name or "a file"
            ctx.logic(
                "action",
                f"Showed {label} as a table ({_plural(total_rows, 'row')})",
                component_ids=target,
            )
        if table is not None and table.sheet_defaulted and table.sheet:
            _record_default_sheet(ctx, table, component_ids=target)
        return
    cols = len(args.get("columns") or [])
    title = str(args.get("title") or "").strip()
    size = f"{_plural(total_rows, 'row')}, {_plural(cols, 'column')}"
    label = f'Showed table "{title}" ({size})' if title else f"Showed table ({size})"
    ctx.logic("action", label, component_ids=target)


async def _record_run_python(
    ctx: CallContext, args: dict[str, Any], result: dict[str, Any]
) -> None:
    if "declined" in result:
        ctx.logic("action", "Python run was declined")
        return
    if isinstance(result.get("error"), str):
        ctx.logic("action", "Could not run Python")
        return
    assets = await _asset_names(ctx)
    inputs = [assets[str(aid)] for aid in (args.get("inputs") or []) if str(aid) in assets]
    saved = [
        str(item["name"])
        for item in (result.get("saved") or [])
        if isinstance(item, dict) and item.get("name")
    ]
    base = f"Ran Python on {_listed(inputs)}" if inputs else "Ran Python"
    if isinstance(result.get("error"), dict):
        if saved:
            ctx.logic("action", f"{base} (stopped with an error; saved {_listed(saved)})")
        else:
            ctx.logic("action", f"{base} (stopped with an error)")
    elif saved:
        ctx.logic("action", f"{base} and saved {_listed(saved)}")
    else:
        ctx.logic("action", base)


def _record_default_sheet(
    ctx: CallContext, table: Any, *, component_ids: Sequence[str] = ()
) -> None:
    # Imported here: tables.py loads pandas, which non-table tool calls never need.
    from mini_me_sidecar.adapters.data.tables import default_sheet_assumption

    text, correction = default_sheet_assumption(table.name, table.sheet, table.sheets)
    ctx.logic("assumption", text, component_ids=component_ids, correction=correction)


async def _asset_names(ctx: CallContext) -> dict[str, str]:
    try:
        found = await ctx.results()
    except CoreRequestError:
        return {}
    return {
        str(asset["id"]): str(asset["name"])
        for asset in (found.get("assets") or [])
        if asset.get("id") and asset.get("name")
    }


async def _asset_name(ctx: CallContext, asset_id: str) -> str:
    if not asset_id:
        return ""
    return (await _asset_names(ctx)).get(asset_id, "")


async def _component_author(ctx: CallContext, component_id: str) -> str:
    if not component_id:
        return ""
    try:
        found = await ctx.results()
    except CoreRequestError:
        return ""
    for component in found.get("components") or []:
        if str(component.get("id") or "") == component_id:
            return str(component.get("author") or "")
    return ""


def _plural(count: int, singular: str) -> str:
    return f"{count:,} {singular if count == 1 else singular + 's'}"


def _listed(items: Sequence[str]) -> str:
    if not items:
        return ""
    return ", ".join(items[:-1]) + (" and " if len(items) > 1 else "") + items[-1]


def _material(
    text: str,
    results: dict[str, Any],
    document: dict[str, Any] | None = None,
    picked: dict[str, Any] | None = None,
    hand_offs: str = "",
    component: dict[str, Any] | None = None,
    tools: list[str] | None = None,
) -> str:
    """The user prompt: a comment's passage of `document`, `text`, the Conversation's files
    and components by ID without content (marking routing's `picked` file and `component`),
    routing's likely `tools`, and `hand_offs`."""
    files = (results.get("assets") or [])[:MAX_LISTED]
    picked_id = (picked or {}).get("asset_id")
    component_id = (component or {}).get("component_id")
    components = (results.get("components") or [])[:MAX_LISTED]
    parts = []
    if document:
        parts.append(
            f"This comment is about a passage of the document {document.get('name')} "
            f"(ID: {document.get('asset_id')}), which read_file reads in full:\n"
            f'"""\n{document.get("passage", "")}\n"""'
        )
    parts.append(text)
    if files:
        lines = [
            f"- {f.get('name')} (ID: {f.get('id')})"
            + (" — in this message" if f.get("current") else "")
            + (" — probably the file the user means" if f.get("id") == picked_id else "")
            for f in files
        ]
        parts.append("Files in this Conversation:\n" + "\n".join(lines))
    if components:
        lines = [
            f"- {c.get('kind')} from {c.get('author')} (ID: {c.get('id')})"
            + (" — probably the component the user means" if c.get("id") == component_id else "")
            for c in components
        ]
        parts.append("Interactive Components in this Conversation:\n" + "\n".join(lines))
    if tools:
        parts.append(f"Likely useful: {', '.join(tools)}")
    parts.append(hand_offs)
    return "\n\n".join(p for p in parts if p)


def _hand_offs(
    mini_mes: list[dict[str, Any]], recommended: dict[str, Any] | None, later: list[str]
) -> str:
    """The Mini-Mes to hand off to, routing's `recommended` one, and the `later` Traits of the
    Workflow, whose work is not handed off."""
    parts = []
    if mini_mes:
        lines = [f"- {mini_me_text(m)}" for m in mini_mes]
        parts.append("Mini-Mes you can hand off to:\n" + "\n".join(lines))
    wanted = (recommended or {}).get("mini_me_id")
    name = next((m.get("name") for m in mini_mes if m.get("id") == wanted), None)
    if name:
        parts.append(
            f"It's suggested that {name} handle the part of the request you don't cover; hand "
            "it off with the hand_off tool if so."
        )
    if later:
        parts.append(
            f"Your Workflow runs these Traits after you: {', '.join(later)}. "
            "Don't hand off their work."
        )
    return "\n\n".join(parts)


async def _earlier_turns(ctx: CallContext) -> list[tuple[str, str]]:
    """Earlier messages as chat turns; other Mini-Mes' replies go on the user's side, because
    models copy any name prefix they see on their own turns."""
    history = await ctx.history()
    turns: list[tuple[str, str]] = []
    for entry in history.get("messages") or []:
        content = str(entry.get("content", ""))
        files = entry.get("files") or []
        if files:
            content += f"\n(files: {', '.join(files)})"
        if entry.get("author") == "user":
            turns.append(("human", content))
            continue
        if not entry.get("complete", True):
            content += " [stopped before finishing]"
        name = entry.get("name")
        if name == ctx.mini_me_name:
            turns.append(("ai", content))
        else:
            turns.append(("human", f"{name} replied:\n{content}"))
    # Also keeps the chat from opening with an assistant turn, which some providers reject.
    if history.get("truncated") or (turns and turns[0][0] == "ai"):
        turns.insert(0, ("human", "(earlier messages were left out)"))
    return turns


def _to_answer(ctx: CallContext) -> str:
    author = ctx.message.get("author") or {}
    if author.get("kind") != "mini_me":
        return "The user's new message, to answer now:"
    asker = next((m for m in ctx.mini_mes if str(m.get("id")) == author.get("id")), {})
    return f"{asker.get('name') or 'Another Mini-Me'}'s request, handed to you, to answer now:"


def _system_prompt(mini_me_name: str | None, in_workflow: bool, instructions: str | None) -> str:
    """Who the model is and works for, how to reply, then the Trait's instructions."""
    preamble = f"{RESEARCH_CONTEXT} {REPLY_RULE}"
    if mini_me_name:
        preamble = f"You are {mini_me_name}, a Mini-Me. {preamble}"
        if in_workflow:
            preamble += " " + WORKFLOW_RULE.format(name=mini_me_name)
    elif in_workflow:
        preamble += " " + WORKFLOW_RULE.format(name="this Mini-Me")
    return f"{preamble} {FILES_RULE}\n\n{instructions or ''}"


def _turns(
    instructions: str,
    earlier: list[tuple[str, str]],
    steps: list[dict[str, Any]],
    material: str,
) -> list[tuple[str, str]]:
    """Instructions, earlier messages, earlier Steps' outputs, then the material."""
    turns = [("system", instructions), *earlier]
    if steps:
        turns.append(("human", earlier_outputs_text(steps)))
    turns.append(("human", material))
    return turns


def _merged(turns: list[tuple[str, str]]) -> list[tuple[str, str]]:
    """Joins consecutive same-role turns, since Anthropic and Google expect roles to alternate."""
    merged: list[tuple[str, str]] = []
    for role, content in turns:
        if merged and merged[-1][0] == role and role != "system":
            merged[-1] = (role, f"{merged[-1][1]}\n\n{content}")
        else:
            merged.append((role, content))
    return merged


def _messages(turns: list[tuple[str, str]]) -> list[BaseMessage]:
    """`turns` as LangChain messages, which tool calls and their results can follow."""
    kinds = {"system": SystemMessage, "human": HumanMessage, "ai": AIMessage}
    return [kinds[role](content) for role, content in turns]


# Chunk metadata worth logging when an answer is empty; none of it holds the key or text.
