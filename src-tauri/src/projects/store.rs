//! An open Project: its database, the event log, and delivery to subscribers.
//!
//! One lock per Project covers seq assignment, the transaction and queuing, so events are queued
//! only once committed, in `seq` order; each subscription's thread delivers outside the lock.

mod debug_records;
mod projection;
pub mod reads;
#[cfg(test)]
pub mod test_support;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use rusqlite::{Connection, OptionalExtension, Transaction, params};
use uuid::Uuid;

use self::projection::apply_projection;
use crate::accounts::settings::Consent;
use crate::error::{AppError, AppResult};
use crate::projects::paths::ProjectPaths;
use crate::protocol::{
    ENVELOPE_VERSION, Event, EventKind, OpenedConversation, Origin, new_id, now_ms,
};
use crate::sync::locked;

/// About one screen refresh, so a fast reply updates the UI at most once per frame.
pub const BATCH_WINDOW: Duration = Duration::from_millis(16);

/// Receives batches of consecutive events; returns `false` when the subscriber is gone.
pub trait EventSink: Send {
    fn send(&self, events: &[Event]) -> bool;
}

/// Dropping it ends the subscription and its delivery thread.
struct Subscription {
    id: Uuid,
    queue: Sender<Event>,
    active: Arc<AtomicBool>,
}

impl Drop for Subscription {
    fn drop(&mut self) {
        self.active.store(false, Ordering::Release);
    }
}

