//! Conversations, with their messages in the submodules. Every message change goes through
//! `ProjectState::persist`, so it is stored as an event before anyone sees it.

pub mod components;
pub mod history;
pub mod outbox;
pub mod pauses;
pub mod replies;
pub mod usage;

use rusqlite::{Connection, params};
use serde::Serialize;
use uuid::Uuid;

use crate::accounts::settings::Consent;
use crate::conversations::outbox::Entity;
use crate::error::{AppError, AppResult};
use crate::projects::approvals;
use crate::projects::db;
use crate::projects::store::{Project, ProjectState, parse_id};
use crate::protocol::{new_id, now_ms};
use crate::sidecar::link::RunMiniMe;

pub const DEFAULT_TITLE: &str = "New conversation";
pub const INTERRUPTED: &str = "interrupted";

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ConversationSummary {
    pub id: Uuid,
    pub title: String,
    pub created_at: i64,
    pub last_activity_at: i64,
    pub status: Option<ConversationStatus>,
}

/// What the latest reply is doing, and which Mini-Me; only running or paused replies have one.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ConversationStatus {
    Running { mini_me: RunMiniMe },
    NeedsApproval { mini_me: RunMiniMe },
}

pub fn create(project: &Project) -> AppResult<ConversationSummary> {
    let state = project.lock();
    let tx = state.conn.unchecked_transaction()?;
    let summary = insert(&tx, &state.consent())?;
    tx.commit()?;
    Ok(summary)
}

/// Decides the Conversation's `share_content` once, from the switch as it stands now.
pub fn insert(conn: &Connection, consent: &Consent) -> AppResult<ConversationSummary> {
    let now = now_ms();
    let summary = ConversationSummary {
        id: new_id(),
        title: DEFAULT_TITLE.to_string(),
        created_at: now,
        last_activity_at: now,
        status: None,
    };
    conn.execute(
        "INSERT INTO conversations (id, title, created_at, last_activity_at, share_content) \
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            summary.id.to_string(),
            summary.title,
            now,
            now,
            consent.share
        ],
    )?;
    outbox::queue(
        conn,
        consent,
        summary.id,
        &[(Entity::Conversation, summary.id)],
    )?;
    Ok(summary)
}

pub fn title(project: &Project, conversation_id: Uuid) -> AppResult<String> {
    let state = project.lock();
    Ok(state.conn.query_row(
        "SELECT title FROM conversations WHERE id = ?1",
        params![conversation_id.to_string()],
        |row| row.get(0),
    )?)
}

/// Trims `title`; fails when it is empty.
pub fn rename(project: &Project, conversation_id: Uuid, title: &str) -> AppResult<()> {
    let title = title.trim();
    if title.is_empty() {
        return Err(AppError::invalid_input("A Conversation needs a title."));
    }
    let state = project.lock();
    state.require_conversation(conversation_id)?;
    // A title adds no event, so only queuing the upsert moves `sync_rev`.
    let tx = state.conn.unchecked_transaction()?;
    tx.execute(
        "UPDATE conversations SET title = ?1 WHERE id = ?2",
        params![title, conversation_id.to_string()],
    )?;
    outbox::queue(
        &tx,
        &state.consent(),
        conversation_id,
        &[(Entity::Conversation, conversation_id)],
    )?;
    tx.commit()?;
    Ok(())
}

/// Deletes all its rows in one transaction; saved files stay. Stop its running reply first.
pub fn delete(project: &Project, conversation_id: Uuid) -> AppResult<()> {
    let state = project.lock();
    state.require_conversation(conversation_id)?;
    delete_rows(&state, conversation_id)
}

pub fn delete_rows(state: &ProjectState, conversation_id: Uuid) -> AppResult<()> {
    let id = conversation_id.to_string();
    let messages = "SELECT id FROM messages WHERE conversation_id = ?1";
    let tx = state.conn.unchecked_transaction()?;
    // Before the rows: the deletion reads the identity that shared the Conversation.
    outbox::queue_delete(&tx, conversation_id)?;
    let statements = [
        format!(
            "UPDATE overview SET featured_component = NULL WHERE featured_component IN \
             (SELECT id FROM components WHERE message_id IN ({messages}))"
        ),
        format!("DELETE FROM paused_runs WHERE message_id IN ({messages})"),
        format!("DELETE FROM reactions WHERE message_id IN ({messages})"),
        format!("DELETE FROM components WHERE message_id IN ({messages})"),
        format!("DELETE FROM message_steps WHERE message_id IN ({messages})"),
        format!("DELETE FROM response_metrics WHERE message_id IN ({messages})"),
        format!("DELETE FROM model_calls WHERE message_id IN ({messages})"),
        "DELETE FROM conversation_identities WHERE conversation_id = ?1".to_string(),
        format!("DELETE FROM message_logic WHERE message_id IN ({messages})"),
        "DELETE FROM debug_records WHERE conversation_id = ?1".to_string(),
        "DELETE FROM messages WHERE conversation_id = ?1".to_string(),
        "DELETE FROM events WHERE conversation_id = ?1".to_string(),
        "DELETE FROM comment_threads WHERE conversation_id = ?1".to_string(),
        "DELETE FROM conversations WHERE id = ?1".to_string(),
    ];
    for statement in &statements {
        tx.execute(statement, params![id])?;
    }
    tx.commit()?;
    Ok(())
}

