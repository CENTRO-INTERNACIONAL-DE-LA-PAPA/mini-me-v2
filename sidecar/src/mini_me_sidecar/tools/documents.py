"""Writes Quarto Markdown (`.qmd`) documents and suggests changes to them."""

from typing import Any

from mini_me_sidecar.context import CallContext, CoreRequestError
from mini_me_sidecar.tools.base import ToolError, add_component
from mini_me_sidecar.tools.files import MAX_TEXT_FILE_BYTES

# The most UTF-8 bytes of the text a suggestion puts in place of a passage.
MAX_SUGGESTION_BYTES = 64 * 1024


async def write_document(ctx: CallContext, title: str, body: str) -> dict[str, Any]:
    """Saves a new document with a card below the reply; returns `{ asset_id, name }`."""
    title = title.strip()
    if not title:
        raise ToolError("A document needs a title.")
    if len(body.encode("utf-8")) > MAX_TEXT_FILE_BYTES:
        raise ToolError(f"{title} would be larger than 2 MiB; write a shorter document.")
    ctx.progress(f"Saving {title}")
    try:
        asset = await ctx.write_document(title, body)
    except CoreRequestError as error:
        raise ToolError(f"{title} was not saved: {error}", error.code) from None
    preview = {"asset_id": asset["id"], "title": title}
    await add_component(ctx, "document", preview, f"Document: {title}", None)
    return {"asset_id": asset["id"], "name": asset["name"]}


async def suggest(ctx: CallContext, document_id: str, find: str, text: str) -> dict[str, Any]:
    """Suggests replacing the passage `find` of a document with `text`, to accept or discard in the
    document; returns `{ suggestion_id }`."""
    if len(text.encode("utf-8")) > MAX_SUGGESTION_BYTES:
        raise ToolError("A suggestion can be at most 64 KiB; suggest a shorter passage.")
    try:
        return await ctx.suggest(document_id, find, text)
    except CoreRequestError as error:
        raise ToolError(f"Nothing was suggested: {error}", error.code) from None
