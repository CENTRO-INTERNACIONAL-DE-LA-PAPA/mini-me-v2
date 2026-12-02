# Tasks

## 1. Runs imports nothing from routing

- [x] 1.1 Move `RouteSettings` to `runs.rs`, `route_mini_mes` to `RouteMiniMe::all` in
  `link.rs` and `JEV_MARGIN` to `runs/asks.rs`; verify `cd src-tauri && cargo test` passes with
  no warnings and `grep routing src-tauri/src/sidecar/runs*` finds no import

## 2. Wiring at build time

- [x] 2.1 `Runs::new` takes the document gate and the hand-off sender; remove
  `set_document_gate`, `set_hand_off_router` and `HandOffRouter`; `Routing::new` takes the
  receiver and a `Weak<Runs>` and starts the thread that routes hand-offs; update `ipc.rs` and
  the test fixtures; verify `cargo test` passes with no warnings

## 3. Check in the app

- [x] 3.1 User check: a Mini-Me hands off to another and the other answers; a Mini-Me writes a
  document

## Workflow follow-up

- No `CHANGELOG.md` line: users see no change.
- Archive the change (`/openspec-archive-change`); it has no delta specs.
- Ask the user, then open the pull request into `dev`, referencing #222.
