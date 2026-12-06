//! Sending what the local queues owe the usage-data service, and removing only the operations it
//! acknowledged. Nothing here decides what may be shared: the queue's enqueue-time stamps and
//! `outbox::next_batch` do that, and the service enforces consent again for itself.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use uuid::Uuid;

use crate::accounts::telemetry_sync::{RevokedBy, Service};
use crate::conversations::outbox::{self, Entity, Generations, Sending};
use crate::error::AppResult;
use crate::projects;
use crate::projects::store::parse_id;

/// How many operations one request carries. The service refuses an array over 500 entries and a
/// body over a mebibyte; a batch this size stays well inside both with room for long messages.
const BATCH: usize = 100;

/// How many bytes of entries one request carries. Counting entries alone bounds nothing: the
/// service rejects a body over a mebibyte before it parses it, and one very long message would
/// then be resent for ever, holding up everything queued behind it. The budget leaves room for
/// the array names and the separators wrapped around the entries counted here.
const BATCH_BYTES: usize = 900 * 1024;

/// Who is sending, and to where.
pub struct Sender<'a> {
    pub service: &'a dyn Service,
    /// The bearer token of the identity the batch was built for.
    pub token: &'a str,
}

/// What a queue is handing over, and what it has finished with without sending anything.
///
/// A pass is three steps -- read it, send it, remove what settled -- rather than one, so no
/// request is ever made while a Project's lock is held: a slow service would otherwise stop
/// every reply in that Project until it answered.
#[derive(Default)]
pub struct Batch {
    /// Operations to remove unsent: no tier still authorizes them, or they belong to an identity
    /// that can never be proven again.
    settled: Vec<Uuid>,
    ready: Vec<Ready>,
    /// What `ready` serializes to, kept as entries are taken rather than measured again.
    bytes: usize,
}

impl Batch {
    pub fn is_empty(&self) -> bool {
        self.settled.is_empty() && self.ready.is_empty()
    }

    /// Whether another operation would take the request past what the service accepts. An empty
    /// batch is never full: one entry over the budget on its own still has to be offered, or it
    /// would sit at the head of the queue for ever and nothing behind it would ever drain.
    fn full(&self) -> bool {
        !self.ready.is_empty() && (self.ready.len() >= BATCH || self.bytes >= BATCH_BYTES)
    }

    fn take(&mut self, entry: Ready) {
        self.bytes += entry.entry.to_string().len();
        self.ready.push(entry);
    }
}

/// What a Project's queue may offer. Deletion is never gated by consent, at enqueue or at drain
/// time, so it is the one thing a pass still carries while the service is behind on what the user
/// has consented to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Carries {
    Everything,
    DeletionsOnly,
}

/// What one pass settled, and whether the service asked for a pause before the next one.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Drained {
    pub settled: Vec<Uuid>,
    pub retry_after: Option<Duration>,
    /// Set when the service refused the identity itself rather than the batch: nothing else it
    /// holds is worth offering, and who revoked it decides whether sharing can ever resume.
    pub revoked: Option<RevokedBy>,
}

/// What a Project's queue owes. `now` is read fresh from `Settings` as the batch is built, never
/// cached: that comparison is what a tier turned off while the Project was closed relies on.
pub fn batch(
    conn: &Connection,
    project_id: Uuid,
    identity: Uuid,
    now: Generations,
    carries: Carries,
) -> AppResult<Batch> {
    let queue = outbox::next_batch(conn, now)?;
    let identity = identity.to_string();
    let mut batch = Batch { settled: queue.discard, ..Batch::default() };
    for sending in queue.send {
        if sending.operation.telemetry_installation_id != identity {
            batch.settled.push(sending.operation.operation_id);
            continue;
        }
        // Left where it is, not settled: a pass that may carry nothing else still owes it.
        if carries == Carries::DeletionsOnly && !sending.operation.delete {
            continue;
        }
        if batch.full() {
            break;
        }
        match resolve(conn, project_id, &sending)? {
            Resolved::Ready(entry) => batch.take(entry),
            // The row it pointed at is gone, so there is nothing left to send for it.
            Resolved::Gone => batch.settled.push(sending.operation.operation_id),
            Resolved::NotYet => {}
        }
    }
    Ok(batch)
}

