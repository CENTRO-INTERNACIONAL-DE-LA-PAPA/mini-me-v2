use std::collections::{HashMap, HashSet};

use rusqlite::types::Type;
use rusqlite::{OptionalExtension, params};
use uuid::Uuid;

use crate::conversations::history::ComponentLabel;
use crate::error::AppResult;
use crate::protocol::{
    AssetRef, Author, AuthorKind, Component, Event, EventKind, LogicEntry, LogicKind, Message,
    MessageStatus, MessageStep, MessageView, Progress, Reaction, TextComponent,
};

use super::{ProjectState, parse_id, unreadable};

impl ProjectState {
    /// The Conversation and status of a message, without reading its content or components.
    pub fn message_place(&self, message_id: Uuid) -> AppResult<Option<(Uuid, MessageStatus)>> {
        let row = self
            .conn
            .query_row(
                "SELECT conversation_id, status FROM messages WHERE id = ?1",
                params![message_id.to_string()],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
            )
            .optional()?;
        let Some((conversation, status)) = row else {
            return Ok(None);
        };
        let conversation = parse_id(&conversation, "message")?;
        let status = MessageStatus::parse(&status).ok_or_else(|| unreadable("message"))?;
        Ok(Some((conversation, status)))
    }

    /// Components' `data` is `null` unless `component_data` is set; `text` is always read.
    pub fn load_message_with(
        &self,
        message_id: Uuid,
        component_data: bool,
    ) -> AppResult<Option<(Uuid, Message)>> {
        Ok(self
            .messages_in(Scope::Message(message_id), component_data)?
            .into_iter()
            .next())
    }

    /// `scope`'s messages in creation order, with components (`data` if asked) and Steps.
    fn messages_in(&self, scope: Scope, component_data: bool) -> AppResult<Vec<(Uuid, Message)>> {
        let mut components = self.components_in(scope, component_data)?;
        let mut steps = self.steps_in(scope)?;
        let mut stmt = self.conn.prepare(&format!(
            "SELECT m.id, m.conversation_id, m.author_kind, m.author_id, m.content, m.status, \
             m.reply_to, m.attachments, m.text_components FROM messages m WHERE {} \
             ORDER BY m.rowid",
            scope.condition()
        ))?;
        let rows = stmt.query_map(params![scope.id()], |row| {
            Ok(MessageRow {
                id: row.get(0)?,
                conversation: row.get(1)?,
                author_kind: row.get(2)?,
                author_id: row.get(3)?,
                content: row.get(4)?,
                status: row.get(5)?,
                reply_to: row.get(6)?,
                attachments: row.get(7)?,
                text_components: row.get(8)?,
            })
        })?;
        let mut messages = Vec::new();
        for row in rows {
            let row = row?;
            let id = parse_id(&row.id, "message")?;
            let message = Message {
                id,
                author: Author {
                    kind: AuthorKind::parse(&row.author_kind)
                        .ok_or_else(|| unreadable("message"))?,
                    id: row.author_id,
                },
                content: row.content,
                status: MessageStatus::parse(&row.status).ok_or_else(|| unreadable("message"))?,
                reply_to: row
                    .reply_to
                    .map(|id| parse_id(&id, "message"))
                    .transpose()?,
                attachments: serde_json::from_str::<Vec<AssetRef>>(&row.attachments)?,
                text_components: serde_json::from_str::<Vec<TextComponent>>(&row.text_components)?,
                components: components.remove(&id).unwrap_or_default(),
                steps: steps.remove(&id).unwrap_or_default(),
            };
            messages.push((parse_id(&row.conversation, "message")?, message));
        }
        Ok(messages)
    }

