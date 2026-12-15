use std::sync::Arc;

use crate::conversations::replies::NewLogicEntry;
use crate::conversations::{self, usage};
use crate::sidecar::link::SidecarFrame;

use super::asks::DraftEvent;
use super::{CallKind, Paused, Runs};

impl Runs {
    /// Updates to a reply that has already ended are rejected by `conversations` and dropped.
    pub fn handle(self: &Arc<Self>, frame: SidecarFrame) {
        match frame {
            SidecarFrame::RunDelta { run_id, text } => {
                if let Some((project, _, message_id)) = self.active(run_id) {
                    let _ = conversations::replies::append_delta(&project, message_id, &text);
                }
            }
            SidecarFrame::RunProgress {
                run_id,
                label,
                fraction,
            } => {
                if let Some((project, _, message_id)) = self.active(run_id) {
                    let _ = conversations::replies::append_progress(
                        &project, message_id, &label, fraction,
                    );
                }
            }
            SidecarFrame::RunDebug { run_id, entry } => {
                if let Some((project, conversation_id, message_id)) = self.active(run_id) {
                    let state = project.lock();
                    let _ = state.append_debug_record(conversation_id, message_id, "reply", &entry);
                }
            }
            SidecarFrame::RunLogic {
                run_id,
                call_id,
                kind,
                text,
                correction,
                component_ids,
            } => {
                let entry = NewLogicEntry {
                    kind,
                    text,
                    correction,
                    component_ids,
                };
                self.run_logic(run_id, call_id, entry);
            }
            SidecarFrame::StepStarted {
                run_id,
                step_id,
                call_id,
                name,
            } => {
                self.step_started(run_id, step_id, call_id, name);
            }
            SidecarFrame::ModelCallStarted {
                run_id,
                id,
                call_id,
                provider,
                model,
            } => {
                self.model_call_started(run_id, id, call_id, provider, model);
            }
            SidecarFrame::ModelCallFinished {
                run_id,
                id,
                status,
                error_code,
                tokens_in,
                tokens_out,
                duration_ms,
                ttft_ms,
            } => {
                if let Some((project, _, _)) = self.active(run_id) {
                    let state = project.lock();
                    let _ = usage::call_finished(
                        &state.conn,
                        &usage::Finished {
                            id,
                            status,
                            error_code,
                            tokens_in,
                            tokens_out,
                            duration_ms,
                            ttft_ms,
                        },
                    );
                }
            }
            SidecarFrame::RunSummary { run_id, call_id } => {
                if let Some(run) = self.lock().runs.get_mut(&run_id) {
                    run.calls
                        .insert(call_id, (String::new(), CallKind::Decision));
                }
            }
            SidecarFrame::StepCompleted {
                run_id,
                step_id,
                output,
            } => {
                self.step_completed(run_id, step_id, output);
            }
            SidecarFrame::RunPaused {
                run_id,
                step_id,
                output,
                state,
                prompt,
            } => {
                self.paused(
                    run_id,
                    step_id,
                    Paused {
                        output,
                        state,
                        prompt,
                    },
                );
            }
            SidecarFrame::RunDone { run_id } => {
                if let Some(run) = self.finish(run_id) {
                    let hand_off = run.hand_off.clone().or_else(|| self.hand_off_for(&run));
                    let completed =
                        conversations::replies::complete_reply(&run.project, run.message_id);
                    if let (Ok(reply), Some(hand_off)) = (completed, hand_off) {
                        self.hand_off(&run, reply, hand_off);
                    }
                }
            }
            SidecarFrame::RunError { run_id, error } => {
                if let Some(run) = self.finish(run_id) {
                    let _ = conversations::replies::fail_reply(
                        &run.project,
                        run.message_id,
                        &error.code,
                        &error.message,
                    );
                }
            }
            SidecarFrame::RunCancelled { run_id } => {
                if let Some(run) = self.finish(run_id) {
                    let _ = conversations::replies::cancel_reply(&run.project, run.message_id);
                }
            }
            SidecarFrame::RouteDone {
                route_id,
                answers,
                asked,
            } => {
                let routed = Ok((Ok(answers), asked));
                self.answered(|inner| &mut inner.routes, "route", route_id, routed);
            }
            SidecarFrame::RouteError {
                route_id,
                error,
                asked,
            } => {
                let routed = Ok((Err(error), asked));
                self.answered(|inner| &mut inner.routes, "route", route_id, routed);
            }
            SidecarFrame::SummaryDone { summary_id, text } => {
                self.answered(
                    |inner| &mut inner.summaries,
                    "summary",
                    summary_id,
                    Ok(text),
                );
            }
            SidecarFrame::SummaryError { summary_id, error } => {
                self.answered(
                    |inner| &mut inner.summaries,
                    "summary",
                    summary_id,
                    Err(error),
                );
            }
            SidecarFrame::DraftDelta { draft_id, text } => {
                self.draft_event(draft_id, DraftEvent::Delta { text });
            }
            SidecarFrame::DraftDone { draft_id } => self.draft_event(draft_id, DraftEvent::Done),
            SidecarFrame::DraftError { draft_id, error } => {
                self.draft_event(draft_id, DraftEvent::Error { error });
            }
            SidecarFrame::CoreRequest {
                request_id,
                call_id,
                method,
                params,
            } => {
                // Asset reads touch the disk; another thread keeps the link's reader free.
                let this = Arc::clone(self);
                std::thread::spawn(move || {
                    let response = this.respond(request_id, call_id, &method, params);
                    if let Some(sink) = this.lock().sink.clone() {
                        sink.send(&response);
                    }
                });
            }
            _ => {}
        }
    }
}
