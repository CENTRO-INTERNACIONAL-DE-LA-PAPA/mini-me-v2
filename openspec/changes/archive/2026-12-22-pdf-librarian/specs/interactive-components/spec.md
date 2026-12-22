# interactive-components Delta Specification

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

### Requirement: A component's data lives in its source file
A component's `preview` SHALL be only what the UI shows, kept so the reply shows the same
component after its source file changes. Every `table` and `chart` component, and every
`paper-sources`, `theories`, `dataset-results` and `library-documents` component, SHALL have a
`source_asset_id`, except when its source file could not be saved (larger than 32 MiB); the full
data SHALL be read from that file. Components the core creates, and `document` components, SHALL
have none.

#### Scenario: File edited after the reply
- **WHEN** Curator showed 80 rows of `field-trial-cleaned.csv` and the user later adds rows to
  the file in Excel
- **THEN** Curator's reply still shows the 80 rows, and a Trait that reads the table's source
  file gets the edited rows

## ADDED Requirements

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
