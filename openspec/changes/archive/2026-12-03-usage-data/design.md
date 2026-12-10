# Design

The complete DDL and API contract are in `design/local-schema.sql`, the service's migrations (in
the service's own repository), and `design/api-contract.md`. Both schemas have been **executed**, not
only described — the local one against an in-process SQLite database (Node's built-in
`node:sqlite`), the remote one against a disposable Neon branch (`schema-validation-test`,
`br-lucky-resonance-bef9nwrf`, forked off the real `mini-me-telemetry` project so it starts from
the same empty state, never touching `main`) — see "Validation" below for what was run and what
it proved. This revision corrects a second review pass; it does not revisit the architecture
already approved (Neon Functions, TypeScript/Hono/pg, SQLite as the operational source of truth
with PostgreSQL for analytics, anonymous enrollment with a separate telemetry identity, a
transactional outbox, soft-delete retention).

**Revision of 2026-12-07: text sharing decided per conversation, usage metrics always shared.**
The two consent tiers, their per-tier generation counters stamped onto every outbox row, the
`POST /v1/consent` reconciliation and the "send deletions only until the service knows the
consent" rule are replaced by one decision recorded on each conversation when it is created
(§6). It also sets the pace of syncing to spend as little of Neon's free plan as possible
(§ "Neon quota"). Sections that describe the removed machinery are marked where they stand;
they are kept as the record of what was executed and validated at the time.

## Context

Verified directly against `origin/dev` at `ff420a4`: `SIDECAR_PROTOCOL`/`PROTOCOL` is `23`
(`src-tauri/src/sidecar/link.rs:15`, `sidecar/src/mini_me_sidecar/link.py:11`), so this change's
protocol bump is **23 → 24**. `SCHEMA_VERSION` is `15` (`projects/db.rs:9`); this change's local
migration is **15 → 16**. The prompt-based Trait adapter is split: the tool-calling loop is
`model_chat.converse` (`sidecar/src/mini_me_sidecar/adapters/model_chat.py:117`), `tool_rounds_used`
is raised at `model_chat.py:144`, the per-round answer loop is `model_chat._answer`
(`model_chat.py:193`), `provider_refused`/`provider_empty` at `model_chat.py:227,238,244`.
`sidecar/src/mini_me_sidecar/debug.py` (`on_llm_error` at `:179`) and
`sidecar/src/mini_me_sidecar/adapters/providers.py` (`stream()` at `:69`, `chat_model()`'s
`debug.callbacks(model)` attachment at `:93`, the non-streaming
`structured_arguments`/`structured_answer`/`ask_arguments`/`ask_structured` at `:134-171`) are
unchanged from the prior review.

`ProjectState::persist_all` (`src-tauri/src/projects/store.rs:193-249`) takes an `also: impl
FnOnce(&Transaction<'_>) -> AppResult<()>` closure run inside the same transaction as the
event(s) it stores, before commit. `answer_approval` (`conversations.rs:658-695`) and
`stop_reply` (`conversations.rs:696-707`) already use it. `persist` itself is
`persist_all(id, vec![kind], |_| Ok(()))` (`store.rs:187-189`). `complete_reply`
(`conversations.rs:430-439`), `fail_locked` (`conversations.rs:448-462`, used by both
`fail_reply` and `recover_interrupted` at `conversations.rs:744-753`), and `cancel_reply` (via
`reply_event`, `conversations.rs:267-272`) call the single-event `persist` today — this revision
moves them onto `persist_all` directly (§ "Transactional outbox mechanics").
`conversations::rename`/`set_title_if_default` (`conversations.rs:83-93,151-161`) update `title`
with a direct `conn.execute("UPDATE conversations SET title = ...")`, outside
`persist`/`persist_all`, never bumping `last_seq` — the reason this design adds `sync_rev`.
`conversations::create`/`insert` (`conversations.rs:51-70`) is a raw
`conn.execute("INSERT INTO conversations ...")`, also outside the event log.

## Goals / Non-Goals

**Goals:** full visible conversation message content (not only titles) is in scope, gated by
"Share usage data with CIP", subject to legal/privacy review before any of it transmits for
real; real, durable per-model-call metrics (every invocation, streaming or not, success or
failure, with time-to-first-token where meaningful) independent of Developer Mode; a
per-conversation text-sharing decision, fixed when the conversation is created, that the server
enforces again per conversation at ingest; a sync mechanism atomic with the data it describes;
a deletion/retention contract that survives retries, races, restarts, and the deletion of the
Project the data came from; outbox operations correctly attributed to the telemetry identity that
queued them, never silently re-attributed to a different one.

**Non-Goals:** attachments; internal prompts/system instructions; raw model inputs; tool call
arguments or results; Jev's routing decisions or inputs; the workshop-attendance/"accelerates
discovery" measurements; a costing methodology beyond schema-ready `NULL` columns;
device-attestation-strength anti-abuse.

## Decisions

Organized under the nine defect categories this revision corrects; each states the bug the prior
draft had, the fix, and why.

