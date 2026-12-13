## MODIFIED Requirements

### Requirement: Message model
A message SHALL have an `id` (UUIDv7), an `author` (`kind` of `user`, `mini_me` or `system`,
and an `id`), `content` (text), a `status` (`streaming`, `paused`, `complete`, `failed` or
`cancelled`), an optional `reply_to` message ID, a list of attachments (each an Asset
reference: `id`, `name`, `media_type`, `size_bytes`), a list of Text Components, a list
of Interactive Components (each `{ id, kind, version, data, text, answer }`, with `answer`
`null` until answered) and a list of Steps (each `{ step_id, type, name, output, done }`).
Each opened or replayed message view SHALL also hold its ordered list of logic entries
(`{ kind, text, correction?, component_ids, step_index? }`), empty until `logic.added` events
add to it. A message's state SHALL be fully determined by the events of its Conversation. The
UI SHALL show each message with the time it was created, its `message.created` event's `ts`:
under a user message, and next to the name in a reply's header.

#### Scenario: Rebuilding from events
- **WHEN** the app replays a Conversation's events from sequence 1
- **THEN** every message's content, status, attachments, Text Components, Interactive
  Components, Steps, logic entries and reactions match what the user saw before

#### Scenario: Opening from stored messages matches a replay
- **WHEN** the app opens a Conversation from its stored messages
- **THEN** every message's creation time, content, status, attachments, Text Components,
  Interactive Components, Steps, logic entries, reactions, failure and progress equal what
  replaying the Conversation's events from sequence 1 gives

#### Scenario: Message without components
- **WHEN** a message is created
- **THEN** its list of Interactive Components is empty until `component.added` events add
  to it

#### Scenario: Message without logic
- **WHEN** a message is created
- **THEN** its list of logic entries is empty until `logic.added` events add to it

#### Scenario: Steps of a reply
- **WHEN** a reply receives `step.started` for *Scout*, then `step.completed` for it
- **THEN** its Steps hold one entry for *Scout*, done, with *Scout*'s output

### Requirement: Trait call outcomes map to message events
The Rust core SHALL persist a reply's events from its run's frames: `run.delta` as
`message.delta`, `run.progress` as `message.progress`, `run.logic` as `logic.added`,
`step.started` and `step.completed` as the Step events, `run.paused` as `message.paused`,
`run.done` as `message.completed`, `run.error` as `message.failed` with the same `code` and
`message`, and `run.cancelled` as `message.cancelled` when the reply is still streaming.

#### Scenario: Trait error
- **WHEN** the reply's run ends with `run.error` code `trait_error`
- **THEN** the reply ends with `message.failed` carrying code `trait_error` and the text
  received so far

#### Scenario: Trait logic frame
- **WHEN** a streaming reply's run sends `run.logic` with `kind` `"action"` and `text`
  `"Read field_trial.csv (240 rows, 12 columns)"`
- **THEN** the core persists a `logic.added` event for that reply in sequence order

### Requirement: Deleting a Conversation
The same menu SHALL offer Delete. After confirmation, deleting SHALL stop its running reply
and remove the Conversation with its messages, events, reactions, components, Steps and logic
entries. Files its replies saved SHALL stay in the Project.

#### Scenario: Delete
- **WHEN** the user confirms deleting a Conversation whose replies recorded logic entries
- **THEN** it is gone from the sidebar, its messages, events and logic entries are removed
  without a foreign-key error, and its saved files remain in Files

#### Scenario: Asking first
- **WHEN** the user picks Delete
- **THEN** a confirmation appears, and nothing is removed until it is accepted
