"""A LangChain chat model per provider, and SDK errors turned into messages the user can act on."""

import asyncio
import re
import sys
import time
from collections.abc import Callable
from dataclasses import dataclass, field
from typing import Any

from pydantic import BaseModel, ValidationError

from mini_me_sidecar import debug
from mini_me_sidecar.adapters.base import require_model
from mini_me_sidecar.context import CallContext, Model, TraitError

PROVIDER_NAMES = {
    "openai": "OpenAI",
    "anthropic": "Anthropic",
    "google": "Google",
    "openrouter": "OpenRouter",
    "custom": "Custom",
}

OPENROUTER_URL = "https://openrouter.ai/api/v1"

# Both SDKs refuse to send a request without a key; servers without auth ignore this one.
NO_KEY = "not-needed"

HTTP_STATUS = re.compile(r"\b([45]\d\d)\b")

# Errors for a model that cannot call tools; checked before the status, which is often a 404.
NO_TOOLS = re.compile(
    r"support(s|ing)? tool|tool use|tool_use|tools? (are|is) not supported|function call",
    re.IGNORECASE,
)

# Errors for a model that takes tools but cannot be forced to call one.
NO_FORCED_TOOL = re.compile(r"tool_choice.{0,80}not supported", re.IGNORECASE | re.DOTALL)

# Errors for a request longer than the model's context.
TOO_LONG = re.compile(
    r"context[ _](length|window)|prompt is too long|too many tokens|maximum.{0,30}tokens|"
    r"tokens?.{0,30}exceed",
    re.IGNORECASE,
)

# Shapes of provider API keys, removed from logged errors along with the key itself.
KEY_LIKE = re.compile(r"\b(sk-[\w-]+|AIza[\w-]+)")

MAX_LOGGED_CHARS = 600

# Anthropic requires an output limit; this leaves room for long summaries.
ANTHROPIC_MAX_TOKENS = 4096

# Finish reasons of a provider's safety filter; asking again gets the same verdict.
REFUSED = {"content_filter", "refusal"}

ENDING_FIELDS = ("finish_reason", "stop_reason", "model_name", "error")


@dataclass
class Streamed:
    wrote: bool = False
    ending: dict[str, Any] = field(default_factory=dict)
    reply: Any = None
    cancelled: bool = False
    # `time.monotonic()` at the first chunk, for `ttft_ms`; None when none ever arrived.
    first_chunk_at: float | None = None


async def stream(
    chat: Any,
    messages: list[Any],
    write: Callable[[str], None],
    cancelled: asyncio.Event | None = None,
) -> Streamed:
    streamed = Streamed()
    async for chunk in chat.astream(messages):
        if streamed.first_chunk_at is None:
            streamed.first_chunk_at = time.monotonic()
        if cancelled is not None and cancelled.is_set():
            streamed.cancelled = True
            return streamed
        metadata = getattr(chunk, "response_metadata", None) or {}
        ending = {k: metadata[k] for k in ENDING_FIELDS if metadata.get(k) is not None}
        streamed.ending.update(ending)
        if usage := getattr(chunk, "usage_metadata", None):
            streamed.ending["usage"] = dict(usage)
        # `text` joins the chunk's text blocks, whatever shape the provider sends.
        if text := str(chunk.text):
            write(text)
            streamed.wrote = True
        streamed.reply = chunk if streamed.reply is None else streamed.reply + chunk
    return streamed


async def reported_stream(
    chat: Any,
    messages: list[Any],
    write: Callable[[str], None],
    ctx: CallContext,
    model: Model,
) -> Streamed:
    """`stream()` reported as one model invocation of `ctx`'s call, finished on every exit path.
    A provider error is reported and raised on as it came, for the caller to turn into a message.
    An answer the provider completed is a success even when a content filter or an empty answer
    makes it the call's failure."""
    invocation_id, began = ctx.model_call_started(model)
    try:
        streamed = await stream(chat, messages, write, ctx.cancelled)
    except TraitError as error:
        ctx.model_call_finished(invocation_id, began, status="failed", error_code=error.code)
        raise
    except asyncio.CancelledError:
        # Cancelling the task is not an Exception, so this path needs its own report: it is how a
        # run that outlives the cancellation grace period leaves a provider call.
        ctx.model_call_finished(invocation_id, began, status="cancelled")
        raise
    except Exception as error:
        ctx.model_call_finished(
            invocation_id, began, status="failed", error_code=classify_error(error)
        )
        raise
    if streamed.cancelled:
        ctx.model_call_finished(invocation_id, began, status="cancelled")
        return streamed
    usage = streamed.ending.get("usage") or {}
    ctx.model_call_finished(
        invocation_id,
        began,
        status="success",
        tokens_in=usage.get("input_tokens"),
        tokens_out=usage.get("output_tokens"),
        ttft_ms=(
            round((streamed.first_chunk_at - began) * 1000)
            if streamed.first_chunk_at is not None
            else None
        ),
    )
    return streamed


