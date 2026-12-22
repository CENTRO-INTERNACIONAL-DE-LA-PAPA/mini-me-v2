# trait-execution Delta Specification

## MODIFIED Requirements

### Requirement: Link protocol version
The link protocol version SHALL be 27. The Rust core and the sidecar both implement adapter
discovery, Mini-Me runs (`run.start`, `run.cancel` and the `run.*` and `step.*` frames,
including `run.logic`), the routing request, the summary request (`summary.start`,
`summary.done` and `summary.error`), and the `component.add`, `asset.write`,
`conversation.results`, `component.read`, `document.write`, `document.suggest`, `code.run`,
`library.add`, `library.search` and `library.list` requests, with `current` Assets, component
`preview`, `source_asset_id` and `source`, hidden files and Traits without tools, `route.start`
with Trait names and component options, and `context.component`, `context.tools` and
`context.hand_off`, and without `component` Text Components or the `document.edit` request.
Adapters are discovered with only `id` and `providers`, `step.started` carries the Step's `name`,
`route.start` carries `jev_timeout_ms`, and a routing request's `secret.get` names no provider. A
side still at an earlier version SHALL be reported as a version mismatch.

#### Scenario: Old sidecar
- **WHEN** a development build's core implementing version 27 starts a sidecar that sends
  `hello` with protocol 26
- **THEN** the sidecar is shown as `incompatible`, naming both versions

## ADDED Requirements

### Requirement: Project PDF library core requests
During a Trait call, the sidecar SHALL be able to send `core.request` with methods `library.add`,
`library.search`, and `library.list` to add or update an indexed PDF record, search the Project's
FTS5 library index, or list indexed PDF records in the call's Project. Model decisions and routing
requests SHALL receive `unknown_method` for all three methods.

#### Scenario: Model decision cannot touch the library
- **WHEN** a condition's decision sends `library.list`
- **THEN** the core answers with error code `unknown_method`
