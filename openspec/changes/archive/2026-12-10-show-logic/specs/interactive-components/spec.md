## ADDED Requirements

### Requirement: Showing a table's or chart's logic
When a Conversation reply has logic entries whose `component_ids` include a `table` or `chart`
component's ID, that component's `ComponentCard` SHALL show a `"Show logic"` / `"Hide logic"`
toggle in its header actions, collapsed by default. Expanding it SHALL reveal `"How <Mini-Me>
got here"` with only that component's numbered entries and stated assumption(s) (each with
`"Change"`). Cards with no linked entries or outside a Conversation SHALL show no toggle.

#### Scenario: Chart card with logic and an assumption
- **WHEN** Plotter draws a bar chart from `harvest.csv` using the default `mean` aggregate and
  dropping 5 rows with missing values
- **THEN** the chart card's header shows a collapsed `"Show logic"` toggle, and clicking it
  switches to `"Hide logic"` and shows `"How Plotter got here"` with only the entries and
  assumptions for that chart, each assumption offering `"Change"`

#### Scenario: Two charts in one reply
- **WHEN** Plotter draws Chart A (with 12 dropped missing rows) and Chart B (with no dropped
  rows) from `field_trial.csv` in one reply
- **THEN** Chart A's `"Show logic"` shows the read of `field_trial.csv` and Chart A's 12
  dropped rows, while Chart B's `"Show logic"` shows the read of `field_trial.csv` without
  Chart A's dropped-row assumption

#### Scenario: Card without linked logic
- **WHEN** a Conversation holds a `table` component with no linked logic entries
- **THEN** the table card shows no `"Show logic"` button and renders as before
