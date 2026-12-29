# interactive-components Specification

## Purpose

Defines Interactive Components: the hand-coded kinds and their versions, which Traits may
use them, how a Trait adds one to a reply, how components are stored and replayed, and how
the UI shows them below a reply's text.

## Requirements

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
- **THEN** the UI renders `paper-sources` versions 1 and 2, `theories` version 1, `table`
  version 1, `approval` version 1, `chart` version 2, `document` version 1, `hand-off`
  version 1, `dataset-results` version 1, `code-run` version 1, `code-output` version 1,
  `image` version 1 and `library-documents` version 1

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

### Requirement: Adding a component to a reply
During a call, the sidecar SHALL be able to send `core.request` with method `component.add`
and params `{ kind, version, preview, text, source_asset_id }`. `preview` is a JSON value
holding what the UI shows, `text` is a non-empty plain-text alternative, and
`source_asset_id` is the ID of the Asset holding the component's data, or `null`. If the
reply is still streaming, the core SHALL give the component a new UUIDv7, persist it, and
answer `{ component_id }`.

#### Scenario: Paper list added
- **WHEN** a Find Papers call adds a valid `paper-sources` component with the ID of its hidden
  papers file as `source_asset_id`
- **THEN** the core answers with a new `component_id`, and the reply shows the component
  below its text

#### Scenario: After the reply ended
- **WHEN** the sidecar sends `component.add` for a call that has ended
- **THEN** the core answers with error code `call_not_active`, and nothing is persisted

### Requirement: Component event
A component SHALL be persisted as the event `component.added`, payload `{ message_id,
component: { id, kind, version, preview, text, source_asset_id, step_index? } }`. It SHALL
apply only to a streaming reply, and a message's components SHALL keep the order of their
events. `step_index` SHALL be the position, counted from 0, in the reply's started Steps of the
Step run whose Trait call added the component. It SHALL be absent for a component that no
Trait Step added.

#### Scenario: Replay
- **WHEN** a Conversation is replayed from sequence 1
- **THEN** each reply shows the same components, in the same order, as before

#### Scenario: Added by a looped Step
- **WHEN** a reply's Steps started so far are *Find Papers*, a loop, *Refute* and *Refute*,
  and the second *Refute* run adds a table
- **THEN** the table's `step_index` is 3

### Requirement: Components appear below a reply's text
The UI SHALL show a message's Interactive Components only once the Step that added each one has
finished, whatever the reply's status, so that text still arriving does not push them down.
Until the reply ends, each SHALL show with its Step in the Workflow progress. Once it has
ended, those without a `step_index` SHALL show below its text and above its attachments, in
order, and so SHALL those of the last Trait Step run of a one-Step Workflow. In a multi-Step
Workflow, every Step's components SHALL show only with their Step, never below the summary. An approval
SHALL show below the text while the reply waits on it. Each component SHALL be drawn by its
kind's renderer for its version, with the app's theme tokens.

#### Scenario: Component while streaming
- **WHEN** a `component.added` event arrives for a streaming one-Step reply
- **THEN** the component does not show until the reply ends, and then shows under its text

#### Scenario: Waiting on an approval
- **WHEN** a Workflow reply pauses on an approval right after *Find Papers* added paper
  sources
- **THEN** the approval shows under the reply's text, and the paper sources show when the
  user opens *Find Papers* in the Workflow progress card

#### Scenario: Earlier Step's component after the run
- **WHEN** a Workflow's *Find Papers* Step adds paper sources, a later *Summarize* Step
  writes the reply's text, and the reply completes
- **THEN** the paper sources no longer show under the reply's text, and show when the user
  opens *Find Papers* in the reply's Workflow progress card

#### Scenario: Last Step's component stays
- **WHEN** a one-Step Workflow's Trait Step adds a chart and the reply completes
- **THEN** the chart shows under the reply's text

#### Scenario: A multi-Step reply shows only its summary
- **WHEN** an Exploratory Data Analysis run ends, its *Describe Variables* Step having added
  tables and charts
- **THEN** only the summary shows under the reply's header, and *Describe Variables*' tables
  and charts show when the user selects *Describe Variables*

#### Scenario: Last Step of a multi-Step Workflow
- **WHEN** a multi-Step Workflow's last Trait Step adds a chart
- **THEN** the chart shows only with its Step

