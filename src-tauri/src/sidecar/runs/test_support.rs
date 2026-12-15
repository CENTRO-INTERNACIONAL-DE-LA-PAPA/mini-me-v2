use super::asks::Routed;
use super::*;
use crate::accounts::secrets::test_support::NoSecrets;
use crate::code_runs::on_device::OnDevice;
use crate::conversations::create;
use crate::conversations::replies::{SendMessageInput, send_message};
use crate::library::Step;
use crate::projects::store::test_support::stored_events;
use crate::projects::test_support::temp_project;
use crate::protocol::{AuthorKind, EventKind, MessageStatus};
use crate::sidecar::Launch;
use crate::sidecar::link::SidecarFrame;
use crate::sidecar::link::SummaryKind;
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde_json::json;

pub fn code_runner(dir: &std::path::Path) -> Box<dyn CodeRunner> {
    let (home, data) = (dir.to_path_buf(), dir.to_path_buf());
    Box::new(OnDevice::new(
        &Launch::dev(),
        dir.join("run_code.py"),
        home,
        data,
    ))
}

/// The ID of the one Step of a `spec` run.
pub const STEP: &str = "test";

/// A one-Step run of `adapter`, authored by a Mini-Me called `adapter`.
pub fn spec(adapter: &str, input: Value) -> RunSpec {
    let trait_def = TraitDef {
        id: Uuid::nil(),
        name: "Test".to_string(),
        description: String::new(),
        color: String::new(),
        icon: None,
        adapter: adapter.to_string(),
        instructions: None,
        feature_flag: None,
    };
    let step = Step {
        id: STEP.to_string(),
        label: None,
        kind: StepKind::Trait {
            trait_id: trait_def.id,
        },
    };
    RunSpec {
        author: Author {
            kind: AuthorKind::MiniMe,
            id: adapter.to_string(),
        },
        mini_me: RunMiniMe {
            id: Uuid::nil(),
            name: adapter.to_string(),
        },
        workflow: Workflow { steps: vec![step] },
        traits: vec![trait_def],
        input,
        needs_context: None,
        file: None,
        component: None,
        tools: Vec::new(),
        hand_off: None,
        route: None,
    }
}

/// The dummy provider's model.
pub fn dummy_model() -> Option<CallModel> {
    Some(CallModel {
        provider: "dummy".to_string(),
        model: "dummy-model".to_string(),
        ..Default::default()
    })
}

/// A frame sink that keeps every frame sent to the sidecar.
#[derive(Default)]
pub struct Recorder(pub Mutex<Vec<CoreFrame>>);

impl Recorder {
    pub fn frames(&self) -> Vec<CoreFrame> {
        self.0.lock().unwrap().clone()
    }

    /// The ID of the latest `run.start`.
    pub fn last_run(&self) -> Uuid {
        self.frames()
            .iter()
            .rev()
            .find_map(|f| match f {
                CoreFrame::RunStart { run_id, .. } => Some(*run_id),
                _ => None,
            })
            .unwrap()
    }
}

impl FrameSink for Recorder {
    fn send(&self, frame: &CoreFrame) -> bool {
        self.0.lock().unwrap().push(frame.clone());
        true
    }
}

pub fn info(id: &str, providers: &[&str]) -> AdapterInfo {
    AdapterInfo {
        id: id.to_string(),
        providers: providers.iter().map(|p| p.to_string()).collect(),
    }
}

pub struct Fixture {
    pub _dir: tempfile::TempDir,
    pub project: Arc<Project>,
    pub conversation: Uuid,
    pub runs: Arc<Runs>,
    pub sink: Arc<Recorder>,
}

pub fn fixture(secrets: Box<dyn SecretSource>, cancel_timeout: Duration) -> Fixture {
    let (dir, project) = temp_project();
    let project = Arc::new(project);
    let conversation = create(&project).unwrap().id;
    let runs = Arc::new(Runs::new(
        secrets,
        Arc::new(SidecarLog::new(dir.path())),
        cancel_timeout,
        Arc::new(LibraryStore::open(dir.path())),
        Arc::new(|| Ok(())),
        mpsc::channel().0,
        code_runner(dir.path()),
    ));
    let sink = Arc::new(Recorder::default());
    runs.connect(
        Arc::clone(&sink) as Arc<dyn FrameSink>,
        vec![
            info("echo", &[]),
            info("test-use-secret", &["dummy", "dataverse"]),
            info("prompt", &["dummy", "openai"]),
        ],
    );
    Fixture {
        _dir: dir,
        project,
        conversation,
        runs,
        sink,
    }
}

impl Fixture {
    /// Returns (run ID, reply ID).
    pub fn start(&self, adapter: &str) -> (Uuid, Uuid) {
        self.start_spec(
            spec(adapter, json!({ "text": "late blight spreads" })),
            dummy_model(),
        )
    }

    pub fn start_spec(&self, spec: RunSpec, model: Option<CallModel>) -> (Uuid, Uuid) {
        // A fresh Conversation per run, since a Conversation allows one reply at a time.
        let conversation = create(&self.project).unwrap().id;
        let message = self.send(conversation, "late blight spreads");
        let reply = self
            .runs
            .start(
                Arc::clone(&self.project),
                conversation,
                &message,
                spec,
                model,
            )
            .unwrap();
        (self.sink.last_run(), reply)
    }

    pub fn send(&self, conversation: Uuid, content: &str) -> Message {
        let input = SendMessageInput {
            content: content.to_string(),
            attachments: Vec::new(),
            text_components: Vec::new(),
        };
        send_message(&self.project, conversation, input, new_id()).unwrap()
    }

