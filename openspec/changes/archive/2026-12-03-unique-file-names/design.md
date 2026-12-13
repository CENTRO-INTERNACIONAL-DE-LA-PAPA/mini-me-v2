# Design

## Context

Assets are stored as `assets/<id>/<name>` and registered in `project.sqlite`; everything outside
the registry addresses them by ID. Files enter a Project through `assets::import` (picked in the
core's native dialog by `import_assets`, or dropped and checked against the latest drop by
`import_dropped`), `import_bytes` (pasted images, new documents, Duplicate),
`write_generated` (files Mini-Mes save, exported PDFs, hidden component files) and
`import_downloaded` (Dataverse). None of them looks at existing names today, and
`assets.rs` has a test asserting two `data.csv` files coexist. Generated names today keep the
case and spaces they were given (`Pasted image.png`, `Huancayo 2025 report.qmd`).

## Goals / Non-Goals

**Goals:**
- One rule, enforced in the Rust core, for every way a name is given.
- The user decides what happens to a file they add; nothing is overwritten without Replace.
- Every generated file name has the same format.

**Non-Goals:**
- Noticing files added or renamed in the `assets` folder outside Mini-Me.
- Versions, content comparison, several files answered at once.

## Decisions

**The core owns the rule.** `assets.rs` gets one name check (`name_taken`, comparing lowercased
names among the visible or among the hidden Assets, missing ones included) and one suffix helper (`free_name`, `<stem>-<n>.<ext>`) that Duplicate
also uses, replacing `copy_name`. Every store path calls them; the UI never decides whether a
name is free. Alternative: checks in the UI before calling the core, which would miss files
Mini-Mes save and race with other writes.

**Generated names are formatted in the core.** `assets.rs` gets `generated_name`, applied by
`write_generated` and by the callers that choose a name (`pasted_name` without a clipboard
name, `documents::file_name`, `documents::pdf_name`). Lowercase ASCII, `_` between words, so
the `-n` suffix is never confused with the name (`trial_2025-1.csv`). Accented letters become
plain letters through Unicode decomposition with the `unicode-normalization` crate (pure Rust,
no system libraries, works on Windows, macOS and Linux); without it, "Año" would become `a_o`.
Alternative: `-` between words, which makes `trial-2025-1.csv` ambiguous.

**Asking happens in two steps.** Picked and dropped paths are known only to the core, and the
UI may not name paths of its own. So `import_assets`, `import_dropped` and the Dataverse
download import every file whose name is free and return the taken ones as conflicts: a pending
ID and the name, with the file kept in the core (as the latest drop already is). The UI shows the
dialog for each conflict and calls a new `resolve_import { project_id, pending_id, choice:
replace | keep_both | cancel }`. A pending file that is never answered is dropped when the next
import starts. Alternative: ask before importing anything, which needs the paths in the UI.

**Replace keeps the file.** The new content is written over the existing Asset's file and its
size updated; ID, name and author stay, so attachments, `#` references and the Files row follow
the file. Exporting a PDF whose name exists replaces it the same way, without asking.

**Files are stored under their names.** A visible Asset's file is `assets/<name>`, a hidden
one's `assets/.hidden/<name>`; the registry keeps each ID with its name and `rel_path`, and
everything outside it still uses IDs. Rename moves the file within its folder and updates the
row; Replace writes over the file in place. Visible and hidden names are checked separately,
since they live in different folders. The per-ID folders `assets/<id>/` go away.

**Missing means no file under the name.** A row whose file does not exist is missing, checked
when files are listed or opened; nothing records how the file went. Delete removes the file and
keeps the row. Storing a file under a missing row's name writes it at that row's `rel_path`, so
the row works again with its ID. `free_name` and Rename treat every row's name as taken, missing
or not, so two rows never point to one file.

**Choosing a new file renames the missing Asset.** A new `relink_asset { project_id, asset_id }`
command runs the native picker in the core, like `import_assets`. A picked file directly in
`assets/` that no row points to is adopted by setting the missing row's `name` and `rel_path` to it;
any other file is copied in under `free_name`, and the row takes that name. A file another row
points to is refused, so one file never has two rows. The ID stays, so every reference follows.
Alternatives: a pointer from the missing row to another Asset, or rewriting references to a new
ID, which changes the event log.

**Nobody to ask means a suffix.** Files Mini-Mes save, visible or hidden, pasted images and new
documents take `free_name` when their name is taken. A space per Conversation was ruled out:
these files belong to a run, not to a Conversation.

**Rename refuses, it does not suffix.** The user typed the name, so a silent `-1` would surprise
them; the error says another file has that name.

**Case-insensitive.** Lowercased comparison, because Windows and macOS file systems treat
`Data.csv` and `data.csv` as one file once files are stored by name.

## Risks / Trade-offs

- [Replace, or a file added under a missing file's name, shows the new content in old messages]
  → the Replace dialog says so; versions (#254) will keep the old content.
- [A file renamed outside Mini-Me] → its old name shows "(Missing)" and the new file is not
  listed until a later change notices files added outside the app.
- [A pending file left unanswered, e.g. the app quit with the dialog open] → nothing is imported
  for it.
- [Formatted document names are less readable in Files] → the title stays in the document's
  header and the document view.
