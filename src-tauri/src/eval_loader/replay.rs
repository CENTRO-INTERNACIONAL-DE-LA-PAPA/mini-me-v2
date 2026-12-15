//! Replays one recorded run through the core's own `Runs`, as if a connected sidecar had sent its
//! frames, so the reply is stored exactly as a live run stores it. No sidecar or model is used:
//! requests are answered by the core and code runs return their recorded outcome.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rusqlite::params;
use serde::Deserialize;
use serde_json::Value;
use uuid::Uuid;

use crate::accounts::secrets::{Secret, SecretSource};
use crate::accounts::settings::CodeApproval;
use crate::code_runs::{CodeError, CodeRunner, Dropped, Job, Outcome, SavedFile, Stop};
use crate::conversations;
use crate::conversations::pauses::Answer;
use crate::conversations::replies::SendMessageInput;
use crate::error::{AppError, AppResult};
use crate::library::user_library::LibraryStore;
use crate::library::{StepKind, TraitDef, Workflow};
use crate::projects::assets;
use crate::projects::assets::import::{Added, TakenChoice};
use crate::projects::paths::ProjectPaths;
use crate::projects::store::Project;
use crate::protocol::{Author, AuthorKind, new_id};
use crate::sidecar::SidecarLog;
use crate::sidecar::link::{AdapterInfo, CallModel, CoreFrame, RunMiniMe, SidecarFrame};
use crate::sidecar::runs::{CANCEL_TIMEOUT, FrameSink, RunSpec, Runs};
use crate::sync::locked;

/// How long the core may take to answer one replayed request.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(60);

/// Requests whose answers carry IDs the core assigns, so later frames must use the core's.
const ASSIGNS_IDS: &[&str] = &["asset.write", "document.write", "component.add", "code.run"];

/// A run folder's `frames.json`.
#[derive(Deserialize)]
struct Recording {
    start: Value,
    resume: Option<RecordedResume>,
    exchange: Vec<Value>,
}

#[derive(Deserialize)]
struct RecordedResume {
    text: Option<String>,
}

#[derive(Deserialize)]
struct RecordedStart {
    run_id: Uuid,
    mini_me: RunMiniMe,
    workflow: Workflow,
    traits: Vec<RecordedTrait>,
    input: Value,
    context: RecordedContext,
    model: Option<CallModel>,
}

#[derive(Deserialize)]
struct RecordedTrait {
    id: Uuid,
    name: String,
    #[serde(default)]
    instructions: Option<String>,
    adapter: String,
}

#[derive(Deserialize)]
struct RecordedContext {
    message: SendMessageInput,
}

/// The stand-in's IDs as the core's: rewritten in every frame before the core sees it.
#[derive(Default)]
struct Ids(HashMap<String, String>);

impl Ids {
    fn insert(&mut self, recorded: Uuid, live: Uuid) {
        self.0.insert(recorded.to_string(), live.to_string());
    }

    fn applied(&self, value: &Value) -> Value {
        match value {
            Value::String(s) => Value::String(self.0.get(s).cloned().unwrap_or_else(|| s.clone())),
            Value::Array(items) => Value::Array(items.iter().map(|v| self.applied(v)).collect()),
            Value::Object(map) => Value::Object(
                map.iter()
                    .map(|(k, v)| (k.clone(), self.applied(v)))
                    .collect(),
            ),
            other => other.clone(),
        }
    }

    /// Pairs each ID in a recorded answer with the one at the same place in the core's answer.
    fn learn(&mut self, recorded: &Value, live: &Value) {
        match (recorded, live) {
            (Value::String(r), Value::String(l)) if r != l => {
                if let (Ok(r), Ok(l)) = (r.parse::<Uuid>(), l.parse::<Uuid>()) {
                    self.insert(r, l);
                }
            }
            (Value::Array(r), Value::Array(l)) => {
                r.iter().zip(l).for_each(|(r, l)| self.learn(r, l));
            }
            (Value::Object(r), Value::Object(l)) => {
                for (key, r) in r {
                    if let Some(l) = l.get(key) {
                        self.learn(r, l);
                    }
                }
            }
            _ => {}
        }
    }
}

