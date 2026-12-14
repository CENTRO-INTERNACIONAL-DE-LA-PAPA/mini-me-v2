//! Mini-Me runs in flight: start, resume, pause and cancel. `runs/` holds the requests their
//! calls make, the one-off asks to the sidecar, hand-offs and which API key a call may get.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use crate::accounts::secrets::{SecretSource, is_provider};
use crate::accounts::settings::CodeApproval;
use crate::code_runs::CodeRunner;
use crate::conversations::{self, ConversationStatus, NewLogicEntry, PausedRun, usage};
use crate::documents::comments;
use crate::error::{AppError, AppResult};
use crate::library::user_library::LibraryStore;
use crate::library::{Library, StepKind, TraitDef, Workflow};
use crate::projects::store::Project;
use crate::protocol::{Author, ErrorInfo, Message, new_id};
use crate::sidecar::SidecarLog;
use crate::sidecar::link::{
    AdapterInfo, CallModel, CoreFrame, RouteMiniMe, RunComponent, RunContext, RunFile, RunHandOff,
    RunMiniMe, RunPlan, RunResume, RunTrait, SidecarFrame,
};
use crate::sync::locked;

pub mod asks;
mod code;
pub mod hand_offs;
mod keys;
mod requests;
pub use requests::MAX_WRITE_BYTES;

use asks::{DraftEvent, Pending, RouteAnswers};
use hand_offs::{HandOff, HandedOff};

/// The largest resume state the core stores for a paused run.
const MAX_STATE_BYTES: usize = 16 * 1024 * 1024;

/// How long a cancelled run may take to end before the core stops waiting for it.
pub const CANCEL_TIMEOUT: Duration = Duration::from_secs(5);

const SIDECAR_STOPPED: &str = "sidecar_stopped";

/// Set by the app once it knows where Quarto is.
pub type DocumentGate = Arc<dyn Fn() -> AppResult<()> + Send + Sync>;

/// Returns `false` when the sidecar can no longer be reached.
pub trait FrameSink: Send + Sync {
    fn send(&self, frame: &CoreFrame) -> bool;
}

struct Paused {
    output: Option<String>,
    state: String,
    prompt: Option<String>,
}

/// What a routing decision depends on besides the message.
#[derive(Debug, Clone, PartialEq)]
pub struct RouteSettings {
    pub model: Option<CallModel>,
    pub threshold: f64,
    pub timeout: Duration,
    /// Share of confident reactions added, from 0 to 1.
    pub reaction_chance: f64,
}

/// Stored with a paused run, so it resumes with the definitions it started with.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunSpec {
    pub author: Author,
    pub mini_me: RunMiniMe,
    pub workflow: Workflow,
    /// Each Trait the Workflow uses.
    pub traits: Vec<TraitDef>,
    /// The input of every Trait Step.
    pub input: Value,
    /// Routing's answer to whether the message needs earlier context.
    pub needs_context: Option<bool>,
    /// The file routing picked as the one the message means.
    pub file: Option<RunFile>,
    pub component: Option<RunComponent>,
    pub tools: Vec<String>,
    pub hand_off: Option<RunHandOff>,
    /// How the reply was routed, so its hand-off is routed the same way; not kept while paused.
    #[serde(skip)]
    pub route: Option<RouteSettings>,
}

impl RunSpec {
    /// A run of `mini_me_id` with no picked file.
    pub fn for_mini_me(
        library: &Library,
        mini_me_id: Uuid,
        author: Author,
        input: Value,
        needs_context: Option<bool>,
    ) -> AppResult<Self> {
        let mini_me = library
            .mini_me(mini_me_id)
            .ok_or_else(|| AppError::not_found("Mini-Me not found"))?;
        Ok(Self {
            author,
            mini_me: RunMiniMe {
                id: mini_me.id,
                name: mini_me.name.clone(),
            },
            workflow: mini_me.workflow.clone(),
            traits: library
                .workflow_traits(&mini_me.workflow)
                .into_iter()
                .cloned()
                .collect(),
            input,
            needs_context,
            file: None,
            component: None,
            tools: Vec::new(),
            hand_off: None,
            route: None,
        })
    }

    fn trait_of(&self, step_id: &str) -> Option<&TraitDef> {
        match self.workflow.step(step_id)?.kind {
            StepKind::Trait { trait_id, .. } => self.traits.iter().find(|t| t.id == trait_id),
            _ => None,
        }
    }
}

/// What a run saves while it is paused, besides the sidecar's state.
#[derive(Serialize, Deserialize)]
struct SavedRun {
    spec: RunSpec,
    /// The user message the reply answers.
    answers: Uuid,
}

