use rusqlite::params;
use serde_json::Value;
use uuid::Uuid;

use crate::error::AppResult;
use crate::protocol::now_ms;

use super::ProjectState;

impl ProjectState {
    /// Replaces the message's only debug record of `kind`.
    pub fn put_debug_record(
        &self,
        conversation_id: Uuid,
        message_id: Uuid,
        kind: &str,
        content: &Value,
    ) -> AppResult<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO debug_records \
             (message_id, kind, position, conversation_id, content, created_at) \
             VALUES (?1, ?2, 0, ?3, ?4, ?5)",
            params![
                message_id.to_string(),
                kind,
                conversation_id.to_string(),
                content.to_string(),
                now_ms()
            ],
        )?;
        Ok(())
    }

    pub fn append_debug_record(
        &self,
        conversation_id: Uuid,
        message_id: Uuid,
        kind: &str,
        content: &Value,
    ) -> AppResult<()> {
        self.conn.execute(
            "INSERT INTO debug_records \
             (message_id, kind, position, conversation_id, content, created_at) \
             SELECT ?1, ?2, COALESCE(MAX(position) + 1, 0), ?3, ?4, ?5 FROM debug_records \
             WHERE message_id = ?1 AND kind = ?2",
            params![
                message_id.to_string(),
                kind,
                conversation_id.to_string(),
                content.to_string(),
                now_ms()
            ],
        )?;
        Ok(())
    }

    /// In the order they were written.
    pub fn debug_records(&self, message_id: Uuid, kind: &str) -> AppResult<Vec<Value>> {
        let mut statement = self.conn.prepare(
            "SELECT content FROM debug_records WHERE message_id = ?1 AND kind = ?2 \
             ORDER BY position",
        )?;
        let rows = statement.query_map(params![message_id.to_string(), kind], |row| {
            row.get::<_, String>(0)
        })?;
        let mut records = Vec::new();
        for content in rows {
            records.push(serde_json::from_str(&content?)?);
        }
        Ok(records)
    }

    pub fn clear_debug_records(&self) -> AppResult<()> {
        self.conn.execute("DELETE FROM debug_records", [])?;
        Ok(())
    }
}