/// One kept deletion as `telemetry.sqlite` stores it.
struct Owed {
    operation_id: String,
    owner: String,
    conversation_id: String,
    /// The Project folder whose removal it waits on; it is sendable once that is gone.
    project_folder: String,
}

/// The deletions whose Projects are gone, which `telemetry.sqlite` kept outside them. They carry
/// no consent stamp and are never gated by either tier.
///
/// An instruction is written down before its Project's folder is removed, so that stopping in
/// the middle of the removal loses nothing; the folder still being there is what says the
/// removal has not succeeded yet, and a tombstone sent for a Project that then survives could
/// never be taken back.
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
        let Owed { operation_id, owner, conversation_id, project_folder } = row?;
        // Held back only while the Project is still one. A removal that took its database and
        // then failed on a file Windows had open leaves a folder nothing can list or open again,
        // and waiting for that to disappear would strand the deletion for good.
        if projects::is_whole(Path::new(&project_folder)) {
            continue;
        }
        let operation_id = parse_id(&operation_id, "queued operation")?;
        if owner != identity {
            batch.settled.push(operation_id);
        } else if !batch.full() {
            batch.take(Ready {
                operation_id,
                array: "deletes",
                entry: json!({
                    "operation_id": operation_id,
                    "conversation_id": parse_id(&conversation_id, "Conversation")?,
                }),
            });
        }
    }
    Ok(batch)
}

/// Builds one operation's entry again, against the queue and the consent that stand when it is
/// asked -- never the ones the batch was built under, which a withdrawal arriving while a request
/// was in flight has already moved past.
pub type Rebuild<'a> = &'a dyn Fn(Uuid) -> Rebuilt;

/// What one operation turned out to be when it was built again.
pub enum Rebuilt {
    Ready(Ready),
    /// Nothing the entry is built from can go stale, so the bytes already built still stand: a
    /// deletion carries no consent and names only its conversation.
    Unchanged,
    /// Remove it unsent: no tier still authorizes it, or the row it named is gone.
    Settle,
    /// Leave it queued for the next pass.
    Leave,
}

/// One queued operation as it stands now: the whole queue read and coalesced again, and its
/// stamps compared against the generations `now` holds at this moment.
///
/// The queue is read again rather than this one row, because a rename queued while the failed
/// batch was in flight merges its title into exactly this operation -- and an entry sent without
/// it would have the service skip that rename as stale when it drained on its own.
pub fn rebuild(
    conn: &Connection,
    project_id: Uuid,
    identity: Uuid,
    operation_id: Uuid,
    now: Generations,
    carries: Carries,
) -> Rebuilt {
    // Nothing is removed on the strength of a read that did not come back.
    let sending = match outbox::one(conn, operation_id, now) {
        Ok(outbox::Alone::Send(sending)) => sending,
        Ok(outbox::Alone::Discard) => return Rebuilt::Settle,
        Ok(outbox::Alone::Gone) => return Rebuilt::Leave,
        Err(_) => return Rebuilt::Leave,
    };
    if sending.operation.telemetry_installation_id != identity.to_string() {
        return Rebuilt::Settle;
    }
    // Offering an operation again alone is a fresh decision to send it, so it answers to the same
    // gate the batch did: a tier the service has not been told about yet would have it drop what
    // it holds no consent for and acknowledge it as skipped, taking the only queued copy with it.
    // A deletion is exempt, here as everywhere.
    if carries == Carries::DeletionsOnly && !sending.operation.delete {
        return Rebuilt::Leave;
    }
    match resolve(conn, project_id, &sending) {
        Ok(Resolved::Ready(entry)) => Rebuilt::Ready(entry),
        Ok(Resolved::Gone) => Rebuilt::Settle,
        Ok(Resolved::NotYet) | Err(_) => Rebuilt::Leave,
    }
}

/// Sends a batch, holding no database while it waits.
pub fn send(sender: &Sender, batch: Batch, rebuild: Rebuild) -> Drained {
    let delivered = deliver(sender, &batch.ready, rebuild);
    let mut settled = batch.settled;
    settled.extend(delivered.settled);
    Drained { settled, retry_after: delivered.retry_after, revoked: delivered.revoked }
}

