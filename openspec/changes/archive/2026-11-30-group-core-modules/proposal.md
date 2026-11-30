# Proposal

## Why

The Rust core's 32 modules all sit side by side in `src-tauri/src/`, so finding the code for a
concept (a Project's storage, the sidecar, documents) means knowing file names. #222 is about
to split `runs.rs` into several files; grouping the modules first gives that split, and the
later parts of #222, a folder to land in.

## What Changes

- The core's modules move into seven folders by concept, with no change to their code beyond
  import paths:
  - `projects/`: `projects`, `project_activity`, `store`, `db`, `paths`, `assets`,
    `overview`, `approvals`
  - `conversations/`: `conversations`, `history`, `components`
  - `documents/`: `documents`, `suggestions`, `comments`, `quarto`
  - `library/`: `library`, `user_library`
  - `sidecar/`: `sidecar`, `link`, `runs`, `routing`
  - `accounts/`: `secrets`, `ai2`, `dataverse`, `settings`, `user_profile`
  - `app/`: `updates`, `features`
- `lib.rs`, `main.rs`, `ipc.rs`, `error.rs`, `sync.rs` and `protocol.rs` stay at the top: every
  folder uses them.
- `docs/architecture.md` and `CLAUDE.md` name the files at their new paths.

No behaviour changes: the app, the protocol, the stored data and the tests stay the same.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None: this change moves code only, so it has no spec changes (`skip_specs`).

## Impact

- Every `src-tauri/src/*.rs` module except the six that stay at the top moves; most files'
  `use crate::…` lines change.
- `include_str!` paths to `src-tauri/fixtures/` and `src-tauri/library/` gain a `../`.
- `docs/architecture.md` and `CLAUDE.md` file references.
- No new dependency, external service, credential or cost to the user.

Out of scope: splitting `runs.rs` (the next part of #222), splitting `ipc.rs`, and any other
change to what a module contains.
