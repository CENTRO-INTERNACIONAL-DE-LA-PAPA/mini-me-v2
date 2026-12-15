# Proposal

## Why

Today a feature flag is on while it is listed: turning it off removes it, and turning it on again
needs its ID. Testers comparing behaviours, such as the data Mini-Me variants that will sit behind
flags next, need to switch a flag off and on again without retyping its ID.

## What Changes

- In Mini-Me, entering a flag's ID adds it to the tester's list, switched on. Each listed flag has
  an on/off switch; switching it off keeps it listed.
- In Mini-Me Canary (which dev builds also run as), every flag the release carries is listed from
  the start, switched off, and the ID field is hidden.
- The list and each flag's switch persist across restarts and updates, and stay while Developer
  mode is off.
- **BREAKING**: flags stored by earlier versions are not carried over. Flags already turned on
  in Mini-Me must be entered again, and every flag starts off in Mini-Me Canary.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `feature-flags`: entering an ID adds a flag to a list instead of turning it on; each listed flag
  is switched on and off; Mini-Me Canary lists every flag, switched off, with no ID field.

## Impact

- Rust core: `app/features.rs` (which flags are listed and on), `accounts/settings.rs` (stored
  list and switches), `ipc.rs` (flag commands).
- UI: the Feature flags section of the Developer page, `api.ts`, `useFeatureFlags`, the
  `FeatureFlag` type.
- Docs: `docs/feature-flags.md`.
- Unchanged: how a flag gates a library entry, and how the sidecar asks which flags are on
  (`features.active`).
- No new external service, credential or cost.

Out of scope: removing a flag from the list, flags for the data Mini-Me variants (the next
change), and removing `experimental-traits` (also the next change).
