---
name: add-protocol-event
description: Steps for adding or changing a protocol event (stored in a Conversation, sent to the UI), a frame on the core-sidecar link, or a request a Trait makes to the core, keeping UI, core, sidecar and their shared fixtures in step. Load when a task touches protocol.rs, src/protocol/types.ts, sidecar/link.rs, link.py, context.py or src-tauri/fixtures.
---

# Events, frames and core requests

Decide which side owns the logic first. A spec change lists each event's type and payload.

## Event (core to UI, stored)

1. Add it to `EventKind` in `src-tauri/src/protocol.rs`.
2. Mirror it in `src/protocol/types.ts`.
3. Add an example to `src-tauri/fixtures/events.json` (tests on both sides parse it).
4. If it changes derived tables (`messages`, `components`, `reactions`, `message_steps`,
   `message_logic`): `apply_projection` in `src-tauri/src/projects/store/projection.rs`, same
   transaction as the event.
5. Fold it in `src/protocol/eventStore.ts`.

Events are never edited; a change is a new event. Old Projects hold every older type and shape, so
the UI and the projection keep reading them. Replay from sequence 1 must give the same view.

## Frame (core and sidecar)

1. Add it to `src-tauri/src/sidecar/link.rs` and the sidecar's handlers (`app.py`, or `runs.py`
   for run frames).
2. Add an example to `src-tauri/fixtures/sidecar-frames.json`. `sidecar/tests/conftest.py` fails if
   the sidecar doesn't handle a core frame or a test frame has no matching example.
3. Bump `PROTOCOL` (`sidecar/src/mini_me_sidecar/link.py`) and `SIDECAR_PROTOCOL`
   (`src-tauri/src/sidecar/link.rs`) together when either side relies on something the other may
   lack.

The sidecar's real stdout is reserved for frames; any other output must go to stderr.

## Core request (from a running Trait)

1. Add the method to `CallContext` (`sidecar/src/mini_me_sidecar/context.py`).
2. Answer it in `src-tauri/src/sidecar/runs/requests.rs` (`secret.get` is in `runs/keys.rs`). The
   core checks it against the calling Step's Trait via `call_id`.
3. File access goes through `ProjectPaths::resolve`; never send a path to the sidecar.
4. Saving files or showing components gets a tool, not a direct adapter call.
5. Add the fixture example and bump the protocol version, as for frames.
