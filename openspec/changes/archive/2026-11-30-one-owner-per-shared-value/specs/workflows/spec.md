## MODIFIED Requirements

### Requirement: Step events
The Rust core SHALL persist, for each Step that a run starts:
- `step.started`: `{ message_id, step_id, type, name, show_results }`, where `name` is the
  `name` of the sidecar's `step.started` frame, and `show_results` is the Step's setting,
  `false` for other Steps;
- `step.completed`: `{ message_id, step_id, output }`, where `output` is text or `null`, and
  is the chosen branch label for a condition and `repeat` or `stop` for a loop's decision.

They SHALL apply only to a streaming reply.

#### Scenario: Loop iterations
- **WHEN** a loop Step's *Refute* Step runs twice
- **THEN** two `step.started` and two `step.completed` events are persisted for it, in order

#### Scenario: Name from the sidecar
- **WHEN** the sidecar sends `step.started` for a Trait Step with `name` "Scout"
- **THEN** the persisted `step.started` event has `name` "Scout"
