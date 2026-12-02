# Proposal

## Why

The Rust core and the sidecar each keep their own copy of a few values that must agree: Jev's
reaction emoji, the rule that names a Step, how long the sidecar waits for Jev, and the
Typesafe key's name. A copy changed on one side only fails silently: a reaction is dropped, a
Step shows two names, slow messages go to the fallback Mini-Me, or Jev never gets its key. The
link's frame fixture, `sidecar-frames.json`, is checked only by Rust, so a field renamed in the
sidecar passes every test and breaks the app. Doing this before the module splits of #222 lets
the fixture catch frames the refactor changes by mistake.

## What Changes

- A sidecar test reads `src-tauri/fixtures/sidecar-frames.json`: every frame type the core
  sends is one the sidecar handles, and every frame the sidecar sends in its tests has the
  fields of that type's example in the fixture.
- The sidecar owns Jev's reaction emoji. The core keeps no list and accepts any reaction
  other than `none` that passes the threshold and the reaction chance.
- The sidecar owns how a Step is named. `step.started` carries the Step's `name`, and the
  core persists that name instead of working it out.
- The core owns how long Jev may take. `route.start` carries Jev's timeout, which the sidecar
  uses instead of its own.
- The core owns the Typesafe key's name. A routing request's `secret.get` names no provider,
  and the core answers with the Typesafe key; inside the core, one constant names it.
- **BREAKING** (link only): `step.started` and `route.start` gain a field and routing's
  `secret.get` drops one, so the link protocol version goes from 21 to 22. The core and the
  sidecar ship together, so users see no change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `trait-execution`: the sidecar's `step.started` frame carries the Step's name; the link
  protocol version is 22.
- `workflows`: the core's `step.started` event takes its `name` from the sidecar's frame.
- `routing`: `route.start` carries Jev's timeout; a routing request's `secret.get` names no
  provider.
- `credentials`: a `secret.get` from a routing request names no provider and gets the
  Typesafe key.

## Impact

- Rust core: `link.rs` (frames, protocol version), `routing.rs` (emoji list, timeout sent),
  `runs.rs` (Step names, `secret.get` for routing), `ipc.rs` and `secrets.rs` (the Typesafe
  key's name).
- Sidecar: `link.py` (protocol version), `app.py` (handled frame types), `runs.py` and
  `workflow/` (Step names in `step.started`), `routing.py` (timeout, `secret.get`), and a new
  `tests/test_frames.py` with a checking test link in `tests/conftest.py`.
- `src-tauri/fixtures/sidecar-frames.json` and `docs/architecture.md`.
- No new external service, credential or cost to the user.

Out of scope: generating the UI's types and command bindings (`src/api.ts`,
`src/protocol/types.ts`) and the `"typesafe"` name in the UI, which are #220's second part;
any change to what users see.
