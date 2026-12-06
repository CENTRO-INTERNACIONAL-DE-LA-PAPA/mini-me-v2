//! The local sync queue: which operations are owed to the telemetry service, under which
//! identity, and what consent still authorizes by the time a batch is built. It holds pointers
//! only -- the row each one names is read from its own table at send time, never copied here.

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, OptionalExtension, params};
use uuid::Uuid;

use crate::accounts::settings::Consent;
use crate::error::AppResult;
use crate::projects::store::parse_id;
use crate::protocol::{new_id, now_ms};

/// What kind of row a queued operation points at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entity {
    Conversation,
    Message,
    ResponseMetric,
    ModelCall,
}

impl Entity {
    fn name(self) -> &'static str {
        match self {
            Entity::Conversation => "conversation",
            Entity::Message => "message",
            Entity::ResponseMetric => "response_metric",
            Entity::ModelCall => "model_call",
        }
    }

    fn parse(name: &str) -> Option<Self> {
        match name {
            "conversation" => Some(Entity::Conversation),
            "message" => Some(Entity::Message),
            "response_metric" => Some(Entity::ResponseMetric),
            "model_call" => Some(Entity::ModelCall),
            _ => None,
        }
    }

    /// Whether sharing conversation history can justify queuing it: only the rows that carry a
    /// title or message text.
    fn carries_content(self) -> bool {
        matches!(self, Entity::Conversation | Entity::Message)
    }
}

/// The consent generation of each tier at the moment a row was queued, or at the moment a batch
/// is built -- the two are compared, never a tier's own on/off state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Generations {
    pub metrics: u64,
    pub history: u64,
}

impl Generations {
    /// The generations as `Settings` holds them, which is the only place the comparison reads
    /// them from: a Project closed when a tier was turned off was never swept and never needs
    /// to be.
    pub fn of(consent: &Consent) -> Self {
        Self { metrics: consent.metrics_generation, history: consent.history_generation }
    }
}

/// One queued operation, without the row it points at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Queued {
    pub operation_id: Uuid,
    /// The identity that queued it, carried as stored: the drainer presents it, never reads it.
    pub telemetry_installation_id: String,
    pub entity: Entity,
    pub entity_id: Uuid,
    /// A conversation's remote deletion, which carries no stamp and no consent of any kind.
    pub delete: bool,
    pub metrics_gen_at_enqueue: Option<u64>,
    pub history_gen_at_enqueue: Option<u64>,
}

/// What a queued operation may still do once its stamps meet the current generations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Eligibility {
    /// Send it; `content` says whether its title or message text goes with it.
    Send { content: bool },
    /// Every tier that authorized it has been turned off since: drop it unsent.
    Discard,
}

/// A stamp still equal to its tier's current generation means that tier has been on continuously
/// since the operation was queued. That is why no tier's own on/off state is consulted here: an
/// on-to-off transition is exactly what advances the generation, so a matching stamp already
/// implies the tier is on now. A `response_metric`/`model_call` operation never carries history's
/// stamp, so `content` is false for one by construction, and it sends on metrics' stamp alone.
fn eligibility(operation: &Queued, now: Generations) -> Eligibility {
    if operation.delete {
        return Eligibility::Send { content: false };
    }
    let metrics = operation.metrics_gen_at_enqueue == Some(now.metrics);
    let content = operation.history_gen_at_enqueue == Some(now.history);
    if metrics || content {
        Eligibility::Send { content }
    } else {
        Eligibility::Discard
    }
}

/// A queued operation to send, and whether its title or message text goes with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sending {
    pub operation: Queued,
    pub content: bool,
}

/// The queue as the generations current at this moment leave it.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct NextBatch {
    pub send: Vec<Sending>,
    /// Operations no tier still authorizes, to remove unsent.
    pub discard: Vec<Uuid>,
}

/// Coalesces the queue, then splits what is left against `now` -- which the caller reads fresh
/// from `Settings` as it builds the batch, never from a value cached earlier, and never from a
/// sweep of the queue itself, which could not have reached a Project that was closed when a tier
/// was turned off.
pub fn next_batch(conn: &Connection, now: Generations) -> AppResult<NextBatch> {
    let mut batch = NextBatch::default();
    for operation in coalesce_conversations(conn, pending(conn)?, Coalescing::Every)? {
        match eligibility(&operation, now) {
            Eligibility::Send { content } => batch.send.push(Sending { operation, content }),
            Eligibility::Discard => batch.discard.push(operation.operation_id),
        }
    }
    Ok(batch)
}

/// What one queued operation turned out to be, read again on its own.
pub enum Alone {
    Send(Sending),
    /// No tier still authorizes it.
    Discard,
    /// It is no longer queued: an earlier retry in this same pass settled it.
    Gone,
}

/// One queued operation, with its own conversation's later upserts merged into it and no other
/// conversation touched.
///
/// A refused batch is offered again an operation at a time, so only this one is about to be sent.
/// Coalescing the rest here would delete a rename belonging to a conversation whose own request
/// is already in flight, and that request's acknowledgement would then settle it on the title it
/// was built with -- leaving the service the older title and the rename nowhere.
pub fn one(conn: &Connection, operation_id: Uuid, now: Generations) -> AppResult<Alone> {
    let queued = pending(conn)?;
    let Some(found) = queued.iter().find(|queued| queued.operation_id == operation_id) else {
        return Ok(Alone::Gone);
    };
    let scope = if found.delete || found.entity != Entity::Conversation {
        Coalescing::None
    } else {
        Coalescing::Just(found.entity_id)
    };
    let merged = coalesce_conversations(conn, queued, scope)?;
    let Some(operation) = merged.into_iter().find(|queued| queued.operation_id == operation_id)
    else {
        return Ok(Alone::Gone);
    };
    Ok(match eligibility(&operation, now) {
        Eligibility::Send { content } => Alone::Send(Sending { operation, content }),
        Eligibility::Discard => Alone::Discard,
    })
}

