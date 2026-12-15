import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import { ComponentCard } from "./ComponentCard";
import { Button } from "@/components/ui/button";
import { ArrowDown, ArrowUp } from "lucide-react";
import { useMemo, useState } from "react";
import { cn } from "@/lib/utils";
import { api, errorMessage } from "../../api";
import { announceFilesChanged } from "../../hooks/useFilesChanged";
import { useProjectFile } from "../chat/existingFiles";
import { useStaleFileRead } from "../chat/staleFileReads";
import { ItemMenu, type MenuAction } from "../shell/ItemMenu";
import type { RendererProps, Renderers } from "./catalogue";
import { FeatureButton } from "./featuring";
import { useHeaderNotice } from "./HeaderNotice";
import { ComponentLogicBand, ComponentLogicToggle } from "./logic";

type Cell = string | number | boolean | null;

/** `table` version 1 preview, as the preview Traits build it. */
interface TableData {
  columns: { name: string; type: "number" | "text" | "date" | "boolean" }[];
  rows: Cell[][];
  title?: string;
  /** Set when `rows` is a preview of a larger table, held whole in the Asset `source`. */
  total_rows?: number;
  source?: string;
}

const numberFormat = new Intl.NumberFormat(undefined, { maximumFractionDigits: 6 });

function display(value: Cell): string {
  if (value === null) return "";
  if (typeof value === "number") return numberFormat.format(value);
  return String(value);
}

/** The table as TSV for the clipboard or CSV for a file. Values are written as stored, so
 * numbers keep full precision and no thousands separators. */
export function tableText(
  columns: TableData["columns"],
  rows: Cell[][],
  format: "tsv" | "csv",
): string {
  const field = (value: string) =>
    format === "tsv"
      ? value.replace(/[\t\r\n]+/g, " ")
      : /[",\r\n]/.test(value)
        ? `"${value.replace(/"/g, '""')}"`
        : value;
  const line = (values: string[]) => values.map(field).join(format === "tsv" ? "\t" : ",");
  return [
    line(columns.map((column) => column.name)),
    ...rows.map((row) => line(columns.map((_, index) => String(row[index] ?? "")))),
  ].join(format === "tsv" ? "\n" : "\r\n");
}

/** Which column the rows are sorted by, and in which direction. */
interface Sorting {
  column: number;
  desc: boolean;
}

// Natural order for text: "plot 2" before "plot 10", ignoring case and accents.
const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: "base" });

/** The rows sorted by `sorting`; missing values stay last in both directions. */
function sortRows(rows: Cell[][], numeric: boolean, sorting: Sorting | null): Cell[][] {
  if (!sorting) return rows;
  const { column, desc } = sorting;
  const compare = (a: Cell, b: Cell) =>
    numeric ? Number(a) - Number(b) : collator.compare(String(a), String(b));
  return [...rows].sort((left, right) => {
    const [a, b] = [left[column] ?? null, right[column] ?? null];
    if (a === null || b === null) return a === b ? 0 : a === null ? 1 : -1;
    return desc ? compare(b, a) : compare(a, b);
  });
}

/** The sort after clicking a column's header: numbers start descending and text ascending,
 * then the direction flips, then the rows go back to their original order. */
function nextSorting(current: Sorting | null, column: number, numeric: boolean): Sorting | null {
  if (current?.column !== column) return { column, desc: numeric };
  if (current.desc === numeric) return { column, desc: !numeric };
  return null;
}

