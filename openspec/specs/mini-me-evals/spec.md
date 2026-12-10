# mini-me-evals Specification

## Purpose

Lets a developer measure how well Mini-Mes answer, against real AI models, by sending the same
cases to several variants of a Mini-Me and grading every answer the same way, without changing
the app or its test suites.

## Requirements

### Requirement: Evaluations run only by hand
An evaluation SHALL run only when a developer starts it with its documented command. It SHALL NOT
run in CI, in `cargo test`, in `npm.cmd test` or in `uv run pytest`, and nothing in the app SHALL
start it or depend on it.

#### Scenario: Default test commands skip it
- **WHEN** a developer runs `cd sidecar && uv run pytest`
- **THEN** no evaluation case runs and no AI model is called

#### Scenario: CI skips it
- **WHEN** CI runs the tests on a pull request into `dev`
- **THEN** no evaluation case runs

### Requirement: The cost is stated before a run starts
Before calling any AI model, an evaluation SHALL state how many cases and variants it will run and
how many answers it will grade, and that each one is billed to the developer's Anthropic key.

#### Scenario: Count shown first
- **WHEN** a developer starts an evaluation of 2 Mini-Mes with 6 cases each and 4 variants
- **THEN** it states 48 runs and 48 graded answers before the first model call

### Requirement: A run drives the sidecar without the Rust core
An evaluation SHALL run each case through the sidecar's own Workflow and Trait code, with a
stand-in for the Rust core answering the sidecar's requests on the link: `secret.get`,
`asset.read`, `asset.write`, `component.add`, `component.read`, `conversation.history`,
`conversation.results`, `features.active` and `code.run`. A request it does not support SHALL be
answered with an error, and the case recorded as failed with that request's method.

#### Scenario: A data Trait reads its table
- **WHEN** a case references `#field-trial.csv` and the *Describe Variables* Step asks for the
  table with `asset.read`
- **THEN** the stand-in answers with the bytes of the case's copy of `field-trial.csv`

#### Scenario: Unsupported request
- **WHEN** a Step sends `dataverse.search`
- **THEN** the stand-in answers with an error, and the report marks the case failed, naming
  `dataverse.search`

### Requirement: The protocol version matches the sidecar's
The stand-in SHALL accept only the sidecar's current link protocol version, as the core does, so
an evaluation never runs against a sidecar it does not speak to.

#### Scenario: Version changed
- **WHEN** the sidecar's protocol version is 24 and the stand-in speaks 23
- **THEN** the evaluation stops before the first case and names both versions

### Requirement: Files stay inside the evaluation's run folder
The stand-in SHALL serve only the files a case declares, from a fresh copy in that case's run
folder, and SHALL save every file a Step writes inside that folder. It SHALL never read or write a
Project in the Mini-Me Data folder.

#### Scenario: Unknown file
- **WHEN** a Step asks for an asset ID the case did not declare
- **THEN** the stand-in answers `asset_not_found` and reads nothing

#### Scenario: Saved file
- **WHEN** *Find Clusters* saves `field-trial-clusters.csv`
- **THEN** the file is written in the case's run folder and listed in the report

### Requirement: Code runs use the app's runner and guard
A `code.run` request SHALL run the code with the app's own runner script, guard and limits, in
its own folder inside the case's run folder, with an emptied environment that holds no API key.
Code runs are approved without asking, since the developer started the evaluation.

#### Scenario: Code reads its input
- **WHEN** a code Step runs Python on `field-trial.csv`
- **THEN** the code sees a copy of the file in its run folder, and its printed output, error and
  saved files come back as the `code.run` result

#### Scenario: Key not exposed
- **WHEN** code reads its environment variables
- **THEN** none of them holds the Anthropic key

### Requirement: Secrets come from the environment and are never saved
The stand-in SHALL answer `secret.get` for `anthropic` from the developer's `ANTHROPIC_API_KEY`
environment variable. No key SHALL appear in a report, a saved reply, a log or a case's run
folder.

#### Scenario: Key missing
- **WHEN** `ANTHROPIC_API_KEY` is not set
- **THEN** the evaluation stops before the first case and says which variable to set