/// Removes from a Project's queue everything the pass settled.
pub fn settle(conn: &Connection, drained: &Drained) -> AppResult<()> {
    outbox::remove(conn, &drained.settled)
}

/// The same for the deletions kept outside every Project.
pub fn settle_owed(conn: &Connection, drained: &Drained) -> AppResult<()> {
    for operation in &drained.settled {
        conn.execute("DELETE FROM pending_deletes WHERE id = ?1", params![operation.to_string()])?;
    }
    Ok(())
}

/// One operation as the service takes it: which array of the batch it belongs in, and its entry.
pub struct Ready {
    operation_id: Uuid,
    array: &'static str,
    entry: Value,
}

/// What a queued operation's own row turned out to be.
enum Resolved {
    Ready(Ready),
    /// Nothing left locally to send.
    Gone,
    /// Not sendable yet, and left queued: a reply still running has no outcome to report.
    NotYet,
}

fn resolve(conn: &Connection, project_id: Uuid, sending: &Sending) -> AppResult<Resolved> {
    let operation_id = sending.operation.operation_id;
    let id = sending.operation.entity_id;
    if sending.operation.delete {
        return Ok(Resolved::Ready(Ready {
            operation_id,
            array: "deletes",
            entry: json!({ "operation_id": operation_id, "conversation_id": id }),
        }));
    }
    match sending.operation.entity {
        Entity::Conversation => conversation(conn, project_id, operation_id, id, sending.content),
        Entity::Message => message(conn, operation_id, id, sending.content),
        Entity::ResponseMetric => response_metric(conn, operation_id, id),
        Entity::ModelCall => model_call(conn, operation_id, id),
    }
}

/// `title` is left out of the payload entirely, never sent as null, when the history tier does
/// not authorize it: the service distinguishes "not shared" from "empty".
fn conversation(
    conn: &Connection,
    project_id: Uuid,
    operation_id: Uuid,
    id: Uuid,
    content: bool,
) -> AppResult<Resolved> {
    let row = conn
        .query_row(
            "SELECT title, created_at, last_activity_at, sync_rev FROM conversations WHERE id = ?1",
            params![id.to_string()],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, i64>(3)?,
                ))
            },
        )
        .optional()?;
    let Some((title, created_at, last_activity_at, sync_rev)) = row else {
        return Ok(Resolved::Gone);
    };
    let mut entry = json!({
        "operation_id": operation_id,
        "id": id,
        "project_id": project_id,
        "created_at": moment(created_at)?,
        // The remote row refuses activity older than its own creation, which a clock put back
        // between the two writes would otherwise produce.
        "last_activity_at": moment(last_activity_at.max(created_at))?,
        "sync_rev": sync_rev,
    });
    if content {
        entry["title"] = Value::String(title);
    }
    Ok(Resolved::Ready(Ready { operation_id, array: "conversations", entry }))
}

fn message(
    conn: &Connection,
    operation_id: Uuid,
    id: Uuid,
    content: bool,
) -> AppResult<Resolved> {
    let row = conn
        .query_row(
            "SELECT conversation_id, author_kind, author_id, status, reply_to, sequence_number, \
             content, created_at FROM messages WHERE id = ?1",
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
                })
            },
        )
        .optional()?;
    let Some(row) = row else {
        return Ok(Resolved::Gone);
    };
    // A reply still streaming or paused has no status the service accepts; it reaches a terminal
    // one and is queued again, so it is left where it is rather than dropped.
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
    if content {
        entry["content"] = Value::String(row.content);
    }
    Ok(Resolved::Ready(Ready { operation_id, array: "messages", entry }))
}

/// A message as the service needs it, which is not what `Message` carries: no attachments, no
/// components, no text references.
struct MessageRow {
    conversation_id: String,
    author_kind: String,
    author_id: String,
    status: String,
    reply_to: Option<String>,
    sequence_number: i64,
    content: String,
    created_at: i64,
}

