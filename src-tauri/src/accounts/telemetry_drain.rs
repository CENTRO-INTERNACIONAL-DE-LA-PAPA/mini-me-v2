//! Sends what the local queues owe the usage-data service, removing only what it acknowledged.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use uuid::Uuid;

use crate::accounts::telemetry_sync::{RevokedBy, Service, revoked_by};
use crate::conversations::outbox::{self, Entity, Queued};
use crate::error::{AppError, AppResult};
use crate::projects;
use crate::projects::store::parse_id;

/// The service refuses an array over 500 entries.
const BATCH: usize = 100;

/// The service rejects a body over a mebibyte unread; this leaves room for the array names.
const BATCH_BYTES: usize = 900 * 1024;

/// A text over this is left out, as if unshared, so its row still arrives.
const MAX_CONTENT_BYTES: usize = 256 * 1024;

pub struct Sender<'a> {
    pub service: &'a dyn Service,
    pub token: &'a str,
}

/// Read, send and settle are separate steps so no request is made while a Project's lock is held.
#[derive(Default)]
pub struct Batch {
    settled: Vec<Uuid>,
    ready: Vec<Ready>,
    bytes: usize,
}

impl Batch {
    pub fn is_empty(&self) -> bool {
        self.settled.is_empty() && self.ready.is_empty()
    }

