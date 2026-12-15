//! The `code.run` request: a code Trait asking the core to run its model's Python.

use std::sync::mpsc::{self, RecvTimeoutError};

use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::accounts::settings::CodeApproval;
use crate::code_runs::on_device::POLL;
use crate::code_runs::{self, Dropped, InputFile, Job, Outcome, TIME_LIMIT};
use crate::conversations;
use crate::conversations::components::NewComponent;
use crate::error::{AppError, AppResult};
use crate::library::{CODE_ADAPTER, Library};
use crate::projects::assets;
use crate::projects::store::Project;
use crate::projects::versions;
use crate::protocol::AssetRef;
use crate::sync::locked;

use super::Runs;
use super::requests::{Place, reply_ended};

const MAX_SHOWN_CHARS: usize = 20_000;

#[derive(Deserialize)]
pub(super) struct CodeRunParams {
    code: String,
    #[serde(default)]
    inputs: Vec<Uuid>,
}

impl Runs {
    pub(super) fn run_code(
        &self,
        call_id: Uuid,
        place: &Place,
        adapter: &str,
        p: CodeRunParams,
    ) -> AppResult<Value> {
        if adapter != CODE_ADAPTER {
            return Err(AppError::new(
                "unknown_method",
                "The core has no request method called 'code.run'.",
            ));
        }
        let inputs = read_inputs(place, &self.library.current(), &p.inputs)?;
        let stop = || self.lock().run_of_call(call_id).is_none();
        if !self.approve(place, &p.code, *locked(&self.code_approval), &stop)? {
            return Ok(json!({ "declined": true }));
        }
        let _ = conversations::replies::append_progress(
            &place.project,
            place.reply,
            "Running code",
            None,
        );
        let job = Job {
            code: p.code,
            inputs,
            time_limit: TIME_LIMIT,
        };
        let outcome = code_runs::run(self.code_runner.as_ref(), &place.project.paths, job, &stop)?;
        let saved = save_outputs(place, &outcome)?;
        show_output(place, &outcome, &saved).map_err(reply_ended)?;
        Ok(json!({
            "printed": outcome.printed,
            "error": outcome.error,
            "saved": saved,
            "dropped": outcome.dropped,
        }))
    }

    fn approve(
        &self,
        place: &Place,
        code: &str,
        approval: CodeApproval,
        stop: code_runs::Stop,
    ) -> AppResult<bool> {
        let shown = code_run_component(code, approval);
        let step_id = Some(place.step_id.as_str());
        let component_id = conversations::components::add_core_component(
            &place.project,
            place.reply,
            step_id,
            shown,
        )
        .map_err(reply_ended)?;
        match approval {
            CodeApproval::Automatic => Ok(true),
            CodeApproval::Ask => {
                let waiting = "Waiting for you to approve the code";
                let _ = conversations::replies::append_progress(
                    &place.project,
                    place.reply,
                    waiting,
                    None,
                );
                self.wait_for_answer(component_id, stop)
            }
        }
    }

    fn wait_for_answer(&self, component_id: Uuid, stop: code_runs::Stop) -> AppResult<bool> {
        let (sender, answers) = mpsc::channel();
        locked(&self.code_answers).insert(component_id, sender);
        let answer = loop {
            match answers.recv_timeout(POLL) {
                Ok(approved) => break Ok(approved),
                Err(RecvTimeoutError::Timeout) if !stop() => continue,
                Err(_) => {
                    break Err(AppError::new(
                        "call_not_active",
                        "This Trait call has ended.",
                    ));
                }
            }
        };
        locked(&self.code_answers).remove(&component_id);
        answer
    }

    pub fn answer_code_run(
        &self,
        project: &Project,
        message_id: Uuid,
        component_id: Uuid,
        approved: bool,
    ) -> AppResult<()> {
        let waiting = locked(&self.code_answers)
            .remove(&component_id)
            .ok_or_else(|| {
                AppError::new(
                    "not_waiting",
                    "This code is no longer waiting for an answer.",
                )
            })?;
        let recorded =
            conversations::pauses::answer_code_run(project, message_id, component_id, approved);
        let _ = waiting.send(approved && recorded.is_ok());
        recorded
    }
}

fn code_run_component(code: &str, approval: CodeApproval) -> NewComponent {
    NewComponent {
        kind: "code-run".into(),
        version: 1,
        text: format!("Code to run:\n{code}"),
        preview: json!({ "code": code, "approval": approval }),
        source_asset_id: None,
    }
}

fn read_inputs(place: &Place, library: &Library, ids: &[Uuid]) -> AppResult<Vec<InputFile>> {
    let available = available_inputs(place, library)?;
    ids.iter()
        .map(|id| {
            let asset = available.iter().find(|a| a.id == *id).ok_or_else(|| {
                AppError::new(
                    "input_not_available",
                    format!("The file {id} is not a file of this Conversation."),
                )
            })?;
            let path = assets::file_path(&place.project, asset.id)?;
            versions::record_read(&place.project, place.reply, asset.id)?;
            let bytes = std::fs::read(path)?;
            Ok(InputFile {
                name: asset.name.clone(),
                bytes,
            })
        })
        .collect()
}