fn response_metric(conn: &Connection, operation_id: Uuid, message_id: Uuid) -> AppResult<Resolved> {
    let row = conn
        .query_row(
            "SELECT conversation_id, latency_ms, active_duration_ms, ttft_ms, error_code, \
             completed_at FROM response_metrics WHERE message_id = ?1",
            params![message_id.to_string()],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, Option<i64>>(3)?,
                    row.get::<_, Option<String>>(4)?,
                    row.get::<_, i64>(5)?,
                ))
            },
        )
        .optional()?;
    let Some((conversation_id, latency, active, ttft, error_code, completed_at)) = row else {
        return Ok(Resolved::Gone);
    };
    let entry = json!({
        "operation_id": operation_id,
        "message_id": message_id,
        "conversation_id": parse_id(&conversation_id, "Conversation")?,
        "latency_ms": latency,
        "active_duration_ms": active,
        "ttft_ms": ttft,
        "error_code": error_code,
        "completed_at": moment(completed_at)?,
    });
    Ok(Resolved::Ready(Ready { operation_id, array: "response_metrics", entry }))
}

fn model_call(conn: &Connection, operation_id: Uuid, id: Uuid) -> AppResult<Resolved> {
    let row = conn
        .query_row(
            "SELECT conversation_id, message_id, call_id, run_id, step_id, trait_id, provider, \
             model, status, error_code, tokens_in, tokens_out, duration_ms, ttft_ms, \
             CAST(cost_usd AS TEXT), cost_source, started_at, completed_at \
             FROM model_calls WHERE id = ?1",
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
                    cost_usd: row.get(14)?,
                    cost_source: row.get(15)?,
                    started_at: row.get(16)?,
                    completed_at: row.get(17)?,
                })
            },
        )
        .optional()?;
    let Some(row) = row else {
        return Ok(Resolved::Gone);
    };
    // Every terminal path sweeps an unresolved invocation before queuing it, so one still
    // running belongs to a reply that has not ended: it is left queued, not sent half-written.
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
        "cost_usd": row.cost_usd,
        "cost_source": row.cost_source,
        "started_at": moment(row.started_at)?,
        "completed_at": moment(completed_at)?,
    });
    Ok(Resolved::Ready(Ready { operation_id, array: "model_calls", entry }))
}

/// One invocation as the service needs it. `cost_usd` crosses the wire as a decimal string: the
/// remote column is NUMERIC and a JSON number would round it through a double on the way.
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
    cost_usd: Option<String>,
    cost_source: Option<String>,
    started_at: i64,
    completed_at: Option<i64>,
}

/// Unix milliseconds as RFC 3339, which is the only time format the service takes.
fn moment(at: i64) -> AppResult<String> {
    OffsetDateTime::from_unix_timestamp_nanos(i128::from(at) * 1_000_000)
        .ok()
        .and_then(|moment| moment.format(&Rfc3339).ok())
        .ok_or_else(|| crate::error::AppError::storage("A stored time is not a real moment."))
}

/// What one request settled, and whether the service asked for a pause.
#[derive(Default)]
struct Delivered {
    settled: Vec<Uuid>,
    retry_after: Option<Duration>,
    revoked: Option<RevokedBy>,
}

/// Sends `ready`. A batch the service refuses as malformed is retried an operation at a time, so
/// one bad entry cannot hold back everything queued behind it.
fn deliver(sender: &Sender, ready: &[Ready], rebuild: Rebuild) -> Delivered {
    if ready.is_empty() {
        return Delivered::default();
    }
    match post(sender, ready) {
        Sent::Acknowledged(settled) => Delivered { settled, ..Delivered::default() },
        Sent::Refused => isolate(sender, ready, rebuild),
        Sent::Revoked(by) => Delivered { revoked: Some(by), ..Delivered::default() },
        Sent::Later(retry_after) => Delivered { retry_after, ..Delivered::default() },
    }
}

