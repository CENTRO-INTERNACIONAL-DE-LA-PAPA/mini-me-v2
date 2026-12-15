from typing import Any

from mini_me_sidecar.context import CallContext
from mini_me_sidecar.tools.base import ToolError, find_asset

# The most characters of a text file one read returns.
READ_CHARS = 100_000

# As in `adapters.data.tables`, repeated so that reading a text file does not load pandas.
TABLE_EXTENSIONS = (".csv", ".tsv", ".xlsx")


async def read_file(
    ctx: CallContext, asset_id: str, start: int = 0, rows: int | None = None
) -> dict[str, Any]:
    """Part of one of the Conversation's files: a table's rows from row `start`, or a text
    file's characters from character `start`, with the totals to read the rest."""
    if start < 0:
        raise ToolError("start cannot be negative.")
    asset = await find_asset(ctx, asset_id)
    name = str(asset.get("name", ""))
    if name.lower().endswith(TABLE_EXTENSIONS):
        # Imported here: the table tools load pandas, which reading a text file never needs.
        from mini_me_sidecar.tools.tables import read_table, table_result

        table = ctx.reads.get(("table", asset_id))
        if table is None:
            table = ctx.reads[("table", asset_id)] = await read_table(ctx, asset_id, name)
        return {"name": name, **table_result(table, start, rows)}
    text = ctx.reads.get(("text", asset_id))
    if text is None:
        ctx.progress(f"Reading {name}")
        data = await ctx.read_asset(asset_id)
        try:
            text = data.decode("utf-8-sig")
        except UnicodeDecodeError:
            raise ToolError(
                f"{name} is not a text file or a table, so it cannot be read.", "unreadable"
            ) from None
        ctx.reads[("text", asset_id)] = text
    return {"name": name, **text_result(text, start)}


def text_result(text: str, start: int) -> dict[str, Any]:
    """Up to `READ_CHARS` characters of `text` from `start`, and whether more follow."""
    part = text[start : start + READ_CHARS]
    return {
        "start": start,
        "total_characters": len(text),
        "more": start + len(part) < len(text),
        "content": part,
    }