#### Scenario: Earlier Step's component while running
- **WHEN** *Find Papers* has added paper sources and finished, and a later Step is still
  running
- **THEN** the paper sources show when the user opens *Find Papers* in the reply's Workflow
  progress card, and not under the reply's text

### Requirement: Unknown kinds fall back to text
When the UI has no renderer for a component's kind and version, or its renderer fails, it
SHALL show the component's `text` instead, and SHALL keep showing the rest of the message.

#### Scenario: Project from a newer version
- **WHEN** a Conversation holds a component whose kind this version of the app doesn't know
- **THEN** that component's place shows its `text`, and the reply's other content is
  unchanged

#### Scenario: Data the renderer can't draw
- **WHEN** a component's data is missing a field its renderer needs and the renderer fails
- **THEN** that component's place shows its `text`

### Requirement: Paper sources component
The preview of `paper-sources` version 1 SHALL remain `{ papers }` and render as before so stored
replies without relevance details stay readable. Version 2 SHALL have preview `{ papers, criteria }`,
where each paper adds optional `relevance` (`0`–`3`), `relevance_score` and per-criterion
`criteria` (`{ name, relevance }[]`). Version 2 SHALL render as a single banded card showing five
matching papers at first with "Show all sources" for the rest and clickable `http(s)` titles.

#### Scenario: Opening a source
- **WHEN** the user clicks a paper's title in `paper-sources` version 1 or 2
- **THEN** the paper's `url` opens in the system's default browser

#### Scenario: Many sources
- **WHEN** the component holds 18 matching papers
- **THEN** five papers are shown with "Show all sources", and clicking it shows all 18

#### Scenario: Link that is not a web address
- **WHEN** a paper's `url` does not start with `http://` or `https://`
- **THEN** its title is shown without a link and nothing is opened

#### Scenario: Earlier version 1 data still renders
- **WHEN** a Conversation holds a stored `paper-sources` version 1 component without relevance or
  criteria fields
- **THEN** the UI renders it with its papers, "Show all sources" control and clickable links as
  before

### Requirement: Paper sources relevance and criteria
In `paper-sources` version 2, each paper SHALL show its relevance level (`Perfectly relevant`,
`Highly relevant`, `Somewhat relevant` or `Not relevant`) when `relevance` is present, or its
formatted `relevance_score` when only a score is present. When the search has `criteria`, the UI
SHALL show them once above the list and show each paper's met, partially met and unmet criteria
when present; when `criteria` is empty, no criteria row SHALL appear.

#### Scenario: Criteria shown once and per paper
- **WHEN** Paper Finder returns papers judged against "Late blight resistance" and "Field trials"
- **THEN** both criteria appear once in the top band above the list, and each paper shows which of
  them it meets, partially meets or does not meet

#### Scenario: Search without criteria
- **WHEN** Paper Finder returns papers with `relevance_score` values and no `criteria`
- **THEN** no criteria row is shown above the list or on the papers, while each paper still shows
  its relevance

### Requirement: Sorting and filtering paper sources
In `paper-sources` version 2, controls above the list SHALL let the user sort by relevance
(default), year (newest or oldest, missing years last) or title (A–Z), filter by minimum relevance
when relevance data is present, and toggle search criteria to keep only papers meeting (`>= 2`)
every toggled criterion. Active filters SHALL show a match count and an empty state when none
match. Controls SHALL be UI-only, adding no event and resetting when reopened.

#### Scenario: Filtering by minimum relevance
- **WHEN** the user chooses "Highly relevant and up" on 14 papers (6 highly or perfectly relevant)
- **THEN** only those 6 papers are shown and the header shows "Showing 6 of 14"

#### Scenario: Filtering by criteria met
- **WHEN** the user toggles "Field trials" in the criteria bar
- **THEN** only papers whose judgement for "Field trials" is met (`relevance >= 2`) are shown

#### Scenario: Sorting by year and title
- **WHEN** the user switches sort to "Newest first"
- **THEN** papers are ordered from most recent year to oldest, with any paper lacking a year placed
  last; switching to "Title (A–Z)" orders them alphabetically by title

#### Scenario: Controls reset on reopen
- **WHEN** the user sorts by title and filters by a criterion, leaves the Conversation and opens it
  again
