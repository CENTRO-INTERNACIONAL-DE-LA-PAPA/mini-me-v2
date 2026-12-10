# Design

## Context

See `proposal.md` for why. Issue #209 asks for the **Predictive Analytics** Mini-Me with the
*Model* and *Predict* Traits running model-written Python under user approval.

All required runtime machinery already exists on `dev`:

- **Rust core** owns the built-in library (`src-tauri/library/builtin.json`), library
  validation (`src-tauri/src/library.rs`), feature-flag filtering (`experimental-traits`), the
  `code.run` approval and execution contract (`src-tauri/src/sidecar/runs/code.rs`,
  `src-tauri/src/code_runs/`), and Project-folder confinement (`sandboxes/<run-id>/`,
  `available_inputs` over `[place.answers, place.reply]`, and `attach_generated` for outputs).
- **Python sidecar** owns the `code` adapter (`sidecar/src/mini_me_sidecar/adapters/code.py`)
  and the Workflow graph runner (`sidecar/src/mini_me_sidecar/workflow/`), including model
  conditions, model-written approval questions (`questions_by: "model"`), and `show_results`
  summaries. It already ships `pandas`, `numpy`, `scipy`, `scikit-learn`, `statsmodels`, and
  `openpyxl`.
- **React UI** owns rendering `code-run` approval cards (`Run` / `Don't run`), `code-output`
  cards, `WorkflowProgress`, Trait icons (`sigma` and `trending-up` are already in
  `src/lib/traitIcons.ts`), and avatar parts (`src/assets/avatar/`).

No new dependencies are introduced; everything works on Windows, macOS and Linux without
system-level prerequisites. All Trait execution remains behind the existing `code` adapter.

## Goals / Non-Goals

**Goals:**
- Replace the *Model* and *Predict* placeholder Traits in `builtin.json` while preserving their
  UUIDs so any reference to them keeps working.
- Bring the core methodological standards of Mini-Me v1's `predictive_analytics` guidelines
  (problem typing, baseline-first comparison, leakage-safe validation, uncertainty intervals,
  clear caveats) to v2 using only packages already bundled with the sidecar.
- Ensure every model-written script runs through the core's `code.run` contract and only after
  the user's approval (respecting the approval setting).
- Keep the model artifact format flexible across both `scikit-learn` pipelines and
  `statsmodels` models without adding bundle weight.

**Non-Goals:**
- Extending the `code` adapter with `describe()`, `show_table`, or automatic fallback lookup
  of unreferenced `.joblib` Assets.
- Supporting packages not shipped with the sidecar (TabPFN, PyMC, PyTorch Geometric, Parquet
  or Delta Lake).
- Adding a separate *Plan Model* prompt Trait.

## Decisions

### Settled with the user

1. **Reuse `adapter: "code"` without changes (1B).** Both *Model* and *Predict* use the
   existing `code` adapter as-is, keeping it format-agnostic across tabular and non-tabular
   workloads.
2. **Two Traits replacing the existing placeholders (2A).** *Model*
   (`5f0c8a2e-6d1b-4b7e-9a43-2c8e1f0d7a15`) and *Predict*
   (`5f0c8a2e-6d1b-4b7e-9a43-2c8e1f0d7a16`) are built in place; no third *Plan Model* Trait is
   added.
3. **Workflow shape matching Diagnostic Analytics, plus `both` and `Plot` (3A + extra).**
   Three conditions in order:
   - `clear` (`[]`) vs `unclear` (`approval` with `answer: "text"`, `questions_by: "model"`).
   - `task`: `model` (*Model*), `predict` (*Predict*), or `both` (*Model* then *Predict*).
   - `extra-chart`: `chart` (*Plot*) or `no chart` (`[]`).
   Every Trait Step (*Model*, *Predict*, *Plot*) sets `"show_results": true` so `code-run`,
   `code-output` and `chart` components remain visible in the reply after the Workflow ends.
4. **Model artifact convention: `joblib` bundle + `model_metadata.json` + script (4A).**
   *Model* saves:
   - `output/model.joblib`: dictionary containing the fitted model/pipeline (`"model"`),
     metadata (`"metadata"`), and interval calibration data (`"intervals"`, e.g. split-conformal
     validation residual quantiles, quantile models, or statsmodels prediction metadata).
   - `output/model_metadata.json`: human- and model-readable manifest (task type, target
     column, expected feature columns and dtypes, validation scheme, primary metrics, interval
     method and assumptions, library versions).
   - `output/metrics.csv`: candidate comparison table.
   - `output/train_model.py`: clean, reproducible training script.
   *Predict* reads the `.joblib` bundle (and `model_metadata.json` when available), validates
   columns, computes predictions with intervals, and saves `output/predictions.csv` (and
   `output/predict.py`).
5. **Explicit `#` references or same-reply outputs for *Predict* (5A).** *Predict* receives
   the saved model either via `#` reference in the user's message or from the earlier *Model*
   Step in the same reply (both already allowed by `available_inputs` and listed by
   `conversation.results` in Rust).
