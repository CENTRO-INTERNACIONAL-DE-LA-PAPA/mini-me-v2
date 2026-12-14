//! A developer command's core, built only with the `eval-loader` feature: loads a recorded data
//! Mini-Me evaluation (`sidecar/evals/`) into Mini-Me Canary as a new Project, one Conversation
//! per answer. It writes only inside that new Project's folder.

mod replay;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::Deserialize;
use serde_json::Value;

use crate::accounts::settings::Consent;
use crate::conversations;
use crate::error::{AppError, AppResult};
use crate::projects::{self, ProjectSummary};
use crate::protocol::{Origin, new_id};

use replay::Replayer;

/// Mini-Me Canary's Tauri config, read for its identifier so the folder names match the app's.
const CANARY_CONFIG: &str = include_str!("../tauri.canary.conf.json");

const USAGE: &str = "Usage: load_eval <promptfoo output .json> [--data-folder <path>]\n\
Loads the evaluation into Mini-Me Canary as a new Project. The data folder defaults to\n\
<Documents>/Mini-Me Data (Canary); any other folder name is refused.";

/// Each recorded run is kept in its run folder under this name (`sidecar/evals/provider.py`).
const RECORDING: &str = "frames.json";

pub struct Loaded {
    pub project: ProjectSummary,
    pub conversations: usize,
    /// Answers that were skipped or loaded only in part, and why.
    pub notes: Vec<String>,
}

/// The command: `args` are its arguments, without the program name.
pub fn run(args: &[String]) -> Result<Loaded, String> {
    let (eval_file, data_folder) = parse_args(args)?;
    let identifier = canary_identifier()?;
    let data_root = canary_data_root(&identifier, data_folder)?;
    load(&eval_file, &data_root, canary_origin(&identifier)).map_err(|e| e.to_string())
}

fn parse_args(args: &[String]) -> Result<(PathBuf, Option<PathBuf>), String> {
    let mut eval_file = None;
    let mut data_folder = None;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--data-folder" => {
                data_folder = Some(PathBuf::from(rest.next().ok_or(USAGE)?));
            }
            _ if eval_file.is_none() && !arg.starts_with("--") => {
                eval_file = Some(PathBuf::from(arg));
            }
            _ => return Err(USAGE.to_string()),
        }
    }
    Ok((eval_file.ok_or(USAGE)?, data_folder))
}

fn canary_identifier() -> Result<String, String> {
    let config: Value = serde_json::from_str(CANARY_CONFIG).map_err(|e| e.to_string())?;
    config["identifier"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| "tauri.canary.conf.json has no identifier.".to_string())
}

/// Canary's Projects folder, created if Canary has not run yet. A folder given with
/// `--data-folder` must carry Canary's folder name, so the release app's Projects are never a
/// target.
fn canary_data_root(identifier: &str, given: Option<PathBuf>) -> Result<PathBuf, String> {
    let name = projects::data_folder_name(identifier);
    let root = match given {
        Some(folder) => {
            if folder.file_name().and_then(|n| n.to_str()) != Some(name) {
                return Err(format!(
                    "Evaluations load only into Mini-Me Canary, whose data folder is named \
                     \"{name}\". Nothing was written."
                ));
            }
            folder
        }
        None => dirs::document_dir()
            .ok_or("This system has no Documents folder; pass --data-folder.")?
            .join(name),
    };
    std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    Ok(root)
}

/// Canary's own installation and user, so loaded messages show as the developer's; fresh IDs
/// when Canary has not run on this machine. Canary's settings are only read.
fn canary_origin(identifier: &str) -> Origin {
    let settings = dirs::config_dir()
        .map(|dir| dir.join(identifier).join("settings.json"))
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
        .unwrap_or_default();
    let id = |field: &str| {
        settings[field]
            .as_str()
            .and_then(|s| s.parse().ok())
            .unwrap_or_else(new_id)
    };
    Origin {
        installation_id: id("installation_id"),
        user_id: id("user_id"),
    }
}

