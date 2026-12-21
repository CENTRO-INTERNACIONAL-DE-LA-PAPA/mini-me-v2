//! The state every Tauri command reads; the commands are in the submodules, one per feature.

pub mod accounts;
pub mod app;
pub mod assets;
pub mod conversations;
pub mod documents;
pub mod library;
pub mod projects;
pub mod replies;
pub mod settings;
pub mod usage_data;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, mpsc};

use tauri::{AppHandle, Manager};
use uuid::Uuid;

use crate::accounts::ai2::{Ai2, AppSecrets};
use crate::accounts::secrets::{self, KeychainSecrets};
use crate::accounts::settings::{Consent, Settings};
use crate::accounts::telemetry_sync::{self, SyncError};
use crate::accounts::user_profile::ProfileStore;
use crate::app::updates::Updates;
use crate::code_runs::on_device::OnDevice;
use crate::documents::quarto;
use crate::error::{AppError, AppResult};
use crate::library::user_library::LibraryStore;
use crate::projects::ProjectSummary;
use crate::projects::assets::import::Incoming;
use crate::projects::store::Project;
use crate::protocol::{Author, AuthorKind};
use crate::sidecar::link::CallModel;
use crate::sidecar::routing::Routing;
use crate::sidecar::runs::{CANCEL_TIMEOUT, Runs};
use crate::sidecar::{Launch, SidecarLog, Supervisor, Timing};
use crate::sync::locked;
use usage_data::Trouble;

/// Extra time for a Custom provider, often a local server that loads the model into its GPU on
/// the first request after unloading it (about four minutes measured).
const CUSTOM_LOAD_ALLOWANCE: std::time::Duration = std::time::Duration::from_secs(300);

fn model_wait(model: &CallModel, cloud_wait: std::time::Duration) -> std::time::Duration {
    if model.provider == "custom" {
        cloud_wait + CUSTOM_LOAD_ALLOWANCE
    } else {
        cloud_wait
    }
}

pub struct AppState {
    config_dir: PathBuf,
    /// Mini-Me Canary has Developer mode on until the user turns it off.
    is_canary: bool,
    /// From the Tauri configuration.
    app_version: String,
    data_root: PathBuf,
    settings: Mutex<Settings>,
    /// Shared with every open Project so a toggle reaches it without reopening.
    consent: Arc<Mutex<Consent>>,
    /// Two concurrent registrations could leave a credential the saved identity never presented.
    enrolling: Mutex<()>,
    trouble: Mutex<Option<Trouble>>,
    /// The last Quarto lookup, shared with the check that gates a running Mini-Me's document tools.
    quarto: Arc<quarto::Known>,
    templates: PathBuf,
    open_projects: Mutex<HashMap<Uuid, Arc<Project>>>,
    runs: Arc<Runs>,
    routing: Arc<Routing>,
    library: Arc<LibraryStore>,
    profile: ProfileStore,
    pub sidecar: Arc<Supervisor>,
    pub updates: Arc<Updates>,
    ai2: Arc<Ai2>,
    /// The latest drop's paths, as the operating system reported them.
    dropped: Mutex<Vec<PathBuf>>,
    pending_imports: Mutex<HashMap<Uuid, PendingImport>>,
}

struct PendingImport {
    project_id: Uuid,
    incoming: Incoming,
}

impl AppState {
    pub fn init(app: &AppHandle) -> AppResult<Self> {
        // Separates Mini-Me from Mini-Me Canary: settings, logs, Projects folder and keychain.
        let identifier = app.config().identifier.clone();
        secrets::use_keychain_service(&identifier);
        let path = app.path();
        let config_dir = path
            .app_config_dir()
            .map_err(|e| AppError::storage(e.to_string()))?;
        let documents = path
            .document_dir()
            .map_err(|e| AppError::storage(e.to_string()))?;
        let log_dir = path
            .app_log_dir()
            .map_err(|e| AppError::storage(e.to_string()))?;
        let launch = if cfg!(debug_assertions) {
            Launch::dev()
        } else {
            let resources = path
                .resource_dir()
                .map_err(|e| AppError::storage(e.to_string()))?;
            Launch::release(&resources)
        };
        let home = path
            .home_dir()
            .map_err(|e| AppError::storage(e.to_string()))?;
        let runner = if cfg!(debug_assertions) {
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("runner")
                .join("run_code.py")
        } else {
            let resources = path
                .resource_dir()
                .map_err(|e| AppError::storage(e.to_string()))?;
            resources.join("runner").join("run_code.py")
        };
        let templates = if cfg!(debug_assertions) {
            Path::new(env!("CARGO_MANIFEST_DIR")).join("templates")
        } else {
            path.resource_dir()
                .map_err(|e| AppError::storage(e.to_string()))?
                .join("templates")
        };
        let log = Arc::new(SidecarLog::new(&log_dir));
        let data_root = crate::projects::ensure_data_root(
            &documents,
            crate::projects::data_folder_name(&identifier),
        )?;
        let library = Arc::new(LibraryStore::open(&data_root));
        let profile = ProfileStore::open(&config_dir);
        let ai2 = Ai2::system();
        let app_version = app.package_info().version.to_string();
        log.line(&format!("start: Mini-Me {app_version}"));
        let settings = Settings::load_or_create(&config_dir, &app_version)?;
        let quarto = Arc::new(quarto::Known::new(settings.quarto_path.clone()));
        // Looked up now, in the background, so a document does not wait for it.
        let warm = Arc::clone(&quarto);
        std::thread::spawn(move || {
            warm.status();
        });
        let is_canary = crate::projects::is_canary(&identifier);
        let gate = Arc::clone(&quarto);
        let (hand_offs, handed_off) = mpsc::channel();
        let runs = Arc::new(Runs::new(
            Box::new(AppSecrets {
                ai2: Arc::clone(&ai2),
            }),
            Arc::clone(&log),
            CANCEL_TIMEOUT,
            Arc::clone(&library),
            Arc::new(move || gate.require().map(|_| ())),
            hand_offs,
            Box::new(OnDevice::new(&launch, runner, home, data_root.clone())),
        ));
        runs.set_active_features(settings.active_features(is_canary));
        runs.set_code_approval(settings.code_approval);
        let routing = Routing::new(
            Arc::clone(&library),
            KeychainSecrets::saved()
                .iter()
                .any(|k| k == secrets::TYPESAFE),
            handed_off,
            Arc::downgrade(&runs),
        );
        let sidecar = Supervisor::new(
            launch,
            Timing::for_build(),
            Arc::clone(&runs),
            Arc::clone(&log),
        );
        sidecar.spawn();
        let updates = Updates::new(log);
        // A build run from the source tree is not an installed app, so it never updates itself.
        if !cfg!(debug_assertions) {
            updates.spawn(app.clone());
        }
        let draining = app.clone();
        std::thread::spawn(move || Self::drain_periodically(&draining));
        Ok(Self {
            is_canary,
            app_version,
            consent: Arc::new(Mutex::new(settings.consent())),
            enrolling: Mutex::new(()),
            trouble: Mutex::new(None),
            settings: Mutex::new(settings),
            quarto,
            templates,
            data_root,
            config_dir,
            open_projects: Mutex::new(HashMap::new()),
            runs,
            routing,
            library,
            profile,
            sidecar,
            updates,
            ai2,
            dropped: Mutex::new(Vec::new()),
            pending_imports: Mutex::new(HashMap::new()),
        })
    }

