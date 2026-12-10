# Tasks: Tint Mini-Me-produced files and outputs in the Outline

- [ ] 1.1 Record `kind` (`"table" | "chart"`) and `producerId` on `OutlineEntry` in `src/components/chat/outline.ts`, and expose `useProjectFiles()` from `src/components/chat/existingFiles.tsx`.
- [ ] 1.2 Accept an optional `style` prop on `ListRow` (`src/components/shell/ListRow.tsx`) and apply Mini-Me soft `tint` fill, `ink` leading marks (`#` / `Table2Icon` / `ChartColumnIcon`), `ink` counts, and `<name> (<Mini-Me>)` hover hints in `OutlinePanel` (`src/components/chat/SidePanels.tsx`).
- [ ] 1.3 Verify with `npx tsc --noEmit`, `npm test`, and in-app inspection of the Outline across user-uploaded files, Mini-Me-generated files (same and earlier Conversations), tables, charts, and multi-Mini-Me replies.
