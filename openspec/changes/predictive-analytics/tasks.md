# Tasks

## 1. Built-in Traits and Mini-Me (Rust core)

- [x] 1.1 Update *Model* (`5f0c8a2e-6d1b-4b7e-9a43-2c8e1f0d7a15`) and *Predict*
  (`5f0c8a2e-6d1b-4b7e-9a43-2c8e1f0d7a16`) in `src-tauri/library/builtin.json`: change
  `adapter` from `"echo"` to `"code"`, update their descriptions, add `"feature_flag":
  "experimental-traits"`, and add their instructions covering task typing, baseline-first
  modeling, leakage-safe validation, `joblib` + `model_metadata.json` + `metrics.csv` +
  `train_model.py` artifacts, and interval-aware prediction (`predictions.csv`). Verify:
  JSON parses cleanly and `cd src-tauri && cargo test library::tests::the_builtin_library_has_no_problems`
  passes.
- [x] 1.2 Add the **Predictive Analytics** Mini-Me (`5f0c8a2e-6d1b-4b7e-9a43-2c8e1f0d7b21`,
  group `"data"`, `"feature_flag": "experimental-traits"`) to `src-tauri/library/builtin.json`
  with its settled colours, avatar, and Workflow (`clear`/`unclear` approval with
  `questions_by: "model"`, `task` condition branching to `model` / `predict` / `both`, and
  `extra-chart` condition branching to `Plot`, with `"show_results": true` on every Trait
  Step). Update `broken_workflows_are_reported` in `src-tauri/src/library.rs` to use `"Collect
  Data"` instead of `"Model"` as its sample placeholder Trait. Verify:
  `cd src-tauri && cargo test` passes.

## 2. Verification in the app

- [ ] 2.1 Verify in the running app (`npm run tauri dev`) with `experimental-traits` off and on:
  - Flag off: **Predictive Analytics**, *Model* and *Predict* are hidden from `@`, the Library
    view, and routing.
  - Flag on: **Predictive Analytics** appears under Data, and *Model* and *Predict* appear in
    the Library with their `sigma` and `trending-up` icons.
  - Ambiguous request (`@Predictive Analytics forecast #field-trial.csv`): triggers the
    written-answer approval with clarifying questions before running code.
  - Clear modeling request (`@Predictive Analytics predict yield_t_ha on #field-trial.csv
    grouped by site`): runs *Model*, asks for code approval (`Run` / `Don't run`), compares a
    baseline and stronger candidate without leakage, saves `model.joblib`,
    `model_metadata.json`, `metrics.csv` and `train_model.py`, and shows code runs and outputs
    under the reply summary.
  - Prediction request (`@Predictive Analytics predict on #new-plots.csv with #model.joblib`):
    runs *Predict* after code approval, saves `predictions.csv` with prediction intervals, and
    states the interval type, level, method and assumptions.
  - Combined request (`model` + `predict` in one turn): runs *Model* then *Predict* using the
    model saved in the first Step.

## Workflow follow-up

- Add a "New" line to `CHANGELOG.md` for the Predictive Analytics Mini-Me.
- Archive the change under `openspec/changes/archive/` and sync delta specs into
  `openspec/specs/mini-mes/spec.md` and `openspec/specs/code-traits/spec.md`.
- Ask the user, then open a PR from `feat/predictive-analytics` into `dev` closing #209.
