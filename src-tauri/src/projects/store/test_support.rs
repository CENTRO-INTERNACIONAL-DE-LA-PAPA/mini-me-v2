use std::sync::{Arc, Mutex};

use super::*;

/// Collects delivered batches for assertions.
#[derive(Clone, Default)]
pub struct Collector(pub Arc<Mutex<Vec<Vec<Event>>>>);

impl Collector {
    /// Every event delivered so far, across batches.
    pub fn events(&self) -> Vec<Event> {
        self.0.lock().unwrap().concat()
    }

    /// Waits for `count` events and a few quiet batch windows; panics after two seconds.
    pub fn settled(&self, count: usize) -> Vec<Event> {
        let start = std::time::Instant::now();
        while self.events().len() < count {
            assert!(
                start.elapsed() < Duration::from_secs(2),
                "fewer than {count} events"
            );
            thread::sleep(Duration::from_millis(5));
        }
        thread::sleep(BATCH_WINDOW * 4);
        self.events()
    }
}

impl EventSink for Collector {
    fn send(&self, events: &[Event]) -> bool {
        self.0.lock().unwrap().push(events.to_vec());
        true
    }
}

pub fn stored_events(project: &Project, conversation_id: Uuid) -> Vec<Event> {
    let state = project.lock();
    let mut stmt = state
        .conn
        .prepare("SELECT body FROM events WHERE conversation_id = ?1 ORDER BY seq")
        .unwrap();
    stmt.query_map(params![conversation_id.to_string()], |row| {
        row.get::<_, String>(0)
    })
    .unwrap()
    .map(|body| serde_json::from_str(&body.unwrap()).unwrap())
    .collect()
}
