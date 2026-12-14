# Proposal

## Why

The code is hard to follow: one file holds all 101 app commands, four core files hold three or
four jobs each, five pairs of modules depend on each other, and about 36 tests check things
that using the app already shows, against `CLAUDE.md`'s test rules (#294). Someone opening the
project cannot guess which file holds a feature, and models keep adding tests the rules forbid.

## What Changes

- **`src-tauri/src/ipc.rs` becomes an `ipc/` folder** with one file per feature (Projects,
  Conversations, settings, library, accounts, replies, Assets with CIP Dataverse, documents with
  comments and suggestions, and the app itself: the sidecar, updates, logs and debug records).
  `AppState` stays in `ipc.rs`; the timer that sends usage data gets its own file,
  `ipc/usage_data.rs`.
- **Four core files are split along their jobs**, into the folders they already have:
  `conversations.rs`, `projects/store.rs`, `projects/assets.rs` and `sidecar/runs.rs`.
- **`DocumentView.tsx`** keeps the editor and the layout; autosave, live drafting and
  comment-thread placement move to three hooks beside it.
- **Every dependency between modules points one way.** Each of the six two-way links found in
  the file graph is fixed by moving the one piece both sides share.
- **Shared test fixtures** (`#[cfg(test)] mod test_support`) move out of the code files into
  their own `test_support.rs` files.
- **About 36 tests are deleted**: tests of UI components, of behaviour seen working in the app,
  of the built-in library's content, of wording, and of version numbers.
- **`CLAUDE.md`**: the rule about tuples is removed, and a line says a test is added only when
  the user agreed to it.

## Capabilities

### New Capabilities

(None.)

### Modified Capabilities

(None. Nothing a user or another process sees changes; the change sets `skip_specs`.)

## Out of scope

- Any change to what the app does, any new test, and any rename of a command, event or table.
- `sidecar/src/mini_me_sidecar/adapters/data/replies.py`: 512 lines doing one job.
- The feature-flag machinery and the shadcn components in `src/components/ui/`.
- Files under 700 lines, unless a two-way link runs through them.

## Impact

- Rust core: `ipc.rs`, `conversations.rs`, `projects/store.rs`, `projects/assets.rs`,
  `sidecar/runs.rs`, and the files whose `use` lines point at
  moved items. `lib.rs` registers the commands from their new modules.
- Sidecar: `tools/files.py`, `tools/tables.py`; `tests/test_templates.py`, `tests/test_logic.py`.
- UI: `src/components/documents/`, `src/components/interactive/`, and 9 test files.
- No new service, credential or cost.