/// Creates one Project in `data_root` and fills it; nothing else in `data_root` is opened.
fn load(eval_file: &Path, data_root: &Path, origin: Origin) -> AppResult<Loaded> {
    let evaluation = Evaluation::read(eval_file)?;
    let summary = projects::create(data_root, &evaluation.project_name(eval_file))?;
    let consent = Arc::new(Mutex::new(Consent::default()));
    let project = Arc::new(projects::open(&summary, origin, consent)?);
    let replayer = Replayer::new()?;
    let mut loaded = Loaded {
        project: summary,
        conversations: 0,
        notes: Vec::new(),
    };
    for answer in &evaluation.answers {
        let title = answer.title();
        let Some(folder) = answer
            .folder
            .as_deref()
            .filter(|f| f.join(RECORDING).is_file())
        else {
            loaded.notes.push(format!(
                "{title}: skipped, its run folder has no {RECORDING}"
            ));
            continue;
        };
        let conversation = conversations::create(&project)?.id;
        if let Err(err) = replayer.replay(&project, conversation, folder, origin.user_id) {
            loaded.notes.push(format!("{title}: loaded in part: {err}"));
        }
        conversations::rename(&project, conversation, &title)?;
        loaded.conversations += 1;
    }
    Ok(loaded)
}

/// The promptfoo output file of one evaluation.
struct Evaluation {
    /// The evaluation's date, `YYYY-MM-DD`.
    date: String,
    answers: Vec<Answer>,
}

struct Answer {
    case: String,
    variant: String,
    score: Option<f64>,
    folder: Option<PathBuf>,
}

#[derive(Deserialize)]
struct Output {
    results: Results,
}

#[derive(Deserialize)]
struct Results {
    #[serde(default)]
    timestamp: String,
    results: Vec<Row>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    #[serde(default)]
    test_case: Value,
    #[serde(default)]
    vars: Value,
    #[serde(default)]
    provider: Value,
    #[serde(default)]
    response: Value,
    #[serde(default)]
    grading_result: Value,
}

impl Evaluation {
    fn read(path: &Path) -> AppResult<Self> {
        let raw = std::fs::read_to_string(path)
            .map_err(|e| AppError::not_found(format!("{}: {e}", path.display())))?;
        let output: Output = serde_json::from_str(&raw).map_err(|e| {
            AppError::invalid_input(format!(
                "{} is not a promptfoo output file: {e}",
                path.display()
            ))
        })?;
        let answers = output
            .results
            .results
            .into_iter()
            .map(Answer::from_row)
            .collect();
        let date = output.results.timestamp.chars().take(10).collect();
        Ok(Self { date, answers })
    }

    fn project_name(&self, path: &Path) -> String {
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy())
            .unwrap_or_default();
        let name = format!("Eval · {stem} · {}", self.date);
        name.trim_end_matches([' ', '·'])
            .chars()
            .take(100)
            .collect()
    }
}

impl Answer {
    fn from_row(row: Row) -> Self {
        let text = |value: &Value| value.as_str().filter(|s| !s.is_empty()).map(str::to_string);
        let case = text(&row.test_case["description"])
            .or_else(|| text(&row.vars["message"]))
            .unwrap_or_else(|| "case".to_string());
        let variant = text(&row.provider["label"])
            .or_else(|| text(&row.provider["id"]))
            .unwrap_or_else(|| "variant".to_string());
        Self {
            case,
            variant,
            score: row.grading_result["score"].as_f64(),
            folder: text(&row.response["output"]["folder"]).map(PathBuf::from),
        }
    }

