-- services/telemetry/migrations/0001_init.sql
-- Target: the `mini-me-telemetry` Neon project (blue-band-19101509, aws-us-east-2),
-- database `mini_me_telemetry`, branch `main`. Applied by a hand-written migration runner
-- (no ORM), tracked in `schema_migrations`. Validated against a disposable Neon test branch
-- (not `main`) before this revision was finalized -- see the correction report for the exact
-- queries run and their results.
--
-- Tenant isolation: every analytical table carries `installation_id` and is keyed
-- `(installation_id, id)`. Every reference to another analytical row is a COMPOSITE foreign key
-- `(installation_id, parent_id) REFERENCES parent(installation_id, id)`, never a plain `id`
-- reference -- this is what actually prevents a row under one installation from pointing at
-- another installation's data, at the database level, not just in application code. Every such
-- foreign key also cascades: `conversations` is the root of a hard-delete chain through
-- `messages` into `response_metrics`/`model_calls`, so a direct `DELETE FROM conversations`
-- removes every dependent row by itself. This cascade is invoked ONLY by the scheduled purge job
-- and the administrative immediate-erasure path -- never by ordinary ingestion of a delete
-- operation, which only inserts the tombstone and sets `conversations.deleted_at`/`purge_after`
-- (see design.md "Deletion and retention"); dependent rows stay physically present, merely
-- excluded from ordinary queries, for the whole retention window.
--
-- `deleted_conversations` is deliberately the one table with NO foreign key to `conversations`:
-- it is the permanent tombstone, and must survive after the row it describes has been cascaded
-- away by the purge.
--
-- Redundancy: `model_calls`/`response_metrics` keep a denormalized `conversation_id` (useful for
-- indexed per-conversation queries without a join through `messages`), but its consistency is
-- enforced, not assumed -- a second composite foreign key ties it to the same message's actual
-- conversation (see `messages_id_conversation_uniq` below), so it can never drift. Nothing is
-- kept that is a pure, always-safe-to-recompute aggregate: `response_metrics` carries no
-- `status`, token, cost, or call-count columns, since each is a plain read (a join to `messages`,
-- or a `SUM`/`COUNT` over `model_calls`) rather than a second copy that could disagree with its
-- source. `model_calls.continues` is dropped entirely: nothing in this schema, the API contract,
-- or any stated requirement consumes it -- it existed only as a guess at future value.

