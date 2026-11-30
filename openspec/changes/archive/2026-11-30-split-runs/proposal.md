# Proposal

## Why

`src-tauri/src/sidecar/runs.rs` is 2,153 lines doing four jobs on one `Runs` type: running a
Mini-Me's Workflow, asking the sidecar for one-off answers (routing, summaries, drafts),
answering the requests a Trait makes while it runs, and deciding which API key a call may get.
A change to any one of them means reading the whole file (#222).

## What Changes

- `runs.rs` keeps the `Runs` type, its shared state and the Workflow runs (start, resume,
  pause, cancel, the run frames, running status).
- A `runs/` folder next to it holds the other jobs, each adding methods to `Runs`:
  - `asks.rs`: routing, summary and draft requests to the sidecar and their answers;
  - `requests.rs`: the core requests a Trait call makes (files, components, results,
    document suggestions, history, features, Dataverse);
  - `hand_offs.rs`: accepting a hand-off during a call and starting it when the reply ends;
  - `keys.rs`: which API key a Trait call, routing, summary, draft or decision may get.
- Each file carries the tests of its job; the shared test fixture moves into `runs`'s
  `test_support`.
- `Routed`, `RouteAnswers` and `DraftEvent` move to `runs::asks`, and `HandedOff` to
  `runs::hand_offs`; `ipc.rs` and `routing.rs` import them from there.

No behaviour changes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None: this change moves code only (`skip_specs`).

## Impact

- `src-tauri/src/sidecar/runs.rs` and the new `src-tauri/src/sidecar/runs/` files.
- Imports in `src-tauri/src/ipc.rs` and `src-tauri/src/sidecar/routing.rs`.
- `docs/architecture.md` where it names `runs.rs`.
- No new dependency, external service, credential or cost to the user.

Out of scope: breaking the `runs` ↔ `routing` loop (the next part of #222), changing any
method's behaviour or locking, and splitting `ipc.rs`.
