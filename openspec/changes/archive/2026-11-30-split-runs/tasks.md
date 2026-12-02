# Tasks

## 1. Shared test fixture

- [x] 1.1 Move the test `Fixture` and its helpers from `runs.rs`'s `mod tests` into
  `runs::test_support`; verify `cd src-tauri && cargo test` passes

## 2. Split by job

- [x] 2.1 Move the API-key methods and types into `runs/keys.rs`; verify `cargo test` passes
  with no warnings
- [x] 2.2 Move the routing, summary and draft asks into `runs/asks.rs`, with their tests;
  update the imports of `Routed`, `RouteAnswers` and `DraftEvent` in `ipc.rs` and
  `routing.rs`; verify `cargo test` passes with no warnings
- [x] 2.3 Move the hand-off methods and types into `runs/hand_offs.rs`; update `HandedOff`'s
  import in `routing.rs`; verify `cargo test` passes with no warnings
- [x] 2.4 Move the Trait call requests into `runs/requests.rs`, with their tests; verify
  `cargo test` passes with no warnings and `runs.rs` holds only the Workflow runs
- [x] 2.5 Update `docs/architecture.md` where it names `runs.rs`

## 3. Check in the app

- [x] 3.1 User check: a message is routed to a Mini-Me and answered; Investigator runs
  through an approval; a document's draft is written; a Mini-Me hands off to another

## Workflow follow-up

- No `CHANGELOG.md` line: users see no change.
- Archive the change (`/openspec-archive-change`); it has no delta specs.
- Ask the user, then open the pull request into `dev`, after #242, referencing #222.
