//! A reply's usage data. Holds no prompt, tool argument or raw provider error, only normalized codes.

use rusqlite::{Connection, params};
use uuid::Uuid;

use crate::accounts::settings::Consent;
use crate::conversations::outbox::{self, Entity};
use crate::conversations::replies::INTERRUPTED;
use crate::error::AppResult;
use crate::projects::store::{Project, parse_id};
use crate::protocol::now_ms;
use crate::sidecar::link::ModelCallStatus;

pub struct Started {
    pub id: Uuid,
    pub message_id: Uuid,
    pub call_id: Uuid,
    pub run_id: Uuid,
    pub step_id: Option<String>,
    pub trait_id: Option<Uuid>,
    pub provider: String,
    pub model: String,
}

pub struct Finished {
    pub id: Uuid,
    pub status: ModelCallStatus,
    pub error_code: Option<String>,
    pub tokens_in: Option<i64>,
    pub tokens_out: Option<i64>,
    pub duration_ms: Option<i64>,
    pub ttft_ms: Option<i64>,
}

impl Finished {
    fn ttft_within_duration(&self) -> Option<i64> {
        match (self.ttft_ms, self.duration_ms) {
            (Some(ttft), Some(duration)) if (0..=duration).contains(&ttft) => Some(ttft),
            _ => None,
        }
    }
}

fn status_name(status: ModelCallStatus) -> &'static str {
    match status {
        ModelCallStatus::Success => "success",
        ModelCallStatus::Failed => "failed",
        ModelCallStatus::Cancelled => "cancelled",
    }
}

/// Stores nothing once the reply has ended, or the row would never be resolved.
pub fn call_started(conn: &Connection, call: &Started) -> AppResult<()> {
    conn.execute(
        "INSERT INTO model_calls (id, message_id, call_id, run_id, step_id, trait_id, provider, \
         model, status, started_at) \
         SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'running', ?9 \
         FROM messages WHERE id = ?2 AND status IN ('streaming', 'paused')",
        params![
            call.id.to_string(),
            call.message_id.to_string(),
            call.call_id.to_string(),
            call.run_id.to_string(),
            call.step_id,
            call.trait_id.map(|id| id.to_string()),
            call.provider,
            call.model,
            now_ms()
        ],
    )?;
    Ok(())
}

/// A late finish never rewrites an invocation already resolved.
pub fn call_finished(conn: &Connection, call: &Finished) -> AppResult<()> {
    conn.execute(
        "UPDATE model_calls SET status = ?2, error_code = ?3, tokens_in = ?4, tokens_out = ?5, \
         duration_ms = ?6, ttft_ms = ?7, completed_at = MAX(started_at, ?8) \
         WHERE id = ?1 AND status = 'running'",
        params![
            call.id.to_string(),
            status_name(call.status),
            call.error_code,
            call.tokens_in,
            call.tokens_out,
            call.duration_ms,
            call.ttft_within_duration(),
            now_ms()
        ],
    )?;
    Ok(())
}

/// Cancels running invocations, records the metrics and queues it all, in the caller's transaction.
pub fn end_of_reply(
    conn: &Connection,
    consent: &Consent,
    message_id: Uuid,
    error_code: Option<&str>,
) -> AppResult<()> {
    let reply = reply_row(conn, message_id)?;
    cancel_running_calls(conn, reply.message_id)?;
    record_response_metrics(conn, &reply, error_code)?;
    queue_for_sync(conn, consent, &reply)
}

fn queue_for_sync(conn: &Connection, consent: &Consent, reply: &Reply) -> AppResult<()> {
    let mut queued = vec![
        (Entity::Conversation, reply.conversation_id),
        (Entity::Message, reply.message_id),
        (Entity::ResponseMetric, reply.message_id),
    ];
    let mut stmt = conn.prepare("SELECT id FROM model_calls WHERE message_id = ?1")?;
    let calls = stmt.query_map(params![reply.message_id.to_string()], |row| {
        row.get::<_, String>(0)
    })?;
    for call in calls {
        queued.push((Entity::ModelCall, parse_id(&call?, "model call")?));
    }
    outbox::queue(conn, consent, reply.conversation_id, &queued)
}

struct Reply {
    message_id: Uuid,
    conversation_id: Uuid,
    created_at: i64,
}

fn reply_row(conn: &Connection, message_id: Uuid) -> AppResult<Reply> {
    let (conversation_id, created_at) = conn.query_row(
        "SELECT conversation_id, created_at FROM messages WHERE id = ?1",
        params![message_id.to_string()],
        |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
    )?;
    Ok(Reply {
        message_id,
        conversation_id: parse_id(&conversation_id, "Conversation")?,
        created_at,
    })
}

/// An end before its start is held to the start, for a clock put back in between.
fn cancel_running_calls(conn: &Connection, message_id: Uuid) -> AppResult<()> {
    conn.execute(
        "UPDATE model_calls SET status = 'cancelled', completed_at = MAX(started_at, ?2) \
         WHERE message_id = ?1 AND status = 'running'",
        params![message_id.to_string(), now_ms()],
    )?;
    Ok(())
}