CREATE TABLE schema_migrations (
    version    TEXT PRIMARY KEY,
    applied_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- One row per enrolled telemetry identity (`telemetry_installation_id`, independent of Mini-Me's
-- own app-level installation_id -- see design.md "A separate, rotatable telemetry identity").
-- `token_hash` is sha256 of the bearer token; the token itself is never stored. `previous_*`
-- gives a short grace window during token rotation so a client that does not yet know whether
-- its rotate call committed can retry authenticated with either the old or the new token.
CREATE TABLE installations (
    installation_id            UUID PRIMARY KEY,
    token_hash                  BYTEA NOT NULL,
    previous_token_hash          BYTEA,
    previous_token_expires_at     TIMESTAMPTZ,
    channel                       TEXT NOT NULL CHECK (channel IN ('production', 'canary', 'dev')),
    created_at                     TIMESTAMPTZ NOT NULL DEFAULT now(),
    revoked_at                      TIMESTAMPTZ,
    -- 'self': the installation revoked its own credential (POST /v1/revoke). 'admin': revoked by
    -- an access-controlled administrative action, not requested by the client -- the official
    -- client remembers this distinctly and will not silently re-enroll in response to it (design.md
    -- "Distinguish voluntary self-revocation from administrative revocation").
    revoked_reason                   TEXT CHECK (revoked_reason IS NULL OR revoked_reason IN ('self', 'admin')),
    last_seen_at                     TIMESTAMPTZ,
    -- (Removed by 0002 at the end of this file: nothing about sharing is held per installation.)
    -- The consent this installation last reported, enforced server-side at every ingest
    -- regardless of what a given request claims. consent_rev is monotonic and returned from
    -- every consent-update call, so a client can tell a lost acknowledgement from a rejected one.
    share_metrics                     BOOLEAN NOT NULL DEFAULT false,
    share_history                      BOOLEAN NOT NULL DEFAULT false,
    consent_rev                         BIGINT NOT NULL DEFAULT 0,
    CHECK (previous_token_hash IS NULL OR previous_token_expires_at IS NOT NULL),
    CHECK (revoked_reason IS NULL OR revoked_at IS NOT NULL)
);
CREATE UNIQUE INDEX installations_token_hash_idx ON installations (token_hash);

CREATE TABLE conversations (
    installation_id   UUID NOT NULL REFERENCES installations(installation_id),
    id                 UUID NOT NULL,
    project_id          UUID NOT NULL,          -- which local Project this conversation belongs to
    channel              TEXT NOT NULL CHECK (channel IN ('production', 'canary', 'dev')),
    created_at             TIMESTAMPTZ NOT NULL,
    last_activity_at        TIMESTAMPTZ NOT NULL,
    -- The local sync_rev high-water mark; the upsert guard (not last_seq, which a title-only
    -- change never bumps locally -- see design.md).
    sync_rev                  BIGINT NOT NULL CHECK (sync_rev >= 0),
    -- NULL whenever this installation's share_history was off at the moment this row was
    -- ingested (including when only share_metrics is on and this row exists purely so
    -- model_calls/response_metrics have a foreign-key target -- see design.md "Metadata-only
    -- parent rows"). Never backfilled by a later upsert whose consent has changed.
    title                      TEXT,
    deleted_at                   TIMESTAMPTZ,
    purge_after                    TIMESTAMPTZ,
    received_at                      TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (installation_id, id),
    CHECK (last_activity_at >= created_at),
    CHECK ((deleted_at IS NULL) = (purge_after IS NULL)),
    CHECK (purge_after IS NULL OR purge_after >= deleted_at)
);
CREATE INDEX conversations_purge_idx ON conversations (purge_after) WHERE deleted_at IS NOT NULL;

CREATE TABLE messages (
    installation_id   UUID NOT NULL REFERENCES installations(installation_id),
    id                 UUID NOT NULL,
    channel            TEXT NOT NULL CHECK (channel IN ('production', 'canary', 'dev')),
    conversation_id     UUID NOT NULL,
    author_kind           TEXT NOT NULL CHECK (author_kind IN ('user', 'mini_me', 'system')),
    -- Which Mini-Me (or system action, or the user) produced this message -- needed to attribute
    -- a reply to a Mini-Me at the analytical layer; opaque text, not a provider/model name.
    author_id              TEXT NOT NULL,
    status                   TEXT NOT NULL CHECK (status IN ('complete', 'failed', 'cancelled')),
    reply_to                   UUID,
    -- This message's position within its conversation (1 + how many messages preceded it),
    -- assigned locally at creation -- independent of the event log's own sequence numbering.
    sequence_number              BIGINT NOT NULL CHECK (sequence_number > 0),
    -- NULL unless share_history was on at ingest time. Never attachments, text component
    -- metadata, or anything beyond the plain message text.
    content                        TEXT,
    created_at                       TIMESTAMPTZ NOT NULL,
    received_at                        TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (installation_id, id),
    FOREIGN KEY (installation_id, conversation_id) REFERENCES conversations(installation_id, id) ON DELETE CASCADE,
    -- The one shape every composite consistency/self-reference foreign key in this file targets
    -- (here and on model_calls/response_metrics below): column order fixed as
    -- (installation_id, <the id column>, conversation_id), declared inline as a table constraint
    -- -- not a separate trailing CREATE UNIQUE INDEX -- specifically so the self-referencing
    -- `reply_to` foreign key just below can target it within this same CREATE TABLE statement;
    -- Postgres rejects a self-referential composite foreign key that points at a unique index
    -- created in a later, separate statement (confirmed by running this migration -- see the
    -- correction report).
    UNIQUE (installation_id, id, conversation_id),
    -- A reply_to must name a message in the SAME conversation, under the SAME installation --
    -- never a different conversation's message, and never (since every column here is scoped by
    -- installation_id already) a different installation's.
    FOREIGN KEY (installation_id, reply_to, conversation_id) REFERENCES messages(installation_id, id, conversation_id) ON DELETE CASCADE,
    UNIQUE (installation_id, conversation_id, sequence_number)
);
CREATE INDEX messages_by_conversation ON messages (installation_id, conversation_id);

-- Never remotely 'running' -- the local-only transient status is resolved (to a terminal status,
-- including 'failed' with error_code = 'interrupted' on recovery) before a row is ever queued.
CREATE TABLE model_calls (
    installation_id   UUID NOT NULL REFERENCES installations(installation_id),
    id                 UUID NOT NULL,
    channel            TEXT NOT NULL CHECK (channel IN ('production', 'canary', 'dev')),
    conversation_id     UUID NOT NULL,
    message_id            UUID NOT NULL,
    call_id                UUID NOT NULL,
    run_id                  UUID NOT NULL,
    step_id                   TEXT,
    trait_id                   TEXT,
    provider                     TEXT NOT NULL,
    model                          TEXT NOT NULL,
    status                           TEXT NOT NULL CHECK (status IN ('success', 'failed', 'cancelled')),
    error_code                         TEXT,
    tokens_in                            INTEGER CHECK (tokens_in IS NULL OR tokens_in >= 0),
    tokens_out                             INTEGER CHECK (tokens_out IS NULL OR tokens_out >= 0),
    duration_ms                              INTEGER CHECK (duration_ms IS NULL OR duration_ms >= 0),
    -- Only meaningful for a streamed invocation; always NULL for a non-streaming one.
    ttft_ms                                     INTEGER CHECK (ttft_ms IS NULL OR (ttft_ms >= 0 AND duration_ms IS NOT NULL AND ttft_ms <= duration_ms)),
    cost_usd                                      NUMERIC(20, 10) CHECK (cost_usd IS NULL OR cost_usd >= 0),
    cost_source                                      TEXT CHECK (cost_source IS NULL OR cost_source IN ('reported', 'estimated')),
    started_at                                          TIMESTAMPTZ NOT NULL,
    -- Always set: only a terminal outcome is ever sent remotely (the local 'running' state never
    -- leaves the device).
    completed_at                                           TIMESTAMPTZ NOT NULL,
    received_at                                               TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (installation_id, id),
    FOREIGN KEY (installation_id, message_id, conversation_id) REFERENCES messages(installation_id, id, conversation_id) ON DELETE CASCADE,
    CHECK (completed_at >= started_at),
    -- Symmetric: validated directly (both directions rejected live against this exact table).
    CHECK ((cost_usd IS NULL) = (cost_source IS NULL))
);
CREATE INDEX model_calls_by_message ON model_calls (installation_id, message_id);
CREATE INDEX model_calls_by_conversation ON model_calls (installation_id, conversation_id);
CREATE INDEX model_calls_by_trait ON model_calls (installation_id, trait_id);

-- No `status`, token, cost, or call-count column -- see the file header. `error_code` stays:
-- a reply can fail for a reason no single model_calls row carries (e.g. a Workflow-level
-- `tool_rounds_used` after its last model call itself succeeded), so it is its own fact, not a
-- copy of anything.
CREATE TABLE response_metrics (
    installation_id    UUID NOT NULL REFERENCES installations(installation_id),
    message_id           UUID NOT NULL,
    channel               TEXT NOT NULL CHECK (channel IN ('production', 'canary', 'dev')),
    conversation_id         UUID NOT NULL,
    latency_ms                INTEGER NOT NULL CHECK (latency_ms >= 0),
    active_duration_ms           INTEGER NOT NULL CHECK (active_duration_ms >= 0 AND active_duration_ms <= latency_ms),
    ttft_ms                         INTEGER CHECK (ttft_ms IS NULL OR (ttft_ms >= 0 AND ttft_ms <= latency_ms)),
    error_code                         TEXT,
    completed_at                         TIMESTAMPTZ NOT NULL,
    received_at                            TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (installation_id, message_id),
    FOREIGN KEY (installation_id, message_id, conversation_id) REFERENCES messages(installation_id, id, conversation_id) ON DELETE CASCADE
);

-- Permanent. Never deleted, including after a conversation's retained data is purged -- this is
-- what makes "reject a late upsert" true both before AND after the hard purge runs. Deliberately
-- carries NO foreign key to `conversations`, so it is never cascaded away with the row it
-- describes.
CREATE TABLE deleted_conversations (
    installation_id   UUID NOT NULL REFERENCES installations(installation_id),
    conversation_id     UUID NOT NULL,
    deleted_at           TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (installation_id, conversation_id)
);

-- Fixed-window counters backing the rate limiter (design.md "Rate limiting"). A row with
-- installation_id = the fixed GLOBAL_SCOPE sentinel below is the aggregate, cross-installation
-- counter for a route; every other row is per-installation. Rows older than the longest
-- configured window are opportunistically deleted by a scheduled Function Trigger, not left to
-- grow forever.
CREATE TABLE rate_limit_counters (
    installation_id   UUID NOT NULL,   -- '00000000-0000-0000-0000-000000000000' means "every installation, aggregated"
    route              TEXT NOT NULL,
    window_start         TIMESTAMPTZ NOT NULL,
    count                   INTEGER NOT NULL DEFAULT 1 CHECK (count >= 0),
    PRIMARY KEY (installation_id, route, window_start)
);

INSERT INTO schema_migrations (version) VALUES ('0001_init');

-- ---------------------------------------------------------------------------------------------
-- services/telemetry/migrations/0002_share_content.sql (revision of 2026-12-07 -- design.md §6)
-- ---------------------------------------------------------------------------------------------

-- Whether a conversation shares its title and its messages' text, as the client decided once
-- when it created the conversation. Written the first time the conversation is ingested and
-- never updated by a later upsert; ingest stores `title`/`content` only where this is true,
-- whatever a request carries.
ALTER TABLE conversations ADD COLUMN share_content BOOLEAN NOT NULL DEFAULT false;

-- Nothing about sharing is held per installation any more: usage metrics have no consent tier,
-- and text sharing is the conversation's own flag above. `POST /v1/consent` is gone with them.
ALTER TABLE installations DROP COLUMN share_metrics;
ALTER TABLE installations DROP COLUMN share_history;
ALTER TABLE installations DROP COLUMN consent_rev;

INSERT INTO schema_migrations (version) VALUES ('0002_share_content');
