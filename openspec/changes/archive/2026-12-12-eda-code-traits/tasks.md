# Tasks

## 1. Library and flags

- [x] 1.1 In `builtin.json`, switch the eight analysis Traits to adapter `code` with their analysis from `sidecar/evals/variants/code.py` plus the CSV line (design decisions 1 and 2), and remove every `feature_flag`. Verify with `cd src-tauri && cargo test`: the built-in library still loads with no library problem.
- [x] 1.2 In `builtin.json`, delete the `extra-chart` Step from Exploratory Data Analysis, Diagnostic Analytics and Predictive Analytics (decision 3). Verify with `cd src-tauri && cargo test`.
- [x] 1.3 In `app/features.rs`, replace `experimental-traits` with `data-personas` and `harness-files` (decision 5), and move any Rust test that relied on a gated built-in entry to a definition made in the test. Verify with `cd src-tauri && cargo test`, also with `--features eval-loader`.

## 2. Sidecar: remove the fixed analyses

- [x] 2.1 Delete the eight fixed adapter modules, their registrations in `adapters/data/__init__.py`, their tests, `chart_templates/estimates.json` and the own-charts template marking (decision 4). Verify with `cd sidecar && uv run pytest`.
- [x] 2.2 Remove the shared helpers in `adapters/data/` that nothing calls any more, found by search. Verify with `cd sidecar && uv run pytest` and a search showing no reference to the deleted modules.

## 3. Evaluation: variants as flag lists

- [x] 3.1 Make each provider entry in `promptfooconfig.yaml` give `flags`, list only `code` with none, have the stand-in answer `features.active` with them, and build the plan with `library.builtin_plan`; delete `variants/`, `Plan.summary_preface` and the summary-prompt override (decision 6). Verify with `cd sidecar && uv run python -c "import sys; sys.path.insert(0, 'evals'); import provider"` (no model is called).
- [x] 3.2 Update `cases/eda.yaml` and `cases/diagnostic.yaml`: drop `plot` from `reaches` and `avoids`, and expect `image` where they expected `chart`. Verify by reading each case against the new Workflows.
- [x] 3.3 Update the evaluation section of `docs/development.md`: variants are flag lists, only `code` is listed, and the fixed variant and its cost are gone. Verify by reading it against the `mini-me-evals` delta.

## 4. In the app

- [x] 4.1 Add a "New" line to `CHANGELOG.md` saying Exploratory Data Analysis, Diagnostic Analytics and Predictive Analytics are available to everyone and analyse data by writing Python, and remove the line about them shipping behind the Experimental Traits flag. Verify by reading it.
- [x] 4.2 Check in the app: "@Exploratory Data Analysis explore #plots.csv" runs *Profile Data*, then code Steps that show their figures as images, with no chart condition; "@Diagnostic Analytics #field-trial.csv does yield_t_ha differ between sites?" runs *Compare Groups* as code; Predictive Analytics has no chart condition; in Mini-Me Canary, Settings → Developer lists "Data personas" and "Harness files", switched off.

## Workflow follow-up

- Archive the change, syncing its deltas into `openspec/specs/`.
- Open the pull request into `dev`.
