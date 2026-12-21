# Design

## Context

The model ID is a free-text `Input` in `ModelRow` (`src/components/settings/ModelsPage.tsx`).
`set_ai_model` → `AiSettings::new` only trims it. Keys live in the OS keychain behind
`SecretSource::get` (`accounts/secrets.rs`); model calls and Test model go through the sidecar,
while the core already makes its own web requests with `reqwest` (blocking client, 30 s
timeout) for the Ai2 sign-in. `src/components/ui` has no combobox yet.

## Goals / Non-Goals

Goals: pick the model from the provider's list, filter it while typing, flag an unlisted ID on
Save, and keep typing possible when the list can't be loaded.

Non-Goals: see the proposal's out-of-scope list.

## Decisions

Settled by the user (the first two in #318):

- **The list comes from the provider's models API**, for the provider chosen, with its stored key.
- **An unlisted ID is saved with an alert**, not blocked: for Custom only. The user later
  changed this for OpenAI, Anthropic, Google and OpenRouter, whose lists come straight from the
  provider: there the model is picked from the list, so no typo can be saved. A saved model the
  list lacks is added to it so it still shows.
- **Custom keeps typing** (settled by the user), with the server's list as suggestions.
- **The core fetches the list**, not the sidecar: the key never leaves the core, the list works
  without the sidecar, and it is a Settings task. Provider differences live in one new file,
  `accounts/models.rs`.
- **No cache**: the list loads when Models & keys opens and when the provider, Custom endpoint
  or format, or key changes.
- **OpenAI keeps everything but known non-chat models**, by ID substring (`embedding`,
  `whisper`, `tts`, `dall-e`, `image`, `moderation`, `audio`, `realtime`, `transcribe`,
  `search`). An allow-list of prefixes would not work: `gpt-image-1` and `gpt-4o-mini-tts`
  start with `gpt-`.
- **shadcn's `combobox`** for the four providers, added with the CLI and restyled to DESIGN.md.
  A combobox resets typed text that matches no item when it closes, so Custom uses Base UI's
  `Autocomplete` (`ui/autocomplete.tsx`, written by hand: shadcn has none), whose value is the
  typed text, with the combobox's popup and list. Both sit in `ModelPicker`, with the list
  loaded by `useModelList`, so #184's model fields can reuse them.

How it fits together:

- `list_models(provider, endpoint, api_format)` checks the provider and, for Custom, the
  endpoint (`AiSettings::new`'s checks), reads the key, runs the request in a blocking task and
  returns `[{ id, name }]` sorted by name; failures are `AppError`s with a message for the row
  ("Add an OpenAI key first.", "Couldn't reach the endpoint.").
- Paginated APIs (Anthropic `after_id`, Google `pageToken`) are followed to the end.
- For Custom, the UI compares the saved ID with the loaded list to show the alert; nothing
  changes in `set_ai_model`.
- **One parser test** (settled by the user) in `accounts/models.rs`: a small sample response per
  provider, including a malformed one, and the OpenAI and Google filters.

## Risks / Trade-offs

- OpenRouter lists hundreds of models; the combobox filters on the client, which is fast enough
  for that size.
- Provider response shapes can change; an unexpected response becomes "couldn't load", and
  typing still works.
