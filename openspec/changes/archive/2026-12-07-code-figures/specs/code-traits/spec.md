## MODIFIED Requirements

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

## RENAMED Requirements

- FROM: `### Requirement: Input files come from the reply's material`
- TO: `### Requirement: Input files come from the Conversation`
