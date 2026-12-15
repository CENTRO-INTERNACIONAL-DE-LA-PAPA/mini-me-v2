# Design

## Context

The Rust core owns which flags are on (`feature-flags` spec). Settings store two lists today:
`unlocked_features` (IDs entered, on in Mini-Me) and `locked_features` (IDs turned off, off in
Mini-Me Canary). `features::active` turns those into the flags that are on; the core gives them to
the UI (`list_feature_flags`), to `Runs` for the sidecar's `features.active`, and to the library
filter. `npm run tauri:dev` runs with the Canary config, so dev builds are Mini-Me Canary
(`is_canary`). The UI does not know which app it runs in.

## Goals / Non-Goals

**Goals:**
- One place in the core decides which flags are listed and which are on, for both apps.
- The UI learns from the core whether to show the ID field.

**Non-Goals:**
- Changing who consumes the "on" set: `features.active`, library gating and the UI's on-checks
  keep receiving the IDs of flags that are on.

## Decisions

### 1. Stored as one list of switched flags
Settings replace `unlocked_features` and `locked_features` with one field, `feature_flags`, a
list of `{ id, on }`. In Mini-Me the stored entries are the listed flags. In Mini-Me Canary every
carried flag is listed, and a flag with no stored entry is off. Entries for flags the release no
longer carries are ignored, as today. The old fields are dropped from `Settings`, so serde
ignores them in old settings files and their flags are not carried over.

Alternative: two ID lists (`added_features`, `features_on`). This was rejected because the two
lists can disagree, for example an ID that is on but not added.

### 2. `features.rs` computes the listed flags with their switches
`features::listed(features, stored, is_canary)` returns each listed flag with `on`, in `FEATURES`
order. The "on" set every consumer uses is computed from it, so the list and the gating cannot
disagree. `Settings` gets `add_feature(id)` (list it and switch it on) and
`set_feature(id, on)` in place of `unlock_feature` and `lock_feature`.

### 3. IPC commands
- `list_feature_flags` returns `{ flags: FeatureFlag[], entering_ids: bool }`. Each
  `FeatureFlag` gains `on`. `entering_ids` is false in Mini-Me Canary, so the core keeps the
  per-app rule and the UI only follows it.
- `add_feature_flag(id)` replaces `unlock_feature_flag`, and still fails with `wrong_id`.
- `set_feature_flag(id, on)` replaces `lock_feature_flag`. In Mini-Me it changes only a listed
  flag, so a switch cannot add a flag without its ID.

All three update the active features in `Runs`, as `change_features` does today.

### 4. UI
The Feature flags section keeps its layout. The ID row shows only when `entering_ids` is true.
The list heading "Active" is dropped in both apps, because the section title already says what is
listed. Each row's
"On" label and "Turn off" button are replaced by the existing `Switch` component. After any
change, the section reloads the flags and the Mini-Me list, as `reloadFlagGatedLists` does today.

## Risks / Trade-offs

- [Flags already turned on in Mini-Me are lost after the update] → Testers enter their IDs
  again. There is one user and no backward compatibility.
- [Every flag starts off in Mini-Me Canary, so its experimental entries are hidden until switched
  on] → This is intended; Canary runs what Mini-Me ships until a tester opts in.