    /// By message, in the order added; `preview` is `null` unless `with_preview` is set.
    fn components_in(
        &self,
        scope: Scope,
        with_preview: bool,
    ) -> AppResult<HashMap<Uuid, Vec<Component>>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT c.message_id, {} FROM components c \
             JOIN messages m ON m.id = c.message_id WHERE {} ORDER BY c.rowid",
            component_columns(with_preview),
            scope.condition(),
        ))?;
        let rows = stmt.query_map(params![scope.id()], |row| {
            Ok((row.get::<_, String>(0)?, ComponentRow::read(row, 1)?))
        })?;
        let mut components: HashMap<Uuid, Vec<Component>> = HashMap::new();
        for row in rows {
            let (message_id, raw) = row?;
            let message_id = parse_id(&message_id, "component")?;
            components
                .entry(message_id)
                .or_default()
                .push(raw.into_component()?);
        }
        Ok(components)
    }

    /// Started Steps by message, in order.
    fn steps_in(&self, scope: Scope) -> AppResult<HashMap<Uuid, Vec<MessageStep>>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT s.message_id, s.step_id, s.type, s.name, s.output, s.done \
             FROM message_steps s JOIN messages m ON m.id = s.message_id WHERE {} \
             ORDER BY s.message_id, s.position",
            scope.condition()
        ))?;
        let rows = stmt.query_map(params![scope.id()], |row| {
            Ok((
                row.get::<_, String>(0)?,
                MessageStep {
                    step_id: row.get(1)?,
                    step_type: row.get(2)?,
                    name: row.get(3)?,
                    output: row.get(4)?,
                    done: row.get(5)?,
                },
            ))
        })?;
        let mut steps: HashMap<Uuid, Vec<MessageStep>> = HashMap::new();
        for row in rows {
            let (message_id, step) = row?;
            let message_id = parse_id(&message_id, "Step")?;
            steps.entry(message_id).or_default().push(step);
        }
        Ok(steps)
    }

    /// 0-based index of `step_id`'s latest run among started Steps; `None` if it has not started.
    pub fn latest_step_index(&self, message_id: Uuid, step_id: &str) -> AppResult<Option<u32>> {
        let position: Option<u32> = self.conn.query_row(
            "SELECT MAX(position) FROM message_steps WHERE message_id = ?1 AND step_id = ?2",
            params![message_id.to_string(), step_id],
            |row| row.get(0),
        )?;
        Ok(position.map(|p| p - 1))
    }

    pub fn message_component_ids(&self, message_id: Uuid) -> AppResult<HashSet<Uuid>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id FROM components WHERE message_id = ?1")?;
        let rows = stmt.query_map(params![message_id.to_string()], |row| {
            row.get::<_, String>(0)
        })?;
        let mut ids = HashSet::new();
        for row in rows {
            ids.insert(parse_id(&row?, "component")?);
        }
        Ok(ids)
    }

    fn logic_in(&self, conversation_id: Uuid) -> AppResult<HashMap<Uuid, Vec<LogicEntry>>> {
        let mut stmt = self.conn.prepare(
            "SELECT l.message_id, l.kind, l.text, l.correction, l.component_ids, l.step_index \
             FROM message_logic l JOIN messages m ON m.id = l.message_id \
             WHERE m.conversation_id = ?1 ORDER BY l.message_id, l.position",
        )?;
        let rows = stmt.query_map(params![conversation_id.to_string()], |row| {
            Ok(LogicRow {
                message_id: row.get(0)?,
                kind: row.get(1)?,
                text: row.get(2)?,
                correction: row.get(3)?,
                component_ids: row.get(4)?,
                step_index: row.get(5)?,
            })
        })?;
        let mut logic: HashMap<Uuid, Vec<LogicEntry>> = HashMap::new();
        for row in rows {
            let (message_id, entry) = row?.into_entry()?;
            logic.entry(message_id).or_default().push(entry);
        }
        Ok(logic)
    }

    /// `None` unless a message of the Conversation holds it.
    pub fn conversation_component(
        &self,
        conversation_id: Uuid,
        component_id: Uuid,
    ) -> AppResult<Option<Component>> {
        let raw = self
            .conn
            .query_row(
                &format!(
                    "SELECT {} FROM components c JOIN messages m ON m.id = c.message_id \
                     WHERE m.conversation_id = ?1 AND c.id = ?2",
                    component_columns(true),
                ),
                params![conversation_id.to_string(), component_id.to_string()],
                |row| ComponentRow::read(row, 0),
            )
            .optional()?;
        raw.map(ComponentRow::into_component).transpose()
    }

    /// Each component's title and source file name, for its line in the history; reads no other
    /// part of its preview.
    pub fn component_labels(
        &self,
        conversation_id: Uuid,
    ) -> AppResult<HashMap<Uuid, ComponentLabel>> {
        let mut stmt = self.conn.prepare(
            "SELECT c.id, json_extract(c.preview, '$.title'), a.name \
             FROM components c JOIN messages m ON m.id = c.message_id \
             LEFT JOIN assets a ON a.id = c.source_asset_id WHERE m.conversation_id = ?1",
        )?;
        let rows = stmt.query_map(params![conversation_id.to_string()], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get::<_, Option<String>>(2)?,
            ))
        })?;
        let mut labels = HashMap::new();
        for row in rows {
            let (id, title, source) = row?;
            let title = title.filter(|t| !t.trim().is_empty());
            labels.insert(
                parse_id(&id, "component")?,
                ComponentLabel { title, source },
            );
        }
        Ok(labels)
    }

    /// The Conversation's tables and charts, newest first; reads no other part of their preview.
    pub fn shown_components(&self, conversation_id: Uuid) -> AppResult<Vec<ShownComponent>> {
        let mut stmt = self.conn.prepare(
            "SELECT c.id, c.kind, json_extract(c.preview, '$.title'), a.id, a.name \
             FROM components c JOIN messages m ON m.id = c.message_id \
             JOIN assets a ON a.id = c.source_asset_id \
             WHERE m.conversation_id = ?1 AND c.kind IN ('table', 'chart') ORDER BY c.rowid DESC",
        )?;
        let rows = stmt.query_map(params![conversation_id.to_string()], |row| {
            let uuid = |column: usize| {
                let text: String = row.get(column)?;
                Uuid::parse_str(&text).map_err(|e| {
                    rusqlite::Error::FromSqlConversionFailure(column, Type::Text, Box::new(e))
                })
            };
            Ok(ShownComponent {
                id: uuid(0)?,
                kind: row.get(1)?,
                title: row.get(2)?,
                source_id: uuid(3)?,
                source_name: row.get(4)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn streaming_messages(&self, conversation_id: Option<Uuid>) -> AppResult<Vec<MessageAt>> {
        self.messages_with_status(&[MessageStatus::Streaming], conversation_id)
    }

    pub fn messages_with_status(
        &self,
        statuses: &[MessageStatus],
        conversation_id: Option<Uuid>,
    ) -> AppResult<Vec<MessageAt>> {
        // The statuses are fixed identifiers, so listing them in the SQL text is safe.
        let listed: Vec<String> = statuses
            .iter()
            .map(|s| format!("'{}'", s.as_str()))
            .collect();
        let mut stmt = self.conn.prepare(&format!(
            "SELECT conversation_id, id FROM messages WHERE status IN ({}) \
             AND (?1 IS NULL OR conversation_id = ?1)",
            listed.join(", ")
        ))?;
        let rows = stmt.query_map(params![conversation_id.map(|id| id.to_string())], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        let mut result = Vec::new();
        for row in rows {
            let (conversation, message) = row?;
            result.push(MessageAt {
                conversation: parse_id(&conversation, "ID")?,
                message: parse_id(&message, "ID")?,
            });
        }
        Ok(result)
    }

    /// In creation order; components carry only `text`, which is all a history needs.
    pub fn conversation_messages(&self, conversation_id: Uuid) -> AppResult<Vec<Message>> {
        let messages = self.messages_in(Scope::Conversation(conversation_id), false)?;
        Ok(messages.into_iter().map(|(_, message)| message).collect())
    }

    /// Messages as the UI shows them, including what only events record; must match the fold in
    /// `src/protocol/eventStore.ts`.
    pub(super) fn message_views(&self, conversation_id: Uuid) -> AppResult<Vec<MessageView>> {
        let messages = self.messages_in(Scope::Conversation(conversation_id), true)?;
        let created: HashMap<String, i64> = self
            .conn
            .prepare("SELECT id, created_at FROM messages WHERE conversation_id = ?1")?
            .query_map(params![conversation_id.to_string()], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            })?
            .collect::<Result<_, _>>()?;
        let mut logic = self.logic_in(conversation_id)?;
        let mut views: Vec<MessageView> = messages
            .into_iter()
            .map(|(_, message)| {
                let id = message.id;
                MessageView {
                    created_at: created.get(&id.to_string()).copied().unwrap_or_default(),
                    logic: logic.remove(&id).unwrap_or_default(),
                    message,
                    reactions: Vec::new(),
                    progress: None,
                    failure: None,
                }
            })
            .collect();
        let index: HashMap<Uuid, usize> = views
            .iter()
            .enumerate()
            .map(|(i, v)| (v.message.id, i))
            .collect();

        // A re-added reaction is a new row, so `rowid` order is the UI's order.
        let mut stmt = self.conn.prepare(
            "SELECT r.message_id, r.emoji, r.by_kind, r.by_id FROM reactions r \
             JOIN messages m ON m.id = r.message_id WHERE m.conversation_id = ?1 \
             ORDER BY r.rowid",
        )?;
        let rows = stmt.query_map(params![conversation_id.to_string()], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
            ))
        })?;
        for row in rows {
            let (message_id, emoji, kind, by_id) = row?;
            let message_id = parse_id(&message_id, "reaction")?;
            let by = Author {
                kind: AuthorKind::parse(&kind).ok_or_else(|| unreadable("reaction"))?,
                id: by_id,
            };
            if let Some(&i) = index.get(&message_id) {
                views[i].reactions.push(Reaction { emoji, by });
            }
        }

        let mut stmt = self.conn.prepare(
            "SELECT body FROM events WHERE conversation_id = ?1 AND type IN \
             ('message.failed', 'message.progress', 'message.paused', 'message.resumed') \
             ORDER BY seq",
        )?;
        let bodies = stmt.query_map(params![conversation_id.to_string()], |row| {
            row.get::<_, String>(0)
        })?;
        let mut paused = HashSet::new();
        for body in bodies {
            let event: Event = serde_json::from_str(&body?)?;
            let view = |id: &Uuid| index.get(id).copied();
            match event.kind {
                EventKind::MessageFailed { message_id, error } => {
                    if let Some(i) = view(&message_id) {
                        views[i].failure = Some(error);
                    }
                }
                // Progress stays empty after resuming until the next progress event.
                EventKind::MessagePaused { message_id } => {
                    paused.insert(message_id);
                    if let Some(i) = view(&message_id) {
                        views[i].progress = None;
                    }
                }
                EventKind::MessageResumed { message_id } => {
                    paused.remove(&message_id);
                }
                EventKind::MessageProgress {
                    message_id,
                    label,
                    fraction,
                } => {
                    if let Some(i) = view(&message_id).filter(|_| !paused.contains(&message_id)) {
                        views[i].progress = Some(Progress { label, fraction });
                    }
                }
                _ => {}
            }
        }
        // Progress is shown only while a reply streams.
        for view in &mut views {
            if view.message.status != MessageStatus::Streaming {
                view.progress = None;
            }
        }
        Ok(views)
    }

    pub fn has_reaction(&self, message_id: Uuid, emoji: &str, by: &Author) -> AppResult<bool> {
        let found: Option<i64> = self
            .conn
            .query_row(
                "SELECT 1 FROM reactions WHERE message_id = ?1 AND emoji = ?2 \
                 AND by_kind = ?3 AND by_id = ?4",
                params![message_id.to_string(), emoji, by.kind.as_str(), by.id],
                |row| row.get(0),
            )
            .optional()?;
        Ok(found.is_some())
    }
}

/// The messages a read covers: one message, or every message of a Conversation.
#[derive(Clone, Copy)]
enum Scope {
    Message(Uuid),
    Conversation(Uuid),
}

impl Scope {
    /// The condition on the `messages` row `m` that selects the scope, with its ID as `?1`.
    fn condition(self) -> &'static str {
        match self {
            Scope::Message(_) => "m.id = ?1",
            Scope::Conversation(_) => "m.conversation_id = ?1",
        }
    }

    fn id(self) -> String {
        match self {
            Scope::Message(id) | Scope::Conversation(id) => id.to_string(),
        }
    }
}

