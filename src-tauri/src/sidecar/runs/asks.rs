//! One-off requests to the sidecar: routing decisions, summaries and drafts, and their answers.

use std::collections::{BTreeMap, HashMap};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;
use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::protocol::{ErrorInfo, new_id};
use crate::sidecar::link::{
    CallModel, ChoiceAnswer, CoreFrame, RouteComponentOption, RouteFile, RouteMiniMe, SummaryKind,
};

use super::{Inner, Runs, SIDECAR_STOPPED};

/// The sidecar stops waiting for Jev this much sooner, so a slow answer still arrives in time.
const JEV_MARGIN: Duration = Duration::from_secs(2);

/// Jev's answers to a routing request, by question ID.
pub type RouteAnswers = BTreeMap<String, ChoiceAnswer>;

/// Jev's answers or why there are none, and what was sent (`null` when nothing was).
pub struct Routed {
    pub answers: AppResult<RouteAnswers>,
    pub asked: Value,
}

/// What the sidecar sends about a draft: some text, or its end.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DraftEvent {
    Delta { text: String },
    Done,
    Error { error: ErrorInfo },
}

/// Requests waiting for the sidecar's answer, by ID.
pub(super) type Pending<T> = HashMap<Uuid, mpsc::Sender<Result<T, ErrorInfo>>>;

/// What a request to the sidecar fails with when no answer comes.
struct NoAnswer {
    when_not_ready: &'static str,
    /// Code and message.
    when_timed_out: (&'static str, &'static str),
    when_stopped: &'static str,
}

impl Runs {
    /// Fails with the sidecar's error, `jev_timeout` or `sidecar_stopped`.
    pub fn route(
        &self,
        state: Value,
        mini_mes: Vec<RouteMiniMe>,
        files: Vec<RouteFile>,
        components: Vec<RouteComponentOption>,
        ask: Vec<String>,
        timeout: Duration,
    ) -> Routed {
        let route_id = new_id();
        let jev_timeout_ms = timeout.saturating_sub(JEV_MARGIN).as_millis() as u64;
        let frame = CoreFrame::RouteStart {
            route_id,
            state,
            mini_mes,
            files,
            components,
            ask,
            jev_timeout_ms,
        };
        let no_answer = NoAnswer {
            when_not_ready: "Mini-Me's runtime is not ready.",
            when_timed_out: ("jev_timeout", "Typesafe did not answer in time."),
            when_stopped: "Mini-Me's runtime stopped before choosing a Mini-Me.",
        };
        match self.request(
            |inner| &mut inner.routes,
            route_id,
            frame,
            timeout,
            no_answer,
        ) {
            Ok((answers, asked)) => Routed {
                answers: answers.map_err(|error| AppError::new(&error.code, error.message)),
                asked,
            },
            Err(err) => Routed {
                answers: Err(err),
                asked: Value::Null,
            },
        }
    }

    /// Fails with the sidecar's error, `summary_timeout` or `sidecar_stopped`.
    pub fn summarize(
        &self,
        model: CallModel,
        material: String,
        kind: SummaryKind,
        timeout: Duration,
    ) -> AppResult<String> {
        let summary_id = new_id();
        self.lock()
            .key_providers
            .insert(summary_id, model.provider.clone());
        let frame = CoreFrame::SummaryStart {
            summary_id,
            model,
            material,
            kind,
        };
        let no_answer = NoAnswer {
            when_not_ready: "Mini-Me's runtime is not ready.",
            when_timed_out: (
                "summary_timeout",
                "The AI model did not answer in time. Try again.",
            ),
            when_stopped: "Mini-Me's runtime stopped before the AI model answered.",
        };
        let summary = self.request(
            |inner| &mut inner.summaries,
            summary_id,
            frame,
            timeout,
            no_answer,
        );
        self.lock().key_providers.remove(&summary_id);
        summary
    }