/// Leaves one queued upsert of each conversation -- the earliest, stamped with every
/// authorization the ones behind it carried -- and removes those, in the queue itself.
///
/// Every upsert reads its conversation's row at send time, so two of them carry the same
/// `sync_rev` -- and the service keeps the first and skips the second as stale, silently losing
/// whatever the later one was queued for. A renamed title arriving behind a metrics-only upsert
/// is exactly that loss. The one kept is the earliest because a conversation's row has to reach
/// the service no later than the messages that name it: a request carries a bounded number of
/// operations, so an upsert moved behind a hundred queued messages would leave that first request
/// naming a conversation the service does not have.
///
/// The merged stamps are written down rather than held for the length of one batch: a batch that
/// fills, times out or is refused before this operation is sent must still find the rename's
/// authorization on the one row that outlives it. Merging takes the later stamp of each tier,
/// which is the only one that can still equal that tier's current generation.
/// Which conversations a pass may merge and remove queued upserts for.
enum Coalescing {
    /// Every one of them: a whole batch is about to be built from what is left.
    Every,
    /// Only this one, the conversation of the single operation about to be retried.
    Just(Uuid),
    /// None at all: the operation about to be retried is not a conversation's.
    None,
}

fn coalesce_conversations(
    conn: &Connection,
    queued: Vec<Queued>,
    scope: Coalescing,
) -> AppResult<Vec<Queued>> {
    let mut kept: HashMap<Uuid, usize> = HashMap::new();
    let mut merged: Vec<Queued> = Vec::with_capacity(queued.len());
    let mut merged_into: HashSet<usize> = HashSet::new();
    let mut superseded: Vec<Uuid> = Vec::new();
    for operation in queued {
        let in_scope = match scope {
            Coalescing::Every => true,
            Coalescing::Just(conversation) => conversation == operation.entity_id,
            Coalescing::None => false,
        };
        if operation.delete || operation.entity != Entity::Conversation || !in_scope {
            merged.push(operation);
            continue;
        }
        match kept.get(&operation.entity_id) {
            Some(&index) => {
                let first = &mut merged[index];
                first.metrics_gen_at_enqueue =
                    first.metrics_gen_at_enqueue.max(operation.metrics_gen_at_enqueue);
                first.history_gen_at_enqueue =
                    first.history_gen_at_enqueue.max(operation.history_gen_at_enqueue);
                merged_into.insert(index);
                superseded.push(operation.operation_id);
            }
            None => {
                kept.insert(operation.entity_id, merged.len());
                merged.push(operation);
            }
        }
    }
    if superseded.is_empty() {
        return Ok(merged);
    }
    let tx = conn.unchecked_transaction()?;
    for first in merged_into {
        let operation = &merged[first];
        tx.execute(
            "UPDATE sync_outbox SET metrics_gen_at_enqueue = ?2, history_gen_at_enqueue = ?3 \
             WHERE id = ?1",
            params![
                operation.operation_id.to_string(),
                operation.metrics_gen_at_enqueue.map(|stamp| stamp as i64),
                operation.history_gen_at_enqueue.map(|stamp| stamp as i64)
            ],
        )?;
    }
    remove(&tx, &superseded)?;
    tx.commit()?;
    Ok(merged)
}

/// The queue in the order it was written, which is also the order it has to drain in: a reply
/// queued together with the message it answers must not reach the service in an earlier batch
/// than that message.
pub fn pending(conn: &Connection) -> AppResult<Vec<Queued>> {
    let mut stmt = conn.prepare(
        "SELECT id, telemetry_installation_id, entity_type, entity_id, op, \
         metrics_gen_at_enqueue, history_gen_at_enqueue FROM sync_outbox \
         ORDER BY queued_at, rowid",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok(QueuedRow {
            id: row.get(0)?,
            telemetry_installation_id: row.get(1)?,
            entity_type: row.get(2)?,
            entity_id: row.get(3)?,
            op: row.get(4)?,
            metrics_gen_at_enqueue: row.get(5)?,
            history_gen_at_enqueue: row.get(6)?,
        })
    })?;
    rows.collect::<Result<Vec<_>, _>>()?.into_iter().map(read).collect()
}

/// `sync_outbox` as it is stored.
struct QueuedRow {
    id: String,
    telemetry_installation_id: String,
    entity_type: String,
    entity_id: String,
    op: String,
    metrics_gen_at_enqueue: Option<i64>,
    history_gen_at_enqueue: Option<i64>,
}

fn read(row: QueuedRow) -> AppResult<Queued> {
    Ok(Queued {
        operation_id: parse_id(&row.id, "queued operation")?,
        telemetry_installation_id: row.telemetry_installation_id,
        entity: Entity::parse(&row.entity_type)
            .ok_or_else(|| crate::error::AppError::storage("A queued operation is unreadable."))?,
        entity_id: parse_id(&row.entity_id, "queued operation")?,
        delete: row.op == "delete",
        metrics_gen_at_enqueue: row.metrics_gen_at_enqueue.map(|stamp| stamp as u64),
        history_gen_at_enqueue: row.history_gen_at_enqueue.map(|stamp| stamp as u64),
    })
}

/// Removes operations by id -- acknowledged by the service, or discarded unsent.
pub fn remove(conn: &Connection, operations: &[Uuid]) -> AppResult<()> {
    for operation in operations {
        conn.execute("DELETE FROM sync_outbox WHERE id = ?1", params![operation.to_string()])?;
    }
    Ok(())
}