/// Runs before `conversations::replies::recover_interrupted`, and must never refuse a row.
pub fn recover_interrupted_calls(project: &Project) -> AppResult<()> {
    project.lock().conn.execute(
        "UPDATE model_calls SET status = 'failed', error_code = ?1, \
         completed_at = MAX(started_at, ?2) \
         WHERE status = 'running'",
        params![INTERRUPTED, now_ms()],
    )?;
    Ok(())
}

/// Read from the reply's events, not its model calls, which overlap and need not write visible text.
fn record_response_metrics(
    conn: &Connection,
    reply: &Reply,
    error_code: Option<&str>,
) -> AppResult<()> {
    let id = reply.message_id.to_string();
    let conversation_id = reply.conversation_id.to_string();
    let span = reply_span(conn, &conversation_id, &id)?;
    let completed_at = span.ended_at.unwrap_or_else(now_ms);
    let latency_ms = (completed_at - reply.created_at).max(0);
    let ttft_ms = span
        .first_text_at
        .map(|at| (at - reply.created_at).clamp(0, latency_ms));
    let active_duration_ms = (latency_ms - span.paused_ms).max(0);
    conn.execute(
        "INSERT INTO response_metrics (message_id, latency_ms, active_duration_ms, ttft_ms, \
         error_code, completed_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            id,
            latency_ms,
            active_duration_ms,
            ttft_ms,
            error_code,
            completed_at
        ],
    )?;
    Ok(())
}

#[derive(Default)]
struct ReplySpan {
    first_text_at: Option<i64>,
    paused_ms: i64,
    ended_at: Option<i64>,
}