/// A table or chart of a Conversation and its source file.
#[derive(Debug, Clone, PartialEq)]
pub struct ShownComponent {
    pub id: Uuid,
    pub kind: String,
    pub title: Option<String>,
    pub source_id: Uuid,
    pub source_name: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MessageAt {
    pub conversation: Uuid,
    pub message: Uuid,
}

struct MessageRow {
    id: String,
    conversation: String,
    author_kind: String,
    author_id: String,
    content: String,
    status: String,
    reply_to: Option<String>,
    attachments: String,
    text_components: String,
}

/// `preview` reads as `null` unless `with_preview` is set.
fn component_columns(with_preview: bool) -> String {
    let preview = if with_preview { "c.preview" } else { "'null'" };
    format!("c.id, c.kind, c.version, {preview}, c.text, c.answer, c.step_index, c.source_asset_id")
}

struct ComponentRow {
    id: String,
    kind: String,
    version: u32,
    preview: String,
    text: String,
    answer: Option<String>,
    step_index: Option<u32>,
    source_asset_id: Option<String>,
}

impl ComponentRow {
    /// Reads `component_columns` starting at column `first`.
    fn read(row: &rusqlite::Row<'_>, first: usize) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(first)?,
            kind: row.get(first + 1)?,
            version: row.get(first + 2)?,
            preview: row.get(first + 3)?,
            text: row.get(first + 4)?,
            answer: row.get(first + 5)?,
            step_index: row.get(first + 6)?,
            source_asset_id: row.get(first + 7)?,
        })
    }

    fn into_component(self) -> AppResult<Component> {
        Ok(Component {
            id: parse_id(&self.id, "component")?,
            kind: self.kind,
            version: self.version,
            preview: serde_json::from_str(&self.preview)?,
            text: self.text,
            source_asset_id: self
                .source_asset_id
                .as_deref()
                .map(|id| parse_id(id, "component"))
                .transpose()?,
            answer: self
                .answer
                .map(|a| serde_json::from_str(&a))
                .transpose()?
                .unwrap_or_default(),
            step_index: self.step_index,
        })
    }
}

struct LogicRow {
    message_id: String,
    kind: String,
    text: String,
    correction: Option<String>,
    component_ids: String,
    step_index: Option<u32>,
}

impl LogicRow {
    fn into_entry(self) -> AppResult<(Uuid, LogicEntry)> {
        Ok((
            parse_id(&self.message_id, "logic")?,
            LogicEntry {
                kind: LogicKind::parse(&self.kind).ok_or_else(|| unreadable("logic"))?,
                text: self.text,
                correction: self.correction,
                component_ids: serde_json::from_str(&self.component_ids)?,
                step_index: self.step_index,
            },
        ))
    }
}