/// One row to queue: which it is, and whether the history tier may put its title or message
/// text in it. A row the caller did not name -- pulled in only so another row's `reply_to`
/// resolves -- never may: it is a pointer, not a second chance to share text that the history
/// tier did not authorize when that message was queued as itself.
struct Queuing {
    entity: Entity,
    id: Uuid,
    content: bool,
}

/// `entities` with the message every queued reply answers, and so on up the chain, each placed
/// before the message naming it.
///
/// The service refuses a batch whose `reply_to` names a message it has never received, which is
/// what a reply queued after sharing began mid-conversation would otherwise do. Queuing the
/// parent again when it was already sent costs one idempotent upsert; leaving it out costs the
/// whole batch. The parent goes as a pointer only: the service keeps whatever text it already
/// holds for a row an upsert leaves out, so nothing of it is lost and nothing is sent twice.
fn with_parents(conn: &Connection, entities: &[(Entity, Uuid)]) -> AppResult<Vec<Queuing>> {
    let named: HashSet<Uuid> = entities
        .iter()
        .filter(|(entity, _)| *entity == Entity::Message)
        .map(|(_, id)| *id)
        .collect();
    let mut queued: Vec<Queuing> = Vec::with_capacity(entities.len());
    let mut seen: HashSet<Uuid> = HashSet::new();
    for (entity, id) in entities {
        if *entity != Entity::Message {
            queued.push(Queuing { entity: *entity, id: *id, content: true });
            continue;
        }
        let mut chain = Vec::new();
        let mut next = Some(*id);
        while let Some(message_id) = next {
            if !seen.insert(message_id) {
                break;
            }
            chain.push(message_id);
            next = replied_to(conn, message_id)?;
        }
        queued.extend(chain.into_iter().rev().map(|parent| Queuing {
            entity: Entity::Message,
            id: parent,
            content: named.contains(&parent),
        }));
    }
    Ok(queued)
}

fn replied_to(conn: &Connection, message_id: Uuid) -> AppResult<Option<Uuid>> {
    let parent: Option<String> = conn
        .query_row(
            "SELECT reply_to FROM messages WHERE id = ?1",
            params![message_id.to_string()],
            |row| row.get(0),
        )
        .optional()?
        .flatten();
    parent.map(|id| parse_id(&id, "Message")).transpose()
}

/// The only thing that ever moves `sync_rev`. It orders one conversation's upserts for the
/// service, which keeps the newest and skips anything not strictly newer, so every queued upsert
/// has to carry a number no earlier one carried. It means nothing locally.
fn advance(conn: &Connection, conversation_id: Uuid) -> AppResult<()> {
    conn.execute(
        "UPDATE conversations SET sync_rev = sync_rev + 1 WHERE id = ?1",
        params![conversation_id.to_string()],
    )?;
    Ok(())
}

/// The generation of each tier that authorizes queuing `entity` right now.
struct Stamps {
    metrics: Option<i64>,
    history: Option<i64>,
}

fn stamps(consent: &Consent, queuing: &Queuing) -> Option<Stamps> {
    let metrics = consent.share_metrics.then_some(consent.metrics_generation as i64);
    if !queuing.entity.carries_content() || !queuing.content {
        // Nothing here may carry text: a metric or an invocation, or a message pulled in only so
        // a reply's `reply_to` resolves. Metrics' stamp is the only one that gates a row without
        // also authorizing its text, so one of these is queued only while that tier is on.
        // Stamping it with the generation of a tier that is off would claim an authorization that
        // was never given, and leave the row sendable after the tier that did want it -- history,
        // when it is the only one on -- had been withdrawn.
        return metrics.map(|metrics| Stamps { metrics: Some(metrics), history: None });
    }
    let history = consent.share_history.then_some(consent.history_generation as i64);
    (metrics.is_some() || history.is_some()).then_some(Stamps { metrics, history })
}

/// Queues `entities` for one conversation, in the caller's transaction, stamped with the
/// generation of each tier that authorizes them now.
///
/// Nothing is queued -- and no owning identity recorded -- when nothing has enrolled, when no
/// tier authorizes any of them, or when this conversation is already owned by an identity other
/// than the current one. That last case only follows a permanently lost credential, and a
/// conversation is never split across two identities: its sync simply stops.
pub fn queue(
    conn: &Connection,
    consent: &Consent,
    conversation_id: Uuid,
    entities: &[(Entity, Uuid)],
) -> AppResult<()> {
    let Some(identity) = consent.telemetry_installation_id else {
        return Ok(());
    };
    let identity = identity.to_string();
    if owner(conn, conversation_id)?.is_some_and(|owner| owner != identity) {
        return Ok(());
    }
    let queued: Vec<_> = with_parents(conn, entities)?
        .into_iter()
        .filter_map(|queuing| stamps(consent, &queuing).map(|stamps| (queuing, stamps)))
        .collect();
    if queued.is_empty() {
        return Ok(());
    }
    let queued_at = now_ms();
    record_owner(conn, conversation_id, &identity, queued_at)?;
    if queued.iter().any(|(queuing, _)| queuing.entity == Entity::Conversation) {
        advance(conn, conversation_id)?;
    }
    for (Queuing { entity, id: entity_id, .. }, stamps) in queued {
        conn.execute(
            "INSERT INTO sync_outbox (id, telemetry_installation_id, entity_type, entity_id, op, \
             metrics_gen_at_enqueue, history_gen_at_enqueue, queued_at) \
             VALUES (?1, ?2, ?3, ?4, 'upsert', ?5, ?6, ?7)",
            params![
                new_id().to_string(),
                identity,
                entity.name(),
                entity_id.to_string(),
                stamps.metrics,
                stamps.history,
                queued_at
            ],
        )?;
    }
    Ok(())
}