- **THEN** the component resets to relevance order with no active filters

### Requirement: Theories component
The preview of `theories` version 1 SHALL be `{ theories, references }`. Each theory has a
`name`, an optional `description` and `statements`. Each statement has its `text` and `evidence`
items, each with `text` and `refs`. Names, descriptions and statement texts are each
`{ plain, technical }`. A `ref` is the 1-based number of an entry in `references`, which
holds `title`, `year` and `url`.

#### Scenario: Evidence cites a paper
- **WHEN** an evidence item has `refs` [2]
- **THEN** it shows "[2]", which points to the second reference listed under the theories

### Requirement: Switching a theory's wording
The UI SHALL show each theory in plain language first. A control on each theory SHALL
switch its name, description and statements between plain and technical wording. A theory
whose `technical` text is missing SHALL show its plain text in both.

#### Scenario: Technical wording
- **WHEN** the user switches the second theory to technical wording
- **THEN** only that theory shows its technical name, description and statements

### Requirement: Table component
The preview of `table` version 1 SHALL be `{ columns, rows }` and optionally `title`,
`total_rows`, `source` and `sheet`. Each column has a `name` and a `type` (`number`, `text`,
`date` or `boolean`). Each row is a list with one value per column; a value may be `null`. A
table shown from a file SHALL name that file in `source` and record it as the component's
`source_asset_id`, whether or not it is a preview, and, for Excel, the sheet in `sheet`. The
UI SHALL draw a table with a header row, numbers right-aligned in tabular figures, empty cells
for `null`, a scrollable body, and sorting by clicking a column header.

#### Scenario: Sorting
- **WHEN** the user clicks the header of the `yield` column
- **THEN** the rows are sorted by `yield`, and clicking again reverses the order

#### Scenario: Missing values
- **WHEN** a row has `null` for `yield`
- **THEN** that cell is empty, and sorting places it last

#### Scenario: Table shown from a file
- **WHEN** a Trait shows a preview of the sheet 2025 of `harvest.xlsx`
- **THEN** the component's preview has `source` `harvest.xlsx` and `sheet` `2025`, and its
  `source_asset_id` is the ID of `harvest.xlsx`

#### Scenario: Whole small file
- **WHEN** a Trait shows all 80 rows of `field-trial-cleaned.csv`
- **THEN** the component's preview has `source` `field-trial-cleaned.csv`, its
  `source_asset_id` is that file's ID, and the UI shows no "Showing n of m rows" line

### Requirement: Table previews
When a `table` component's `total_rows` is larger than its number of rows, it is a preview
and its source file holds the full table. The UI SHALL then say "Showing n of m rows" and name
the source file; when the component has a `source_asset_id` that is not hidden and belongs to
a Project, clicking the name SHALL open that file in the system's default app.

#### Scenario: Preview of a large table
- **WHEN** a component holds 500 rows with `total_rows` 12,340 and `source`
  `field-trial-cleaned.csv`
- **THEN** the table shows the 500 rows and "Showing 500 of 12,340 rows", naming
  `field-trial-cleaned.csv`

#### Scenario: Opening the full table
- **WHEN** the user clicks `field-trial-cleaned.csv` in "Showing 500 of 12,340 rows"
- **THEN** `field-trial-cleaned.csv` opens in the system's default app for CSV files

### Requirement: Copying and saving a table
A `table` component SHALL have a "…" menu in its header with "Copy table", which puts its
header and the rows it shows, in their current order, on the clipboard as tab-separated text,
and, when it belongs to a Project, "Save to Files", which saves the same rows as a CSV file of
the Project, named after the table's title in the generated file name format (`table.csv`
without a title), with the suffix when taken, and added by the user. Values SHALL be written as
stored, without the display's thousands separators. The header SHALL say briefly what happened
("Copied", "Saved as <name>") or why it failed.

#### Scenario: Pasting into a spreadsheet
- **WHEN** the user picks "Copy table" on a table sorted by `yield` and pastes into Excel
- **THEN** the header and rows land in separate cells, in the order shown

#### Scenario: Saving a preview
- **WHEN** the user picks "Save to Files" on "Yield by variety", a preview of 500 of 12,340 rows
- **THEN** `yield_by_variety.csv` with those 500 rows is added to the Project's Files, and the
  header says "Saved as yield_by_variety.csv"

