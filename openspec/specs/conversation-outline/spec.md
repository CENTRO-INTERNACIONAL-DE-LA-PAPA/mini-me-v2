# conversation-outline Specification

## Purpose
Gives a Conversation an Outline panel of the Mini-Mes, Assets and tables and charts it uses,
so the user can find where each one appears without scrolling through the whole Conversation.

## Requirements

### Requirement: What the Outline lists
A Conversation SHALL offer an Outline panel with three groups, each in order of first
appearance: Mini-Mes (each one @-mentioned in a message or that wrote a reply), Files (each
Asset that is not hidden, attached to a message or referenced with `#`), and Tables and charts
(each `table` or `chart` Interactive Component, by its title, or by its source file's name
when it has no title, or "Table" or "Chart" when it has neither). An entry SHALL appear once,
with how many messages it appears in. Groups with no entries SHALL be left out.

#### Scenario: A Conversation with a cleaned table
- **WHEN** the user attaches `field-trial.csv` and asks @Curator to clean it, and Curator's
  reply shows an untitled preview of `field-trial-cleaned.csv`
- **THEN** the Outline lists Curator under Mini-Mes, `field-trial.csv` and
  `field-trial-cleaned.csv` under Files, and `field-trial-cleaned.csv` under Tables and charts

#### Scenario: Mentioned in several messages
- **WHEN** `field-trial.csv` is attached to one message and referenced with `#` in two later
  ones
- **THEN** it is listed once under Files, appearing in 3 messages

#### Scenario: Chart by its title
- **WHEN** Plotter's reply shows the chart "Yield by variety"
- **THEN** the Outline lists "Yield by variety" under Tables and charts

#### Scenario: Empty Conversation
- **WHEN** the Conversation has no messages
- **THEN** the Outline says nothing has been used yet

### Requirement: The Outline follows the Conversation
The Outline SHALL be derived from the Conversation's messages in the UI, store nothing, and
update as messages and Interactive Components arrive.

#### Scenario: A reply adds a chart
- **WHEN** the Outline is open and Plotter's reply shows a chart
- **THEN** the chart appears under Tables and charts without reopening the panel

### Requirement: Jumping to where an entry appears
Clicking an entry SHALL scroll the Conversation to the first message it appears in. Clicking
the same entry again SHALL scroll to the next such message, and after the last, back to the
first.

#### Scenario: Cycling through a file's messages
- **WHEN** the user clicks `field-trial.csv` three times
- **THEN** the Conversation scrolls to the message that attached it, then to each later
  message that references it

### Requirement: The Outline replaces the To-do panel
A Conversation SHALL offer the Outline, Report and Steps panels, and no To-do panel.

#### Scenario: Side panel buttons
- **WHEN** the user opens a Conversation
- **THEN** it offers Outline and Report, and no To-do

### Requirement: Mini-Me attribution on Outline rows
In the Outline panel, entries under **Files** SHALL lead with the icon of their file's kind and entries under **Tables and charts** with a table or chart icon, the same icons the Files and Overview views use. The icon SHALL be in the `ink` of the Mini-Me that made the entry, and the row's hover tooltip SHALL add that Mini-Me's name in parentheses. For user-uploaded Assets and entries whose Mini-Me is missing, the icon SHALL be neutral. Rows keep the neutral list-row look.

#### Scenario: User file alongside Mini-Me file and table
- **WHEN** the user uploads `plots.csv` and asks @Linker to join it with `yields.csv`, and Linker attaches `plots_joined.csv` and shows the table "plots joined with yields"
- **THEN** in the Outline, `plots.csv` and `yields.csv` show a neutral data-file icon under Files, while `plots_joined.csv` under Files and "plots joined with yields" under Tables and charts show their icon in Linker's `ink` and "(Linker)" in their hover tooltip

#### Scenario: Mini-Me file referenced from another Conversation
- **WHEN** `plots_joined.csv` was created by Linker in an earlier Conversation and the user references `#plots_joined.csv` in a new Conversation
- **THEN** `plots_joined.csv` under Files in the new Conversation's Outline shows its icon in Linker's `ink`

#### Scenario: User file cited by a Mini-Me
- **WHEN** the user uploads `trial_data.csv` and @Profiler mentions `#trial_data.csv` in its reply
- **THEN** `trial_data.csv` under Files in the Outline keeps a neutral icon
