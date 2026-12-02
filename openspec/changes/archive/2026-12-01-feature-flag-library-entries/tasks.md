# Tasks

## 1. The flag and the definitions

- [x] 1.1 Add the `experimental-traits` flag to `FEATURES` in `src-tauri/src/app/features.rs` (name "Experimental Traits", one-line description), and drop the separate `key` from the flag system: a flag is turned on by entering its ID. Verify: `cargo build` compiles, and `list_feature_flags` returns the flag.
- [x] 1.2 Add `feature_flag: Option<String>` to `TraitDef` and `MiniMe` in `src-tauri/src/library.rs`, with `#[serde(default, skip_serializing_if = "Option::is_none")]` so existing `builtin.json` and `library.json` files are untouched. Verify: `cargo build` compiles and `cargo test` passes.
- [x] 1.3 Set `feature_flag: "experimental-traits"` in `src-tauri/library/builtin.json` on Exploratory Data Analysis, Diagnostic Analytics and the eight exclusive Traits (*Describe Variables*, *Find Correlations*, *Detect Outliers*, *Find Clusters*, *Compare Groups*, *Find Drivers*, *Check Confounders*, *Analyze Trends*), and on nothing else. Verify: `cargo test` — `the_builtin_library_has_no_problems` passes, which proves every ID names a flag the release carries.

## 2. The visibility filter

- [x] 2.1 Add one visibility rule to `src-tauri/src/library.rs` (a definition is visible while its `feature_flag` is absent or active) and apply it in `Library::summaries()` and `Library::trait_summaries()`, which take the active flag IDs as a `&HashSet<String>` parameter; a Mini-Me is visible only while it and every Trait its Workflow references are visible. Verify: `cargo build` compiles.
- [x] 2.2 Make `RouteMiniMe::all` in `src-tauri/src/sidecar/link.rs` take the active flag IDs and apply the same rule, so Jev's options, the hand-off list and a run's Mini-Me list all drop hidden entries. Verify: `cargo build` compiles.
- [x] 2.3 Add to `Library::problems()` a check that every `feature_flag` names a flag in `FEATURES`, naming the offending entry. Verify: `cargo test` passes with the check in place and `builtin.json` correct.

## 3. Wiring and refresh

- [x] 3.1 Pass the active flag IDs (from `settings.active_features(is_canary)`, as `ipc.rs`'s `active_feature_ids` already computes) into `list_mini_mes`, `list_library` and the two `RouteMiniMe::all` call sites. Verify: `cargo build` compiles.
- [x] 3.2 Make turning a flag on in Settings → Developer update the `@` list and the Library view at once, using the UI's existing list-refresh path. Verify: in the app, enter `experimental-traits` in the Feature flags section and the `@` list gains Exploratory Data Analysis and Diagnostic Analytics without a restart.

## 4. Integration check in the app

- [x] 4.1 With the flag off: the `@` list, the Library view and routing show no Exploratory Data Analysis, no Diagnostic Analytics and none of the eight exclusive Traits, while Plotter and Profiler are unaffected. Verify: in the app, type `@`, open the Library view, and send a table message without a mention.
- [x] 4.2 With the flag on: both Mini-Mes and the eight Traits appear in the `@` list and the Library view, and a mention of each runs its Workflow. Verify: in the app, turn the flag on, `@`-mention Exploratory Data Analysis and Diagnostic Analytics on a table, and also send one message without a mention that routing should take to one of them.
- [x] 4.3 A user-made Mini-Me whose Workflow runs *Find Correlations* is hidden from the `@` list and routing while the flag is off, and returns when it is on. Verify: in the app, create such a Mini-Me, toggle the flag off and on, and watch the `@` list.
- [x] 4.4 In Mini-Me Canary the flag starts on, so both Mini-Mes are visible from first launch. Verify: in the Canary build, the `@` list offers them before any ID is entered.

## 5. Documentation

- [x] 5.1 Note in `docs/feature-flags.md` that a flag can gate library entries: a built-in Mini-Me or Trait definition names the flag's ID and is hidden while it is off. Verify: the doc reads correctly next to the existing "Adding a flag" section.
- [x] 5.2 Add the change's line to `CHANGELOG.md` under "New" in plain language. Verify: the line reads as user-facing news.

## Workflow follow-up

- Archive the change (`/openspec-archive-change`), syncing the delta specs into `openspec/specs/`.
- Open the pull request into `dev` (branch `feat/feature-flag-library-entries`), after the user has reviewed.
