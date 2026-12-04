# Spec Delta

## ADDED Requirements

### Requirement: Each model invocation reports its own start and finish, streaming or not
Within a Trait call, the sidecar SHALL report each individual model invocation's start, before
making the call, and its finish, once the call resolves — independent of Developer Mode and of
whatever the run's debug settings are, and whether or not that invocation streams its answer
(a decision, an approval's questions, and a summary do not stream, but SHALL be reported the same
way a streamed Trait answer is). A started invocation whose finish is never reported, because the
sidecar or the app stopped, SHALL be recoverable to a resolved outcome by the core the next time
it starts, rather than left to imply the call is still running indefinitely. A finish report for
an invocation the core has already resolved some other way SHALL be ignored.

#### Scenario: One Trait call, one model invocation
- **WHEN** a Trait Step makes one model call that does not retry
- **THEN** the core receives exactly one invocation-started report and exactly one
  invocation-finished report for it, both carrying the same invocation id

#### Scenario: A non-streaming invocation
- **WHEN** a Workflow makes a decision, asks an approval's questions, or produces a summary
- **THEN** the core receives the same started/finished reports as for a streamed invocation

#### Scenario: An invocation never finishes
- **WHEN** an invocation's started report was received but the sidecar stops before its finished
  report arrives
- **THEN** the next time the core starts, that invocation is resolved to a failed outcome rather
  than left open

#### Scenario: A forced final round without tools is still one ordinary invocation
- **WHEN** a Trait call's tool-calling loop reaches its round limit and makes one more call telling
  the model to answer without using tools
- **THEN** that call is reported as exactly one invocation, the same as any other round — not
  additionally wrapped or reported by whatever loop made the call

#### Scenario: A non-streaming call falls back from a forced tool choice to an automatic one
- **WHEN** a non-streaming invocation first tries to force the model to call a specific tool, that
  attempt fails in a way the sidecar recognizes as the model not supporting a forced tool choice,
  and it then retries letting the model choose automatically
- **THEN** the forced attempt and the automatic retry are reported as two distinct invocations
  sharing the same `call_id`, the first resolved to a failed outcome and the second to its own —
  this is unrelated to, and not reported through, whatever mechanism a separate streaming call's
  tool-round limit uses

#### Scenario: A finish report arrives after the core already resolved the invocation
- **WHEN** the core already resolved an invocation (for example because its reply became terminal
  first) and the sidecar's finish report for it arrives afterward
- **THEN** the report is ignored and does not change the already-resolved outcome

### Requirement: An invocation's own identity is independent of its Trait call's identity
Each model invocation SHALL have its own identifier, separate from the `call_id` of the Trait
call, condition, loop decision, or summary it belongs to, so that a Trait call made of several
real invocations — a function-calling loop, a retried empty answer — can be told apart
invocation by invocation within the one call.

#### Scenario: A tool-calling loop makes several invocations
- **WHEN** a Trait call's model uses tools across more than one round
- **THEN** each round's model invocation has its own identifier, and all of them report the same
  `call_id`