/// Sends each event with those within `BATCH_WINDOW` after it, until unsubscribed or a send fails.
fn deliver(queue: Receiver<Event>, active: Arc<AtomicBool>, sink: Box<dyn EventSink>) {
    while let Ok(first) = queue.recv() {
        let mut batch = vec![first];
        let deadline = Instant::now() + BATCH_WINDOW;
        while let Some(wait) = deadline.checked_duration_since(Instant::now()) {
            match queue.recv_timeout(wait) {
                Ok(event) => batch.push(event),
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
        if !active.load(Ordering::Acquire) || !sink.send(&batch) {
            return;
        }
    }
}

pub struct Project {
    pub id: Uuid,
    pub paths: ProjectPaths,
    inner: Mutex<ProjectState>,
}

pub struct ProjectState {
    pub conn: Connection,
    project_id: Uuid,
    origin: Origin,
    consent: Arc<Mutex<Consent>>,
    subscribers: HashMap<Uuid, Vec<Subscription>>,
}

impl Project {
    pub fn new(
        id: Uuid,
        paths: ProjectPaths,
        conn: Connection,
        origin: Origin,
        consent: Arc<Mutex<Consent>>,
    ) -> Self {
        Self {
            id,
            paths,
            inner: Mutex::new(ProjectState {
                conn,
                project_id: id,
                origin,
                consent,
                subscribers: HashMap::new(),
            }),
        }
    }

    /// Stored in the database only; no folder is renamed. Returns the trimmed name.
    pub fn rename(&self, name: &str) -> AppResult<String> {
        let name = crate::projects::validate_name(name)?;
        self.lock()
            .conn
            .execute("UPDATE project SET name = ?1", rusqlite::params![name])?;
        Ok(name)
    }

    pub fn lock(&self) -> MutexGuard<'_, ProjectState> {
        locked(&self.inner)
    }

    /// The stored Conversation and a subscription from there, read under the lock: none is missed.
    pub fn open(
        &self,
        conversation_id: Uuid,
        sink: Box<dyn EventSink>,
    ) -> AppResult<OpenedConversation> {
        let mut state = self.lock();
        state.require_conversation(conversation_id)?;
        let messages = state.message_views(conversation_id)?;
        let last_seq = state.last_seq(conversation_id)?;
        let subscription_id = state.add_subscription(conversation_id, Vec::new(), sink)?;
        Ok(OpenedConversation {
            subscription_id,
            last_seq,
            messages,
        })
    }

    /// An unknown ID is ignored.
    pub fn unsubscribe(&self, subscription_id: Uuid) {
        for subscriptions in self.lock().subscribers.values_mut() {
            subscriptions.retain(|s| s.id != subscription_id);
        }
    }

    /// Ends every subscription to the Project's Conversations.
    pub fn unsubscribe_all(&self) {
        self.lock().subscribers.clear();
    }
}

impl ProjectState {
    pub fn consent(&self) -> Consent {
        *locked(&self.consent)
    }

    pub fn require_conversation(&self, conversation_id: Uuid) -> AppResult<()> {
        let exists: Option<i64> = self
            .conn
            .query_row(
                "SELECT 1 FROM conversations WHERE id = ?1",
                params![conversation_id.to_string()],
                |row| row.get(0),
            )
            .optional()?;
        exists
            .map(|_| ())
            .ok_or_else(|| AppError::not_found("Conversation not found"))
    }

    /// Queues `stored`, then starts the delivery thread; returns the subscription's ID.
    fn add_subscription(
        &mut self,
        conversation_id: Uuid,
        stored: Vec<Event>,
        sink: Box<dyn EventSink>,
    ) -> AppResult<Uuid> {
        let (queue, receiver) = mpsc::channel();
        for event in stored {
            // The receiver is still held here, so queuing cannot fail.
            let _ = queue.send(event);
        }
        let active = Arc::new(AtomicBool::new(true));
        let running = Arc::clone(&active);
        thread::Builder::new()
            .name("conversation-events".into())
            .spawn(move || deliver(receiver, running, sink))
            .map_err(|e| {
                AppError::new("subscribe_failed", format!("Cannot deliver events: {e}"))
            })?;
        let id = new_id();
        self.subscribers
            .entry(conversation_id)
            .or_default()
            .push(Subscription { id, queue, active });
        Ok(id)
    }

    fn last_seq(&self, conversation_id: Uuid) -> AppResult<i64> {
        Ok(self.conn.query_row(
            "SELECT last_seq FROM conversations WHERE id = ?1",
            params![conversation_id.to_string()],
            |row| row.get(0),
        )?)
    }

    /// Stores the event and its projection in one transaction, and only then queues it.
    pub fn persist(&mut self, conversation_id: Uuid, kind: EventKind) -> AppResult<Event> {
        let mut events = self.persist_all(conversation_id, vec![kind], |_| Ok(()))?;
        Ok(events.remove(0))
    }

    /// Stores `kinds`, their projections and `also`'s writes in one transaction, then queues them.
    pub fn persist_all(
        &mut self,
        conversation_id: Uuid,
        kinds: Vec<EventKind>,
        also: impl FnOnce(&Transaction<'_>) -> AppResult<()>,
    ) -> AppResult<Vec<Event>> {
        let last_seq: i64 = self
            .conn
            .query_row(
                "SELECT last_seq FROM conversations WHERE id = ?1",
                params![conversation_id.to_string()],
                |row| row.get(0),
            )
            .optional()?
            .ok_or_else(|| AppError::not_found("Conversation not found"))?;

        let tx = self.conn.transaction()?;
        let mut events = Vec::with_capacity(kinds.len());
        for (i, kind) in kinds.into_iter().enumerate() {
            let event = Event {
                id: new_id(),
                v: ENVELOPE_VERSION,
                project_id: self.project_id,
                conversation_id,
                seq: last_seq + 1 + i as i64,
                ts: now_ms(),
                origin: self.origin,
                kind,
            };
            let body = serde_json::to_string(&event)?;
            let type_name = serde_json::to_value(&event)?["type"]
                .as_str()
                .unwrap_or_default()
                .to_string();
            tx.execute(
                "INSERT INTO events (conversation_id, seq, id, type, ts, body) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    conversation_id.to_string(),
                    event.seq,
                    event.id.to_string(),
                    type_name,
                    event.ts,
                    body
                ],
            )?;
            apply_projection(&tx, &event)?;
            events.push(event);
        }
        also(&tx)?;
        if let Some(last) = events.last() {
            tx.execute(
                "UPDATE conversations SET last_seq = ?2, last_activity_at = ?3 WHERE id = ?1",
                params![conversation_id.to_string(), last.seq, last.ts],
            )?;
        }
        tx.commit()?;

        // Never waits on a subscriber; a queue whose thread has ended is dropped.
        if let Some(subscriptions) = self.subscribers.get_mut(&conversation_id) {
            subscriptions.retain(|s| events.iter().all(|e| s.queue.send(e.clone()).is_ok()));
        }
        Ok(events)
    }
}

pub(crate) fn unreadable(what: &str) -> AppError {
    AppError::storage(format!("stored {what} is not readable"))
}

pub(crate) fn parse_id(value: &str, what: &str) -> AppResult<Uuid> {
    Uuid::parse_str(value).map_err(|_| unreadable(what))
}

#[cfg(test)]
mod tests {
    use super::test_support::Collector;
    use super::*;
    use crate::conversations;
    use crate::projects::test_support::temp_project;

    fn cancel(id: Uuid) -> EventKind {
        EventKind::MessageCancelled { message_id: id }
    }

    #[test]
    fn sequences_are_contiguous_and_per_conversation() {
        let (_dir, project) = temp_project();
        let a = conversations::create(&project).unwrap().id;
        let b = conversations::create(&project).unwrap().id;
        let mut state = project.lock();
        let seqs_a: Vec<i64> = (0..5)
            .map(|_| state.persist(a, cancel(new_id())).unwrap().seq)
            .collect();
        let seqs_b: Vec<i64> = (0..2)
            .map(|_| state.persist(b, cancel(new_id())).unwrap().seq)
            .collect();
        assert_eq!(seqs_a, vec![1, 2, 3, 4, 5]);
        assert_eq!(seqs_b, vec![1, 2]);
    }

    #[test]
    fn failed_insert_is_not_delivered() {
        let (_dir, project) = temp_project();
        let conversation = conversations::create(&project).unwrap().id;
        let collector = Collector::default();
        project
            .open(conversation, Box::new(collector.clone()))
            .unwrap();

        let mut state = project.lock();
        state.conn.execute_batch("DROP TABLE events").unwrap();
        assert!(state.persist(conversation, cancel(new_id())).is_err());
        thread::sleep(BATCH_WINDOW * 4);
        assert!(collector.events().is_empty());
    }

    #[test]
    fn opening_streams_only_new_events() {
        let (_dir, project) = temp_project();
        let conversation = conversations::create(&project).unwrap().id;
        {
            let mut state = project.lock();
            for _ in 0..5 {
                state.persist(conversation, cancel(new_id())).unwrap();
            }
        }

        let collector = Collector::default();
        let opened = project
            .open(conversation, Box::new(collector.clone()))
            .unwrap();
        assert_eq!(opened.last_seq, 5);
        project
            .lock()
            .persist(conversation, cancel(new_id()))
            .unwrap();
        let seqs: Vec<i64> = collector.settled(1).iter().map(|e| e.seq).collect();
        assert_eq!(seqs, vec![6]);
    }

    /// Takes the Project lock on delivery, so it deadlocks if delivery runs under that lock.
    struct Locking(Arc<Project>, Collector);

    impl EventSink for Locking {
        fn send(&self, events: &[Event]) -> bool {
            drop(self.0.lock());
            self.1.send(events)
        }
    }

    #[test]
    fn delivery_does_not_hold_the_project_lock() {
        let (_dir, project) = temp_project();
        let project = Arc::new(project);
        let conversation = conversations::create(&project).unwrap().id;
        let collector = Collector::default();
        let sink = Locking(Arc::clone(&project), collector.clone());
        project.open(conversation, Box::new(sink)).unwrap();
        project
            .lock()
            .persist(conversation, cancel(new_id()))
            .unwrap();
        assert_eq!(collector.settled(1).len(), 1);
    }

    #[test]
    fn opening_matches_the_replay_fixture() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("../../fixtures/replay.json")).unwrap();
        let (_dir, project) = temp_project();
        let conversation = conversations::create(&project).unwrap().id;
        {
            let mut state = project.lock();
            for event in fixture["events"].as_array().unwrap() {
                let event: Event = serde_json::from_value(event.clone()).unwrap();
                state.persist(conversation, event.kind).unwrap();
            }
        }
        let opened = project
            .open(conversation, Box::new(Collector::default()))
            .unwrap();
        let mut opened = serde_json::to_value(&opened).unwrap();
        assert_eq!(opened["last_seq"], fixture["opened"]["lastSeq"]);
        // Persisting stamps the current time, so `created_at` is only checked for presence.
        let mut expected = fixture["opened"]["messages"].clone();
        for list in [&mut opened["messages"], &mut expected] {
            for message in list.as_array_mut().unwrap() {
                let created_at = message.as_object_mut().unwrap().remove("created_at");
                assert!(created_at.is_some_and(|t| t.is_i64()));
            }
        }
        assert_eq!(opened["messages"], expected);
    }
}
