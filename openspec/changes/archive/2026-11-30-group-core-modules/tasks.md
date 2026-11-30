# Tasks

## 1. Move the files

- [x] 1.1 `git mv` each module into its folder (`projects/`, `conversations/`, `documents/`,
  `library/`, `sidecar/`, `accounts/`, `app/`), the folder-named modules staying as parents;
  verify `git status` shows only renames
- [x] 1.2 Add `accounts.rs` and `app.rs` with their `pub mod` lines, add the `pub mod` lines
  to the five parents that keep their code, and trim `lib.rs` to the top-level modules and
  the seven folders; verify `lib.rs` declares 11 modules (`ipc`, `error`, `sync`, `protocol` and the seven folders)

## 2. Fix the paths

- [x] 2.1 Rewrite every `crate::<module>` path to its folder path, and the `include_str!`
  paths; verify `cd src-tauri && cargo test` passes with no warnings
- [x] 2.2 Update the file paths in `docs/architecture.md` and `CLAUDE.md`; verify no doc
  names a core file at its old path

## 3. Check in the app

- [x] 3.1 User check: `npm run tauri:dev` starts, a Project opens and a Mini-Me replies

## Workflow follow-up

- No `CHANGELOG.md` line: users see no change.
- Archive the change (`/openspec-archive-change`); it has no delta specs.
- Ask the user, then open the pull request into `dev`, referencing #222.