/// Every frame `Runs` sends towards the sidecar, for the replay to wait on.
struct Outbox(Mutex<Sender<CoreFrame>>);

impl FrameSink for Outbox {
    fn send(&self, frame: &CoreFrame) -> bool {
        locked(&self.0).send(frame.clone()).is_ok()
    }
}

/// The evaluation's key is never recorded, and nothing replayed calls a model.
struct NoSecrets;

impl SecretSource for NoSecrets {
    fn get(&self, _provider: &str) -> Option<Secret> {
        None
    }
}

/// Answers the next `code.run` with the outcome recorded for it.
#[derive(Clone, Default)]
struct RecordedOutcome(Arc<Mutex<Option<AppResult<Outcome>>>>);

impl CodeRunner for RecordedOutcome {
    fn run(&self, _project: &ProjectPaths, _job: Job, _stop: Stop) -> AppResult<Outcome> {
        locked(&self.0).take().unwrap_or_else(|| {
            Err(AppError::new(
                "not_recorded",
                "This code run has no recorded outcome.",
            ))
        })
    }
}

pub struct Replayer {
    runs: Arc<Runs>,
    sink: Arc<dyn FrameSink>,
    outbox: Receiver<CoreFrame>,
    outcome: RecordedOutcome,
    /// Holds the library and log `Runs` needs, apart from every Mini-Me folder.
    scratch: PathBuf,
}

impl Drop for Replayer {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.scratch);
    }
}

impl Replayer {
    pub fn new() -> AppResult<Self> {
        let scratch = std::env::temp_dir().join(format!("mini-me-load-eval-{}", new_id()));
        std::fs::create_dir_all(&scratch)?;
        let outcome = RecordedOutcome::default();
        let runs = Arc::new(Runs::new(
            Box::new(NoSecrets),
            Arc::new(SidecarLog::new(&scratch)),
            CANCEL_TIMEOUT,
            Arc::new(LibraryStore::open(&scratch)),
            Arc::new(|| Ok(())),
            mpsc::channel().0,
            Box::new(outcome.clone()),
        ));
        runs.set_code_approval(CodeApproval::Automatic);
        let (sender, outbox) = mpsc::channel();
        let sink: Arc<dyn FrameSink> = Arc::new(Outbox(Mutex::new(sender)));
        Ok(Self {
            runs,
            sink,
            outbox,
            outcome,
            scratch,
        })
    }

