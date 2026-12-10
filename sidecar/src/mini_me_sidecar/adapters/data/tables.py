"""A data Trait's tables: CSV, TSV and Excel Assets a message tags with `#` or attaches, parsed
with pandas."""

import csv
import io
import re
from collections.abc import Sequence
from dataclasses import dataclass, field
from pathlib import PurePosixPath
from typing import Any

import pandas as pd

from mini_me_sidecar.context import TraitError

TABLE_EXTENSIONS = (".csv", ".tsv", ".xlsx")

MAX_TABLE_BYTES = 100 * 1024 * 1024

# A text column is a date column when this share of its values look like dates.
DATE_SHARE = 0.9

DATE_LIKE = re.compile(r"^\s*\d{1,4}[-/.]\d{1,2}[-/.]\d{1,4}([ T]\d{1,2}:\d{2}(:\d{2})?)?\s*$")

XLSX = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"

NO_TABLE = (
    "Reference a CSV, TSV or Excel (.xlsx) file with # or a table with $, or attach a file."
)


@dataclass
class Table:
    name: str
    frame: pd.DataFrame
    # For a CSV or TSV, the delimiter it was read with; written files keep it.
    delimiter: str | None = None
    # For an Excel file, the sheet read, every sheet it has, and whether the first was defaulted.
    sheet: str | None = None
    sheets: list[str] = field(default_factory=list)
    sheet_defaulted: bool = False
    # The Asset ID of the file the table was read from, when there is one.
    source_id: str | None = None

    @property
    def stem(self) -> str:
        return PurePosixPath(self.name).stem

    @property
    def extension(self) -> str:
        return PurePosixPath(self.name).suffix.lower()


@dataclass(frozen=True)
class TableSource:
    """A table file of the message."""

    asset_id: str
    name: str


@dataclass(frozen=True)
class FallbackTable:
    """A table picked without `#` or an attachment, with its reply note and logic assumption."""

    source: TableSource
    note: str
    assumption: str
    correction: str


def plural(count: int, singular: str, plural_word: str | None = None) -> str:
    word = singular if count == 1 else (plural_word or f"{singular}s")
    return f"{count:,} {word}"


def listed(items: Sequence[str]) -> str:
    """`a`, `a and b`, or `a, b and c`."""
    if not items:
        return ""
    return ", ".join(items[:-1]) + (" and " if len(items) > 1 else "") + items[-1]


def default_sheet_assumption(name: str, sheet: str, sheets: Sequence[str]) -> tuple[str, str]:
    """Assumption text and correction draft when an Excel file defaults to its first sheet."""
    others = [f'"{s}"' for s in sheets if s != sheet]
    extra = f" (other sheets: {listed(others)})" if others else ""
    return (
        f'Used sheet "{sheet}" of {name} as the first sheet{extra}',
        f'Use a different sheet of {name} instead of "{sheet}": ',
    )


def table_sources(message: dict[str, Any]) -> list[TableSource]:
    """`#` table files in message order, then attached tables; each file once."""
    sources: list[TableSource] = []
    seen: set[str] = set()

    def add_file(asset_id: str, name: str) -> None:
        if asset_id not in seen and name.lower().endswith(TABLE_EXTENSIONS):
            seen.add(asset_id)
            sources.append(TableSource(asset_id=asset_id, name=name))

    references = sorted(message.get("text_components") or [], key=lambda c: c.get("start", 0))
    for component in references:
        if component.get("kind") == "asset":
            add_file(str(component.get("id")), str(component.get("label", "")).removeprefix("#"))
    for attachment in message.get("attachments") or []:
        add_file(str(attachment.get("id")), str(attachment.get("name", "")))
    return sources


def fallback_source(
    picked: dict[str, Any] | None, assets: list[dict[str, Any]]
) -> FallbackTable | None:
    """For a message naming no table: routing's `picked` file if a table, else the newest table
    in `assets` the user can see, with reply and logic notes; None when neither has one."""
    if picked and str(picked.get("name", "")).lower().endswith(TABLE_EXTENSIONS):
        name = str(picked["name"])
        source = TableSource(asset_id=str(picked.get("asset_id")), name=name)
        return FallbackTable(
            source=source,
            note=f"Used `{name}`, the file your message seems to mean.",
            assumption=f"Used {name} (matched from your message without # or an attachment)",
            correction=f"Use a different table instead of {name}: ",
        )
    for asset in assets:
        name = str(asset.get("name", ""))
        if name.lower().endswith(TABLE_EXTENSIONS) and not asset.get("hidden"):
            source = TableSource(asset_id=str(asset.get("id")), name=name)
            return FallbackTable(
                source=source,
                note=f"Used `{name}`, the newest table in this Conversation.",
                assumption=f"Used {name} as the newest table in this Conversation",
                correction=f"Use a different table instead of {name}: ",
            )
    return None