6. **Gated behind `experimental-traits`.** **Predictive Analytics**, *Model* and *Predict* all
   carry `"feature_flag": "experimental-traits"`, matching Exploratory Data Analysis and
   Diagnostic Analytics.
7. **Look of *Predictive Analytics*:** Warm orange/tangerine colour family (`tint: "#FFE7D4"`,
   `solid: "#E07524"`, `ink: "#8C3F08"` — contrast 6.23:1 on `tint` and 7.42:1 on white, distinct
   from Assistant's teal) with avatar
   `{ "base": "canchan", "eyes": "amazed", "mouth": "smile", "accessory": "antennae" }`.
8. **Default prediction interval level: 95%.** *Model* and *Predict* default to 95% predictive
   intervals (unless the user requests another level), matching Diagnostic Analytics's 95%
   confidence intervals, while always distinguishing predictive intervals from confidence
   intervals and stating the method and assumptions.
9. **Workflow condition and approval wording:**
   - `clear` / `unclear` question: `"Do the user's message and the earlier outputs say clearly enough whether to train a model or predict with a saved one, which target or model to use, and any grouping or time structure needed to avoid leakage?"`
   - `unclear` approval prompt: `"Ask only about what is unclear: whether the user wants to train a model, predict with a saved one, or both; which column is the target; whether rows are grouped (e.g. by site, farmer or trial) or ordered in time (and the forecast horizon); and any preference between accuracy, interpretability or prediction intervals."`
   - `task` (`model` / `predict` / `both`) question: `"Does the user want to train and evaluate a predictive model, apply an existing saved model to new data, or train a model and immediately predict on new data?"`

### Implementation details

10. **Mini-Me ID:** `5f0c8a2e-6d1b-4b7e-9a43-2c8e1f0d7b21` (next sequential built-in Mini-Me ID
    after Coder's `...7b20`).
11. **Built-in library test update:** `src-tauri/src/library.rs`'s `broken_workflows_are_reported`
    test currently checks that referencing the placeholder Trait `"Model"` is reported as a
    problem. Once *Model* uses `code`, that test will target `"Collect Data"` instead.
12. **Anthropic output token limit (`ANTHROPIC_MAX_TOKENS = 16384`).** Testing *Model* in-app
    with `claude-haiku-5-5` showed Anthropic counting internal reasoning tokens against
    `max_tokens`, exhausting the previous `4096` cap before emitting `run_python` code.
    Raising `ANTHROPIC_MAX_TOKENS` to `16384` in `sidecar/src/mini_me_sidecar/adapters/providers.py`
    leaves room for reasoning, code tool calls and summaries.
13. **Script saving without duplicating code.** Because `on_device.rs` writes the executed
    script to `run.py` in the run folder, *Model* and *Predict* save `output/train_model.py`
    and `output/predict.py` via `if Path('run.py').exists(): shutil.copyfile('run.py', ...)`,
    avoiding embedding a second copy of the script in a string literal. Both Traits also
    autodetect CSV/TSV delimiters (`sep=None, engine='python'`), keep printed output compact,
    and note that no plotting library (`matplotlib`) is installed so charts stay with *Plot*.

## Risks / Trade-offs

- **[Three runs per Step without pre-injected schema]** Because `code` does not pre-describe
  CSV columns, *Model* or *Predict* may use run 1 to inspect the table/metadata and run 2 to
  train or score, leaving 1 run for error recovery. → Instructions explicitly guide the model
  to inspect cleanly in run 1 (or inspect + train in a single defensive script when the schema
  is already clear from earlier Steps or the user's message) and keep code self-contained and
  fast (`n_jobs=1`, modest candidate sets).
- **[`Plot` in `extra-chart` reads the message's referenced table]** `Plot` reads table files
  tagged with `#` in the user's message before falling back to newer tables, and the sidecar
  does not ship `matplotlib`. Asking for a chart of the input dataset works directly via
  `Plot`; asking for a chart of newly generated `predictions.csv` in the same turn would need
  a follow-up `@Plotter #predictions.csv` (or a future enhancement). → Accepted for now;
  documented here so it is not surprising during testing.
- **[`joblib` deserialization & version coupling]** `joblib` uses pickle underneath and
  depends on `scikit-learn`/`statsmodels` versions. → Local-first app with user approval before
  every run and `model_metadata.json` recording library versions; if a version mismatch occurs
  later, `train_model.py` allows refitting cleanly.
- **[No TabPFN or PyMC in the sidecar]** Users asking specifically for Bayesian MCMC or
  TabPFN cannot run them in the bundled Python. → *Model*'s instructions tell it to state
  plainly that only shipped packages are available, offer a supported uncertainty-aware
  alternative (conformal/quantile/bootstrap/GLM intervals), and optionally save a reproducible
  external script if requested.
- **[`code-run` approval in a multi-Step Workflow]** While a `code` Step waits for `Run` /
  `Don't run`, `WorkflowProgress.tsx` already surfaces `isAskingCodeRun` directly below the
  progress card, and `show_results: true` keeps the components visible after the reply ends.
  → Verified directly in the in-app check task.

## Open Questions

None; all choices above are settled with the user.
