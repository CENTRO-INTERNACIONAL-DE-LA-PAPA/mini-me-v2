# Proposal

## Why

In Settings › Models & keys the AI model is typed by hand. A typo is saved without a check, and
every Mini-Me that calls the model fails later (#318). Picking the model from the provider's own
list avoids that, and an ID the provider does not list is flagged when saved.

## What Changes

- The Rust core lists a provider's models from its models API, with the key stored for it, as
  `{ id, name }`: Anthropic, OpenAI (chat models only), Google (`generateContent` models, without
  the `models/` prefix), OpenRouter, and Custom (`<endpoint>/models` for the OpenAI format,
  `<endpoint>/v1/models` with Anthropic headers for the Anthropic format).
- The model field loads that list when the page opens and whenever the provider, the Custom
  endpoint or format, or the provider's key changes, and filters it by ID and display name as
  the user types. For OpenAI, Anthropic, Google and OpenRouter the model is picked from the list
  (shadcn's `combobox`). For Custom the list only suggests and any typed ID is kept (Base UI's
  `Autocomplete`).
- For Custom, saving an ID the server does not list still saves it, and the row says so.
- When the list can't be loaded (no key, no network, Custom server down), the row says why; the
  saved model stays, and Custom still takes a typed ID.

Out of scope: a model per task (#184), model prices (#159), caching the list.

No new external service, credential or cost: the models APIs are the providers already used,
with the same keys.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `ai-providers`: listing a provider's models, picking the model from that list, and the alert
  for a model the provider does not list.

## Impact

- **Rust core:** `accounts/models.rs` (new; one request and parser per provider, the OpenAI
  filter), a `list_models` command in `ipc/accounts.rs`, registered in `lib.rs`.
- **UI:** `src/components/ui/combobox.tsx` and `input-group.tsx` (added with the shadcn CLI,
  restyled to DESIGN.md), `src/components/ui/autocomplete.tsx`, `ModelPicker.tsx`, used by `ModelRow` in `src/components/settings/ModelsPage.tsx`, `src/api.ts`,
  `src/protocol/types.ts`.
- No sidecar, protocol, storage or migration change. The key stays in the core.
