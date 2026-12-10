# conversations Specification

## Purpose

Defines Conversations inside a Project: the message model, the events that create and update
messages, how replies stream into a single message, cancellation, reactions and Text
Components.

## Requirements

### Requirement: Create and list Conversations
The user SHALL be able to create a Conversation inside an open Project. A new Conversation
SHALL be titled "New conversation". The Conversation list SHALL be ordered by most recent
activity first.

#### Scenario: Create a Conversation
- **WHEN** the user creates a Conversation in a Project
- **THEN** it appears at the top of that Project's Conversation list, titled
  "New conversation", with no messages

#### Scenario: Activity reorders the list
- **WHEN** a message is sent in an older Conversation
- **THEN** that Conversation moves to the top of the list

### Requirement: A Conversation's status
The Rust core SHALL give each Conversation in a Project's Conversation list a status taken from
its latest reply:
- `running`, with the reply's Mini-Me (its ID and name), while that reply's run is in flight, as
  the report of running replies defines it;
- `needs_approval`, with the reply's Mini-Me, while the reply is paused at an approval;
- no status in every other case, including a reply that completed, failed or was cancelled, a
  Conversation with no reply, and a reply whose Mini-Me has not been chosen yet.

A paused reply's status SHALL be read from what the core stores for it, so it is still given
after the app restarts. Computing the status SHALL NOT change any Project file.

#### Scenario: A running reply
- **WHEN** Researcher's reply in "Literature" is running *Find Papers*
- **THEN** the list gives "Literature" the status `running` with Researcher

#### Scenario: A reply paused at an approval
- **WHEN** Investigator's reply in "Trial design" pauses at its approval
- **THEN** the list gives "Trial design" the status `needs_approval` with Investigator

#### Scenario: Still paused after a restart
- **WHEN** the app is restarted while a reply waits for an approval
- **THEN** the list still gives that Conversation the status `needs_approval`

#### Scenario: A reply that ended
- **WHEN** the latest reply of a Conversation completed, failed or was cancelled
- **THEN** the list gives that Conversation no status

### Requirement: The sidebar shows each Conversation's status
While a Project is open, the sidebar's Conversation list SHALL show a Conversation's status
under its title in place of its last-activity time: the avatar of the status's Mini-Me, then
"Running" or "Needs your approval", in that Mini-Me's colours. A Conversation with no status
SHALL show its last-activity time. A Mini-Me the library no longer holds SHALL be shown with a
neutral avatar. The list SHALL be reloaded each time the running replies change, so a status
appears, changes and clears as the reply runs, pauses, resumes and ends. No Step number, failed
or stopped state, or unread count SHALL be shown.

#### Scenario: A reply starts
- **WHEN** the user sends a message and Researcher's run starts
- **THEN** the Conversation's row shows Researcher's avatar and "Running" in place of the time

#### Scenario: A reply pauses and is approved
- **WHEN** Investigator's reply pauses at its approval, and later the user approves it
- **THEN** the row shows "Needs your approval" with Investigator's avatar while it waits, and
  "Running" again once the run resumes

#### Scenario: A reply finishes
- **WHEN** a running reply completes
- **THEN** the row shows the Conversation's last-activity time again

#### Scenario: Knowing who works without opening
- **WHEN** two Conversations have running replies from different Mini-Mes
- **THEN** each row shows its own Mini-Me's avatar, so the user can tell them apart without
  opening either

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

### Requirement: Message events
Message changes SHALL use these event types and payloads:
- `message.created`: `{ message }`, the full message as defined in Message model.
- `message.delta`: `{ message_id, text }`, appended to the message's content.
- `message.progress`: `{ message_id, label, fraction }`, what the reply's producer is doing:
  `label` is short text and `fraction` a number from 0 to 1, or `null` when unknown.
- `message.paused`: `{ message_id }`, a streaming reply now waits for an approval.
- `message.resumed`: `{ message_id }`, a paused reply streams again.
- `message.completed`: `{ message_id, content }`, the final full content.
- `message.failed`: `{ message_id, error: { code, message } }`.
- `message.cancelled`: `{ message_id }`.

#### Scenario: Delta appends text
- **WHEN** a `streaming` message with content "Hel" receives `message.delta` with text "lo"
- **THEN** its content is "Hello"

#### Scenario: Completion sets final content
- **WHEN** a message receives `message.completed`
- **THEN** its status is `complete` and its content equals the payload's `content`

#### Scenario: Progress does not change content
- **WHEN** a `streaming` message receives `message.progress`
- **THEN** its content and status are unchanged

#### Scenario: Pause and resume
- **WHEN** a `streaming` reply receives `message.paused`, then `message.resumed`
- **THEN** its status is `paused`, then `streaming`, and its content is unchanged

### Requirement: Send a message
The user SHALL be able to send a message with non-empty text, optional attachments and
optional Text Components. Sending SHALL persist a `message.created` event with
`author.kind` `user`, the local user ID and status `complete`. Sending SHALL be refused with
error code `sidecar_unavailable`, persisting nothing, while the sidecar is not `ready`.

