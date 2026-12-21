# Design

## Context

- The UI decides a file's kind from its media type and name (`fileKind` in
  `src/components/files/files.ts`); the Files screen's tabs and file icons both come from it. The
  core's media types cannot tell scripts apart (`mime_guess` takes `.ts` for `video/mp2t` and
  knows no type for `.jl`).
- The **Mini-Me outputs** tab filters by `source === "generated"`, separately from the kind tabs,
  so a script a Mini-Me saved appears under both Scripts and Mini-Me outputs.
- A table's Save to Files calls `save_table_csv` in `src-tauri/src/ipc/assets.rs`: the UI sends
  the content, the core picks the generated name and calls `assets::import::import_bytes`, which
  keeps the file in `assets/`, adds the suffix when the name is taken and records the user.

## Decisions

- **One change, the issue's extensions only** (settled by the user): `.py`, `.r`, `.sh`, `.js`,
  `.ts`, `.sql`, `.jl`, `.m`, without regard to case, matched by name before every other kind.
- **Save to Files works like a table's** (settled by the user): the UI sends the code it shows to
  a new `save_run_code(project_id, code)` command, which saves it as `script.py`
  (`text/x-python`) through `import_bytes`, added by the user.
- **UI** owns the `script` kind, its Lucide `FileCodeIcon`, the tab and the menu; the **Rust
  core** owns writing the file, its name and its author.

## Risks / Trade-offs

- [A `.ts` video or a `.m` Objective-C file counts as a script] → Accepted: classifying by name
  is the chosen rule, and in a research Project these are far more likely to be scripts.
