"""The forms of the tools offered to a model: each tool's name, what the model is told about
it, the JSON Schema of its arguments, and the function that runs it."""

import inspect
from collections.abc import Awaitable, Callable
from dataclasses import dataclass
from typing import Any

from mini_me_sidecar.context import CallContext
from mini_me_sidecar.tools.base import ToolError
from mini_me_sidecar.tools.components import read_component
from mini_me_sidecar.tools.documents import suggest, write_document
from mini_me_sidecar.tools.files import save_text_file
from mini_me_sidecar.tools.hand_offs import hand_off
from mini_me_sidecar.tools.images import show_image
from mini_me_sidecar.tools.reading import read_file
from mini_me_sidecar.tools.tables import show_table


@dataclass(frozen=True)
class ModelTool:
    name: str
    description: str
    # JSON Schema of the arguments, as an object whose properties are `run`'s keyword
    # arguments after `ctx`.
    parameters: dict[str, Any]
    run: Callable[..., Awaitable[dict[str, Any]]]

    def schema(self) -> dict[str, Any]:
        """The tool as a function definition for `bind_tools`."""
        return {
            "type": "function",
            "function": {
                "name": self.name,
                "description": self.description,
                "parameters": self.parameters,
            },
        }

    async def call(self, ctx: CallContext, arguments: dict[str, Any]) -> dict[str, Any]:
        """Runs the tool with the model's `arguments`. Raises `ToolError` when they do not
        fit its parameters; arguments it does not know are left out."""
        known = self.parameters["properties"]
        given = {k: _argument(k, v, known[k]) for k, v in arguments.items() if k in known}
        try:
            inspect.signature(self.run).bind(ctx, **given)
        except TypeError as error:
            raise ToolError(f"Wrong arguments for {self.name}: {error}") from None
        return await self.run(ctx, **given)


def _argument(name: str, value: Any, schema: dict[str, Any]) -> Any:
    """`value` for the parameter `name`. Some providers, such as Google, send every number as
    a float, so a whole float becomes an int where the parameter is an integer."""
    if schema.get("type") == "integer" and isinstance(value, float):
        if not value.is_integer():
            raise ToolError(f"{name} must be a whole number.")
        return int(value)
    return value


CELL = {"anyOf": [{"type": "string"}, {"type": "number"}, {"type": "boolean"}, {"type": "null"}]}

