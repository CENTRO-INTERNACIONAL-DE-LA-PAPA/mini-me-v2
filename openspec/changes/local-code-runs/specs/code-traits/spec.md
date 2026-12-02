## Purpose

Defines Traits whose adapter writes and runs Python for their task: how the AI model writes the
code and picks its files, how often it may run, when the user approves a run, and what the user
and the model see of the code and its output.

## ADDED Requirements

### Requirement: Code adapter
A Trait whose adapter is `code` SHALL have the AI model chosen in Settings write Python for the
Trait's task, from the Trait's instructions, the message, the files and components the message
references and the outputs of earlier Steps. The adapter SHALL offer its model one tool, run
Python, with the code and its input files, and no other tool; no other adapter offers it. The
model's answer SHALL be the Step's output.

#### Scenario: Answer after a run
- **WHEN** a code Trait is asked "#trial.csv what is the mean yield per variety?"
- **THEN** the model writes code reading `input/trial.csv`, the code runs, and the model's
  answer gives the means from the run's output

#### Scenario: No code needed
- **WHEN** a code Trait is asked a question it can answer without running code
- **THEN** the model answers without a run

### Requirement: Input files come from the reply's material
The model SHALL pick a run's input files only from the Assets the reply may already read: those
the message references and those earlier Steps of the same run produced. A run SHALL be
refused, with a reason the model sees, when it names any other Asset.

#### Scenario: A referenced file
- **WHEN** the message references `trial.csv` and the model asks for it as an input
- **THEN** the run gets a copy of `trial.csv`

#### Scenario: A file the reply cannot read
- **WHEN** the model names an Asset that the message does not reference and no earlier Step
  produced
- **THEN** the run is refused, and the model is told the file is not available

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
The model SHALL get each run's printed text, its error and the names of the files it saved.
Printed text and error longer than 32,000 characters together SHALL be cut to their start and
their end, with a note saying how much was left out.

#### Scenario: Long output
- **WHEN** a run prints 2 MB of text
- **THEN** the model gets its first and last parts and a note that the middle was left out

### Requirement: Approval setting
Settings SHALL offer how code runs are approved: "Ask before each run", the default, or "Run
automatically", only while the code-runs feature flag is on. The choice SHALL persist across
restarts and apply to every code Trait.

#### Scenario: Default
- **WHEN** the user has never changed the setting
- **THEN** every run asks for approval first

#### Scenario: Automatic
- **WHEN** the user chooses "Run automatically"
- **THEN** later runs start without asking, and the reply still shows their code

### Requirement: Approving a run
While the setting is "Ask before each run", the Mini-Me's run SHALL pause before each code run as
it does at an approval Step, and the reply SHALL show the code with Run and Don't run. The answer
SHALL resume the run in the same Step: Run runs that code; Don't run tells the model the user
declined. Model calls made before the pause SHALL NOT be repeated.

#### Scenario: Run
- **WHEN** the reply shows code waiting for approval and the user chooses Run
- **THEN** the code runs and its output appears below it

#### Scenario: Don't run
- **WHEN** the user chooses Don't run
- **THEN** no code runs, and the answer goes on without that run's result

#### Scenario: Stopped while waiting
- **WHEN** the user stops the reply while a run waits for approval
- **THEN** no code runs, and Run and Don't run are no longer offered

#### Scenario: Only the approved code runs
- **WHEN** the run resumes after Run and the code it sends differs from the code the user
  approved
- **THEN** the core does not run it, and asks for approval of that code instead

#### Scenario: App closed while waiting
- **WHEN** the app closes while a run waits for approval, and reopens
- **THEN** the reply still shows the code with Run and Don't run, and choosing Run resumes the
  reply from that run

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