### 1 — Missing analytical fields restored
`conversations.project_id` (which local Project a conversation belongs to — needed once data from
many Projects shares one remote, multi-tenant table); `messages.author_id` (which Mini-Me,
system action, or the user produced a message — `author_kind` alone does not say *which*
Mini-Me) alongside the existing `author_kind`; `messages.sequence_number` (a message's position
within its conversation, assigned at creation — independent of the event log's own `seq`, which
numbers every event type, not only message creation); a composite, self-referential `reply_to`
foreign key restricted to the same installation **and conversation**
(`messages(installation_id, reply_to, conversation_id) REFERENCES messages(installation_id, id,
conversation_id)`); the chronology/uniqueness constraints that go with them
(`UNIQUE(installation_id, conversation_id, sequence_number)`, `last_activity_at >= created_at`).
Validated directly: a `reply_to` naming a message in a *different* conversation, and a duplicate
`sequence_number` within one conversation, were both rejected against the live test branch (see
"Validation").

`sequence_number` needed one new local column (`messages.sequence_number`, additive migration);
`author_id`/`author_kind` already exist in the local `messages` table and only needed to be
included in the sync payload, not a new local column; `project_id` is read from
`ProjectState.project_id` (already known Rust-side) at payload-build time, not stored as a new
local column.

**Local-only limitation, stated rather than silently worked around:** the composite self-ref
`reply_to` FK is added to the *remote* schema only. SQLite cannot add a new table-level
`FOREIGN KEY` constraint to an existing table via `ALTER TABLE` — only full table recreation
(create-copy-drop-rename) can, which is a materially larger and riskier migration step than
anything else in this additive migration, for a protection that matters far more at the remote,
multi-tenant layer (where a cross-conversation `reply_to` could point at a different
installation's or Project's data) than locally, where the application never constructs a
cross-conversation `reply_to` in the first place and a single trusted writer already governs the
file.

### 2 — Relational schema: cascades, redundancy, `continues`
The remote schema had no `ON DELETE CASCADE` anywhere, despite the purge job (§ Deletion and
retention) relying on cascading removal. Fixed: `messages → conversations`,
`model_calls/response_metrics → messages` all cascade, so a single `DELETE FROM conversations`
removes every dependent row — **validated directly**: deleting a conversation with a message, a
`model_calls` row, and a `response_metrics` row left zero rows in all three dependent tables,
while the `deleted_conversations` tombstone (which carries no foreign key to `conversations` at
all, by design) survived.

`model_calls.conversation_id`/`response_metrics.conversation_id` are denormalized — genuinely
useful for indexed per-conversation queries without a join — but their consistency is now
enforced, not assumed: each carries a *second* composite foreign key, through
`messages(installation_id, id, conversation_id)`, so a row can never claim a `conversation_id`
that disagrees with its own `message_id`'s real conversation — **validated directly**: a
`model_calls` row naming one conversation while its `message_id` actually belonged to a different
one was rejected. `response_metrics.status` is removed entirely (it was a verbatim copy of
`messages.status`); `response_metrics.tokens_in/tokens_out/cost_usd/cost_source/model_call_count`
are removed entirely (each was a plain, always-safe-to-recompute aggregate over `model_calls` —
`SUM`/`COUNT`, not a value that can legitimately diverge from its source, so keeping a second
copy only risked drift for no benefit). `response_metrics.error_code` is **kept**, deliberately:
a reply can fail for a reason no single `model_calls` row carries (a Workflow-level
`tool_rounds_used` after its last model call itself succeeded), so it is its own fact.

`model_calls.continues` is removed entirely, from both schemas. Re-examined against every stated
requirement and every planned consumer: nothing reads it. It existed only as a guess that some
future analysis might want to chain retried invocations together; removed rather than kept
speculatively, per "an additional field needs a demonstrated purpose," same bar already applied
to operational tables.

