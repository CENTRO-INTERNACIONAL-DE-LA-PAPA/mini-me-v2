# Design

## Context

See `proposal.md` for why. The Rust core chooses each wait in `src-tauri/src/ipc.rs`:
`MODEL_TEST_TIMEOUT` (60 s), `SUMMARY_TIMEOUT` (120 s), `TITLE_TIMEOUT` (30 s), all passed to
`Runs::summarize`, and `DRAFT_IDLE` (90 s), passed to `Runs::draft` as the longest gap without
new text. Each call already holds the `CallModel` it sends, whose `provider` says whether it is
`custom`. The sidecar's model clients set no wait of their own, so the core's wait is the one
that ends the call.

On the team's server (llama-swap in front of vLLM) a cold request took 230 seconds; a loaded
model answers a short request in under a second.

## Goals / Non-Goals

**Goals:**
- A Custom model's first call after it unloads succeeds instead of timing out.
- Waits for the cloud providers stay as they are.

**Non-Goals:**
- Knowing whether a server is loading a model; Mini-Me cannot ask a generic OpenAI- or
  Anthropic-compatible endpoint, so it allows the time to every Custom call.
- Changing how a timed-out call is reported.

## Decisions

**The Rust core picks the wait from the call's provider.** Each of the four call sites passes the
wait through one helper in `ipc.rs` that takes the `CallModel` and the cloud wait and returns the
Custom wait when `provider` is `custom`. The core already owns these waits; the sidecar and the
protocol stay as they are.
*Alternatives:* a wait field in the `summary.start` frame for the sidecar to enforce (moves a
core concern into the sidecar and changes the protocol); raising the constants for every
provider (a cloud outage would take minutes to show).

**The UI chooses the popover text from the provider in the fields.** `ModelsPage.tsx` already
knows the provider being tested, saved or not, so it shows the longer text for Custom without a
new command or field.

**A Custom wait is the cloud wait plus a five-minute load allowance.** That gives the test 6
minutes, a title 5.5, an Overview summary 7 and a draft 6.5 without new text. Adding the allowance
keeps each call's usual time to write once the model has loaded, so a long Overview summary is
not squeezed by a slow load.
*Alternative:* a flat five minutes for all four (one constant, but a long summary after a
230-second load would have about 70 seconds to write).

**A draft gets the extra time for its whole length.** `Runs::draft` takes one idle wait; giving
Custom the longer one throughout keeps that one value. Once the model has loaded, text arrives in
seconds, so the longer wait only matters if the server stalls.

## Risks / Trade-offs

- [A Custom server that is down or unreachable on a hung connection takes minutes to fail] →
  The popover says a local server may take a few minutes. A refused connection, such as nothing
  listening on the endpoint, still fails at once with `provider_unavailable`.
- [A server slower to load than the allowance still times out] → The allowance is set with
  margin over the measured 230 s; a Settings field remains possible later (out of scope).