    /// Stores the run recorded in `folder` as a message and its reply in `conversation`.
    pub fn replay(
        &self,
        project: &Arc<Project>,
        conversation: Uuid,
        folder: &Path,
        user_id: Uuid,
    ) -> AppResult<()> {
        let raw = std::fs::read_to_string(folder.join(super::RECORDING))?;
        let recording: Recording = serde_json::from_str(&raw)?;
        let mut ids = Ids::default();
        let user = Author {
            kind: AuthorKind::User,
            id: user_id.to_string(),
        };
        import_inputs(project, folder, &user, &mut ids)?;
        let start: RecordedStart = serde_json::from_value(ids.applied(&recording.start))?;
        let message = conversations::replies::send_message(
            project,
            conversation,
            start.context.message.clone(),
            user_id,
        )?;
        let (spec, model) = self.prepare(&start);
        let reply = self.runs.start(
            Arc::clone(project),
            conversation,
            &message,
            spec,
            model.clone(),
        )?;
        ids.insert(start.run_id, self.next_run()?);
        let responses = recorded_responses(&recording.exchange);
        for frame in &recording.exchange {
            let kind = frame["type"].as_str().unwrap_or_default();
            // `run.debug` records are left out of loaded Conversations.
            if kind == "core.response" || kind == "run.debug" {
                continue;
            }
            let parsed: SidecarFrame = serde_json::from_value(ids.applied(frame)).map_err(|e| {
                AppError::invalid_input(format!("unknown recorded frame {kind}: {e}"))
            })?;
            match parsed {
                SidecarFrame::CoreRequest {
                    ref request_id,
                    ref method,
                    ..
                } => {
                    let (request_id, method) = (request_id.clone(), method.clone());
                    let recorded = responses.get(request_id.as_str()).copied();
                    if method == "code.run" {
                        *locked(&self.outcome.0) = Some(recorded_outcome(recorded, folder));
                    }
                    self.runs.handle(parsed);
                    let live = self.answer_to(&request_id)?;
                    if ASSIGNS_IDS.contains(&method.as_str())
                        && let (Some(recorded), Some(live)) = (recorded, live)
                    {
                        ids.learn(&recorded["result"], &live);
                    }
                }
                SidecarFrame::RunPaused { .. } => {
                    self.runs.handle(parsed);
                    if let Some(resume) = &recording.resume {
                        self.answer_approval(
                            project,
                            conversation,
                            reply,
                            resume,
                            &start,
                            model.clone(),
                        )?;
                        ids.insert(start.run_id, self.next_run()?);
                    }
                }
                other => self.runs.handle(other),
            }
        }
        Ok(())
    }

    /// The run as the app would start it. Its adapters are announced as calling the recorded
    /// model's provider, so the core passes the model on as it would in the app.
    fn prepare(&self, start: &RecordedStart) -> (RunSpec, Option<CallModel>) {
        let traits: Vec<TraitDef> = start
            .traits
            .iter()
            .map(|t| TraitDef {
                id: t.id,
                name: t.name.clone(),
                description: String::new(),
                color: String::new(),
                icon: None,
                adapter: t.adapter.clone(),
                instructions: t.instructions.clone(),
                feature_flag: None,
            })
            .collect();
        let providers: Vec<String> = start.model.iter().map(|m| m.provider.clone()).collect();
        let adapters = traits
            .iter()
            .map(|t| AdapterInfo {
                id: t.adapter.clone(),
                providers: providers.clone(),
            })
            .collect();
        self.runs.connect(Arc::clone(&self.sink), adapters);
        let spec = RunSpec {
            author: Author {
                kind: AuthorKind::MiniMe,
                id: start.mini_me.id.to_string(),
            },
            mini_me: start.mini_me.clone(),
            workflow: start.workflow.clone(),
            traits,
            input: start.input.clone(),
            needs_context: None,
            file: None,
            component: None,
            tools: Vec::new(),
            hand_off: None,
            route: None,
        };
        (spec, start.model.clone())
    }

    /// Answers the paused reply's approval as the case did, the way the app does, and resumes it.
    fn answer_approval(
        &self,
        project: &Arc<Project>,
        conversation: Uuid,
        reply: Uuid,
        resume: &RecordedResume,
        start: &RecordedStart,
        model: Option<CallModel>,
    ) -> AppResult<()> {
        let (step_id, component_id) = paused_approval(project, reply)?;
        let written = matches!(
            start.workflow.step(&step_id).map(|s| &s.kind),
            Some(StepKind::Approval {
                answer: Some(_),
                ..
            })
        );
        let answer = match &resume.text {
            Some(text) if written => Answer::Written { text: text.clone() },
            _ => Answer::Approved { approved: true },
        };
        let answered =
            conversations::pauses::answer_approval(project, reply, component_id, &answer)?;
        self.runs.resume(
            Arc::clone(project),
            conversation,
            answered.paused,
            model,
            answered.output,
        );
        Ok(())
    }

    /// The ID of the next run the core starts.
    fn next_run(&self) -> AppResult<Uuid> {
        loop {
            if let CoreFrame::RunStart { run_id, .. } = self.next_frame()? {
                return Ok(run_id);
            }
        }
    }