MODEL_TOOLS: dict[str, ModelTool] = {
    tool.name: tool
    for tool in [
        ModelTool(
            name="read_file",
            description=(
                "Reads one of the Conversation's files by its ID. A table (CSV, TSV, Excel) "
                "comes back as its description (columns, types, counts, ranges, top values) and "
                "20 rows from `start`; give `rows` to get that many rows instead, at most 500, "
                "only when the answer needs specific rows. To show a table, use show_table with "
                "its ID. A text file comes back as up to 100,000 characters. When `more` is "
                "true, read again from a later `start` (a row number for tables, a character "
                "position for text)."
            ),
            parameters={
                "type": "object",
                "properties": {
                    "asset_id": {"type": "string", "description": "The file's ID."},
                    "start": {
                        "type": "integer",
                        "minimum": 0,
                        "description": "Row or character to start from; 0 by default.",
                    },
                    "rows": {
                        "type": "integer",
                        "minimum": 1,
                        "maximum": 500,
                        "description": "For a table: how many rows to read from `start`.",
                    },
                },
                "required": ["asset_id"],
            },
            run=read_file,
        ),
        ModelTool(
            name="read_component",
            description=(
                "Reads one of the Conversation's Interactive Components by its ID: its kind, "
                "its text and the `source_asset_id` of the file holding its data. Read that "
                "file with read_file for the data itself."
            ),
            parameters={
                "type": "object",
                "properties": {
                    "component_id": {"type": "string", "description": "The component's ID."},
                },
                "required": ["component_id"],
            },
            run=read_component,
        ),
        ModelTool(
            name="save_file",
            description=(
                "Saves a text file in the Project and attaches it to your reply. The name "
                "must end in .csv, .tsv, .txt, .md or .json; the content is at most 2 MiB. "
                "Returns the new file's ID."
            ),
            parameters={
                "type": "object",
                "properties": {
                    "name": {"type": "string", "description": "A plain file name."},
                    "content": {"type": "string", "description": "The whole file's text."},
                },
                "required": ["name", "content"],
            },
            run=save_text_file,
        ),
        ModelTool(
            name="write_document",
            description=(
                "Saves a document the user can open, edit and export as PDF in Mini-Me, and "
                "shows it below your reply. Write the body in Quarto Markdown: headings, "
                "paragraphs, lists, tables and code blocks, without a YAML header; it is at "
                "most 2 MiB. Show an image file of the Project with ![Caption](file name). Use "
                "it when the user asks for a report or a document. Returns the new file's ID."
            ),
            parameters={
                "type": "object",
                "properties": {
                    "title": {"type": "string", "description": "The document's title."},
                    "body": {"type": "string", "description": "The document's Markdown body."},
                },
                "required": ["title", "body"],
            },
            run=write_document,
        ),
        ModelTool(
            name="suggest",
            description=(
                "Suggests a change to a document of the Project, which the user accepts or "
                "discards in the document; it does not change the document itself. Quote the "
                "exact text to replace as read_file shows it, long enough to occur only once in "
                "the document, and give the new text in Quarto Markdown (at most 64 KiB; empty "
                "removes the passage). Show an image file of the Project with "
                "![Caption](file name). Call it once per passage. Returns the suggestion's ID."
            ),
            parameters={
                "type": "object",
                "properties": {
                    "document_id": {"type": "string", "description": "The document's file ID."},
                    "find": {"type": "string", "description": "The exact text to replace."},
                    "text": {"type": "string", "description": "The new text."},
                },
                "required": ["document_id", "find", "text"],
            },
            run=suggest,
        ),
        ModelTool(
            name="show_table",
            description=(
                "Shows a table below your reply. Give either `columns` and `rows` (at most "
                "500 rows, one value per column, dates as YYYY-MM-DD), which are also saved "
                "as a CSV file named after the title, or the `asset_id` of a CSV, TSV or "
                "Excel file of the Conversation."
            ),
            parameters={
                "type": "object",
                "properties": {
                    "title": {"type": "string"},
                    "columns": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "properties": {
                                "name": {"type": "string"},
                                "type": {
                                    "type": "string",
                                    "enum": ["number", "text", "date", "boolean"],
                                },
                            },
                            "required": ["name", "type"],
                        },
                    },
                    "rows": {"type": "array", "items": {"type": "array", "items": CELL}},
                    "asset_id": {"type": "string"},
                },
            },
            run=show_table,
        ),
        ModelTool(
            name="show_image",
            description=(
                "Shows a PNG, JPEG, GIF, WebP or SVG file of the Conversation below your reply, "
                "by its `asset_id`. Show only images that help the answer."
            ),
            parameters={
                "type": "object",
                "properties": {
                    "asset_id": {"type": "string"},
                },
                "required": ["asset_id"],
            },
            run=show_image,
        ),
        ModelTool(
            name="hand_off",
            description=(
                "Hands part of the user's request to another Mini-Me, which answers after your "
                "reply as if the user had asked it. Use it only for work another Mini-Me does "
                "clearly better than you, at most once, and call it before you write your "
                "answer; say in your reply what you handed off. `mini_me` is a name from "
                '"Mini-Mes you can hand off to". Keep `request` to one short sentence: the '
                "other Mini-Me sees the Conversation. Give `file` as the ID of the "
                "Conversation's file it needs, if any."
            ),
            parameters={
                "type": "object",
                "properties": {
                    "mini_me": {"type": "string"},
                    "request": {"type": "string"},
                    "file": {"type": "string"},
                },
                "required": ["mini_me", "request"],
            },
            run=hand_off,
        ),
    ]
}
