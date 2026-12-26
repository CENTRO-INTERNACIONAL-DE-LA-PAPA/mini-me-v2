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
- **THEN** the UI renders `paper-sources` versions 1 and 2, `theories` version 1, `table`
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

## ADDED Requirements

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