    /// Ends when done, on `cancel_draft` or after `idle` without text; returns text and any error.
    pub fn draft(
        &self,
        draft_id: Uuid,
        model: CallModel,
        title: String,
        material: String,
        idle: Duration,
        mut on_event: impl FnMut(&DraftEvent),
    ) -> (String, Option<AppError>) {
        let (tx, rx) = mpsc::channel();
        let sink = {
            let mut inner = self.lock();
            if inner.stopped_drafts.remove(&draft_id) {
                return (String::new(), None);
            }
            let Some(sink) = inner.sink.clone() else {
                let error = AppError::new(SIDECAR_STOPPED, "Mini-Me's runtime is not ready.");
                return (String::new(), Some(error));
            };
            inner.drafts.insert(draft_id, tx);
            inner.key_providers.insert(draft_id, model.provider.clone());
            sink
        };
        let mut text = String::new();
        let mut ending = None;
        if sink.send(&CoreFrame::DraftStart {
            draft_id,
            model,
            title,
            material,
        }) {
            loop {
                match rx.recv_timeout(idle) {
                    Ok(event) => {
                        on_event(&event);
                        match event {
                            DraftEvent::Delta { text: piece } => text.push_str(&piece),
                            DraftEvent::Done => break,
                            DraftEvent::Error { error } => {
                                ending = Some(AppError::new(&error.code, error.message));
                                break;
                            }
                        }
                    }
                    Err(RecvTimeoutError::Timeout) => {
                        sink.send(&CoreFrame::DraftCancel { draft_id });
                        ending = Some(AppError::new(
                            "draft_timeout",
                            "The AI model stopped sending the draft. Try again.",
                        ));
                        break;
                    }
                    Err(RecvTimeoutError::Disconnected) => {
                        ending = Some(AppError::new(
                            SIDECAR_STOPPED,
                            "Mini-Me's runtime stopped while writing the draft.",
                        ));
                        break;
                    }
                }
            }
        } else {
            ending = Some(AppError::new(
                SIDECAR_STOPPED,
                "Mini-Me's runtime could not be reached.",
            ));
        }
        let mut inner = self.lock();
        inner.drafts.remove(&draft_id);
        inner.key_providers.remove(&draft_id);
        drop(inner);
        (text, ending)
    }

    /// It then ends as `Done`; a draft not yet sent to the sidecar ends empty when it would start.
    pub fn cancel_draft(&self, draft_id: Uuid) {
        let sink = {
            let mut inner = self.lock();
            if !inner.drafts.contains_key(&draft_id) {
                inner.stopped_drafts.insert(draft_id);
                return;
            }
            inner.sink.clone()
        };
        if let Some(sink) = sink {
            sink.send(&CoreFrame::DraftCancel { draft_id });
        }
    }

    pub(super) fn draft_event(&self, draft_id: Uuid, event: DraftEvent) {
        let tx = self.lock().drafts.get(&draft_id).cloned();
        match tx {
            Some(tx) => {
                let _ = tx.send(event);
            }
            None => self.log.line(&format!(
                "ignoring a frame for draft {draft_id}, which is not open"
            )),
        }
    }

    /// Lists `id` in `pending` until it ends; `answered` passes the answer on.
    fn request<T>(
        &self,
        pending: fn(&mut Inner) -> &mut Pending<T>,
        id: Uuid,
        frame: CoreFrame,
        timeout: Duration,
        no_answer: NoAnswer,
    ) -> AppResult<T> {
        let (tx, rx) = mpsc::channel();
        let sink = {
            let mut inner = self.lock();
            let Some(sink) = inner.sink.clone() else {
                return Err(AppError::new(SIDECAR_STOPPED, no_answer.when_not_ready));
            };
            pending(&mut inner).insert(id, tx);
            sink
        };
        let outcome = if sink.send(&frame) {
            rx.recv_timeout(timeout)
        } else {
            Err(RecvTimeoutError::Disconnected)
        };
        pending(&mut self.lock()).remove(&id);
        match outcome {
            Ok(Ok(answer)) => Ok(answer),
            Ok(Err(error)) => Err(AppError::new(&error.code, error.message)),
            Err(RecvTimeoutError::Timeout) => Err(AppError::new(
                no_answer.when_timed_out.0,
                no_answer.when_timed_out.1,
            )),
            Err(RecvTimeoutError::Disconnected) => {
                Err(AppError::new(SIDECAR_STOPPED, no_answer.when_stopped))
            }
        }
    }