### Requirement: Four variants answer the same cases
An evaluation of the Exploratory Data Analysis and Diagnostic Analytics Mini-Mes SHALL run every
case against four variants: the built-in Mini-Mes as defined in `builtin.json`; a code variant
whose data analyses are written and run as Python; the code variant with two methodologist
personas added; and that variant with identity, soul, user and memory texts added.

#### Scenario: Same message, four answers
- **WHEN** a case sends "@Diagnostic Analytics #field-trial.csv does yield_t_ha differ between
  sites?"
- **THEN** the report holds four answers to that message, one per variant, graded with the same
  checks and rubric

### Requirement: The fixed variant follows the built-in library
The fixed variant SHALL read the two Mini-Mes and their Traits from `builtin.json` at the time of
the run, so a change to the built-in library is what the evaluation measures.

#### Scenario: Instructions edited
- **WHEN** a developer edits *Find Drivers*' instructions in `builtin.json` and runs the
  evaluation
- **THEN** the fixed variant's *Find Drivers* Step uses the edited instructions

### Requirement: Evaluation variants stay out of the app
The code, persona and file variants SHALL exist only in the evaluation's own files. Running an
evaluation SHALL NOT change `builtin.json`, the user's library, the Mini-Me Data folder or the
app's settings.

#### Scenario: Library unchanged
- **WHEN** an evaluation finishes
- **THEN** `builtin.json` and the user's `library.json` are unchanged, and the app lists no new
  Mini-Me or Trait

### Requirement: Persona texts are credited
The persona variants SHALL use agency-agents' Statistician and Data Visualization Engineer
texts, kept with their source, version and MIT license notice in the evaluation's files.

#### Scenario: Source recorded
- **WHEN** a developer opens the persona texts
- **THEN** each names the repository and commit it came from and carries the license notice

### Requirement: The file variant's texts are fixed
The file variant SHALL add the same identity, soul, user and memory texts to every case. They
SHALL describe a made-up researcher and contain no real person's data, and no case SHALL change
them.

#### Scenario: Memory not carried over
- **WHEN** two cases run one after the other against the file variant
- **THEN** the second sees the same memory text as the first, with nothing added from the first
  case

### Requirement: Cases cover each Workflow branch and kind of input
Each Mini-Me SHALL have cases for a typical request, an ambiguous request, messy data and a
request outside the Mini-Me's job, plus one case for each condition branch and approval its
built-in Workflow has. Cases SHALL use small tables with known contents and no real person's
data.

#### Scenario: Diagnostic branches
- **WHEN** a developer lists the Diagnostic Analytics cases
- **THEN** there is at least one case for each of the "groups", "drivers" and "trend" branches,
  one that is clear enough to run without asking, and one that is not

### Requirement: Approvals are answered by the case
When a run pauses at a Workflow approval, the evaluation SHALL resume it with the answer the case
declares for that approval, and record the questions the Mini-Me asked. A case that pauses
without a declared answer SHALL be recorded as stopped at that approval.

#### Scenario: Questions answered
- **WHEN** Diagnostic Analytics asks which column is the outcome, and the case declares
  "yield_t_ha, compared between sites"
- **THEN** the run resumes with that text, and the report shows the questions and the answer

### Requirement: Exact checks run without a model
Where a case knows the right result, the evaluation SHALL check it without a model: numbers the
table implies (within a stated tolerance), the kind of component shown, a file saved, and a
sentence saying an association is not a cause when a Diagnostic answer reports one.

#### Scenario: Wrong number
- **WHEN** an answer reports the mean `yield_t_ha` of La Molina outside the case's tolerance
- **THEN** the exact check fails and the report shows the expected and the reported value

### Requirement: A model grades the rest with a reason
Every answer SHALL also be scored by an Anthropic model against the case's rubric, the same for
all four variants, and the report SHALL keep the score and the grader's stated reason.

#### Scenario: Rubric score kept
- **WHEN** the grader scores an answer
- **THEN** the report shows the score, the rubric and the reason next to the answer

