# Design

## Context

See proposal.md - Why. `Runs` holds one `Mutex<Inner>` with the open runs, the pending
routing and summary requests, the drafts and the key providers; every job locks it. Frames
from the sidecar arrive in one `Runs::handle`, which dispatches run frames to the run methods
and `route.*`, `summary.*` and `draft.*` frames to the ask methods; `core.request` goes to
`Runs::respond`.

## Goals / Non-Goals

**Goals:**
- One file per job, each readable without the others.
- The same behaviour, state and locking as today.

**Non-Goals:**
- Separate types with their own state or locks (chosen against in #222's planning).
- Re-exports: a type's path says which file it lives in, as in the module grouping.

## Decisions

**One type, several `impl Runs` blocks.** `runs.rs` declares `mod asks; mod requests;
mod hand_offs; mod keys;` and keeps `Runs`, `Inner`, `Run`, `RunSpec` and the Workflow run
methods. Each child adds an `impl Runs` block. Children see the parent's private types and
fields (Rust privacy follows the module tree), so nothing in `runs.rs` gains visibility.

**Visibility of moved methods.** A method a child defines and the parent (or another child)
calls becomes `pub(super)`, for example the ask methods `handle` dispatches to; methods only
the child uses stay private; methods other modules call stay `pub`.

**What goes where.**
- `asks.rs`: `route`, `summarize`, `draft`, `cancel_draft`, `draft_event`, the shared
  `request` and `answered` helpers, `NoAnswer`, `Pending`, `Routed`, `RouteAnswers`,
  `DraftEvent`.
- `requests.rs`: `respond`, `answer` and the per-method handlers (`write_asset`,
  `conversation_results`, `conversation_history`, `active_features`, `suggest`,
  `read_component`, `add_component`, `show_document`, `read_asset`, `search_dataverse`), their
  params types, `Place`, and `decode_asset`, `reply_ended`, `parse_params`.
- `hand_offs.rs`: `accept_hand_off`, `hand_off_allowed`, `hold_hand_off`, `drop_hand_off`,
  `hand_off_for`, `hand_off_card`, `hand_off`, `HandOff`, `HandedOff`, `HandOffParams`,
  `HandOffRouter`, `hand_off_refused`.
- `keys.rs`: `answer_key`, `routing_key`, `secret`, `secret_value`, `require_secret_get`,
  `not_allowed`, `SecretGetParams`, `RoutingKeyParams`, `ROUTING_KEY`.
- Hand-offs get their own file, not a place in `requests.rs`: they span a call's request and
  the reply's end, and the next part of #222 moves their start into routing.

**Tests.** The `Fixture` and its helpers (`fixture`, `quick`, `info`, `start_route`,
`start_summary`, `start_draft`, `wait_for`, `error_code`, `result`) move from `runs.rs`'s
`mod tests` into `runs::test_support`, which the child files' tests use. Each test moves, whole,
to the file of the job it checks.

## Risks / Trade-offs

- [Code moved with a wrong edit] → Methods move whole, with no change to their bodies beyond
  paths; `cargo test` and the user's app check cover the jobs.
- [Lines of one function split across files hide a bug in review] → No function is split;
  the diff reads as moves plus `pub(super)` and `use` lines.

## Migration Plan

Code only. Rollback is reverting the merge.
