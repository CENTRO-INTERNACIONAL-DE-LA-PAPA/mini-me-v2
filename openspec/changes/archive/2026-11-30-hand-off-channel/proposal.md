# Proposal

## Why

Routing starts replies through `Runs`, and `Runs` calls back into routing when a reply with a
hand-off ends. Because each needs the other, the app builds `Runs` with empty slots and fills
them after building `Routing` (`set_hand_off_router`, and likewise `set_document_gate`); a
missing step would silently drop hand-offs. The two modules also import from each other. #222
asks for routing to receive hand-offs without `Runs` calling into it.

## What Changes

- `Runs` gets the sending end of a channel when it is built and posts each hand-off to it;
  `Routing` gets the receiving end and starts each handed-off reply from its own thread. The
  `set_hand_off_router` step and `HandOffRouter` go away.
- `Runs` gets the document check (Quarto) when it is built; `set_document_gate` goes away.
- `RouteSettings` moves to `runs.rs`, `route_mini_mes` becomes `RouteMiniMe::all` in
  `link.rs`, and `JEV_MARGIN` moves to `runs/asks.rs`, so `runs` imports nothing from
  `routing`.

No behaviour changes: hand-offs and document checks work as before.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None: the code's wiring changes, not what the app does (`skip_specs`).

## Impact

- `src-tauri/src/ipc.rs` (startup), `sidecar/runs.rs`, `sidecar/runs/hand_offs.rs`,
  `sidecar/runs/asks.rs`, `sidecar/routing.rs`, `sidecar/link.rs`, and the test fixtures that
  build `Runs` or `Routing`.
- No new dependency, external service, credential or cost to the user.

Out of scope: the rest of #222 (the Conversation `kind` column, the sidecar and UI splits).