#### Scenario: Message appears after sending
- **WHEN** the user sends "What causes late blight?"
- **THEN** the message appears in the Conversation and remains there after a restart

#### Scenario: Empty message
- **WHEN** the user tries to send a message whose text is empty or only whitespace
- **THEN** nothing is sent

#### Scenario: Sidecar not ready
- **WHEN** the sidecar is `starting`, `restarting`, `stopped` or `incompatible`
- **THEN** the composer shows that Mini-Me cannot answer yet, sending is not possible, and a
  send that still reaches the core is refused with `sidecar_unavailable` and persists nothing

### Requirement: Messages cannot be edited
The app SHALL NOT offer any way to edit or delete a sent message. To correct a message the
user stops the reply in progress and sends a new message.

#### Scenario: No edit action
- **WHEN** the user views any sent message
- **THEN** no edit or delete action is available for it

### Requirement: Replies stream into a single message
Each reply to a user message SHALL be one message, created with status `streaming` and
`reply_to` set to the user message, then updated by `message.delta` events and finished by
exactly one of `message.completed`, `message.failed` or `message.cancelled`. Files produced
for the reply SHALL be added to that same message with `attachment.added`.

#### Scenario: Streaming reply
- **WHEN** a reply is produced for a user message
- **THEN** the UI shows a single reply message whose text grows as deltas arrive
- **AND** the message shows as complete when `message.completed` arrives

#### Scenario: No further updates after a final event
- **WHEN** a reply has received `message.completed`, `message.failed` or `message.cancelled`
- **THEN** no further `message.delta` or final event is persisted for it

### Requirement: One reply at a time
While a reply in a Conversation is `streaming` or `paused`, sending another message in
that Conversation SHALL be rejected, and the UI SHALL offer to stop the reply instead.

#### Scenario: Sending during a reply
- **WHEN** a reply is streaming and the user tries to send another message
- **THEN** the message is not sent and the user can stop the reply

#### Scenario: Sending while a reply waits for approval
- **WHEN** a reply is `paused` and the user tries to send another message
- **THEN** the message is not sent, and the user can answer the approval or stop the reply

### Requirement: Stop a reply
The user SHALL be able to stop a streaming or paused reply. Stopping SHALL end the reply
with a `message.cancelled` event, keeping the text received so far, and SHALL cancel the
Mini-Me run producing it, or delete the saved state of a paused run.

#### Scenario: User stops a reply
- **WHEN** the user stops a reply that has received "The main cause"
- **THEN** a `message.cancelled` event is persisted, no more deltas arrive, and the reply
  shows "The main cause" marked as stopped

#### Scenario: Trait call is cancelled
- **WHEN** the user stops a streaming reply
- **THEN** the core sends `run.cancel` for the reply's Mini-Me run, which cancels its running
  Trait calls

#### Scenario: Stopping a paused reply
- **WHEN** the user stops a paused reply
- **THEN** the reply is cancelled, its approval can no longer be answered, and its saved run
  state is deleted

### Requirement: Interrupted replies are marked failed
When a Project is opened, any reply still `streaming` from a previous session SHALL be ended
with a `message.failed` event whose error code is `interrupted`. A `paused` reply SHALL stay
paused.

#### Scenario: App closed during a reply
- **WHEN** the app is closed while a reply is streaming and the Project is opened again
- **THEN** that reply shows as failed with the text received before closing

#### Scenario: App closed while a reply is paused
- **WHEN** the app is closed while a reply waits for an approval and the Project is opened
  again
- **THEN** the reply is still paused and its approval can be answered

### Requirement: Reactions
Reactions SHALL use `reaction.added` and `reaction.removed` events with payload
`{ message_id, emoji, by: { kind, id } }`. The same author SHALL have at most one reaction
with a given emoji on a given message. The UI SHALL NOT offer the user any way to add or
remove a reaction; reactions come from Mini-Mes. The UI SHALL show a message's reactions
overlaid on a corner of the message, taking no space in the layout.

#### Scenario: Toggle a reaction
- **WHEN** an author adds 👍 to a message and then removes it
- **THEN** a `reaction.added` and then a `reaction.removed` event are persisted and the
  message shows no 👍 reaction

#### Scenario: Duplicate reaction
- **WHEN** an author adds 👍 to a message that already has their 👍
- **THEN** no new event is persisted

#### Scenario: No reaction controls
- **WHEN** the user views any message
- **THEN** no control to add or remove a reaction is shown

#### Scenario: Reactions do not move the layout
- **WHEN** Scribe adds 👍 to the user's message
- **THEN** the 👍 appears on a corner of that message and no message moves

