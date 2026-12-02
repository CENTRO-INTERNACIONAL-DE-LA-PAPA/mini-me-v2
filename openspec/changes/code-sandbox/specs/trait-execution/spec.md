## ADDED Requirements

### Requirement: Requesting a code run
During a call of a Trait whose adapter is `code`, the method `code.run`, params `{ code, inputs:
[asset_id] }`, SHALL run the code as the code-sandbox and code-traits specs define and return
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

#### Scenario: Approval needed
- **WHEN** the approval setting asks before each run and the code has not been approved
- **THEN** the core answers with error code `needs_approval` and runs nothing

#### Scenario: Run not made
- **WHEN** the run times out, the call ended, the sandbox could not run it, or an input is not
  available
- **THEN** the core answers with error code `timed_out`, `call_not_active`,
  `sandbox_unavailable` or `input_not_available`

#### Scenario: Another adapter asks
- **WHEN** a call of a Trait whose adapter is not `code`, a model decision or a routing request
  sends `code.run`
- **THEN** the core answers with error code `unknown_method`

## MODIFIED Requirements

### Requirement: Pausing a run
At an approval Step, or in a code Trait's Step when its run needs approval, the sidecar SHALL
send `run.paused`, payload `{ run_id, step_id, output, state, prompt, code }`. `output` is the
Workflow's output so far, or `null`; `prompt` is the questions the AI model wrote for an approval
with `questions_by` `"model"`, and `null` otherwise; `code` is `{ code, inputs }` for a code run
waiting for approval, and `null` otherwise; and `state` is an
opaque string of at most 16 MiB that holds everything needed to resume. The run then ends in
the sidecar. A larger `state` SHALL fail the reply with `state_too_large`.

#### Scenario: Paused at an approval
- **WHEN** Investigator reaches its approval Step
- **THEN** the core receives `step.started` for that Step, then `run.paused`, and nothing
  else for that run

#### Scenario: Questions written by the model
- **WHEN** a run reaches an approval with `questions_by` `"model"`
- **THEN** the core receives `run.paused` with the model's questions as `prompt`, and the
  approval component shows them

#### Scenario: Paused for a code run
- **WHEN** a code Trait's `code.run` is answered with `needs_approval`
- **THEN** the core receives `run.paused` with that Step's ID and the code as `code`, and adds
  a `code-run` component asking for approval

### Requirement: Resuming a run
To resume, the core SHALL send `run.start` with a new `run_id`, the saved Workflow,
Traits, input and context of the paused run, and `resume` `{ state, step_id, approved, text }`.
After an approval Step, `approved` is `true` and `text` the Step's output (its questions and the
written answer sent), or `null` for a yes-or-no approval or a skipped one; the sidecar SHALL
continue after that Step, with `text` as its output. After a code run's approval, `approved` is
the user's answer and `text` is `null`; the sidecar SHALL continue inside that Step. It SHALL end
with `run.error` code `resume_failed` when it cannot read `state`.

#### Scenario: Approved run
- **WHEN** the core resumes a run paused at Investigator's approval
- **THEN** the next `step.started` is for the *Experiment* Step

#### Scenario: Written answer
- **WHEN** the core resumes a run whose written-answer approval "Which column is the outcome?"
  was sent "yield by rainfall"
- **THEN** the next Step receives "I asked:\nWhich column is the outcome?\n\nThe user
  answered:\nyield by rainfall" among the earlier outputs

#### Scenario: Approved code run
- **WHEN** the core resumes a run paused for a code run with `approved` `true`
- **THEN** the same Step sends `code.run` with the approved code, and the core runs it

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
