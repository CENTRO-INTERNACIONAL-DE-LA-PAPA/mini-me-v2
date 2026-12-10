# reply-logic Specification

## Purpose

Defines plain-language reply logic: how Mini-Mes record the actions they took and the
assumptions they made while producing a reply or a `table` or `chart` Interactive Component,
how those entries persist in the shared event protocol, how the UI presents `"Show logic"` /
`"Hide logic"`, and how clicking `"Change"` on an assumption drafts a follow-up message.

## Requirements

### Requirement: Logic entry model
Each logic entry recorded for a reply SHALL hold `kind` (`"action"` or `"assumption"`),
`text` (non-empty plain language, at most 2,000 characters, naming the file, table, source or
action and what it found), optional `correction` (editable draft for `"assumption"` entries),
`component_ids` (UUIDs of components of the same reply, or `[]`), and optional `step_index`
(0-based position among the reply's started Steps, resolved by the core).

#### Scenario: Data Trait action linked to multiple components
- **WHEN** *Compare Groups* reads `field_trial.csv` and adds one `table` component and two
  `chart` components
- **THEN** the read entry carries all three component IDs in `component_ids`, appearing once
  in the reply's logic and inside each component's logic

#### Scenario: Assumption with a correction draft
- **WHEN** *Join Data* defaults to a `left` join because the user did not name a join type
- **THEN** the entry has `kind` `"assumption"`, plain-language `text`, and an editable
  `correction` draft

### Requirement: Logic event and persistence
A logic entry SHALL be persisted as the immutable event `logic.added`, payload
`{ message_id, entry: { kind, text, correction?, component_ids, step_index? } }`. It SHALL
apply only to a `streaming` reply, keeping event order. Entries SHALL be stored in
`message_logic` inside `project.sqlite` within the Project folder; no file outside the Project
folder SHALL be written or read, and no file path SHALL be sent to the sidecar.

#### Scenario: Persisted and replayed in order
- **WHEN** a reply records three `logic.added` events and the app is restarted
- **THEN** reopening the Conversation returns all three entries in order, matching replay from
  sequence 1

#### Scenario: Ended reply accepts no further logic
- **WHEN** `run.logic` arrives after a reply has completed, failed or been cancelled
- **THEN** the core ignores it and persists no `logic.added` event

### Requirement: Component ID confinement
Before persisting `logic.added`, the Rust core SHALL verify that every UUID in `component_ids`
belongs to `message_id` inside the same Project, and SHALL drop any ID that does not.

#### Scenario: Foreign component ID is dropped
- **WHEN** a `run.logic` frame names a `component_id` belonging to another message or Project
- **THEN** the core drops that ID before persisting `logic.added`, so the entry never links to
  another message's component

### Requirement: Plain-language content and privacy boundary
Logic entries SHALL use short sentence-case wording for scientists. They SHALL NOT contain raw
prompts, raw AI model output, raw Tool call JSON, Python source code, stack traces or secrets.
`secret.get` requests SHALL never be recorded as logic entries.

#### Scenario: Tool call is summarized without raw JSON
- **WHEN** Assistant calls `read_file` on `field_notes.txt`
- **THEN** the logic entry names `field_notes.txt` and its size in plain language with no raw
  JSON, prompt text or file content dump

#### Scenario: Secrets are never recorded
- **WHEN** a Trait requests an API key or Ai2 token via `secret.get`
- **THEN** no `logic.added` event is created for that request

### Requirement: Showing logic under a reply
Inside a reply's Mini-Me card (`MiniMeSurface`), distinct from Developer mode's `[DEBUG] AI`
block outside the card, the UI SHALL show a `"Show logic"` / `"Hide logic"` toggle only when
the reply has at least one logic entry. It SHALL start collapsed by default; expanding it
SHALL show `"How <Mini-Me> got here"` with the reply's numbered action entries and any stated
assumptions.

#### Scenario: Reply with no tools or actions
- **WHEN** Assistant answers "@Assistant what is late blight?" without calling any Tool
- **THEN** no `logic.added` events are recorded and no `"Show logic"` toggle is shown

#### Scenario: Reply with recorded logic starts collapsed
- **WHEN** Curator cleans `field_trial.csv` and completes its reply
- **THEN** the reply shows a collapsed `"Show logic"` toggle inside Curator's card, and
  clicking it switches to `"Hide logic"` and shows `"How Curator got here"` with the actions
  and any assumptions

#### Scenario: Distinct from Developer mode
- **WHEN** Developer mode is off
- **THEN** `"Show logic"` still appears on replies that recorded logic entries, while
  `[DEBUG] AI` stays hidden

### Requirement: Multi-Step Workflow reply logic
In a multi-Step Workflow reply, the reply-level `"Show logic"` view SHALL group entries by
Step run when viewing the whole reply, and SHALL filter to the selected Step run's entries
when a Step is selected in Workflow progress.

#### Scenario: Selecting a Step in a multi-Step reply
- **WHEN** the user selects *Find Correlations* in an Exploratory Data Analysis reply's
  Workflow progress and expands `"Show logic"`
- **THEN** only the logic entries recorded by *Find Correlations* are shown

### Requirement: Changing a stated assumption
Each `"assumption"` entry in `"How <Mini-Me> got here"` SHALL use the reply Mini-Me's `tint`
and `ink` colours, carry the label `"Assumed"`, and offer a `"Change"` action whenever the
view has a composer. Clicking `"Change"` SHALL pre-fill and focus the composer with
`@<Mini-Me>` (when that Mini-Me still exists) and an editable correction draft, keeping any
prior draft on the undo stack. Past entries SHALL NOT be modified.

#### Scenario: Changing a default Excel sheet
- **WHEN** Profiler read sheet `"2024"` of `harvest.xlsx` by default and the user clicks
  `"Change"` on that assumption
- **THEN** the composer is focused and pre-filled with `@Profiler` as Profiler's pill and an
  editable correction draft naming `harvest.xlsx` and `"2024"`, leaving Profiler's earlier
  reply unchanged

#### Scenario: Undoing a pre-fill
- **WHEN** the user had typed an unsent draft, clicks `"Change"` on an assumption, and presses
  Undo
- **THEN** the earlier unsent draft is restored

#### Scenario: Mini-Me removed from the library
- **WHEN** the user clicks `"Change"` on an assumption in a reply from a deleted Mini-Me
- **THEN** the composer is focused and pre-filled with the correction draft as plain text
  without a broken `@` pill
