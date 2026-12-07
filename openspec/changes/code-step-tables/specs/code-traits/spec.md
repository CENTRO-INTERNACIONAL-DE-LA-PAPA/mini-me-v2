## MODIFIED Requirements

### Requirement: Code adapter
A Trait whose adapter is `code` SHALL have the AI model chosen in Settings write Python for the
Trait's task, from the Trait's instructions, the message, the files and components the message
references and the outputs of earlier Steps. The adapter SHALL offer its model two Tools and no
other: run Python, with the code and its input files, which no other adapter offers; and show a
table, the same Tool prompt-based Traits are offered. The adapter SHALL tell the model to show
the tables worth seeing that its runs saved with show a table, by the saved file's ID. The
model's answer SHALL be the Step's output.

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
