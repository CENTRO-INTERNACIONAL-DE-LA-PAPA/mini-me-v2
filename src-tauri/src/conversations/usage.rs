//! A reply's usage data: every model invocation it made, and the reply's own timing once it
//! ends. Holds no prompt, no tool argument and no raw provider error, only normalized codes.

use rusqlite::{Connection, params};
use uuid::Uuid;

use crate::accounts::settings::Consent;
use crate::conversations::outbox::{self, Entity};
use crate::error::AppResult;
use crate::projects::store::{Project, parse_id};
use crate::protocol::now_ms;
use crate::sidecar::link::ModelCallStatus;

const INTERRUPTED: &str = "interrupted";

/// One model invocation as it starts; nothing about how it ended is known yet.
pub struct Started {
    pub id: Uuid,
    pub conversation_id: Uuid,
    pub message_id: Uuid,
    /// The Trait call, decision or summary this invocation belongs to.
    pub call_id: Uuid,
    pub run_id: Uuid,
    pub step_id: Option<String>,
    pub trait_id: Option<Uuid>,
    pub provider: String,
    pub model: String,
}

/// What one model invocation reported when it ended.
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
    /// A first-chunk time only means something next to the length it is part of.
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

/// Stores nothing once the reply has ended: a frame that was in flight while the reply was
/// stopped must not leave a row behind that the sweep already past it will never resolve.
pub fn call_started(conn: &Connection, call: &Started) -> AppResult<()> {
    conn.execute(
        "INSERT INTO model_calls (id, conversation_id, message_id, call_id, run_id, step_id, \
         trait_id, provider, model, status, started_at) \
         SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'running', ?10 \
         FROM messages WHERE id = ?3 AND status IN ('streaming', 'paused')",
        params![
            call.id.to_string(),
            call.conversation_id.to_string(),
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

/// An invocation already resolved -- swept when its reply ended, or recovered after a restart --
/// keeps the outcome it has: a finish that arrives late never rewrites what may already be synced.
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

/// Ends a reply's usage data, in the caller's transaction: its invocations that are still
/// running become `cancelled`, so its metrics are computed once nothing of it is still in
/// flight, and everything the reply produced is queued for sync alongside. `error_code` is the
/// reply's own. All of it commits with the event that made the reply terminal, or none of it
/// does.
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

/// The reply, its metrics and every invocation it made, as one conversation's worth of work.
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

/// Where a reply sits and when it began, read once for everything that ends it.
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

/// A reply can end while a parallel branch's invocation is still going; that invocation never
/// reports again, and no number is invented for it. An invocation ended no earlier than it
/// began, so a clock put back between the two is held to that rather than writing an end before
/// the start -- which the row's own constraint refuses.
fn cancel_running_calls(conn: &Connection, message_id: Uuid) -> AppResult<()> {
    conn.execute(
        "UPDATE model_calls SET status = 'cancelled', completed_at = MAX(started_at, ?2) \
         WHERE message_id = ?1 AND status = 'running'",
        params![message_id.to_string(), now_ms()],
    )?;
    Ok(())
}

/// Resolves invocations left running by a previous session, which only a stopped sidecar or a
/// stopped app can leave behind. Runs before `conversations::recover_interrupted`, so the replies
/// it fails already have their invocations resolved when their metrics are computed. It runs as
/// a Project opens, so it must never be able to refuse a row: an invocation whose start is in
/// the future of a corrected clock ends at its own start, not before it.
pub fn recover_interrupted_calls(project: &Project) -> AppResult<()> {
    project.lock().conn.execute(
        "UPDATE model_calls SET status = 'failed', error_code = ?1, \
         completed_at = MAX(started_at, ?2) \
         WHERE status = 'running'",
        params![INTERRUPTED, now_ms()],
    )?;
    Ok(())
}

/// The reply's own timing, read from its events: `latency_ms` is the whole span from the reply's
/// creation to now, `active_duration_ms` that span without the time it waited at an approval, and
/// `ttft_ms` the wait for the first text the user could see. None of the three comes from the
/// reply's model calls, which overlap, nest and need not produce any visible text.
fn record_response_metrics(
    conn: &Connection,
    reply: &Reply,
    error_code: Option<&str>,
) -> AppResult<()> {
    let id = reply.message_id.to_string();
    let conversation_id = reply.conversation_id.to_string();
    let span = reply_span(conn, &conversation_id, &id)?;
    // The reply ended when its own terminal event says it did. Sampling the clock here instead
    // would charge it for whatever happened between that event and this write -- a machine
    // suspended in between, for one.
    let completed_at = span.ended_at.unwrap_or_else(now_ms);
    let latency_ms = (completed_at - reply.created_at).max(0);
    let ttft_ms = span.first_text_at.map(|at| (at - reply.created_at).clamp(0, latency_ms));
    let active_duration_ms = (latency_ms - span.paused_ms).max(0);
    conn.execute(
        "INSERT INTO response_metrics (message_id, conversation_id, latency_ms, \
         active_duration_ms, ttft_ms, error_code, completed_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            id,
            conversation_id,
            latency_ms,
            active_duration_ms,
            ttft_ms,
            error_code,
            completed_at
        ],
    )?;
    Ok(())
}

/// What a reply's own events say about how it ran.
#[derive(Default)]
struct ReplySpan {
    /// When the first text the user could see arrived; `None` when the reply wrote none.
    first_text_at: Option<i64>,
    /// How long it waited at its approvals altogether.
    paused_ms: i64,
    /// When the reply's own terminal event says it ended.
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
    // A reply stopped while it waited was waiting right up to its last moment.
    if let Some(since) = paused_since {
        span.paused_ms += (span.ended_at.unwrap_or(since) - since).max(0);
    }
    Ok(span)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conversations::{
        SendMessageInput, append_delta, cancel_reply, complete_reply, create, fail_reply,
        recover_interrupted, send_message, start_reply,
    };
    use crate::projects::test_support::temp_project;
    use crate::projects::store::Project;
    use crate::protocol::{Author, AuthorKind, EventKind, new_id};

    fn echo() -> Author {
        Author { kind: AuthorKind::System, id: "echo".to_string() }
    }

    /// A Conversation with a streaming reply, and the reply's ID.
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

    fn running_call(project: &Project, conversation: Uuid, reply: Uuid) -> Uuid {
        let id = new_id();
        let state = project.lock();
        call_started(
            &state.conn,
            &Started {
                id,
                conversation_id: conversation,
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
            let (conversation, reply) = streaming_reply(&project);
            let call = running_call(&project, conversation, reply);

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
        let (conversation, reply) = streaming_reply(&project);
        let call = running_call(&project, conversation, reply);

        // The order `projects::open` uses: the invocations first, then the replies.
        recover_interrupted_calls(&project).unwrap();
        recover_interrupted(&project).unwrap();

        let state = project.lock();
        let recovered_without_numbers: i64 = state
            .conn
            .query_row(
                "SELECT COUNT(*) FROM model_calls WHERE id = ?1 AND status = 'failed' \
                 AND error_code = ?2 AND tokens_in IS NULL AND tokens_out IS NULL \
                 AND duration_ms IS NULL AND ttft_ms IS NULL AND cost_usd IS NULL \
                 AND cost_source IS NULL",
                params![call.to_string(), INTERRUPTED],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(recovered_without_numbers, 1);

        let still_running: i64 = state
            .conn
            .query_row("SELECT COUNT(*) FROM model_calls WHERE status = 'running'", [], |row| {
                row.get(0)
            })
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
            let (conversation, reply) = streaming_reply(&project);
            let call = running_call(&project, conversation, reply);
            // The clock ran an hour fast when the invocation started and has since been put
            // right, so the moment it is resolved is already behind its own start.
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

        // A first invocation that writes nothing the user sees, however fast it reports itself.
        let silent = running_call(&project, conversation, reply);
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
        state.persist(conversation, EventKind::MessagePaused { message_id: reply }).unwrap();
        drop(state);

        std::thread::sleep(WAIT);
        let mut state = project.lock();
        state.persist(conversation, EventKind::MessageResumed { message_id: reply }).unwrap();
        drop(state);

        // The second invocation is the one that writes the text the user finally sees.
        running_call(&project, conversation, reply);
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

    /// The columns `a_replys_metrics_come_from_its_own_events_not_from_its_model_calls` reads.
    #[derive(Debug)]
    struct StoredMetrics {
        latency_ms: i64,
        active_duration_ms: i64,
        ttft_ms: Option<i64>,
    }
}
