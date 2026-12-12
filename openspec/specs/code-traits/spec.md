# code-traits Specification

## Purpose
Defines Traits whose adapter writes and runs Python for their task: how the AI model writes the
code and picks its files, how often it may run, when the user approves a run, and what the user
and the model see of the code and its output.

## Requirements

### Requirement: Code adapter
A Trait whose adapter is `code` SHALL have the AI model chosen in Settings write Python for the
Trait's task, from its instructions, the message, the Conversation and earlier Steps' outputs. The adapter SHALL offer only run Python (no other adapter offers it),
read a file, read a component, show a table, show an image and hand-off. To change an earlier
figure or result, the model SHALL be told to reuse the code of the run that made it. The model's
answer SHALL be the Step's output.

#### Scenario: Answer after a run
- **WHEN** a code Trait is asked "#trial.csv what is the mean yield per variety?"
- **THEN** the model writes code reading `input/trial.csv`, the code runs, and the model's
  answer gives the means from the run's output

#### Scenario: No code needed
- **WHEN** a code Trait is asked a question it can answer without running code
- **THEN** the model answers without a run

#### Scenario: Showing a table a run saved
- **WHEN** a run saves `means_by_variety.csv` and the model shows it with show a table
- **THEN** the reply shows a `table` Interactive Component of `means_by_variety.csv`, below that
  run's code and output

#### Scenario: Showing a figure a run saved
- **WHEN** a run saves `yield_by_site.png` and the model shows it with show an image
- **THEN** the reply shows an `image` Interactive Component of `yield_by_site.png`

#### Scenario: Changing an earlier figure
- **WHEN** the user asks Coder to make the Canchán bar red in the figure an earlier run drew
- **THEN** the model reads that run's code with read a component, changes the colour in it and
  runs it again on the same input file

### Requirement: Input files come from the Conversation
The model SHALL pick a run's input files from the Assets of the Conversation that read a file can
read: those attached or referenced by its messages, those its replies made and the source files
of its components. A run SHALL be refused, with a reason the model sees, when it names any other
Asset.

#### Scenario: A referenced file
- **WHEN** the message references `trial.csv` and the model asks for it as an input
- **THEN** the run gets a copy of `trial.csv`

#### Scenario: A file of an earlier reply
- **WHEN** an earlier reply saved `mean_yield_per_variety.csv` and the model asks for it as an
  input
- **THEN** the run gets a copy of it

#### Scenario: A file the reply cannot read
- **WHEN** the model names an Asset of the Project that no message of the Conversation attaches,
  references or made
- **THEN** the run is refused, and the model is told the file is not a file of this
  Conversation

### Requirement: Up to three runs per Step
After each run the model SHALL see its result and decide to run again or to answer. A Step SHALL
make at most three runs; a later call of the run Python tool SHALL be refused, telling the model
to write its answer from what the runs returned.

#### Scenario: Fixing an error
- **WHEN** a run fails with `KeyError: 'Yield'` and the column is named `yield`
- **THEN** the model writes fixed code and runs it again

#### Scenario: Limit reached
- **WHEN** three runs of a Step have failed
- **THEN** no fourth run is made, and the answer says what went wrong

### Requirement: The model sees a bounded result
The model SHALL get each run's printed text, its error and the ID and name of each file it saved.
Printed text and error longer than 32,000 characters together SHALL be cut to their start and
their end, with a note saying how much was left out.

#### Scenario: Long output
- **WHEN** a run prints 2 MB of text
- **THEN** the model gets its first and last parts and a note that the middle was left out

#### Scenario: Saved files
- **WHEN** a run saves `summary.csv`
- **THEN** the model gets the name `summary.csv` and its file ID

### Requirement: Approval setting
Settings SHALL offer how code runs are approved: "Ask before each run", the default, or "Run
automatically". The choice SHALL persist across
restarts and apply to every code Trait.

#### Scenario: Default
- **WHEN** the user has never changed the setting
- **THEN** every run asks for approval first

#### Scenario: Automatic
- **WHEN** the user chooses "Run automatically"
- **THEN** later runs start without asking, and the reply still shows their code

### Requirement: Approving a run
While the setting is "Ask before each run", each code run SHALL wait for the user's answer, and
the reply SHALL show the code with Run and Don't run. Run runs exactly that code; Don't run tells
the model the user declined. The Step goes on after either answer.

#### Scenario: Run
- **WHEN** the reply shows code waiting for approval and the user chooses Run
- **THEN** the code runs and its output appears below it

#### Scenario: Don't run
- **WHEN** the user chooses Don't run
- **THEN** no code runs, and the answer goes on without that run's result

#### Scenario: Stopped while waiting
- **WHEN** the user stops the reply while a run waits for approval
- **THEN** no code runs, and Run and Don't run are no longer offered

### Requirement: The reply shows the code and its output
Each run SHALL appear in the reply as its code, then, once it has run, what it printed, its
error if it failed, and the files it saved, whether or not it needed approval. A declined run
SHALL show its code marked as not run.

#### Scenario: A run's output
- **WHEN** a run prints a table and saves `yield.png`
- **THEN** the reply shows the code, the printed table and `yield.png` as an attached file

#### Scenario: A failed run
- **WHEN** a run fails
- **THEN** the reply shows its code and the error

### Requirement: Progress while code runs
A code Trait's progress SHALL say "Waiting for you to approve the code" while a run waits for
approval and "Running code" while it runs.

#### Scenario: Running
- **WHEN** a run starts
- **THEN** the reply's progress says "Running code" until it ends

### Requirement: When code cannot be run
When the run's process cannot start or fails outside the code, the run SHALL end with an error the
model sees, and the Step SHALL go on. The reply SHALL say, as the Mini-Me, that it could not run
the code and why, without naming the AI model.

#### Scenario: Python fails to start
- **WHEN** the run's process cannot start
- **THEN** the reply says "I couldn't run the code:" followed by the reason, and the Step ends
  with the model's answer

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