/// A Trait call uses its adapter; a condition's or loop's decision may only get the run's AI key.
#[derive(Clone)]
enum CallKind {
    Trait { adapter: String },
    Decision,
}

/// A reply whose Mini-Me run is in flight.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RunningReply {
    pub project_id: Uuid,
    pub conversation_id: Uuid,
    pub conversation_title: String,
    pub message_id: Uuid,
    pub mini_me: RunMiniMe,
}

/// `Running` with its Mini-Me while a reply of the Conversation is in flight.
pub fn running_status(
    running: &[RunningReply],
    project_id: Uuid,
    conversation_id: Uuid,
) -> Option<ConversationStatus> {
    running
        .iter()
        .find(|r| r.project_id == project_id && r.conversation_id == conversation_id)
        .map(|r| ConversationStatus::Running {
            mini_me: r.mini_me.clone(),
        })
}

/// Receives the whole list of running replies; returns `false` when it is gone.
pub type RunningSink = Box<dyn Fn(&[RunningReply]) -> bool + Send>;

struct Run {
    project: Arc<Project>,
    conversation_id: Uuid,
    /// The user message the reply answers.
    answers: Uuid,
    message_id: Uuid,
    spec: RunSpec,
    /// The only AI provider whose secret the run may get.
    provider: Option<String>,
    /// Calls that have started and whose Step has not completed, by call ID.
    calls: HashMap<Uuid, (String, CallKind)>,
    cancelling: bool,
    /// Kept even when the run needs none, for the reply it hands off to.
    model: Option<CallModel>,
    /// Started when the reply completes.
    hand_off: Option<HandOff>,
}

#[derive(Default)]
struct Inner {
    sink: Option<Arc<dyn FrameSink>>,
    adapters: HashMap<String, AdapterInfo>,
    runs: HashMap<Uuid, Run>,
    /// Routing requests waiting for their `route.done` or `route.error`.
    routes: Pending<(Result<RouteAnswers, ErrorInfo>, Value)>,
    /// Summary requests waiting for their `summary.done` or `summary.error`.
    summaries: Pending<String>,
    /// Drafts being written.
    drafts: HashMap<Uuid, mpsc::Sender<DraftEvent>>,
    /// The only provider whose key each summary or draft may get.
    key_providers: HashMap<Uuid, String>,
    /// Drafts stopped before they were sent to the sidecar; `draft` ends them at once.
    stopped_drafts: HashSet<Uuid>,
}

impl Inner {
    /// The run holding the open call `call_id`.
    fn run_of_call(&self, call_id: Uuid) -> Option<(&Run, &str, &CallKind)> {
        self.runs.values().find_map(|run| {
            run.calls
                .get(&call_id)
                .map(|(step_id, kind)| (run, step_id.as_str(), kind))
        })
    }
}

pub struct Runs {
    inner: Mutex<Inner>,
    /// Held while a list is built and sent, so subscribers get lists in change order.
    subscribers: Mutex<Vec<RunningSink>>,
    library: Arc<LibraryStore>,
    secrets: Box<dyn SecretSource>,
    code_runner: Box<dyn CodeRunner>,
    log: Arc<SidecarLog>,
    cancel_timeout: Duration,
    /// Asked before a Mini-Me writes or edits a document.
    document_gate: DocumentGate,
    /// Where a reply's hand-off goes when the reply ends; routing receives it.
    hand_offs: mpsc::Sender<HandedOff>,
    /// Feature flags that are on.
    features: Mutex<Vec<String>>,
    code_approval: Mutex<CodeApproval>,
    code_answers: Mutex<HashMap<Uuid, mpsc::Sender<bool>>>,
}

impl Runs {
    pub fn new(
        secrets: Box<dyn SecretSource>,
        log: Arc<SidecarLog>,
        cancel_timeout: Duration,
        library: Arc<LibraryStore>,
        document_gate: DocumentGate,
        hand_offs: mpsc::Sender<HandedOff>,
        code_runner: Box<dyn CodeRunner>,
    ) -> Self {
        Self {
            inner: Mutex::new(Inner::default()),
            subscribers: Mutex::new(Vec::new()),
            library,
            secrets,
            code_runner,
            log,
            cancel_timeout,
            document_gate,
            hand_offs,
            features: Mutex::new(Vec::new()),
            code_approval: Mutex::new(CodeApproval::default()),
            code_answers: Mutex::new(HashMap::new()),
        }
    }

