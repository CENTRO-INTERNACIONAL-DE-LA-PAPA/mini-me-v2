# Spec Delta

## ADDED Requirements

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