### 3 — SQL constraints strengthened
Every `TEXT`/`UUID` primary key is explicitly `NOT NULL` in addition to `PRIMARY KEY` (SQLite
does not imply `NOT NULL` for a non-`INTEGER` primary key column on its own). `ttft_ms` is
`>= 0` in both schemas (the remote schema's check had been missing this half of the bound).
`model_calls`: `CHECK ((status = 'running') = (completed_at IS NULL))` locally (remote never
stores `'running'` at all — `completed_at` is simply `NOT NULL` there, confirmed by a rejected
insert attempting `completed_at = NULL` against the live branch); `CHECK (completed_at IS NULL OR
completed_at >= started_at)` locally, `CHECK (completed_at >= started_at)` remotely — both
validated directly (an out-of-order pair was rejected). `cost_usd`/`cost_source` pairing
(`CHECK (cost_usd IS NULL OR cost_source IS NOT NULL)`) applied consistently everywhere `cost_usd`
exists, validated directly. `conversations.deleted_at`/`purge_after`:
`CHECK ((deleted_at IS NULL) = (purge_after IS NULL))` plus `CHECK (purge_after IS NULL OR
purge_after >= deleted_at)`, both remote (validated directly: setting `deleted_at` alone, without
`purge_after`, was rejected) and local. `sync_outbox.op`/`entity_type`:
`CHECK (op = 'upsert' OR (op = 'delete' AND entity_type = 'conversation'))` (validated directly:
a `'delete'` op on a `'message'` entity was rejected; a `'delete'` op on `'conversation'` and an
`'upsert'` op on `'model_call'` were both accepted). No numeric column that can legitimately be
unknown was given a default other than `NULL` by any of the above — every new constraint narrows
what's *invalid*, never forces a value where none exists.

### 4 — Outbox ownership
The prior draft's claim — that outbox rows need no identity of their own, because an
acknowledged row is removed — is wrong for **unacknowledged** rows: if a row sits queued across a
lost-credential re-enrollment (the only event that ever changes `telemetry_installation_id` —
routine rotation keeps the same identity, only swaps its token), draining it under whatever
identity happens to be current then would attribute it to the wrong tenant. Fixed:
`sync_outbox`/`pending_deletes` now carry `telemetry_installation_id`, stamped at the moment a row
is queued. The drainer only ever sends a row under the identity stamped on it. Because rotation
never changes the identity, a stamp mismatch can only arise from the lost-credential path — and
by definition, that path means the old identity's credential can never be presented again. Rows
stamped with an identity that is now unreachable this way are **dropped**, deliberately, not
silently re-sent under the new one — the same accepted trade-off already named for *sent* data
(the old identity's already-synced rows are orphaned) now extended explicitly to *unsent* data
still sitting in the queue. This is a bounded, defined outcome, not silent cross-tenant leakage,
and it is the only outcome a credential that can never again be proven possessed allows.

### Identity continuity
Corrects an over-generalization in the previous revision, which let a conversation's data be
queued under a **second** identity if its originally-bound identity was lost partway through the
conversation's life (framed then as "shared under two identities over its lifetime", with its own
delete-per-identity handling). That contradicts the actually-agreed policy: after permanent
credential loss, the new telemetry identity syncs **new** conversations only. An existing
conversation's data must never be fragmented or transferred across identities.

Fixed: a conversation's owning identity, once recorded in `conversation_identities`, is
permanent — the table's primary key is `conversation_id` alone (not `(conversation_id, identity)`
pairs), so a second attempt to record a *different* identity for the same conversation is
rejected at the database level (validated directly), not merely discouraged in application logic.
Concretely: before queuing anything for a conversation, the code checks whether a
`conversation_identities` row already exists for it. If none exists, it is inserted under the
current identity and the conversation proceeds to sync normally. If one already exists under the
**current** identity, syncing proceeds as usual. If one exists under a **different** identity (only
possible after that earlier identity was permanently lost — routine rotation never changes the
identity), **nothing further is queued for that conversation at all**, under either identity —
its sync simply stops. This is the same "orphaned, not reclaimable through the new credential"
trade-off already accepted for already-*sent* data, now applied consistently to a conversation's
entire future, not reopened case-by-case. A brand-new conversation created after the re-enrollment
has no prior row and syncs normally under the new identity from the start.

**A `409`/`revoked` response must never trigger the automatic self-heal path.** The self-heal
logic (§4) exists for a *lost* credential — the local keychain entry is gone or unreadable. It
must not also fire when the **server** reports the identity as explicitly revoked (e.g. an
administrative abuse action, or a future self-service "forget this device"): the client still has
a credential, it is simply no longer accepted. Treating a `revoked` response as equivalent to "no
credential, generate a new one" would let a revoked installation silently re-register itself under
a fresh identity and resume as if nothing happened, defeating the purpose of revocation entirely.
Fixed: the two cases are handled distinctly. A definitively lost credential (nothing in the
keychain) triggers automatic re-enrollment. A `409`/`revoked` response to an authenticated call
using a credential that *is* present does not — sync for that installation simply stops, silently
from the server's perspective, until the user takes an explicit action. Which explicit action is
enough depends on **why** it was revoked (below) — toggling consent off and back on is not
unconditionally "the" path to a fresh identity; it only is for a self-revocation.

**Self-revocation and administrative revocation must not be treated alike by the official
client, or the latter is trivially bypassed.** An earlier version of this fix treated "turn
consent off, then on" as always sufficient to mint a fresh identity and resume after *any*
revocation. That is correct for a user's own "stop sharing" action (`POST /v1/revoke`, called by
the client itself) — resuming afterward is the user's prerogative — but wrong for a revocation the
client did not request: if toggling consent off/on in the ordinary Settings UI always produces a
fresh, freely-enrollable identity regardless of cause, an administrative revocation (e.g. for
abuse) has no lasting effect at all — the same installation just mints another arbitrary identity
through the normal UI and keeps sharing. Fixed: `installations` gains `revoked_reason` (`'self'`
`'admin'`, or `NULL` when not revoked — `revoked_reason IS NULL OR revoked_at IS NOT NULL` ties it
to an actual revocation), set to `'self'` by `POST /v1/revoke` and to `'admin'` by the one other
way `revoked_at` is ever set — the administrative, access-controlled database action (§ API
contract's "Administrative immediate-erasure" is the same class of action; this is its
revocation-side counterpart, not a new public endpoint). Every `409`/`revoked` response now
includes this `reason`. The official client persists, locally and durably (a `Settings` field,
surviving restarts), whenever it learns its identity was revoked for `reason: 'admin'` — and
while that is recorded, the ordinary consent-toggle-off-then-on action in the official client does
**not** attempt enrollment at all, automatically or otherwise; it surfaces a distinct
sharing-unavailable state instead. A revocation the client caused itself
(`reason: 'self'`) never sets this flag, so toggling consent off and back on after a genuine
self-revocation still works exactly as before — only an administrative revocation is now a real,
not-casually-bypassed stop for the official client. (A determined actor could still bypass this
by not using the official client at all — unchanged from, and consistent with, the threat model's
existing acknowledgment that anonymous enrollment cannot prove client legitimacy; this fix closes
the accidental, ordinary-UI bypass, not that separately-accepted risk.)

