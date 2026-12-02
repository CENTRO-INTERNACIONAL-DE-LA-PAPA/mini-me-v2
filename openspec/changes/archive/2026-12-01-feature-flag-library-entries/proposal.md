# Proposal

## Why

Every built-in Mini-Me and Trait ships to everyone in every build, so the experimental data
analytics work (the EDA and Diagnostic Analytics Mini-Mes) cannot land without being finished
and ready for all users. A feature flag that gates a library entry lets the release carry
that work hidden, with testers opting in by entering the flag's ID, as the rest of the flag
system already does.

## What Changes

- A built-in Mini-Me or Trait definition can carry an optional `feature_flag` naming a feature
  flag's ID.
- The first flag, `experimental-traits`, is added to the core's flag list.
- While the flag is off, a flagged entry is hidden everywhere: not in the `@` list, not in the
  Library view, and not offered to Jev for routing, hand-off, or a run's Mini-Me list. While
  the flag is on, it appears in all of them, at once, without a restart.
- A user-made Mini-Me whose Workflow references a Trait that is hidden by a flag is itself
  hidden from the `@` list and routing while the flag is off.
- Exploratory Data Analysis and Diagnostic Analytics, and the eight Traits only they use
  (*Describe Variables*, *Find Correlations*, *Detect Outliers*, *Find Clusters*, *Compare
  Groups*, *Find Drivers*, *Check Confounders*, *Analyze Trends*), carry the flag. *Plot* and
  *Profile Data* do not, because the stable Plotter and Profiler share them.
- The core's library consistency check reports a built-in definition whose `feature_flag`
  names a flag the release does not carry.

## Capabilities

### New Capabilities

(None.)

### Modified Capabilities

- `feature-flags`: a flag can gate a library entry; the release carries the
  `experimental-traits` flag.
- `mini-mes`: a Trait or Mini-Me definition may carry `feature_flag`; a flagged entry is
  hidden from the `@` list and routing while its flag is off, including a user-made Mini-Me
  that references a hidden Trait; Exploratory Data Analysis and Diagnostic Analytics (and the
  eight exclusive Traits) are gated.
- `library-editors`: the Library view omits entries hidden by a feature flag.
- `routing`: Jev's `mini_me`/`next_mini_me` options and a run's Mini-Me list cover the
  library's entries minus those hidden by a feature flag (two one-line wording changes, so
  the routing spec stays consistent with the hiding rule).

## Impact

- `src-tauri/src/app/features.rs`: `FEATURES` gains `experimental-traits` (its first entry).
- `src-tauri/src/library.rs`: `TraitDef` and `MiniMe` gain `feature_flag: Option<String>`;
  the listing points filter by the active flags; `problems()` checks the flag IDs.
- `src-tauri/library/builtin.json`: `feature_flag` on the two Mini-Mes and the eight Traits.
- `src-tauri/src/ipc.rs` and `src-tauri/src/sidecar/link.rs`: the listing and routing points
  pass the active flag IDs through to the filter.
- The UI needs no new code: the `@` list, Library view and routing all read the core's
  already-filtered lists. No protocol types change, and the sidecar keeps no copy of the
  library, so no sidecar changes.
- No new external service, credential, or cost.

Out of scope: feature flags on user-made definitions (the field is ignored for them); any new
flag UI beyond the existing Developer page; per-Project flag state.