fn available_inputs(place: &Place, library: &Library) -> AppResult<Vec<AssetRef>> {
    let found = place.conversation_results(&place.project.lock(), library)?;
    Ok(found
        .assets
        .into_iter()
        .map(|listed| listed.asset)
        .collect())
}

fn save_outputs(place: &Place, outcome: &Outcome) -> AppResult<Vec<AssetRef>> {
    outcome
        .saved
        .iter()
        .map(|file| {
            let bytes = std::fs::read(&file.path)?;
            let generated = (file.name.as_str(), "", bytes.as_slice());
            conversations::components::attach_generated(
                &place.project,
                place.reply,
                &place.author,
                generated,
                false,
            )
            .map_err(reply_ended)
        })
        .collect()
}

fn show_output(place: &Place, outcome: &Outcome, saved: &[AssetRef]) -> AppResult<()> {
    let (printed, full) = match cut(&outcome.printed, MAX_SHOWN_CHARS) {
        Some(shown) => {
            let file = ("output.txt", "text/plain", outcome.printed.as_bytes());
            let asset = conversations::components::attach_generated(
                &place.project,
                place.reply,
                &place.author,
                file,
                true,
            )?;
            (shown, Some(asset.id))
        }
        None => (outcome.printed.clone(), None),
    };
    let saved_files: Vec<Value> = saved
        .iter()
        .map(|a| json!({ "asset_id": a.id, "name": a.name }))
        .collect();
    let card = NewComponent {
        kind: "code-output".into(),
        version: 1,
        text: summary(outcome, saved, &outcome.dropped),
        preview: json!({
            "printed": printed,
            "error": outcome.error,
            "saved": saved_files,
            "dropped": outcome.dropped,
        }),
        source_asset_id: full,
    };
    conversations::components::add_core_component(
        &place.project,
        place.reply,
        Some(&place.step_id),
        card,
    )?;
    Ok(())
}

fn summary(outcome: &Outcome, saved: &[AssetRef], dropped: &[Dropped]) -> String {
    let result = match &outcome.error {
        Some(error) => format!("The code failed with {}: {}", error.kind, error.message),
        None => "The code ran.".to_string(),
    };
    let names: Vec<&str> = saved.iter().map(|a| a.name.as_str()).collect();
    let mut text = result;
    if !names.is_empty() {
        text.push_str(&format!(" Saved: {}.", names.join(", ")));
    }
    if !dropped.is_empty() {
        text.push_str(&format!(" Not saved: {} files.", dropped.len()));
    }
    text
}

fn cut(text: &str, max_chars: usize) -> Option<String> {
    let count = text.chars().count();
    if count <= max_chars {
        return None;
    }
    let half = max_chars / 2;
    let start: String = text.chars().take(half).collect();
    let end: String = text.chars().skip(count - half).collect();
    Some(format!(
        "{start}\n… {} characters left out …\n{end}",
        count - 2 * half
    ))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::super::test_support::{STEP, error_code, quick, result};
    use crate::code_runs::on_device::POLL;
    use crate::projects::assets;
    use crate::projects::test_support::user;
    use crate::sidecar::link::SidecarFrame;
    use crate::sync::locked;

    #[test]
    fn only_a_code_trait_runs_code_and_only_on_files_it_may_read() {
        let f = quick();
        let elsewhere = assets::import::import_bytes(
            &f.project,
            "trial.csv",
            "text/csv",
            b"yield\n1\n",
            &user(),
        )
        .unwrap();
        let run = json!({ "code": "print(1)", "inputs": [elsewhere.id] });

        let (prompt_call, _) = f.start_call("prompt");
        let response = f
            .runs
            .respond("r".into(), prompt_call, "code.run", run.clone());
        assert_eq!(error_code(response).as_deref(), Some("unknown_method"));

        let (code_call, _) = f.start_call("code");
        let response = f.runs.respond("r".into(), code_call, "code.run", run);
        assert_eq!(error_code(response).as_deref(), Some("input_not_available"));
    }

    #[test]
    fn code_runs_only_after_the_user_chooses_run() {
        let f = quick();
        let (run_id, reply) = f.start("code");
        let ask = |answer: Option<bool>| {
            let call_id = f.step(run_id, STEP);
            let run = json!({ "code": "print(1)", "inputs": [] });
            std::thread::scope(|scope| {
                let asked = scope.spawn(|| f.runs.respond("r".into(), call_id, "code.run", run));
                let component_id = loop {
                    if let Some(id) = locked(&f.runs.code_answers).keys().next().copied() {
                        break id;
                    }
                    std::thread::sleep(POLL);
                };
                match answer {
                    Some(approved) => f
                        .runs
                        .answer_code_run(&f.project, reply, component_id, approved)
                        .unwrap(),
                    None => f.runs.handle(SidecarFrame::RunDone { run_id }),
                }
                asked.join().unwrap()
            })
        };

        let runs_made = || {
            let folder = f.project.paths.resolve("sandboxes").unwrap();
            std::fs::read_dir(folder).map_or(0, |entries| entries.count())
        };
        assert_eq!(result(ask(Some(false))), json!({ "declined": true }));
        assert_eq!(runs_made(), 0);
        ask(Some(true));
        assert_eq!(runs_made(), 1);
        assert_eq!(error_code(ask(None)).as_deref(), Some("call_not_active"));
        assert_eq!(runs_made(), 1);
    }
}