fn isolate(sender: &Sender, ready: &[Ready], rebuild: Rebuild) -> Delivered {
    let mut settled = Vec::new();
    for one in ready {
        // Built again immediately before its own request: these bytes were serialized for the
        // batch that has since failed, and consent withdrawn while that request was in flight
        // must reach this one.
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
            // Nothing about the service will make these bytes acceptable later, so it is dropped
            // and recorded rather than retried for ever ahead of everything behind it.
            Sent::Refused => {
                eprintln!(
                    "usage data: the service refuses operation {} ({}); it is dropped unsent",
                    one.operation_id, one.array
                );
                settled.push(one.operation_id);
            }
            Sent::Revoked(by) => {
                return Delivered { settled, revoked: Some(by), retry_after: None };
            }
            Sent::Later(retry_after) => {
                return Delivered { settled, retry_after, revoked: None };
            }
        }
    }
    Delivered { settled, ..Delivered::default() }
}

/// What came back from one request.
enum Sent {
    /// The operations to remove locally: the service either applied them or safely skipped them,
    /// which is the same thing to the queue.
    Acknowledged(Vec<Uuid>),
    /// The batch is wrong, or too big, in a way no retry of the same bytes can fix.
    Refused,
    /// The service holds this identity as revoked, so every request under it is refused.
    Revoked(RevokedBy),
    /// Unreachable, too slow, refused for now, or answering something this version does not
    /// understand: everything stays queued for the next drain.
    Later(Option<Duration>),
}

fn post(sender: &Sender, ready: &[Ready]) -> Sent {
    let Ok(answer) = sender.service.post("/v1/ingest", Some(sender.token), &payload(ready)) else {
        return Sent::Later(None);
    };
    match answer.status {
        200 => Sent::Acknowledged(acknowledged(&answer.body)),
        // Both are permanent for these exact bytes: a malformed batch, and one the service
        // rejects unread for its size. Retrying either unchanged can only fail the same way.
        413 | 422 => Sent::Refused,
        401 => revoked(&answer.body).map_or(Sent::Later(None), Sent::Revoked),
        429 => Sent::Later(answer.retry_after),
        status => {
            eprintln!("usage data: the service answered {status}; nothing was dequeued");
            Sent::Later(None)
        }
    }
}

/// Who revoked the identity, when a refusal says the identity is what was refused. A `401` that
/// names no revocation is a credential the service does not accept, which a retry may yet fix.
fn revoked(body: &Value) -> Option<RevokedBy> {
    if body["error"].as_str() != Some("revoked") {
        return None;
    }
    match body["reason"].as_str() {
        Some("admin") => Some(RevokedBy::Administrator),
        _ => Some(RevokedBy::Itself),
    }
}

/// The batch grouped the way `/v1/ingest` reads it. An array with nothing in it is left out
/// entirely, which the contract reads as "none of this kind in this batch".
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

