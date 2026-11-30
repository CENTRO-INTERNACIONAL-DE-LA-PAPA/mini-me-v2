## MODIFIED Requirements

### Requirement: Link protocol version
The link protocol version SHALL be 22. The Rust core and the sidecar both implement adapter
discovery, Mini-Me runs (`run.start`, `run.cancel` and the `run.*` and `step.*` frames), the
routing request, the summary request (`summary.start`, `summary.done` and `summary.error`),
and the `component.add`, `asset.write`, `conversation.results`, `component.read` and
`document.suggest` requests, with `current` Assets, component `preview`, `source_asset_id` and
`source`, hidden files and Traits without tools, `route.start` with Trait names and component
options, and `context.component`, `context.tools` and `context.hand_off`, and without
`component` Text Components or the `document.edit` request. Adapters are discovered with only
`id` and `providers`, `step.started` carries the Step's `name`, `route.start` carries
`jev_timeout_ms`, and a routing request's `secret.get` names no provider. A side still at an
earlier version SHALL be reported as a version mismatch.

#### Scenario: Old sidecar
- **WHEN** a development build's core implementing version 22 starts a sidecar that sends
  `hello` with protocol 21
- **THEN** the sidecar is shown as `incompatible`, naming both versions

### Requirement: Step frames
The sidecar SHALL send `step.started` (`{ run_id, step_id, call_id, name }`) and
`step.completed` (`{ run_id, step_id, output }`) for each Step it runs. `call_id` is a new UUID
for each Trait call, each model decision of a condition or loop and each approval whose
questions the model writes, and `null` for other Steps. `name` is how the Step is shown: its
Trait's name for a Trait Step, else its `label`, else its type name with a capital first
letter. An approval Step SHALL get `step.started` only.

#### Scenario: Trait Step
- **WHEN** a run's *Plan* Step runs
- **THEN** the core receives `step.started` with a `call_id` and `name` "Plan", then
  `step.completed` with *Plan*'s text as `output`

#### Scenario: Condition without a label
- **WHEN** a run reaches a condition Step that has no `label`
- **THEN** the core receives `step.started` with `name` "Condition"
