# Design

## Context

The built-in library (`src-tauri/library/builtin.json`, owned by the Rust core) defines the data
Mini-Mes and their Traits. The eight fixed analysis Traits run sidecar adapters in
`adapters/data/` (`variables.py`, `correlations.py`, `outliers.py`, `clusters.py`, `groups.py`,
`drivers.py`, `confounders.py`, `trends.py`), which share helpers with *Profile Data*, *Plot* and
the other core data Traits (`describe.py`, `choose.py`, `replies.py`, `catalogue.py`,
`templates.py`, `worker.py`, `tables.py`).

The evaluation in `sidecar/evals/` builds its variants by rewriting the plan read from
`builtin.json` (`variants/`). Its stand-in answers `features.active` with no flags.
`variants/code.py` holds the analysis text that this change moves into the library.

## Goals / Non-Goals

**Goals:**
- One copy of each analysis: in `builtin.json`, read by both the app and the evaluation.
- Removing the fixed analyses leaves *Profile Data*, *Plot*, *Validate Data*, *Clean Data* and
  *Join Data* working as they do today.

**Non-Goals:**
- Any check of `data-personas` or `harness-files` in the sidecar.
- Changes to the code adapter itself.

## Decisions

### 1. The eight Traits keep their IDs, names and icons, and switch to adapter `code`
Only `adapter` and `instructions` change in `builtin.json`. Workflows and any user-made Mini-Me
that run these Traits keep pointing at them. A new set of IDs was rejected: the old Traits are
removed, so nothing else needs the old IDs.

### 2. Instructions: the analysis from the evaluation
Each Trait's instructions are its task from `sidecar/evals/variants/code.py`, followed by "Save any
table worth keeping as a CSV file in output/." Coder's own text is not copied in: the code
adapter's prompt already says to write and run Python, as *Model* and *Predict* rely on. This
differs from the evaluated code variant, which put Coder's text first, and the evaluation now
measures what the app ships.

### 3. Workflows lose their final chart condition
The `extra-chart` Step is deleted from Exploratory Data Analysis, Diagnostic Analytics and
Predictive Analytics. Its `plot` Step goes with it. Nothing else in the three Workflows changes.

### 4. Removing the fixed adapters
The eight adapter modules above, their registrations in `adapters/data/__init__.py`, their tests
in `sidecar/tests/`, and `chart_templates/estimates.json` are deleted. The machinery that marks a
template for the Traits' own charts goes too, since only the estimates template used it. Shared
helpers lose only the parts that nothing else calls, found with a search after the deletion.

### 5. Flags
`FEATURES` drops `experimental-traits` and gains `data-personas` ("Data personas", "Expert
personas lead the data Mini-Mes' analyses.") and `harness-files` ("Harness files", "Identity and
soul texts before every data Trait's instructions."). No
built-in entry names a flag. The gating machinery (`feature_flag` on library entries, its
library check and its filters) stays, unused, for later flags. Rust tests that needed a gated
built-in entry use a definition made in the test instead.

### 6. Evaluation variants are flag lists
Each `promptfooconfig.yaml` provider entry gives `flags: [...]` in place of `variant`. The
provider builds the plan from `builtin.json` alone (`library.builtin_plan`), and the stand-in
answers `features.active` with the entry's flags. `variants/`, `Plan.summary_preface` and the
provider's summary-prompt override are deleted. The texts in `sidecar/evals/texts/` stay for the
later change. Cases drop the `plot` Step from `reaches`/`avoids` and expect `image` where they
expected `chart`.

## Risks / Trade-offs

- [Numbers now come from model-written code rather than tested fixed code] → The code adapter
  shows each run's code and output, and runs need approval under the code approval setting. The
  evaluation measures the result.
- [Each analysis Step can ask for approval, so an Exploratory Data Analysis reply may ask up to
  five times] → This is the code approval setting's existing behaviour; users who trust it choose
  "Run automatically".
- [Figures are static images instead of interactive charts] → Accepted; *Plot* stays for the
  Plotter.