def chat_model(model: Model, key: str) -> Any:
    """Records its calls inside `debug.recording`. Integrations are imported here so the
    sidecar starts quickly and an unused provider's package never loads."""
    callbacks = debug.callbacks(model, classify_error)
    match model.provider:
        case "openai":
            return openai_chat(model, key, None, callbacks)
        case "openrouter":
            return openai_chat(model, key, OPENROUTER_URL, callbacks)
        case "anthropic":
            return anthropic_chat(model, key, None, callbacks)
        case "google":
            from langchain_google_genai import ChatGoogleGenerativeAI

            return ChatGoogleGenerativeAI(
                model=model.model, google_api_key=key, callbacks=callbacks
            )
        case "custom":
            chat = anthropic_chat if model.api_format == "anthropic" else openai_chat
            return chat(model, key or NO_KEY, model.endpoint, callbacks)
    raise TraitError("provider_unavailable", f"Unknown provider {model.provider!r}.")


def openai_chat(model: Model, key: str, base_url: str | None, callbacks: Any) -> Any:
    from langchain_openai import ChatOpenAI

    return ChatOpenAI(model=model.model, api_key=key, base_url=base_url, callbacks=callbacks)


def anthropic_chat(model: Model, key: str, base_url: str | None, callbacks: Any) -> Any:
    from langchain_anthropic import ChatAnthropic

    return ChatAnthropic(
        model=model.model,
        api_key=key,
        base_url=base_url,
        max_tokens=ANTHROPIC_MAX_TOKENS,
        callbacks=callbacks,
    )


def _answered(reply: Any) -> Any:
    """The AI message an `ainvoke` answered with: `with_structured_output(include_raw=True)`
    wraps it in a dict under `raw`, every other runnable returns it as it is."""
    return reply["raw"] if isinstance(reply, dict) else reply


async def _invoked(
    runnable: Any, turns: list[Any], ctx: CallContext | None, model: Model | None
) -> Any:
    """The AI message of one `runnable.ainvoke(turns)`, reported as its own model invocation
    when `ctx` and `model` are both given. `ttft_ms` is left unset: nothing streams here, so
    there is no first chunk to time."""
    if ctx is None or model is None:
        return _answered(await runnable.ainvoke(turns))
    invocation_id, began = ctx.model_call_started(model)
    try:
        reply = _answered(await runnable.ainvoke(turns))
    except asyncio.CancelledError:
        ctx.model_call_finished(invocation_id, began, status="cancelled")
        raise
    except Exception as error:
        ctx.model_call_finished(
            invocation_id, began, status="failed", error_code=classify_error(error)
        )
        raise
    usage = getattr(reply, "usage_metadata", None) or {}
    ctx.model_call_finished(
        invocation_id,
        began,
        status="success",
        tokens_in=usage.get("input_tokens"),
        tokens_out=usage.get("output_tokens"),
    )
    return reply


async def structured_arguments(
    chat: Any,
    schema: type[BaseModel],
    turns: list[Any],
    ctx: CallContext | None = None,
    model: Model | None = None,
) -> Any:
    """The arguments the model called `schema`'s tool with, not yet checked against it, or
    None. A model refusing the forced tool call (as some do with thinking on) is offered the
    tool instead, as a second provider call reported as its own invocation. `ctx` and `model`
    together turn reporting on; a caller with no run to attribute an invocation to passes
    neither."""
    try:
        forced = chat.with_structured_output(schema, method="function_calling", include_raw=True)
        reply = await _invoked(forced, turns, ctx, model)
    except Exception as error:
        if not NO_FORCED_TOOL.search(str(error)):
            raise
        offered = chat.bind_tools([schema], tool_choice="auto")
        reply = await _invoked(offered, turns, ctx, model)
    calls = getattr(reply, "tool_calls", None) or []
    return calls[0]["args"] if calls else None


async def structured_answer(chat: Any, schema: type[BaseModel], turns: list[Any]) -> Any:
    """An instance of `schema`, or None when the answer does not fit it."""
    try:
        return schema.model_validate(await structured_arguments(chat, schema, turns))
    except ValidationError:
        return None


