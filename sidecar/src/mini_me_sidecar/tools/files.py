"""Saving files in the Project."""

import json
from pathlib import PurePosixPath
from typing import Any

from mini_me_sidecar.context import CallContext, CoreRequestError
from mini_me_sidecar.tools.base import ToolError

# The core's limit for a written file.
MAX_FILE_BYTES = 32 * 1024 * 1024

MAX_TEXT_FILE_BYTES = 2 * 1024 * 1024

# The files a model may save, by extension.
TEXT_MEDIA_TYPES = {
    ".csv": "text/csv",
    ".tsv": "text/tab-separated-values",
    ".txt": "text/plain",
    ".md": "text/markdown",
    ".json": "application/json",
}


def check_file(name: str, content: str) -> tuple[str, bytes]:
    """The media type and bytes of a text file a model asks to save."""
    if not name.strip() or "/" in name or "\\" in name:
        raise ToolError("Use a plain file name, such as sample-yields.csv, without folders.")
    media_type = TEXT_MEDIA_TYPES.get(PurePosixPath(name).suffix.lower())
    if media_type is None:
        raise ToolError("Only CSV, TSV, TXT, Markdown and JSON files can be saved.")
    data = content.encode("utf-8")
    if len(data) > MAX_TEXT_FILE_BYTES:
        raise ToolError(f"{name} would be larger than 2 MiB; save a smaller file.")
    if media_type == "application/json":
        try:
            json.loads(content)
        except json.JSONDecodeError as error:
            raise ToolError(f"{name} is not valid JSON: {error}") from None
    return media_type, data


async def save_file(
    ctx: CallContext, name: str, media_type: str, data: bytes, hidden: bool = False
) -> dict[str, Any]:
    """Saves `data` as the Asset `name`, attached to the reply unless `hidden`; returns
    `{ asset_id, name }`."""
    if len(data) > MAX_FILE_BYTES:
        raise ToolError(f"{name} is larger than 32 MiB, so it was not saved.", "file_too_large")
    ctx.progress(f"Saving {name}")
    try:
        asset = await ctx.write_asset(name, media_type, data, hidden)
    except CoreRequestError as error:
        hint = " Use a plain file name, without folders." if error.code == "invalid_input" else ""
        raise ToolError(f"{name} was not saved: {error}.{hint}", error.code) from None
    return {"asset_id": asset["id"], "name": asset["name"]}


async def save_text_file(ctx: CallContext, name: str, content: str) -> dict[str, Any]:
    """The form of `save_file` offered to models: a text file, at most 2 MiB."""
    media_type, data = check_file(name, content)
    return await save_file(ctx, name, media_type, data)
