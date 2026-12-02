//! The `code.run` request: a code Trait asking the core to run its model's Python.

use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::accounts::settings::CodeApproval;
use crate::code_runs::{self, Dropped, InputFile, Job, Outcome, TIME_LIMIT};
use crate::conversations::{self, NewComponent};
use crate::error::{AppError, AppResult};
use crate::library::CODE_ADAPTER;
use crate::projects::assets;
use crate::protocol::{AssetRef, TextComponentKind};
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
        let inputs = read_inputs(place, &p.inputs)?;
        self.approve(place, &p.code, *locked(&self.code_approval))?;
        let job = Job {
            code: p.code,
            inputs,
            time_limit: TIME_LIMIT,
        };
        let stop = || self.lock().run_of_call(call_id).is_none();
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

    fn approve(&self, place: &Place, code: &str, approval: CodeApproval) -> AppResult<()> {
        match approval {
            CodeApproval::Ask if approved_in_reply(place, code)? => Ok(()),
            CodeApproval::Ask => Err(AppError::new(
                "needs_approval",
                "The user has not approved this code yet.",
            )),
            CodeApproval::Automatic => {
                let mut shown = asking_component(code);
                shown.preview["approval"] = json!("automatic");
                let step_id = Some(place.step_id.as_str());
                conversations::add_core_component(&place.project, place.reply, step_id, shown)
                    .map_err(reply_ended)?;
                Ok(())
            }
        }
    }
}

pub(super) fn asking_component(code: &str) -> NewComponent {
    NewComponent {
        kind: "code-run".into(),
        version: 1,
        text: format!("Code to run:\n{code}"),
        preview: json!({ "code": code, "approval": "ask" }),
        source_asset_id: None,
    }
}

fn approved_in_reply(place: &Place, code: &str) -> AppResult<bool> {
    let reply = place.project.lock().load_message_with(place.reply, true)?;
    Ok(reply.is_some_and(|(_, message)| {
        message.components.iter().any(|c| {
            c.kind == "code-run" && c.preview["code"] == code && c.answer["approved"] == true
        })
    }))
}

fn read_inputs(place: &Place, ids: &[Uuid]) -> AppResult<Vec<InputFile>> {
    let available = available_inputs(place)?;
    ids.iter()
        .map(|id| {
            let asset = available.iter().find(|a| a.id == *id).ok_or_else(|| {
                AppError::new(
                    "input_not_available",
                    format!(
                        "The file {id} is not referenced by the message or made by this reply."
                    ),
                )
            })?;
            let bytes = std::fs::read(assets::file_path(&place.project, asset.id)?)?;
            Ok(InputFile {
                name: asset.name.clone(),
                bytes,
            })
        })
        .collect()
}

fn available_inputs(place: &Place) -> AppResult<Vec<AssetRef>> {
    let state = place.project.lock();
    let mut available = Vec::new();
    for message_id in [place.answers, place.reply] {
        let Some((_, message)) = state.load_message_with(message_id, false)? else {
            continue;
        };
        available.extend(message.attachments);
        for reference in message.text_components {
            if reference.kind == TextComponentKind::Asset {
                if let Ok(asset) = assets::find(&state, reference.id) {
                    available.push(asset);
                }
            }
        }
    }
    Ok(available)
}

fn save_outputs(place: &Place, outcome: &Outcome) -> AppResult<Vec<AssetRef>> {
    outcome
        .saved
        .iter()
        .map(|file| {
            let bytes = std::fs::read(&file.path)?;
            let generated = (file.name.as_str(), "", bytes.as_slice());
            conversations::attach_generated(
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
            let asset = conversations::attach_generated(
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
    let saved_ids: Vec<Uuid> = saved.iter().map(|a| a.id).collect();
    let card = NewComponent {
        kind: "code-output".into(),
        version: 1,
        text: summary(outcome, saved, &outcome.dropped),
        preview: json!({
            "printed": printed,
            "error": outcome.error,
            "saved": saved_ids,
            "dropped": outcome.dropped,
        }),
        source_asset_id: full,
    };
    conversations::add_core_component(&place.project, place.reply, Some(&place.step_id), card)?;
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

    use super::super::test_support::{error_code, quick};
    use crate::projects::assets;
    use crate::projects::test_support::user;

    #[test]
    fn only_a_code_trait_runs_code_and_only_on_files_it_may_read() {
        let f = quick();
        let source = tempfile::tempdir().unwrap();
        std::fs::write(source.path().join("trial.csv"), "yield\n1\n").unwrap();
        let elsewhere =
            assets::import(&f.project, &source.path().join("trial.csv"), &user()).unwrap();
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
    fn unapproved_code_never_runs_while_the_user_is_asked() {
        let f = quick();
        let (call_id, _) = f.start_call("code");
        let run = json!({ "code": "print(1)", "inputs": [] });
        let response = f.runs.respond("r".into(), call_id, "code.run", run);
        assert_eq!(error_code(response).as_deref(), Some("needs_approval"));
    }
}