    pub fn set_code_approval(&self, approval: CodeApproval) {
        *locked(&self.code_approval) = approval;
    }

    /// For Traits that ask during a call.
    pub fn set_active_features(&self, ids: Vec<String>) {
        *locked(&self.features) = ids;
    }

    pub fn active_flag_ids(&self) -> HashSet<String> {
        locked(&self.features).iter().cloned().collect()
    }

    /// Fails with the gate's error when document work is not possible.
    fn document_allowed(&self) -> AppResult<()> {
        (self.document_gate)()
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        locked(&self.inner)
    }

    /// For a sidecar past the handshake.
    pub fn connect(&self, sink: Arc<dyn FrameSink>, adapters: Vec<AdapterInfo>) {
        let mut inner = self.lock();
        inner.sink = Some(sink);
        inner.adapters = adapters.into_iter().map(|a| (a.id.clone(), a)).collect();
    }

    /// Fails every reply with an open run; paused replies have none, so they stay paused.
    pub fn disconnect(&self) {
        let runs: Vec<Run> = {
            let mut inner = self.lock();
            inner.sink = None;
            // Dropping the senders wakes every waiting request.
            inner.routes.clear();
            inner.summaries.clear();
            inner.drafts.clear();
            inner.key_providers.clear();
            inner.runs.drain().map(|(_, run)| run).collect()
        };
        self.notify();
        for run in runs {
            let _ = conversations::fail_reply(
                &run.project,
                run.message_id,
                SIDECAR_STOPPED,
                "Mini-Me's runtime stopped while writing this reply. Send your message again.",
            );
        }
    }

    /// Drops the sidecar when nothing is in flight, so no call starts before it restarts.
    pub fn detach_if_idle(&self) -> bool {
        let mut inner = self.lock();
        let idle = inner.runs.is_empty()
            && inner.routes.is_empty()
            && inner.summaries.is_empty()
            && inner.drafts.is_empty();
        if idle {
            inner.sink = None;
        }
        idle
    }

    fn sink(&self) -> AppResult<Arc<dyn FrameSink>> {
        self.lock().sink.clone().ok_or_else(|| {
            AppError::new("sidecar_unavailable", "Mini-Me's runtime is not ready yet.")
        })
    }

    /// When an adapter calls an AI provider or a condition or loop decides; Ai2 and such need none.
    fn needs_model(&self, spec: &RunSpec) -> bool {
        let inner = self.lock();
        spec.workflow.has_decisions()
            || spec.traits.iter().any(|t| {
                inner
                    .adapters
                    .get(&t.adapter)
                    .is_some_and(|info| info.providers.iter().any(|p| is_provider(p)))
            })
    }

    /// When the run needs a model and Settings has none, the reply fails with `model_not_set`.
    pub fn start(
        &self,
        project: Arc<Project>,
        conversation_id: Uuid,
        message: &Message,
        spec: RunSpec,
        model: Option<CallModel>,
    ) -> AppResult<Uuid> {
        let sink = self.sink()?;
        let reply =
            conversations::start_reply(&project, conversation_id, message.id, spec.author.clone())?;
        self.launch(
            sink,
            project,
            conversation_id,
            message,
            reply,
            spec,
            model,
            None,
        );
        Ok(reply)
    }

