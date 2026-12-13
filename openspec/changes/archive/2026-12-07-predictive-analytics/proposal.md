# Proposal

## Why

Mini-Me v1 had a Predictive Analytics specialist that answered "what will happen?": it matched
the model family to the target type, trained a simple baseline before stronger candidates,
validated without leakage (using grouped or time-ordered splits when the data required them),
reported uncertainty intervals, and applied saved models to new data. Unlike the Exploratory
Data Analysis and Diagnostic Analytics Traits—which run fixed statistical tools—prediction
requires flexible modeling pipelines and validation designs that fixed tools cannot cover.

With local code runs and the `code` adapter now in place (#96 / PR #257), Mini-Me v2 can bring
**Predictive Analytics** into the built-in library by replacing the placeholder *Model* and
*Predict* Traits with real `code` Traits. This resolves issue #209.

## What Changes

- Replace the two placeholder Traits in `src-tauri/library/builtin.json` while keeping their
  stable IDs and icons:
  - *Model* (`5f0c8a2e-6d1b-4b7e-9a43-2c8e1f0d7a15`, icon `sigma`): switches from `echo` to
    `code`, with instructions covering problem typing (binary/multiclass classification,
    continuous/count/proportion regression, time-series forecasting), baseline-first candidate
    comparison using shipped packages (`scikit-learn`, `statsmodels`, `scipy`, `pandas`,
    `numpy`), leakage-safe validation (including grouped and time-ordered splits), uncertainty
    calibration, and saving `model.joblib`, `model_metadata.json`, `metrics.csv` and
    `train_model.py` in `output/`.
  - *Predict* (`5f0c8a2e-6d1b-4b7e-9a43-2c8e1f0d7a16`, icon `trending-up`): switches from
    `echo` to `code`, with instructions to load a saved model bundle (`model.joblib` and
    `model_metadata.json` when present) referenced with `#` or produced by an earlier *Model*
    Step in the same reply, validate feature columns, compute predictions with uncertainty
    intervals (stating the interval type, method and assumptions), and save `predictions.csv`
    (and `predict.py`) in `output/`.
- Add the predefined **Predictive Analytics** Mini-Me in the Data group, with a Workflow that:
  1. asks clarifying questions through a written-answer approval (`questions_by: "model"`) when
     the request leaves key modeling or prediction details unclear;
  2. branches to *Model*, *Predict*, or *Model* followed by *Predict*;
  3. runs *Plot* when the message asks for a chart that earlier Steps did not draw.
  Its *Model*, *Predict* and *Plot* Steps have `show_results` set so code runs, outputs and
  charts appear under the reply summary.
- Gate **Predictive Analytics**, *Model* and *Predict* behind the `experimental-traits` feature
  flag, matching Exploratory Data Analysis and Diagnostic Analytics.
- Update the library validation unit test in `src-tauri/src/library.rs` that previously used
  *Model* as its sample placeholder Trait to use a remaining placeholder Trait instead.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `mini-mes`: *Model* and *Predict* move from placeholder Traits to `code` Traits;
  **Predictive Analytics** is added to the predefined Mini-Mes and the Data group with its
  Workflow, `show_results` settings, and `experimental-traits` feature flag.
- `code-traits`: behavioural requirements for the built-in *Model* and *Predict* `code` Traits
  (task classification, baseline-first comparison, leakage-safe validation, saved model bundle
  format, and prediction with intervals).

## Out of scope

- Changes to the `code` adapter (`sidecar/src/mini_me_sidecar/adapters/code.py`), `code_runs`
  limits, or the Rust `code.run` contract (including automatic table `describe()`, `show_table`
  on `code`, or automatic fallback lookup of earlier models not tagged with `#`).
- Installing Python packages at run time or adding new sidecar dependencies (such as TabPFN,
  PyMC, `skops`, ONNX, `pyarrow` or `deltalake`).
- Large hyperparameter tuning runs.
- An OS-level sandbox for code runs, or R execution.
- Single-Trait Mini-Mes for *Model* or *Predict*.
- A separate *Plan Model* prompt Trait before *Model*.

## Impact

- **Rust core:** `src-tauri/library/builtin.json` updates *Model* and *Predict* and adds
  **Predictive Analytics**; `src-tauri/src/library.rs` updates one unit test that referenced
  *Model* as a placeholder.
- **Sidecar:** raise `ANTHROPIC_MAX_TOKENS` from `4096` to `16384` in
  `sidecar/src/mini_me_sidecar/adapters/providers.py` so Anthropic models whose reasoning
  tokens count against `max_tokens` have room for reasoning and `run_python` code calls;
  *Model* and *Predict* run through the existing `code` adapter and Workflow engine (`decide`,
  `write_questions`, `show_results`).
- **UI:** no code changes; the `sigma` and `trending-up` Trait icons, `code-run` /
  `code-output` components, approval UI, and avatar parts already exist.
- **No new external service, credential, or extra cost.** A Predictive Analytics reply uses
  only the user's configured LLM provider (up to three condition calls, one optional questions
  call, and the Trait calls).
- **No new protocol events and no new dependencies.**
