# Spec Delta

## MODIFIED Requirements

### Requirement: Predefined Mini-Mes
Mini-Me SHALL ship with twenty Mini-Mes:
- **Scribe:** "Summarizes your messages and the files you reference"; one Step running
  *Summarize*.
- **Assistant:** "Answers general questions and requests that no other Mini-Me specializes
  in, and can save files and show tables"; one Step running *Assist*, whose instructions
  make it a general research assistant that uses its tools when the request needs them,
  reads referenced files when relevant and says when it does not know. Assistant also
  answers whenever routing has no confident choice.
- **Researcher:** "Finds research papers on a topic with Ai2's Paper Finder"; one Step
  running *Find Papers*.
- **Theorist:** "Builds scientific theories from the literature with Ai2's Theorizer"; one
  Step running *Theorize*.
- **Explorer:** "Suggests a range of directions worth exploring on a topic"; one Step
  running *Scout*.
- **Skeptic:** "Argues against a statement or claim to test how well it holds up"; one
  Step running *Refute*.
- **Planner:** "Plans a project as an architecture or an ordered list of steps"; one Step
  running *Plan*.
- **Inquirer:** "Asks questions that open up a topic further"; one Step running *Wonder*.
- **Experimenter:** "Designs experiments to test a hypothesis"; one Step running
  *Experiment*.
- **Profiler:** "Describes what is in a data table: its columns, types, missing values and
  duplicates"; one Step running *Profile Data*.
- **Validator:** "Checks a data table against rules and reports which checks fail"; one
  Step running *Validate Data*.
- **Curator:** "Cleans a data table and saves the result as a new file"; one Step running
  *Clean Data*.
- **Linker:** "Joins two data tables on their key columns"; one Step running *Join Data*.
- **Plotter:** "Draws interactive charts of a data table, from a set of chart types"; one Step
  running *Plot*.
- **CIP's Archivist:** "Finds datasets in CIP's Dataverse and downloads their files into the
  Project"; one Step running *Search CIP Dataverse*.
- **Investigator:** "Investigates a research question in several steps: explores it, plans,
  tests the plan against criticism and, if you approve, designs an experiment"; the
  the Workflow described by the Investigator requirements below.
- **Exploratory Data Analysis:** "Explores a data table: describes its columns, finds
  correlations and outliers, and groups similar rows when that helps"; the Workflow
  described by the Exploratory Data Analysis requirement below.
- **Diagnostic Analytics:** "Looks into why something happened in a data table: compares
  groups, finds what goes with an outcome and checks for confounders, or follows a trend over
  time"; the Workflow described by the Diagnostic Analytics requirement below.
- **Coder:** "Writes and runs Python on your files to answer a request, from statistics to custom
  figures"; one Step running *Run Python*, a Trait whose adapter is `code`.
- **Predictive Analytics:** "Builds predictive models from a data table with leakage-safe
  validation and uses saved models to predict new rows with uncertainty intervals"; the
  Workflow described by the Predictive Analytics requirement below.

No predefined Mini-Me or built-in Trait is gated behind a feature flag.

Their colours follow DESIGN.md's Mini-Me colour family, and no two share a colour.

#### Scenario: Mini-Mes available
- **WHEN** the user types `@` in the composer
- **THEN** Scribe, Assistant, Researcher, Theorist, Explorer, Skeptic, Planner, Inquirer,
  Experimenter, Profiler, Validator, Curator, Linker, Plotter, CIP's Archivist, Investigator,
  Exploratory Data Analysis, Diagnostic Analytics, Coder and Predictive Analytics are offered

#### Scenario: General question
- **WHEN** the user sends "@Assistant what is late blight?"
- **THEN** Assistant answers with an explanation from the AI model chosen in Settings

#### Scenario: Routed to a new Mini-Me
- **WHEN** the user sends "Design an experiment to test whether early planting reduces late
  blight" without a mention, and routing picks Experimenter
- **THEN** Experimenter answers by running *Experiment*

#### Scenario: Routed to Plotter
- **WHEN** the user sends "#field-trial.csv plot yield over the season" without a mention,
  and routing picks Plotter
- **THEN** Plotter answers by running *Plot*

#### Scenario: Coder draws its own figure
- **WHEN** the user sends "@Coder #field-trial.csv what is the mean yield per variety? Make a plot
  showing it"
- **THEN** Coder answers with the means and its own figure, and the request is not handed to Plotter

### Requirement: Predefined Mini-Mes have groups
The predefined Mini-Mes SHALL have these groups: Thinking for Assistant, Scribe, Explorer,
Skeptic, Planner, Inquirer, Experimenter and Investigator; Literature for Researcher and
Theorist; Data for Profiler, Validator, Curator, Linker, Plotter, CIP's Archivist, Exploratory
Data Analysis, Diagnostic Analytics, Coder and Predictive Analytics.

#### Scenario: Data Mini-Mes
- **WHEN** the user types "@" alone
- **THEN** Profiler, Validator, Curator, Linker, Plotter, CIP's Archivist, Exploratory Data
  Analysis, Diagnostic Analytics, Coder and Predictive Analytics are listed under Data