### Requirement: Text Components reference Assets
A message's Text Components SHALL each be `{ kind, id, label, start, end }`, where `kind` is
`asset`, `mini_me` or `component`, `id` is an Asset ID in the same Project, a Mini-Me ID or
the ID of a `table` or `chart` Interactive Component in the same Conversation, `label` is
the text shown and `start`/`end` are the positions of the reference within the message
content. Messages with unknown `kind`s, unknown Asset, Mini-Me or component IDs, or positions
outside the content SHALL be rejected. The `message.created` event carries these Text
Components in its `message` payload.

#### Scenario: Referencing an Asset with #
- **WHEN** the user types `#`, picks an Asset from the Project and sends the message
- **THEN** the sent message shows the reference as a chip and carries the Asset's ID

#### Scenario: Reference to a missing Asset
- **WHEN** a message is sent with a Text Component whose Asset ID does not exist in the
  Project
- **THEN** the message is rejected and nothing is persisted

#### Scenario: Mentioning a Mini-Me with @
- **WHEN** the user types `@`, picks Scribe and sends the message
- **THEN** the sent message shows "@Scribe" as a chip and carries a `mini_me` Text Component
  with Scribe's ID

#### Scenario: Mention of an unknown Mini-Me
- **WHEN** a message is sent with a `mini_me` Text Component whose ID is not a known Mini-Me
- **THEN** the message is rejected and nothing is persisted

#### Scenario: Referencing a table with $
- **WHEN** the user references the table `field-trial-cleaned` and sends the message
- **THEN** the sent message carries a `component` Text Component with the table component's
  ID

#### Scenario: Component of another Conversation
- **WHEN** a message is sent with a `component` Text Component whose ID is a table component
  of another Conversation
- **THEN** the message is rejected and nothing is persisted

### Requirement: Replies are produced by Trait calls
For each sent user message, the Rust core SHALL pick the answering Mini-Me as routing
defines, start one Mini-Me run of that Mini-Me's Workflow, and create its reply with author
`{ kind: "mini_me", id: <Mini-Me ID> }`. The run's input is `{ text }`, the message content
with its Mini-Me mentions removed and surrounding whitespace trimmed.

#### Scenario: Mentioned Mini-Me answers
- **WHEN** the user sends "@Assistant what is late blight?"
- **THEN** a reply by the Assistant Mini-Me streams and completes

#### Scenario: Mention text is not part of the input
- **WHEN** the user sends "@Assistant late blight spreads"
- **THEN** the Assistant's run has the input `{ "text": "late blight spreads" }`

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

### Requirement: Reply progress is shown
While a reply is `streaming`, the UI SHALL show the label (and the fraction, when not `null`)
of its latest `message.progress` event, and SHALL stop showing it once the reply has ended.

#### Scenario: Progress then completion
- **WHEN** a streaming reply receives `message.progress` with label "Reading field-trial.csv"
  and then `message.completed`
- **THEN** the UI shows "Reading field-trial.csv" while streaming and no progress afterwards

### Requirement: Replies fail when the sidecar stops
When the sidecar stops while replies are streaming, the Rust core SHALL end each of them with
`message.failed`, error code `sidecar_stopped`, keeping the text received so far. The runs
SHALL NOT be retried automatically. Paused replies SHALL stay paused.

#### Scenario: Sidecar crash during a reply
- **WHEN** the sidecar process is killed while a reply is streaming
- **THEN** the reply shows as failed with code `sidecar_stopped` and its text so far, and
  after the sidecar is ready again the user can send a new message

#### Scenario: Sidecar restart while a reply is paused
- **WHEN** the sidecar restarts while a reply waits for an approval
- **THEN** the reply stays paused, and approving it once the sidecar is ready resumes the run

### Requirement: Renaming a Conversation
Each Conversation SHALL have a "…" menu with Rename, in its sidebar row and in its header. Renaming
SHALL set its title, trimmed and not empty, which the sidebar and the header then show. It SHALL be
stored in the Project's database without events.

#### Scenario: Rename
- **WHEN** the user renames "New conversation" to "Yield by altitude"
- **THEN** the sidebar and the header show "Yield by altitude"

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

### Requirement: Naming a Conversation from its first message
When the first message of a Conversation with the default title is sent, the core SHALL ask the AI
model chosen in Settings for a short title for its subject, without waiting for the reply, and set it
only if the Conversation still has the default title. It SHALL set a title once. With no AI model set, no key, or a model that cannot
answer, the title SHALL stay and nothing SHALL fail.

#### Scenario: A new Conversation
- **WHEN** the user asks to translate a greeting
- **THEN** within a few seconds, usually while the reply is still being written, the sidebar and the header show a title that describes the task, not the greeting's words

#### Scenario: A renamed Conversation
- **WHEN** the user renamed the Conversation before the title arrived
- **THEN** the user's title stays

#### Scenario: Later messages
- **WHEN** a second message is sent in a Conversation that kept the default title
- **THEN** it is not named from that message

#### Scenario: No AI key
- **WHEN** no AI model or key is set and the first message is sent
- **THEN** the default title stays and nothing fails
