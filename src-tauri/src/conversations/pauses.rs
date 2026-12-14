use rusqlite::{OptionalExtension, params};
use serde::Deserialize;
use uuid::Uuid;

use crate::conversations::replies::{reply_event, streaming_reply};
use crate::conversations::usage;
use crate::error::{AppError, AppResult};
use crate::projects::store::{Project, ProjectState};
use crate::protocol::{Component, EventKind, MessageStatus, now_ms};

pub fn answer_code_run(
    project: &Project,
    message_id: Uuid,
    component_id: Uuid,
    approved: bool,
) -> AppResult<()> {
    let answer = serde_json::json!({ "approved": approved });
    reply_event(
        project,
        message_id,
        EventKind::ComponentAnswered {
            message_id,
            component_id,
            answer,
        },
    )
}

/// What a paused reply needs to resume; `state` is the sidecar's opaque resume state.
#[derive(Debug, Clone, PartialEq)]
pub struct PausedRun {
    pub message_id: Uuid,
    pub step_id: String,
    pub component_id: Uuid,
    pub run: serde_json::Value,
    pub output: Option<String>,
    pub state: String,
}

#[derive(Debug)]
pub struct Answered {
    pub paused: PausedRun,
    pub output: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum Answer {
    Approved { approved: bool },
    Written { text: String },
    Skipped { skipped: bool },
}

impl Answer {
    pub fn resumes(&self) -> bool {
        !matches!(self, Answer::Approved { approved: false })
    }

    fn text(&self) -> Option<&str> {
        match self {
            Answer::Written { text } => Some(text.trim()),
            _ => None,
        }
    }

    fn check(&self, written: bool) -> AppResult<()> {
        let fits = match self {
            Answer::Approved { .. } => !written,
            Answer::Written { text } => written && !text.trim().is_empty(),
            Answer::Skipped { skipped } => written && *skipped,
        };
        if fits {
            Ok(())
        } else {
            Err(AppError::new(
                "invalid_answer",
                "This answer doesn't fit the question asked.",
            ))
        }
    }

    fn stored(&self) -> serde_json::Value {
        match self {
            Answer::Approved { approved } => serde_json::json!({ "approved": approved }),
            Answer::Written { .. } => serde_json::json!({ "text": self.text() }),
            Answer::Skipped { .. } => serde_json::json!({ "skipped": true }),
        }
    }
}

/// Adds the `approval` component, saves `paused` and persists `message.paused` in one transaction.
pub fn pause_reply(
    project: &Project,
    paused: PausedRun,
    prompt: &str,
    written: bool,
) -> AppResult<()> {
    let mut state = project.lock();
    let conversation = streaming_reply(&state, paused.message_id)?;
    let message_id = paused.message_id;
    let component = Component {
        id: paused.component_id,
        kind: "approval".to_string(),
        version: 1,
        preview: if written {
            serde_json::json!({ "step_id": paused.step_id, "prompt": prompt, "answer": "text" })
        } else {
            serde_json::json!({ "step_id": paused.step_id, "prompt": prompt })
        },
        text: prompt.to_string(),
        source_asset_id: None,
        answer: serde_json::Value::Null,
        step_index: None,
    };
    let kinds = vec![
        EventKind::ComponentAdded {
            message_id,
            component,
        },
        EventKind::MessagePaused { message_id },
    ];
    state.persist_all(conversation, kinds, |tx| {
        tx.execute(
            "INSERT INTO paused_runs (message_id, step_id, component_id, run, output, state, \
             created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                message_id.to_string(),
                paused.step_id,
                paused.component_id.to_string(),
                serde_json::to_string(&paused.run)?,
                paused.output,
                paused.state,
                now_ms()
            ],
        )?;
        Ok(())
    })?;
    Ok(())
}

/// `not_paused` unless the reply waits for the approval `component_id`.
pub fn paused_run(project: &Project, message_id: Uuid, component_id: Uuid) -> AppResult<PausedRun> {
    let state = project.lock();
    paused_locked(&state, message_id, component_id).map(|(_, paused)| paused)
}

fn paused_locked(
    state: &ProjectState,
    message_id: Uuid,
    component_id: Uuid,
) -> AppResult<(Uuid, PausedRun)> {
    let not_paused = || AppError::new("not_paused", "This reply is not waiting for that answer.");
    let conversation = match state.message_place(message_id)? {
        Some((conversation, MessageStatus::Paused)) => conversation,
        _ => return Err(not_paused()),
    };
    let row = state
        .conn
        .query_row(
            "SELECT step_id, component_id, run, output, state FROM paused_runs \
             WHERE message_id = ?1",
            params![message_id.to_string()],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, Option<String>>(3)?,
                    row.get::<_, String>(4)?,
                ))
            },
        )
        .optional()?;
    let Some((step_id, stored_component, run, output, saved)) = row else {
        return Err(not_paused());
    };
    if stored_component != component_id.to_string() {
        return Err(not_paused());
    }
    let paused = PausedRun {
        message_id,
        step_id,
        component_id,
        run: serde_json::from_str(&run)?,
        output,
        state: saved,
    };
    Ok((conversation, paused))
}

/// Rejecting completes the reply as is; every other answer resumes it. Deletes and returns the
/// saved run.
pub fn answer_approval(
    project: &Project,
    message_id: Uuid,
    component_id: Uuid,
    answer: &Answer,
) -> AppResult<Answered> {
    let mut state = project.lock();
    let (conversation, paused) = paused_locked(&state, message_id, component_id)?;
    let approval = state
        .load_message_with(message_id, true)?
        .and_then(|(_, message)| {
            message
                .components
                .into_iter()
                .find(|c| c.id == component_id)
        });
    answer.check(
        approval
            .as_ref()
            .is_some_and(|c| c.preview["answer"] == "text"),
    )?;
    let output = answer.text().map(|text| {
        let questions = approval.as_ref().map_or("", |c| c.text.as_str());
        format!("I asked:\n{questions}\n\nThe user answered:\n{text}")
    });
    let mut kinds = vec![
        EventKind::ComponentAnswered {
            message_id,
            component_id,
            answer: answer.stored(),
        },
        EventKind::StepCompleted {
            message_id,
            step_id: paused.step_id.clone(),
            output: output.clone(),
        },
    ];
    let ends_the_reply = !answer.resumes();
    if !ends_the_reply {
        kinds.push(EventKind::MessageResumed { message_id });
    } else {
        let content = match &paused.output {
            Some(output) => output.clone(),
            None => state
                .load_message_with(message_id, false)?
                .map(|(_, message)| message.content)
                .unwrap_or_default(),
        };
        kinds.push(EventKind::MessageCompleted {
            message_id,
            content,
        });
    }
    let consent = state.consent();
    state.persist_all(conversation, kinds, |tx| {
        tx.execute(
            "DELETE FROM paused_runs WHERE message_id = ?1",
            params![message_id.to_string()],
        )?;
        if ends_the_reply {
            usage::end_of_reply(tx, &consent, message_id, None)?;
        }
        Ok(())
    })?;
    Ok(Answered { paused, output })
}
