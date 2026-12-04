## ADDED Requirements

### Requirement: Writing a document request
During a call, the method `document.write`, params `{ title, body }` (`body` Quarto Markdown, at
most 2 MiB), SHALL store a new document and its references file in the call's Project's `assets`
folder as `documents` describes, `generated` and added by the call's Mini-Me, attach the document
with `attachment.added` and return `{ asset }`. An empty title or a larger body SHALL fail with
`invalid_input`, and it SHALL fail as other document work does while Quarto is not found.

#### Scenario: Scribe's report
- **WHEN** a call sends `document.write` with the title "Huancayo 2025 report"
- **THEN** the reply shows the attachment `huancayo_2025_report.qmd`, Files lists it and
  `references.bib`, and the result's `asset.name` is `huancayo_2025_report.qmd`

#### Scenario: No title
- **WHEN** a call sends `document.write` with the title "  "
- **THEN** it fails with `invalid_input` and nothing is written

## MODIFIED Requirements

### Requirement: Link protocol version
The link protocol version SHALL be 24. The Rust core and the sidecar both implement adapter
discovery, Mini-Me runs (`run.start`, `run.cancel` and the `run.*` and `step.*` frames), the
routing request, the summary request (`summary.start`, `summary.done` and `summary.error`),
and the `component.add`, `asset.write`, `conversation.results`, `component.read`,
`document.write`, `document.suggest` and `code.run` requests, with `current` Assets, component
`preview`, `source_asset_id` and `source`, hidden files and Traits without tools, `route.start`
with Trait names and component options, and `context.component`, `context.tools` and
`context.hand_off`, and without `component` Text Components or the `document.edit` request.
Adapters are discovered with only `id` and `providers`, `step.started` carries the Step's `name`,
`route.start` carries `jev_timeout_ms`, and a routing request's `secret.get` names no provider. A
side still at an earlier version SHALL be reported as a version mismatch.

#### Scenario: Old sidecar
- **WHEN** a development build's core implementing version 24 starts a sidecar that sends
  `hello` with protocol 23
- **THEN** the sidecar is shown as `incompatible`, naming both versions