/// The operation ids the service listed as applied or skipped. A skipped one is a safe no-op --
/// already deleted remotely, or superseded by a newer update already stored -- so the queue drops
/// it exactly like an applied one.
fn acknowledged(body: &Value) -> Vec<Uuid> {
    let applied = body["applied"].as_array().into_iter().flatten().filter_map(Value::as_str);
    let skipped = body["skipped"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|entry| entry["operation_id"].as_str());
    let settled: HashSet<&str> = applied.chain(skipped).collect();
    settled.into_iter().filter_map(|id| Uuid::parse_str(id).ok()).collect()
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::accounts::settings::Consent;
    use crate::accounts::telemetry_db;
    use crate::accounts::telemetry_sync::{Answer, SyncError};
    use crate::conversations::usage::{Started, call_started};
    use crate::conversations::{
        SendMessageInput, complete_reply, create, delete, send_message, start_reply,
    };
    use crate::projects::store::Project;
    use crate::projects::test_support::temp_project_sharing;
    use crate::protocol::{Author, AuthorKind, new_id};

    /// Stands in for `/v1/ingest`: it acknowledges everything it is sent, refuses as malformed
    /// any batch holding an operation a test named, and can be made unreachable.
    struct FakeIngest {
        reachable: Mutex<bool>,
        malformed: Mutex<Vec<Uuid>>,
        /// Operations whose request the service rejects for its size, before reading it.
        oversized: Mutex<Vec<Uuid>>,
        /// One entry per request, holding the operation ids that request carried.
        requests: Mutex<Vec<Vec<Uuid>>>,
    }

    impl FakeIngest {
        fn new() -> Self {
            Self {
                reachable: Mutex::new(true),
                malformed: Mutex::new(Vec::new()),
                oversized: Mutex::new(Vec::new()),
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
            assert_eq!(token, Some("held"), "ingest is authenticated by the bearer token alone");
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
            if carried.iter().any(|id| self.malformed.lock().unwrap().contains(id)) {
                let body = json!({ "error": "invalid_batch" });
                return Ok(Answer { status: 422, body, retry_after: None });
            }
            if carried.iter().any(|id| self.oversized.lock().unwrap().contains(id)) {
                return Ok(Answer { status: 413, body: Value::Null, retry_after: None });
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

    /// A Project whose queue holds one Conversation's worth of work: the Conversation, the
    /// question, the reply, its metrics and the one invocation it made.
    fn queued() -> (tempfile::TempDir, Project, Uuid, Generations) {
        let identity = new_id();
        let consent = Consent {
            share_metrics: true,
            share_history: true,
            metrics_generation: 0,
            history_generation: 0,
            telemetry_installation_id: Some(identity),
        };
        let (dir, project) = temp_project_sharing(Arc::new(Mutex::new(consent)));
        let conversation = create(&project).unwrap().id;
        let question = send_message(&project, conversation, text("why"), new_id()).unwrap();
        let author = Author { kind: AuthorKind::System, id: "echo".to_string() };
        let reply = start_reply(&project, conversation, question.id, author).unwrap();
        call_started(
            &project.lock().conn,
            &Started {
                id: new_id(),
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
        complete_reply(&project, reply).unwrap();
        (dir, project, identity, Generations::of(&consent))
    }

    /// Builds an operation again from the Project it was queued in, as a pass does between the
    /// batch the service refused and each single-operation request that follows it.
    fn rebuilding(project: &Project, identity: Uuid, now: Generations) -> impl Fn(Uuid) -> Rebuilt {
        move |operation_id| {
            let conn = &project.lock().conn;
            rebuild(conn, project.id, identity, operation_id, now, Carries::Everything)
        }
    }

    fn still_queued(project: &Project) -> Vec<Uuid> {
        outbox::pending(&project.lock().conn)
            .unwrap()
            .iter()
            .map(|operation| operation.operation_id)
            .collect()
    }

    /// One request's operations, in an order that does not depend on which array each sits in.
    fn sorted(operations: &[Uuid]) -> Vec<Uuid> {
        let mut operations = operations.to_vec();
        operations.sort();
        operations
    }

    /// What a batch would actually send, which is fewer operations than the queue held: the
    /// upserts of one conversation are coalesced into the earliest of them first.
    fn carried(batch: &Batch) -> Vec<Uuid> {
        sorted(&batch.ready.iter().map(|one| one.operation_id).collect::<Vec<_>>())
    }

    #[test]
    fn a_pass_the_service_never_answers_leaves_everything_queued_for_the_next() {
        let (_dir, project, identity, now) = queued();
        let service = FakeIngest::new();
        *service.reachable.lock().unwrap() = false;
        let sender = Sender { service: &service, token: "held" };

        let unreached =
            batch(&project.lock().conn, project.id, identity, now, Carries::Everything).unwrap();
        let owed = carried(&unreached);
        assert!(owed.len() > 1, "{owed:?}");
        let drained = send(&sender, unreached, &rebuilding(&project, identity, now));
        settle(&project.lock().conn, &drained).unwrap();

        assert_eq!(
            sorted(&still_queued(&project)),
            owed,
            "nothing with anything to send is dequeued without an acknowledgement"
        );

        *service.reachable.lock().unwrap() = true;
        let retried =
            batch(&project.lock().conn, project.id, identity, now, Carries::Everything).unwrap();
        let drained = send(&sender, retried, &rebuilding(&project, identity, now));
        settle(&project.lock().conn, &drained).unwrap();

        assert!(still_queued(&project).is_empty(), "the later attempt drained the whole queue");
        let requests = service.requests();
        assert_eq!(requests.len(), 1, "one request, carrying what was queued");
        assert_eq!(sorted(&requests[0]), owed);
    }

    #[test]
    fn one_operation_the_service_will_never_take_does_not_hold_back_the_rest() {
        let (_dir, project, identity, now) = queued();
        let service = FakeIngest::new();
        let sender = Sender { service: &service, token: "held" };

        let whole =
            batch(&project.lock().conn, project.id, identity, now, Carries::Everything).unwrap();
        let owed = carried(&whole);
        let refused = owed[1];
        service.malformed.lock().unwrap().push(refused);
        let drained = send(&sender, whole, &rebuilding(&project, identity, now));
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
        assert_eq!(requests.iter().filter(|carried| **carried == vec![refused]).count(), 1);
    }

    #[test]
    fn one_operation_too_large_for_the_service_does_not_block_the_queue_for_ever() {
        let (_dir, project, identity, now) = queued();
        let service = FakeIngest::new();
        let sender = Sender { service: &service, token: "held" };

        let whole =
            batch(&project.lock().conn, project.id, identity, now, Carries::Everything).unwrap();
        let owed = carried(&whole);
        service.oversized.lock().unwrap().push(owed[1]);
        let drained = send(&sender, whole, &rebuilding(&project, identity, now));
        settle(&project.lock().conn, &drained).unwrap();

        assert!(
            still_queued(&project).is_empty(),
            "a body the service refuses unread is refused the same way every time, so the one \
             operation at fault is dropped rather than resent ahead of everything behind it"
        );
    }

    #[test]
    fn an_operation_offered_again_alone_is_not_sent_under_consent_withdrawn_since_the_batch() {
        let (_dir, project, identity, now) = queued();
        let service = FakeIngest::new();
        let sender = Sender { service: &service, token: "held" };

        let whole =
            batch(&project.lock().conn, project.id, identity, now, Carries::Everything).unwrap();
        service.malformed.lock().unwrap().push(carried(&whole)[0]);
        // Both tiers are withdrawn while that batch is in flight, which is what advances their
        // generations: every stamp on the queue is stale by the time the batch comes back.
        let withdrawn = Generations { metrics: now.metrics + 1, history: now.history + 1 };
        let drained = send(&sender, whole, &rebuilding(&project, identity, withdrawn));
        settle(&project.lock().conn, &drained).unwrap();

        assert_eq!(
            service.requests().len(),
            1,
            "only the batch itself: nothing is offered again under consent that has since gone"
        );
        assert!(still_queued(&project).is_empty(), "what no tier authorizes is removed unsent");
    }

    #[test]
    fn a_pass_that_may_carry_nothing_else_still_carries_a_deletion() {
        let (_dir, project, identity, now) = queued();
        let doomed = create(&project).unwrap().id;
        delete(&project, doomed).unwrap();

        let deletions =
            batch(&project.lock().conn, project.id, identity, now, Carries::DeletionsOnly).unwrap();

        let arrays: Vec<&str> = deletions.ready.iter().map(|one| one.array).collect();
        assert_eq!(
            arrays,
            vec!["deletes"],
            "deletion is never gated by consent, this least of all"
        );
        let everything =
            batch(&project.lock().conn, project.id, identity, now, Carries::Everything).unwrap();
        let owed: HashSet<Uuid> = everything.ready.iter().map(|one| one.operation_id).collect();
        assert!(
            deletions.settled.iter().all(|operation| !owed.contains(operation)),
            "what this pass may not send is left queued for the one that may: {:?}",
            deletions.settled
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

        // What a removal that took the database and then failed on a file Windows held open
        // leaves behind: a folder nothing can list or open again, which the app no longer shows
        // and the user can no longer ask to delete.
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
        let (_dir, project, identity, now) = queued();
        let ready =
            batch(&project.lock().conn, project.id, identity, now, Carries::Everything).unwrap();
        let payload = payload(&ready.ready);

        let conversation = &payload["conversations"][0];
        assert_eq!(conversation["project_id"], json!(project.id));
        assert!(conversation["title"].is_string(), "history is on, so the title goes with it");
        let created_at: i64 = project
            .lock()
            .conn
            .query_row("SELECT created_at FROM conversations LIMIT 1", [], |row| row.get(0))
            .unwrap();
        assert_eq!(conversation["created_at"], json!(moment(created_at).unwrap()));
        assert!(conversation["created_at"].as_str().unwrap().ends_with('Z'), "{conversation:?}");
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