### 5 — Deletion durability
The prior draft's rule — "only enqueue a remote delete if the conversation was ever queued" —
cannot actually be checked once that evidence is gone, and it is gone in the common case: an
acknowledged `sync_outbox` row is removed, by design, the moment it is confirmed sent. Fixed: a
new local table, `conversation_identities(conversation_id PRIMARY KEY, telemetry_installation_id,
first_queued_at)`, records durable evidence the first time **anything** for a conversation is
queued — written **before** the first send attempt, and never removed once set, independent of
whatever later happens to the transient `sync_outbox` rows themselves. `conversation_id` alone is
the primary key: a conversation has exactly one recorded owning identity for its whole local life
(see § "Identity continuity" below for why this is one row, not one per identity it was ever
queued under). Deletion reads this one row (if any) and enqueues a single delete operation under
that recorded identity. Whole-Project deletion reads every row this table holds for the Project
— not only conversations with an already-pending delete row — and copies one durable delete
instruction per conversation into the app-level `pending_deletes` table (outside the Project
folder, so deleting the Project cannot take it down), preserving each instruction's recorded
owning identity and giving it its own fresh operation id.

### 6 — Consent: per conversation, metrics always
Earlier revisions answered "what may a queued row carry by the time it is sent" with two consent
tiers, each with a persistent generation counter stamped onto every outbox row and compared at
drain time, plus a per-installation consent record on the server kept in step through
`POST /v1/consent`. That machinery was correct but complicated, and a review found two gaps in
it (a withdrawal racing a batch already built, and a reply whose parent could not be queued under
history alone). The 2026-12-07 revision replaces it with a model that needs no comparison at all.

**One switch, on by default, and everything is saved locally.** Settings has one switch, "Share
usage data with CIP" (`Settings.share_usage_data`), on by default. Model calls, reply metrics and
conversations are written to `project.sqlite` whatever it says; the switch decides only what is
queued and sent.

**Sharing is decided per conversation, once.** `conversations.share_content` (local, migration
17) is written by `conversations::insert` from the switch's state at that moment and never
changed. `outbox::queue` queues a conversation's records only when it is set and the switch is on
right then; a conversation created while the switch was off is never sent, so turning the switch
on backfills nothing. Turning the switch on records `Settings.sharing_since`; every drain pass
first discards queued upserts from before that moment, or every queued upsert while the switch is
off (`outbox::discard_before`). Turning the switch off therefore stops everything not yet sent,
including in a Project that was closed at the time, while deletions stay queued and are still
sent. While the switch is off the app registers nothing and contacts the service only to delete.
This replaces the generations, the `/v1/consent` reconciliation and the deletions-only rule, all
removed:
`Settings` loses `share_usage_metrics`, both generations, `telemetry_consent_rev` and
`telemetry_consent_reported`; `sync_outbox` loses `metrics_gen_at_enqueue`/
`history_gen_at_enqueue`; `telemetry_sync` loses `report_consent`.

**Parent rows need no special case.** Every conversation and message is queued when it is
created or ends while it is shared, since its metrics need the parent row. A reply's `reply_to` chain is still
queued before it (`outbox::with_parents`) for the one case where the parent predates the
identity, and each such row carries its text or not by its conversation's own flag — there is no
"pointer that must not carry text", because a conversation's messages all share one decision.

**The server enforces it per conversation.** The conversation upsert carries `share_content`;
the service stores it on first sight and ignores it on later upserts (first value wins), and
drops `title`/`content` for any conversation whose stored flag is false, whatever the request
contains. This keeps the earlier design's "a client bug cannot leak text past the server"
property, now keyed on the one place the decision is made (`insert`) rather than on the
drain-time code that builds entries. `installations.share_metrics`/`share_history`/`consent_rev`
and `POST /v1/consent` go away (remote migration `0002`).

**Enrollment no longer waits for a toggle.** With metrics always shared, an installation
registers its identity on the first drain pass after a service address is configured, unless
it remembers a revocation: `telemetry_admin_revoked`, as before, or the new
`telemetry_self_revoked`, set when the service reports the identity as revoked by the client
itself and cleared by the history switch's off→on transition — the explicit action the spec
requires before sharing resumes after a self-revocation.

**Deletion is unaffected**, as before: a conversation-delete operation carries no consent and is
never gated by the switch.

