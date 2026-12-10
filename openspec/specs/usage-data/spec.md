# usage-data Specification

## Purpose

Lets the team see how Mini-Me is actually used. Usage metrics — call latency, token usage,
errors — are captured locally in full regardless of Developer Mode and shared with CIP's own
ingestion service by every installation. Conversation titles and message content are shared only
for conversations created while the user had that sharing on. Syncing is atomic, durable,
attributed to the right identity, and paced to spend little on the service.

What the ingestion service itself must do is specified where it is implemented, in the `telemetry`
package of [mini-me-services](https://github.com/CENTRO-INTERNACIONAL-DE-LA-PAPA/mini-me-services).
The endpoints this app is written against are `docs/usage-data-api-contract.md`.

## Requirements

### Requirement: Every model invocation is captured, streaming or not, with a durable lifecycle
Every model invocation — whether it streams its answer or not — SHALL produce a local record at
the moment it starts, with its outcome filled in once it finishes, regardless of Developer Mode
or the sharing toggle in this spec. A record's outcome fields SHALL be filled on success, on
failure, and on cancellation; a record left without an outcome after an interruption SHALL be
resolved to a failed outcome, never left to imply the call is still in progress indefinitely.

#### Scenario: A streaming call fails
- **WHEN** a streamed model call fails, for any reason, with Developer Mode off
- **THEN** its local record is updated to `status = 'failed'` with a normalized `error_code`,
  never the raw provider error text

#### Scenario: A non-streaming call is captured too
- **WHEN** a Workflow makes a decision, asks an approval's questions, or produces a summary —
  none of which stream their answer
- **THEN** that invocation still produces a local record with the same lifecycle as a streaming
  one, its time-to-first-token left `NULL` since none applies

#### Scenario: The app is interrupted mid-call
- **WHEN** the sidecar or the app stops after a model call's record was started but before it
  finished, and the app is later reopened
- **THEN** that record is resolved to a failed outcome with a normalized interruption error code,
  and no numeric field it cannot determine is filled with a fabricated value

### Requirement: A reply can become terminal before every one of its model calls finishes
A reply reaching a terminal state SHALL NOT be assumed to mean every model call it started has
already finished. Any model-call record still unresolved at that moment SHALL be resolved to a
cancelled outcome in the same transaction that marks the reply terminal, before that reply's own
metrics are computed. A model-call outcome that arrives after its record was already resolved
this way SHALL be ignored, not applied retroactively.

#### Scenario: A parallel branch is still running when the reply is cancelled
- **WHEN** a reply is cancelled while one of its Workflow's branches still has a model call in
  progress
- **THEN** that call's record is resolved to cancelled as part of the same cancellation, and the
  reply's own metrics reflect a fully-resolved set of calls

#### Scenario: A late outcome arrives for an already-resolved call
- **WHEN** a model call's real outcome is reported after its record was already resolved because
  the reply became terminal first
- **THEN** the late report changes nothing

### Requirement: No prompt content is ever captured in a model-call record
A model-call record SHALL NOT carry the model's input messages, system prompts, tool call
arguments or results, retrieved context, file attachments, credentials, or raw provider error
bodies, under any circumstance.

#### Scenario: A call fails with a verbose provider error
- **WHEN** a model call fails and the provider's error response contains request content or
  other sensitive detail
- **THEN** the local record's `error_code` is drawn from a fixed, normalized vocabulary and never
  contains the provider's raw error text

### Requirement: A reply's own metrics are not derived from summing or picking the first call
A terminal reply's own latency, active duration, and time-to-first-visible-text SHALL be measured
against the reply itself — from when it started to when the user's own view of it reached that
point — and SHALL NOT be computed by summing its model calls' individual durations or by taking
the time-to-first-token of any single one of them.

#### Scenario: A Workflow makes a decision call before its visible answer
- **WHEN** a reply's Workflow makes one model call that produces no visible text, followed by
  another that does
- **THEN** the reply's time-to-first-visible-text reflects the second call, not the first

#### Scenario: Two Steps run in parallel
- **WHEN** a reply's Workflow runs two Trait Steps' model calls at the same time
- **THEN** the reply's own duration reflects the wall-clock time the reply took, not the sum of
  both calls' individual durations

### Requirement: Usage metrics are always shared; conversation text is decided per conversation
Usage metrics (call timings, tokens, errors, and conversation/message identifiers and status —
never a title or message text) SHALL be shared for every conversation, without a toggle. Settings
SHALL offer one toggle, "Share conversation history". Whether a conversation's title and message
text are shared SHALL be decided once, from that toggle's state at the moment the conversation is
created, and recorded with the conversation. It SHALL NOT change afterward, whatever the toggle
does later: a conversation created with the toggle off SHALL never share its text, and one
created with it on SHALL share the text of every message it ever holds. A conversation or message
record SHALL be created and synced for every conversation as the parent of its metrics, with its
title/content fields absent when the conversation does not share text.

#### Scenario: Created while the toggle is off
- **WHEN** a conversation is created while "Share conversation history" is off
- **THEN** its conversation and message records sync with identifiers, status and metrics, and
  never with its title or any message's text — even after the toggle is turned on

#### Scenario: Created while the toggle is on, then the toggle is turned off
- **WHEN** a conversation is created while "Share conversation history" is on, the toggle is
  later turned off, and the user keeps writing in that conversation
- **THEN** every message of that conversation, including the later ones, still syncs with its
  text

#### Scenario: A message's text is larger than the service accepts
- **WHEN** a message of a conversation that shares its text holds more text than one request to
  the service may carry
- **THEN** the message record and its metrics are still sent, with the text left out

### Requirement: Whether a conversation shares its text is fixed when it is created and durable
The decision SHALL be stored with the conversation in the Project's own database, so that it
survives an app restart, a closed Project, and any later change of the toggle, and so that the
sender reads it from the conversation itself — never from the toggle's current state — every time
it builds a batch. A conversation-delete operation SHALL be sent independent of it.

#### Scenario: The toggle changes while the Project is closed
- **WHEN** "Share conversation history" is turned off or on while a Project is closed, and that
  Project is reopened and drained later
- **THEN** each of its conversations syncs exactly as decided when it was created

#### Scenario: Deletion is unaffected
- **WHEN** a conversation that shared its text is deleted after the toggle was turned off
- **THEN** the delete instruction for that conversation is still sent

### Requirement: Outbox writes are atomic with the data they describe
Queuing a conversation, message, response-metric, or model-call entry for sync SHALL happen in
the same local transaction as the write that made that data terminal or otherwise sync-relevant,
never as a separate step that could run, or fail to run, after that write has already taken
effect.

#### Scenario: The app stops between a reply finishing and queuing it
- **WHEN** a reply reaches a terminal state
- **THEN** either both its terminal status and its queued sync entry exist afterward, or neither
  does — never one without the other

### Requirement: A conversation's title change is visible to sync even without a new event
Changing a conversation's title, which does not otherwise add an event to that conversation,
SHALL still advance an ordering value the sync mechanism and the remote service both use, so an
older title update can never be applied after a newer one, and a title-only change is never
invisible to sync.

#### Scenario: Title changed after a reply already synced
- **WHEN** a conversation's title changes after its most recent event was already synced
- **THEN** the title change alone is still queued and, once synced, is applied remotely
  without being mistaken for a stale or out-of-order update

### Requirement: A queued operation is owned by the telemetry identity that queued it
Every queued sync operation SHALL record the telemetry identity active at the moment it was
queued. It SHALL only ever be sent under that same identity, never under a different one that
later becomes current.

#### Scenario: A credential is replaced after some data was already synced
- **WHEN** the telemetry identity is replaced (rotated or freshly re-enrolled after a lost
  credential) after earlier data already synced and was removed from the local queue
- **THEN** that earlier data is not re-queued or re-sent under the new identity

#### Scenario: A credential is lost while operations are still queued
- **WHEN** the telemetry credential is lost and a fresh identity is registered, while operations
  queued under the old identity are still unsent
- **THEN** those operations are never sent under the new identity

### Requirement: Durable evidence that a conversation may have been shared outlives the outbox
The first time any data belonging to a conversation is queued for sync, under a given telemetry
identity, that fact SHALL be recorded durably, before the first attempt to send it, and SHALL
remain recorded even after every queued entry for that conversation has been acknowledged and
removed from the outbox.

#### Scenario: Everything was already synced and acknowledged
- **WHEN** all of a conversation's queued data was sent and acknowledged some time ago, leaving
  nothing currently in the outbox for it
- **THEN** it is still possible to determine that this conversation may have been shared, and
  under which telemetry identity

### Requirement: A conversation's owning telemetry identity is fixed for its local life
Once any data belonging to a conversation has been queued under a telemetry identity, that
identity SHALL be that conversation's owning identity for as long as the conversation exists
locally. If that identity is later replaced because its credential was permanently lost, no
further data for that same conversation SHALL be queued under the new identity — its sync SHALL
simply stop, rather than continuing under, or being transferred to, a different identity. A
conversation with no recorded owning identity SHALL be free to sync under whichever identity is
current when it first queues anything.

#### Scenario: Deleted after sharing was turned off
- **WHEN** a conversation was synced while sharing was on, sharing is later turned off, and the
  conversation is then deleted
- **THEN** a delete instruction for that conversation is still queued, under its recorded owning
  identity, and eventually sent

#### Scenario: Deleted without ever having been shared
- **WHEN** a conversation created before the installation had a telemetry identity, so nothing
  of it was ever queued, is deleted
- **THEN** no network request is made for it

#### Scenario: Owning identity lost partway through a conversation's life
- **WHEN** a conversation shared some data under one telemetry identity, which is later
  permanently lost and replaced by a fresh one, and the conversation continues to be used
  afterward
- **THEN** no further data for that conversation is queued under the new identity — not its new
  messages, and not its eventual deletion — and the conversation's data is never split or
  transferred between the two identities

#### Scenario: A brand-new conversation after re-enrollment
- **WHEN** a conversation is created for the first time after a fresh telemetry identity has
  already been registered
- **THEN** it has no prior owning identity recorded and syncs normally under the current one

### Requirement: A pending remote deletion survives the deletion of its own Project
Deleting a whole Project SHALL generate a durable remote delete instruction, preserving its
original owning telemetry identity, for every conversation any telemetry identity may have
shared — not only conversations with an already-pending delete operation — and SHALL preserve
those instructions outside the Project's own files before removing them.

#### Scenario: The Project is deleted before syncing a pending delete
- **WHEN** a conversation's delete instruction is still pending and the user deletes the whole
  Project
- **THEN** the delete instruction is preserved outside the Project's own files and is still sent
  afterward

#### Scenario: A conversation was fully synced and acknowledged before the Project is deleted
- **WHEN** a conversation's data was already fully sent and acknowledged, leaving nothing pending
  in the outbox, and the whole Project is then deleted
- **THEN** a delete instruction for that conversation is still generated from the durable
  evidence that it was ever shared, not only from whatever happened to still be queued

### Requirement: Automatic, transparent enrollment with a dedicated, self-generated credential
An installation with no telemetry identity SHALL register one with the ingestion service on its
own, as soon as a service address is configured and without any toggle being touched — usage
metrics are always shared — unless it remembers a revocation (below). Registering SHALL need no
code, account, password, CAPTCHA, or manual approval step. The credential SHALL be generated and
stored locally before the registration request is sent, so that a lost response to that request
never leaves the installation without its own credential.

#### Scenario: A fresh installation
- **WHEN** the app runs with a service address configured and has never registered
- **THEN** it generates and stores its credential, then enrolls automatically, without asking
  the user for anything, and retries on its own pace until the service answers

#### Scenario: The registration response is lost
- **WHEN** the registration request reaches the service and is recorded, but the app never
  receives the response
- **THEN** retrying registration with the same locally-held credential succeeds without creating
  a second identity or losing the credential

### Requirement: A definitively lost credential self-heals without reclaiming old data
If the locally stored credential is lost — distinct from a temporary local error, a network
error, or a credential the service revoked — and at least one consent tier is still on, the app
SHALL automatically register a new telemetry identity and resume syncing under it. The new
identity SHALL NOT inherit, backfill, or gain the ability to delete or retrieve the previous
identity's already-synced or still-queued data.

#### Scenario: Keychain wiped
- **WHEN** the stored telemetry credential is gone and at least one consent tier is still on
- **THEN** the app registers a fresh telemetry identity and new data syncs under it, without
  altering, reclaiming, or deleting anything synced — or still queued — under the old identity

### Requirement: A revoked credential does not trigger automatic re-enrollment
If the service reports that an installation's credential has been revoked, the app SHALL NOT
automatically register a new telemetry identity in response. Automatic re-enrollment SHALL only
ever be triggered by a definitively lost local credential, never by the service's refusal of a
credential that is still present locally. Sharing SHALL resume only after an explicit user action.

#### Scenario: A still-present credential is revoked server-side
- **WHEN** the app presents a credential that is still stored locally, and the service reports it
  as revoked
- **THEN** the app does not generate or register a new identity on its own, and sync for that
  installation stops until the user explicitly turns the conversation-history toggle off and
  back on

### Requirement: Administrative revocation cannot be bypassed by the official client's own consent toggle
The service tells the client which of the two a revocation was — the installation's own, or an
administrative action's (`docs/usage-data-api-contract.md`). The official client SHALL remember, durably, when its own identity was revoked administratively — distinct from
when it revoked itself — and SHALL NOT mint or register a new telemetry identity in response to
turning the conversation-history toggle off and back on while that administrative revocation is
remembered. Resuming sharing for that installation after an administrative revocation SHALL
require something other than the ordinary toggle action.

#### Scenario: The client revokes its own credential
- **WHEN** the app itself requests revocation of its own credential (a deliberate "stop sharing"
  action)
- **THEN** turning the conversation-history toggle off and back on afterward registers a fresh
  identity and resumes sharing normally, as an ordinary lost-credential recovery would

#### Scenario: An administrative action revokes the credential
- **WHEN** the installation's credential is revoked by an action the client itself did not
  request, and the client later learns this
- **THEN** the client does not register a new identity merely from turning the
  conversation-history toggle off and back on, and this remains true across an app restart

### Requirement: A queued operation leaves the outbox only once it is acknowledged
The app SHALL remove a queued entry from its local outbox only once the service acknowledges that
entry's own operation id, and SHALL keep it queued otherwise. An operation the service reports as
safely skipped — its conversation tombstoned, or its update stale — SHALL be dequeued exactly like
an applied one, since resending it would change nothing. The service applies a batch in one
transaction and acknowledges only after that transaction commits, so a batch resent because its
response was lost cannot duplicate what the first one stored.

#### Scenario: A network error during ingest
- **WHEN** an ingest request fails before a response is received
- **THEN** its entries remain queued locally and are retried

#### Scenario: A skipped operation is still dequeued
- **WHEN** an operation is skipped because its conversation is already tombstoned
- **THEN** it is acknowledged and removed from the local outbox, not retried forever

### Requirement: Syncing is paced to spend little on the service
The app SHALL offer what its queues hold at most once every five minutes per Project, SHALL make
no request while nothing is queued, and SHALL keep what it could not send queued rather than
retrying within the same pass.

#### Scenario: Nothing to send
- **WHEN** no operation is queued in any open Project
- **THEN** no request is made to the service

#### Scenario: A busy conversation
- **WHEN** a user sends several messages within a few minutes
- **THEN** they reach the service in one request per five-minute pass, not one per message
