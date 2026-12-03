# Tasks

## 1. References in the core

- [x] 1.1 In `src-tauri/src/documents.rs`, make `create` store the references file (`free_name("references.bib")`, the Mini-Me entry with the current year) and write the header with `bibliography`, `citeproc: true` and `nocite: @mini_me`, taking the body, the adder and the source so Start blank and Mini-Mes share it; verify with `cd src-tauri && cargo test`.
- [x] 1.2 Add `documents::keep_references`, called by the preview and Export PDF commands before rendering, to recreate the header's references file when no present file has its name and append the Mini-Me entry when it lacks `mini_me`, leaving lists and paths alone; verify with `cargo test`.

## 2. Mini-Me documents through the core

- [x] 2.1 Add the `document.write { title, body }` request in `src-tauri/src/sidecar/runs/requests.rs` (Quarto check, `documents::create` as the call's Mini-Me, attach to the reply, return `{ asset }`) and set the link protocol to 24 in `src-tauri/src/sidecar/link.rs`; verify with `cargo test`.
- [x] 2.2 In the sidecar, add `ctx.write_document`, make `write_document` use it, remove `file_name`, `document_text` and the Windows name list from `tools/documents.py`, set the protocol to 24 in `link.py`, and say in the `write_document` and `suggest` descriptions that an image is shown with `![Caption](file name)`; verify with `cd sidecar && uv run pytest`.

## 3. Figures in the UI

- [x] 3.1 Add Insert image to the document view's toolbar: a popover listing the Project's PNG, JPEG, GIF and SVG files, newest first, inserting `![Caption](name)` at the cursor with the caption selected; verify with `npx tsc --noEmit`.
- [x] 3.2 Add the chart's "…" menu with "Save to Files": draw the chart at 640px in light colours with an SVG legend above it, send it to a new `save_chart_svg` command that stores `<title>.svg` in the generated format, and say "Saved as <name>"; verify with `npx tsc --noEmit` and `cargo test`.
- [x] 3.3 Pass `table_file_name`'s result through `generated_name`, so saved tables are `yield_by_variety.csv`; verify with `cargo test`.

## 4. Check in the app

- [x] 4.1 User check: Start blank adds `references.bib` and the preview and exported PDF end with References listing Mini-Me; a second document gets `references-1.bib`; deleting `references.bib` and rendering brings it back; naming your own `.bib` adds the entry and keeps the rest; a Mini-Me's new document has its references file; Insert image adds a picked image with a selected caption and it shows in the preview and PDF; saving a chart gives `yield_by_site.svg` with its legend, and inserting it shows it; saving a table gives `yield_by_variety.csv`.

## Workflow follow-up

- Add CHANGELOG lines under "New".
- Archive the change, syncing the deltas into `openspec/specs/`.
- Ask the user, then open the PR into `dev` (closes #260).
