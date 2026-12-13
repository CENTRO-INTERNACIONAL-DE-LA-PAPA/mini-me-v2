## ADDED Requirements

### Requirement: Requesting a code run
During a call of a Trait whose adapter is `code`, the method `code.run`, params `{ code, inputs:
[asset_id] }`, SHALL run the code as the code-runs and code-traits specs define and return
`{ printed, error, saved: [asset], dropped: [{ name, reason }] }`, where `error` is `null` or
`{ type, message, traceback }` for an exception the code raised.

#### Scenario: A run that saves a file
- **WHEN** a code Trait sends `code.run` whose code saves `/output/means.csv`
- **THEN** the core answers with the printed text, `error` null, and `saved` holding the new
  Asset `means.csv`

#### Scenario: The code raises
- **WHEN** the code raises `KeyError`
- **THEN** the core answers with a result whose `error` names `KeyError`, not with a
  `core.response` error

#### Scenario: Waiting for approval
- **WHEN** the approval setting asks before each run
- **THEN** the core answers only once the user has chosen Run or Don't run, and after Don't
  run answers `{ declined: true }` without running anything

#### Scenario: Run not made
- **WHEN** the run times out, the call ended, the code could not be started, or an input is not
  available
- **THEN** the core answers with error code `timed_out`, `call_not_active`,
  `runner_unavailable` or `input_not_available`

#### Scenario: Another adapter asks
- **WHEN** a call of a Trait whose adapter is not `code`, a model decision or a routing request
  sends `code.run`
- **THEN** the core answers with error code `unknown_method`

## MODIFIED Requirements

### Requirement: Link protocol version
The link protocol version SHALL be 23. The Rust core and the sidecar both implement adapter
discovery, Mini-Me runs (`run.start`, `run.cancel` and the `run.*` and `step.*` frames), the
routing request, the summary request (`summary.start`, `summary.done` and `summary.error`),
and the `component.add`, `asset.write`, `conversation.results`, `component.read`,
`document.suggest` and `code.run` requests, with `current` Assets, component `preview`,
`source_asset_id` and `source`, hidden files and Traits without tools, `route.start` with Trait
names and component options, and `context.component`, `context.tools` and `context.hand_off`,
and without `component` Text Components or the `document.edit` request. Adapters are discovered
with only `id` and `providers`, `step.started` carries the Step's `name`, `route.start` carries
`jev_timeout_ms`, and a routing request's `secret.get` names no provider. A side still at an
earlier version SHALL be reported as a version mismatch.

#### Scenario: Old sidecar
- **WHEN** a development build's core implementing version 23 starts a sidecar that sends
  `hello` with protocol 22
- **THEN** the sidecar is shown as `incompatible`, naming both versions