def parse_table(name: str, data: bytes, text: str = "") -> Table:
    """Parses by extension; for Excel, the sheet named in `text`, else the first."""
    try:
        if name.lower().endswith(".xlsx"):
            book = pd.ExcelFile(io.BytesIO(data), engine="openpyxl")
            sheets = [str(s) for s in book.sheet_names]
            named = next((s for s in sheets if s in text), None)
            sheet = named if named is not None else sheets[0]
            frame = book.parse(sheet)
            return Table(
                name,
                _typed(frame),
                sheet=sheet,
                sheets=sheets,
                sheet_defaulted=named is None and len(sheets) > 1,
            )
        content = _decode(data)
        delimiter = "\t" if name.lower().endswith(".tsv") else _delimiter(content)
        frame = pd.read_csv(io.StringIO(content), sep=delimiter)
        return Table(name, _typed(frame), delimiter=delimiter)
    except TraitError:
        raise
    except Exception as error:
        reason = str(error).splitlines()[0] if str(error) else type(error).__name__
        raise TraitError("table_unreadable", f"Could not read {name} as a table: {reason}")


def column_type(series: pd.Series) -> str:
    """`number`, `text`, `date` or `boolean`, as the table component and the model see it."""
    if pd.api.types.is_bool_dtype(series):
        return "boolean"
    if pd.api.types.is_numeric_dtype(series):
        return "number"
    if pd.api.types.is_datetime64_any_dtype(series):
        return "date"
    return "text"


def as_text(series: pd.Series) -> pd.Series:
    """Values as text the way a user writes them: `999`, not `999.0`; missing stays missing."""

    def text(value: object) -> object:
        if pd.isna(value):
            return value
        if isinstance(value, float) and value.is_integer():
            return str(int(value))
        return str(value)

    return series.map(text)


def table_file(
    table: Table, frame: pd.DataFrame, suffix: str, csv_only: bool = False
) -> tuple[str, str, bytes]:
    """`frame` as `(name, media type, bytes)`, named after `table` plus `suffix`, in its format."""
    extension = ".csv" if csv_only else table.extension
    name = f"{table.stem}-{suffix}{extension}"
    if extension == ".xlsx":
        buffer = io.BytesIO()
        frame.to_excel(buffer, sheet_name=table.sheet or "Sheet1", index=False, engine="openpyxl")
        return name, XLSX, buffer.getvalue()
    delimiter = "\t" if extension == ".tsv" else (table.delimiter if not csv_only else None) or ","
    dates = [c for c in frame.columns if pd.api.types.is_datetime64_any_dtype(frame[c])]
    # Dates without a time of day are written as dates, not as midnight timestamps.
    date_only = all((frame[c].dropna() == frame[c].dropna().dt.normalize()).all() for c in dates)
    text = frame.to_csv(sep=delimiter, index=False, date_format="%Y-%m-%d" if date_only else None)
    media = "text/tab-separated-values" if extension == ".tsv" else "text/csv"
    return name, media, text.encode("utf-8")


def plain_value(value: Any) -> Any:
    """A numpy or pandas scalar as plain Python; dates as ISO text, dropping a midnight time."""
    if isinstance(value, pd.Timestamp):
        return value.date().isoformat() if value == value.normalize() else value.isoformat()
    return value.item() if hasattr(value, "item") else value


def _typed(frame: pd.DataFrame) -> pd.DataFrame:
    """Turns text columns that hold dates into datetime columns."""
    for name in frame.columns:
        column = frame[name]
        if column_type(column) != "text":
            continue
        values = column.dropna().astype(str)
        if len(values) and values.str.match(DATE_LIKE).mean() >= DATE_SHARE:
            frame[name] = pd.to_datetime(column, errors="coerce", format="mixed")
    return frame


def _decode(data: bytes) -> str:
    try:
        return data.decode("utf-8-sig")
    except UnicodeDecodeError:
        return data.decode("latin-1")


def _delimiter(content: str) -> str:
    """`,` or `;`, whichever the start of the file uses."""
    try:
        return csv.Sniffer().sniff(content[:65536], delimiters=",;").delimiter
    except csv.Error:
        return ","