**Oversized text.** A message whose text would push one request past the service's body limit
is sent without its text (`MAX_CONTENT_BYTES` in the drainer, well under the service's 1 MiB),
so its row and its metrics still arrive; the omission is logged with the operation id.

### 7 — Concurrency and acknowledgement semantics
"Deletes before upserts" ordering only resolves ordering **within one request's own
transaction** — it does nothing for two **separate**, concurrently-arriving requests touching the
same conversation, where default `READ COMMITTED` isolation lets a classic check-then-act race
through (a delete commits a tombstone between another transaction's tombstone check and its own
upsert). Fixed: every ingest transaction takes `pg_advisory_xact_lock(hashtextextended(
installation_id || ':' || conversation_id, 0))` — a transaction-scoped advisory lock keyed by a
deterministic hash of the pair, taken before any read or write touching that conversation,
**whether or not a `conversations` row for it exists yet** (an advisory lock is keyed on an
arbitrary value, not a row, so "does not exist yet" needs no special case). Two transactions
touching the same conversation are serialized by this lock; validated directly by running the
lock acquisition and the delete-plus-tombstone it guards against the live test branch.

**Multiple conversations in one batch are locked in a deterministic order.** A single batch
commonly touches several conversations at once; locking them in whatever order they happen to
appear in the request array would let two concurrent batches that share two conversations, listed
in opposite orders, deadlock against each other in the classic way (A locks X then waits on Y; B
locks Y then waits on X). Fixed: every distinct `conversation_id` the batch touches is collected
and sorted into one fixed order (plain lexicographic order on the UUID text) before any lock is
acquired, so every request — regardless of which operations it happens to contain — takes locks
in the same global order and a cycle can never form (§ API contract).

Acknowledgement now reports exact outbox `operation_id` values — never an entity id — in both
`applied` and `skipped` (§ API contract); a `skipped` entry (tombstoned, a stale `sync_rev`, or an
entity dropped because its consent tier is currently off) is explicitly a safe no-op the client
dequeues exactly like an applied one, not a failure.

### 8 — Invocation coverage
The prior draft only instrumented the streaming path (`providers.stream()`, used by
`model_chat._answer`). Decisions, approval questions, and summaries go through the non-streaming
`structured_arguments`/`structured_answer`/`ask_arguments`/`ask_structured`
(`providers.py:134-171`) instead — these produced **no `model_calls` row at all**. Fixed: the
same `ModelCallStarted`/`ModelCallFinished` frame pair instruments these too; `ttft_ms` is simply
`NULL` for a non-streaming invocation (there is no first chunk to time — `NULL` here means "not
applicable," consistent with "never fabricate a missing value," not "unknown and estimated as
something").

**`structured_arguments()` is not itself one innermost call — it can make up to two.** Confirmed
directly against `providers.py:134-145`: it first tries `chat.with_structured_output(schema,
method="function_calling", include_raw=True).ainvoke(turns)` (a *forced* tool choice); if that
raises an exception matching `NO_FORCED_TOOL` (a model that does not support forcing a specific
tool), it falls back to a **second**, separate call,
`chat.bind_tools([schema], tool_choice="auto").ainvoke(turns)` (an *automatic* tool choice). These
are two distinct provider invocations sharing the same `call_id`, not one — the earlier framing of
this function as "the non-streaming innermost call" to wrap as a single unit was imprecise and is
corrected here: the frame pair wraps each `ainvoke()` individually, inside `structured_arguments()`
itself, not the function as a whole. The forced attempt is recorded as its own invocation,
resolved to `failed` with a normalized error code whenever it raises — whether or not that
exception goes on to trigger the fallback — and, only when it does, the fallback `ainvoke()` is
recorded as a second, separate invocation with its own outcome. **This is unrelated to, and must
not be conflated with, `model_chat.py`'s `LAST_ROUND` mechanism** (the forced tool-choice-to-auto
fallback lives entirely in `providers.py`'s non-streaming path; `LAST_ROUND` is a streaming-path,
tool-round-exhaustion concern in a different file, triggered by a different condition, for a
different reason) — they happen to rhyme ("force something, then let the model decide") but are
two independent fallback mechanisms, each needing its own instrumentation, neither substituting
for the other.

No separate "try another provider" fallback mechanism exists in the current codebase to
instrument; if one is added later it needs the same two-frame treatment. The "forced tool-to-auto"
**final round** (`model_chat.py`'s `LAST_ROUND` message, appended once
`tool_rounds >= MAX_TOOL_ROUNDS`) is, by contrast, **not** a special nested case needing its own
instrumentation — it is simply another ordinary call to `_answer()` with a modified message
history, and `_answer()`'s own retry loop (which wraps `providers.stream()`) is already the
instrumentation point for it. **The frame pair always wraps only the innermost actual network
call** — `providers.stream()` for a streaming invocation, each individual `ainvoke()` inside
`structured_arguments()` for a non-streaming one — never an enclosing function that can make more
than one such call (`_answer`, `converse`, or `structured_arguments` itself). Instrumenting an
enclosing wrapper *in addition to* its inner call(s) would double-count a single real invocation,
or under-count two real invocations as one; instrumenting only the innermost, actual-network-call
layer, consistently, avoids both by construction.

Dependency ordering within a batch (parents before children), permanent-vs-transient failure
handling for `422`s versus network errors, and `Retry-After`-aware backoff are specified in
`design/api-contract.md` ("Retry behavior" and the ingest processing order) rather than repeated
here.

**A reply can become terminal before every one of its model calls finishes** — the prior draft
assumed otherwise. Fixed with one uniform rule, applied in the same transaction that marks a
message terminal (complete, failed, or cancelled), at every one of the five call sites in
§ "Transactional outbox mechanics": any `model_calls` row for that message still `'running'` is
swept to `'cancelled'` first, so `response_metrics` is always computed from a fully-resolved set,
and no row is ever left `'running'` once its own message is no longer `Streaming`/`Paused`. A
`ModelCallFinished` frame that later arrives for a row already swept this way is a no-op by
construction (`UPDATE ... WHERE id = ? AND status = 'running'` affects zero rows when the row is
already terminal) — this is the late-frame handling policy: a late finish is silently ignored,
never retroactively mutating an aggregate that may already be synced. **Recovery ordering at
startup**: `recover_interrupted_model_calls` runs *before* the existing `recover_interrupted` (for
messages), so that when a message is swept to failed/interrupted, any `response_metrics`
computed at that point already reflects fully-resolved `model_calls`, never ones still dangling
as `'running'`.

### 9 — Validation
See the dedicated section below for exactly what was executed and its results, rather than
describing expected behavior only.

## Transactional outbox mechanics (mechanism, referenced by §4–§8 above)

Every terminal-state write happens through `persist_all`'s `also` closure, in the *same*
transaction as the event(s) that made it terminal:
- `complete_reply`, `fail_locked` (covering `fail_reply` and `recover_interrupted`), and a
  terminal-aware `cancel_reply` move from `persist` onto `persist_all`, each `also` closure:
  (a) sweeping any still-`'running'` `model_calls` rows for the message to `'cancelled'` (§8);
  (b) inserting `response_metrics`; (c) checking `conversation_identities` for this conversation —
  if a row already exists under a *different* identity than the current one, queuing is skipped
  entirely for this conversation (§ "Identity continuity"); otherwise queuing each entity, with
  the message every queued reply answers placed before it, and inserting a
  `conversation_identities` row (insert-or-ignore) under the current identity.
- `stop_reply` and `answer_approval`'s non-resume branch already use `persist_all` — they gain
  the same three steps in their existing closures.
- `send_message`/`system_reply` queue the message (and the `conversation_identities` write) for
  an already-`Complete` message.
- `conversations::create`/`insert` records `share_content` from the switch's state at that moment
  and queues a conversation-upsert entry, in the transaction wrapping its own `INSERT`.
- `conversations::rename`/`set_title_if_default` change from a bare `UPDATE` to one that also
  queues a conversation-upsert entry (which is what advances `sync_rev`) — this is what makes
  a title-only change visible to the remote `sync_rev` ordering guard, which `last_seq` alone
  never would.

**Consent reaches `ProjectState`** via one shared `Arc<Mutex<Consent>>` held by `AppState` —
`struct Consent { share_history: bool, telemetry_installation_id: Option<Uuid> }` — updated in
place by the toggle's IPC handler and by enrollment (which also persist the same values to
`Settings`/`settings.json`, the two copies always kept in lockstep), cloned into `Project::new`
(via `projects::open`) alongside the existing `Origin` — mirroring the existing
`Runs::set_debug`/`Runs::set_active_features` pattern at the `ProjectState` layer, so the switch
is read live when a conversation is created, with no new per-call lookup back through
`AppState`. `share_history` is read exactly once per conversation, by `insert`; everything queued
afterwards reads the conversation's own `share_content` instead.

