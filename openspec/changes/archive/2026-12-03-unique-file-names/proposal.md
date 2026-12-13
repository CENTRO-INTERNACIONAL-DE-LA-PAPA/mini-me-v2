# Proposal

## Why

Each Asset is stored in its own folder (`assets/<id>/<name>`), so a Project can hold many files
with the same name, and a test asserts it. That makes a file's name meaningless as an identity:
keeping versions of files (#254) cannot tell a new version from an unrelated file that shares
its name, and documents cannot rely on a name to find the files they use (#260). This change
makes a name identify one file in a Project.

## What Changes

- **BREAKING** A Project no longer holds two visible files, or two hidden files, with the same
  name, compared ignoring case (`Data.csv` and `data.csv` are the same name).
- When the user adds a file whose name is taken (picking, dropping, Upload in Files or a
  Dataverse download), the app asks: **Replace** the existing file, keeping its ID so every
  message that uses it shows the new content, **Keep both**, which saves the new one with a
  suffix, or **Cancel**.
- A suffix is `-<n>` before the extension, with the smallest free `n`: `data.csv`, `data-1.csv`,
  `data-2.csv`.
- Files saved by Mini-Mes, pasted images and new documents take the suffix without asking;
  exporting a PDF again replaces the document's earlier PDF.
- Every name the app or a Mini-Me gives a file is lowercase ASCII with `_` between words:
  `ano_cafe_final.csv`, `pasted_image.png`, `huancayo_2025_report.qmd`. Files the user brings
  keep their names.
- Files are stored under their names: `assets/<name>`, and hidden files `assets/.hidden/<name>`
  with their own unique names and suffix. IDs stay, and everything still points to files by ID.
- A file is missing whenever no file exists under its name: deleting a file in Mini-Me or outside
  it makes every reference show "(Missing)", and a file under that name brings it back.
- Clicking "(Missing)" lets the user pick a new file for it: the missing file takes the picked
  file's name and keeps its ID, so every reference follows; a file another Asset uses is refused.
- Rename refuses a name another file has, missing or not.
- Duplicate names the copy with the suffix (`field-trial-1.csv`) instead of "copy".

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `assets`: unique names, the suffix, the generated name format, asking on a taken name, where
  files are stored, missing files, Delete, Rename and Duplicate.
- `documents`: new documents and exported PDFs use the generated format; exporting again
  replaces the PDF.
- `tools`: save-a-file and write-a-document store formatted, unique names and return them.

## Impact

- Rust core: `src-tauri/src/projects/assets.rs` (every way an Asset is stored or renamed),
  `src-tauri/src/documents.rs` (document and PDF names), and the import, Dataverse download,
  rename and duplicate commands in `src-tauri/src/ipc.rs`.
- New dependency: the `unicode-normalization` crate, to turn accented letters into plain ones.
- UI: the composer's attach and drop (`src/components/chat/Composer.tsx`), Upload in Files
  (`src/components/files/FilesView.tsx`), Dataverse downloads, and a new Replace / Keep both /
  Cancel dialog.
- No sidecar or protocol event changes, no new external service, credential or cost.

## Out of scope

- Uploading several files at once with one answer for all ("apply to all").
- Telling identical file content apart; only names are compared.
- Using a file in more than one Project.
- Versions of files (#254); the prompt gains "Save as a new version" there.
- Noticing files added or renamed in the `assets` folder outside Mini-Me.