### Requirement: Approval component
The preview of `approval` version 1 SHALL be `{ step_id, prompt, answer? }`, with `prompt` the
questions shown and `answer` `"text"` for a written answer, and its `text` the prompt.
The UI SHALL show the component below its reply only while it has no answer and its reply is
`paused`, with the prompt, Approve and Reject, or, for a written answer, the prompt, a text box,
Skip and Send, Send staying disabled while the text box is blank. An answered approval, and one whose reply ended
before an answer, SHALL NOT be shown below the reply; the component and its answer SHALL stay
stored.

#### Scenario: Waiting
- **WHEN** a paused reply holds an unanswered approval "Design an experiment to test this
  plan's hypothesis?"
- **THEN** the prompt shows with Approve and Reject

#### Scenario: After approving
- **WHEN** the user approves
- **THEN** the prompt is no longer shown below the reply, also after the Conversation is
  reopened

#### Scenario: Stopped before an answer
- **WHEN** a reply paused at an approval is stopped
- **THEN** no approval prompt is shown below the reply

#### Scenario: Waiting for a written answer
- **WHEN** a paused reply holds an unanswered written-answer approval "Which column is the
  outcome?"
- **THEN** the question shows with a text box, Skip and Send, and Send is disabled until the
  user types

### Requirement: Component answers
An answer to an Interactive Component SHALL be persisted as `component.answered`, payload
`{ message_id, component_id, answer }`, with `answer` a JSON value. It SHALL set the
component's `answer`, and a component SHALL be answered at most once.

#### Scenario: Replay
- **WHEN** a Conversation with an answered approval is replayed from sequence 1
- **THEN** that approval's `answer` is `{ "approved": true }` or `{ "approved": false }`, as
  the user chose, or for a written answer `{ "text": "<what the user sent>" }` or
  `{ "skipped": true }`

### Requirement: Charts are drawn in a card
The UI SHALL draw a chart in a white bordered card with its title, the axes labelled with
their column names or the scale's label, and a legend when a colour scale shows a text or
boolean column. When a dataset was sampled, the card SHALL say "Sample of n of m points". A
mark with no colour SHALL be drawn in the `solid` colour of the Mini-Me that wrote the reply.
A colour scale of text or boolean values SHALL take that solid first, the theme's seven series
colours next and generated colours after them, so each value has its own colour. A colour the
description names SHALL be drawn as named.

#### Scenario: Plotter's chart
- **WHEN** Plotter's reply holds a histogram of `yield` with no colour channel
- **THEN** the bars are drawn in Plotter's solid colour on a white bordered card

#### Scenario: Sampled scatter
- **WHEN** a dataset carries `sample: { shown: 5000, total: 48210 }`
- **THEN** the card says "Sample of 5,000 of 48,210 points"

#### Scenario: Colour asked for
- **WHEN** the description gives a bar mark the fill `steelblue`
- **THEN** the bars are drawn in steel blue

### Requirement: Hovering shows exact values
When the pointer is over a shape that a mark drew from one row of a dataset, the UI SHALL show
a tooltip with that row's values for the columns the mark's channels show. Shapes that a mark
computes from many rows, such as a box or a density contour, and the rest of the chart SHALL
show no tooltip.

#### Scenario: Outlier above a box
- **WHEN** the user hovers an outlier dot drawn by a box mark
- **THEN** no tooltip shows, since the box mark computes its dots from many rows

#### Scenario: Dumbbell dot
- **WHEN** the user hovers the 2024 dot of "Yungay" in a dumbbell chart of mean `yield`
- **THEN** the tooltip shows `variety` "Yungay", `year` 2024 and its mean `yield`

#### Scenario: Hovering a bar
- **WHEN** the user hovers the bar for `variety` "Yungay" in a mean-of-`yield` bar chart
- **THEN** a tooltip shows "Yungay" and its mean `yield`

### Requirement: Showing and hiding series
Clicking a legend entry SHALL hide the rows that have that value in the colour scale's column,
in every mark coloured by that column, and clicking it again SHALL show them. At least one
value SHALL stay visible.

#### Scenario: Hiding a treatment
- **WHEN** the user clicks "Control" in the legend of a line chart coloured by `treatment`,
  which has three values
