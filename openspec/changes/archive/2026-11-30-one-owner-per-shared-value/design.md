# Design

## Context

See proposal.md - Why. Today:

- `sidecar-frames.json` holds one example of every link frame; Rust's link tests parse it, no
  sidecar test reads it. The sidecar handles frames as plain dicts, dispatched by a `match` on
  `type` in `app.py`; its tests capture what it sends through `SentFrames` in
  `tests/conftest.py`, which only `test_runs.py` uses.
- Jev's emoji are listed in `routing.rs` (`REACTIONS`, used to filter Jev's answer) and in
  `routing.py` (with the text Jev reads for each).
- A Step's name is worked out by `RunSpec::step_name` in `runs.rs` (for the `step.started`
  event) and `Step.name` in `workflow/model.py` (for prompts, earlier Step outputs and debug
  records), with the same rule.
- The core waits `ROUTE_TIMEOUT` (10 s) for a decision; the sidecar gives Typesafe's client
  `JEV_TIMEOUT_S` (8 s), so the sidecar always answers first.
- `"typesafe"` is written in `ipc.rs`, `runs.rs` (`ROUTING_KEY`), `secrets.rs` and
  `routing.py`. Routing, summary and decision requests share `Runs::answer_key`, which takes
  the provider the request names and checks it against the one allowed.

## Goals / Non-Goals

**Goals:**
- Each shared value has one owner, and the other process receives it on the link.
- A frame the sidecar sends or handles that differs from the fixture fails a sidecar test.

**Non-Goals:**
- Typing the sidecar's frames (pydantic or TypedDicts): the test checks the plain dicts.
- Checking the values inside frames: the test compares field names, not contents.
- The UI's copies of any of these values.

## Decisions

**Owners.** The sidecar owns the emoji and the Step naming rule, because it is where they are
used with a model: the emoji's descriptions are what Jev reads, and Step names go into
prompts. The core owns Jev's timeout and the Typesafe key's name, because it is the one
waiting for the decision and the one holding secrets. The other process reads each value from
the link and keeps no copy.

**Emoji.** The core drops `REACTIONS`; a reaction is any choice other than `none` that passes
the threshold and the reaction chance. Jev can only choose among the options the sidecar sent,
so the core's list only ever repeated the sidecar's. Alternative: the core sends the list in
`route.start`; rejected because the descriptions Jev needs would then also move to the core.

**Step names.** The sidecar adds `name` to every `step.started` it sends, from `Step.name`.
The core persists it in the `step.started` event and keeps checking that `step_id` is a Step
of the run; `RunSpec::step_name` goes away. Alternative: the core sends names in `run.start`;
rejected because it means adding names into the nested Workflow the core sends.

**Jev's timeout.** The core sends `jev_timeout_ms` in `route.start` (named like `duration_ms`
in `run.debug`), `ROUTE_TIMEOUT` minus a
2-second margin set next to it in `routing.rs`; the sidecar passes it to Typesafe's client and
`JEV_TIMEOUT_S` goes away. The margin keeps the sidecar's `route.error` ahead of the core's own
`jev_timeout`. Alternative: the sidecar subtracts its own margin from the core's timeout;
rejected because the two values would be coupled again.

**Typesafe key.** One constant in `secrets.rs` names the Typesafe account; `ipc.rs` and
`runs.rs` use it. A routing request's `secret.get` sends no `provider`, and the core answers
with the key it allows that request, the Typesafe one; a request that names a provider gets
`secret_not_allowed`. `SecretGetParams.provider` becomes optional; Trait calls, summary and
decision requests still name theirs, and their checks are unchanged.

**Fixture test.**
- `app.py` dispatches through a dict from frame type to handler instead of a `match`, so the
  handled types exist once and the test reads them: they must equal the types of the
  fixture's `core_to_sidecar` frames.
- `SentFrames` in `conftest.py` checks each frame as it is sent: its type has an example in
  the fixture's `sidecar_to_core` list, and its fields are a subset of the fields of that
  type's examples (some types, such as `step.started`, have more than one). A subset, not
  the same fields, because some frames leave out optional fields; an exact match would need
  one example per variant. Every
  existing test that uses the `link` fixture then checks its frames for free.
- The fixture path is resolved from the test file, `../../src-tauri/fixtures/`, which exists
  in the repository and in CI.

**Protocol.** Version 22 on both sides; the fixture's `step.started` and `route.start`
examples gain their new fields. The fixture has no `secret.get` example, so nothing changes
there for routing's request; Rust's routing tests cover it.

## Risks / Trade-offs

- [Only frames that tests send are checked] → The type check covers every frame the core
  sends; frames the sidecar sends are checked only where a test produces them. Task 1 lists
  which sidecar frame types no test sends, for the user to decide on.
- [A subset check misses a field the sidecar forgot to send] → The fixture's example holds
  every field; Rust's tests check that the core reads it. A missing required field still
  fails the core's parse in the app, as today.
- [The core no longer filters emoji] → A misbehaving sidecar could send any text as a
  reaction. It is stored and shown as text in a reaction chip; nothing else reads it.

## Migration Plan

The core and the sidecar ship together; the version bump makes a stale development sidecar
show as incompatible. Rollback is reverting the change.
