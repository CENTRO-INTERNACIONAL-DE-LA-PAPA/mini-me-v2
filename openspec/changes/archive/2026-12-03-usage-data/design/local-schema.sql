-- Local schema additions, per Project (`project.sqlite`), migration 15 -> 16.
-- Baseline verified against dev HEAD ff420a4: SCHEMA_VERSION = 15 (src-tauri/src/projects/db.rs:9).
-- Written as one more entry in the `MIGRATIONS` array (db.rs:12-228), applied inside the
-- existing migration transaction (db.rs:237-258).
--
-- Revision note: this version removes `continues` (no concrete analytical or UI consumer ever
-- used it once separated from the existing, unrelated `debug_records` mechanism — removed rather
-- than kept speculatively), adds `messages.sequence_number`, adds `conversation_identities` (the
-- durable evidence a deletion needs — see below), and stamps every outbox row with the
-- telemetry identity that queued it.

-- Conversations gain a sync revision, bumped on any change sync cares about. `last_seq` alone
-- is not enough: a title change (`conversations::rename`/`set_title_if_default`) updates the
-- row with a direct `UPDATE conversations SET title = ...` that does not go through
-- `persist`/`persist_all` and so never touches `last_seq`. `sync_rev` is bumped by every path
-- that changes a conversation's syncable state, title included.
ALTER TABLE conversations ADD COLUMN sync_rev INTEGER NOT NULL DEFAULT 0;

-- A message's position within its conversation, assigned once at creation (1 + the count of
-- messages already in that conversation), independent of the event log's `seq` (which numbers
-- every event, deltas and reactions included, not just message creation). A self-contained CHECK
-- is addable via ADD COLUMN without a table rebuild (validated directly); a UNIQUE constraint is
-- not, via ADD COLUMN, but a separate CREATE UNIQUE INDEX is -- SQLite's default index semantics
-- treat NULL as distinct from every other NULL, so adding it below over existing all-NULL rows
-- never conflicts (also validated directly).
ALTER TABLE messages ADD COLUMN sequence_number INTEGER CHECK (sequence_number IS NULL OR sequence_number > 0);
CREATE UNIQUE INDEX messages_conversation_sequence ON messages(conversation_id, sequence_number);

-- Deterministic backfill for every message that predates this migration (sequence_number is NULL
-- for them until this runs): ordered by created_at, then id as a tiebreaker for two messages
-- created in the same millisecond. Purely local numbering -- it writes no `sync_outbox` row for
-- any of these historical messages, so this backfill cannot cause content from before this
-- change to be synced; it only makes the column meaningful for rows that already existed.
UPDATE messages SET sequence_number = (
    SELECT COUNT(*) FROM messages m2
    WHERE m2.conversation_id = messages.conversation_id
      AND (m2.created_at < messages.created_at
           OR (m2.created_at = messages.created_at AND m2.id <= messages.id))
) WHERE sequence_number IS NULL;

-- Lets `model_calls`/`response_metrics` declare a composite foreign key through this pair,
-- so their denormalized `conversation_id` can never drift from the message's real one.
CREATE UNIQUE INDEX messages_id_conversation_id ON messages(id, conversation_id);