function TableView({
  preview,
  sourceAssetId,
  componentId,
  projectId,
}: Pick<RendererProps, "preview" | "sourceAssetId" | "componentId" | "projectId">) {
  const { columns, rows, title, total_rows, source } = preview as TableData;
  const existing = useProjectFile(sourceAssetId ?? null);
  const staleRead = useStaleFileRead(sourceAssetId);
  const stale = existing.exists ? staleRead : null;
  const sourceName = existing.exists
    ? (existing.file?.name ?? source ?? stale?.read.asset_name)
    : source;
  /** What the last action did, or why it failed, shown in the header for a moment. */
  const notice = useHeaderNotice();
  const [logicOpen, setLogicOpen] = useState(false);
  const [sorting, setSorting] = useState<Sorting | null>(null);
  const sorted = useMemo(
    () => sortRows(rows, columns[sorting?.column ?? 0]?.type === "number", sorting),
    [rows, columns, sorting],
  );

  // Both act on the rows shown, in their current order.
  const actions: MenuAction[] = [
    {
      label: "Copy table",
      onSelect: async () => {
        await navigator.clipboard.writeText(tableText(columns, sorted, "tsv"));
        notice.tell("Copied");
      },
    },
  ];
  if (projectId) {
    actions.push({
      label: "Save to Files",
      onSelect: async () => {
        const csv = tableText(columns, sorted, "csv");
        const saved = await api.saveTableCsv(projectId, title ?? "", csv);
        announceFilesChanged(projectId);
        notice.tell(`Saved as ${saved.name}`);
      },
    });
  }

  async function openSource() {
    if (!projectId || !sourceAssetId) return;
    try {
      await api.openAsset(projectId, sourceAssetId);
    } catch (e) {
      notice.tell(errorMessage(e));
    }
  }

  const footer =
    total_rows !== undefined && total_rows > rows.length ? (
      <p>
        Showing {numberFormat.format(rows.length)} of {numberFormat.format(total_rows)} rows
        {sourceName && (
          <>
            ; the full table is in{" "}
            {stale ? (
              <Button
                variant="link"
                onClick={stale.openVersions}
                className="text-meta font-medium text-ink-2"
              >
                {sourceName} (Earlier version)
              </Button>
            ) : projectId && sourceAssetId ? (
              <Button
                variant="link"
                onClick={openSource}
                className="text-meta font-medium text-ink-2"
              >
                {sourceName}
              </Button>
            ) : (
              <span className="font-medium text-ink-2">{sourceName}</span>
            )}
          </>
        )}
        .
      </p>
    ) : stale ? (
      <p>
        From{" "}
        <Button
          variant="link"
          onClick={stale.openVersions}
          className="text-meta font-medium text-ink-2"
        >
          {sourceName} (Earlier version)
        </Button>
      </p>
    ) : undefined;

  return (
    <ComponentCard
      render={<section />}
      aria-label={title ?? "Table"}
      title={title}
      actions={
        <>
          {notice.shown}
          <ComponentLogicToggle
            componentId={componentId}
            open={logicOpen}
            onToggle={() => setLogicOpen((open) => !open)}
          />
          <FeatureButton componentId={componentId} />
          <ItemMenu name={title ?? "this table"} actions={actions} />
        </>
      }
      footer={footer}
    >
      {logicOpen && <ComponentLogicBand componentId={componentId} />}
      {/* Wide tables scroll sideways inside the card instead of widening the reply. */}
      <Table
        containerClassName="max-h-[420px] overflow-auto overscroll-contain"
        className="w-max min-w-full tabular-nums"
      >
        <TableHeader className="sticky top-0 bg-muted">
          <TableRow>
            {columns.map((column, index) => {
              const numeric = column.type === "number";
              const direction = sorting?.column === index ? sorting.desc : null;
              return (
                <TableHead
                  key={index}
                  scope="col"
                  aria-sort={direction === null ? "none" : direction ? "descending" : "ascending"}
                  className="p-0"
                >
                  <button
                    type="button"
                    className={cn(
                      "flex h-9 w-full cursor-pointer items-center gap-1 px-3 transition-colors duration-150 ease-out hover:text-foreground",
                      numeric && "justify-end",
                    )}
                    onClick={() => setSorting((current) => nextSorting(current, index, numeric))}
                  >
                    {column.name}
                    {direction === false && <ArrowUp aria-hidden className="size-3.5" />}
                    {direction === true && <ArrowDown aria-hidden className="size-3.5" />}
                  </button>
                </TableHead>
              );
            })}
          </TableRow>
        </TableHeader>
        <TableBody>
          {sorted.map((row, rowIndex) => (
            <TableRow key={rowIndex}>
              {columns.map((column, index) => (
                <TableCell
                  key={index}
                  className={cn("text-ink-2", column.type === "number" && "text-right")}
                >
                  {display(row[index] ?? null)}
                </TableCell>
              ))}
            </TableRow>
          ))}
        </TableBody>
      </Table>
    </ComponentCard>
  );
}

export const renderers: Renderers = {
  1: ({ preview, sourceAssetId, componentId, projectId }) => (
    <TableView
      preview={preview}
      sourceAssetId={sourceAssetId}
      componentId={componentId}
      projectId={projectId}
    />
  ),
};
