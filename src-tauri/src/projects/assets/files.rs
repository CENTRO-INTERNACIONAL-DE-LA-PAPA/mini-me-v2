use std::collections::HashMap;

use serde::Serialize;
use uuid::Uuid;

use crate::error::AppResult;
use crate::projects::store::{Project, ProjectState, parse_id, unreadable};
use crate::projects::versions;
use crate::projects::{db, pdf_library};
use crate::protocol::{AssetRef, Author, TextComponent, TextComponentKind};

use super::{AssetOrigin, AssetSource, author};

/// An Asset as the Project's Files screen lists it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FileEntry {
    #[serde(flatten)]
    pub asset: AssetRef,
    pub source: AssetSource,
    /// Where a downloaded file came from.
    pub origin: Option<AssetOrigin>,
    /// When the Asset was registered, in milliseconds since the epoch.
    pub created_at: i64,
    /// When its file last changed, in milliseconds since the epoch; none when the file is missing.
    pub modified_at: Option<i64>,
    /// None for a file whose author was never recorded.
    pub added_by: Option<Author>,
    /// Conversations whose messages attach or reference the Asset, in order of first appearance.
    pub used_in: Vec<ConversationRef>,
    /// Undeleted ones only.
    pub version_count: i64,
    pub current_version: i64,
    /// True when undeleted versions reached the configured limit since the last Keep-all answer.
    pub version_limit_due: bool,
    /// True when this Asset has an entry in the Project's PDF library.
    pub indexed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ConversationRef {
    pub id: Uuid,
    pub title: String,
}

/// Every Asset of the Project the user can see, newest first, with who added it and where it is
/// used.
pub fn project_files(project: &Project, version_limit: u32) -> AppResult<Vec<FileEntry>> {
    let rows = visible_asset_rows(&project.lock())?;
    let mut entries = file_entries(project, rows)?;
    let state = project.lock();
    add_used_in(&state, &mut entries)?;
    let indexed = pdf_library::indexed_asset_ids(&state)?;
    let summaries = versions::summaries(&state, version_limit)?;
    for entry in &mut entries {
        entry.indexed = indexed.contains(&entry.asset.id);
        if let Some(summary) = summaries.get(&entry.asset.id) {
            entry.version_count = summary.count;
            entry.current_version = summary.current_number;
            entry.version_limit_due = summary.limit_due;
        }
    }
    Ok(entries)
}

struct AssetRow {
    id: String,
    name: String,
    media_type: String,
    source: String,
    created_at: i64,
    rel_path: String,
    added_by_kind: Option<String>,
    added_by_id: Option<String>,
    origin: Option<String>,
}

fn visible_asset_rows(state: &ProjectState) -> AppResult<Vec<AssetRow>> {
    let mut stmt = state.conn.prepare(
        "SELECT id, name, media_type, source, created_at, rel_path, \
         added_by_kind, added_by_id, origin FROM assets WHERE hidden = 0 \
         ORDER BY created_at DESC",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok(AssetRow {
            id: row.get(0)?,
            name: row.get(1)?,
            media_type: row.get(2)?,
            source: row.get(3)?,
            created_at: row.get(4)?,
            rel_path: row.get(5)?,
            added_by_kind: row.get(6)?,
            added_by_id: row.get(7)?,
            origin: row.get(8)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Every Asset the user can see whose file exists, newest first, with `used_in` left empty.
fn file_entries(project: &Project, rows: Vec<AssetRow>) -> AppResult<Vec<FileEntry>> {
    let mut entries = Vec::new();
    for row in rows {
        let id = parse_id(&row.id, "ID")?;
        let size_bytes = match versions::check(project, id) {
            Ok(Some(size_bytes)) => size_bytes,
            Ok(None) => continue,
            Err(error) if error.code == "not_found" => continue,
            Err(error) => return Err(error),
        };
        let modified_at = project
            .paths
            .resolve(&row.rel_path)
            .ok()
            .and_then(|path| std::fs::metadata(path).ok())
            .and_then(|m| m.modified().ok())
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|since| since.as_millis() as i64);
        entries.push(FileEntry {
            asset: AssetRef {
                id,
                name: row.name,
                media_type: row.media_type,
                size_bytes,
            },
            source: AssetSource::parse(&row.source).ok_or_else(|| unreadable("Asset"))?,
            origin: row.origin.and_then(|o| serde_json::from_str(&o).ok()),
            created_at: row.created_at,
            modified_at,
            added_by: author(row.added_by_kind, row.added_by_id),
            used_in: Vec::new(),
            version_count: 0,
            current_version: 0,
            version_limit_due: false,
            indexed: false,
        });
    }
    Ok(entries)
}

fn add_used_in(state: &ProjectState, entries: &mut [FileEntry]) -> AppResult<()> {
    let index: HashMap<Uuid, usize> = entries
        .iter()
        .enumerate()
        .map(|(i, e)| (e.asset.id, i))
        .collect();
    let mut stmt = state.conn.prepare(&format!(
        "SELECT m.conversation_id, c.title, m.attachments, m.text_components FROM messages m \
         JOIN conversations c ON c.id = m.conversation_id WHERE {} ORDER BY m.rowid",
        db::not_a_thread("c.id")
    ))?;
    let rows = stmt.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
        ))
    })?;
    for row in rows {
        let (conversation, title, attachments, text_components) = row?;
        let conversation = parse_id(&conversation, "ID")?;
        let attached: Vec<AssetRef> = serde_json::from_str(&attachments)?;
        let referenced: Vec<TextComponent> = serde_json::from_str(&text_components)?;
        let ids = attached.iter().map(|a| a.id).chain(
            referenced
                .iter()
                .filter(|t| t.kind == TextComponentKind::Asset)
                .map(|t| t.id),
        );
        for id in ids {
            let Some(entry) = index.get(&id).map(|&i| &mut entries[i]) else {
                continue;
            };
            if !entry.used_in.iter().any(|c| c.id == conversation) {
                entry.used_in.push(ConversationRef {
                    id: conversation,
                    title: title.clone(),
                });
            }
        }
    }
    Ok(())
}
