# Tasks

## 1. Core: whether onboarding is due

- [x] 1.1 Add `onboarding_done` to `Settings` (serde default false, false in a new file), and the IPC commands `get_onboarding_due` and `finish_onboarding`, registered in `lib.rs` (design decisions 1 and 2). Verify with `cd src-tauri && cargo test`.

## 2. UI: the welcome panel

- [x] 2.1 Add the shadcn Dialog component (the user runs `npx shadcn@latest add dialog`), then restyle it to DESIGN.md as a floating sheet over a dimmed desk (decision 3). Verify with `npx tsc --noEmit`.
- [x] 2.2 Give the panel its own sharing switch over `api.setShareUsageData`, leaving `UsageSharingRow` in `AboutPage.tsx` (decision 4). Verify with `npx tsc --noEmit`.
- [x] 2.3 Add the welcome panel with its text, name field, sharing row, "Skip" and "Get started" (decision 4), and open it from `App.tsx` when `get_onboarding_due` is true. Verify with `npx tsc --noEmit`.
- [x] 2.4 Check in the app, after deleting `settings.json` from the Canary config folder: the panel opens over Home; Escape and clicks outside do nothing; a 101-character name keeps it open with the reason; "Get started" with "Ana Pérez" closes it and Settings → General shows the name; turning the switch off then "Skip" leaves it off in Settings → About; after a restart the panel does not open.

## 3. Changelog

- [x] 3.1 Add a "New" line to `CHANGELOG.md`: on first start, Mini-Me asks your name and shows whether usage data is shared with CIP. Verify by reading it.

## Workflow follow-up

- Archive the change, syncing its spec into `openspec/specs/onboarding/`.
- Open the pull request into `dev`, closing #298.