fn reply_span(conn: &Connection, conversation_id: &str, message_id: &str) -> AppResult<ReplySpan> {
    let mut stmt = conn.prepare(
        "SELECT type, ts, json_extract(body, '$.payload.text') FROM events \
         WHERE conversation_id = ?1 AND json_extract(body, '$.payload.message_id') = ?2 \
           AND type IN ('message.delta', 'message.paused', 'message.resumed', \
                        'message.completed', 'message.failed', 'message.cancelled') \
         ORDER BY seq",
    )?;
    let mut rows = stmt.query(params![conversation_id, message_id])?;
    let mut span = ReplySpan::default();
    let mut paused_since: Option<i64> = None;
    while let Some(row) = rows.next()? {
        let kind: String = row.get(0)?;
        let ts: i64 = row.get(1)?;
        match kind.as_str() {
            "message.delta" => {
                let text: Option<String> = row.get(2)?;
                if span.first_text_at.is_none() && text.is_some_and(|text| !text.is_empty()) {
                    span.first_text_at = Some(ts);
                }
            }
            "message.paused" => paused_since = Some(ts),
            "message.resumed" => {
                if let Some(since) = paused_since.take() {
                    span.paused_ms += (ts - since).max(0);
                }
            }
            _ => span.ended_at = Some(ts),
        }
    }
    if let Some(since) = paused_since {
        span.paused_ms += (span.ended_at.unwrap_or(since) - since).max(0);
    }
    Ok(span)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conversations::create;
    use crate::conversations::replies::{
        SendMessageInput, append_delta, cancel_reply, complete_reply, fail_reply,
        recover_interrupted, send_message, start_reply,
    };
    use crate::projects::store::Project;
    use crate::projects::test_support::temp_project;
    use crate::protocol::{Author, AuthorKind, EventKind, new_id};

    fn echo() -> Author {
        Author {
            kind: AuthorKind::System,
            id: "echo".to_string(),
        }
    }

    fn streaming_reply(project: &Project) -> (Uuid, Uuid) {
        let conversation = create(project).unwrap().id;
        let input = SendMessageInput {
            content: "why is it spreading".to_string(),
            attachments: Vec::new(),
            text_components: Vec::new(),
        };
        let question = send_message(project, conversation, input, new_id()).unwrap();
        let reply = start_reply(project, conversation, question.id, echo()).unwrap();
        (conversation, reply)
    }

    fn running_call(project: &Project, reply: Uuid) -> Uuid {
        let id = new_id();
        let state = project.lock();
        call_started(
            &state.conn,
            &Started {
                id,
                message_id: reply,
                call_id: new_id(),
                run_id: new_id(),
                step_id: Some("answer".to_string()),
                trait_id: None,
                provider: "dummy".to_string(),
                model: "dummy-model".to_string(),
            },
        )
        .unwrap();
        id
    }

    fn status_of(project: &Project, call: Uuid) -> String {
        project
            .lock()
            .conn
            .query_row(
                "SELECT status FROM model_calls WHERE id = ?1",
                params![call.to_string()],
                |row| row.get(0),
            )
            .unwrap()
    }

    #[test]
    fn a_reply_that_ends_leaves_no_model_call_running() {
        for end in ["complete", "fail", "cancel"] {
            let (_dir, project) = temp_project();
            let (_, reply) = streaming_reply(&project);
            let call = running_call(&project, reply);

            match end {
                "complete" => {
                    complete_reply(&project, reply).unwrap();
                }
                "fail" => fail_reply(&project, reply, "trait_error", "It stopped.").unwrap(),
                _ => cancel_reply(&project, reply).unwrap(),
            }

            assert_eq!(status_of(&project, call), "cancelled", "ending by {end}");
        }
    }

    #[test]
    fn a_call_left_running_by_a_previous_session_is_failed_without_invented_numbers() {
        let (_dir, project) = temp_project();
        let (_, reply) = streaming_reply(&project);
        let call = running_call(&project, reply);

        recover_interrupted_calls(&project).unwrap();
        recover_interrupted(&project).unwrap();

        let state = project.lock();
        let recovered_without_numbers: i64 = state
            .conn
            .query_row(
                "SELECT COUNT(*) FROM model_calls WHERE id = ?1 AND status = 'failed' \
                 AND error_code = ?2 AND tokens_in IS NULL AND tokens_out IS NULL \
                 AND duration_ms IS NULL AND ttft_ms IS NULL",
                params![call.to_string(), INTERRUPTED],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(recovered_without_numbers, 1);

        let still_running: i64 = state
            .conn
            .query_row(
                "SELECT COUNT(*) FROM model_calls WHERE status = 'running'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        let metrics: Option<String> = state
            .conn
            .query_row(
                "SELECT error_code FROM response_metrics WHERE message_id = ?1",
                params![reply.to_string()],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(still_running, 0);
        assert_eq!(metrics, Some(INTERRUPTED.to_string()));
    }

    #[test]
    fn a_clock_put_back_never_ends_an_invocation_before_it_began() {
        const AHEAD: i64 = 3_600_000;
        for resolve in ["swept", "recovered"] {
            let (_dir, project) = temp_project();
            let (_, reply) = streaming_reply(&project);
            let call = running_call(&project, reply);
            project
                .lock()
                .conn
                .execute(
                    "UPDATE model_calls SET started_at = ?2 WHERE id = ?1",
                    params![call.to_string(), now_ms() + AHEAD],
                )
                .unwrap();

            if resolve == "swept" {
                complete_reply(&project, reply).unwrap();
            } else {
                recover_interrupted_calls(&project).unwrap();
            }

            let ended_before_it_began: i64 = project
                .lock()
                .conn
                .query_row(
                    "SELECT COUNT(*) FROM model_calls WHERE completed_at < started_at",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(ended_before_it_began, 0, "{resolve}");
        }
    }

    #[test]
    fn a_replys_metrics_come_from_its_own_events_not_from_its_model_calls() {
        const WAIT: std::time::Duration = std::time::Duration::from_millis(50);
        let (_dir, project) = temp_project();
        let (conversation, reply) = streaming_reply(&project);

        let silent = running_call(&project, reply);
        let mut state = project.lock();
        call_finished(
            &state.conn,
            &Finished {
                id: silent,
                status: ModelCallStatus::Success,
                error_code: None,
                tokens_in: Some(120),
                tokens_out: Some(8),
                duration_ms: Some(4),
                ttft_ms: Some(1),
            },
        )
        .unwrap();
        state
            .persist(conversation, EventKind::MessagePaused { message_id: reply })
            .unwrap();
        drop(state);

        std::thread::sleep(WAIT);
        let mut state = project.lock();
        state
            .persist(
                conversation,
                EventKind::MessageResumed { message_id: reply },
            )
            .unwrap();
        drop(state);

        running_call(&project, reply);
        append_delta(&project, reply, "Late blight").unwrap();
        complete_reply(&project, reply).unwrap();

        let waited = WAIT.as_millis() as i64;
        let state = project.lock();
        let metrics = state
            .conn
            .query_row(
                "SELECT latency_ms, active_duration_ms, ttft_ms FROM response_metrics \
                 WHERE message_id = ?1",
                params![reply.to_string()],
                |row| {
                    Ok(StoredMetrics {
                        latency_ms: row.get("latency_ms")?,
                        active_duration_ms: row.get("active_duration_ms")?,
                        ttft_ms: row.get("ttft_ms")?,
                    })
                },
            )
            .unwrap();
        assert!(
            metrics.ttft_ms.is_some_and(|ttft| ttft >= waited / 2),
            "the reply's own first text, not an invocation's: {metrics:?}"
        );
        assert!(
            metrics.active_duration_ms <= metrics.latency_ms - waited / 2,
            "the approval wait is not active time: {metrics:?}"
        );
    }

    #[derive(Debug)]
    struct StoredMetrics {
        latency_ms: i64,
        active_duration_ms: i64,
        ttft_ms: Option<i64>,
    }
}
