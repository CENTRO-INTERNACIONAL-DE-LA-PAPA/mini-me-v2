# Tasks: Tint Mini-Me-produced files and outputs in the Outline

- [x] 1.1 Record `kind` (`"table" | "chart"`) and `producerId` on `OutlineEntry` in `src/components/chat/outline.ts`, and expose `useProjectFiles()` from `src/components/chat/existingFiles.tsx`.
- [x] 1.2 Accept an optional `style` prop on `ListRow` (`src/components/shell/ListRow.tsx`) and apply Mini-Me soft `tint` fill, `ink` leading marks (`#` / `Table2Icon` / `ChartColumnIcon`), `ink` counts, and `<name> (<Mini-Me>)` hover hints in `OutlinePanel` (`src/components/chat/SidePanels.tsx`).
- [x] 1.3 Apply Mini-Me `tint` fill and `edge` outline on `ReferenceChip` (`src/components/chat/ReferenceChip.tsx`) for Mini-Me-created files in `TextComponentChip`, the composer `#` picker (`Composer.tsx`), and `AttachmentChip` (`MessageItem.tsx`), keeping user-uploaded files neutral.
- [x] 1.4 Verify with `npx tsc --noEmit`, `npm test`, and in-app inspection of the Outline, composer `#` picker/chips, and sent messages across user-uploaded files, Mini-Me-generated files, tables, and charts.
