# Design: Tint Mini-Me-produced files and outputs in the Outline

## Process ownership

- **UI (React):** Derives per-entry producer attribution and renders Mini-Me `tint` / `ink` styling inside `OutlinePanel`. No durable state is stored in the UI.
- **Rust core:** Unchanged. Continues to be the source of truth for `FileEntry.added_by` (exposed via `api.listProjectFiles`) and message authors (`Message.author`).
- **Python sidecar:** Unchanged.

## Decisions (settled with the user)

1. **Row fill intensity (1A):** Rows attributed to a Mini-Me use the Mini-Me's `tint` (`--mm-tint` via `surfaceStyle(miniMe.colors)` and `bg-tint`), with `gap-1` between rows so adjacent Mini-Me rows do not touch, and a slightly deeper fill on hover/focus (`hover:bg-edge/65 focus-visible:bg-edge/65`), with no box shadows per `DESIGN.md`.
2. **Leading marks and tooltips (2A):**
   - **Files:** Keep the leading `#` mark, colored in `text-mm-ink` when produced by a Mini-Me and `text-muted-foreground` when neutral.
   - **Tables and charts:** Replace the empty leading slot with `Table2Icon` (for `table` components) or `ChartColumnIcon` (for `chart` components) via `FileMark` in the producer Mini-Me's `ink`.
   - **Counts and tooltips:** Trailing message counts use `text-mm-ink` on tinted rows (guaranteed ≥4.5:1 contrast on `tint` per `DESIGN.md`) and `text-muted-foreground` on neutral rows. Hover hints follow `DESIGN.md` parentheses formatting: `<name> (<Mini-Me>)` when attributed, `<name>` when neutral.
3. **File attribution source (3A):**
   - `ExistingFilesProvider` exposes a read-only `useProjectFiles()` hook returning the `Map<string, FileEntry>` already fetched for the open Project.
   - In `outline(messages)`, each `table`/`chart` entry records its `kind` (`"table" | "chart"`) and `producerId` (when `message.author.kind === "mini_me"`). Each file entry records `producerId` only when it appears in `message.attachments` of a `mini_me` reply (never when merely `#`-referenced in `text_components`).
   - In `OutlinePanel`, a file entry checks `projectFiles?.get(entry.id)` first: when present, `added_by?.kind === "mini_me"` is authoritative (so user-uploaded Assets remain neutral even if re-attached or cited, and Mini-Me Assets created in another Conversation still show their maker's tint); when the file list has not yet refreshed for a newly generated file, it falls back to `entry.producerId`.
   - When a producer Mini-Me has been deleted from the library, the row falls back cleanly to neutral styling.
4. **File reference and attachment chips in chat (Option A):**
   - `ReferenceChip` accepts an optional `miniMe` prop, applying `surfaceStyle(miniMe.colors)` with `border-edge bg-tint text-foreground` (hover `bg-edge/65`) and tinting a leading `#` (or icon) in `text-mm-ink`. Keeping the 1px `edge` border and dark filename keeps file chips distinct from borderless `@Mini-Me` pills (`MiniMePill`), while user-uploaded files remain white with a neutral border.
   - `TextComponentChip` (used by `ReferenceNode` in the composer, `MessageItem`, and `Markdown`), the composer's `#` suggestion list (`Composer.tsx`), and `AttachmentChip` (`MessageItem.tsx`) pass the file's producer Mini-Me from `added_by` (falling back to neutral when absent or deleted).

## Dependencies

No new dependencies. Uses existing `lucide-react` icons (`Table2Icon`, `ChartColumnIcon`), `FileMark`, `ListRow`, and `surfaceStyle` tokens (`bg-tint`, `bg-edge`, `text-mm-ink`), all compatible with WebView2, WebKit, and WebKitGTK.
