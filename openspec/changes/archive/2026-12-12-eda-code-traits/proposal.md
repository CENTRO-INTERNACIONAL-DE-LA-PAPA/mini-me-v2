# Proposal

## Why

The data Mini-Me evaluation (PR #270, issue #269) showed that the analysis Traits do much better
when they write and run Python than when they run one fixed analysis (on clusters, rubric
0.95–1.00 against 0.20–0.30). That result lives only in the evaluation's own copies of the
Mini-Mes. The app still ships the fixed Traits, hidden behind `experimental-traits`, and the
evaluation's variants bypass the feature flags the app already has for trying behaviours.

## What Changes

- *Describe Variables*, *Find Correlations*, *Detect Outliers*, *Find Clusters*, *Compare
  Groups*, *Find Drivers*, *Check Confounders* and *Analyze Trends* become code Traits. Each
  writes and runs Python for its analysis, as Coder does, and draws its own figures.
- **BREAKING**: the fixed versions of those eight Traits are removed, with their adapters and
  the estimates chart template only they used. *Profile Data* and *Plot* stay, because the
  Profiler and Plotter use them.
- Exploratory Data Analysis keeps *Profile Data* as its first Step. Exploratory Data Analysis,
  Diagnostic Analytics and Predictive Analytics lose their final "Another chart?" condition and
  no longer run *Plot*.
- The `experimental-traits` flag is removed. Exploratory Data Analysis, Diagnostic Analytics,
  Predictive Analytics, *Model* and *Predict* are available to everyone.
- The flags `data-personas` and `harness-files` are added with no behaviour yet. They reserve
  the IDs that a later change will give behaviour to.
- The evaluation stops keeping its own variants. A variant is a list of feature flags that the
  evaluation reports as on, run against the app's own built-in Mini-Mes. Only the `code` variant,
  with no flags, is listed until the later change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `code-traits`: adds the eight analysis code Traits; *Model* and *Predict* are no longer gated.
- `data-traits`: removes the fixed analysis Traits, their replies, their logic entries and the
  estimates chart template.
- `mini-mes`: the three data Mini-Mes' Workflows and the gating of predefined Mini-Mes change.
- `feature-flags`: the release carries `data-personas` and `harness-files` instead of
  `experimental-traits`.
- `library-editors`: the flagged-entries scenario no longer names `experimental-traits`.
- `mini-me-evals`: variants become flag lists over the built-in library, and the fixed variant
  goes.

## Impact

- `src-tauri/library/builtin.json`: the eight Traits change adapter and instructions; three
  Workflows lose a Step; no entry is flagged.
- `src-tauri/src/app/features.rs`: the flag list.
- Sidecar: the fixed adapters in `adapters/data/` and their tests are removed.
- `sidecar/evals/`: `variants/` is removed; the provider and stand-in take flag lists; cases
  change from `chart` to `image` components and from the `plot` Step.
- `CHANGELOG.md`: a "New" line, because everyone now sees the data Mini-Mes.
- No new external service, credential or dependency. Each analysis Step now calls the AI model
  to write code, and its code runs need the user's approval under the code approval setting.

Out of scope: any behaviour behind `data-personas` or `harness-files`, moving the persona and
harness texts out of `sidecar/evals/texts/`, and the persona before the Workflow summary.
