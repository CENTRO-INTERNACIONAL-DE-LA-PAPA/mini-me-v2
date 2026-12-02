## MODIFIED Requirements

### Requirement: Predefined Mini-Mes
Mini-Me SHALL ship with nineteen Mini-Mes:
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
- **Plotter:** "Draws charts of a data table"; one Step running *Plot*.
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
- **Coder:** "Writes and runs Python on your files to answer a request"; one Step running
  *Run Python*, a Trait whose adapter is `code`. It exists to try the code sandbox.

Exploratory Data Analysis and Diagnostic Analytics are gated behind the experimental-traits
feature flag, and so are the eight Traits only they use: *Describe Variables*, *Find
Correlations*, *Detect Outliers*, *Find Clusters*, *Compare Groups*, *Find Drivers*, *Check
Confounders* and *Analyze Trends*. *Plot* and *Profile Data* are not gated, because the
stable Plotter and Profiler share them. Coder and *Run Python* are gated behind the
code-sandbox feature flag.

Their colours follow DESIGN.md's Mini-Me colour family, and no two share a colour.

#### Scenario: Mini-Mes available
- **WHEN** the user types `@` in the composer
- **THEN** Scribe, Assistant, Researcher, Theorist, Explorer, Skeptic, Planner, Inquirer,
  Experimenter, Profiler, Validator, Curator, Linker, Plotter, CIP's Archivist and
  Investigator are offered, with Exploratory Data Analysis and Diagnostic Analytics only
  while the experimental-traits flag is on, and Coder only while the code-sandbox flag is on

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

### Requirement: Predefined Mini-Mes have groups
The predefined Mini-Mes SHALL have these groups: Thinking for Assistant, Scribe, Explorer,
Skeptic, Planner, Inquirer, Experimenter and Investigator; Literature for Researcher and
Theorist; Data for Profiler, Validator, Curator, Linker, Plotter, CIP's Archivist, Exploratory Data
Analysis, Diagnostic Analytics and Coder.

#### Scenario: Data Mini-Mes
- **WHEN** the user types "@" alone
- **THEN** Profiler, Validator, Curator, Linker, Plotter and CIP's Archivist are listed
  under Data, with Exploratory Data Analysis and Diagnostic Analytics only while the
  experimental-traits flag is on, and Coder only while the code-sandbox flag is on
