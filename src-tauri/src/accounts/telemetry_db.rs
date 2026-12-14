//! `telemetry.sqlite`: remote deletions owed by deleted Projects, kept outside every Project.

use std::path::Path;

use rusqlite::{Connection, params};
use uuid::Uuid;

use crate::conversations::outbox::OwedDelete;
use crate::error::AppResult;

const FILE_NAME: &str = "telemetry.sqlite";

pub fn open(config_dir: &Path) -> AppResult<Connection> {
    let conn = Connection::open(config_dir.join(FILE_NAME))?;
    conn.query_row("PRAGMA journal_mode = WAL", [], |_| Ok(()))?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS pending_deletes (
            id                         TEXT NOT NULL PRIMARY KEY,
            telemetry_installation_id  TEXT NOT NULL,
            conversation_id            TEXT NOT NULL,
            queued_at                  INTEGER NOT NULL,
            project_folder             TEXT NOT NULL
        );",
    )?;
    Ok(conn)
}

/// Called before the folder is removed; an instruction already stored is left alone.
pub fn keep(conn: &Connection, folder: &Path, deletes: &[OwedDelete]) -> AppResult<()> {
    for delete in deletes {
        conn.execute(
            "INSERT OR IGNORE INTO pending_deletes (id, telemetry_installation_id, \
             conversation_id, queued_at, project_folder) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                delete.operation_id.to_string(),
                delete.telemetry_installation_id,
                delete.conversation_id.to_string(),
                delete.queued_at,
                folder.to_string_lossy()
            ],
        )?;
    }
    Ok(())
}

pub fn forget(conn: &Connection, folder: &Path) -> AppResult<()> {
    conn.execute(
        "DELETE FROM pending_deletes WHERE project_folder = ?1",
        params![folder.to_string_lossy()],
    )?;
    Ok(())
}

pub fn remove(conn: &Connection, operations: &[Uuid]) -> AppResult<()> {
    for operation in operations {
        conn.execute(
            "DELETE FROM pending_deletes WHERE id = ?1",
            params![operation.to_string()],
        )?;
    }
    Ok(())
}
