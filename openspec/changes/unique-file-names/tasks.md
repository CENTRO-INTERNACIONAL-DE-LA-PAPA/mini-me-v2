# Tasks

## 1. Name rules in the core

- [x] 1.1 In `src-tauri/src/projects/assets.rs`, add `free_name` (`<stem>-<n>.<ext>`, against the names of the visible or the hidden Assets, missing ones included, ignoring case); make Duplicate use `free_name` and drop `copy_name`; verify with `cd src-tauri && cargo test`.
- [x] 1.2 Add `generated_name` (lowercase ASCII, `_` between words, accents folded with `unicode-normalization`) and apply it in `write_generated`, `pasted_name`, `documents::file_name` and `documents::pdf_name`; verify with `cargo test`.
- [x] 1.3 Make Rename refuse a taken name with a clear error; verify with `cargo test`.
- [ ] 1.4 After groups 2–4, replace the test asserting two `data.csv` files coexist with one test that a taken name is never overwritten except by Replace, that keeping both picks `data-1.csv` then `data-2.csv` (also against `Data.csv`), that `Año Café (final).CSV` becomes `ano_cafe_final.csv`, and that a file added under a missing file's name takes its ID; verify with `cargo test`.

## 2. Storage and missing files

- [x] 2.1 Store visible files as `assets/<name>` and hidden ones as `assets/.hidden/<name>` in every store, rename, replace and delete path, and update the tests that count asset folders; verify with `cargo test`.
- [x] 2.2 Treat a row with no file under its name as missing (not listed in Files, references show "(Missing)"), make Delete keep the row, and store a file added under a missing row's name as that row; verify with `cargo test` and `npx tsc --noEmit`.

## 3. Taken names nobody is asked about

- [x] 3.1 Store files Mini-Mes save (visible and hidden), pasted images and new documents under `free_name` when taken, and make Export PDF replace an existing PDF of that name keeping its ID; verify with `cargo test`.

## 4. Asking on a taken name

- [ ] 4.1 Add `name_taken`, make `import_assets`, `import_dropped` and the Dataverse download return taken names as pending conflicts kept in the core, and add `resolve_import` (replace keeping the ID, keep both, cancel) in `src-tauri/src/ipc.rs`; verify with `cargo test`.
- [ ] 4.2 Add the Replace / Keep both / Cancel dialog, saying Replace changes the file for every message that uses it, and use it from the composer (attach, drop), Upload in Files and Dataverse downloads; verify with `npx tsc --noEmit`.

## 5. Choosing a new file for a missing one

- [ ] 5.1 Add `relink_asset` in `src-tauri/src/ipc.rs` and `assets.rs`: run the picker, adopt an unused file in `assets/` by name, copy any other file in under `free_name`, refuse a file another Asset uses; verify with `cargo test`.
- [ ] 5.2 Make "(Missing)" attachment and `#` chips clickable to call it and refresh the Project's files; verify with `npx tsc --noEmit`.

## 6. Check in the app

- [ ] 6.1 User check: clicking "(Missing)" relinks to a file renamed in the file manager, or to one from the computer, and refuses a file Files already lists; files sit in `assets/` under their names and hidden ones in `assets/.hidden/`; deleting a file (in Mini-Me or in the file manager) shows "(Missing)" where it was used, and uploading it again brings it back; attaching, dropping, uploading and downloading a taken name asks, and each choice does what it says; Rename to a taken name (also in another case) is refused; Duplicate gives `-1`, `-2`; a second screenshot is `pasted_image-1.png`; Start blank twice gives `untitled_document.qmd` and `untitled_document-1.qmd`; exporting twice keeps one PDF; a Mini-Me saving the same file twice gives `-1`.

## Workflow follow-up

- Add a CHANGELOG line under "Improved".
- Archive the change, syncing the deltas into `openspec/specs/`.
- Ask the user, then open the PR into `dev` (closes #261).