    /// Uses the model chosen in Settings now, not at start.
    pub fn resume(
        &self,
        project: Arc<Project>,
        conversation_id: Uuid,
        paused: PausedRun,
        model: Option<CallModel>,
        text: Option<String>,
    ) {
        let sink = match self.sink() {
            Ok(sink) => sink,
            Err(_) => {
                let _ = conversations::fail_reply(
                    &project,
                    paused.message_id,
                    SIDECAR_STOPPED,
                    "Mini-Me's runtime could not be reached. Send your message again.",
                );
                return;
            }
        };
        let saved: SavedRun = match serde_json::from_value(paused.run) {
            Ok(saved) => saved,
            Err(_) => {
                let _ = conversations::fail_reply(
                    &project,
                    paused.message_id,
                    "resume_failed",
                    "This reply's saved progress could not be read. Send your message again.",
                );
                return;
            }
        };
        let message = project
            .lock()
            .load_message_with(saved.answers, false)
            .ok()
            .flatten();
        let Some((_, message)) = message else {
            let _ = conversations::fail_reply(
                &project,
                paused.message_id,
                "resume_failed",
                "The message this reply answers could not be found.",
            );
            return;
        };
        let resume = RunResume {
            state: paused.state,
            step_id: paused.step_id,
            approved: true,
            text,
        };
        let reply = paused.message_id;
        self.launch(
            sink,
            project,
            conversation_id,
            &message,
            reply,
            saved.spec,
            model,
            Some(resume),
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn launch(
        &self,
        sink: Arc<dyn FrameSink>,
        project: Arc<Project>,
        conversation_id: Uuid,
        message: &Message,
        reply: Uuid,
        spec: RunSpec,
        model: Option<CallModel>,
        resume: Option<RunResume>,
    ) {
        let needs_model = self.needs_model(&spec);
        let chosen = model.clone();
        let model = if needs_model { model } else { None };
        if needs_model && model.is_none() {
            let _ = conversations::fail_reply(
                &project,
                reply,
                "model_not_set",
                "Choose an AI model in Settings first.",
            );
            return;
        }
        let run_id = new_id();
        let plan = RunPlan {
            mini_me: spec.mini_me.clone(),
            workflow: spec.workflow.clone(),
            traits: spec
                .traits
                .iter()
                .map(|t| RunTrait {
                    id: t.id,
                    name: t.name.clone(),
                    instructions: t.instructions.clone(),
                    adapter: t.adapter.clone(),
                })
                .collect(),
            input: spec.input.clone(),
            context: RunContext {
                project_id: project.id,
                conversation_id,
                message: message.clone(),
                needs_context: spec.needs_context,
                file: spec.file.clone(),
                component: spec.component.clone(),
                tools: spec.tools.clone(),
                hand_off: spec.hand_off.clone(),
                mini_mes: RouteMiniMe::all(&self.library.current(), &self.active_flag_ids()),
                document: comments::run_document(&project, conversation_id)
                    .ok()
                    .flatten(),
            },
        };
        self.lock().runs.insert(
            run_id,
            Run {
                project: Arc::clone(&project),
                conversation_id,
                answers: message.id,
                message_id: reply,
                spec,
                provider: model.as_ref().map(|m| m.provider.clone()),
                calls: HashMap::new(),
                cancelling: false,
                model: chosen,
                hand_off: None,
            },
        );
        self.notify();
        if !sink.send(&CoreFrame::RunStart {
            run_id,
            plan: Box::new(plan),
            model,
            resume,
        }) {
            self.lock().runs.remove(&run_id);
            self.notify();
            let _ = conversations::fail_reply(
                &project,
                reply,
                SIDECAR_STOPPED,
                "Mini-Me's runtime could not be reached. Send your message again.",
            );
        }
    }

    /// Closes the run itself if it has not ended within `CANCEL_TIMEOUT`.
    pub fn cancel_message(self: &Arc<Self>, message_id: Uuid) {
        let (run_id, sink) = {
            let mut inner = self.lock();
            let Some((run_id, run)) = inner
                .runs
                .iter_mut()
                .find(|(_, run)| run.message_id == message_id && !run.cancelling)
            else {
                return;
            };
            run.cancelling = true;
            (*run_id, inner.sink.clone())
        };
        if let Some(sink) = sink {
            sink.send(&CoreFrame::RunCancel { run_id });
        }
        let this = Arc::clone(self);
        std::thread::spawn(move || {
            std::thread::sleep(this.cancel_timeout);
            if this.lock().runs.remove(&run_id).is_some() {
                this.notify();
                this.log
                    .line(&format!("run {run_id} did not end after cancel; closed it"));
            }
        });
    }

    /// Sends the list now and on every change.
    pub fn subscribe(&self, sink: RunningSink) {
        let mut subscribers = locked(&self.subscribers);
        if sink(&self.running()) {
            subscribers.push(sink);
        }
    }

    /// Oldest run first.
    pub fn running(&self) -> Vec<RunningReply> {
        let mut runs: Vec<_> = {
            let inner = self.lock();
            inner
                .runs
                .iter()
                .map(|(run_id, run)| {
                    (
                        *run_id,
                        Arc::clone(&run.project),
                        run.conversation_id,
                        run.message_id,
                        run.spec.mini_me.clone(),
                    )
                })
                .collect()
        };
        // Run IDs are UUIDv7, so they sort by start time.
        runs.sort_by_key(|run| run.0);
        // Titles are read after the runs lock is released, so no Project lock is taken under it.
        runs.into_iter()
            .filter(|(_, project, conversation_id, ..)| {
                !comments::is_thread(&project.lock(), *conversation_id).unwrap_or(false)
            })
            .map(
                |(_, project, conversation_id, message_id, mini_me)| RunningReply {
                    project_id: project.id,
                    conversation_id,
                    conversation_title: conversations::title(&project, conversation_id)
                        .unwrap_or_default(),
                    message_id,
                    mini_me,
                },
            )
            .collect()
    }

    fn notify(&self) {
        let mut subscribers = locked(&self.subscribers);
        if subscribers.is_empty() {
            return;
        }
        let running = self.running();
        subscribers.retain(|sink| sink(&running));
    }

    /// The Project, Conversation and reply of open run `run_id`.
    fn active(&self, run_id: Uuid) -> Option<(Arc<Project>, Uuid, Uuid)> {
        let found = self.lock().runs.get(&run_id).map(|run| {
            (
                Arc::clone(&run.project),
                run.conversation_id,
                run.message_id,
            )
        });
        if found.is_none() {
            self.ignore_closed(run_id);
        }
        found
    }

    fn ignore_closed(&self, run_id: Uuid) {
        self.log.line(&format!(
            "ignoring a frame for run {run_id}, which is not open"
        ));
    }

    fn finish(&self, run_id: Uuid) -> Option<Run> {
        let run = self.take(run_id);
        if run.is_some() {
            self.notify();
        }
        run
    }

    /// Does not notify, so the caller can store the outcome before the running list changes.
    fn take(&self, run_id: Uuid) -> Option<Run> {
        let run = self.lock().runs.remove(&run_id);
        if run.is_none() {
            self.log.line(&format!(
                "ignoring the end of run {run_id}, which is not open"
            ));
        }
        run
    }

    fn step_started(&self, run_id: Uuid, step_id: String, call_id: Option<Uuid>, name: String) {
        let started = {
            let mut inner = self.lock();
            let Some(run) = inner.runs.get_mut(&run_id) else {
                drop(inner);
                self.log.line(&format!(
                    "ignoring a frame for run {run_id}, which is not open"
                ));
                return;
            };
            let Some(step) = run.spec.workflow.step(&step_id).cloned() else {
                drop(inner);
                self.log.line(&format!(
                    "ignoring the unknown Step {step_id:?} of run {run_id}"
                ));
                return;
            };
            if let Some(call_id) = call_id {
                let kind = match run.spec.trait_of(&step_id) {
                    Some(t) => CallKind::Trait {
                        adapter: t.adapter.clone(),
                    },
                    None => CallKind::Decision,
                };
                run.calls.insert(call_id, (step_id.clone(), kind));
            }
            (
                Arc::clone(&run.project),
                run.message_id,
                step.type_name(),
                name,
            )
        };
        let (project, message_id, step_type, name) = started;
        let _ =
            conversations::append_step_started(&project, message_id, &step_id, step_type, &name);
    }

    fn model_call_started(
        &self,
        run_id: Uuid,
        id: Uuid,
        call_id: Uuid,
        provider: String,
        model: String,
    ) {
        let (project, call) = {
            let inner = self.lock();
            let Some(run) = inner.runs.get(&run_id) else {
                drop(inner);
                self.ignore_closed(run_id);
                return;
            };
            let step_id = run
                .calls
                .get(&call_id)
                .map(|(step_id, _)| step_id.clone())
                .filter(|step_id| !step_id.is_empty());
            let trait_id = step_id
                .as_deref()
                .and_then(|step_id| run.spec.trait_of(step_id))
                .map(|t| t.id);
            (
                Arc::clone(&run.project),
                usage::Started {
                    id,
                    message_id: run.message_id,
                    call_id,
                    run_id,
                    step_id,
                    trait_id,
                    provider,
                    model,
                },
            )
        };
        let state = project.lock();
        let _ = usage::call_started(&state.conn, &call);
    }

    fn step_completed(&self, run_id: Uuid, step_id: String, output: Option<String>) {
        let completed = {
            let mut inner = self.lock();
            inner.runs.get_mut(&run_id).map(|run| {
                run.calls.retain(|_, (id, _)| *id != step_id);
                (Arc::clone(&run.project), run.message_id)
            })
        };
        match completed {
            Some((project, message_id)) => {
                let _ =
                    conversations::append_step_completed(&project, message_id, &step_id, output);
            }
            None => self.log.line(&format!(
                "ignoring a frame for run {run_id}, which is not open"
            )),
        }
    }

    fn run_logic(&self, run_id: Uuid, call_id: Option<Uuid>, entry: NewLogicEntry) {
        let target = {
            let inner = self.lock();
            inner.runs.get(&run_id).map(|run| {
                let step_id = call_id
                    .and_then(|id| run.calls.get(&id))
                    .map(|(step_id, _)| step_id.clone());
                (Arc::clone(&run.project), run.message_id, step_id)
            })
        };
        let Some((project, message_id, step_id)) = target else {
            self.log.line(&format!(
                "ignoring a frame for run {run_id}, which is not open"
            ));
            return;
        };
        let _ = conversations::append_logic(&project, message_id, step_id.as_deref(), entry);
    }

    fn paused(&self, run_id: Uuid, step_id: String, paused: Paused) {
        let Some(run) = self.take(run_id) else {
            return;
        };
        self.save_pause(run, step_id, paused);
        // After the pause is stored: the sidebar reloads on this and reads the paused reply.
        self.notify();
    }

    fn save_pause(&self, run: Run, step_id: String, paused: Paused) {
        let Paused {
            output,
            state,
            prompt: written_prompt,
        } = paused;
        if state.len() > MAX_STATE_BYTES {
            let _ = conversations::fail_reply(
                &run.project,
                run.message_id,
                "state_too_large",
                "This reply's progress is too large to save while it waits for your approval.",
            );
            return;
        }
        let (prompt, written) = match run.spec.workflow.step(&step_id).map(|s| &s.kind) {
            Some(StepKind::Approval { prompt, answer, .. }) => (
                written_prompt.unwrap_or_else(|| prompt.clone()),
                answer.is_some(),
            ),
            _ => {
                let _ = conversations::fail_reply(
                    &run.project,
                    run.message_id,
                    "trait_error",
                    "The Workflow paused at a Step that is not an approval.",
                );
                return;
            }
        };
        let saved = SavedRun {
            spec: run.spec,
            answers: run.answers,
        };
        let paused = PausedRun {
            message_id: run.message_id,
            step_id,
            component_id: new_id(),
            run: serde_json::to_value(saved).expect("a run spec always serializes"),
            output,
            state,
        };
        let _ = conversations::pause_reply(&run.project, paused, &prompt, written);
    }

    /// Updates to a reply that has already ended are rejected by `conversations` and dropped.
    pub fn handle(self: &Arc<Self>, frame: SidecarFrame) {
        match frame {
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
            frame @ (SidecarFrame::RunDelta { .. }
            | SidecarFrame::RunProgress { .. }
            | SidecarFrame::RunDebug { .. }
            | SidecarFrame::RunLogic { .. }
            | SidecarFrame::ModelCallStarted { .. }
            | SidecarFrame::ModelCallFinished { .. }
            | SidecarFrame::RunSummary { .. }) => {
                self.record_run_output(frame);
            }
            frame => self.advance_run(frame),
        }
    }

    fn record_run_output(&self, frame: SidecarFrame) {
        match frame {
            SidecarFrame::RunDelta { run_id, text } => {
                if let Some((project, _, message_id)) = self.active(run_id) {
                    let _ = conversations::append_delta(&project, message_id, &text);
                }
            }
            SidecarFrame::RunProgress {
                run_id,
                label,
                fraction,
            } => {
                if let Some((project, _, message_id)) = self.active(run_id) {
                    let _ = conversations::append_progress(&project, message_id, &label, fraction);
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
            _ => {}
        }
    }

    fn advance_run(&self, frame: SidecarFrame) {
        match frame {
            SidecarFrame::StepStarted {
                run_id,
                step_id,
                call_id,
                name,
            } => {
                self.step_started(run_id, step_id, call_id, name);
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
                    let completed = conversations::complete_reply(&run.project, run.message_id);
                    if let (Ok(reply), Some(hand_off)) = (completed, hand_off) {
                        self.hand_off(&run, reply, hand_off);
                    }
                }
            }
            SidecarFrame::RunError { run_id, error } => {
                if let Some(run) = self.finish(run_id) {
                    let _ = conversations::fail_reply(
                        &run.project,
                        run.message_id,
                        &error.code,
                        &error.message,
                    );
                }
            }
            SidecarFrame::RunCancelled { run_id } => {
                if let Some(run) = self.finish(run_id) {
                    let _ = conversations::cancel_reply(&run.project, run.message_id);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
pub mod test_support {
    use super::asks::Routed;
    use super::*;
    use crate::accounts::secrets::test_support::NoSecrets;
    use crate::code_runs::on_device::OnDevice;
    use crate::conversations::{SendMessageInput, create, send_message};
    use crate::library::Step;
    use crate::projects::store::test_support::stored_events;
    use crate::projects::test_support::temp_project;
    use crate::protocol::{AuthorKind, EventKind, MessageStatus};
    use crate::sidecar::Launch;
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

    pub fn start_draft(
        f: &Fixture,
        idle: Duration,
    ) -> (Uuid, std::thread::JoinHandle<DraftOutcome>) {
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
}

#[cfg(test)]
mod tests {
    use super::test_support::{
        STEP, add_component, dummy_model, error_code, fixture, papers, quick, spec, write_asset,
    };
    use super::*;
    use crate::accounts::secrets::test_support::NoSecrets;
    use crate::conversations::{append_delta, complete_reply, stop_reply};
    use crate::projects::assets;
    use crate::protocol::{EventKind, LogicKind, MessageStatus};
    use crate::sidecar::link::ModelCallStatus;
    use serde_json::json;

    #[test]
    fn a_model_invocation_takes_its_steps_trait_and_ignores_a_late_finish() {
        let f = quick();
        let mut spec = spec("echo", json!({ "text": "late blight spreads" }));
        let trait_id = new_id();
        spec.traits[0].id = trait_id;
        spec.workflow.steps[0].kind = StepKind::Trait { trait_id };
        let (run_id, reply) = f.start_spec(spec, dummy_model());
        let call_id = f.step(run_id, STEP);

        let id = new_id();
        f.runs.handle(SidecarFrame::ModelCallStarted {
            run_id,
            id,
            call_id,
            provider: "dummy".into(),
            model: "dummy-model".into(),
        });
        f.runs.handle(SidecarFrame::ModelCallFinished {
            run_id,
            id,
            status: ModelCallStatus::Success,
            error_code: None,
            tokens_in: Some(120),
            tokens_out: Some(40),
            duration_ms: Some(900),
            ttft_ms: Some(300),
        });
        f.runs.handle(SidecarFrame::ModelCallFinished {
            run_id,
            id,
            status: ModelCallStatus::Failed,
            error_code: Some("rate_limit".into()),
            tokens_in: None,
            tokens_out: None,
            duration_ms: Some(1),
            ttft_ms: None,
        });

        let state = f.project.lock();
        let stored = state
            .conn
            .query_row(
                "SELECT message_id, step_id, trait_id, status, error_code, tokens_in \
                 FROM model_calls WHERE id = ?1",
                [id.to_string()],
                |row| {
                    Ok(StoredCall {
                        message_id: row.get("message_id")?,
                        step_id: row.get("step_id")?,
                        trait_id: row.get("trait_id")?,
                        status: row.get("status")?,
                        error_code: row.get("error_code")?,
                        tokens_in: row.get("tokens_in")?,
                    })
                },
            )
            .unwrap();
        assert_eq!(
            stored,
            StoredCall {
                message_id: reply.to_string(),
                step_id: Some(STEP.to_string()),
                trait_id: Some(trait_id.to_string()),
                status: "success".to_string(),
                error_code: None,
                tokens_in: Some(120),
            }
        );
    }

    #[derive(Debug, PartialEq)]
    struct StoredCall {
        message_id: String,
        step_id: Option<String>,
        trait_id: Option<String>,
        status: String,
        error_code: Option<String>,
        tokens_in: Option<i64>,
    }

    #[test]
    fn frames_after_the_end_are_ignored() {
        let f = quick();
        let (run_id, reply) = f.start("echo");
        f.runs.handle(SidecarFrame::RunDone { run_id });
        let before = f.reply_events(reply).len();
        f.runs.handle(SidecarFrame::RunDelta {
            run_id,
            text: "late".into(),
        });
        f.runs.handle(SidecarFrame::RunLogic {
            run_id,
            call_id: None,
            kind: LogicKind::Action,
            text: "Late entry.".into(),
            correction: None,
            component_ids: Vec::new(),
        });
        f.runs.handle(SidecarFrame::RunError {
            run_id,
            error: ErrorInfo {
                code: "trait_error".into(),
                message: String::new(),
            },
        });
        assert_eq!(f.reply_events(reply).len(), before);
        assert_eq!(f.status(reply), MessageStatus::Complete);

        let (run_id, reply) = f.start("echo");
        let call_id = f.step(run_id, STEP);
        f.runs.handle(SidecarFrame::StepCompleted {
            run_id,
            step_id: STEP.into(),
            output: None,
        });
        let params =
            json!({ "kind": "paper-sources", "version": 1, "preview": papers(), "text": "t" });
        assert_eq!(
            error_code(add_component(&f, call_id, params)).as_deref(),
            Some("call_not_active")
        );
        assert!(f.message(reply).components.is_empty());

        let (run_id, _) = f.start("echo");
        let call_id = f.step(run_id, STEP);
        f.runs.handle(SidecarFrame::RunDone { run_id });
        let response = write_asset(&f, call_id, "theory-store.json", b"{}");
        assert_eq!(error_code(response).as_deref(), Some("call_not_active"));
        assert!(assets::list(&f.project, None).unwrap().is_empty());
    }

    #[test]
    fn stopping_a_reply_cancels_its_run_and_closes_it_after_the_timeout() {
        let f = fixture(Box::new(NoSecrets), Duration::from_millis(50));
        let (run_id, reply) = f.start("echo");
        let call_id = f.step(run_id, STEP);
        f.runs.handle(SidecarFrame::RunDelta {
            run_id,
            text: "The main cause".into(),
        });
        let stopped = stop_reply(&f.project, f.conversation_of(reply)).unwrap();
        assert_eq!(stopped, vec![reply]);
        for message_id in stopped {
            f.runs.cancel_message(message_id);
        }
        assert!(f.sink.frames().contains(&CoreFrame::RunCancel { run_id }));

        f.runs.handle(SidecarFrame::RunDelta {
            run_id,
            text: "more".into(),
        });
        assert!(
            !f.reply_events(reply)
                .iter()
                .any(|e| matches!(e, EventKind::MessageDelta { text, .. } if text == "more"))
        );
        assert_eq!(
            append_delta(&f.project, reply, " is").unwrap_err().code,
            "reply_finished"
        );
        assert!(complete_reply(&f.project, reply).is_err());
        let message = f.message(reply);
        assert_eq!(message.status, MessageStatus::Cancelled);
        assert_eq!(message.content, "The main cause");

        std::thread::sleep(Duration::from_millis(200));
        let response = f
            .runs
            .respond("r1".into(), call_id, "asset.read", json!({}));
        assert!(
            matches!(response, CoreFrame::CoreResponse { error: Some(e), .. } if e.code == "call_not_active")
        );
    }

    #[test]
    fn disconnecting_fails_open_replies() {
        let f = quick();
        let (_, first) = f.start("echo");
        let (_, second) = f.start("echo");
        f.runs.disconnect();
        for reply in [first, second] {
            match f.reply_events(reply).last().unwrap() {
                EventKind::MessageFailed { error, .. } => assert_eq!(error.code, SIDECAR_STOPPED),
                other => panic!("expected message.failed, got {other:?}"),
            }
        }
        let message = f
            .project
            .lock()
            .load_message_with(first, true)
            .unwrap()
            .unwrap()
            .1;
        let err = f
            .runs
            .start(
                Arc::clone(&f.project),
                f.conversation,
                &message,
                spec("echo", json!({})),
                None,
            )
            .unwrap_err();
        assert_eq!(err.code, "sidecar_unavailable");
    }

    #[test]
    fn run_logic_resolves_step_index_and_bounds_text() {
        let f = quick();
        let (run_id, reply) = f.start("echo");
        let first_call = f.step(run_id, STEP);
        f.runs.handle(SidecarFrame::RunLogic {
            run_id,
            call_id: Some(first_call),
            kind: LogicKind::Action,
            text: "  Read trial.csv.  ".into(),
            correction: None,
            component_ids: Vec::new(),
        });
        f.runs.handle(SidecarFrame::RunLogic {
            run_id,
            call_id: Some(first_call),
            kind: LogicKind::Action,
            text: "   ".into(),
            correction: None,
            component_ids: Vec::new(),
        });
        f.runs.handle(SidecarFrame::StepCompleted {
            run_id,
            step_id: STEP.into(),
            output: None,
        });

        let second_call = f.step(run_id, STEP);
        f.runs.handle(SidecarFrame::RunLogic {
            run_id,
            call_id: Some(second_call),
            kind: LogicKind::Assumption,
            text: "x".repeat(conversations::MAX_LOGIC_CHARS + 20),
            correction: Some("Use sheet 2: ".into()),
            component_ids: Vec::new(),
        });

        let logic: Vec<_> = f
            .reply_events(reply)
            .into_iter()
            .filter_map(|e| match e {
                EventKind::LogicAdded { entry, .. } => Some(entry),
                _ => None,
            })
            .collect();
        assert_eq!(logic.len(), 2);
        assert_eq!(logic[0].text, "Read trial.csv.");
        assert_eq!(logic[0].step_index, Some(0));
        assert_eq!(
            logic[1].text.chars().count(),
            conversations::MAX_LOGIC_CHARS
        );
        assert_eq!(logic[1].correction.as_deref(), Some("Use sheet 2: "));
        assert_eq!(logic[1].step_index, Some(1));
    }
}