    /// Replaces the previous drop's paths.
    pub fn record_drop(&self, paths: Vec<PathBuf>) {
        *locked(&self.dropped) = paths;
    }

    /// Whether developer options and the web inspector are available.
    pub fn developer_mode(&self) -> bool {
        self.settings().developer_mode(self.is_canary)
    }

    fn channel(&self) -> &'static str {
        match (cfg!(debug_assertions), self.is_canary) {
            (true, _) => "dev",
            (false, true) => "canary",
            (false, false) => "production",
        }
    }

    /// `reqwest`'s blocking client must not run inside the async runtime.
    fn off_the_runtime<T: Send>(
        &self,
        call: impl FnOnce(&dyn telemetry_sync::Service) -> Result<T, SyncError> + Send,
    ) -> Result<T, SyncError> {
        std::thread::scope(|threads| {
            threads
                .spawn(|| call(&telemetry_sync::Http::configured()?))
                .join()
        })
        .unwrap_or(Err(SyncError::Unreachable))
    }

    fn change_consent(&self, change: impl FnOnce(&mut Settings)) -> AppResult<Settings> {
        let settings = self.updated_settings(change)?;
        *locked(&self.consent) = settings.consent();
        Ok(settings.clone())
    }

    /// Saves the flags, then tells running Traits which are on.
    fn change_features(&self, change: impl FnOnce(&mut Settings)) -> AppResult<()> {
        let settings = self.updated_settings(change)?;
        self.runs
            .set_active_features(settings.active_features(self.is_canary));
        Ok(())
    }

    /// A failed save keeps the change in memory.
    fn update_settings(&self, change: impl FnOnce(&mut Settings)) -> AppResult<()> {
        self.updated_settings(change).map(drop)
    }

    /// Like `update_settings`, but returns the settings still locked.
    fn updated_settings(
        &self,
        change: impl FnOnce(&mut Settings),
    ) -> AppResult<MutexGuard<'_, Settings>> {
        let mut settings = locked(&self.settings);
        change(&mut settings);
        settings.save(&self.config_dir)?;
        Ok(settings)
    }

    fn stop_replies(&self, project: &Project, conversation_id: Uuid) -> AppResult<()> {
        for message_id in crate::conversations::replies::stop_reply(project, conversation_id)? {
            self.runs.cancel_message(message_id);
        }
        Ok(())
    }

    fn settings(&self) -> Settings {
        locked(&self.settings).clone()
    }

    fn user(&self) -> Author {
        Author {
            kind: AuthorKind::User,
            id: self.settings().user_id.to_string(),
        }
    }

    fn find_summary(&self, project_id: Uuid) -> AppResult<ProjectSummary> {
        crate::projects::list(&self.data_root, &HashMap::new())?
            .into_iter()
            .find(|p| p.id == project_id)
            .ok_or_else(|| AppError::not_found("Project not found"))
    }

    /// Opens it on first use so every caller shares one instance.
    fn project(&self, project_id: Uuid) -> AppResult<Arc<Project>> {
        let mut open = locked(&self.open_projects);
        if let Some(project) = open.get(&project_id) {
            return Ok(Arc::clone(project));
        }
        let summary = self.find_summary(project_id)?;
        let project = Arc::new(crate::projects::open(
            &summary,
            self.settings().origin(),
            Arc::clone(&self.consent),
        )?);
        open.insert(project_id, Arc::clone(&project));
        Ok(project)
    }
}

fn active_flags(settings: &Settings, is_canary: bool) -> HashSet<String> {
    settings.active_features(is_canary).into_iter().collect()
}

/// Runs `work` on a blocking thread; fails with `code` if it panics.
async fn blocking<T: Send + 'static>(
    code: &'static str,
    work: impl FnOnce() -> T + Send + 'static,
) -> AppResult<T> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|e| AppError::new(code, e.to_string()))
}