/// The sole user message (first 2000 chars) while the title is the default, so it is named once.
pub fn first_message_to_name(
    project: &Project,
    conversation_id: Uuid,
) -> AppResult<Option<String>> {
    let state = project.lock();
    state.require_conversation(conversation_id)?;
    let id = conversation_id.to_string();
    let title: String = state.conn.query_row(
        "SELECT title FROM conversations WHERE id = ?1",
        params![id],
        |r| r.get(0),
    )?;
    if title != DEFAULT_TITLE {
        return Ok(None);
    }
    let mut stmt = state.conn.prepare(
        "SELECT content FROM messages WHERE conversation_id = ?1 AND author_kind = 'user' \
         ORDER BY created_at, rowid LIMIT 2",
    )?;
    let contents: Vec<String> = stmt
        .query_map(params![id], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    Ok(match contents.as_slice() {
        [only] => Some(only.chars().take(2000).collect()),
        _ => None,
    })
}

/// Only replaces the default title, keeping one the user set meanwhile; returns whether it did.
pub fn set_title_if_default(
    project: &Project,
    conversation_id: Uuid,
    title: &str,
) -> AppResult<bool> {
    let title = title.trim();
    if title.is_empty() {
        return Ok(false);
    }
    let state = project.lock();
    let tx = state.conn.unchecked_transaction()?;
    let changed = tx.execute(
        "UPDATE conversations SET title = ?1 WHERE id = ?2 AND title = ?3",
        params![title, conversation_id.to_string(), DEFAULT_TITLE],
    )?;
    if changed > 0 {
        outbox::queue(
            &tx,
            &state.consent(),
            conversation_id,
            &[(Entity::Conversation, conversation_id)],
        )?;
    }
    tx.commit()?;
    Ok(changed > 0)
}

/// Conversations ordered by most recent activity first.
pub fn list(project: &Project) -> AppResult<Vec<ConversationSummary>> {
    let state = project.lock();
    let mut stmt = state.conn.prepare(&format!(
        "SELECT id, title, created_at, last_activity_at FROM conversations WHERE {} \
         ORDER BY last_activity_at DESC, created_at DESC",
        db::not_a_thread("id")
    ))?;
    let rows = stmt.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, i64>(2)?,
            row.get::<_, i64>(3)?,
        ))
    })?;
    let paused = approvals::paused_mini_mes(&state.conn)?;
    let mut conversations = Vec::new();
    for row in rows {
        let (id, title, created_at, last_activity_at) = row?;
        let id = parse_id(&id, "ID")?;
        conversations.push(ConversationSummary {
            id,
            title,
            created_at,
            last_activity_at,
            status: paused
                .get(&id)
                .map(|mini_me| ConversationStatus::NeedsApproval {
                    mini_me: mini_me.clone(),
                }),
        });
    }
    Ok(conversations)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conversations::components::{NewComponent, add_core_component};
    use crate::conversations::pauses::{PausedRun, pause_reply, paused_run};
    use crate::conversations::replies::{
        MAX_LOGIC_CHARS, NewLogicEntry, SendMessageInput, append_logic, complete_reply,
        recover_interrupted, send_message, start_reply,
    };
    use crate::projects::test_support::temp_project;
    use crate::protocol::{Author, AuthorKind, EventKind, LogicKind, MessageStatus};

    fn text(content: &str) -> SendMessageInput {
        SendMessageInput {
            content: content.to_string(),
            attachments: Vec::new(),
            text_components: Vec::new(),
        }
    }

    fn echo() -> Author {
        Author {
            kind: AuthorKind::System,
            id: "echo".to_string(),
        }
    }

    #[test]
    fn deleting_a_conversation_clears_every_table_that_points_at_it() {
        let (_dir, project) = temp_project();
        let gone = create(&project).unwrap().id;
        send_message(&project, gone, text("remove"), new_id()).unwrap();
        let state = project.lock();
        let conn = &state.conn;

        // Foreign keys are off while the rows are made, so the columns that point elsewhere
        // (such as a thread's asset) need no parent.
        conn.pragma_update(None, "foreign_keys", false).unwrap();
        let names = |sql: &str, arg: &str| -> Vec<String> {
            let mut stmt = conn.prepare(sql).unwrap();
            let rows = stmt.query_map(params![arg], |row| row.get(0)).unwrap();
            rows.collect::<Result<_, _>>().unwrap()
        };
        // Parents in the order their dependents are made: a component needs its message.
        for parent in ["conversations", "messages", "components"] {
            let tables = names(
                "SELECT m.name FROM sqlite_master m, pragma_foreign_key_list(m.name) f \
                 WHERE m.type = 'table' AND f.\"table\" = ?1",
                parent,
            );
            let parent_id: String = conn
                .query_row(&format!("SELECT id FROM {parent} LIMIT 1"), [], |row| {
                    row.get(0)
                })
                .unwrap();
            for table in tables {
                let column: String = conn
                    .query_row(
                        "SELECT \"from\" FROM pragma_foreign_key_list(?1) WHERE \"table\" = ?2",
                        params![table, parent],
                        |row| row.get(0),
                    )
                    .unwrap();
                let rows: i64 = conn
                    .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
                    .unwrap();
                if rows > 0 {
                    conn.execute(
                        &format!("UPDATE {table} SET {column} = ?1"),
                        params![parent_id],
                    )
                    .unwrap();
                    continue;
                }
                // A filler each column accepts; a TEXT primary key counts as not nullable.
                let columns = {
                    let mut info = conn
                        .prepare("SELECT name, \"notnull\", pk FROM pragma_table_info(?1)")
                        .unwrap();
                    let read = info
                        .query_map(params![table], |row| {
                            let needed = row.get::<_, i64>(1)? == 1 || row.get::<_, i64>(2)? > 0;
                            Ok((row.get::<_, String>(0)?, needed))
                        })
                        .unwrap();
                    read.collect::<Result<Vec<_>, _>>().unwrap()
                };
                let values: Vec<String> = columns
                    .iter()
                    .map(|(name, needed)| match (table.as_str(), name.as_str()) {
                        _ if *name == column => format!("'{parent_id}'"),
                        ("model_calls", "status") => "'running'".into(),
                        _ if !needed => "NULL".into(),
                        _ => "0".into(),
                    })
                    .collect();
                let sql = format!("INSERT INTO {table} VALUES ({})", values.join(", "));
                conn.execute(&sql, []).unwrap();
            }
        }
        conn.pragma_update(None, "foreign_keys", true).unwrap();
        drop(state);

        let kept = create(&project).unwrap().id;
        send_message(&project, kept, text("keep"), new_id()).unwrap();
        delete(&project, gone).unwrap();
        let ids: Vec<_> = list(&project).unwrap().into_iter().map(|c| c.id).collect();
        assert_eq!(ids, [kept]);
        let state = project.lock();
        let kept_messages: i64 = state
            .conn
            .query_row(
                "SELECT COUNT(*) FROM messages WHERE conversation_id = ?1",
                params![kept.to_string()],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(kept_messages, 1);
    }

    /// A Conversation whose reply to "q" is paused at an approval.
    fn paused_reply(written: bool) -> (tempfile::TempDir, Project, Uuid, PausedRun) {
        let (dir, project) = temp_project();
        let conversation = create(&project).unwrap().id;
        let question = send_message(&project, conversation, text("q"), new_id()).unwrap();
        let reply = start_reply(&project, conversation, question.id, echo()).unwrap();
        let paused = PausedRun {
            message_id: reply,
            step_id: "ask".into(),
            component_id: new_id(),
            run: serde_json::json!({ "input": { "text": "q" } }),
            output: Some("the plan".into()),
            state: "opaque".into(),
        };
        pause_reply(&project, paused.clone(), "Go on?", written).unwrap();
        (dir, project, conversation, paused)
    }

    #[test]
    fn interrupted_replies_are_marked_failed() {
        let (_dir, project) = temp_project();
        let conversation = create(&project).unwrap().id;
        let question = send_message(&project, conversation, text("q"), new_id()).unwrap();
        let reply = start_reply(&project, conversation, question.id, echo()).unwrap();

        recover_interrupted(&project).unwrap();

        let events = crate::projects::store::test_support::stored_events(&project, conversation);
        match &events.last().unwrap().kind {
            EventKind::MessageFailed { message_id, error } => {
                assert_eq!(*message_id, reply);
                assert_eq!(error.code, "interrupted");
            }
            other => panic!("expected message.failed, got {other:?}"),
        }

        let (_paused_dir, project, conversation, paused) = paused_reply(false);
        let err = send_message(&project, conversation, text("next"), new_id()).unwrap_err();
        assert_eq!(err.code, "reply_in_progress");

        recover_interrupted(&project).unwrap();
        let (_, message) = project
            .lock()
            .load_message_with(paused.message_id, true)
            .unwrap()
            .unwrap();
        assert_eq!(message.status, MessageStatus::Paused);
        assert_eq!(message.components[0].kind, "approval");
        let saved = paused_run(&project, paused.message_id, paused.component_id).unwrap();
        assert_eq!(saved, paused);
    }

    #[test]
    fn each_message_takes_the_next_position_in_its_own_conversation() {
        let (_dir, project) = temp_project();
        let first_conversation = create(&project).unwrap().id;
        let second_conversation = create(&project).unwrap().id;
        let question = send_message(&project, first_conversation, text("one"), new_id()).unwrap();
        let reply = start_reply(&project, first_conversation, question.id, echo()).unwrap();
        let elsewhere = send_message(&project, second_conversation, text("one"), new_id()).unwrap();

        let state = project.lock();
        let position = |message: Uuid| -> i64 {
            state
                .conn
                .query_row(
                    "SELECT sequence_number FROM messages WHERE id = ?1",
                    params![message.to_string()],
                    |row| row.get(0),
                )
                .unwrap()
        };
        assert_eq!(position(question.id), 1);
        assert_eq!(position(reply), 2, "consecutive within one Conversation");
        assert_eq!(
            position(elsewhere.id),
            1,
            "each Conversation counts from one"
        );
    }

    #[test]
    fn deleting_a_conversation_removes_its_logic_rows() {
        let (_dir, project) = temp_project();
        let add_with_logic = |prompt: &str, entry: NewLogicEntry| {
            let conv = create(&project).unwrap().id;
            let q = send_message(&project, conv, text(prompt), new_id()).unwrap();
            let reply = start_reply(&project, conv, q.id, echo()).unwrap();
            append_logic(&project, reply, None, entry).unwrap();
            conv
        };
        let gone = add_with_logic(
            "q1",
            NewLogicEntry {
                kind: LogicKind::Action,
                text: "Read trial.csv.".into(),
                correction: None,
                component_ids: Vec::new(),
            },
        );
        add_with_logic(
            "q2",
            NewLogicEntry {
                kind: LogicKind::Assumption,
                text: "Used sheet 1.".into(),
                correction: Some("Use sheet 2: ".into()),
                component_ids: Vec::new(),
            },
        );

        delete(&project, gone).unwrap();
        let remaining: i64 = project
            .lock()
            .conn
            .query_row("SELECT COUNT(*) FROM message_logic", [], |row| row.get(0))
            .unwrap();
        assert_eq!(remaining, 1);
    }

    #[test]
    fn append_logic_strips_foreign_components_and_rejects_finished_replies() {
        let (_dir, project) = temp_project();
        let start_with_component = |prompt: &str| {
            let conv = create(&project).unwrap().id;
            let q = send_message(&project, conv, text(prompt), new_id()).unwrap();
            let reply = start_reply(&project, conv, q.id, echo()).unwrap();
            let component = add_core_component(
                &project,
                reply,
                None,
                NewComponent {
                    kind: "approval".into(),
                    version: 1,
                    preview: serde_json::json!({ "step_id": "s", "prompt": "ok?" }),
                    text: "ok?".into(),
                    source_asset_id: None,
                },
            )
            .unwrap();
            (conv, reply, component)
        };
        let (c1, r1, own) = start_with_component("q1");
        let (_, _, foreign) = start_with_component("q2");

        append_logic(
            &project,
            r1,
            None,
            NewLogicEntry {
                kind: LogicKind::Action,
                text: "   ".into(),
                correction: None,
                component_ids: vec![own],
            },
        )
        .unwrap();
        append_logic(
            &project,
            r1,
            None,
            NewLogicEntry {
                kind: LogicKind::Action,
                text: format!("  {}  ", "a".repeat(MAX_LOGIC_CHARS + 50)),
                correction: None,
                component_ids: vec![own, foreign, own, new_id()],
            },
        )
        .unwrap();

        let opened = project
            .open(
                c1,
                Box::new(crate::projects::store::test_support::Collector::default()),
            )
            .unwrap();
        let logic = &opened.messages[1].logic;
        assert_eq!(logic.len(), 1);
        assert_eq!(logic[0].text.chars().count(), MAX_LOGIC_CHARS);
        assert_eq!(logic[0].component_ids, vec![own]);

        complete_reply(&project, r1).unwrap();
        let err = append_logic(
            &project,
            r1,
            None,
            NewLogicEntry {
                kind: LogicKind::Action,
                text: "Too late.".into(),
                correction: None,
                component_ids: Vec::new(),
            },
        )
        .unwrap_err();
        assert_eq!(err.code, "reply_finished");
    }
}
