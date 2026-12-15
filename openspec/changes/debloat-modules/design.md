# Design

## Context

The file graph (`graphify-out/FILE_DEPENDENCIES.md`), checked against the real `use` and
`import` lines, shows the state this change starts from (see proposal.md, "Why"). Every piece
stays in the process that owns it today: the commands and all durable state in the Rust core,
data work in the sidecar, display in the UI. Nothing moves between processes.

## Goals / Non-Goals

**Goals:**
- A file is named after what it holds, and one feature's code can be found from the folder names.
- Dependencies point one way: commands use features, features use storage, never the reverse.
- A file reads as one job; its helpers sit beside it.

**Non-Goals:**
- Rewriting code while moving it. A moved function keeps its body, name and signature, apart
  from `pub(crate)` or `pub(super)` where a new module boundary needs it.
- Renaming commands, events, tables or protocol fields.

## Decisions

### Commands in `ipc/`, one file per feature

`ipc.rs` keeps `AppState`, its startup and its shared helpers; the 101 commands move to
`ipc/projects.rs`, `ipc/conversations.rs`, `ipc/settings.rs`, `ipc/library.rs`,
`ipc/accounts.rs`, `ipc/replies.rs`, `ipc/assets.rs` (with CIP Dataverse), `ipc/documents.rs`
(with comments and suggestions) and `ipc/app.rs` (sidecar, updates, logs, debug records, third-
party notices), plus `ipc/usage_data.rs`: the timer that sends usage data and enrollment
(`drain_usage_data`, `stop_draining`, `drain_periodically`, `enroll`, `sharing`). The timer
reads `AppState`, so in `accounts/telemetry_drain.rs` it would make that file depend on `ipc.rs`.
The response types (`LibraryView`, `AiSettingsView`, `Imported`...) move with
their commands. `lib.rs` lists each command by its new path. Tauri invokes a command by its
function name only, so the UI's `invoke` calls do not change.

Alternative: each command beside the feature it calls (`projects/commands.rs`...). Rejected:
every feature module would then depend on `AppState`, adding two-way links.

### The other four files

The Rust 2018 layout the project already uses: `store.rs` stays the parent of `store/`.

| File | Stays | Moves to |
|---|---|---|
| `conversations.rs` | creating, naming, listing and deleting Conversations | `conversations/replies.rs`: starting, streaming, completing, failing and stopping a reply, system replies, recovery, reactions; `conversations/pauses.rs`: `PausedRun`, `Answer`, pausing, answering approvals and code runs; `conversations/components.rs`: adding components and logic, attaching files |
| `projects/store.rs` | `Project`, `ProjectState`, event subscriptions, `persist` | `store/reads.rs`: the read queries and their row types; `store/projection.rs`: `apply_projection`; `store/debug_records.rs` |
| `projects/assets.rs` | the types, `find`, `list`, rename, relink, duplicate, delete | `assets/import.rs`: importing, taken names, dropped and pasted files, CIP Dataverse files; `assets/names.rs`: name checks and generated names; `assets/files.rs`: the project file list and where each file is used |
| `sidecar/runs.rs` | `Runs` and its public methods | `runs/frames.rs`: `handle`, which answers each frame; `runs/test_support.rs` |

### Test fixtures in their own files

Each `#[cfg(test)] pub mod test_support { ... }` block (`projects.rs`, `projects/store.rs`,
`accounts/secrets.rs`, `sidecar/runs.rs`) moves to a `test_support.rs` file beside its module,
declared with `#[cfg(test)] pub mod test_support;`. The fixtures still compile only for tests.

### Two-way links

Each fix moves one item to the lower of the two modules, or to a module both already use:

| Link | Shared piece | Fix |
|---|---|---|
| `code_runs.rs` and `sidecar/runs.rs` | `MAX_WRITE_BYTES` | moves to `projects/assets.rs`, the limit of a written Asset |
| `projects/store.rs` and `sidecar/routing.rs` | `ShownComponent` | moves to `projects/store.rs`, which builds it |
| `documents/comments.rs` and `projects/assets.rs` | `not_a_thread` (SQL used by 6 files) | moves to `projects/db.rs`, beside the schema it names |
| `conversations.rs` and `projects/assets.rs` | `assets::delete` deletes a document's comment threads | the `delete_asset` command deletes the threads, then calls `assets::delete` |
| `tools/files.py` and `tools/tables.py` | `read_file` reads tables through `tables.py` | `read_file` moves to `tools/reading.py`, which imports both; the import of `tables` stays inside the function, so reading a text file still does not load pandas |
| `interactive/catalogue.ts` and its 11 renderers | `RendererProps`, `Renderer`, `Renderers` | move to `interactive/types.ts` |

### `DocumentView.tsx`

Two hooks beside it in `src/components/documents/`: `useAutosave` (the save timer, the save and
the time of the last edit) and `useCommentThreads` (the threads, the selected one, and
commenting, resolving, deleting, selecting and hiding them). Drafting stays in the effect that
loads the document: it is the first half of one flow, draft then load, and as a hook it would take
the editor's `replace`, `load`, `render` and the error and drafting setters. The component keeps
the editor, loading, suggestions, the toolbar and the layout.

### Tests removed

Each test is read in full before it is deleted; one that turns out to guard one of the five
reasons in `CLAUDE.md` is kept and reported.

- UI: `InteractiveComponent.test.tsx`, `interactive/document.test.tsx`,
  `workflow/workflowLayout.test.ts`, `workflow/workflowEdit.test.ts`,
  `settings/endpoint.test.ts`, `documents/qmd.test.ts`, and the `markdownSource` test of
  `protocol/references.test.ts`.
- Scripts: `release-lib.test.mjs`, `third-party-lib.test.mjs`.
- Rust: `the_builtin_library_has_no_problems`.
- Sidecar: `test_every_template_loads_fills_and_draws`.

Read in full, these guard a reason in `CLAUDE.md` and stay: `draftFromDoc` (the UTF-16 offsets
the core stores), `jevs_answers_decide_who_answers_and_how` (unknown IDs in Jev's answers),
`a_reply_that_cannot_start_is_explained` (a stopped sidecar),
`deleting_a_conversation_removes_its_logic_rows` (rows left behind; the other deletion test does
not check `message_logic`), `saving_an_empty_name_clears_it_and_keeps_other_keys` (keys of the
profile file the app does not know), and `tests/test_logic.py` (which sheet, join and aggregate a
data Trait used).

Fixtures and helpers left without a test (`test_support` functions, `scripts` exports used only
by a deleted test) are deleted with them.

## Risks / Trade-offs

- [A move changes behaviour by accident] → Code moves without edits; `cargo test`, `npm test`,
  `uv run pytest`, `tsc` and `npm run lint` pass after each task.
- [Large diffs are hard to review] → One task per file; the moves are mechanical, so the review
  looks at the new layout and the `use` lines.
- [Fewer tests] → Only tests outside the five reasons in `CLAUDE.md` go.

### `CLAUDE.md` "Code conventions"

The tuple rule is removed, the Tests section gains "Add a test only when the user agreed to
it.", and "Code conventions" gains:

- Name a file after what it holds, so a reader can guess the file from the feature.
- Dependencies point one way: a lower module (storage, Assets) never calls a higher one
  (Conversations, the commands). When two modules need each other, the shared piece moves.
- Write code directly: no function that only forwards a call, no trait or interface with one
  implementation.
- Merge only code that does the same thing; code that only looks alike stays apart.
- When a linter rule makes code read worse than a person would write it, raise it with the user;
  whether the rule changes or the code does is decided case by case.