    /// Starts the run and its one Trait call; returns (call ID, reply ID).
    pub fn start_call(&self, adapter: &str) -> (Uuid, Uuid) {
        let (run_id, reply) = self.start(adapter);
        (self.step(run_id, STEP), reply)
    }

    /// Starts `step_id` of `run_id` with a new call; returns the call ID.
    pub fn step(&self, run_id: Uuid, step_id: &str) -> Uuid {
        let call_id = new_id();
        self.runs.handle(SidecarFrame::StepStarted {
            run_id,
            step_id: step_id.into(),
            call_id: Some(call_id),
            name: step_id.into(),
        });
        call_id
    }

    pub fn conversation_of(&self, reply: Uuid) -> Uuid {
        self.project
            .lock()
            .load_message_with(reply, true)
            .unwrap()
            .unwrap()
            .0
    }

    pub fn reply_events(&self, reply: Uuid) -> Vec<EventKind> {
        let conversation = self.conversation_of(reply);
        stored_events(&self.project, conversation)
            .into_iter()
            .map(|e| e.kind)
            .filter(|kind| match kind {
                EventKind::MessageCreated { message } => message.id == reply,
                EventKind::MessageDelta { message_id, .. }
                | EventKind::MessageProgress { message_id, .. }
                | EventKind::MessageCompleted { message_id, .. }
                | EventKind::MessageFailed { message_id, .. }
                | EventKind::MessagePaused { message_id }
                | EventKind::StepStarted { message_id, .. }
                | EventKind::StepCompleted { message_id, .. }
                | EventKind::LogicAdded { message_id, .. }
                | EventKind::MessageCancelled { message_id } => *message_id == reply,
                _ => false,
            })
            .collect()
    }

    pub fn message(&self, reply: Uuid) -> Message {
        self.project
            .lock()
            .load_message_with(reply, true)
            .unwrap()
            .unwrap()
            .1
    }

    pub fn status(&self, reply: Uuid) -> MessageStatus {
        self.message(reply).status
    }
}

pub fn quick() -> Fixture {
    fixture(Box::new(NoSecrets), CANCEL_TIMEOUT)
}

pub fn error_code(frame: CoreFrame) -> Option<String> {
    match frame {
        CoreFrame::CoreResponse { error, .. } => error.map(|e| e.code),
        _ => None,
    }
}

pub fn result(frame: CoreFrame) -> Value {
    match frame {
        CoreFrame::CoreResponse {
            result: Some(result),
            error: None,
            ..
        } => result,
        other => panic!("expected a result, got {other:?}"),
    }
}

pub fn papers() -> Value {
    json!({ "papers": [{ "title": "Late blight resistance in wild potato", "year": 2021 }] })
}

pub fn add_component(f: &Fixture, call_id: Uuid, params: Value) -> CoreFrame {
    f.runs.respond("r".into(), call_id, "component.add", params)
}

pub fn write_asset(f: &Fixture, call_id: Uuid, name: &str, content: &[u8]) -> CoreFrame {
    let data = BASE64.encode(content);
    let params = json!({ "name": name, "media_type": "application/json", "data": data });
    f.runs.respond("r".into(), call_id, "asset.write", params)
}

/// Starts a routing request on another thread; returns its route ID and the outcome.
pub fn start_route(f: &Fixture, timeout: Duration) -> (Uuid, std::thread::JoinHandle<Routed>) {
    let runs = Arc::clone(&f.runs);
    let handle = std::thread::spawn(move || {
        let ask = vec!["reaction".into()];
        runs.route(
            json!({ "message": "hi" }),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            ask,
            timeout,
        )
    });
    let route_id = wait_for(f, |frame| match frame {
        CoreFrame::RouteStart { route_id, .. } => Some(route_id),
        _ => None,
    });
    (route_id, handle)
}

/// Starts a summary request on another thread; returns its summary ID and the outcome.
pub fn start_summary(
    f: &Fixture,
    timeout: Duration,
) -> (Uuid, std::thread::JoinHandle<AppResult<String>>) {
    let runs = Arc::clone(&f.runs);
    let handle = std::thread::spawn(move || {
        let model = CallModel {
            provider: "openai".into(),
            model: "gpt-x".into(),
            ..Default::default()
        };
        runs.summarize(
            model,
            "## Trial\nYou: plot yield".into(),
            SummaryKind::Overview,
            timeout,
        )
    });
    let summary_id = wait_for(f, |frame| match frame {
        CoreFrame::SummaryStart { summary_id, .. } => Some(summary_id),
        _ => None,
    });
    (summary_id, handle)
}

/// Waits until the sink has a frame `pick` accepts, and returns what it picked.
pub fn wait_for<T>(f: &Fixture, pick: impl Fn(CoreFrame) -> Option<T>) -> T {
    loop {
        if let Some(found) = f.sink.frames().into_iter().find_map(&pick) {
            return found;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

pub fn start_draft(f: &Fixture, idle: Duration) -> (Uuid, std::thread::JoinHandle<DraftOutcome>) {
    let runs = Arc::clone(&f.runs);
    let draft_id = new_id();
    let handle = std::thread::spawn(move || {
        let model = CallModel {
            provider: "openai".into(),
            model: "gpt-x".into(),
            ..Default::default()
        };
        let mut events = Vec::new();
        let outcome = runs.draft(
            draft_id,
            model,
            "Trial".into(),
            "You: hi".into(),
            idle,
            |e| events.push(e.clone()),
        );
        (outcome, events)
    });
    wait_for(f, |frame| match frame {
        CoreFrame::DraftStart { draft_id: id, .. } if id == draft_id => Some(()),
        _ => None,
    });
    (draft_id, handle)
}

pub type DraftOutcome = ((String, Option<AppError>), Vec<DraftEvent>);
