## MODIFIED Requirements

### Requirement: Kinds of Interactive Components
Each Interactive Component kind SHALL be hand-coded in the UI, with a kebab-case `kind` name and a
renderer for each of its versions (positive integers). Component previews SHALL come only from a
Trait's adapter, through show-a-table, Plot's show-a-chart, show-an-image, write-a-document or the
provider adapter that owns the kind, or, for the `approval`, `hand-off`, `document`, `code-run` and
`code-output` kinds, from the Rust core, which adds a `document` card for a reply that made
suggestions. Adding a kind SHALL NOT need a change to the event protocol, the link protocol or the
Project database.

#### Scenario: Kinds in this version
- **WHEN** the app starts
- **THEN** the UI renders `paper-sources` version 1, `theories` version 1, `table`
  version 1, `approval` version 1, `chart` version 2, `document` version 1, `hand-off`
  version 1, `dataset-results` version 1, `code-run` version 1, `code-output` version 1 and
  `image` version 1

#### Scenario: Every listed kind is rendered
- **WHEN** the app is built
- **THEN** every kind that a Trait's adapter adds has a renderer for the version it adds

#### Scenario: No Trait adds an approval
- **WHEN** a Trait call sends `component.add` with kind `approval`
- **THEN** the request fails with `component_not_allowed`

#### Scenario: No Trait adds document edits
- **WHEN** a Trait's model wants to change a document
- **THEN** it calls the suggest tool; no component kind holds edits

#### Scenario: No Trait adds a hand-off
- **WHEN** a Trait call sends `component.add` with kind `hand-off`
- **THEN** the request fails with `component_not_allowed`

#### Scenario: No Trait adds a code run or its output
- **WHEN** a Trait call sends `component.add` with kind `code-run` or `code-output`
- **THEN** the request fails with `component_not_allowed`

### Requirement: Featuring a component on the Overview
A chart, table or image component in a reply SHALL have a "Feature on Overview" button. Featuring
it SHALL make it the Project's featured component, replacing any other, and the button SHALL
show it is featured while it is. Clicking it again SHALL remove it from the Overview. Other
kinds SHALL NOT have the button.

#### Scenario: Featuring a chart
- **WHEN** the user clicks "Feature on Overview" on Plotter's chart
- **THEN** that chart becomes the Project's featured output and its button shows it is
  featured

#### Scenario: Featuring another
- **WHEN** a table is featured and the user features a chart in another reply
- **THEN** the chart replaces the table on the Overview, and the table's button no longer
  shows it as featured

#### Scenario: Featuring a figure
- **WHEN** the user clicks "Feature on Overview" on the image card of Coder's box plot
- **THEN** that image becomes the Project's featured output

#### Scenario: Paper sources
- **WHEN** a reply holds a paper sources component
- **THEN** it has no "Feature on Overview" button

### Requirement: Code runs fold into one card
A reply SHALL show all its `code-run` and `code-output` components as one card after its other
components, titled "Show code" with the number of runs. It SHALL start collapsed unless the
reply's last run failed, and SHALL expand and collapse from its header to show each run's code
and output, in order, with a line between runs and none under their headers. A `code-run` asking
for Run or Don't run SHALL show outside the card, in its place.

#### Scenario: Three runs
- **WHEN** a code Step makes three runs that do not fail, then shows a table
- **THEN** the reply shows the table, then one collapsed "Show code · 3 runs" card

#### Scenario: Runs around a table
- **WHEN** a code Step runs code, shows a table, then runs code again
- **THEN** the reply shows the table, then one "Show code · 2 runs" card holding both runs

#### Scenario: Expanding
- **WHEN** the user expands the "Show code" card
- **THEN** it shows each run's code and its output, in order, with a line between runs

#### Scenario: The last run failed
- **WHEN** a code Step's last run fails with `KeyError: 'Yield'`
- **THEN** its "Show code" card starts expanded, showing that error

#### Scenario: Waiting for approval
- **WHEN** a run asks for Run or Don't run
- **THEN** its code shows with the buttons, outside the "Show code" card

## ADDED Requirements

### Requirement: Image component
The UI SHALL draw an `image` version 1 component, preview `{ name, media_type }`, as a card titled
with its file's name, holding its source file's image at the card's width and at most its own
size. Clicking the image SHALL open the file. Its menu SHALL offer Open, Show in folder and Copy
image, which copies the picture to the clipboard as PNG. When the file cannot be read, the card
SHALL say the image could not be shown.

#### Scenario: A figure
- **WHEN** a reply holds an `image` of `yield_by_site.png`
- **THEN** the reply shows a card `yield_by_site.png` with the figure

#### Scenario: Copying an SVG
- **WHEN** the user picks Copy image on the card of `layout.svg`
- **THEN** the clipboard holds the picture as PNG

#### Scenario: Missing file
- **WHEN** the image's file was deleted
- **THEN** the card says the image could not be shown
