# Design

## Context

See proposal.md - Why. Today `ipc.rs` builds `Runs`, then `Routing`, then sets on `Runs` a
closure that calls `Routing::hand_off`, which spawns a thread per hand-off because Jev's
answer arrives on the thread that reported the run's end. `Runs` keeps the closure and the
Quarto check as `Mutex<Option<…>>`, and skips a hand-off when none is set.

## Goals / Non-Goals

**Goals:**
- `Runs` neither calls nor imports `routing`; everything it needs is given when it is built.
- Hand-offs start exactly as today, each on its own thread.

**Non-Goals:**
- Changing how a hand-off is routed or which settings it uses.

## Decisions

**A channel for hand-offs.** `ipc.rs` creates an `mpsc` channel; `Runs::new` takes the
`Sender<HandedOff>`, and `Routing::new` takes the `Receiver<HandedOff>` with a `Weak<Runs>`.
`Routing::new` starts a thread that, for each received hand-off, spawns the thread
`Routing::hand_off` spawns today, so a slow Jev answer for one hand-off still does not hold up
another. The thread ends when `Runs`, and so the sender, is dropped. A send that fails, when
routing is gone, is ignored as today's missing router is. Alternatives (a per-run callback,
returning hand-offs from `Runs::handle`) were set aside in #222's planning.

**The document check at build time.** `Runs::new` takes the `DocumentGate`; Quarto is built
before `Runs`, so nothing needs setting later. The field is no longer optional.

**Shared items move to their users.** `RouteSettings` moves to `runs.rs`, beside `RunSpec`,
which carries it; `routing.rs` and `ipc.rs` import it from there. `route_mini_mes` becomes
`RouteMiniMe::all(&Library)` in `link.rs`, beside the type it builds; `link.rs` already
imports from `library`. `JEV_MARGIN` moves to `runs/asks.rs`, beside the `route.start` it
times.

**Tests.** Fixtures that build `Runs` pass a sender whose receiver they drop and a gate that
allows; the routing fixture passes its own channel.

## Risks / Trade-offs

- [A hand-off posted while routing's thread is gone] → It can only be gone with the app; the
  send fails and is ignored, as a missing router is today.

## Migration Plan

Code only. Rollback is reverting the merge.
