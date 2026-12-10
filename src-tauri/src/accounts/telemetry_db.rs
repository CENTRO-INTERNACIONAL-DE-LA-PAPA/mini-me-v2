//! `telemetry.sqlite`: durable remote-delete instructions for conversations whose Project was
//! deleted before they could sync. Lives in the OS app-config directory next to `settings.json`
//! -- outside every Project folder -- so deleting a Project can never take a pending delete down
//! with it (openspec/changes/2026-12-03-usage-data design.md, "Deletion durability").

use std::path::Path;

use rusqlite::{Connection, params};
use uuid::Uuid;

use crate::conversations::outbox::OwedDelete;
use crate::error::AppResult;

const FILE_NAME: &str = "telemetry.sqlite";

/// Opens (creating if needed) the telemetry database in `config_dir`.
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

/// Keeps the remote deletions a Project is about to take down with it, each under the identity
/// that shared the conversation, naming the folder whose removal they wait on. An instruction
/// already stored is left alone, so recording the same Project twice never asks the service to
/// delete the same conversation twice.
///
/// Called **before** the folder is removed, and the folder being gone is what makes an
/// instruction sendable (`telemetry_drain::owed_batch`). Both halves matter: a removal the app
/// does not survive must not lose the instructions, and a removal that fails must not have
/// tombstoned conversations that still exist.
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

/// Drops what was kept for a folder that is still there: its Project was not deleted after all,
/// and its own queue still owes whatever it owes.
pub fn forget(conn: &Connection, folder: &Path) -> AppResult<()> {
    conn.execute(
        "DELETE FROM pending_deletes WHERE project_folder = ?1",
        params![folder.to_string_lossy()],
    )?;
    Ok(())
}

pub fn remove(conn: &Connection, operations: &[Uuid]) -> AppResult<()> {
    for operation in operations {
        conn.execute("DELETE FROM pending_deletes WHERE id = ?1", params![operation.to_string()])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_in_the_config_dir_not_a_project_folder() {
        let dir = tempfile::tempdir().unwrap();
        let conn = open(dir.path()).unwrap();
        assert!(dir.path().join(FILE_NAME).is_file());
        conn.execute(
            "INSERT INTO pending_deletes (id, telemetry_installation_id, conversation_id, \
             queued_at, project_folder) VALUES ('op1', 'tid1', 'conv1', 1000, 'gone')",
            [],
        )
        .unwrap();
        let count: i64 =
            conn.query_row("SELECT count(*) FROM pending_deletes", [], |row| row.get(0)).unwrap();
        assert_eq!(count, 1);
    }

    #[test]
    fn reopening_keeps_existing_rows() {
        let dir = tempfile::tempdir().unwrap();
        open(dir.path())
            .unwrap()
            .execute(
                "INSERT INTO pending_deletes (id, telemetry_installation_id, conversation_id, \
                 queued_at, project_folder) VALUES ('op1', 'tid1', 'conv1', 1000, 'gone')",
                [],
            )
            .unwrap();
        let conn = open(dir.path()).unwrap();
        let count: i64 =
            conn.query_row("SELECT count(*) FROM pending_deletes", [], |row| row.get(0)).unwrap();
        assert_eq!(count, 1);
    }
}
