# Proposal

## Why

A Custom provider is often a local server, such as a llama-swap/vLLM machine on the CIP
network, that unloads idle models and loads one into the GPU on the next request. On the team's
server that first request took 230 seconds. Mini-Me gives up long before: "Test model" waits 60
seconds, so a model that works fails its test, and the first summary, Conversation title or draft
after the model unloads fails the same way.

## What Changes

- When the provider is **Custom**, Mini-Me waits longer for the AI model in four places: "Test
  model", Project Overview summaries, Conversation titles and document drafts. The extra time
  covers a local server loading the model (the length is an open question in `design.md`).
- OpenAI, Anthropic, Google and OpenRouter keep today's waits, so a cloud provider that is down
  still fails quickly.
- While "Test model" runs with Custom, the popover says that a local server may take a few
  minutes to load the model, so a long wait does not look frozen.

## Capabilities

### New Capabilities

(None.)

### Modified Capabilities

- `ai-providers`: a Custom model gets time to load before Mini-Me gives up, and "Test model"
  says so while it waits.

## Out of scope

- A Settings field for how long to wait.
- Replies from Mini-Mes: their Traits' calls have no wait of Mini-Me's own today, and this
  change adds none.
- Routing: Jev's (Typesafe's) wait does not depend on the AI model.
- Keeping a local model loaded, or warming it up in advance.
- Telling a slow model apart from a model that is loading.

## Impact

- **Rust core:** `src-tauri/src/ipc.rs`, where the four waits are chosen.
- **UI:** `src/components/settings/ModelsPage.tsx`, the "Testing the model…" text.
- **Sidecar, protocol:** unchanged.
- No new external service, credential, dependency or cost.
