# Tasks

## 1. Conventions

- [x] 1.1 `CLAUDE.md`: remove the tuple rule, add the test line and the five "Code conventions" lines from design.md

## 2. Two-way links

- [x] 2.1 Move `MAX_WRITE_BYTES` to `projects/assets.rs` and `ShownComponent` to `projects/store.rs`
- [x] 2.2 Move `not_a_thread` to `projects/db.rs`; the `delete_asset` command deletes a document's comment threads before `assets::delete`
- [x] 2.3 Move `read_file` to `sidecar/src/mini_me_sidecar/tools/reading.py`
- [x] 2.4 Move the renderer types from `interactive/catalogue.ts` to `interactive/types.ts`

## 3. Commands

- [x] 3.1 Move the usage-data timer and enrollment to `ipc/usage_data.rs`
- [x] 3.2 Move the Projects, Conversations and replies commands to `ipc/projects.rs`, `ipc/conversations.rs` and `ipc/replies.rs`
- [x] 3.3 Move the settings, library and accounts commands to `ipc/settings.rs`, `ipc/library.rs` and `ipc/accounts.rs`
- [x] 3.4 Move the Assets, documents and app commands to `ipc/assets.rs`, `ipc/documents.rs` and `ipc/app.rs`; `ipc.rs` keeps only `AppState`

## 4. Core files

- [x] 4.1 Split `conversations.rs` into `conversations/replies.rs` and `conversations/pauses.rs`, and move adding components and logic to `conversations/components.rs`
- [x] 4.2 Split `projects/store.rs` into `store/reads.rs`, `store/projection.rs` and `store/debug_records.rs`
- [x] 4.3 Split `projects/assets.rs` into `assets/import.rs`, `assets/names.rs` and `assets/files.rs`
- [x] 4.4 Move `handle` from `sidecar/runs.rs` to `runs/frames.rs`
- [x] 4.5 Move the four `test_support` modules to their own `test_support.rs` files

## 5. UI

- [ ] 5.1 Move autosave, drafting and thread placement out of `DocumentView.tsx` into `useAutosave`, `useDraft` and `useThreadPlacement`; check in the app that a document saves, drafts and shows its comments as before

## 6. Tests

- [ ] 6.1 Read and delete the UI and script tests listed in design.md, with any helper left unused
- [ ] 6.2 Read and delete the Rust and sidecar tests listed in design.md, with any fixture left unused

## 7. Check

- [ ] 7.1 `npm run lint`, `npx tsc --noEmit`, `cargo test`, `npm test` and `uv run pytest` pass; the file graph shows no two-way links outside a Rust module and its own submodules
