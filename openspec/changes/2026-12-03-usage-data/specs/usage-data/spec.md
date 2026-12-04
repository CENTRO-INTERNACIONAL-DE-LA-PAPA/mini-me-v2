# Spec Delta

## Purpose

Lets the team see how Mini-Me is actually used — call latency, token usage, errors, and
(separately, by explicit opt-in) conversation titles and message content — captured locally in
full regardless of Developer Mode, and optionally synced to CIP's own ingestion service under the
user's control, atomically, durably, and attributed to the right identity.

## ADDED Requirements

### Requirement: Every model invocation is captured, streaming or not, with a durable lifecycle
Every model invocation — whether it streams its answer or not — SHALL produce a local record at
the moment it starts, with its outcome filled in once it finishes, regardless of Developer Mode
or either consent toggle in this spec. A record's outcome fields SHALL be filled on success, on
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

### Requirement: Two independent, separately-revocable consent tiers
Settings SHALL offer two toggles: "Share usage metrics" (technical telemetry: call timings,
tokens, errors, and conversation/message identifiers and status — never title or content;
default on) and "Share conversation history" (conversation titles and message content; default
off). Turning one off SHALL NOT affect the other. Turning either one on, independent of the
other, SHALL be sufficient to enroll and begin syncing the data that tier covers. A conversation
or message record required as the foreign-key parent of metrics data SHALL be created and synced
even while "Share conversation history" is off, with its title/content fields absent.

#### Scenario: Metrics shared, history not
- **WHEN** "Share usage metrics" is on and "Share conversation history" is off
- **THEN** synced data includes call/timing/error records and conversation/message identifiers,
  and never includes a conversation's title or a message's content

#### Scenario: History shared, metrics not
- **WHEN** "Share conversation history" is on and "Share usage metrics" is off
- **THEN** conversation titles and message content sync, and no `response_metrics` or
  `model_calls` record is ever queued or sent

#### Scenario: History turned off after being on
- **WHEN** "Share conversation history" is turned off
- **THEN** no title or content data already queued but not yet sent SHALL transmit afterward,
  and no previously-synced title or content is backfilled or re-sent when it is turned on again

### Requirement: Eligibility to send is fixed when data is queued, not re-decided at send time — symmetrically for both tiers
Whether a queued operation is eligible to send — a conversation/message's title/content under
"Share conversation history", or a `response_metrics`/`model_calls` entry's existence at all under
"Share usage metrics" — SHALL be determined by whether the relevant tier was on at the moment it
was queued, not by whatever that tier's toggle happens to be when the operation is actually sent.
Turning either tier off SHALL immediately and permanently invalidate eligibility for everything
already queued under it, such that turning that tier back on afterward SHALL NOT restore
eligibility for data queued before it was turned off. This invalidation SHALL be durable: it
SHALL survive an app restart, and SHALL apply to a Project that was closed at the time the tier
was turned off, exactly as it applies to one left open. Whether a queued operation is sent **at
all** SHALL still depend on whether any tier currently authorizes it; an operation no tier
currently authorizes SHALL be discarded unsent, not held indefinitely. A conversation-delete
operation SHALL be exempt from all of this — it SHALL be sent independent of either tier's current
or historical state, never invalidated and never gated by it.

#### Scenario: Queued while history was off, then history is turned on
- **WHEN** a conversation/message row is queued while "Share conversation history" is off (because
  "Share usage metrics" alone justified queuing it) and "Share conversation history" is later
  turned on before that row is sent
- **THEN** the row sends without its title/content, since eligibility was fixed at the moment it
  was queued, not re-granted by the later toggle

#### Scenario: History is turned off after something was queued with it on
- **WHEN** "Share conversation history" is on when a message is queued, then turned off before
  that message is actually sent
- **THEN** the message's content is not sent, even though it was authorized at the time it was
  queued

#### Scenario: Metrics is turned off after a model-call record was queued
- **WHEN** "Share usage metrics" is on when a `model_calls` entry is queued, then turned off
  before that entry is actually sent
- **THEN** the entry is discarded unsent, even though it was authorized at the time it was queued,
  symmetrically with how history-gated content is withheld

#### Scenario: An off/on cycle does not revive stale eligibility, for either tier
- **WHEN** either tier is turned off, then back on, while an operation queued during an earlier
  "on" period for that same tier is still unsent
- **THEN** that operation's eligibility under that tier is still not restored — the off
  transition permanently invalidated it, and turning the toggle on again starts fresh only for
  newly-queued data

