## ADDED Requirements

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

## MODIFIED Requirements

### Requirement: Kinds of Interactive Components
Each Interactive Component kind SHALL be hand-coded in the UI, with a kebab-case `kind` name
and a renderer for each of its versions (positive integers). Component previews SHALL come only
from a Trait's adapter, through show-a-table, Plot's show-a-chart, write-a-document or the
provider adapter that owns the kind, or, for the `approval`, `hand-off`, `document`, `code-run`
and `code-output` kinds, from the Rust core, which adds a `document` card for a reply that made
suggestions. Adding a kind SHALL NOT need a change to the event protocol, the link protocol or
the Project database.

#### Scenario: Kinds in this version
- **WHEN** the app starts
- **THEN** the UI renders `paper-sources` version 1, `theories` version 1, `table`
  version 1, `approval` version 1, `chart` version 2, `document` version 1, `hand-off`
  version 1, `dataset-results` version 1, `code-run` version 1 and `code-output` version 1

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