async def ask_arguments(ctx: CallContext, schema: type[BaseModel], turns: list[Any]) -> Any:
    """The model's arguments for `schema`'s tool, unchecked, or None; errors become
    `provider_error`s."""
    model = require_model(ctx)
    key = await ctx.secret(model.provider)
    try:
        return await structured_arguments(
            chat_model(model, key.reveal()), schema, turns, ctx=ctx, model=model
        )
    except TraitError:
        raise
    except Exception as error:
        log_error(error, model, key.reveal())
        raise provider_error(error, model) from None


async def ask_structured(ctx: CallContext, schema: type[BaseModel], turns: list[Any]) -> Any:
    """An instance of `schema`, or None when the answer does not fit it; other errors become
    `provider_error`s."""
    arguments = await ask_arguments(ctx, schema, turns)
    try:
        return schema.model_validate(arguments)
    except ValidationError as error:
        log_error(error, require_model(ctx), "")
        return None


def filtered(ending: dict[str, Any]) -> bool:
    """Whether the provider ended the stream because a content filter or refusal stopped it."""
    return ending.get("finish_reason") in REFUSED or ending.get("stop_reason") in REFUSED


def _status_of(error: BaseException) -> int | None:
    """The HTTP-like status `error` carries, read from the SDK's own field or its text."""
    # `status_code` on OpenAI and Anthropic errors, `code` on Google ones; integrations that
    # wrap the SDK's error keep the status only in the text.
    status = getattr(error, "status_code", None)
    if not isinstance(status, int):
        code = getattr(error, "code", None)
        status = code if isinstance(code, int) else None
    if status is None and (found := HTTP_STATUS.search(str(error))):
        status = int(found.group(1))
    return status


def classify_error(error: BaseException) -> str:
    """The normalized `error_code` for `error` alone, for a `model_calls`/debug-entry report —
    never the raw provider text, which may echo a request detail or the key."""
    status = _status_of(error)
    if NO_FORCED_TOOL.search(str(error)) or NO_TOOLS.search(str(error)):
        return "tools_unsupported"
    if TOO_LONG.search(str(error)):
        return "provider_context"
    if status in (401, 403) or (status == 400 and "api key" in str(error).lower()):
        return "provider_auth"
    if status == 404:
        return "provider_model"
    if status in (402, 429):
        return "provider_rate_limit"
    return "provider_unavailable"


def provider_error(error: Exception, model: Model) -> TraitError:
    """An error the user can act on; the provider's text, which may echo the key, is never shown."""
    name = PROVIDER_NAMES[model.provider]
    status = _status_of(error)

    # The text only picks a message; it is never shown.
    if NO_FORCED_TOOL.search(str(error)):
        return TraitError(
            "tools_unsupported",
            f"{model.model} cannot be made to call a tool, which this step needs. Choose "
            "another model in Settings.",
        )
    if NO_TOOLS.search(str(error)):
        return TraitError(
            "tools_unsupported",
            f"{model.model} cannot use tools, which this Mini-Me needs. Choose another model in "
            "Settings.",
        )
    if TOO_LONG.search(str(error)):
        return TraitError(
            "provider_context",
            f"The Conversation and its files are too long for {model.model}. Start a new "
            "Conversation or choose a model that reads more at once in Settings.",
        )

    # Google answers an invalid key with 400 rather than 401.
    if status in (401, 403) or (status == 400 and "api key" in str(error).lower()):
        return TraitError(
            "provider_auth",
            f"{name} rejected the API key. Replace it in Settings.",
        )
    if status == 404:
        return TraitError(
            "provider_model",
            f"{name} has no model called {model.model!r}, or does not offer it right now. "
            "Check the model in Settings or choose another.",
        )
    if status in (402, 429):
        return TraitError(
            "provider_rate_limit",
            f"{name} is limiting requests or the account is out of credit. "
            "Try again later or check your account.",
        )
    if status is None and model.provider == "custom":
        return TraitError(
            "provider_unavailable",
            f"Could not reach the Custom endpoint {model.endpoint}. Check that the server is "
            "running and the endpoint in Settings is right.",
        )
    if status is None:
        return TraitError(
            "provider_unavailable",
            f"Could not reach {name}. Check your internet connection and try again.",
        )
    return TraitError(
        "provider_unavailable",
        f"{name} could not answer (HTTP {status}). Try again later.",
    )


def log_error(error: Exception, model: Model, key: str) -> None:
    """Logs `error` with anything key-like removed; the user sees only `provider_error`."""
    text = str(error).replace(key, "[redacted]") if key else str(error)
    text = KEY_LIKE.sub("[redacted]", text)[:MAX_LOGGED_CHARS]
    status = getattr(error, "status_code", None)
    print(
        f"[{model.provider}] {type(error).__name__} (status {status}): {text}",
        file=sys.stderr,
        flush=True,
    )