- **THEN** the "Control" line disappears and the other two stay

#### Scenario: Last series stays
- **WHEN** only one value is visible and the user clicks its legend entry
- **THEN** that value stays visible

### Requirement: Chart controls are not saved
A chart's controls SHALL only change what the UI shows. They SHALL add no event and send
nothing to the Rust core or the sidecar, so a chart is shown as it first appeared when its
Conversation is opened again.

#### Scenario: Reopening a Conversation
- **WHEN** the user hides a series, leaves the Conversation and opens it again
- **THEN** the chart shows every series

### Requirement: Checks on an added component
The core SHALL reject `component.add` from a Trait call with:
- `component_not_allowed` when the kind is `approval` or `hand-off`, which only the core
  creates;
- `invalid_component` when `text` is empty, `preview` serialized is larger than 2 MiB, or
  `source_asset_id` is not an Asset of the call's Project.

The core SHALL NOT check the kind against the Trait. A rejected component SHALL NOT be
persisted, and the call SHALL continue.

#### Scenario: Any kind from a Trait
- **WHEN** a Find Papers call adds a `theories` component
- **THEN** the core accepts it; which kinds a Trait shows is up to its adapter

#### Scenario: Empty text
- **WHEN** a Find Papers call adds `paper-sources` with an empty `text`
- **THEN** the request fails with `invalid_component`, and nothing is persisted

#### Scenario: Unknown source file
- **WHEN** a call adds a `table` whose `source_asset_id` is not an Asset of its Project
- **THEN** the request fails with `invalid_component`, and nothing is persisted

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

### Requirement: Document component
The `document` kind, version 1, SHALL hold `{ asset_id, title }` and show a card below the
reply with the document's title, a document icon and an Open button that opens it in the
document view. A card whose document no longer exists SHALL say it was removed.

#### Scenario: Opening from a reply
- **WHEN** the user clicks Open on the document card of Scribe's reply
- **THEN** the document opens in the document view

#### Scenario: Document deleted
- **WHEN** the card's `.qmd` Asset has been removed
- **THEN** the card says the document was removed and offers no Open

### Requirement: Hand-off component
A `hand-off` version 1 component SHALL have the preview `{ mini_me_id, request, file }`, where
`file` is `{ asset_id, name }` or `null`. It SHALL show the Mini-Me's pill, the request, and
the file as a reference chip that opens it. Its `text` SHALL read "Handed to <Mini-Me>:
<request>".

#### Scenario: Hand-off with a file
- **WHEN** a reply holds a `hand-off` to Profiler with request "profile this table" and
  `field-trial.csv`
- **THEN** the reply shows a card with Profiler's pill, "profile this table" and a
  `field-trial.csv` chip

### Requirement: A component's data lives in its source file
A component's `preview` SHALL be only what the UI shows, kept so the reply shows the same
component after its source file changes. Every `table` and `chart` component, and every
`paper-sources`, `theories`, `dataset-results` and `library-documents` component, SHALL have a
`source_asset_id`, except when its source file could not be saved (larger than 32 MiB); the full
data SHALL be read from that file. Components the core creates, and `document` components, SHALL have none.

#### Scenario: File edited after the reply
- **WHEN** Curator showed 80 rows of `field-trial-cleaned.csv` and the user later adds rows to
  the file in Excel
- **THEN** Curator's reply still shows the 80 rows, and a Trait that reads the table's source
  file gets the edited rows

### Requirement: Chart preview
The preview of `chart` version 2 SHALL be `{ title, source, description, datasets }`.
`description` is the chart description as drawn, with only its valid parts. `datasets` maps
each dataset's name to its columns, each with a name and a type (number, text, date or
boolean), and its rows. A sampled dataset carries `sample: { shown, total }`.

#### Scenario: Chart with two datasets
- **WHEN** a component's description draws dots from a dataset of rows and a line from a
  dataset of means
- **THEN** the UI draws both marks in one figure, each from its own dataset

#### Scenario: Chart drawn before version 2
- **WHEN** a Conversation holds a `chart` version 1 component
- **THEN** the UI shows that component's text

### Requirement: Chart text
A chart's `text` SHALL describe it in plain words, complete enough to choose it again: its
title, its template with the column in each slot, its style slots, and the rows of each
dataset.

