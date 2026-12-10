## ADDED Requirements

### Requirement: Recording logic on the link
While a run is active, the sidecar SHALL be able to send `run.logic`, payload
`{ run_id, call_id, kind, text, correction?, component_ids }`. The Rust core SHALL handle
`run.logic` in order on the link reader thread, resolve `step_index` from `call_id`, validate
`component_ids` against the reply, and persist `logic.added`. Frames for closed runs or with
empty `text` SHALL be ignored.

#### Scenario: Logic linked to a Trait Step and component
- **WHEN** a Trait call in Step run index 1 adds a `table` component and then sends `run.logic`
  carrying its `call_id` and that `component_id`
- **THEN** the core persists `logic.added` with `step_index` 1 and `component_ids` containing
  that `component_id` before processing `step.completed`

#### Scenario: Logic after the run ended
- **WHEN** `run.logic` arrives for a `run_id` that already ended with `run.done`
- **THEN** the core ignores the frame and persists nothing

## MODIFIED Requirements

### Requirement: Link protocol version
The link protocol version SHALL be 25. The Rust core and the sidecar both implement adapter
discovery, Mini-Me runs (`run.start`, `run.cancel` and the `run.*` and `step.*` frames,
including `run.logic`), the routing request, the summary request (`summary.start`,
`summary.done` and `summary.error`), and the `component.add`, `asset.write`,
`conversation.results`, `component.read`, `document.write`, `document.suggest` and `code.run`
requests, with `current` Assets, component `preview`, `source_asset_id` and `source`, hidden
files and Traits without tools, `route.start` with Trait names and component options, and
`context.component`, `context.tools` and `context.hand_off`, and without `component` Text
Components or the `document.edit` request. Adapters are discovered with only `id` and
`providers`, `step.started` carries the Step's `name`, `route.start` carries `jev_timeout_ms`,
and a routing request's `secret.get` names no provider. A side still at an earlier version
SHALL be reported as a version mismatch.

#### Scenario: Old sidecar
- **WHEN** a development build's core implementing version 25 starts a sidecar that sends
  `hello` with protocol 24
- **THEN** the sidecar is shown as `incompatible`, naming both versions
