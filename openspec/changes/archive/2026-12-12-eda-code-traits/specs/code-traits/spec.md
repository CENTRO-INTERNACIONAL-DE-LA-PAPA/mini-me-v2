# Spec Delta

## ADDED Requirements

### Requirement: Analysis code Traits
The Trait library SHALL contain eight analysis Traits with adapter `code`, each keeping its ID:
*Describe Variables*, *Find Correlations*, *Detect Outliers*, *Find Clusters*, *Compare
Groups*, *Find Drivers*, *Check Confounders* and *Analyze Trends*. Each one's instructions SHALL
give its own analysis and ask it to save any table worth keeping as a CSV file in `output/`. Figures are drawn by the code run and shown as images.

#### Scenario: A figure from an analysis Step
- **WHEN** *Describe Variables* runs on `field-trial.csv` and its code draws the distribution of
  `yield_t_ha`
- **THEN** the run saves a PNG file, and the reply shows it as an `image` Interactive Component

#### Scenario: Code runs need approval
- **WHEN** *Find Clusters* writes code and the code approval setting asks before each run
- **THEN** the code runs only after the user approves it

### Requirement: Each analysis code Trait has its own analysis
Each analysis code Trait's instructions SHALL give it one analysis, which its code computes and
its answer reports, as the scenarios below list.

#### Scenario: Describe Variables
- **WHEN** *Describe Variables* describes a table
- **THEN** its code computes count, mean, median, spread and range of the number columns, the distinct and most common values of the text columns, and values that look like typos or missing data

#### Scenario: Find Correlations
- **WHEN** *Find Correlations* looks for correlations
- **THEN** its code computes pairwise Pearson coefficients, or Spearman's when ranks are asked for, and names the strongest pairs

#### Scenario: Detect Outliers
- **WHEN** *Detect Outliers* looks for outliers
- **THEN** its code computes unusual values by the interquartile-range rule, with the rows that hold them

#### Scenario: Find Clusters
- **WHEN** *Find Clusters* groups rows
- **THEN** its code computes k-means on the standardised number columns, with the number of groups chosen by silhouette score, and describes each group

#### Scenario: Compare Groups
- **WHEN** *Compare Groups* compares groups
- **THEN** its code computes each group's size, mean and spread, and a suitable test with its p-value and effect size

#### Scenario: Find Drivers
- **WHEN** *Find Drivers* looks for drivers of an outcome
- **THEN** its code computes a suitable regression with each column's effect, its uncertainty and the share of the outcome explained, and says this is an association, not a cause

#### Scenario: Check Confounders
- **WHEN** *Check Confounders* checks a link for confounders
- **THEN** its code computes the effect the earlier Steps found, with and without each candidate column

#### Scenario: Analyze Trends
- **WHEN** *Analyze Trends* follows a trend
- **THEN** its code computes the outcome by period and its trend, and before against after a date the message names

## MODIFIED Requirements

### Requirement: Model Trait
The Trait library SHALL contain *Model* (keeping its placeholder ID
`5f0c8a2e-6d1b-4b7e-9a43-2c8e1f0d7a15`, icon `sigma`, adapter `code`). Its instructions SHALL guide the AI model to write and run Python
through `run_python` (confined to the run's folder under `sandboxes/<run-id>/` and executed
only after user approval per the code approval setting) that:
- classifies the predictive task from the target column and data structure (binary
  classification, multiclass classification, continuous regression, count regression,
  proportion/rate prediction, or time-series forecasting);
- trains and fairly compares at least one simple baseline and at least one stronger candidate
  using only packages shipped with the sidecar (`scikit-learn`, `statsmodels`, `scipy`,
  `pandas`, `numpy`), keeping `n_jobs=1` and avoiding large hyperparameter searches;
- validates without leakage: all preprocessing, imputation, encoding and resampling fit inside
  training folds only, using grouped splits for repeated entities and time-ordered splits for
  time-dependent data (never random shuffles on time series);
- calibrates uncertainty or probabilities when relevant (defaulting to 95% predictive
  intervals unless the user asks for another level, using split-conformal residual quantiles,
  quantile regression, bootstrap or GLM prediction variance; probability calibration for
  classification);
- saves into `output/`: the selected model bundle as `model.joblib` (containing the fitted
  model or pipeline, metadata and interval calibration data), a human-readable
  `model_metadata.json` (task type, target, feature columns and types, validation scheme,
  metrics, interval method and library versions), `metrics.csv`, and the reproducible
  `train_model.py` script;
- answers with the task type, candidate comparison metrics table, validation design, rationale
  for the chosen model, uncertainty or calibration notes, assumptions and caveats, and the
  recommended next step (or recommends cleaning first when data issues prevent trustworthy
  modeling).

#### Scenario: Training and comparing models
- **WHEN** *Model* runs on a tabular CSV Asset with a continuous target and a grouping column
- **THEN** its code runs only after approval, compares at least a baseline and a stronger
  candidate with grouped cross-validation, saves `model.joblib`, `model_metadata.json`,
  `metrics.csv` and `train_model.py` as Assets on the reply, and reports the comparison and
  caveats

#### Scenario: Unsupported external package requested
- **WHEN** the user asks *Model* to use an uninstalled package such as PyMC or TabPFN
- **THEN** *Model* does not attempt to install packages at run time, explains what shipped
  packages are available, uses a shipped uncertainty-aware alternative (or provides a
  reproducible external script), and never blames the AI model

### Requirement: Predict Trait
The Trait library SHALL contain *Predict* (keeping its placeholder ID
`5f0c8a2e-6d1b-4b7e-9a43-2c8e1f0d7a16`, icon `trending-up`, adapter `code`). Its instructions SHALL guide the AI model to write and run Python
through `run_python` (confined to the run's folder under `sandboxes/<run-id>/` and executed
only after user approval per the code approval setting) that:
- loads a saved model bundle (`.joblib`, plus `model_metadata.json` when present) and a table
  of new rows from Assets referenced in the message or produced by an earlier *Model* Step in
  the same reply;
- checks that required feature columns exist and have compatible types before scoring,
  reporting missing or incompatible columns plainly when they do not;
- computes point predictions and uncertainty intervals (defaulting to 95% predictive intervals
  unless the user asks for another level, for regression, count and time-series models using
  the bundle's interval data, or predicted probabilities and classes for classification),
  stating what kind of interval is reported, its level, how it was obtained and what
  assumptions it relies on;
- saves `output/predictions.csv` (and `output/predict.py`) as Assets on the reply and reports
  a concise summary of the predictions and any caveats (such as missing values or
  out-of-range inputs).

#### Scenario: Applying a saved model to new rows
- **WHEN** *Predict* runs with a referenced `model.joblib` saved by *Model* and a referenced
  table of new rows
- **THEN** its code runs only after approval, validates the columns, computes predictions with
  intervals, saves `predictions.csv` as an Asset on the reply, and states the interval method
  and assumptions

#### Scenario: Missing model or table
- **WHEN** *Predict* is invoked without a referenced saved model or without new rows (and none
  came from an earlier Step)
- **THEN** *Predict* replies as the Mini-Me asking the user to reference the missing file with
  `#` instead of guessing