-- One row per model invocation (one call to `providers.stream()`, or to one of its non-streaming
-- counterparts — `structured_arguments`/`structured_answer`/`ask_arguments`/`ask_structured`,
-- used for decisions, approval questions and summaries), written twice: once when the invocation
-- starts (`status = 'running'`, every outcome column NULL) and again when it resolves. A row
-- still `running` after a restart means the sidecar or the app stopped mid-call;
-- `recover_interrupted_model_calls` (mirroring the existing `recover_interrupted` for messages,
-- and run before it at startup — see design.md "Recovery ordering") sweeps these to `failed` with
-- `error_code = 'interrupted'`. A row is also swept to `cancelled` if its own message reaches a
-- terminal state while it is still `running` (design.md "Terminal-before-all-calls-finish"), so
-- no row is ever left `running` once its parent message is no longer `Streaming`/`Paused`. Never
-- holds the model's input messages, system prompts, tool call arguments/results, retrieved
-- context, file attachments, credentials, or a raw provider error body — only a normalized
-- `error_code`.
CREATE TABLE model_calls (
    id              TEXT NOT NULL PRIMARY KEY,         -- UUIDv7, minted when the invocation starts
    conversation_id TEXT NOT NULL,
    message_id      TEXT NOT NULL REFERENCES messages(id),
    call_id         TEXT NOT NULL,                     -- the Trait/decision/summary call this invocation belongs to
    run_id          TEXT NOT NULL,
    step_id         TEXT,
    trait_id        TEXT,                              -- resolved core-side via RunSpec::trait_of; NULL for a routing/decision call
    provider        TEXT NOT NULL,
    model           TEXT NOT NULL,
    status          TEXT NOT NULL CHECK (status IN ('running', 'success', 'failed', 'cancelled')),
    error_code      TEXT,                               -- normalized vocabulary only, never raw provider text
    tokens_in       INTEGER CHECK (tokens_in IS NULL OR tokens_in >= 0),
    tokens_out      INTEGER CHECK (tokens_out IS NULL OR tokens_out >= 0),
    duration_ms     INTEGER CHECK (duration_ms IS NULL OR duration_ms >= 0),
    -- Only meaningful for a streamed invocation; always NULL for a non-streaming one (there is no
    -- "first chunk" to time) -- NULL here means "not applicable", same as "not yet known".
    ttft_ms         INTEGER CHECK (ttft_ms IS NULL OR (ttft_ms >= 0 AND duration_ms IS NOT NULL AND ttft_ms <= duration_ms)),
    cost_usd        NUMERIC CHECK (cost_usd IS NULL OR cost_usd >= 0),  -- always NULL until a costing methodology exists
    cost_source     TEXT CHECK (cost_source IS NULL OR cost_source IN ('reported', 'estimated')),
    started_at      INTEGER NOT NULL,                   -- epoch ms, set when the 'running' row is written
    completed_at    INTEGER,                            -- epoch ms, set when the row reaches a terminal status
    -- A running call has NO outcome field at all yet -- not just a missing completed_at, every
    -- single outcome column is NULL -- and a terminal call always has a completed_at. Strengthened
    -- from an earlier version that only constrained completed_at, leaving the other outcome
    -- columns technically settable on a 'running' row.
    CHECK (
        (status = 'running' AND completed_at IS NULL AND error_code IS NULL AND tokens_in IS NULL
            AND tokens_out IS NULL AND duration_ms IS NULL AND ttft_ms IS NULL
            AND cost_usd IS NULL AND cost_source IS NULL)
        OR (status != 'running' AND completed_at IS NOT NULL)
    ),
    CHECK (completed_at IS NULL OR completed_at >= started_at),
    -- Symmetric: a cost is never recorded without knowing its source, and a source is never
    -- recorded without a cost -- either both are known or neither is.
    CHECK ((cost_usd IS NULL) = (cost_source IS NULL)),
    -- Keeps `conversation_id` (denormalized, for indexed per-conversation queries without a join)
    -- consistent with the message it actually belongs to, rather than trusting it independently.
    FOREIGN KEY (message_id, conversation_id) REFERENCES messages(id, conversation_id)
);
CREATE INDEX model_calls_by_message ON model_calls(message_id);
CREATE INDEX model_calls_by_conversation ON model_calls(conversation_id);
CREATE INDEX model_calls_running ON model_calls(status) WHERE status = 'running';

-- One row per terminal reply (message reaching Complete/Failed/Cancelled). Field names and
-- semantics preserve the issue's original agreed set: latency_ms, active_duration_ms, ttft_ms,
-- completed_at, error_code. `status` is not stored here -- it is the owning message's `status`,
-- read via a join; storing a second copy would only risk drifting from it. Likewise no
-- token/cost/call-count aggregate is stored here -- each is a plain `SUM`/`COUNT` over this
-- message's `model_calls` when needed, computed fresh rather than cached and risking drift.
-- A value this reply cannot determine stays NULL, never 0 or an invented number.
CREATE TABLE response_metrics (
    message_id         TEXT NOT NULL PRIMARY KEY REFERENCES messages(id),
    conversation_id    TEXT NOT NULL,
    -- Full wall-clock span from the reply starting to reaching its terminal status, time spent
    -- Paused included.
    latency_ms         INTEGER NOT NULL CHECK (latency_ms >= 0),
    -- latency_ms minus time spent Paused waiting for the user to answer an approval.
    active_duration_ms INTEGER NOT NULL CHECK (active_duration_ms >= 0 AND active_duration_ms <= latency_ms),
    -- Time from the reply starting to the first `message.delta` the user actually saw. This is
    -- NOT derived from any single model_calls.ttft_ms (which measures one provider call's own
    -- response time, not when visible text first appeared in the reply as a whole) and this
    -- reply's model_calls' durations are never summed to produce latency_ms when calls ran in
    -- parallel branches of the Workflow.
    ttft_ms            INTEGER CHECK (ttft_ms IS NULL OR (ttft_ms >= 0 AND ttft_ms <= latency_ms)),
    -- The reply's own failure reason, which may not match any single model_calls.error_code (a
    -- Workflow-level failure such as `tool_rounds_used` can follow a model call that itself
    -- succeeded) -- kept as its own fact, not derived.
    error_code         TEXT,
    completed_at       INTEGER NOT NULL,
    FOREIGN KEY (message_id, conversation_id) REFERENCES messages(id, conversation_id)
);
CREATE INDEX response_metrics_by_conversation ON response_metrics(conversation_id);