## Schema

`design/local-schema.sql` and the service's migrations are the complete, exact, **executed** DDL
— every column, type, nullability, primary key, composite ownership/consistency foreign key,
`CHECK` constraint, and index, with the comments in place explaining each. The four analytical
tables from the issue's original design (`conversations`, `messages`, `response_metrics`,
`model_calls`) are preserved; `installations`, `deleted_conversations`, and `rate_limit_counters`
remain the only operational tables, each with the concrete job named in-file.

## API contract

`design/api-contract.md`: `POST /v1/enroll`, `/v1/rotate`, `/v1/ingest`, `/v1/revoke`; every
request/response shape keyed by `operation_id`; the per-conversation `share_content` flag the
server enforces; the advisory-lock concurrency fix; why the administrative immediate-erasure path
is deliberately not a public endpoint.

## Rate limiting and abuse protection

Unchanged in approach from the prior draft (Postgres-backed fixed-window counters, not Redis or
an in-process per-isolate counter), with a global aggregate counter added (a fixed sentinel
`installation_id` of all zeros represents "every installation," per `rate_limit_counters`'
comment in the service's `0001_init.sql`) and a scheduled daily expiry sweep (§ "Neon quota"). Restated
plainly: anonymous
tokens and the absence of a signed-binary check do not, by themselves, prove a request comes from
a genuine Mini-Me Desktop build — they prove continuity of a credential already issued. Device
attestation remains named future work.

## Deletion and retention

A soft delete, then a scheduled daily purge once the configured retention window has elapsed
(`RETENTION_DAYS`, 30 by default, validated when the service starts) — corrected in an earlier
revision to actually be two distinct phases, not one. The prior draft's own `api-contract.md`
described *ordinary ingest* of a delete operation as inserting the tombstone **and** issuing the
cascading `DELETE FROM conversations` in the same step — contradicting the retention this
document otherwise specifies, since a hard delete at ingest time leaves nothing to retain. Fixed:
ordinary ingestion
of a delete operation is a **soft** delete only — insert the tombstone, set
`conversations.deleted_at`/`purge_after` — and never issues `DELETE FROM conversations`. The
`ON DELETE CASCADE` chain (§2) exists for, and is invoked only by, the scheduled purge job and the
administrative immediate-erasure path, once `purge_after` has actually elapsed. Validated directly,
as two distinct steps in sequence: immediately after an ordinary soft-delete, the conversation and
every dependent row (`messages`, `model_calls`, `response_metrics`) were still physically present
(`count = 1` each) while a query filtered the ordinary way (`deleted_at IS NULL`, joined through
for dependents) found none of them; separately, simulating the purge job's own query
(`DELETE FROM conversations WHERE deleted_at IS NOT NULL AND purge_after <= now()`) against the
same conversation did cascade them all away, with the tombstone surviving. Idempotency, ordering,
and durability otherwise corrected per §5 and §7 above; the tombstone-check-before-upsert property
holds both before this two-phase distinction and after it, and was validated at both points
separately. The 30-day window, and handling of data orphaned under a lost/revoked identity, remain
**pending institutional policy** (§ below).

## Neon quota

The service runs on Neon's free plan, whose compute suspends after a few idle minutes and is
billed by the time it is awake, so what costs is how often something wakes it, not how much data
goes through. Three choices follow. The drainer runs every **five minutes**, not every minute,
and makes no request while nothing is queued, so an active conversation costs one request per
pass rather than one per message; the queue is durable, so a later pass loses nothing. The
maintenance function (retention purge, counter sweep) runs **once a day**, at 03:00 UTC, instead
of hourly, which the retention window tolerates. And `/v1/consent` no longer exists, which removes
one request per toggle and the reconciliation retries behind it.

## Validation

Executed, not only described, on 2026-12-03, against disposable environments — neither touched
production data, deployed anything, or ran application code. Extended with a second pass after
the contract-defect review, re-using the same two environments.

(The generation-stamp checks below describe migration 15→16 as executed then; the 2026-12-07
revision removes those stamps in migration 16→17 and the per-installation consent columns in
remote migration `0002` — see §6.)

**SQLite** (`node:sqlite`, in-process, `:memory:`): built the pre-migration base schema exactly as
it exists on `origin/dev` (`conversations`/`messages` from `db.rs`'s `MIGRATIONS[0]`), applied
migration 15→16 from `design/local-schema.sql`, then separately applied the `telemetry.sqlite`
schema. Demonstrated, each as a rejected insert/update: a `model_calls` row whose `message_id` and
`conversation_id` disagreed (cross-conversation reference); `status = 'running'` with any single
outcome field set (`completed_at`, or `tokens_in` alone), and a terminal status without
`completed_at`; `completed_at` before `started_at`; negative `tokens_in`; `ttft_ms` negative and
`ttft_ms > duration_ms`; `cost_usd`/`cost_source` set without the other, **in both directions**;
the same cross-conversation and bounds checks on `response_metrics`; a `sync_outbox` `'delete'` op
on a non-`'conversation'` entity type; a `sync_outbox` upsert carrying neither generation stamp; a
`model_call`/`response_metric` row carrying a `history_gen_at_enqueue` stamp (never permitted —
these entity types never carry title/content); a duplicate `sequence_number` within a conversation
(including one introduced by the deterministic historical backfill described below); a zero or
negative `sequence_number`; a second `conversation_identities` row naming a *different* identity
for a conversation that already has one. And, as accepted operations: a correctly-scoped
`model_calls`/`response_metrics` row; a `'delete'` op on a `'conversation'` carrying neither
generation stamp; an `'upsert'` op on a `'model_call'` with only `metrics_gen_at_enqueue` set; a
`conversation`/`message` upsert stamped with only `metrics_gen_at_enqueue` (history was off at
enqueue) and, separately, one stamped with only `history_gen_at_enqueue` (metrics was off); a
worked comparison of stamped-vs-current generation numbers across several rows, producing exactly
the discard/send/send-with-content outcome the rule specifies for each, including two rows
stamped at an older metrics generation than current correctly discarding regardless of entity
type; a `model_calls` row with every outcome field `NULL` while `'running'`; `cost_usd`/
`cost_source` set together; adding
`sequence_number`'s `CHECK` via `ALTER TABLE ADD COLUMN` directly (no table rebuild needed — this
is a real SQLite capability, confirmed, distinct from the `FOREIGN KEY`-via-`ALTER TABLE`
limitation that genuinely does require one); a `CREATE UNIQUE INDEX` added afterward over a column
that is all-`NULL` on every pre-existing row (SQLite's default index semantics treat each `NULL`
as distinct, so this never conflicts with historical data); the deterministic backfill `UPDATE`
itself, run against three pre-existing messages with out-of-order timestamps, which produced a
contiguous `1..3` sequence ordered by `created_at` then `id`, with **no `sync_outbox` row created
by the backfill** — confirming the backfill is purely local numbering, not a content sync.

**PostgreSQL** (a disposable Neon branch, `schema-validation-test` /
`br-lucky-resonance-bef9nwrf`, forked off the real `mini-me-telemetry` project — `main` was never
touched): applied the complete `0001_init.sql` (one correction made and re-validated during
the first pass: a self-referential composite foreign key must target a `UNIQUE` constraint
declared inline in the same `CREATE TABLE` statement, not a separate trailing
`CREATE UNIQUE INDEX` — Postgres rejected the latter form outright). Demonstrated, each as a
rejected insert/update, against live fixture data: a `model_calls` row's `message_id` naming a
message in a different conversation than the row's own `conversation_id`; a `messages.reply_to`
naming a message in a different conversation; negative `tokens_in`; `ttft_ms > duration_ms`;
`completed_at` before `started_at`; `conversations.last_activity_at` before `created_at`;
`deleted_at` set without `purge_after`; a duplicate `sequence_number` within one conversation;
`installations.previous_token_hash` set without `previous_token_expires_at`;
`installations.revoked_reason` set while `revoked_at` was still `NULL`; a `model_calls` row
with `completed_at = NULL` (confirming a terminal remote row can never lack one);
`cost_usd`/`cost_source` set without the other, **in both directions** (the symmetric constraint
replacing an earlier one-directional version, re-tested live after the replacement). Demonstrated,
each as a successful operation: a correct rotation update (both `previous_*` columns together); a
compare-and-swap consent update (`consent_rev` incremented exactly once, guarded by matching the
expected prior value); `cost_usd` and `cost_source` set together; setting `revoked_at` and
`revoked_reason = 'admin'` together. Demonstrated as a two-phase
sequence, corresponding exactly to the fixed ordinary-ingest-vs-purge separation (§ "Deletion and
retention"): (1) the advisory-lock acquisition (`pg_advisory_xact_lock(hashtextextended(...))`)
followed, in the same transaction, by a tombstone insert and an **`UPDATE
conversations SET deleted_at = ..., purge_after = ...`** (never a `DELETE`) against a conversation
with a real message, `model_calls` row, and `response_metrics` row attached; (2) immediately after,
confirmed all four rows still physically present (`count = 1` each) while a query filtered the
ordinary way (`deleted_at IS NULL`, joined through for the dependents) found none of them; (3)
separately, simulating the purge job's own query against the same conversation did cascade every
dependent row away while the tombstone survived; (4) immediately after that purge, a conditional
`INSERT ... WHERE NOT EXISTS (SELECT 1 FROM deleted_conversations ...)` for the same conversation
id inserted zero rows — confirming the late-upsert rejection holds both before and after the hard
purge, not merely as an assertion.

**Not exercised, and why:** true multi-connection concurrent contention on the advisory lock, and
the deterministic multi-conversation lock ordering's actual deadlock-avoidance under real
concurrency (both would need two genuinely parallel sessions racing in real time, not sequential
tool calls); the full cross-process lost-credential-recovery, admin-vs-self-revocation distinction,
consent-off/on-cycle invalidation across an actual app restart or a genuinely closed Project, and
whole-Project-deletion *flows* end to end (each spans local SQLite, the Rust core, and the remote
service together — validating them fully means implementing the application code this review is
explicitly scoped not to write yet). What was validated is that every schema-level piece each flow
depends on (`conversation_identities`'s single-owner constraint, `pending_deletes`, the
`telemetry_installation_id`, `metrics_gen_at_enqueue`/`history_gen_at_enqueue`, and
`installations.revoked_reason` stamps, the tombstone, the consent CAS, the two-phase
soft-delete/purge separation) behaves correctly in isolation.

**Disposition of the test branch:** `schema-validation-test` (`br-lucky-resonance-bef9nwrf`) was
left in place rather than deleted, since deleting it was not something explicitly requested and
branch deletion is treated as a destructive action requiring direct instruction. It holds only the
synthetic fixture data used above (UUIDs like `11111111-...`, no real user content) and can be
deleted whenever asked.

## Risks / Trade-offs

Carried over, unchanged in substance, from the prior draft: two sources of pending-delete state
(`sync_outbox` and `pending_deletes`); `sync_rev` as a second ordering concept alongside
`last_seq`; a shared `Arc<Mutex<Consent>>` as new cross-cutting state; the ingestion service as a
new, independently-deployed component; one sharing switch whose effect is per conversation,
which a user has to be told plainly; a retention window before hard delete.
Added by this revision: `conversation_identities` is a small but permanent-growth local table,
exactly one row per conversation — accepted, since its entire purpose is to outlive the transient
outbox rows it backstops. [A conversation's owning identity is permanent] → Accepted per
"Identity continuity": a conversation whose owning identity is permanently lost simply stops
syncing, rather than resuming under a new one — correct, but means that specific conversation's
later local deletion also cannot propagate remotely through the normal mechanism (the same
already-accepted "orphaned data needs an administrative process" gap, not a new one).

## Migration Plan

Local: additive SQLite migration 15→16 (`design/local-schema.sql`, executed and verified above),
then 16→17 (`conversations.share_content`; `sync_outbox` rebuilt without the consent stamps,
carrying its rows over), plus the new `telemetry.sqlite`, plus the `Settings` fields
(`share_conversation_history`, `telemetry_installation_id`, `telemetry_enrolling`, the persisted
admin- and self-revocation flags) — all plain JSON additions, no migration machinery needed;
fields from the earlier revision left in a `settings.json` are ignored. Protocol:
additive, **23→24** — `ModelCallStarted`/`ModelCallFinished`, `RunContext.metrics`. Remote:
`0001_init.sql` (in the service's repository, executed and verified above against a disposable
branch, including the added `installations.revoked_reason` column), tracked by
`schema_migrations`, no ORM; then `0002_share_content.sql` (`conversations.share_content`;
`installations` loses `share_metrics`/`share_history`/`consent_rev`).

## Pending institutional policy (not settled by this design)

One thing changed that CIP's privacy office approved in a different form and should see again:
metrics and conversation text now share one switch, on by default, and whether a conversation is
shared is decided when it is created rather than by the switch's state at send time. Unchanged from the prior revision:
whether message content actually ships once built and how users are told about it; the retention
default (now configurable, 30 days unless set otherwise); the administrative privacy-request
process's exact procedure; handling of data orphaned under a lost/rotated-away identity.
Everything else in this document — the schema, the protocol bump, the outbox mechanics, the
enrollment/rotation reliability fixes, the concurrency/acknowledgement fixes, the rate-limiting
approach, and the API contract's shape — is a settled technical decision.
