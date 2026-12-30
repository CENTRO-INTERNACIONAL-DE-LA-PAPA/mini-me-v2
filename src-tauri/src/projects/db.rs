//! `project.sqlite` schema and migrations, versioned with `PRAGMA user_version`.

use std::path::Path;

use rusqlite::{Connection, OpenFlags};

use crate::error::{AppError, AppResult};

pub const SCHEMA_VERSION: i32 = 20;

/// Ordered migrations; entry `i` upgrades the schema from version `i` to `i + 1`.
const MIGRATIONS: &[&str] = &[
    r#"
CREATE TABLE project (
    id          TEXT PRIMARY KEY,
    name        TEXT NOT NULL,
    created_at  INTEGER NOT NULL
);

CREATE TABLE conversations (
    id                TEXT PRIMARY KEY,
    title             TEXT NOT NULL,
    created_at        INTEGER NOT NULL,
    last_activity_at  INTEGER NOT NULL,
    last_seq          INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE events (
    conversation_id  TEXT NOT NULL REFERENCES conversations(id),
    seq              INTEGER NOT NULL,
    id               TEXT NOT NULL UNIQUE,
    type             TEXT NOT NULL,
    ts               INTEGER NOT NULL,
    body             TEXT NOT NULL,
    PRIMARY KEY (conversation_id, seq)
);

CREATE TABLE messages (
    id               TEXT PRIMARY KEY,
    conversation_id  TEXT NOT NULL REFERENCES conversations(id),
    author_kind      TEXT NOT NULL,
    author_id        TEXT NOT NULL,
    content          TEXT NOT NULL,
    status           TEXT NOT NULL,
    reply_to         TEXT,
    attachments      TEXT NOT NULL,
    text_components  TEXT NOT NULL,
    created_at       INTEGER NOT NULL
);
CREATE INDEX messages_by_status ON messages(conversation_id, status);

CREATE TABLE reactions (
    message_id  TEXT NOT NULL REFERENCES messages(id),
    emoji       TEXT NOT NULL,
    by_kind     TEXT NOT NULL,
    by_id       TEXT NOT NULL,
    PRIMARY KEY (message_id, emoji, by_kind, by_id)
);

CREATE TABLE assets (
    id          TEXT PRIMARY KEY,
    name        TEXT NOT NULL,
    media_type  TEXT NOT NULL,
    size_bytes  INTEGER NOT NULL,
    source      TEXT NOT NULL,
    rel_path    TEXT NOT NULL,
    created_at  INTEGER NOT NULL
);
"#,
    r#"
CREATE TABLE components (
    id          TEXT PRIMARY KEY,
    message_id  TEXT NOT NULL REFERENCES messages(id),
    kind        TEXT NOT NULL,
    version     INTEGER NOT NULL,
    data        TEXT NOT NULL,
    text        TEXT NOT NULL,
    created_at  INTEGER NOT NULL
);
CREATE INDEX components_by_message ON components(message_id, created_at);
"#,
    r#"
CREATE TABLE message_steps (
    message_id  TEXT NOT NULL REFERENCES messages(id),
    position    INTEGER NOT NULL,
    step_id     TEXT NOT NULL,
    type        TEXT NOT NULL,
    name        TEXT NOT NULL,
    output      TEXT,
    done        INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (message_id, position)
);

ALTER TABLE components ADD COLUMN answer TEXT;

-- What a reply paused at an approval needs to resume. Not derived from events: it is
-- deleted once the approval is answered or the reply is stopped.
CREATE TABLE paused_runs (
    message_id    TEXT PRIMARY KEY REFERENCES messages(id),
    step_id       TEXT NOT NULL,
    component_id  TEXT NOT NULL,
    run           TEXT NOT NULL,
    output        TEXT,
    state         TEXT NOT NULL,
    created_at    INTEGER NOT NULL
);
"#,
    r#"
-- The Project Overview's own state: the summary the user asked for and the component they
-- featured. Always exactly one row.
CREATE TABLE overview (
    id                  INTEGER PRIMARY KEY CHECK (id = 1),
    summary             TEXT,
    summary_at          INTEGER,
    featured_component  TEXT REFERENCES components(id)
);
INSERT INTO overview (id) VALUES (1);
"#,
    r#"
-- The position in its reply's message_steps (minus 1) of the Step run that added it.
ALTER TABLE components ADD COLUMN step_index INTEGER;
"#,
    r#"
-- Who added an Asset, when the core records it rather than leaving it to the first message
-- that attaches it, such as Scribe for a document it drafted; null when nothing was recorded.
ALTER TABLE assets ADD COLUMN added_by_kind TEXT;
ALTER TABLE assets ADD COLUMN added_by_id TEXT;
"#,
    r#"
-- Every Asset records its author when it is created. Those stored before then get the author
-- of the first message that attaches them, else, for one the user imported, the user.
UPDATE assets SET (added_by_kind, added_by_id) = (
    SELECT m.author_kind, m.author_id FROM messages m, json_each(m.attachments) a
    WHERE json_extract(a.value, '$.id') = assets.id ORDER BY m.rowid LIMIT 1
) WHERE added_by_kind IS NULL;
UPDATE assets SET added_by_kind = 'user', added_by_id = COALESCE(
    (SELECT author_id FROM messages WHERE author_kind = 'user' LIMIT 1), ''
) WHERE added_by_kind IS NULL AND source = 'upload';
"#,
    r#"
-- Comment threads: each is a Conversation about a passage of a document, shown only in the
-- document view. The passage is anchored by UTF-16 offsets in the document's source and the
-- text it held, which finds it again when the offsets no longer point at it.
CREATE TABLE comment_threads (
    conversation_id  TEXT PRIMARY KEY REFERENCES conversations(id),
    asset_id         TEXT NOT NULL REFERENCES assets(id),
    passage_start    INTEGER NOT NULL,
    passage_end      INTEGER NOT NULL,
    quote            TEXT NOT NULL,
    resolved         INTEGER NOT NULL DEFAULT 0,
    created_at       INTEGER NOT NULL
);
CREATE INDEX comment_threads_by_asset ON comment_threads(asset_id);
"#,
    r#"
-- The Conversation a thread was opened from, when a Mini-Me opened it there by suggesting an
-- edit; null for a thread the user started.
ALTER TABLE comment_threads ADD COLUMN opened_from TEXT;
"#,
    r#"
-- Where a downloaded Asset came from, as JSON (`AssetOrigin`); null for every other Asset.
ALTER TABLE assets ADD COLUMN origin TEXT;
"#,
    r#"
-- Developer debug records, such as what Jev was asked and answered about a message. They are
-- kept apart from `events` so that opening a Conversation never reads them, and are read one
-- at a time when a debug block is expanded. The retired `routing.answered` events are
-- deleted, not moved here.
CREATE TABLE debug_records (
    message_id       TEXT NOT NULL REFERENCES messages(id),
    kind             TEXT NOT NULL,
    conversation_id  TEXT NOT NULL REFERENCES conversations(id),
    content          TEXT NOT NULL,
    created_at       INTEGER NOT NULL,
    PRIMARY KEY (message_id, kind)
);
CREATE INDEX debug_records_by_conversation ON debug_records(conversation_id);
DELETE FROM events WHERE type = 'routing.answered';
"#,
    r#"
-- A message may hold several debug records of one kind, such as one per model call of a reply,
-- kept in `position` order. SQLite cannot change a table's key in place, so the table is
-- rebuilt; Jev's records, one per message, keep position 0.
CREATE TABLE debug_records_new (
    message_id       TEXT NOT NULL REFERENCES messages(id),
    kind             TEXT NOT NULL,
    position         INTEGER NOT NULL,
    conversation_id  TEXT NOT NULL REFERENCES conversations(id),
    content          TEXT NOT NULL,
    created_at       INTEGER NOT NULL,
    PRIMARY KEY (message_id, kind, position)
);
INSERT INTO debug_records_new
    SELECT message_id, kind, 0, conversation_id, content, created_at FROM debug_records;
DROP TABLE debug_records;
ALTER TABLE debug_records_new RENAME TO debug_records;
CREATE INDEX debug_records_by_conversation ON debug_records(conversation_id);
"#,
    r#"
-- A hidden Asset is left out of every list the user sees; Traits still see it.
ALTER TABLE assets ADD COLUMN hidden INTEGER NOT NULL DEFAULT 0;
-- A component's data lives in its source Asset; the stored JSON is only what the UI shows.
ALTER TABLE components RENAME COLUMN data TO preview;
ALTER TABLE components ADD COLUMN source_asset_id TEXT;
"#,
    r#"
-- Suggested replacements of a document's passage, anchored like comment threads (UTF-16
-- offsets and `quote`, the passage's text when last saved) and merged against `base`, its text
-- when suggested. `state` is waiting, accepted, discarded or replaced.
CREATE TABLE suggestions (
    id             TEXT PRIMARY KEY,
    asset_id       TEXT NOT NULL REFERENCES assets(id) ON DELETE CASCADE,
    passage_start  INTEGER NOT NULL,
    passage_end    INTEGER NOT NULL,
    quote          TEXT NOT NULL,
    base           TEXT NOT NULL,
    text           TEXT NOT NULL,
    author_kind    TEXT NOT NULL,
    author_id      TEXT NOT NULL,
    state          TEXT NOT NULL,
    created_at     INTEGER NOT NULL
);
CREATE INDEX suggestions_by_asset ON suggestions(asset_id);
-- Threads are opened only by the user.
ALTER TABLE comment_threads DROP COLUMN opened_from;
"#,
    r#"
ALTER TABLE message_steps ADD COLUMN show_results INTEGER NOT NULL DEFAULT 0;
"#,
    r#"
CREATE TABLE message_logic (
    message_id     TEXT NOT NULL REFERENCES messages(id),
    position       INTEGER NOT NULL,
    kind           TEXT NOT NULL,
    text           TEXT NOT NULL,
    correction     TEXT,
    component_ids  TEXT NOT NULL,
    step_index     INTEGER,
    PRIMARY KEY (message_id, position)
);
"#,
    r#"
ALTER TABLE message_steps DROP COLUMN show_results;
"#,
    r#"
-- A conversation's sync revision, bumped on anything usage-data sync cares about. A title
-- change updates the row directly, without an event, so `last_seq` alone would miss it.
ALTER TABLE conversations ADD COLUMN sync_rev INTEGER NOT NULL DEFAULT 0;

-- Whether a conversation is shared with CIP, decided once from the "Share usage data" switch
-- when the conversation is created and never changed.
ALTER TABLE conversations ADD COLUMN share_content INTEGER NOT NULL DEFAULT 0;

-- A message's position within its conversation, independent of the event log's own `seq`
-- (which numbers every event, not only message creation). Backfilled below for every message
-- that predates this column, ordered by `created_at` then `id`.
ALTER TABLE messages ADD COLUMN sequence_number INTEGER
    CHECK (sequence_number IS NULL OR sequence_number > 0);
CREATE UNIQUE INDEX messages_conversation_sequence ON messages(conversation_id, sequence_number);
UPDATE messages SET sequence_number = (
    SELECT COUNT(*) FROM messages m2
    WHERE m2.conversation_id = messages.conversation_id
      AND (m2.created_at < messages.created_at
           OR (m2.created_at = messages.created_at AND m2.id <= messages.id))
) WHERE sequence_number IS NULL;

-- One row per model invocation, success or failure, captured independent of Developer Mode.
-- Written twice: 'running' when it starts, every outcome column still null, and again with a
-- terminal status once it resolves. A row still 'running' after a restart means the sidecar or
-- the app stopped mid-call; `usage::recover_interrupted_calls` sweeps these to 'failed'. Never
-- holds the model's input messages, system prompts, tool call arguments/results, retrieved
-- context, file attachments, credentials, or a raw provider error body -- only a normalized
-- `error_code`.
CREATE TABLE model_calls (
    id              TEXT NOT NULL PRIMARY KEY,
    message_id      TEXT NOT NULL REFERENCES messages(id),
    call_id         TEXT NOT NULL,
    run_id          TEXT NOT NULL,
    step_id         TEXT,
    trait_id        TEXT,
    provider        TEXT NOT NULL,
    model           TEXT NOT NULL,
    status          TEXT NOT NULL CHECK (status IN ('running', 'success', 'failed', 'cancelled')),
    error_code      TEXT,
    tokens_in       INTEGER CHECK (tokens_in IS NULL OR tokens_in >= 0),
    tokens_out      INTEGER CHECK (tokens_out IS NULL OR tokens_out >= 0),
    duration_ms     INTEGER CHECK (duration_ms IS NULL OR duration_ms >= 0),
    ttft_ms         INTEGER
        CHECK (ttft_ms IS NULL OR (ttft_ms >= 0 AND duration_ms IS NOT NULL AND ttft_ms <= duration_ms)),
    started_at      INTEGER NOT NULL,
    completed_at    INTEGER,
    -- A running call has no outcome field set at all yet; a terminal call always has one.
    CHECK (
        (status = 'running' AND completed_at IS NULL AND error_code IS NULL AND tokens_in IS NULL
            AND tokens_out IS NULL AND duration_ms IS NULL AND ttft_ms IS NULL)
        OR (status != 'running' AND completed_at IS NOT NULL)
    ),
    CHECK (completed_at IS NULL OR completed_at >= started_at)
);
CREATE INDEX model_calls_by_message ON model_calls(message_id);

-- One row per terminal reply. No status, token, cost or call-count column: each would only be
-- a copy of the message's own status or a SUM/COUNT over `model_calls`, read fresh instead.
-- `error_code` stays its own fact -- a reply can fail for a reason no single model call carries.
CREATE TABLE response_metrics (
    message_id         TEXT NOT NULL PRIMARY KEY REFERENCES messages(id),
    latency_ms         INTEGER NOT NULL CHECK (latency_ms >= 0),
    active_duration_ms INTEGER NOT NULL
        CHECK (active_duration_ms >= 0 AND active_duration_ms <= latency_ms),
    ttft_ms            INTEGER CHECK (ttft_ms IS NULL OR (ttft_ms >= 0 AND ttft_ms <= latency_ms)),
    error_code         TEXT,
    completed_at       INTEGER NOT NULL
);

-- The one telemetry identity a conversation ever syncs under, for its whole local life --
-- recorded before the first thing belonging to it is ever queued, and kept even after every
-- queued row for it has drained (so a later deletion can still tell whether a remote delete is
-- owed). `conversation_id` alone is the primary key: a second, different identity is never
-- recorded for a conversation that already has one -- if its original identity is later lost,
-- nothing further is queued for it under a new one; it simply stops syncing.
CREATE TABLE conversation_identities (
    conversation_id           TEXT NOT NULL PRIMARY KEY REFERENCES conversations(id),
    telemetry_installation_id TEXT NOT NULL,
    first_queued_at           INTEGER NOT NULL
);

-- A local durable queue of pointers ready to sync, drained in the order it was written -- never a
-- copy of the entity's content.
CREATE TABLE sync_outbox (
    id                         TEXT NOT NULL PRIMARY KEY,
    telemetry_installation_id  TEXT NOT NULL,
    entity_type                TEXT NOT NULL CHECK (entity_type IN
                                    ('conversation', 'message', 'response_metric', 'model_call')),
    entity_id                  TEXT NOT NULL,
    op                         TEXT NOT NULL CHECK (op IN ('upsert', 'delete')) DEFAULT 'upsert',
    queued_at                  INTEGER NOT NULL,
    CHECK (op = 'upsert' OR (op = 'delete' AND entity_type = 'conversation'))
);
CREATE INDEX sync_outbox_order ON sync_outbox(queued_at, id);
"#,
    r#"
-- Per-Asset version history; `number` 1 is the Original, and `deleted_at` marks removed
-- content while keeping the row. `asset_id` omits cascade so `.versions/` files are cleaned up
-- before an Asset row is deleted.
CREATE TABLE asset_versions (
    id             TEXT PRIMARY KEY,
    asset_id       TEXT NOT NULL REFERENCES assets(id),
    number         INTEGER NOT NULL,
    hash           TEXT NOT NULL,
    size_bytes     INTEGER NOT NULL,
    created_at     INTEGER NOT NULL,
    author_kind    TEXT,
    author_id      TEXT,
    reason         TEXT NOT NULL,
    restored_from  INTEGER,
    name           TEXT,
    deleted_at     INTEGER,
    UNIQUE (asset_id, number)
);
CREATE INDEX asset_versions_by_hash ON asset_versions(hash);

CREATE TABLE message_file_versions (
    message_id  TEXT NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
    version_id  TEXT NOT NULL REFERENCES asset_versions(id) ON DELETE CASCADE,
    PRIMARY KEY (message_id, version_id)
);
CREATE INDEX message_file_versions_by_version ON message_file_versions(version_id);

-- `checked_modified_at` is the file modified time last hashed; `versions_asked_at` is the
-- version count (not a timestamp) when "Keep all" was picked.
ALTER TABLE assets ADD COLUMN checked_modified_at INTEGER;
ALTER TABLE assets ADD COLUMN versions_asked_at INTEGER;
"#,
    r#"
-- Per-Project PDF library entries and their FTS5 full-text index. `tags` is stored as a JSON
-- array of strings and indexed in FTS5 as text; triggers keep the FTS5 table in sync.
CREATE TABLE library_documents (
    id                 TEXT PRIMARY KEY,
    asset_id           TEXT NOT NULL UNIQUE REFERENCES assets(id),
    extracted_asset_id TEXT REFERENCES assets(id),
    title              TEXT NOT NULL,
    summary            TEXT NOT NULL,
    tags               TEXT NOT NULL,
    source_url         TEXT,
    doi                TEXT,
    page_count         INTEGER,
    created_at         INTEGER NOT NULL,
    updated_at         INTEGER NOT NULL
);

CREATE VIRTUAL TABLE library_documents_fts USING fts5(
    title,
    summary,
    tags,
    content='library_documents',
    content_rowid='rowid',
    tokenize='unicode61 remove_diacritics 2'
);

CREATE TRIGGER library_documents_ai AFTER INSERT ON library_documents BEGIN
    INSERT INTO library_documents_fts(rowid, title, summary, tags)
    VALUES (new.rowid, new.title, new.summary, new.tags);
END;

CREATE TRIGGER library_documents_ad AFTER DELETE ON library_documents BEGIN
    INSERT INTO library_documents_fts(library_documents_fts, rowid, title, summary, tags)
    VALUES ('delete', old.rowid, old.title, old.summary, old.tags);
END;

CREATE TRIGGER library_documents_au AFTER UPDATE ON library_documents BEGIN
    INSERT INTO library_documents_fts(library_documents_fts, rowid, title, summary, tags)
    VALUES ('delete', old.rowid, old.title, old.summary, old.tags);
    INSERT INTO library_documents_fts(rowid, title, summary, tags)
    VALUES (new.rowid, new.title, new.summary, new.tags);
END;
"#,
];

/// A SQL condition that holds when the Conversation ID in `column` is not a comment thread's.
pub fn not_a_thread(column: &str) -> String {
    format!("{column} NOT IN (SELECT conversation_id FROM comment_threads)")
}

fn user_version(conn: &Connection) -> AppResult<i32> {
    Ok(conn.pragma_query_value(None, "user_version", |row| row.get(0))?)
}

/// Opens (creating if needed) a Project database and brings it to `SCHEMA_VERSION`.
/// A database from a newer app version is refused before anything is written.
pub fn open(path: &Path) -> AppResult<Connection> {
    let conn = Connection::open(path)?;
    let version = user_version(&conn)?;
    if version > SCHEMA_VERSION {
        return Err(AppError::new(
            "schema_too_new",
            "This Project was created by a newer version of Mini-Me. Update Mini-Me to open it.",
        ));
    }
    conn.query_row("PRAGMA journal_mode = WAL", [], |_| Ok(()))?;
    conn.pragma_update(None, "foreign_keys", true)?;

    if version < SCHEMA_VERSION {
        let tx = conn.unchecked_transaction()?;
        for migration in &MIGRATIONS[version as usize..SCHEMA_VERSION as usize] {
            tx.execute_batch(migration)?;
        }
        tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        tx.commit()?;
    }
    Ok(conn)
}

/// Whether the database was made by a newer app version than this one.
pub fn is_newer(conn: &Connection) -> AppResult<bool> {
    Ok(user_version(conn)? > SCHEMA_VERSION)
}

/// Opens a Project database for reading only, without migrating it.
pub fn open_read_only(path: &Path) -> AppResult<Connection> {
    Ok(Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// A database built by the first `n` migrations, holding the rows `seed` inserts.
    fn at_version(n: usize, seed: &str) -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("project.sqlite");
        let conn = Connection::open(&path).unwrap();
        for migration in &MIGRATIONS[..n] {
            conn.execute_batch(migration).unwrap();
        }
        conn.pragma_update(None, "user_version", n as i32).unwrap();
        conn.execute_batch(seed).unwrap();
        (dir, path)
    }

    #[test]
    fn a_version_6_database_fills_in_who_added_each_asset() {
        let (_dir, path) = at_version(
            6,
            "INSERT INTO conversations (id, title, created_at, last_activity_at) \
             VALUES ('c', 'Trial', 1, 1); \
             INSERT INTO messages (id, conversation_id, author_kind, author_id, content, \
             status, attachments, text_components, created_at) VALUES \
             ('m1', 'c', 'user', 'u', 'plot it', 'complete', '[]', '[]', 1), \
             ('m2', 'c', 'mini_me', 'plotter', 'done', 'complete', \
             '[{\"id\":\"saved\",\"name\":\"plot.csv\",\"media_type\":\"text/csv\",\
             \"size_bytes\":1}]', '[]', 2); \
             INSERT INTO assets (id, name, media_type, size_bytes, source, rel_path, \
             created_at) VALUES \
             ('saved', 'plot.csv', 'text/csv', 1, 'generated', 'assets/saved/plot.csv', 2), \
             ('upload', 'trial.csv', 'text/csv', 1, 'upload', 'assets/upload/trial.csv', 1);",
        );
        let conn = open(&path).unwrap();
        let added_by = |id: &str| -> (String, String) {
            conn.query_row(
                "SELECT added_by_kind, added_by_id FROM assets WHERE id = ?1",
                [id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap()
        };
        assert_eq!(added_by("saved"), ("mini_me".into(), "plotter".into()));
        assert_eq!(added_by("upload"), ("user".into(), "u".into()));
    }

    #[test]
    fn a_version_10_database_drops_jev_events() {
        let (_dir, path) = at_version(
            10,
            "INSERT INTO conversations (id, title, created_at, last_activity_at) \
             VALUES ('c', 'Trial', 1, 1); \
             INSERT INTO events (conversation_id, seq, id, type, ts, body) VALUES \
             ('c', 1, 'e1', 'message.created', 1, '{}'), \
             ('c', 2, 'e2', 'routing.answered', 1, '{}');",
        );
        let conn = open(&path).unwrap();
        let sql = "SELECT group_concat(type) FROM events";
        let types: String = conn.query_row(sql, [], |row| row.get(0)).unwrap();
        assert_eq!(types, "message.created");
    }

    #[test]
    fn a_version_11_database_keeps_jevs_records_at_position_0() {
        let (_dir, path) = at_version(
            11,
            "INSERT INTO conversations (id, title, created_at, last_activity_at) \
             VALUES ('c', 'Trial', 1, 1); \
             INSERT INTO messages (id, conversation_id, author_kind, author_id, content, \
             status, attachments, text_components, created_at) \
             VALUES ('m', 'c', 'user', 'u', 'hi', 'sent', '[]', '[]', 1); \
             INSERT INTO debug_records \
             (message_id, kind, conversation_id, content, created_at) VALUES ('m', 'jev', 'c', '{}', 1);",
        );
        let conn = open(&path).unwrap();
        let sql = "SELECT kind, position, content FROM debug_records WHERE message_id = 'm'";
        let row: (String, i64, String) = conn
            .query_row(sql, [], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
            .unwrap();
        assert_eq!(row, ("jev".into(), 0, "{}".into()));
    }

    #[test]
    fn a_version_12_database_keeps_its_components_as_previews() {
        let (_dir, path) = at_version(
            12,
            "INSERT INTO conversations (id, title, created_at, last_activity_at) \
             VALUES ('c', 'Trial', 1, 1); \
             INSERT INTO messages (id, conversation_id, author_kind, author_id, content, \
             status, attachments, text_components, created_at) \
             VALUES ('m', 'c', 'mini_me', 'x', '', 'complete', '[]', '[]', 1); \
             INSERT INTO components (id, message_id, kind, version, data, text, created_at) \
             VALUES ('k', 'm', 'table', 1, '{}', 't', 1); \
             INSERT INTO assets (id, name, media_type, size_bytes, source, rel_path, created_at) \
             VALUES ('a', 'f.csv', 'text/csv', 1, 'upload', 'assets/a/f.csv', 1);",
        );
        let conn = open(&path).unwrap();
        let sql = "SELECT preview, source_asset_id FROM components WHERE id = 'k'";
        let row: (String, Option<String>) = conn
            .query_row(sql, [], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap();
        assert_eq!(row, ("{}".into(), None));
        let hidden: bool = conn
            .query_row("SELECT hidden FROM assets WHERE id = 'a'", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert!(!hidden);
    }

    #[test]
    fn a_version_13_database_keeps_its_threads_and_deletes_suggestions_with_their_document() {
        let (_dir, path) = at_version(
            13,
            "INSERT INTO assets (id, name, media_type, size_bytes, source, rel_path, created_at) \
             VALUES ('a', 'r.qmd', 'text/x-quarto', 1, 'upload', 'assets/a/r.qmd', 1); \
             INSERT INTO conversations (id, title, created_at, last_activity_at) \
             VALUES ('c', 'Trial', 1, 1), ('t', 'Thread', 1, 1); \
             INSERT INTO comment_threads (conversation_id, asset_id, passage_start, passage_end, \
             quote, created_at, opened_from) VALUES ('t', 'a', 0, 1, 'x', 1, 'c');",
        );
        let conn = open(&path).unwrap();
        let threads: i64 = conn
            .query_row("SELECT count(*) FROM comment_threads", [], |row| row.get(0))
            .unwrap();
        assert_eq!(threads, 1);
        conn.execute("DELETE FROM comment_threads", []).unwrap();
        conn.execute_batch(
            "INSERT INTO suggestions (id, asset_id, passage_start, passage_end, quote, base, \
             text, author_kind, author_id, state, created_at) \
             VALUES ('s', 'a', 0, 1, 'x', 'x', 'y', 'mini_me', 'scribe', 'waiting', 1); \
             DELETE FROM assets WHERE id = 'a';",
        )
        .unwrap();
        let count: i64 = conn
            .query_row("SELECT count(*) FROM suggestions", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 0);
    }

    #[test]
    fn a_version_15_database_upgrades_and_stores_message_logic() {
        let (_dir, path) = at_version(
            15,
            "INSERT INTO conversations (id, title, created_at, last_activity_at) \
             VALUES ('c', 'Trial', 1, 1); \
             INSERT INTO messages (id, conversation_id, author_kind, author_id, content, \
             status, attachments, text_components, created_at) \
             VALUES ('m', 'c', 'mini_me', 'profiler', 'done', 'complete', '[]', '[]', 1);",
        );
        let conn = open(&path).unwrap();
        assert_eq!(user_version(&conn).unwrap(), SCHEMA_VERSION);
        conn.execute(
            "INSERT INTO message_logic \
             (message_id, position, kind, text, correction, component_ids, step_index) \
             VALUES ('m', 0, 'action', 'Read trial.csv', NULL, '[]', 0)",
            [],
        )
        .unwrap();
        let stored: (String, String, Option<i64>) = conn
            .query_row(
                "SELECT kind, text, step_index FROM message_logic WHERE message_id = 'm' \
                 AND position = 0",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        assert_eq!(stored, ("action".into(), "Read trial.csv".into(), Some(0)));
        assert!(
            conn.execute(
                "INSERT INTO message_logic \
                 (message_id, position, kind, text, correction, component_ids, step_index) \
                 VALUES ('missing', 0, 'action', 'orphan', NULL, '[]', NULL)",
                [],
            )
            .is_err()
        );
    }

    #[test]
    fn a_version_16_database_backfills_message_sequence_numbers_in_order() {
        let (_dir, path) = at_version(
            16,
            "INSERT INTO conversations (id, title, created_at, last_activity_at) \
             VALUES ('c', 'Trial', 1, 1); \
             INSERT INTO messages (id, conversation_id, author_kind, author_id, content, \
             status, attachments, text_components, created_at) VALUES \
             ('m1', 'c', 'user', 'u', 'first', 'complete', '[]', '[]', 100), \
             ('m2', 'c', 'mini_me', 'x', 'third', 'complete', '[]', '[]', 300), \
             ('m3', 'c', 'user', 'u', 'second', 'complete', '[]', '[]', 200);",
        );
        let conn = open(&path).unwrap();
        let seq = |id: &str| -> i64 {
            conn.query_row(
                "SELECT sequence_number FROM messages WHERE id = ?1",
                [id],
                |row| row.get(0),
            )
            .unwrap()
        };
        assert_eq!((seq("m1"), seq("m3"), seq("m2")), (1, 2, 3));
    }

    #[test]
    fn a_version_18_database_upgrades_and_stores_asset_versions() {
        let (_dir, path) = at_version(
            18,
            "INSERT INTO conversations (id, title, created_at, last_activity_at) \
             VALUES ('c', 'Trial', 1, 1); \
             INSERT INTO messages (id, conversation_id, author_kind, author_id, content, \
             status, attachments, text_components, created_at) VALUES \
             ('m1', 'c', 'mini_me', 'curator', 'done', 'complete', '[]', '[]', 1), \
             ('m2', 'c', 'mini_me', 'curator', 'again', 'complete', '[]', '[]', 2); \
             INSERT INTO assets (id, name, media_type, size_bytes, source, rel_path, created_at) \
             VALUES ('a', 'trial.csv', 'text/csv', 10, 'upload', 'assets/trial.csv', 1);",
        );
        let conn = open(&path).unwrap();
        assert_eq!(user_version(&conn).unwrap(), SCHEMA_VERSION);

        let asset: (String, Option<i64>, Option<i64>) = conn
            .query_row(
                "SELECT name, checked_modified_at, versions_asked_at FROM assets WHERE id = 'a'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        assert_eq!(asset, ("trial.csv".into(), None, None));

        let hash = "a".repeat(64);
        conn.execute(
            "INSERT INTO asset_versions \
             (id, asset_id, number, hash, size_bytes, created_at, author_kind, author_id, reason) \
             VALUES ('v1', 'a', 1, ?1, 10, 1, 'user', 'u', 'added'), \
                    ('v2', 'a', 2, ?1, 10, 2, NULL, NULL, 'changed_outside')",
            [hash.as_str()],
        )
        .unwrap();
        assert!(
            conn.execute(
                "INSERT INTO asset_versions \
                 (id, asset_id, number, hash, size_bytes, created_at, reason) \
                 VALUES ('v1-dup', 'a', 1, ?1, 10, 3, 'replaced')",
                [hash.as_str()],
            )
            .is_err()
        );

        conn.execute_batch(
            "INSERT INTO message_file_versions (message_id, version_id) \
             VALUES ('m1', 'v1'), ('m2', 'v2');",
        )
        .unwrap();

        let reads = || -> i64 {
            conn.query_row("SELECT COUNT(*) FROM message_file_versions", [], |row| {
                row.get(0)
            })
            .unwrap()
        };
        assert_eq!(reads(), 2);

        conn.execute("DELETE FROM messages WHERE id = 'm1'", [])
            .unwrap();
        assert_eq!(reads(), 1);

        conn.execute("DELETE FROM asset_versions WHERE id = 'v2'", [])
            .unwrap();
        assert_eq!(reads(), 0);

        assert!(
            conn.execute("DELETE FROM assets WHERE id = 'a'", [])
                .is_err()
        );
    }

    #[test]
    fn a_version_19_database_upgrades_and_indexes_library_documents() {
        let (_dir, path) = at_version(
            19,
            "INSERT INTO assets (id, name, media_type, size_bytes, source, rel_path, created_at) \
             VALUES ('a', 'canete_trial.pdf', 'application/pdf', 100, 'upload', \
             'assets/canete_trial.pdf', 1);",
        );
        let conn = open(&path).unwrap();
        assert_eq!(user_version(&conn).unwrap(), SCHEMA_VERSION);

        conn.execute(
            "INSERT INTO library_documents \
             (id, asset_id, title, summary, tags, created_at, updated_at) \
             VALUES ('d1', 'a', 'Cañete potato trial', 'Deficit irrigation study.', \
             '[\"drought\",\"potato\"]', 10, 10)",
            [],
        )
        .unwrap();

        let matches = |q: &str| -> i64 {
            conn.query_row(
                "SELECT COUNT(*) FROM library_documents_fts WHERE library_documents_fts MATCH ?1",
                [q],
                |row| row.get(0),
            )
            .unwrap()
        };
        assert_eq!(matches("\"canete\"*"), 1);
        assert_eq!(matches("\"drought\"*"), 1);

        conn.execute(
            "UPDATE library_documents SET summary = 'Frost tolerance study.' WHERE id = 'd1'",
            [],
        )
        .unwrap();
        assert_eq!(matches("\"irrigation\"*"), 0);
        assert_eq!(matches("\"frost\"*"), 1);

        conn.execute("DELETE FROM library_documents WHERE id = 'd1'", [])
            .unwrap();
        assert_eq!(matches("\"frost\"*"), 0);

        assert!(
            conn.execute(
                "INSERT INTO library_documents \
                 (id, asset_id, title, summary, tags, created_at, updated_at) \
                 VALUES ('d2', 'missing', 'Orphan', 'None', '[]', 10, 10)",
                [],
            )
            .is_err()
        );
    }

    #[test]
    fn newer_database_is_refused_and_unchanged() {
        let (_dir, path) = at_version(0, "");
        Connection::open(&path)
            .unwrap()
            .pragma_update(None, "user_version", SCHEMA_VERSION + 1)
            .unwrap();
        let before = std::fs::read(&path).unwrap();

        let err = open(&path).unwrap_err();
        assert_eq!(err.code, "schema_too_new");
        assert_eq!(std::fs::read(&path).unwrap(), before);
    }
}