/// Queues the remote deletion a conversation leaves behind, under the identity that shared it,
/// and drops whatever is still queued for it: an upsert for a conversation about to stop
/// existing locally has nothing left to read. A conversation nothing was ever queued for owes no
/// deletion, so none is queued and nothing is ever sent for it.
pub fn queue_delete(conn: &Connection, conversation_id: Uuid) -> AppResult<()> {
    drop_pending_upserts(conn, conversation_id)?;
    let Some(identity) = owner(conn, conversation_id)? else {
        return Ok(());
    };
    conn.execute(
        "INSERT INTO sync_outbox (id, telemetry_installation_id, entity_type, entity_id, op, \
         queued_at) VALUES (?1, ?2, 'conversation', ?3, 'delete', ?4)",
        params![new_id().to_string(), identity, conversation_id.to_string(), now_ms()],
    )?;
    Ok(())
}

fn drop_pending_upserts(conn: &Connection, conversation_id: Uuid) -> AppResult<()> {
    conn.execute(
        "DELETE FROM sync_outbox WHERE op = 'upsert' AND (entity_id = ?1 \
         OR entity_id IN (SELECT id FROM messages WHERE conversation_id = ?1) \
         OR entity_id IN (SELECT id FROM model_calls WHERE conversation_id = ?1))",
        params![conversation_id.to_string()],
    )?;
    Ok(())
}

/// A remote deletion that outlives the Project holding it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwedDelete {
    pub operation_id: Uuid,
    pub telemetry_installation_id: String,
    pub conversation_id: Uuid,
    pub queued_at: i64,
}

/// Every remote deletion a Project still owes: the ones already queued, keeping their own
/// operation id and identity, and one more for every conversation still recorded as shared --
/// evidence that outlives the outbox row it came from, which is removed as soon as it drains.
pub fn owed_deletes(conn: &Connection) -> AppResult<Vec<OwedDelete>> {
    let mut owed = queued_deletes(conn)?;
    let already: HashSet<Uuid> = owed.iter().map(|delete| delete.conversation_id).collect();
    let queued_at = now_ms();
    for (conversation_id, identity) in owners(conn)? {
        if already.contains(&conversation_id) {
            continue;
        }
        owed.push(OwedDelete {
            operation_id: new_id(),
            telemetry_installation_id: identity,
            conversation_id,
            queued_at,
        });
    }
    Ok(owed)
}

fn queued_deletes(conn: &Connection) -> AppResult<Vec<OwedDelete>> {
    let mut stmt = conn.prepare(
        "SELECT id, telemetry_installation_id, entity_id, queued_at FROM sync_outbox \
         WHERE op = 'delete' ORDER BY queued_at, id",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, i64>(3)?,
        ))
    })?;
    let mut deletes = Vec::new();
    for row in rows {
        let (id, identity, conversation_id, queued_at) = row?;
        deletes.push(OwedDelete {
            operation_id: parse_id(&id, "queued operation")?,
            telemetry_installation_id: identity,
            conversation_id: parse_id(&conversation_id, "Conversation")?,
            queued_at,
        });
    }
    Ok(deletes)
}

fn owners(conn: &Connection) -> AppResult<Vec<(Uuid, String)>> {
    let mut stmt =
        conn.prepare("SELECT conversation_id, telemetry_installation_id FROM conversation_identities")?;
    let rows = stmt
        .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))?;
    let mut owners = Vec::new();
    for row in rows {
        let (conversation_id, identity) = row?;
        owners.push((parse_id(&conversation_id, "Conversation")?, identity));
    }
    Ok(owners)
}

/// The one telemetry identity this conversation syncs under, if anything was ever queued for it.
fn owner(conn: &Connection, conversation_id: Uuid) -> AppResult<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT telemetry_installation_id FROM conversation_identities WHERE conversation_id = ?1",
            params![conversation_id.to_string()],
            |row| row.get(0),
        )
        .optional()?)
}