-- Durable evidence of which single telemetry identity owns a conversation's synced data,
-- recorded the first time anything belonging to it is queued -- *before* the first send attempt
-- -- and kept even after every queued row for it has been acknowledged and removed from
-- `sync_outbox` below. Without this, once an outbox row drains normally (the common case), there
-- is no remaining local trace that the conversation was ever shared, and a later local deletion
-- could not tell whether a remote delete is owed.
--
-- A conversation's owning identity is fixed for its entire local life: `conversation_id` alone is
-- the primary key, so once a row exists, queuing anything for that conversation under a
-- *different* identity (only possible after a permanent credential loss -- routine rotation never
-- changes the identity) must not overwrite it. The application checks this row before queuing: if
-- it already names a different identity than the current one, nothing further is queued for that
-- conversation under the new identity at all -- it is not fragmented or transferred, it simply
-- stops syncing (design.md "Identity continuity"). Only a conversation with no row here yet (one
-- truly new, or one never shared before) is ever queued under a newly-enrolled identity.
CREATE TABLE conversation_identities (
    conversation_id           TEXT NOT NULL PRIMARY KEY REFERENCES conversations(id),
    telemetry_installation_id TEXT NOT NULL,
    first_queued_at           INTEGER NOT NULL
);

-- A local durable queue of pointers ready to sync, drained in `queued_at, id` order. Holds
-- pointers only, never a copy of the entity's content -- the drainer reads real content from
-- `conversations`/`messages`/`response_metrics`/`model_calls` at send time. Writes to this table
-- always happen inside the same transaction as the event (or direct update) that made the data
-- terminal/changed, via `persist_all`'s `also` closure -- never as a separate step afterward.
-- Every row is stamped with the telemetry identity active when it was queued; the drainer only
-- ever sends a row under that identity, never a different, later one (design.md "Fix outbox
-- ownership").
--
-- (Superseded by migration 16 -> 17 at the end of this file, which removes the two stamps the
-- next paragraph describes; they are kept here as the record of what 15 -> 16 executed.)
--
-- `metrics_gen_at_enqueue`/`history_gen_at_enqueue` each hold the value of that tier's
-- CONSENT GENERATION (`Settings.share_metrics_generation`/`share_history_generation` -- plain
-- integers in `settings.json`, not SQL) at the moment this row was queued, or NULL if that tier
-- did not authorize queuing it at all. A tier's generation is bumped by exactly 1, once, every
-- time it transitions from on to off (never on turning on) -- so "this row's stamped generation
-- still equals the tier's CURRENT generation" is true if and only if that tier has stayed on
-- continuously since this row was queued, and permanently false forever after even one
-- intervening off transition, regardless of how many times it is turned back on afterward. This
-- is deliberately NOT a per-row boolean swept at toggle-time: a sweep can only touch rows in
-- Project databases that happen to be open at that moment, whereas the generation itself lives in
-- `Settings` (app-level, persisted to `settings.json`, read fresh by the drainer whenever a
-- Project is next drained) -- so invalidation is correct and durable even for a Project that was
-- closed, or the whole app not running, at the exact moment a tier was turned off (design.md
-- "Consent history"). `response_metric`/`model_call` rows always have `metrics_gen_at_enqueue`
-- set and `history_gen_at_enqueue` NULL (they never carry title/content and only ever exist
-- because metrics authorized them); `conversation`/`message` upserts carry whichever of the two
-- tiers authorized them at enqueue time (one or both). A `'delete'` op carries neither stamp and
-- is never gated by either tier, at enqueue or at drain time (design.md "Preserve deletion
-- operations independently of consent").
CREATE TABLE sync_outbox (
    id                         TEXT NOT NULL PRIMARY KEY,  -- UUIDv7; also the drain order (time-sortable); this is the operation id the remote API acknowledges
    telemetry_installation_id TEXT NOT NULL,
    entity_type                TEXT NOT NULL CHECK (entity_type IN
                                    ('conversation', 'message', 'response_metric', 'model_call')),
    entity_id                   TEXT NOT NULL,
    op                           TEXT NOT NULL CHECK (op IN ('upsert', 'delete')) DEFAULT 'upsert',
    metrics_gen_at_enqueue       INTEGER,
    history_gen_at_enqueue       INTEGER,
    queued_at                    INTEGER NOT NULL,
    -- A delete only ever makes sense for a whole conversation; every other entity type only
    -- upserts (an individual message/metric/model-call is never deleted on its own).
    CHECK (op = 'upsert' OR (op = 'delete' AND entity_type = 'conversation')),
    -- Every upsert was queued because at least one tier authorized it; a delete carries neither.
    CHECK (op = 'delete' OR metrics_gen_at_enqueue IS NOT NULL OR history_gen_at_enqueue IS NOT NULL),
    -- A model-call/response-metric row never carries title/content, so it never carries history's
    -- stamp, and it only ever exists because metrics authorized it.
    CHECK (entity_type NOT IN ('response_metric', 'model_call')
        OR (metrics_gen_at_enqueue IS NOT NULL AND history_gen_at_enqueue IS NULL))
);
CREATE INDEX sync_outbox_order ON sync_outbox(queued_at, id);
CREATE INDEX sync_outbox_by_identity ON sync_outbox(telemetry_installation_id);

-- ---------------------------------------------------------------------------------------------
-- A SEPARATE, app-level database (`telemetry.sqlite`, in the OS app-config directory next to
-- `settings.json` -- NOT inside any Project folder, so it is never deleted along with one).
-- This is new, not a migration of an existing file, since nothing app-level and SQL-backed
-- exists today (`settings.json` is plain JSON).
--
-- Why a second database: `sync_outbox` lives inside each Project's own `project.sqlite`, so
-- deleting a whole Project deletes its outbox with it. That is acceptable for pending upserts
-- (there is nothing left locally to usefully sync), but not for pending *deletes*: without one,
-- data already shared from that Project before it was deleted would become permanently
-- unreachable to clean up remotely. Deleting a Project therefore generates one delete instruction
-- for every conversation recorded in that Project's `conversation_identities` -- not only
-- conversations with an already-pending delete row -- and copies them here, preserving each
-- one's single owning identity, before the Project's files are removed.
-- ---------------------------------------------------------------------------------------------

CREATE TABLE pending_deletes (
    id                         TEXT NOT NULL PRIMARY KEY,  -- UUIDv7; the operation id the remote API acknowledges
    telemetry_installation_id TEXT NOT NULL,
    conversation_id             TEXT NOT NULL,
    queued_at                    INTEGER NOT NULL
);
CREATE INDEX pending_deletes_order ON pending_deletes(queued_at, id);
CREATE INDEX pending_deletes_by_identity ON pending_deletes(telemetry_installation_id);

-- ---------------------------------------------------------------------------------------------
-- Migration 16 -> 17 (revision of 2026-12-07: text sharing decided per conversation, usage
-- metrics always shared -- design.md §6). Supersedes the consent-generation stamps above.
-- ---------------------------------------------------------------------------------------------

-- Whether this conversation shares its title and its messages' text, decided once from the
-- "Share conversation history" switch when the conversation is created and never changed. The
-- drainer reads it from this row when it builds an entry, never from the switch, so the switch
-- affects only conversations created after it moves.
ALTER TABLE conversations ADD COLUMN share_content INTEGER NOT NULL DEFAULT 0;

-- `sync_outbox` without the generation stamps: nothing about consent is decided at drain time
-- any more. SQLite refuses DROP COLUMN on a column a CHECK names, so the table is rebuilt,
-- carrying its rows over.
CREATE TABLE sync_outbox_new (
    id                         TEXT NOT NULL PRIMARY KEY,
    telemetry_installation_id  TEXT NOT NULL,
    entity_type                TEXT NOT NULL CHECK (entity_type IN
                                    ('conversation', 'message', 'response_metric', 'model_call')),
    entity_id                  TEXT NOT NULL,
    op                         TEXT NOT NULL CHECK (op IN ('upsert', 'delete')) DEFAULT 'upsert',
    queued_at                  INTEGER NOT NULL,
    CHECK (op = 'upsert' OR (op = 'delete' AND entity_type = 'conversation'))
);
INSERT INTO sync_outbox_new
    SELECT id, telemetry_installation_id, entity_type, entity_id, op, queued_at FROM sync_outbox;
DROP TABLE sync_outbox;
ALTER TABLE sync_outbox_new RENAME TO sync_outbox;
CREATE INDEX sync_outbox_order ON sync_outbox(queued_at, id);
CREATE INDEX sync_outbox_by_identity ON sync_outbox(telemetry_installation_id);