### Requirement: A report compares the variants
Each evaluation SHALL write a local report with, per case and variant: the reply text, each
Step's output, the components, saved files and code runs, the exact checks, the grade, any error,
and the time and tokens used where available. It SHALL show the variants side by side, and two
reports SHALL be comparable.

#### Scenario: Run failed
- **WHEN** a variant's run ends with `run.error`
- **THEN** that case is marked failed for that variant with the error, and the other variants and
  cases still run

#### Scenario: Nothing leaves the machine
- **WHEN** an evaluation finishes
- **THEN** the report exists only on the developer's computer, and no result was uploaded to a
  sharing service

### Requirement: Each run is recorded in full
Each evaluation run SHALL keep, in its run folder, the `run.start` frame it sent, every frame the
sidecar sent back in the order it arrived (including each `core.request` with its full
parameters), the stand-in's answer to each request, the frame that resumed it after an
approval, and the case's message with its references. Nothing kept SHALL hold a secret: the API
key is never in a frame, and the answer to `secret.get` is recorded without its value. The recording stays inside the run's folder under the
evaluation's `results/`.

#### Scenario: Chart data kept
- **WHEN** a Step shows a chart during an evaluation run
- **THEN** the run folder holds that `component.add` request with its kind, version, preview,
  text and source file

#### Scenario: Key not recorded
- **WHEN** a run's recording is searched for the value of `ANTHROPIC_API_KEY`
- **THEN** it is not found

### Requirement: An evaluation loads into Mini-Me Canary as a new Project
A developer SHALL be able to load a finished evaluation, from its promptfoo output file, into
Mini-Me Canary with one documented command. The command SHALL create one new Project in Mini-Me
Canary's data folder ("Mini-Me Data (Canary)"), named "Eval · <output file name> · <date>". In it,
each answer becomes one Conversation titled "<case> · <variant> · <score>" (the score with two
decimals, or "no score" when the grader gave none). The Conversation holds the case's message
from the user and the Mini-Me's reply, as the app would have stored them had the run happened in
it: streamed text, Workflow Steps with their outputs, Interactive Components, attached files,
approval questions with the case's answer, code runs with their code and output, and how the
reply ended (done, failed with its error, or stopped at an unanswered approval).

The command calls no AI model and needs no key. Mini-Me Canary shows the new Project in its list
the next time it lists Projects.

#### Scenario: One Conversation per answer
- **WHEN** a developer loads an evaluation of 4 cases against 4 variants
- **THEN** Mini-Me Canary has a new Project with 16 Conversations, each titled with its case,
  variant and score

#### Scenario: Seen as in the app
- **WHEN** the developer opens the Conversation of a case whose reply showed a chart
- **THEN** the chart is drawn as the app draws charts, under the Step that showed it

#### Scenario: Failed run
- **WHEN** a variant's run ended with `run.error`
- **THEN** its Conversation shows the reply as failed with the error's message

### Requirement: Loading never touches existing data
Loading SHALL only create a new Project folder in Mini-Me Canary's data folder and write inside
it. It SHALL NOT open, change or delete an existing Project, and SHALL refuse to run when the
target data folder is not Mini-Me Canary's (in particular, the release app's "Mini-Me Data"
folder). Files it copies into the new Project come only from the evaluation's run folders and the
repository's fixtures; every file lands inside the new Project's folder, under the same
confinement checks as any Asset.

#### Scenario: Release data folder refused
- **WHEN** the command is pointed at the "Mini-Me Data" folder
- **THEN** it stops with a message saying it loads only into Mini-Me Canary, and nothing is
  written

#### Scenario: Existing Projects untouched
- **WHEN** an evaluation is loaded while Mini-Me Canary's data folder already holds Projects
- **THEN** those Projects' folders are unchanged and one new Project folder exists

### Requirement: Loaded files keep their references
The case's input tables SHALL become uploaded Assets and the files a run saved SHALL become
generated Assets of the new Project. Every reference the run made to a file (the user message's
attachments and `#name` references, a reply's attachments, an Interactive Component's source
file, a code run's inputs and saved files) SHALL point to the matching new Asset.

#### Scenario: Table opened from its component
- **WHEN** the developer opens the file behind a table a Step showed
- **THEN** it is the file that Step saved during the evaluation
