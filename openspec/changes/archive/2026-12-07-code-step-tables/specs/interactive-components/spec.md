## ADDED Requirements

### Requirement: Code runs fold into one card
A reply SHALL show each group of consecutive `code-run` and `code-output` components as one
card, in the group's place, titled "Show code" with the number of runs. It SHALL start
collapsed unless the group's last run failed, and SHALL expand and collapse from its header to
show each run's code and output, with a line between runs and none under their headers. A `code-run` asking for Run or Don't run
SHALL show outside the card.

#### Scenario: Three runs
- **WHEN** a code Step makes three runs that do not fail, then shows a table
- **THEN** the reply shows one collapsed "Show code · 3 runs" card, then the table

#### Scenario: Expanding
- **WHEN** the user expands the "Show code" card
- **THEN** it shows each run's code and its output, in order, with a line between runs

#### Scenario: The last run failed
- **WHEN** a code Step's last run fails with `KeyError: 'Yield'`
- **THEN** its "Show code" card starts expanded, showing that error

#### Scenario: Waiting for approval
- **WHEN** a run asks for Run or Don't run
- **THEN** its code shows with the buttons, outside the "Show code" card
