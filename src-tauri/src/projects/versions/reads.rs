//! Recording which file versions a reply read and finding reads whose content is now older.

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, OptionalExtension, params};
use uuid::Uuid;

use crate::error::AppResult;
use crate::projects::store::{Project, ProjectState, parse_id};

use super::StaleFileRead;
use super::check::check;

/// Syncs `asset_id` with disk and records its current version against `message_id`.
pub fn record_read(project: &Project, message_id: Uuid, asset_id: Uuid) -> AppResult<()> {
    check(project, asset_id)?;
    let state = project.lock();
    let version_id: Option<String> = state
        .conn
        .query_row(
            "SELECT id FROM asset_versions WHERE asset_id = ?1 ORDER BY number DESC LIMIT 1",
            params![asset_id.to_string()],
            |row| row.get(0),
        )
        .optional()?;
    let Some(version_id) = version_id else {
        return Ok(());
    };
    state.conn.execute(
        "INSERT OR IGNORE INTO message_file_versions (message_id, version_id) VALUES (?1, ?2)",
        params![message_id.to_string(), version_id],
    )?;
    Ok(())
}

struct ReadRow {
    message_id: String,
    asset_id: String,
    asset_name: String,
    version_id: String,
    version_number: i64,
    read_hash: String,
}

fn conversation_read_assets(state: &ProjectState, conversation_id: Uuid) -> AppResult<Vec<Uuid>> {
    state.require_conversation(conversation_id)?;
    let mut stmt = state.conn.prepare(
        "SELECT DISTINCT a.id \
         FROM messages m \
         JOIN message_file_versions mfv ON mfv.message_id = m.id \
         JOIN asset_versions v ON v.id = mfv.version_id \
         JOIN assets a ON a.id = v.asset_id \
         WHERE m.conversation_id = ?1 AND a.hidden = 0",
    )?;
    let rows = stmt.query_map(params![conversation_id.to_string()], |row| {
        row.get::<_, String>(0)
    })?;
    let mut ids = Vec::new();
    for row in rows {
        ids.push(parse_id(&row?, "ID")?);
    }
    Ok(ids)
}

fn load_conversation_reads(conn: &Connection, conversation_id: Uuid) -> AppResult<Vec<ReadRow>> {
    let mut stmt = conn.prepare(
        "SELECT m.id, a.id, a.name, rv.id, rv.number, rv.hash \
         FROM messages m \
         JOIN message_file_versions mfv ON mfv.message_id = m.id \
         JOIN asset_versions rv ON rv.id = mfv.version_id \
         JOIN assets a ON a.id = rv.asset_id \
         WHERE m.conversation_id = ?1 AND a.hidden = 0 \
         ORDER BY m.rowid, a.id, rv.number DESC",
    )?;
    let rows = stmt.query_map(params![conversation_id.to_string()], |row| {
        Ok(ReadRow {
            message_id: row.get(0)?,
            asset_id: row.get(1)?,
            asset_name: row.get(2)?,
            version_id: row.get(3)?,
            version_number: row.get(4)?,
            read_hash: row.get(5)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn load_current_hashes(
    conn: &Connection,
    asset_ids: &HashSet<Uuid>,
) -> AppResult<HashMap<Uuid, String>> {
    let mut stmt = conn.prepare(
        "SELECT hash FROM asset_versions WHERE asset_id = ?1 ORDER BY number DESC LIMIT 1",
    )?;
    let mut hashes = HashMap::with_capacity(asset_ids.len());
    for &asset_id in asset_ids {
        let hash: Option<String> = stmt
            .query_row(params![asset_id.to_string()], |row| row.get(0))
            .optional()?;
        if let Some(hash) = hash {
            hashes.insert(asset_id, hash);
        }
    }
    Ok(hashes)
}

/// Returns each reply's read files whose read content hash differs from the file's current hash.
pub fn stale_reads(project: &Project, conversation_id: Uuid) -> AppResult<Vec<StaleFileRead>> {
    let asset_ids = conversation_read_assets(&project.lock(), conversation_id)?;
    if asset_ids.is_empty() {
        return Ok(Vec::new());
    }
    let mut present = HashSet::new();
    for asset_id in asset_ids {
        match check(project, asset_id) {
            Ok(Some(_)) => {
                present.insert(asset_id);
            }
            Ok(None) => {}
            Err(error) if error.code == "not_found" => {}
            Err(error) => return Err(error),
        }
    }
    if present.is_empty() {
        return Ok(Vec::new());
    }
    let (reads, current_hashes) = {
        let state = project.lock();
        (
            load_conversation_reads(&state.conn, conversation_id)?,
            load_current_hashes(&state.conn, &present)?,
        )
    };
    let mut seen = HashSet::new();
    let mut stale = Vec::new();
    for row in reads {
        let message_id = parse_id(&row.message_id, "ID")?;
        let asset_id = parse_id(&row.asset_id, "ID")?;
        if !present.contains(&asset_id) || !seen.insert((message_id, asset_id)) {
            continue;
        }
        if current_hashes
            .get(&asset_id)
            .is_some_and(|current| *current != row.read_hash)
        {
            stale.push(StaleFileRead {
                message_id,
                asset_id,
                asset_name: row.asset_name,
                version_id: parse_id(&row.version_id, "ID")?,
                version_number: row.version_number,
            });
        }
    }
    Ok(stale)
}