    /// The core's result for `request_id`; `None` when it answered with an error.
    fn answer_to(&self, request_id: &str) -> AppResult<Option<Value>> {
        loop {
            if let CoreFrame::CoreResponse {
                request_id: id,
                result,
                ..
            } = self.next_frame()?
                && id == request_id
            {
                return Ok(result);
            }
        }
    }

    fn next_frame(&self) -> AppResult<CoreFrame> {
        self.outbox.recv_timeout(ANSWER_TIMEOUT).map_err(|_| {
            AppError::new(
                "replay_stalled",
                "The core did not answer a replayed frame.",
            )
        })
    }
}

/// The case's input tables as uploaded Assets. The stand-in keeps each at `input/<id>/<name>`.
fn import_inputs(project: &Project, folder: &Path, user: &Author, ids: &mut Ids) -> AppResult<()> {
    let Ok(entries) = std::fs::read_dir(folder.join("input")) else {
        return Ok(());
    };
    for entry in entries.flatten() {
        let Ok(recorded) = entry.file_name().to_string_lossy().parse::<Uuid>() else {
            continue;
        };
        for file in std::fs::read_dir(entry.path())?.flatten() {
            // Every answer keeps its own copy, so a case's table never replaces another's.
            let imported = match assets::import::import(project, &file.path(), user)? {
                Added::Stored(asset) => Some(asset),
                Added::Taken(incoming) => {
                    assets::import::resolve_taken(project, incoming, TakenChoice::KeepBoth)?
                }
            };
            if let Some(asset) = imported {
                ids.insert(recorded, asset.id);
            }
        }
    }
    Ok(())
}

fn recorded_responses(exchange: &[Value]) -> HashMap<&str, &Value> {
    exchange
        .iter()
        .filter(|f| f["type"] == "core.response")
        .filter_map(|f| f["request_id"].as_str().map(|id| (id, f)))
        .collect()
}

/// A recorded `code.run` answer as the runner's outcome; saved files are read from the run
/// folder, where the stand-in kept each at `written/<id>/<name>`.
fn recorded_outcome(response: Option<&Value>, folder: &Path) -> AppResult<Outcome> {
    let Some(response) = response else {
        return Err(AppError::new(
            "not_recorded",
            "This code run has no recorded outcome.",
        ));
    };
    if let Some(error) = response.get("error").filter(|e| !e.is_null()) {
        let text = |key: &str| error[key].as_str().unwrap_or_default().to_string();
        return Err(AppError::new(&text("code"), text("message")));
    }
    let result = &response["result"];
    let error: Option<CodeError> = serde_json::from_value(result["error"].clone()).unwrap_or(None);
    let saved = result["saved"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|file| {
            let name = file["name"].as_str().unwrap_or_default().to_string();
            let path = folder
                .join("written")
                .join(file["id"].as_str().unwrap_or_default())
                .join(&name);
            SavedFile {
                size: file["size_bytes"].as_u64().unwrap_or(0),
                name,
                path,
            }
        })
        .collect();
    let dropped = result["dropped"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|d| Dropped {
            name: d["name"].as_str().unwrap_or_default().to_string(),
            reason: d["reason"].as_str().unwrap_or_default().to_string(),
        })
        .collect();
    Ok(Outcome {
        printed: result["printed"].as_str().unwrap_or_default().to_string(),
        error,
        saved,
        dropped,
    })
}

/// The Step and approval component the paused `reply` waits on.
fn paused_approval(project: &Project, reply: Uuid) -> AppResult<(String, Uuid)> {
    let state = project.lock();
    let (step_id, component): (String, String) = state.conn.query_row(
        "SELECT step_id, component_id FROM paused_runs WHERE message_id = ?1",
        params![reply.to_string()],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    let component = component
        .parse()
        .map_err(|_| AppError::storage("A paused run's component ID is not a UUID."))?;
    Ok((step_id, component))
}
