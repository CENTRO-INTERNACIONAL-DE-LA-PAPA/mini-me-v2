# Proposal

## Why

Scripts are part of what researchers keep for reproducibility, but Mini-Me has no place for
them (#306). In Files, a `.py` or `.R` file falls under no tab but All files. And the code a
code Trait ran stays inside its run's folder under `sandboxes/`: to keep it, the user has to
ask the Mini-Me to run it again and save it to `output/`.

## What Changes

- Files gets a **Scripts** tab next to All files, Data, Documents, Images and Mini-Me outputs.
  It lists visible Assets whose names end in `.py`, `.r`, `.sh`, `.js`, `.ts`, `.sql`, `.jl` or
  `.m`, in any case, whether the user uploaded them or a Mini-Me saved them. Script files get
  their own icon.
- A `code-run` Interactive Component gets a "…" menu with **Save to Files**, which saves the
  run's code as a Python file of the Project, the way a table is saved as a CSV file.

Out of scope:

- Saving a run's code automatically. Code stays in `sandboxes/<run-id>/run.py` unless the user
  saves it.
- Changing what code Traits are told to save.
- Previewing, editing or running a script inside Mini-Me.
- Classifying scripts by media type, or other extensions (`.ipynb`, `.Rmd`, `.ps1`, …).

No new external service, credential or cost.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `assets`: the Files screen filters by a new kind, scripts.
- `interactive-components`: a `code-run` component can be saved to Files.

## Impact

- UI: `src/components/files/files.ts` (a `script` kind, its icon),
  `src/components/files/FilesView.tsx` (the tab), `src/components/interactive/code-run.tsx`
  (the menu), `src/api.ts`.
- Rust core: `src-tauri/src/ipc/assets.rs` (a save command), `src-tauri/src/lib.rs`.
- No protocol, storage or migration change: existing Assets are classified from their names.
