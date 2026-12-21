# Tasks

No new tests: the save reuses `import_bytes`, whose confinement and suffix tests already exist,
and the rest is UI (testing skill).

## 1. Scripts in Files

- [x] 1.1 In `src/components/files/files.ts`, add the `script` kind, matched by name before every other kind (`.py .r .sh .js .ts .sql .jl .m`, without regard to case), with `FileCodeIcon`; verify with `npx tsc --noEmit`.
- [x] 1.2 Add the Scripts tab after Images in `src/components/files/FilesView.tsx`; verify with `npx tsc --noEmit`, then in the app: an uploaded `.R` file and Model's `train_model.py` show under Scripts with the script icon.

## 2. Save a run's code

- [x] 2.1 Add the `save_run_code(project_id, code)` command to `src-tauri/src/ipc/assets.rs`, saving `script.py` as `text/x-python` through `import_bytes`, added by the user, and register it in `src-tauri/src/lib.rs`; verify with `cd src-tauri && cargo test`.
- [x] 2.2 Add `saveRunCode` to `src/api.ts` and a "…" menu with "Save to Files" to the `code-run` header in `src/components/interactive/code-run.tsx` when it belongs to a Project, as in `table.tsx`; verify with `npx tsc --noEmit`, then in the app: saving two runs gives `script.py` and `script-1.py` under Scripts, added by You.

## Workflow follow-up

- Add a line under "New" in `CHANGELOG.md`.
- Archive the change with `/openspec-archive-change`, then ask before opening the PR into `dev`.
