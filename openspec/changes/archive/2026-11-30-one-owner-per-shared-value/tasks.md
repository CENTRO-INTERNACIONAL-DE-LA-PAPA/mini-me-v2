# Tasks

## 1. Sidecar reads the frame fixture

- [x] 1.1 Dispatch `app.py`'s frames through a dict from frame type to handler instead of the
  `match`, with the same handlers; verify `cd sidecar && uv run pytest` passes
- [x] 1.2 Add `sidecar/tests/test_frames.py`: the handled frame types equal the types of the
  fixture's `core_to_sidecar` frames; verify it passes, and fails when a type is removed from
  the dict
- [x] 1.3 Make `SentFrames` in `tests/conftest.py` check every sent frame against the
  fixture's `sidecar_to_core` examples (type present, fields a subset of that type's
  examples); verify `uv run pytest` passes, and fails when a sent field is renamed
- [x] 1.4 List the `sidecar_to_core` frame types that no sidecar test sends, and report them
  to the user without adding tests
- [x] 1.6 Add one sidecar test that sends an echo run, a routing request, a summary and a draft
  without a key, a ping and `adapters.list` through the handlers and the checking test link;
  verify `uv run pytest` passes
- [x] 1.5 Correct the fixture sentence in `docs/architecture.md` ("The link protocol") to say
  which side reads which fixture

## 2. Step names from the sidecar, protocol 22

- [x] 2.1 Bump the link protocol to 22 in `link.rs` and `link.py`
- [x] 2.2 Send `name` (from `Step.name`) in every `step.started` the sidecar sends
  (`runs.py`, `workflow/`); add `name` to the fixture's two `step.started` examples; verify
  `uv run pytest` passes with the checking test link
- [x] 2.3 Read `name` from the `step.started` frame in `link.rs` and persist it in the
  `step.started` event; remove `RunSpec::step_name`, keeping the check that `step_id` belongs
  to the run; verify `cd src-tauri && cargo test` passes
- [x] 2.4 Update `docs/architecture.md` where it describes Step names or `step.started`

## 3. Jev's emoji owned by the sidecar

- [x] 3.1 Remove `REACTIONS` from `routing.rs` and accept any reaction other than `none` that
  passes the threshold and the reaction chance; verify `cargo test` passes

## 4. Jev's timeout owned by the core

- [x] 4.1 Send `jev_timeout_ms` in `route.start`, `ROUTE_TIMEOUT` minus a 2-second margin
  defined next to it in `routing.rs`; add it to the fixture's `route.start` example; verify
  `cargo test` passes
- [x] 4.2 Use `jev_timeout_ms` from `route.start` for Typesafe's client in `routing.py` and
  remove `JEV_TIMEOUT_S`; verify `uv run pytest` passes

## 5. Typesafe key owned by the core

- [x] 5.1 Name the Typesafe account with one constant in `secrets.rs`, used by `ipc.rs` and
  `runs.rs`; verify `cargo test` passes
- [x] 5.2 Make `secret.get`'s `provider` optional: a routing request with no provider gets the
  Typesafe key, and one that names any provider gets `secret_not_allowed`; update the
  existing routing-key test in `runs.rs` to cover both; verify `cargo test` passes
- [x] 5.3 Send routing's `secret.get` with no provider in `routing.py`; verify `uv run pytest`
  passes

## 6. Check in the app

- [x] 6.1 User check: in a development build, send a message without a mention and see Jev
  route it and react; run a multi-Step Mini-Me such as Investigator and see each Step named
  in the progress card as before

## Workflow follow-up

- No `CHANGELOG.md` line: users see no change.
- Archive the change (`/openspec-archive-change`), syncing its delta specs into
  `openspec/specs/`.
- Ask the user, then open the pull request into `dev` with `Closes #220` left out, since #220's
  second part (UI bindings) remains; reference #220 instead.