    fn title(&self) -> String {
        let score = self
            .score
            .map_or("no score".to_string(), |s| format!("{s:.2}"));
        format!("{} · {} · {score}", self.case, self.variant)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use serde_json::json;

    use super::*;
    use crate::projects::test_support::origin;

    fn files(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
        let mut found = BTreeMap::new();
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                found.extend(files(&path));
            } else {
                found.insert(path.clone(), std::fs::read(&path).unwrap());
            }
        }
        found
    }

    /// A run that shows a table of its input file, as the stand-in records it.
    fn recorded_run(folder: &Path) {
        let (input, run, call, mini_me, trait_id) =
            (new_id(), new_id(), new_id(), new_id(), new_id());
        let table = folder.join("input").join(input.to_string());
        std::fs::create_dir_all(&table).unwrap();
        std::fs::write(table.join("plots.csv"), "site,yield\nHuancayo,21.5\n").unwrap();
        let text = "Look at #plots.csv";
        let frames = json!({
            "start": {
                "type": "run.start", "run_id": run,
                "mini_me": { "id": mini_me, "name": "EDA" },
                "workflow": { "steps": [
                    { "id": "show", "type": "trait", "trait": trait_id }
                ] },
                "traits": [{ "id": trait_id, "name": "Show", "instructions": null, "adapter": "echo" }],
                "input": { "text": text },
                "context": { "message": { "content": text, "attachments": [], "text_components": [
                    { "kind": "asset", "id": input, "label": "#plots.csv", "start": 8, "end": 18 }
                ] } },
                "model": { "provider": "anthropic", "model": "claude-sonnet-5-5" }
            },
            "resume": null,
            "exchange": [
                { "type": "step.started", "run_id": run, "step_id": "show", "call_id": call, "name": "Show" },
                { "type": "core.request", "request_id": "r1", "call_id": call, "method": "component.add",
                  "params": { "kind": "table", "version": 1, "preview": {}, "text": "A table",
                              "source_asset_id": input } },
                { "type": "core.response", "request_id": "r1", "result": { "component_id": new_id() } },
                { "type": "step.completed", "run_id": run, "step_id": "show", "output": "Shown" },
                { "type": "run.done", "run_id": run }
            ]
        });
        std::fs::write(folder.join(RECORDING), frames.to_string()).unwrap();
    }

    #[test]
    fn loading_writes_only_a_new_canary_project_whose_files_are_its_own() {
        let dir = tempfile::tempdir().unwrap();
        let identifier = canary_identifier().unwrap();

        let release = dir.path().join(projects::DATA_FOLDER_NAME);
        assert!(canary_data_root(&identifier, Some(release.clone())).is_err());
        assert!(!release.exists());

        let canary = canary_data_root(
            &identifier,
            Some(dir.path().join(projects::data_folder_name(&identifier))),
        )
        .unwrap();
        let existing = projects::create(&canary, "My Project").unwrap();
        let before = files(&existing.folder);
        let run = dir.path().join("run");
        recorded_run(&run);
        let eval = dir.path().join("eval.json");
        let output = json!({ "results": { "timestamp": "2026-12-04T10:00:00Z", "results": [{
            "testCase": { "description": "EDA, table" }, "provider": { "label": "code" },
            "gradingResult": { "score": 0.5 }, "response": { "output": { "folder": run } }
        }] } });
        std::fs::write(&eval, output.to_string()).unwrap();

        let loaded = load(&eval, &canary, origin()).unwrap();

        assert!(loaded.notes.is_empty(), "{:?}", loaded.notes);
        assert_eq!(files(&existing.folder), before);
        assert_eq!(std::fs::read_dir(&canary).unwrap().count(), 2);
        let conn =
            rusqlite::Connection::open(loaded.project.folder.join("project.sqlite")).unwrap();
        let asset: String = conn
            .query_row("SELECT id FROM assets", [], |r| r.get(0))
            .unwrap();
        let source: String = conn
            .query_row("SELECT source_asset_id FROM components", [], |r| r.get(0))
            .unwrap();
        assert_eq!(source, asset);
    }
}
