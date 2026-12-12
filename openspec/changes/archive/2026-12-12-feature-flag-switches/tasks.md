# Tasks

## 1. Core: listed flags with switches

- [x] 1.1 In `app/features.rs`, replace `active` with `listed(features, stored, is_canary)`, which returns each listed flag with `on` (design decision 2), and derive the "on" IDs from it; `FeatureFlag` gains `on`. Verify with `cd src-tauri && cargo check`.
- [x] 1.2 In `accounts/settings.rs`, replace `unlocked_features` and `locked_features` with `feature_flags: Vec<{ id, on }>`, and `unlock_feature` and `lock_feature` with `add_feature(id)` and `set_feature(id, on)` (decision 1). Update the existing assertion in `settings_without_ai_load_with_defaults` to the new field. Verify with `cd src-tauri && cargo test`.
- [x] 1.3 In `ipc.rs`, make `list_feature_flags` return `{ flags, entering_ids }`, and replace `unlock_feature_flag` and `lock_feature_flag` with `add_feature_flag` and `set_feature_flag` (decision 3); register them in `lib.rs`. Verify with `cd src-tauri && cargo test`.

## 2. UI: switches in the Feature flags section

- [x] 2.1 Update the `FeatureFlag` type, `api.ts` and `useFeatureFlags` to the new commands and response. Verify with `npx tsc --noEmit`.
- [x] 2.2 In `DeveloperPage.tsx`, show the ID row only when `entering_ids` is true, give each listed flag a `Switch`, and keep reloading the Mini-Me list after a change (decision 4). Verify in the app: in Mini-Me Canary every flag is listed and off, with no ID field, and switching `experimental-traits` on shows the data Mini-Mes in the `@` list at once. In Mini-Me, entering the ID lists the flag switched on, and switching it off keeps it listed. Both switches survive a restart.

## 3. Docs

- [x] 3.1 Update `docs/feature-flags.md`: how testers add a flag and switch it, and that every flag starts off in Mini-Me Canary. Verify by reading it against the spec delta.

## Workflow follow-up

- No CHANGELOG line: only testers with Developer mode on see the Feature flags section.
- Archive the change, syncing the delta into `openspec/specs/feature-flags/spec.md`.
- Open the pull request into `dev`.