/// Kept once set: a conversation's owning identity is fixed for its whole local life.
fn record_owner(
    conn: &Connection,
    conversation_id: Uuid,
    identity: &str,
    at: i64,
) -> AppResult<()> {
    conn.execute(
        "INSERT OR IGNORE INTO conversation_identities (conversation_id, \
         telemetry_installation_id, first_queued_at) VALUES (?1, ?2, ?3)",
        params![conversation_id.to_string(), identity, at],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::accounts::settings::Settings;
    use crate::accounts::telemetry_db;
    use crate::conversations::usage::{Started, call_started};
    use crate::conversations::{
        Answer, PausedRun, SendMessageInput, answer_approval, cancel_reply, complete_reply, create,
        delete, fail_reply, pause_reply, rename, send_message, start_reply, stop_reply,
    };
    use crate::projects::store::Project;
    use crate::projects::test_support::temp_project_sharing;
    use crate::protocol::{Author, AuthorKind, MessageStatus};

    fn sharing(identity: Uuid) -> Consent {
        Consent {
            share_metrics: true,
            share_history: true,
            metrics_generation: 0,
            history_generation: 0,
            telemetry_installation_id: Some(identity),
        }
    }

    fn echo() -> Author {
        Author { kind: AuthorKind::System, id: "echo".to_string() }
    }

    fn text(content: &str) -> SendMessageInput {
        SendMessageInput {
            content: content.to_string(),
            attachments: Vec::new(),
            text_components: Vec::new(),
        }
    }

    /// A Conversation with a question, a reply still streaming, and one invocation under way.
    struct Streaming {
        conversation: Uuid,
        reply: Uuid,
        call: Uuid,
    }

    fn streaming_reply(project: &Project) -> Streaming {
        let conversation = create(project).unwrap().id;
        let question = send_message(project, conversation, text("why"), new_id()).unwrap();
        let reply = start_reply(project, conversation, question.id, echo()).unwrap();
        let call = new_id();
        call_started(
            &project.lock().conn,
            &Started {
                id: call,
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
        Streaming { conversation, reply, call }
    }

    fn queued_for(project: &Project, entity: Entity, id: Uuid) -> usize {
        pending(&project.lock().conn)
            .unwrap()
            .iter()
            .filter(|operation| operation.entity == entity && operation.entity_id == id)
            .count()
    }

    fn owners_recorded(project: &Project) -> usize {
        project
            .lock()
            .conn
            .query_row("SELECT COUNT(*) FROM conversation_identities", [], |row| {
                row.get::<_, i64>(0)
            })
            .unwrap() as usize
    }

    /// Pauses the reply at an approval, so answering it with a refusal ends the reply.
    fn pause(project: &Project, reply: Uuid) -> Uuid {
        let component_id = new_id();
        let paused = PausedRun {
            message_id: reply,
            step_id: "ask".into(),
            component_id,
            run: serde_json::json!({ "input": { "text": "q" } }),
            output: None,
            state: "opaque".into(),
        };
        pause_reply(project, paused, "Go on?", false).unwrap();
        component_id
    }

    #[test]
    fn every_path_that_ends_a_reply_queues_its_metrics_and_its_calls() {
        for ending in ["complete", "fail", "cancel", "stop", "approval"] {
            // Nothing is shared while the Conversation is built, so what the queue holds
            // afterward can only have come from the reply ending.
            let consent = Arc::new(Mutex::new(Consent::default()));
            let (_dir, project) = temp_project_sharing(Arc::clone(&consent));
            let reply = streaming_reply(&project);
            let component = (ending == "approval").then(|| pause(&project, reply.reply));
            let identity = new_id();
            *consent.lock().unwrap() = sharing(identity);

            match ending {
                "complete" => {
                    complete_reply(&project, reply.reply).unwrap();
                }
                "fail" => fail_reply(&project, reply.reply, "trait_error", "It stopped.").unwrap(),
                "cancel" => cancel_reply(&project, reply.reply).unwrap(),
                "stop" => {
                    stop_reply(&project, reply.conversation).unwrap();
                }
                _ => {
                    let refused = Answer::Approved { approved: false };
                    answer_approval(&project, reply.reply, component.unwrap(), &refused).unwrap();
                }
            }

            let queued = pending(&project.lock().conn).unwrap();
            let kinds: Vec<Entity> = queued.iter().map(|operation| operation.entity).collect();
            assert_eq!(
                kinds.iter().filter(|kind| **kind == Entity::ResponseMetric).count(),
                1,
                "ending by {ending}: {queued:?}"
            );
            assert_eq!(queued_for(&project, Entity::ModelCall, reply.call), 1, "ending by {ending}");
            assert_eq!(queued_for(&project, Entity::Message, reply.reply), 1, "ending by {ending}");
            assert_eq!(
                queued_for(&project, Entity::Conversation, reply.conversation),
                1,
                "ending by {ending}"
            );
            assert!(
                queued.iter().all(|operation| operation.telemetry_installation_id
                    == identity.to_string()),
                "ending by {ending}: every operation is owned by the identity that queued it"
            );
            assert_eq!(owners_recorded(&project), 1, "ending by {ending}");
        }
    }

    #[test]
    fn a_reply_that_cannot_record_its_metrics_queues_nothing_and_does_not_end() {
        let consent = Arc::new(Mutex::new(Consent::default()));
        let (_dir, project) = temp_project_sharing(Arc::clone(&consent));
        let reply = streaming_reply(&project);
        *consent.lock().unwrap() = sharing(new_id());
        // The metrics row this reply is about to write is already there, so writing it fails
        // halfway through the closure that also sweeps the call and queues everything.
        project
            .lock()
            .conn
            .execute(
                "INSERT INTO response_metrics (message_id, conversation_id, latency_ms, \
                 active_duration_ms, ttft_ms, error_code, completed_at) \
                 VALUES (?1, ?2, 0, 0, NULL, NULL, 0)",
                params![reply.reply.to_string(), reply.conversation.to_string()],
            )
            .unwrap();

        assert!(complete_reply(&project, reply.reply).is_err());

        let state = project.lock();
        let (_, message) = state.load_message_with(reply.reply, false).unwrap().unwrap();
        assert_eq!(message.status, MessageStatus::Streaming, "the reply did not end");
        let call_status: String = state
            .conn
            .query_row(
                "SELECT status FROM model_calls WHERE id = ?1",
                params![reply.call.to_string()],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(call_status, "running", "the sweep rolled back with the rest");
        assert!(pending(&state.conn).unwrap().is_empty());
        drop(state);
        assert_eq!(owners_recorded(&project), 0);
    }

    #[test]
    fn a_conversation_owned_by_another_identity_queues_nothing_under_either() {
        let elsewhere = new_id();
        let consent = Arc::new(Mutex::new(Consent::default()));
        let (_dir, project) = temp_project_sharing(Arc::clone(&consent));
        let reply = streaming_reply(&project);
        project
            .lock()
            .conn
            .execute(
                "INSERT INTO conversation_identities (conversation_id, \
                 telemetry_installation_id, first_queued_at) VALUES (?1, ?2, 0)",
                params![reply.conversation.to_string(), elsewhere.to_string()],
            )
            .unwrap();
        *consent.lock().unwrap() = sharing(new_id());

        complete_reply(&project, reply.reply).unwrap();

        assert!(
            pending(&project.lock().conn).unwrap().is_empty(),
            "a conversation whose identity was lost stops syncing rather than changing hands"
        );
        let owner: String = project
            .lock()
            .conn
            .query_row(
                "SELECT telemetry_installation_id FROM conversation_identities WHERE \
                 conversation_id = ?1",
                params![reply.conversation.to_string()],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(owner, elsewhere.to_string());
    }

    #[test]
    fn only_a_conversation_that_was_shared_leaves_a_deletion_behind() {
        let consent = Arc::new(Mutex::new(Consent::default()));
        let (_dir, project) = temp_project_sharing(Arc::clone(&consent));
        let never_shared = create(&project).unwrap().id;
        send_message(&project, never_shared, text("private"), new_id()).unwrap();
        delete(&project, never_shared).unwrap();
        assert!(
            pending(&project.lock().conn).unwrap().is_empty(),
            "nothing was ever queued for it, so nothing is owed for it"
        );

        let identity = new_id();
        *consent.lock().unwrap() = sharing(identity);
        let shared = create(&project).unwrap().id;
        send_message(&project, shared, text("shared"), new_id()).unwrap();
        // Everything queued for it has been acknowledged, as it is the moment it drains.
        project.lock().conn.execute("DELETE FROM sync_outbox", []).unwrap();
        // Both tiers off, and off for good: the generations have moved past every stamp.
        *consent.lock().unwrap() = Consent {
            metrics_generation: 1,
            history_generation: 1,
            telemetry_installation_id: Some(identity),
            ..Consent::default()
        };

        delete(&project, shared).unwrap();

        let queued = pending(&project.lock().conn).unwrap();
        assert_eq!(queued.len(), 1, "{queued:?}");
        let deletion = &queued[0];
        assert!(deletion.delete);
        assert_eq!(deletion.entity_id, shared);
        assert_eq!(deletion.telemetry_installation_id, identity.to_string());
        assert_eq!(
            eligibility(deletion, Generations { metrics: 1, history: 1 }),
            Eligibility::Send { content: false },
            "a deletion is never gated by consent, now or in the past"
        );
    }

    #[test]
    fn a_deletion_outlives_the_project_that_owed_it() {
        let identity = new_id();
        let consent = Arc::new(Mutex::new(sharing(identity)));
        let (_dir, project) = temp_project_sharing(Arc::clone(&consent));
        let deleted = create(&project).unwrap().id;
        let kept = create(&project).unwrap().id;
        send_message(&project, kept, text("still here"), new_id()).unwrap();
        delete(&project, deleted).unwrap();
        // The deletion is the only thing left queued; everything else has been acknowledged.
        project.lock().conn.execute("DELETE FROM sync_outbox WHERE op = 'upsert'", []).unwrap();

        let owed = owed_deletes(&project.lock().conn).unwrap();
        let conversations: HashSet<Uuid> =
            owed.iter().map(|delete| delete.conversation_id).collect();
        assert_eq!(conversations, HashSet::from([deleted, kept]));
        let queued_id = pending(&project.lock().conn).unwrap()[0].operation_id;
        assert!(
            owed.iter().any(|delete| delete.operation_id == queued_id),
            "the deletion already queued keeps its own operation id"
        );
        assert!(
            owed.iter().all(|delete| delete.telemetry_installation_id == identity.to_string()),
            "each deletion keeps the identity that shared its conversation"
        );

        let config = tempfile::tempdir().unwrap();
        let folder = project.paths.database();
        let folder = folder.parent().unwrap();
        telemetry_db::keep(&telemetry_db::open(config.path()).unwrap(), folder, &owed).unwrap();
        let reopened = telemetry_db::open(config.path()).unwrap();
        let kept_deletes: i64 = reopened
            .query_row("SELECT COUNT(*) FROM pending_deletes", [], |row| row.get(0))
            .unwrap();
        assert_eq!(kept_deletes, 2, "both survive the Project's own files");
    }

    #[test]
    fn a_title_change_alone_is_queued_and_moves_the_conversation_forward() {
        let (_dir, project) = temp_project_sharing(Arc::new(Mutex::new(sharing(new_id()))));
        let conversation = create(&project).unwrap().id;
        let sync_rev = || -> i64 {
            project
                .lock()
                .conn
                .query_row(
                    "SELECT sync_rev FROM conversations WHERE id = ?1",
                    params![conversation.to_string()],
                    |row| row.get(0),
                )
                .unwrap()
        };
        let before = sync_rev();
        project.lock().conn.execute("DELETE FROM sync_outbox", []).unwrap();

        rename(&project, conversation, "Late blight in the highlands").unwrap();

        let queued = pending(&project.lock().conn).unwrap();
        assert_eq!(queued.len(), 1, "{queued:?}");
        assert_eq!(queued[0].entity, Entity::Conversation);
        assert_eq!(queued[0].entity_id, conversation);
        assert!(
            sync_rev() > before,
            "a title adds no event, so only sync_rev can tell the service which is newer"
        );
    }

    #[test]
    fn a_reply_queues_the_message_it_answers_even_when_sharing_began_after_it() {
        let consent = Arc::new(Mutex::new(Consent::default()));
        let (_dir, project) = temp_project_sharing(Arc::clone(&consent));
        let conversation = create(&project).unwrap().id;
        let question = send_message(&project, conversation, text("why"), new_id()).unwrap();
        let reply = start_reply(&project, conversation, question.id, echo()).unwrap();
        assert!(
            pending(&project.lock().conn).unwrap().is_empty(),
            "nothing was shared while the question was asked"
        );
        *consent.lock().unwrap() = sharing(new_id());

        complete_reply(&project, reply).unwrap();

        let messages: Vec<Uuid> = pending(&project.lock().conn)
            .unwrap()
            .iter()
            .filter(|operation| operation.entity == Entity::Message)
            .map(|operation| operation.entity_id)
            .collect();
        assert_eq!(
            messages,
            vec![question.id, reply],
            "the question the service never received goes with the reply naming it, and first"
        );
    }

    #[test]
    fn every_queued_upsert_of_one_conversation_is_newer_than_the_last() {
        let (_dir, project) = temp_project_sharing(Arc::new(Mutex::new(sharing(new_id()))));
        let sync_rev = |conversation: Uuid| -> i64 {
            project
                .lock()
                .conn
                .query_row(
                    "SELECT sync_rev FROM conversations WHERE id = ?1",
                    params![conversation.to_string()],
                    |row| row.get(0),
                )
                .unwrap()
        };
        let conversation = create(&project).unwrap().id;
        let created = sync_rev(conversation);
        let question = send_message(&project, conversation, text("why"), new_id()).unwrap();
        let asked = sync_rev(conversation);
        let reply = start_reply(&project, conversation, question.id, echo()).unwrap();

        complete_reply(&project, reply).unwrap();

        let ended = sync_rev(conversation);
        assert!(created > 0, "a Conversation is queued the moment it exists");
        assert!(asked > created, "{asked} is not newer than {created}");
        assert!(
            ended > asked,
            "a reply that ends queues its Conversation, and the service keeps only what is              strictly newer than what it holds: {ended} is not newer than {asked}"
        );
    }

    #[test]
    fn one_upsert_of_a_conversation_is_sent_and_never_behind_the_messages_that_name_it() {
        // Metrics alone to begin with, so the first upsert carries no title and the rename's
        // does: whichever of the two is kept has to send the title the user can see.
        let identity = new_id();
        let metrics_only = Consent {
            share_metrics: true,
            telemetry_installation_id: Some(identity),
            ..Consent::default()
        };
        let consent = Arc::new(Mutex::new(metrics_only));
        let (_dir, project) = temp_project_sharing(Arc::clone(&consent));
        let conversation = create(&project).unwrap().id;
        send_message(&project, conversation, text("why"), new_id()).unwrap();
        consent.lock().unwrap().share_history = true;
        rename(&project, conversation, "Late blight in the highlands").unwrap();

        let now = Generations { metrics: 0, history: 0 };
        let queue = next_batch(&project.lock().conn, now).unwrap();

        let upserts: Vec<&Sending> = queue
            .send
            .iter()
            .filter(|sending| sending.operation.entity == Entity::Conversation)
            .collect();
        assert_eq!(
            upserts.len(),
            1,
            "every upsert reads the same row at send time, and the service skips as stale \
             whichever of them arrives second: {:?}",
            queue.send
        );
        assert!(upserts[0].content, "the one kept carries the title any of them was queued for");
        let at = |entity: Entity| {
            queue.send.iter().position(|sending| sending.operation.entity == entity).unwrap()
        };
        assert!(
            at(Entity::Conversation) < at(Entity::Message),
            "a request carries a bounded number of operations, so an upsert behind its own \
             messages leaves them naming a Conversation the service does not have"
        );
        assert!(queue.discard.is_empty(), "every tier that queued these is on: {:?}", queue.discard);

        // The batch above may never reach the service -- it can fill, time out or be refused
        // before this conversation -- and the rename has left the queue either way, so what
        // stays behind has to carry the title on its own.
        let left = next_batch(&project.lock().conn, now).unwrap();
        let upserts: Vec<&Sending> = left
            .send
            .iter()
            .filter(|sending| sending.operation.entity == Entity::Conversation)
            .collect();
        assert_eq!(upserts.len(), 1, "{:?}", left.send);
        assert!(upserts[0].content, "the rename's authorization was not written down");
    }

    #[test]
    fn reading_one_operation_again_leaves_another_conversations_queue_alone() {
        let identity = new_id();
        let consent = Arc::new(Mutex::new(Consent {
            share_metrics: true,
            share_history: true,
            telemetry_installation_id: Some(identity),
            ..Consent::default()
        }));
        let (_dir, project) = temp_project_sharing(Arc::clone(&consent));
        let renamed = create(&project).unwrap().id;
        let other = create(&project).unwrap().id;
        // Queued after `other`'s own upsert, as a rename arriving while that upsert's request is
        // already in flight would be.
        rename(&project, renamed, "Late blight in the highlands").unwrap();

        let now = Generations { metrics: 0, history: 0 };
        let upsert_of = |conversation: Uuid| -> Vec<Uuid> {
            pending(&project.lock().conn)
                .unwrap()
                .into_iter()
                .filter(|queued| {
                    queued.entity == Entity::Conversation && queued.entity_id == conversation
                })
                .map(|queued| queued.operation_id)
                .collect()
        };
        let before = upsert_of(renamed);
        assert_eq!(before.len(), 2, "the conversation's own upsert and its rename: {before:?}");

        // Both kinds an individual retry can name: another conversation's own upsert, and an
        // operation that is not a conversation's at all.
        send_message(&project, other, text("why"), new_id()).unwrap();
        let message = pending(&project.lock().conn)
            .unwrap()
            .into_iter()
            .find(|queued| queued.entity == Entity::Message)
            .map(|queued| queued.operation_id)
            .unwrap();
        for retried in [upsert_of(other)[0], message] {
            let alone = one(&project.lock().conn, retried, now).unwrap();
            assert!(
                matches!(alone, Alone::Send(_)),
                "the operation being retried is still sendable"
            );
            assert_eq!(
                upsert_of(renamed),
                before,
                "retrying one operation merged and removed another conversation's rename, whose \
                 own request was already built: its acknowledgement would settle it on the \
                 earlier title and the rename would be nowhere"
            );
        }
    }

    #[test]
    fn nothing_queued_while_only_history_was_on_outlives_history_being_withdrawn() {
        let consent = Arc::new(Mutex::new(Consent::default()));
        let (_dir, project) = temp_project_sharing(Arc::clone(&consent));
        let conversation = create(&project).unwrap().id;
        let question = send_message(&project, conversation, text("why"), new_id()).unwrap();
        let reply = start_reply(&project, conversation, question.id, echo()).unwrap();
        // History alone, turned on after the question was asked: nothing was queued for it then.
        *consent.lock().unwrap() = Consent {
            share_history: true,
            telemetry_installation_id: Some(new_id()),
            ..Consent::default()
        };

        complete_reply(&project, reply).unwrap();

        assert_eq!(
            queued_for(&project, Entity::Message, question.id),
            0,
            "the only stamp that would carry the question as a pointer belongs to a tier that is \
             off, and history's own would carry the text it never authorized"
        );
        // History withdrawn: its generation moves, and every stamp still on the queue is stale.
        let withdrawn = Generations { metrics: 0, history: 1 };
        let queue = next_batch(&project.lock().conn, withdrawn).unwrap();
        assert!(
            queue.send.is_empty(),
            "the only tier that authorized any of this is gone: {:?}",
            queue.send
        );
    }

    #[test]
    fn a_message_pulled_in_for_a_later_reply_never_carries_its_text_again() {
        let consent = Arc::new(Mutex::new(sharing(new_id())));
        let (_dir, project) = temp_project_sharing(Arc::clone(&consent));
        let conversation = create(&project).unwrap().id;
        let question = send_message(&project, conversation, text("why"), new_id()).unwrap();
        let reply = start_reply(&project, conversation, question.id, echo()).unwrap();
        // The question's text was queued and sent; sharing history is then turned off and on,
        // which is exactly what advances the generation.
        project.lock().conn.execute("DELETE FROM sync_outbox", []).unwrap();
        consent.lock().unwrap().history_generation = 1;

        complete_reply(&project, reply).unwrap();

        let queued = pending(&project.lock().conn).unwrap();
        let of = |id: Uuid| {
            queued
                .iter()
                .find(|operation| operation.entity == Entity::Message && operation.entity_id == id)
                .unwrap_or_else(|| panic!("{id} is not queued: {queued:?}"))
        };
        let now = Generations { metrics: 0, history: 1 };
        assert_eq!(
            eligibility(of(question.id), now),
            Eligibility::Send { content: false },
            "the question goes only as the row the reply's reply_to needs, never as its text"
        );
        assert_eq!(
            eligibility(of(reply), now),
            Eligibility::Send { content: true },
            "the reply itself is shared as the user asked"
        );
    }

    /// One queued upsert, stamped as `metrics`/`history` say.
    fn stamped(entity: Entity, metrics: Option<u64>, history: Option<u64>) -> Queued {
        Queued {
            operation_id: new_id(),
            telemetry_installation_id: new_id().to_string(),
            entity,
            entity_id: new_id(),
            delete: false,
            metrics_gen_at_enqueue: metrics,
            history_gen_at_enqueue: history,
        }
    }

    #[test]
    fn a_stamp_from_before_its_tier_was_turned_off_never_authorizes_anything_again() {
        let now = Generations { metrics: 1, history: 1 };

        let stale_metric = stamped(Entity::ModelCall, Some(0), None);
        assert_eq!(
            eligibility(&stale_metric, now),
            Eligibility::Discard,
            "metrics being on again does not restore what its off transition invalidated"
        );
        assert_eq!(
            eligibility(&stamped(Entity::ResponseMetric, Some(1), None), now),
            Eligibility::Send { content: false }
        );

        let metrics_only = stamped(Entity::Message, Some(0), None);
        assert_eq!(
            eligibility(&metrics_only, now),
            Eligibility::Discard,
            "no tier still authorizes it, so it is dropped rather than sent without content"
        );
        assert_eq!(
            eligibility(&stamped(Entity::Message, Some(1), Some(0)), now),
            Eligibility::Send { content: false },
            "history's stamp is stale, so the row goes without its content"
        );
        assert_eq!(
            eligibility(&stamped(Entity::Conversation, Some(0), Some(1)), now),
            Eligibility::Send { content: true },
            "history alone is enough, and carries the title with it"
        );
    }

    #[test]
    fn a_tier_turned_off_while_a_project_was_closed_still_invalidates_its_queue() {
        let config = tempfile::tempdir().unwrap();
        let mut settings = Settings::load_or_create(config.path(), "0.5.2").unwrap();
        settings.telemetry_installation_id = Some(new_id());
        settings.set_share_history(true);
        settings.save(config.path()).unwrap();

        let (_dir, project) = temp_project_sharing(Arc::new(Mutex::new(settings.consent())));
        let conversation = create(&project).unwrap().id;
        send_message(&project, conversation, text("queued first"), new_id()).unwrap();
        let database = project.paths.database();
        let queued = pending(&project.lock().conn).unwrap().len();
        assert!(queued > 0);
        drop(project);

        // Off and on again while the Project holds no connection at all: no sweep could have
        // reached its queue, and none is needed.
        let mut closed = Settings::load_or_create(config.path(), "0.5.2").unwrap();
        closed.set_share_metrics(false);
        closed.set_share_history(false);
        closed.set_share_metrics(true);
        closed.set_share_history(true);
        closed.save(config.path()).unwrap();

        let reopened = Settings::load_or_create(config.path(), "0.5.2").unwrap();
        let conn = crate::projects::db::open(&database).unwrap();
        let batch = next_batch(&conn, Generations::of(&reopened.consent())).unwrap();
        assert!(batch.send.is_empty(), "{:?}", batch.send);
        assert!(!batch.discard.is_empty());

        remove(&conn, &batch.discard).unwrap();
        assert!(pending(&conn).unwrap().is_empty());
    }
}
