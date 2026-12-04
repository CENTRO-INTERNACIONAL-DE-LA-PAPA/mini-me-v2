# Tasks

## 1. Longer waits for Custom (Rust core)

- [x] 1.1 In `src-tauri/src/ipc.rs`, add one helper that takes the call's `CallModel` and a cloud
  wait and returns the cloud wait plus a five-minute load allowance when the provider is `custom`,
  and the cloud wait otherwise; verify with `cd src-tauri && cargo build` (run by the
  user). No test: these are constants and a one-line lookup.
- [x] 1.2 Pass the test, title, Overview summary and draft waits through that helper at their
  four call sites; verify in the app with Custom pointed at kiwanda while its model is unloaded:
  "Test model" passes after the load instead of saying the model did not answer in time.
- [x] 1.3 Verify a cloud provider is unchanged: with OpenAI or Anthropic and a model that works,
  "Test model" still passes in seconds, and the four waits for non-Custom providers in `ipc.rs`
  read as before.

## 2. Popover text (UI)

- [x] 2.1 In `src/components/settings/ModelsPage.tsx`, show "Testing the model… A local server
  may take a few minutes to load it." while a Custom test runs, and "Testing the model…" for the
  other providers; verify in the app by testing once with Custom and once with another provider.

## 3. Release notes

- [x] 3.1 Add a line under "Improved" in `CHANGELOG.md`, for example "Custom models on a local
  server get a few minutes to load before Mini-Me gives up."; verify it reads in plain language.

## Workflow follow-up

- Archive the change (`/openspec-archive-change`), syncing the `ai-providers` delta.
- Ask the user, then open the pull request from `fix/custom-model-load-wait` into `dev`.