### Requirement: Exploratory Data Analysis explores a table in Steps
The Exploratory Data Analysis Mini-Me's Workflow SHALL run *Profile Data*, *Describe
Variables*, *Find Correlations* and *Detect Outliers*, in that order, then a condition asking
whether clustering is worthwhile for the table, whose "cluster" branch runs *Find Clusters* and
whose "skip" branch has no Steps. Every Step but *Profile Data* is an analysis code Trait, which
draws the figures the message asks for.

#### Scenario: Exploring a table
- **WHEN** the user sends "@Exploratory Data Analysis explore #field-trial.csv" for a table of
  240 rows with five number columns
- **THEN** the reply's progress card shows *Profile Data*, *Describe Variables*, *Find
  Correlations* and *Detect Outliers* done, the condition answered "cluster", and *Find
  Clusters* done

#### Scenario: Too little to cluster
- **WHEN** the table has one number column
- **THEN** the condition answers "skip", and *Find Clusters* does not run

#### Scenario: Extra chart asked for
- **WHEN** the message is "explore #field-trial.csv and show mean yield by site"
- **THEN** a code Step draws mean yield by site, and the reply shows it as an `image`
  Interactive Component

#### Scenario: Every Step reads the same table
- **WHEN** the message references `field-trial.csv`
- **THEN** every Step of the run reads `field-trial.csv`

### Requirement: Diagnostic Analytics asks, then picks its method
The Diagnostic Analytics Mini-Me's Workflow SHALL run two conditions in order: "clear"
(no Steps) or "unclear" (a written-answer approval whose questions the AI model writes); then
"groups" (*Compare Groups*), "drivers" (*Find Drivers*, then *Check Confounders*) or "trend"
(*Analyze Trends*). Its Steps are analysis code Traits, which draw the figures the message asks
for.

#### Scenario: A clear groups question
- **WHEN** the user sends "@Diagnostic Analytics #field-trial.csv does yield_t_ha differ
  between sites?"
- **THEN** the first condition answers "clear", the second "groups", *Compare Groups* runs, and
  no approval is shown

#### Scenario: An unclear question
- **WHEN** the user sends "@Diagnostic Analytics why is yield low? #field-trial.csv"
- **THEN** the first condition answers "unclear", and the reply waits at an approval with
  questions about the outcome and the possible drivers

#### Scenario: Drivers, then confounders
- **WHEN** the user's answer says "yield_t_ha; check rainfall_mm, with altitude_m as a control"
- **THEN** the second condition answers "drivers", and *Find Drivers* runs, then *Check
  Confounders* with `rainfall_mm` as its focus and `altitude_m` as a control

### Requirement: Predictive Analytics asks, then models or predicts
The Predictive Analytics Mini-Me's Workflow SHALL run two conditions in order: "clear" (no
Steps) or "unclear" (a written-answer approval whose questions the AI model writes); then
"model" (*Model*), "predict" (*Predict*), or "both" (*Model*, then *Predict*). *Model* and
*Predict* draw the figures the message asks for.

#### Scenario: Clear modeling request
- **WHEN** the user sends "@Predictive Analytics predict yield_t_ha on #field-trial.csv using
  grouped validation by site"
- **THEN** the first condition answers "clear", the second "model", *Model* runs, and no
  clarifying approval is shown before *Model*

#### Scenario: Unclear modeling request
- **WHEN** the user sends "@Predictive Analytics forecast my data #field-trial.csv"
- **THEN** the first condition answers "unclear", and the reply waits at a written-answer
  approval with questions about the target, time or grouping structure, and goal

#### Scenario: Prediction with a saved model
- **WHEN** the user sends "@Predictive Analytics apply #model.joblib to #new-plots.csv"
- **THEN** the first condition answers "clear", the second "predict", and *Predict* runs

#### Scenario: Train and predict in one request
- **WHEN** the user sends "@Predictive Analytics train a model for yield_t_ha on #train.csv
  and predict on #test.csv"
- **THEN** the second condition answers "both", *Model* runs first and saves the model bundle,
  and *Predict* runs next using that saved model on `test.csv`

### Requirement: A feature flag can hide a library entry
A built-in Mini-Me or Trait definition MAY name a feature flag by its ID. While that flag is
off, the entry is not in the `@` list, not in the Library view, and not offered to Jev, to
hand-off, or in a run's Mini-Me list. While the flag is on, the entry is listed and offered
as any other entry. A user-made Mini-Me whose Workflow references a Trait hidden by a flag
SHALL itself not be in the `@` list and not be offered to routing while the flag is off, and
SHALL return when the flag is on.

#### Scenario: The experimental Mini-Mes, flag off
- **WHEN** a built-in Mini-Me names a flag that is off and the user types `@`
- **THEN** the list does not offer that Mini-Me

#### Scenario: The experimental Mini-Mes, flag on
- **WHEN** the tester switches that flag on
- **THEN** the Mini-Me is in the `@` list, offered to routing, and in the Library view, without
  a restart

#### Scenario: User-made Mini-Me over a hidden Trait
- **WHEN** the user has saved a Mini-Me whose Workflow runs a built-in Trait that names a flag,
  and that flag is off
- **THEN** the Mini-Me is not in the `@` list and not offered to routing, and turning the flag
  on lists and offers it again