#### Scenario: Invalidation applies to a Project that was closed at the time
- **WHEN** a tier is turned off while a Project holding operations queued under that tier is
  closed, and that Project is reopened and drained later, without ever having been open at the
  moment the toggle changed
- **THEN** those operations are invalidated exactly as if the Project had been open throughout

#### Scenario: Deletion is unaffected
- **WHEN** both tiers are off, and have been off since before a conversation was deleted
- **THEN** the delete instruction for that conversation is still sent, unaffected by either tier's
  state now or at any point in the past

### Requirement: The server enforces both consent tiers independently, not only the client and not only history
The ingestion service SHALL hold its own record of each installation's current consent for
**both** tiers and SHALL reject or drop data belonging to either tier for any installation whose
record shows that tier off, independent of what a given request contains: title/content when
conversation-history consent is off, and `response_metrics`/`model_calls` entries entirely when
usage-metrics consent is off. Consent updates SHALL be authenticated and versioned, so a delayed
or out-of-order update cannot silently overwrite a newer one.

#### Scenario: A client bug sends content anyway
- **WHEN** an ingest request includes a conversation title or message content for an installation
  whose conversation-history consent is off
- **THEN** the server does not store that title or content, and the rest of the request's
  otherwise-valid data is still accepted

#### Scenario: A client bug sends metrics anyway
- **WHEN** an ingest request includes a `response_metrics` or `model_calls` entry for an
  installation whose usage-metrics consent is off
- **THEN** the server does not store that entry, and the rest of the request's otherwise-valid
  data is still accepted

#### Scenario: A stale consent update arrives late
- **WHEN** a consent-update request names a revision that is not the installation's current
  revision
- **THEN** the update is refused and the installation's consent is unchanged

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
- **WHEN** a conversation that was never queued for sync is deleted, and no consent toggle has
  ever been on
- **THEN** no enrollment happens and no network request is made for it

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
Turning on either consent tier for the first time SHALL automatically register a new, dedicated
telemetry identity with the ingestion service, with no code, account, password, CAPTCHA, or
manual approval step. The credential SHALL be generated and stored locally before the
registration request is sent, so that a lost response to that request never leaves the
installation without its own credential.

#### Scenario: First time on
- **WHEN** a user turns on either consent toggle for the first time
- **THEN** the app generates and stores its credential, then enrolls automatically, without
  asking the user for anything

#### Scenario: The registration response is lost
- **WHEN** the registration request reaches the service and is recorded, but the app never
  receives the response
- **THEN** retrying registration with the same locally-held credential succeeds without creating
  a second identity or losing the credential

### Requirement: Re-registering an active identity with a different credential is refused
The ingestion service SHALL refuse to accept a different credential for a telemetry identity
that already has one and is not revoked, so a second party cannot silently replace an existing
installation's credential. A retry presenting the same credential as an already-registered
identity SHALL succeed without error.

#### Scenario: A different credential is presented for an existing identity
- **WHEN** a registration request names a telemetry identity that already has an active
  credential, and presents a different one
- **THEN** the service refuses and the existing credential still authenticates afterward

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
  installation stops until the user explicitly turns a consent toggle off and back on

### Requirement: Administrative revocation cannot be bypassed by the official client's own consent toggle
The service SHALL distinguish, in its own record and in what it tells the client, between an
installation revoking its own credential and one revoked by an administrative action. The official
client SHALL remember, durably, when its own identity was revoked administratively — distinct from
when it revoked itself — and SHALL NOT mint or register a new telemetry identity in response to
turning a consent toggle off and back on while that administrative revocation is remembered.
Resuming sharing for that installation after an administrative revocation SHALL require something
other than the ordinary consent-toggle action.

#### Scenario: The client revokes its own credential
- **WHEN** the app itself requests revocation of its own credential (a deliberate "stop sharing"
  action)
- **THEN** turning a consent toggle off and back on afterward registers a fresh identity and
  resumes sharing normally, as an ordinary lost-credential recovery would

#### Scenario: An administrative action revokes the credential
- **WHEN** the installation's credential is revoked by an action the client itself did not
  request, and the client later learns this
- **THEN** the client does not register a new identity merely from turning a consent toggle off
  and back on, and this remains true across an app restart

### Requirement: Idempotent, commit-acknowledged ingestion, tracked by operation id
An ingest batch SHALL be applied in one transaction. A repeated or retried batch SHALL NOT create
duplicate records. The service SHALL acknowledge accepted and safely-skipped operations, by their
own operation id, only after its transaction commits; the client SHALL remove a queued entry from
its local outbox only once its operation id is acknowledged, and SHALL retry it otherwise. An
operation safely skipped because its target is tombstoned or stale SHALL be acknowledged the same
as one applied, since resending it would change nothing.

