## MODIFIED Requirements

### Requirement: Routing request on the link
The core SHALL ask for a decision with `route.start`, payload
`{ route_id, state, mini_mes, files, components, ask, jev_timeout_ms }`:
- `route_id` is a new UUIDv7;
- `mini_mes` is `[{ id, name, description, traits }]`, `traits` being the names of the
  Mini-Me's Traits, each once, in the order of their first Step;
- `files` is `[{ id, name, components }]`, the options of the `file` question, newest first, and
  empty when `ask` does not hold `file`; `components` lists the tables and charts of the
  Conversation shown from that file, newest first, as `{ kind, title }`, and holds no rows or
  other component data;
- `components` is `[{ id, kind, title, file }]`, the options of the `component` question,
  newest first, `file` being the source file's name, and empty when `ask` does not hold
  `component`; it holds no rows or other component data;
- `ask` is the list of question IDs;
- `jev_timeout_ms` is how long the sidecar may wait for Jev, in milliseconds, 2 seconds less
  than the core waits for the decision.

The sidecar SHALL answer with exactly one of:
- `route.done { route_id, answers, asked }`, where each answer is `{ choice, confidence,
  probabilities }`;
- `route.error { route_id, error: { code, message }, asked }`.

`asked` is the request sent to Jev, `{ state, questions }`, where `questions` maps each
question ID to `{ instructions, options }` and `options` maps each option to the text Jev
read for it; it is `null` in `route.error` when the request was not sent, such as when the
Typesafe key is missing.

#### Scenario: Decision
- **WHEN** the core sends `route.start` asking `reaction` and `needs_context`
- **THEN** the sidecar answers `route.done` with an answer for each of the two questions, and
  `asked` holding both questions with their instructions and options

#### Scenario: File question
- **WHEN** the core sends `route.start` asking `file` with two `files`
- **THEN** the `file` Choice offers each file's ID and `none`, and `route.done` holds an
  answer for `file`

#### Scenario: Component question
- **WHEN** the core sends `route.start` asking `component` with one chart in `components`
- **THEN** the `component` Choice offers the chart's ID and `none`, and `route.done` holds an
  answer for `component`

#### Scenario: No Typesafe key
- **WHEN** the core sends `route.start` and no Typesafe key is saved
- **THEN** the sidecar answers `route.error` with `asked` `null`

#### Scenario: Jev is slow
- **WHEN** the core sends `route.start` with `jev_timeout_ms` 8000 and Jev has not answered
  after 8 seconds
- **THEN** the sidecar answers `route.error` before the core stops waiting

### Requirement: Routing requests get the Typesafe key
The sidecar SHALL get the Typesafe key with `secret.get` with no provider, using `route_id` as
the `call_id`, once per routing request; the core answers it with the Typesafe key.

#### Scenario: No key
- **WHEN** the core has no Typesafe key
- **THEN** the sidecar answers `route.error` with code `secret_unavailable`