#### Scenario: Bar chart of means
- **WHEN** a chart is the bar template with `category` `variety`, `value` `yield`, aggregate
  mean and a log `y` scale
- **THEN** its text names the bar template, `variety`, `yield`, the mean and the log `y`
  scale

### Requirement: Code run component
The Rust core SHALL add a `code-run` version 1 component for each run a code Trait asks for,
with preview `{ code, approval }`, where `approval` is `ask` or `automatic`. It SHALL show the
code as a code block. While it asks, it SHALL offer Run and Don't run; its answer
`{ approved }` SHALL be accepted once, SHALL let the waiting run go on, and SHALL show as Approved
or Not run.

#### Scenario: Waiting for approval
- **WHEN** a run asks for approval
- **THEN** the reply shows its code with Run and Don't run

#### Scenario: Answered
- **WHEN** the user chooses Don't run
- **THEN** the component shows its code marked Not run, and offers no buttons

#### Scenario: Reply ended first
- **WHEN** the reply ends while the component still asks
- **THEN** it shows its code with no buttons

### Requirement: Code output component
After a run, the Rust core SHALL add a `code-output` version 1 component below its `code-run`,
with preview `{ printed, error, saved: [{ asset_id, name }], dropped: [{ name, reason }] }`. Printed text
longer than 20,000 characters SHALL be cut to its start and its end in the preview, and the full
text saved as a hidden file the component links to.

#### Scenario: Output with a file
- **WHEN** a run prints a summary and saves `yield.png`
- **THEN** the component shows the summary and `yield.png` as a file chip

#### Scenario: Long output
- **WHEN** a run prints 1 MB of text
- **THEN** the component shows its start and end, and opens the full text on request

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

### Requirement: Saving a chart as an image
A `chart` component of a Project SHALL have a "…" menu in its header with "Save to Files", which
saves the chart as the card shows it, at the width of a document page in light colours, with its
legend and without its title, as an SVG file added by the user and named after the title in the
generated file name format (`chart.svg` without one). The header SHALL say "Saved as <name>" or
why it failed.

#### Scenario: Saving a chart
- **WHEN** the user picks "Save to Files" on the chart "Yield by site", coloured by `variety`
- **THEN** `yield_by_site.svg` is added to the Project's Files, showing the chart and its
  `variety` legend, and the header says "Saved as yield_by_site.svg"

#### Scenario: Saved again
- **WHEN** the Project holds `yield_by_site.svg` and the user saves the same chart again
- **THEN** the new file is `yield_by_site-1.svg`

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

### Requirement: Saving a run's code
A `code-run` component SHALL have a "…" menu in its header with, when it belongs to a Project,
"Save to Files", which saves the run's code as a Python file of the Project in its `assets`
folder, through the same checks as any Asset, named `script.py`, with the suffix when taken,
and added by the user. The header SHALL say "Saved as <name>" or why it failed.

#### Scenario: Saving a run's code
- **WHEN** the user picks "Save to Files" on a run's code
- **THEN** `script.py` holding that code is added to the Project's Files, under Scripts, and the
  header says "Saved as script.py"

#### Scenario: Saved again
- **WHEN** the Project holds `script.py` and the user saves another run's code
- **THEN** the new file is `script-1.py`

### Requirement: Library documents component
The preview of `library-documents` version 1 SHALL be `{ action, total_count, query?, documents }`,
where `action` is `"index"`, `"search"`, or `"list"` and each document holds `id`, `title`,
`summary`, `tags`, `asset_id`, `asset_name`, and optional `page_count`, `doi`, `source_url`, and
`reason`. The UI SHALL draw up to five `ResultCard`s (with "Show all documents" for more), each
showing title (external `http(s)` link when present), summary, tags, reason, and a file chip
opening the PDF Asset.

#### Scenario: Opening an indexed PDF from search results
- **WHEN** *Search Library* shows a `library-documents` card for `canete_trial.pdf` and the user clicks its file chip
- **THEN** `canete_trial.pdf` opens in the system's default viewer

#### Scenario: Many library documents
- **WHEN** a `library-documents` component holds 9 documents
- **THEN** five cards are shown with "Show all documents (9)", and clicking it reveals all 9