#### Scenario: A batch is sent twice
- **WHEN** the same ingest batch is sent twice, because the first response was lost
- **THEN** the data exists exactly once afterward

#### Scenario: A network error during ingest
- **WHEN** an ingest request fails before a response is received
- **THEN** its entries remain queued locally and are retried

#### Scenario: A skipped operation is still dequeued
- **WHEN** an operation is skipped because its conversation is already tombstoned
- **THEN** it is acknowledged and removed from the local outbox, not retried forever

### Requirement: Concurrent operations on the same conversation are serialized
Two ingestion requests that touch the same conversation, whether or not it exists yet, SHALL be
prevented from interleaving in a way that lets a delete and an upsert for it race past each
other's consistency checks. When a single request touches more than one conversation, the order
in which it serializes against other concurrent requests for each of them SHALL be the same
regardless of the order those conversations happen to appear within any given request, so that two
requests sharing multiple conversations can never deadlock against each other.

#### Scenario: A delete and an upsert for the same conversation arrive as separate requests
- **WHEN** one request deletes a conversation at nearly the same time a separate request upserts
  data for it
- **THEN** the two are resolved one after the other, never interleaved, and the conversation ends
  up deleted, not resurrected

#### Scenario: Two batches share two conversations in opposite orders
- **WHEN** one request's batch touches conversations X and Y in that order, and a concurrent
  request's batch touches the same two in the order Y then X
- **THEN** neither request is left waiting on the other indefinitely

### Requirement: Out-of-order conversation updates are rejected
A conversation upsert carrying an ordering value no greater than what is already stored SHALL be
rejected, so a delayed or out-of-order retry — including one caused only by a title change that
adds no new event — cannot overwrite newer data with older data.

#### Scenario: A stale retry arrives late
- **WHEN** an older conversation update arrives after a newer one was already accepted
- **THEN** the older update does not change the stored conversation

### Requirement: Deleted conversations are retained, then purged, with races prevented
An accepted delete SHALL immediately exclude the conversation and its dependent data from
ordinary queries and SHALL record a permanent tombstone in the same transaction as the delete.
This SHALL be a soft delete only — the conversation and its dependent data SHALL remain physically
present, not removed, for the whole retention period; only the scheduled purge or an
administrative immediate-erasure action SHALL ever physically remove them. The service SHALL
reject any later upsert for that conversation both before and after its retained data is purged.
Retained data SHALL be permanently purged after a configurable retention period (30 days by
default), leaving only the tombstone, with every dependent row removed as part of that same purge.
A repeated delete request SHALL NOT extend the retention period.

#### Scenario: Retained data stays physically present but hidden from ordinary queries
- **WHEN** a conversation is deleted and its retention period has not yet elapsed
- **THEN** the conversation, its messages, its model calls, and its response metrics all still
  physically exist in the database, while any query that excludes deleted conversations the
  ordinary way returns none of them

#### Scenario: Late upsert before purge
- **WHEN** an upsert for an already-deleted conversation arrives before its retained data is
  purged
- **THEN** the upsert is rejected and no data for that conversation reappears

#### Scenario: Late upsert after purge
- **WHEN** an upsert for a conversation arrives after its retention period has elapsed and its
  data was purged
- **THEN** the upsert is still rejected, checked against the permanent tombstone

#### Scenario: Purging removes every dependent row
- **WHEN** a conversation's retention period elapses
- **THEN** its messages, response metrics, and model calls are all removed along with it, leaving
  only its tombstone

### Requirement: Rate limits and quotas bound abuse, including in aggregate
Enrollment and ingestion SHALL be rate-limited per installation and per source IP, and ingestion
SHALL be bounded by a per-installation daily quota, a per-batch size/payload-size limit, and a
limit on the aggregate rate across all installations. A request exceeding a limit SHALL be
refused without being partially applied.

#### Scenario: Batch too large
- **WHEN** an ingest batch exceeds the configured size or payload limit
- **THEN** the service refuses the entire batch and nothing in it is stored

### Requirement: No credential or sensitive content in logs
Service logs SHALL NOT contain a bearer token, a full request body, or raw database error detail
that could echo back submitted values.

#### Scenario: A request fails validation
- **WHEN** an ingest request is rejected for a validation error
- **THEN** the logged record names the error class but not the request's content