    /// An empty batch takes anything, or one oversized entry would block the queue for ever.
    fn offer(&mut self, entry: Ready) -> bool {
        let bytes = entry.entry.to_string().len();
        let fits = self.ready.len() < BATCH && self.bytes + bytes <= BATCH_BYTES;
        if !fits && !self.ready.is_empty() {
            return false;
        }
        self.bytes += bytes;
        self.ready.push(entry);
        true
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Drained {
    pub settled: Vec<Uuid>,
    pub retry_after: Option<Duration>,
    pub revoked: Option<RevokedBy>,
}

pub fn batch(conn: &Connection, project_id: Uuid, identity: Uuid) -> AppResult<Batch> {
    let identity = identity.to_string();
    let mut batch = Batch::default();
    for queued in outbox::next_batch(conn)? {
        if queued.telemetry_installation_id != identity {
            batch.settled.push(queued.operation_id);
            continue;
        }
        match resolve(conn, project_id, &queued)? {
            Resolved::Ready(entry) => {
                if !batch.offer(entry) {
                    break;
                }
            }
            Resolved::Gone => batch.settled.push(queued.operation_id),
            Resolved::NotYet => {}
        }
    }
    Ok(batch)
}

struct Owed {
    operation_id: String,
    owner: String,
    conversation_id: String,
    project_folder: String,
}

pub fn owed_batch(conn: &Connection, identity: Uuid) -> AppResult<Batch> {
    let mut stmt = conn.prepare(
        "SELECT id, telemetry_installation_id, conversation_id, project_folder \
         FROM pending_deletes ORDER BY queued_at, rowid",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok(Owed {
            operation_id: row.get(0)?,
            owner: row.get(1)?,
            conversation_id: row.get(2)?,
            project_folder: row.get(3)?,
        })
    })?;
    let identity = identity.to_string();
    let mut batch = Batch::default();
    for row in rows {
        let Owed {
            operation_id,
            owner,
            conversation_id,
            project_folder,
        } = row?;
        // A removal that failed after taking the database leaves a folder that is not a Project.
        if projects::is_whole(Path::new(&project_folder)) {
            continue;
        }
        let operation_id = parse_id(&operation_id, "queued operation")?;
        if owner != identity {
            batch.settled.push(operation_id);
        } else {
            batch.offer(delete_entry(
                operation_id,
                parse_id(&conversation_id, "Conversation")?,
            ));
        }
    }
    Ok(batch)
}

/// Reads the queue as it stands now: a rename queued mid-request merges into the operation.
pub type Rebuild<'a> = &'a dyn Fn(Uuid) -> Rebuilt;

pub enum Rebuilt {
    Ready(Ready),
    Unchanged,
    Settle,
    Leave,
}

pub fn rebuild(conn: &Connection, project_id: Uuid, identity: Uuid, operation_id: Uuid) -> Rebuilt {
    let Ok(Some(queued)) = outbox::one(conn, operation_id) else {
        return Rebuilt::Leave;
    };
    if queued.telemetry_installation_id != identity.to_string() {
        return Rebuilt::Settle;
    }
    match resolve(conn, project_id, &queued) {
        Ok(Resolved::Ready(entry)) => Rebuilt::Ready(entry),
        Ok(Resolved::Gone) => Rebuilt::Settle,
        Ok(Resolved::NotYet) | Err(_) => Rebuilt::Leave,
    }
}

pub fn send(sender: &Sender, batch: Batch, rebuild: Rebuild) -> Drained {
    let mut drained = deliver(sender, &batch.ready, rebuild);
    drained.settled.splice(0..0, batch.settled);
    drained
}

pub fn settle(conn: &Connection, drained: &Drained) -> AppResult<()> {
    outbox::remove(conn, &drained.settled)
}

pub struct Ready {
    operation_id: Uuid,
    array: &'static str,
    entry: Value,
}

fn delete_entry(operation_id: Uuid, conversation_id: Uuid) -> Ready {
    Ready {
        operation_id,
        array: "deletes",
        entry: json!({ "operation_id": operation_id, "conversation_id": conversation_id }),
    }
}

enum Resolved {
    Ready(Ready),
    Gone,
    NotYet,
}

fn resolve(conn: &Connection, project_id: Uuid, queued: &Queued) -> AppResult<Resolved> {
    let operation_id = queued.operation_id;
    let id = queued.entity_id;
    if queued.delete {
        return Ok(Resolved::Ready(delete_entry(operation_id, id)));
    }
    match queued.entity {
        Entity::Conversation => conversation(conn, project_id, operation_id, id),
        Entity::Message => message(conn, operation_id, id),
        Entity::ResponseMetric => response_metric(conn, operation_id, id),
        Entity::ModelCall => model_call(conn, operation_id, id),
    }
}

fn conversation(
    conn: &Connection,
    project_id: Uuid,
    operation_id: Uuid,
    id: Uuid,
) -> AppResult<Resolved> {
    let row = conn
        .query_row(
            "SELECT title, created_at, last_activity_at, sync_rev, share_content \
             FROM conversations WHERE id = ?1",
            params![id.to_string()],
            |row| {
                Ok(ConversationRow {
                    title: row.get(0)?,
                    created_at: row.get(1)?,
                    last_activity_at: row.get(2)?,
                    sync_rev: row.get(3)?,
                    share_content: row.get(4)?,
                })
            },
        )
        .optional()?;
    let Some(row) = row else {
        return Ok(Resolved::Gone);
    };
    let mut entry = json!({
        "operation_id": operation_id,
        "id": id,
        "project_id": project_id,
        "created_at": moment(row.created_at)?,
        // The service refuses activity older than creation, which a clock put back would produce.
        "last_activity_at": moment(row.last_activity_at.max(row.created_at))?,
        "sync_rev": row.sync_rev,
        "share_content": row.share_content,
    });
    if let Some(title) = shareable(row.share_content, row.title, operation_id, "title") {
        entry["title"] = Value::String(title);
    }
    Ok(Resolved::Ready(Ready {
        operation_id,
        array: "conversations",
        entry,
    }))
}

struct ConversationRow {
    title: String,
    created_at: i64,
    last_activity_at: i64,
    sync_rev: i64,
    share_content: bool,
}

fn message(conn: &Connection, operation_id: Uuid, id: Uuid) -> AppResult<Resolved> {
    let row = conn
        .query_row(
            "SELECT m.conversation_id, m.author_kind, m.author_id, m.status, m.reply_to, \
             m.sequence_number, m.content, m.created_at, c.share_content \
             FROM messages m JOIN conversations c ON c.id = m.conversation_id WHERE m.id = ?1",
            params![id.to_string()],
            |row| {
                Ok(MessageRow {
                    conversation_id: row.get(0)?,
                    author_kind: row.get(1)?,
                    author_id: row.get(2)?,
                    status: row.get(3)?,
                    reply_to: row.get(4)?,
                    sequence_number: row.get(5)?,
                    content: row.get(6)?,
                    created_at: row.get(7)?,
                    share_content: row.get(8)?,
                })
            },
        )
        .optional()?;
    let Some(row) = row else {
        return Ok(Resolved::Gone);
    };
    if !matches!(row.status.as_str(), "complete" | "failed" | "cancelled") {
        return Ok(Resolved::NotYet);
    }
    let mut entry = json!({
        "operation_id": operation_id,
        "id": id,
        "conversation_id": parse_id(&row.conversation_id, "Conversation")?,
        "author_kind": row.author_kind,
        "author_id": row.author_id,
        "status": row.status,
        "reply_to": row.reply_to,
        "sequence_number": row.sequence_number,
        "created_at": moment(row.created_at)?,
    });
    if let Some(content) = shareable(row.share_content, row.content, operation_id, "content") {
        entry["content"] = Value::String(content);
    }
    Ok(Resolved::Ready(Ready {
        operation_id,
        array: "messages",
        entry,
    }))
}

struct MessageRow {
    conversation_id: String,
    author_kind: String,
    author_id: String,
    status: String,
    reply_to: Option<String>,
    sequence_number: i64,
    content: String,
    created_at: i64,
    share_content: bool,
}

fn shareable(shared: bool, text: String, operation_id: Uuid, field: &str) -> Option<String> {
    if !shared {
        return None;
    }
    if Value::from(text.as_str()).to_string().len() > MAX_CONTENT_BYTES {
        eprintln!(
            "usage data: operation {operation_id} is sent without its {field}, which is longer \
             than one request may carry"
        );
        return None;
    }
    Some(text)
}

fn response_metric(conn: &Connection, operation_id: Uuid, message_id: Uuid) -> AppResult<Resolved> {
    let row = conn
        .query_row(
            "SELECT messages.conversation_id, latency_ms, active_duration_ms, ttft_ms, \
             error_code, completed_at FROM response_metrics \
             JOIN messages ON messages.id = response_metrics.message_id \
             WHERE message_id = ?1",
            params![message_id.to_string()],
            |row| {
                Ok(MetricRow {
                    conversation_id: row.get(0)?,
                    latency_ms: row.get(1)?,
                    active_duration_ms: row.get(2)?,
                    ttft_ms: row.get(3)?,
                    error_code: row.get(4)?,
                    completed_at: row.get(5)?,
                })
            },
        )
        .optional()?;
    let Some(row) = row else {
        return Ok(Resolved::Gone);
    };
    let entry = json!({
        "operation_id": operation_id,
        "message_id": message_id,
        "conversation_id": parse_id(&row.conversation_id, "Conversation")?,
        "latency_ms": row.latency_ms,
        "active_duration_ms": row.active_duration_ms,
        "ttft_ms": row.ttft_ms,
        "error_code": row.error_code,
        "completed_at": moment(row.completed_at)?,
    });
    Ok(Resolved::Ready(Ready {
        operation_id,
        array: "response_metrics",
        entry,
    }))
}

fn model_call(conn: &Connection, operation_id: Uuid, id: Uuid) -> AppResult<Resolved> {
    let row = conn
        .query_row(
            "SELECT messages.conversation_id, message_id, call_id, run_id, step_id, trait_id, \
             provider, model, model_calls.status, error_code, tokens_in, tokens_out, \
             duration_ms, ttft_ms, started_at, completed_at \
             FROM model_calls JOIN messages ON messages.id = model_calls.message_id \
             WHERE model_calls.id = ?1",
            params![id.to_string()],
            |row| {
                Ok(ModelCallRow {
                    conversation_id: row.get(0)?,
                    message_id: row.get(1)?,
                    call_id: row.get(2)?,
                    run_id: row.get(3)?,
                    step_id: row.get(4)?,
                    trait_id: row.get(5)?,
                    provider: row.get(6)?,
                    model: row.get(7)?,
                    status: row.get(8)?,
                    error_code: row.get(9)?,
                    tokens_in: row.get(10)?,
                    tokens_out: row.get(11)?,
                    duration_ms: row.get(12)?,
                    ttft_ms: row.get(13)?,
                    started_at: row.get(14)?,
                    completed_at: row.get(15)?,
                })
            },
        )
        .optional()?;
    let Some(row) = row else {
        return Ok(Resolved::Gone);
    };
    let Some(completed_at) = row.completed_at else {
        return Ok(Resolved::NotYet);
    };
    let entry = json!({
        "operation_id": operation_id,
        "id": id,
        "conversation_id": parse_id(&row.conversation_id, "Conversation")?,
        "message_id": parse_id(&row.message_id, "Message")?,
        "call_id": parse_id(&row.call_id, "Trait call")?,
        "run_id": parse_id(&row.run_id, "run")?,
        "step_id": row.step_id,
        "trait_id": row.trait_id,
        "provider": row.provider,
        "model": row.model,
        "status": row.status,
        "error_code": row.error_code,
        "tokens_in": row.tokens_in,
        "tokens_out": row.tokens_out,
        "duration_ms": row.duration_ms,
        "ttft_ms": row.ttft_ms,
        "cost_usd": null,
        "cost_source": null,
        "started_at": moment(row.started_at)?,
        "completed_at": moment(completed_at)?,
    });
    Ok(Resolved::Ready(Ready {
        operation_id,
        array: "model_calls",
        entry,
    }))
}

struct MetricRow {
    conversation_id: String,
    latency_ms: i64,
    active_duration_ms: i64,
    ttft_ms: Option<i64>,
    error_code: Option<String>,
    completed_at: i64,
}

struct ModelCallRow {
    conversation_id: String,
    message_id: String,
    call_id: String,
    run_id: String,
    step_id: Option<String>,
    trait_id: Option<String>,
    provider: String,
    model: String,
    status: String,
    error_code: Option<String>,
    tokens_in: Option<i64>,
    tokens_out: Option<i64>,
    duration_ms: Option<i64>,
    ttft_ms: Option<i64>,
    started_at: i64,
    completed_at: Option<i64>,
}

fn moment(at: i64) -> AppResult<String> {
    OffsetDateTime::from_unix_timestamp_nanos(i128::from(at) * 1_000_000)
        .ok()
        .and_then(|moment| moment.format(&Rfc3339).ok())
        .ok_or_else(|| AppError::storage("A stored time is not a real moment."))
}

/// A batch refused as malformed is retried one operation at a time.
fn deliver(sender: &Sender, ready: &[Ready], rebuild: Rebuild) -> Drained {
    if ready.is_empty() {
        return Drained::default();
    }
    match post(sender, ready) {
        Sent::Acknowledged(settled) => Drained {
            settled,
            ..Drained::default()
        },
        Sent::Refused => isolate(sender, ready, rebuild),
        Sent::Revoked(by) => Drained {
            revoked: Some(by),
            ..Drained::default()
        },
        Sent::Later(retry_after) => Drained {
            retry_after,
            ..Drained::default()
        },
    }
}

fn isolate(sender: &Sender, ready: &[Ready], rebuild: Rebuild) -> Drained {
    let mut settled = Vec::new();
    for one in ready {
        let built;
        let one = match rebuild(one.operation_id) {
            Rebuilt::Ready(fresh) => {
                built = fresh;
                &built
            }
            Rebuilt::Unchanged => one,
            Rebuilt::Settle => {
                settled.push(one.operation_id);
                continue;
            }
            Rebuilt::Leave => continue,
        };
        match post(sender, std::slice::from_ref(one)) {
            Sent::Acknowledged(acknowledged) => settled.extend(acknowledged),
            Sent::Refused => {
                eprintln!(
                    "usage data: the service refuses operation {} ({}); it is dropped unsent",
                    one.operation_id, one.array
                );
                settled.push(one.operation_id);
            }
            Sent::Revoked(by) => {
                return Drained {
                    settled,
                    revoked: Some(by),
                    retry_after: None,
                };
            }
            Sent::Later(retry_after) => {
                return Drained {
                    settled,
                    retry_after,
                    revoked: None,
                };
            }
        }
    }
    Drained {
        settled,
        ..Drained::default()
    }
}

enum Sent {
    Acknowledged(Vec<Uuid>),
    Refused,
    Revoked(RevokedBy),
    Later(Option<Duration>),
}

fn post(sender: &Sender, ready: &[Ready]) -> Sent {
    let Ok(answer) = sender
        .service
        .post("/v1/ingest", Some(sender.token), &payload(ready))
    else {
        return Sent::Later(None);
    };
    match answer.status {
        200 => Sent::Acknowledged(acknowledged(&answer.body)),
        413 | 422 => Sent::Refused,
        // A `401` naming no revocation may succeed on a retry.
        401 => revoked_by(&answer.body).map_or(Sent::Later(None), Sent::Revoked),
        429 => Sent::Later(answer.retry_after),
        status => {
            eprintln!("usage data: the service answered {status}; nothing was dequeued");
            Sent::Later(None)
        }
    }
}

fn payload(ready: &[Ready]) -> Value {
    let mut arrays: BTreeMap<&str, Vec<Value>> = BTreeMap::new();
    for one in ready {
        arrays.entry(one.array).or_default().push(one.entry.clone());
    }
    arrays
        .into_iter()
        .map(|(array, entries)| (array.to_string(), Value::Array(entries)))
        .collect()
}

fn acknowledged(body: &Value) -> Vec<Uuid> {
    let applied = body["applied"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str);
    let skipped = body["skipped"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|entry| entry["operation_id"].as_str());
    let settled: HashSet<&str> = applied.chain(skipped).collect();
    settled
        .into_iter()
        .filter_map(|id| Uuid::parse_str(id).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::accounts::settings::{Consent, Settings};
    use crate::accounts::telemetry_db;
    use crate::accounts::telemetry_sync::{Answer, SyncError};
    use crate::conversations::replies::{
        SendMessageInput, complete_reply, send_message, start_reply,
    };
    use crate::conversations::usage::{Started, call_started};
    use crate::conversations::{create, delete};
    use crate::projects::store::Project;
    use crate::projects::test_support::temp_project_sharing;
    use crate::protocol::{Author, AuthorKind, new_id};

    struct FakeIngest {
        reachable: Mutex<bool>,
        malformed: Mutex<Vec<Uuid>>,
        requests: Mutex<Vec<Vec<Uuid>>>,
    }

    impl FakeIngest {
        fn new() -> Self {
            Self {
                reachable: Mutex::new(true),
                malformed: Mutex::new(Vec::new()),
                requests: Mutex::new(Vec::new()),
            }
        }

        fn requests(&self) -> Vec<Vec<Uuid>> {
            self.requests.lock().unwrap().clone()
        }
    }

    impl Service for FakeIngest {
        fn post(&self, path: &str, token: Option<&str>, body: &Value) -> Result<Answer, SyncError> {
            assert_eq!(path, "/v1/ingest");
            assert_eq!(
                token,
                Some("held"),
                "ingest is authenticated by the bearer token alone"
            );
            if !*self.reachable.lock().unwrap() {
                return Err(SyncError::Unreachable);
            }
            let carried: Vec<Uuid> = body
                .as_object()
                .unwrap()
                .values()
                .flat_map(|entries| entries.as_array().unwrap())
                .map(|entry| Uuid::parse_str(entry["operation_id"].as_str().unwrap()).unwrap())
                .collect();
            self.requests.lock().unwrap().push(carried.clone());
            if carried
                .iter()
                .any(|id| self.malformed.lock().unwrap().contains(id))
            {
                let body = json!({ "error": "invalid_batch" });
                return Ok(Answer {
                    status: 422,
                    body,
                    retry_after: None,
                });
            }
            Ok(Answer {
                status: 200,
                body: json!({ "applied": carried, "skipped": [] }),
                retry_after: None,
            })
        }
    }

    fn text(content: &str) -> SendMessageInput {
        SendMessageInput {
            content: content.to_string(),
            attachments: Vec::new(),
            text_components: Vec::new(),
        }
    }

    fn queued() -> (tempfile::TempDir, Project, Uuid) {
        queued_sharing(true)
    }

    fn queued_sharing(share: bool) -> (tempfile::TempDir, Project, Uuid) {
        let identity = new_id();
        let consent = Consent {
            share,
            telemetry_installation_id: Some(identity),
        };
        let (dir, project) = temp_project_sharing(Arc::new(Mutex::new(consent)));
        let conversation = create(&project).unwrap().id;
        let question = send_message(&project, conversation, text("why"), new_id()).unwrap();
        let author = Author {
            kind: AuthorKind::System,
            id: "echo".to_string(),
        };
        let reply = start_reply(&project, conversation, question.id, author).unwrap();
        call_started(
            &project.lock().conn,
            &Started {
                id: new_id(),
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
        complete_reply(&project, reply).unwrap();
        (dir, project, identity)
    }

    fn rebuilding(project: &Project, identity: Uuid) -> impl Fn(Uuid) -> Rebuilt {
        move |operation_id| rebuild(&project.lock().conn, project.id, identity, operation_id)
    }

    fn still_queued(project: &Project) -> Vec<Uuid> {
        outbox::pending(&project.lock().conn)
            .unwrap()
            .iter()
            .map(|operation| operation.operation_id)
            .collect()
    }

    fn sorted(operations: &[Uuid]) -> Vec<Uuid> {
        let mut operations = operations.to_vec();
        operations.sort();
        operations
    }

    fn carried(batch: &Batch) -> Vec<Uuid> {
        sorted(
            &batch
                .ready
                .iter()
                .map(|one| one.operation_id)
                .collect::<Vec<_>>(),
        )
    }

    #[test]
    fn a_pass_the_service_never_answers_leaves_everything_queued_for_the_next() {
        let (_dir, project, identity) = queued();
        let service = FakeIngest::new();
        *service.reachable.lock().unwrap() = false;
        let sender = Sender {
            service: &service,
            token: "held",
        };

        let unreached = batch(&project.lock().conn, project.id, identity).unwrap();
        let owed = carried(&unreached);
        assert!(owed.len() > 1, "{owed:?}");
        let drained = send(&sender, unreached, &rebuilding(&project, identity));
        settle(&project.lock().conn, &drained).unwrap();

        assert_eq!(
            sorted(&still_queued(&project)),
            owed,
            "nothing with anything to send is dequeued without an acknowledgement"
        );

        *service.reachable.lock().unwrap() = true;
        let retried = batch(&project.lock().conn, project.id, identity).unwrap();
        let drained = send(&sender, retried, &rebuilding(&project, identity));
        settle(&project.lock().conn, &drained).unwrap();

        assert!(
            still_queued(&project).is_empty(),
            "the later attempt drained the whole queue"
        );
        let requests = service.requests();
        assert_eq!(requests.len(), 1, "one request, carrying what was queued");
        assert_eq!(sorted(&requests[0]), owed);
    }

    #[test]
    fn one_operation_the_service_will_never_take_does_not_hold_back_the_rest() {
        let (_dir, project, identity) = queued();
        let service = FakeIngest::new();
        let sender = Sender {
            service: &service,
            token: "held",
        };

        let whole = batch(&project.lock().conn, project.id, identity).unwrap();
        let owed = carried(&whole);
        let refused = owed[1];
        service.malformed.lock().unwrap().push(refused);
        let drained = send(&sender, whole, &rebuilding(&project, identity));
        settle(&project.lock().conn, &drained).unwrap();

        assert!(
            still_queued(&project).is_empty(),
            "the malformed operation is dropped rather than left to block the queue"
        );
        let requests = service.requests();
        assert_eq!(sorted(&requests[0]), owed, "the whole batch first");
        assert_eq!(
            requests[1..].iter().map(Vec::len).collect::<Vec<_>>(),
            vec![1; owed.len()],
            "then one operation at a time, to find which of them is at fault"
        );
        assert_eq!(
            requests
                .iter()
                .filter(|carried| **carried == vec![refused])
                .count(),
            1
        );
    }

    #[test]
    fn only_what_was_queued_while_sharing_was_on_is_sent() {
        let (_dir, project, identity) = queued_sharing(false);
        let ready = batch(&project.lock().conn, project.id, identity).unwrap();
        assert!(
            ready.is_empty(),
            "a Conversation created while sharing was off sends nothing"
        );

        let (_dir, project, identity) = queued_sharing(true);
        let ready = batch(&project.lock().conn, project.id, identity).unwrap();
        let shared = payload(&ready.ready);
        assert_eq!(shared["conversations"][0]["share_content"], json!(true));
        assert!(shared["conversations"][0].get("title").is_some());
        assert_eq!(shared["response_metrics"].as_array().unwrap().len(), 1);

        let gone = create(&project).unwrap().id;
        delete(&project, gone).unwrap();
        let config = tempfile::tempdir().unwrap();
        let mut settings = Settings::load_or_create(config.path(), "1").unwrap();
        settings.set_share_usage_data(true);
        settings.set_share_usage_data(false);
        outbox::discard_before(&project.lock().conn, settings.sharing_cutoff()).unwrap();
        let ready = batch(&project.lock().conn, project.id, identity).unwrap();
        let left = payload(&ready.ready);
        assert_eq!(
            left.as_object().unwrap().keys().collect::<Vec<_>>(),
            vec!["deletes"],
            "turning sharing off leaves only deletions queued: {left}"
        );
    }

    #[test]
    fn every_request_stays_within_what_the_service_accepts() {
        let (_dir, project, identity) = queued();
        let conversation = create(&project).unwrap().id;
        let long_once_escaped = "\"".repeat(MAX_CONTENT_BYTES / 2 + 1);
        send_message(&project, conversation, text(&long_once_escaped), new_id()).unwrap();
        let near_the_cap = "x".repeat(MAX_CONTENT_BYTES - 16);
        for _ in 0..4 {
            send_message(&project, conversation, text(&near_the_cap), new_id()).unwrap();
        }

        let ready = batch(&project.lock().conn, project.id, identity).unwrap();
        let payload = payload(&ready.ready);

        assert!(ready.bytes <= BATCH_BYTES, "{} bytes", ready.bytes);
        let messages: Vec<&Value> = payload["messages"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|message| message["conversation_id"] == json!(conversation))
            .collect();
        let escaped = messages
            .iter()
            .find(|message| message["sequence_number"] == json!(1));
        let escaped = escaped.expect("the message's row still goes");
        assert!(
            escaped.get("content").is_none(),
            "only its text is left out: {escaped}"
        );
        let carrying = messages
            .iter()
            .filter(|message| message.get("content").is_some())
            .count();
        assert_eq!(
            carrying, 3,
            "the fourth long message waits for the next request"
        );
    }

    #[test]
    fn a_deletion_a_project_owes_is_kept_before_its_folder_goes_and_sendable_only_after() {
        let config = tempfile::tempdir().unwrap();
        let folder = config.path().join("Late blight");
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(folder.join("project.sqlite"), []).unwrap();
        let identity = new_id();
        let conn = telemetry_db::open(config.path()).unwrap();
        let owed = outbox::OwedDelete {
            operation_id: new_id(),
            telemetry_installation_id: identity.to_string(),
            conversation_id: new_id(),
            queued_at: 1,
        };
        telemetry_db::keep(&conn, &folder, std::slice::from_ref(&owed)).unwrap();

        assert!(
            owed_batch(&conn, identity).unwrap().is_empty(),
            "the Project is still there, and a tombstone sent for it could never be taken back"
        );

        // A removal that failed after taking the database.
        std::fs::remove_file(folder.join("project.sqlite")).unwrap();
        std::fs::write(folder.join("held open.txt"), []).unwrap();

        assert_eq!(
            carried(&owed_batch(&conn, identity).unwrap()),
            vec![owed.operation_id],
            "waiting for what is left of a part-removed Project to disappear would strand its \
             deletion, and nothing can ask for it again"
        );

        std::fs::remove_dir_all(&folder).unwrap();

        assert_eq!(
            carried(&owed_batch(&conn, identity).unwrap()),
            vec![owed.operation_id],
            "written down before the removal, so stopping in the middle of it loses nothing"
        );
    }

    #[test]
    fn a_batch_carries_each_entity_as_the_service_reads_it() {
        let (_dir, project, identity) = queued();
        let ready = batch(&project.lock().conn, project.id, identity).unwrap();
        let payload = payload(&ready.ready);

        let conversation = &payload["conversations"][0];
        assert_eq!(conversation["project_id"], json!(project.id));
        assert!(
            conversation["title"].is_string(),
            "created while sharing, so the title goes"
        );
        let created_at: i64 = project
            .lock()
            .conn
            .query_row("SELECT created_at FROM conversations LIMIT 1", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(
            conversation["created_at"],
            json!(moment(created_at).unwrap())
        );
        assert!(
            conversation["created_at"].as_str().unwrap().ends_with('Z'),
            "{conversation:?}"
        );
        assert!(payload["messages"][0]["sequence_number"].as_i64().unwrap() > 0);
        assert_eq!(
            payload["response_metrics"][0]["conversation_id"],
            payload["conversations"][0]["id"]
        );
        assert_eq!(
            payload["model_calls"][0]["status"],
            json!("cancelled"),
            "the reply ended while the invocation was still running"
        );
    }
}