    /// `what` names the request in the log.
    pub(super) fn answered<T>(
        &self,
        pending: fn(&mut Inner) -> &mut Pending<T>,
        what: &str,
        id: Uuid,
        outcome: Result<T, ErrorInfo>,
    ) {
        match pending(&mut self.lock()).remove(&id) {
            Some(tx) => {
                let _ = tx.send(outcome);
            }
            None => self.log.line(&format!(
                "ignoring the end of {what} {id}, which is not open"
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support::{quick, start_draft, start_route, start_summary, wait_for};
    use super::super::*;
    use super::*;
    use crate::sidecar::link::SidecarFrame;

    #[test]
    fn routing_and_summary_requests_time_out_or_end_with_the_sidecar() {
        let f = quick();
        let (_, handle) = start_route(&f, Duration::from_millis(50));
        assert_eq!(
            handle.join().unwrap().answers.unwrap_err().code,
            "jev_timeout"
        );
        let (_, handle) = start_summary(&f, Duration::from_millis(50));
        assert_eq!(handle.join().unwrap().unwrap_err().code, "summary_timeout");

        let g = quick();
        let (_, route) = start_route(&g, CANCEL_TIMEOUT);
        let (_, summary) = start_summary(&g, CANCEL_TIMEOUT);
        g.runs.disconnect();
        assert_eq!(
            route.join().unwrap().answers.unwrap_err().code,
            SIDECAR_STOPPED
        );
        assert_eq!(summary.join().unwrap().unwrap_err().code, SIDECAR_STOPPED);
    }

    #[test]
    fn a_failed_or_silent_draft_keeps_its_text_and_says_why() {
        let f = quick();
        let (draft_id, handle) = start_draft(&f, CANCEL_TIMEOUT);
        f.runs.handle(SidecarFrame::DraftDelta {
            draft_id,
            text: "Partial".into(),
        });
        let error = ErrorInfo {
            code: "provider_refused".into(),
            message: "Refused.".into(),
        };
        f.runs.handle(SidecarFrame::DraftError { draft_id, error });
        let ((text, ending), _) = handle.join().unwrap();
        assert_eq!(
            (text.as_str(), ending.unwrap().code.as_str()),
            ("Partial", "provider_refused")
        );

        let g = quick();
        let (_, handle) = start_draft(&g, Duration::from_millis(50));
        let ((_, ending), _) = handle.join().unwrap();
        assert_eq!(ending.unwrap().code, "draft_timeout");

        let h = quick();
        let (draft_id, handle) = start_draft(&h, CANCEL_TIMEOUT);
        h.runs.handle(SidecarFrame::DraftDelta {
            draft_id,
            text: "# Summary\n".into(),
        });
        h.runs.handle(SidecarFrame::DraftDelta {
            draft_id,
            text: "Yield fell.".into(),
        });
        h.runs.cancel_draft(draft_id);
        wait_for(&h, |frame| match frame {
            CoreFrame::DraftCancel { draft_id: id } if id == draft_id => Some(()),
            _ => None,
        });
        h.runs.handle(SidecarFrame::DraftDone { draft_id });
        let ((text, ending), events) = handle.join().unwrap();
        assert_eq!(text, "# Summary\nYield fell.");
        assert!(ending.is_none());
        assert_eq!(events.len(), 3);
        assert_eq!(events[2], DraftEvent::Done);
    }
}
