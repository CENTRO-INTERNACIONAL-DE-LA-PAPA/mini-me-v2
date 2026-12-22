# Tasks

Tests: one parser test in `accounts/models.rs` (testing skill, crashes on input we don't control): a sample response per provider, a malformed one, and the OpenAI and Google filters.

## 1. Listing models in the core

- [x] 1.1 Add `accounts/models.rs` (one request and parser per provider, pagination, the OpenAI and Google filters, Custom by API format) with its parser test, and the `list_models` command, registered in `lib.rs`, with `listModels` in `src/api.ts` and its type in `src/protocol/types.ts`; verify with `cargo test` and `npx tsc --noEmit`.

## 2. The picker

- [x] 2.1 Add shadcn's `combobox` with the CLI, restyled to DESIGN.md, and replace the model `Input` in `ModelRow` with a picker that loads the list on open and on provider, endpoint, format or key changes, filters by ID and name, picks only from the list for the four providers (showing a saved model the list lacks), and says why when the list can't be loaded; verify with `npx tsc --noEmit`, then in the app: Anthropic lists its models and "haiku" filters them, switching to OpenAI reloads the list with chat models only, and with no key the row says why.
- [x] 2.2 For Custom, use Base UI's `Autocomplete` (`ui/autocomplete.tsx`) so typed text is kept with the server's list as suggestions, and say so on Save when the saved ID is not in a loaded list; verify in the app: with Custom, `my-fine-tune` stays after leaving the field, and saving an ID the server doesn't list saves it and says so.

## Workflow follow-up

- Add a line under "Improved" in `CHANGELOG.md`.
- Archive the change with `/openspec-archive-change`, then ask before opening the PR into `dev`.
