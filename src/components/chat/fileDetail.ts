import { formatRelative } from "../../lib/format";
import type { FileEntry, MiniMe } from "../../protocol/types";

/** The Mini-Me that created `file`, or undefined for a user upload or a deleted Mini-Me. */
export function fileMaker(file: FileEntry | undefined, miniMes: MiniMe[]): MiniMe | undefined {
  const by = file?.added_by;
  return by?.kind === "mini_me" ? miniMes.find((m) => m.id === by.id) : undefined;
}

/** When a file was added and by whom, shown under it in the `#` list: "Added 2 h ago", or
 * "Saved by Curator 2 h ago" for a Mini-Me's output. */
export function fileDetail(file: FileEntry, miniMes: MiniMe[], now: number = Date.now()): string {
  const when = formatRelative(file.created_at, now);
  const maker = fileMaker(file, miniMes);
  return maker ? `Saved by ${maker.name} ${when}` : `Added ${when}`;
}
