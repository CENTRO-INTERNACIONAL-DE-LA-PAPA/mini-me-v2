use rusqlite::{Transaction, params};

use crate::error::AppResult;
use crate::protocol::{AssetRef, Event, EventKind};

pub(super) fn apply_projection(tx: &Transaction<'_>, event: &Event) -> AppResult<()> {
    match &event.kind {
        EventKind::MessageCreated { message } => {
            // Read and written in one statement, so two messages never share a position.
            tx.execute(
                "INSERT INTO messages (id, conversation_id, author_kind, author_id, content, \
                 status, reply_to, attachments, text_components, created_at, sequence_number) \
                 SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, \
                 COALESCE(MAX(sequence_number), 0) + 1 FROM messages WHERE conversation_id = ?2",
                params![
                    message.id.to_string(),
                    event.conversation_id.to_string(),
                    message.author.kind.as_str(),
                    message.author.id,
                    message.content,
                    message.status.as_str(),
                    message.reply_to.map(|id| id.to_string()),
                    serde_json::to_string(&message.attachments)?,
                    serde_json::to_string(&message.text_components)?,
                    event.ts
                ],
            )?;
        }
        EventKind::MessageDelta { message_id, text } => {
            tx.execute(
                "UPDATE messages SET content = content || ?2 WHERE id = ?1",
                params![message_id.to_string(), text],
            )?;
        }
        // No projection: `message_views` reads progress from the events.
        EventKind::MessageProgress { .. } => {}
        EventKind::MessagePaused { message_id } => {
            tx.execute(
                "UPDATE messages SET status = 'paused' WHERE id = ?1",
                params![message_id.to_string()],
            )?;
        }
        EventKind::MessageResumed { message_id } => {
            tx.execute(
                "UPDATE messages SET status = 'streaming' WHERE id = ?1",
                params![message_id.to_string()],
            )?;
        }
        EventKind::StepStarted {
            message_id,
            step_id,
            step_type,
            name,
        } => {
            tx.execute(
                "INSERT INTO message_steps (message_id, position, step_id, type, name) \
                 SELECT ?1, COALESCE(MAX(position), 0) + 1, ?2, ?3, ?4 \
                 FROM message_steps WHERE message_id = ?1",
                params![message_id.to_string(), step_id, step_type, name],
            )?;
        }
        // A Step inside a loop starts once per iteration, so the latest run is completed.
        EventKind::StepCompleted {
            message_id,
            step_id,
            output,
        } => {
            tx.execute(
                "UPDATE message_steps SET output = ?3, done = 1 WHERE message_id = ?1 \
                 AND position = (SELECT MAX(position) FROM message_steps \
                 WHERE message_id = ?1 AND step_id = ?2)",
                params![message_id.to_string(), step_id, output],
            )?;
        }
        EventKind::ComponentAnswered {
            message_id,
            component_id,
            answer,
        } => {
            tx.execute(
                "UPDATE components SET answer = ?3 WHERE id = ?1 AND message_id = ?2 \
                 AND answer IS NULL",
                params![
                    component_id.to_string(),
                    message_id.to_string(),
                    serde_json::to_string(answer)?
                ],
            )?;
        }
        EventKind::MessageCompleted {
            message_id,
            content,
        } => {
            tx.execute(
                "UPDATE messages SET content = ?2, status = 'complete' WHERE id = ?1",
                params![message_id.to_string(), content],
            )?;
        }
        EventKind::MessageFailed { message_id, .. } => {
            tx.execute(
                "UPDATE messages SET status = 'failed' WHERE id = ?1",
                params![message_id.to_string()],
            )?;
        }
        EventKind::MessageCancelled { message_id } => {
            tx.execute(
                "UPDATE messages SET status = 'cancelled' WHERE id = ?1",
                params![message_id.to_string()],
            )?;
        }
        EventKind::AttachmentAdded { message_id, asset } => {
            let current: String = tx.query_row(
                "SELECT attachments FROM messages WHERE id = ?1",
                params![message_id.to_string()],
                |row| row.get(0),
            )?;
            let mut attachments: Vec<AssetRef> = serde_json::from_str(&current)?;
            attachments.push(asset.clone());
            tx.execute(
                "UPDATE messages SET attachments = ?2 WHERE id = ?1",
                params![message_id.to_string(), serde_json::to_string(&attachments)?],
            )?;
        }
        EventKind::ComponentAdded {
            message_id,
            component,
        } => {
            tx.execute(
                "INSERT INTO components \
                 (id, message_id, kind, version, preview, text, step_index, created_at, \
                 source_asset_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    component.id.to_string(),
                    message_id.to_string(),
                    component.kind,
                    component.version,
                    serde_json::to_string(&component.preview)?,
                    component.text,
                    component.step_index,
                    event.ts,
                    component.source_asset_id.map(|id| id.to_string())
                ],
            )?;
        }
        EventKind::LogicAdded { message_id, entry } => {
            tx.execute(
                "INSERT INTO message_logic \
                 (message_id, position, kind, text, correction, component_ids, step_index) \
                 SELECT ?1, COALESCE(MAX(position) + 1, 0), ?2, ?3, ?4, ?5, ?6 \
                 FROM message_logic WHERE message_id = ?1",
                params![
                    message_id.to_string(),
                    entry.kind.as_str(),
                    entry.text,
                    entry.correction,
                    serde_json::to_string(&entry.component_ids)?,
                    entry.step_index
                ],
            )?;
        }
        EventKind::ReactionAdded {
            message_id,
            emoji,
            by,
        } => {
            tx.execute(
                "INSERT OR IGNORE INTO reactions (message_id, emoji, by_kind, by_id) \
                 VALUES (?1, ?2, ?3, ?4)",
                params![message_id.to_string(), emoji, by.kind.as_str(), by.id],
            )?;
        }
        EventKind::ReactionRemoved {
            message_id,
            emoji,
            by,
        } => {
            tx.execute(
                "DELETE FROM reactions WHERE message_id = ?1 AND emoji = ?2 \
                 AND by_kind = ?3 AND by_id = ?4",
                params![message_id.to_string(), emoji, by.kind.as_str(), by.id],
            )?;
        }
    }
    Ok(())
}
