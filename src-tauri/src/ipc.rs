//! Tauri commands and the per-Conversation event channel.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, mpsc};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;
use uuid::Uuid;

use crate::accounts::ai2::{Ai2, Ai2Status, AppSecrets};
use crate::accounts::dataverse::{self, Dataset, DataverseFile, Search, SearchPage};
use crate::accounts::secrets::{self, KeychainSecrets};
use crate::accounts::settings::{
    AiSettings, CodeApproval, Consent, CustomEndpoint, DebugSettings, HomeSettings, Settings,
};
use crate::accounts::telemetry_db;
use crate::accounts::telemetry_drain;
use crate::accounts::telemetry_sync::{self, RevokedBy, SyncError};
use crate::accounts::user_profile::{ProfileStore, UserProfile};
use crate::app::features::{self, FEATURES, FeatureFlag};
use crate::app::updates::{UpdateStatus, Updates};
use crate::conversations::history::HISTORY_BUDGET_CHARS;
use crate::conversations::outbox::{self, Generations};
use crate::conversations::{self, ConversationSummary, SendMessageInput};
use crate::documents::comments;
use crate::documents::quarto;
use crate::documents::suggestions;
use crate::documents;
use crate::error::{AppError, AppResult};
use crate::library::user_library::{LibraryStore, Skipped, TraitDraft};
use crate::library::{MiniMe, MiniMeSummary, TraitSummary};
use crate::projects::approvals::{self, PausedApproval};
use crate::projects::assets::{self, AssetOrigin};
use crate::projects::overview;
use crate::projects::project_activity::{self, ProjectActivity};
use crate::projects::store::{EventSink, Project};
use crate::projects::{self, ProjectSummary};
use crate::protocol::{
    AssetRef, Author, AuthorKind, Event, Message, MessageStatus, OpenedConversation, new_id,
    now_ms,
};
use crate::sidecar::link::{ApiFormat, SummaryKind};
use crate::sidecar::routing::{REACTION_CHANCE, ROUTE_TIMEOUT, Routing};
use crate::sidecar::runs::asks::DraftEvent;
use crate::sidecar::runs::{self, CANCEL_TIMEOUT, RouteSettings, RunningReply, Runs};
use crate::code_runs::on_device::OnDevice;
use crate::sidecar::{LOG_FILE, Launch, SidecarLog, SidecarState, SidecarStatus, Supervisor, Timing};
use crate::sync::locked;

/// Whole Conversations, newest first, up to four times one call's history.
const SUMMARY_BUDGET_CHARS: usize = HISTORY_BUDGET_CHARS * 4;

/// How long a summary may take; long material can keep the model writing for a while.
const SUMMARY_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(120);

/// How long naming a Conversation may take; its title is a few words.
const TITLE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);
const MODEL_TEST_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(60);

/// How long a draft may go without new text before it is stopped.
const DRAFT_IDLE: std::time::Duration = std::time::Duration::from_secs(90);

/// How often the usage-data queues are offered to the service. A pass that fails leaves
/// everything queued for the next one, so this cadence is also the retry backoff.
const DRAIN_EVERY: Duration = Duration::from_secs(60);

/// The longest a `Retry-After` can hold the next pass back, so an outlandish value cannot stop
/// sharing for good. It matches the longest window the service counts against -- a daily quota --
/// because shortening a wait that quota asked for only spends the next day's allowance on
/// requests it will refuse.
const DRAIN_BACKOFF: Duration = Duration::from_secs(24 * 60 * 60);

/// The key account Jev's routing uses.

pub struct AppState {
    config_dir: PathBuf,
    /// Mini-Me Canary has Developer mode on until the user turns it off.
    is_canary: bool,
    /// From the Tauri configuration.
    app_version: String,
    data_root: PathBuf,
    settings: Mutex<Settings>,
    /// The consent half of `settings`, shared with every open Project so a toggle reaches one
    /// without it being reopened.
    consent: Arc<Mutex<Consent>>,
    /// Held while an identity is registered and saved, so two consent toggles racing cannot each
    /// register one and leave the keychain holding a credential the saved identity never
    /// presented -- which would send one identity's queue authenticated as another.
    enrolling: Mutex<()>,
    /// Why registering last failed, until one succeeds.
    trouble: Mutex<Option<Trouble>>,
    /// The last Quarto lookup, shared with the check that gates a running Mini-Me's document tools.
    quarto: Arc<quarto::Known>,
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
        let home = path.home_dir().map_err(|e| AppError::storage(e.to_string()))?;
        let runner = if cfg!(debug_assertions) {
            Path::new(env!("CARGO_MANIFEST_DIR")).join("runner").join("run_code.py")
        } else {
            let resources = path.resource_dir().map_err(|e| AppError::storage(e.to_string()))?;
            resources.join("runner").join("run_code.py")
        };
        let log = Arc::new(SidecarLog::new(&log_dir));
        let data_root =
            projects::ensure_data_root(&documents, projects::data_folder_name(&identifier))?;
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
        let is_canary = projects::is_canary(&identifier);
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
        runs.set_active_features(active_feature_ids(&settings, is_canary));
        runs.set_code_approval(settings.code_approval);
        runs.set_debug(settings.reply_debug(is_canary));
        let routing = Routing::new(
            Arc::clone(&library),
            KeychainSecrets::saved().iter().any(|k| k == secrets::TYPESAFE),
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
        })
    }

    /// One pass over every open Project's queue and over the deletions their Projects left
    /// behind, returning how long the service asked to be left alone for.
    ///
    /// Nothing leaves the device until an address is configured and an identity enrolled, and a
    /// pass that reaches nobody simply leaves everything queued for the next one -- that cadence
    /// is the retry backoff.
    pub fn drain_usage_data(&self) -> Option<Duration> {
        let settings = self.settings();
        if settings.telemetry_admin_revoked {
            return None;
        }
        let Some(identity) = settings.telemetry_installation_id else {
            // A registration written down before its answer arrived, and then a stop: the toggle
            // is still on and the identity still recorded, but nothing drains under one that was
            // never confirmed. Finishing it here is what the user would otherwise have to reach
            // for a toggle to do.
            //
            // Only one already begun. Retrying whenever nothing has registered would also fire
            // after a revocation cleared the identity, minting a fresh one without the explicit
            // off-and-on the spec requires, and after an opt-out saved while this tick was
            // reading. A failure that never got as far as writing an identity down is one
            // retrying cannot help with: there is nowhere to send to.
            if settings.telemetry_enrolling.is_some()
                && (settings.share_usage_metrics || settings.share_conversation_history)
            {
                let _ = self.enroll(None);
            }
            return None;
        };
        // A registration started in place of this identity holds the keychain, and the credential
        // there proves only the identity it was minted for: sending this one's queue with it
        // would have the service store this one's data under the other. The registration is
        // finished first, and the pass after it sends under whichever identity it settled on.
        if !telemetry_sync::credential_proves(identity, settings.telemetry_enrolling) {
            let _ = self.enroll(Some(identity));
            return None;
        }
        let service = telemetry_sync::Http::configured().ok()?;
        let token = match telemetry_sync::held_credential() {
            Ok(token) => token,
            // Nothing can prove this identity again, so a fresh one is registered here and sends
            // from the next pass on; what is queued under the old one is dropped when it drains.
            Err(SyncError::CredentialLost) => {
                let _ = self.enroll(Some(identity));
                return None;
            }
            Err(_) => return None,
        };
        let mut reconciled = self.consent_is_known(settings);
        let sender = telemetry_drain::Sender { service: &service, token: &token };

        let projects: Vec<Arc<Project>> = locked(&self.open_projects).values().cloned().collect();
        for project in projects {
            // Asked again for each Project, and outside its lock because it may call the service.
            reconciled = reconciled && self.consent_is_known(self.settings());
            let batch = {
                let state = project.lock();
                // One read of `Settings`, taken with the lock held rather than before waiting for
                // it, decides both what the batch may carry and which generations it is built
                // against. A tier turned off while this pass waited must reach the batch, or
                // titles and message text go out under consent already withdrawn; a tier turned
                // on in that same gap is not yet known to the service, which drops what it holds
                // no consent for and acknowledges it as safely skipped -- dequeuing it for good.
                let settings = self.settings();
                let carries = if reconciled && settings.telemetry_consent_reported {
                    telemetry_drain::Carries::Everything
                } else {
                    telemetry_drain::Carries::DeletionsOnly
                };
                let now = Generations::of(&settings.consent());
                telemetry_drain::batch(&state.conn, project.id, identity, now, carries)
            };
            let Ok(batch) = batch else { continue };
            if batch.is_empty() {
                continue;
            }
            let rebuild = |operation_id| {
                let state = project.lock();
                let settings = self.settings();
                let carries = if reconciled && settings.telemetry_consent_reported {
                    telemetry_drain::Carries::Everything
                } else {
                    telemetry_drain::Carries::DeletionsOnly
                };
                let now = Generations::of(&settings.consent());
                telemetry_drain::rebuild(
                    &state.conn,
                    project.id,
                    identity,
                    operation_id,
                    now,
                    carries,
                )
            };
            let drained = telemetry_drain::send(&sender, batch, &rebuild);
            let _ = telemetry_drain::settle(&project.lock().conn, &drained);
            if let Some(wait) = self.stop_draining(&drained) {
                return wait;
            }
        }

        if let Ok(conn) = telemetry_db::open(&self.config_dir)
            && let Ok(batch) = telemetry_drain::owed_batch(&conn, identity)
            && !batch.is_empty()
        {
            let drained =
                telemetry_drain::send(&sender, batch, &|_| telemetry_drain::Rebuilt::Unchanged);
            let _ = telemetry_drain::settle_owed(&conn, &drained);
            if let Some(wait) = self.stop_draining(&drained) {
                return wait;
            }
        }
        None
    }

    /// Whether this pass must send nothing further, and how long to leave the service alone.
    ///
    /// A `Retry-After` is the identity's own pace, not one Project's: the next batch and the
    /// deletions kept outside every Project are counted against the same quota. A refusal of the
    /// identity itself is remembered -- administratively for good, the app's own so that turning
    /// a toggle off and on again registers a fresh identity.
    fn stop_draining(&self, drained: &telemetry_drain::Drained) -> Option<Option<Duration>> {
        match drained.revoked {
            Some(RevokedBy::Administrator) => {
                let _ = self.change_consent(|settings| settings.telemetry_admin_revoked = true);
                Some(None)
            }
            Some(RevokedBy::Itself) => {
                let _ = self.change_consent(Settings::forget_identity);
                Some(None)
            }
            None => drained.retry_after.map(Some),
        }
    }

    /// Whether the service is known to hold the consent that stands, telling it when it is not.
    ///
    /// Nothing but a deletion is sent until it does. The service enforces both tiers for itself
    /// and acknowledges what it drops, so a batch sent while it still holds a freshly enrolled
    /// identity as sharing nothing loses its metrics and its titles for good.
    fn consent_is_known(&self, settings: Settings) -> bool {
        if settings.telemetry_consent_reported {
            return true;
        }
        self.report_consent(settings).is_ok() && self.settings().telemetry_consent_reported
    }

    /// Offers the queues to the service for as long as the app runs, waiting first: the state it
    /// needs is only managed once `init` has returned.
    fn drain_periodically(app: &AppHandle) {
        loop {
            std::thread::sleep(DRAIN_EVERY);
            if let Some(state) = app.try_state::<AppState>()
                && let Some(wait) = state.drain_usage_data()
            {
                std::thread::sleep(wait.min(DRAIN_BACKOFF));
            }
        }
    }

    /// Replaces the previous drop's paths.
    pub fn record_drop(&self, paths: Vec<PathBuf>) {
        *locked(&self.dropped) = paths;
    }

    /// Whether developer options and the web inspector are available.
    pub fn developer_mode(&self) -> bool {
        self.settings().developer_mode(self.is_canary)
    }

    /// Keeps the remote deletions a Project owes before its `folder` is removed.
    /// `telemetry.sqlite` sits beside `settings.json`, outside every Project, which is what lets
    /// these outlive the queue they were read from.
    fn keep_owed_deletes(&self, folder: &Path, owed: &[outbox::OwedDelete]) -> AppResult<()> {
        if owed.is_empty() {
            return Ok(());
        }
        telemetry_db::keep(&telemetry_db::open(&self.config_dir)?, folder, owed)
    }

    /// Drops them again, for a Project whose folder is still there after all.
    fn forget_owed_deletes(&self, folder: &Path) -> AppResult<()> {
        telemetry_db::forget(&telemetry_db::open(&self.config_dir)?, folder)
    }

    /// Which build this is, as the usage-data service records it.
    fn channel(&self) -> &'static str {
        match (cfg!(debug_assertions), self.is_canary) {
            (true, _) => "dev",
            (false, true) => "canary",
            (false, false) => "production",
        }
    }

    /// Flips one tier of consent, saving it together with the generation its off transition
    /// advances, enrolling an identity if sharing has just started without one, and telling the
    /// service what the user now consented to. An administrative revocation the app remembers
    /// stops the enrollment and is reported as such, rather than the toggle quietly doing nothing.
    fn share(&self, on: bool, turn: fn(&mut Settings, bool)) -> AppResult<UsageSharing> {
        let settings = self.change_consent(|settings| turn(settings, on))?;
        if settings.telemetry_admin_revoked {
            return Ok(self.sharing(&settings));
        }
        let settings = match settings.telemetry_installation_id {
            Some(_) => settings,
            // Turning a tier on is what starts an identity; turning one off never does.
            None if on => self.enroll(None)?,
            None => return Ok(self.sharing(&settings)),
        };
        self.report_consent(settings)
    }

    /// Registers the telemetry identity sharing runs under, in place of `replacing` -- `None`
    /// when nothing has enrolled yet, the saved identity when its credential is gone for good.
    ///
    /// Only one of these runs at a time, and it starts again from what `Settings` holds under
    /// that lock: a toggle that waited for another one's enrollment has nothing left to do.
    fn enroll(&self, replacing: Option<Uuid>) -> AppResult<Settings> {
        let _one_at_a_time = locked(&self.enrolling);
        let settings = self.settings();
        if settings.telemetry_installation_id != replacing {
            return Ok(settings);
        }
        let channel = self.channel();
        let admin_revoked = settings.telemetry_admin_revoked;
        let pending = settings.telemetry_enrolling;
        // Saved before a credential is minted for it, so no credential ever exists that
        // `Settings` cannot account for: a drain finding one it did not expect would present it
        // for the identity it still names, and the service would store that queue under the
        // identity the credential was really minted for.
        let record_pending = |identity: Uuid| {
            self.updated_settings(|settings| settings.telemetry_enrolling = Some(identity))
                .map(drop)
                .map_err(|_| SyncError::Unrecorded)
        };
        let attempt = self.off_the_runtime(|service| {
            telemetry_sync::ensure_identity(service, pending, channel, admin_revoked, &record_pending)
        });
        match attempt {
            Ok(attempt) => {
                *locked(&self.trouble) = attempt.confirmed.as_ref().err().and_then(Trouble::of);
                self.record_enrollment(attempt)
            }
            // Nothing is queued without an identity, and the next attempt costs nothing -- but
            // the reason is kept, or Settings could only ever say "waiting to register".
            Err(error) => {
                *locked(&self.trouble) = Trouble::of(&error);
                Ok(self.settings())
            }
        }
    }

    /// What Settings shows about sharing, including why registering has not succeeded yet.
    fn sharing(&self, settings: &Settings) -> UsageSharing {
        UsageSharing {
            share_usage_metrics: settings.share_usage_metrics,
            share_conversation_history: settings.share_conversation_history,
            unavailable: settings.telemetry_admin_revoked,
            identity: settings.telemetry_installation_id,
            // Kept while sharing is on even once an identity exists: a registration that failed
            // in place of a lost credential leaves one saved that nothing can be sent under.
            //
            // An address that is missing or not encrypted is read here rather than remembered
            // from an attempt, so it still answers after a restart, when nothing has tried yet.
            trouble: (settings.share_usage_metrics || settings.share_conversation_history)
                .then(|| {
                    telemetry_sync::Http::configured()
                        .err()
                        .as_ref()
                        .and_then(Trouble::of)
                        .or(*locked(&self.trouble))
                })
                .flatten(),
        }
    }

    /// Saves what one registration settled: a confirmed identity, or an administrative revocation
    /// remembered for good. An identity whose answer never came is already written down -- that
    /// is what let its credential be minted -- so the next attempt registers that same one again
    /// instead of stranding it behind a second.
    fn record_enrollment(&self, attempt: telemetry_sync::Attempt) -> AppResult<Settings> {
        let identity = attempt.installation_id;
        match attempt.confirmed {
            Ok(()) => self.change_consent(|settings| settings.enrolled(identity)),
            Err(SyncError::Revoked(RevokedBy::Administrator)) => {
                self.change_consent(|settings| settings.telemetry_admin_revoked = true)
            }
            // Only an identity the service never answered about is worth registering again; one
            // it holds as revoked would be refused the same way for ever.
            Err(SyncError::Revoked(RevokedBy::Itself)) => {
                self.change_consent(Settings::forget_identity)
            }
            Err(_) => Ok(self.settings()),
        }
    }

    /// Reports the consent now in force. The service stores it per identity and enforces it for
    /// itself, so without this call a freshly enrolled identity has every metric dropped and
    /// every title left out however the toggles are set.
    fn report_consent(&self, settings: Settings) -> AppResult<UsageSharing> {
        let Some(identity) = settings.telemetry_installation_id else {
            return Ok(self.sharing(&settings));
        };
        // The keychain holds the credential of an identity being registered in place of this
        // one, which would have the service record this consent against that other identity.
        // The next drain finishes that registration, and the toggle is reported under whatever
        // identity it leaves behind.
        if !telemetry_sync::credential_proves(identity, settings.telemetry_enrolling) {
            return Ok(self.sharing(&settings));
        }
        let expected_rev = settings.telemetry_consent_rev;
        let consent = Arc::clone(&self.consent);
        let reported = self.off_the_runtime(move |service| {
            let token = telemetry_sync::held_credential()?;
            // Asked again before each request rather than captured: an update refused for a
            // stale revision is retried against what the user consents to by then, never
            // re-asserting sharing that was turned off while this call was in flight.
            let want = || {
                let consent = locked(&consent);
                telemetry_sync::Consented {
                    share_metrics: consent.share_metrics,
                    share_history: consent.share_history,
                }
            };
            telemetry_sync::report_consent(service, &token, &want, expected_rev)
        });
        let settings = match reported {
            Ok(reported) => self.change_consent(|settings| {
                let told = reported.consent;
                settings.consent_reported(reported.rev, told.share_metrics, told.share_history);
            })?,
            Err(error) => self.consent_refused(error, settings)?,
        };
        Ok(self.sharing(&settings))
    }

    /// What a refused consent update leaves behind. An administrative revocation is remembered
    /// for good; one the app itself asked for drops the identity, so turning a toggle off and on
    /// again registers a fresh one. Anything else leaves the toggle saved and the service behind,
    /// which the next drain reconciles before it sends anything.
    fn consent_refused(&self, error: SyncError, settings: Settings) -> AppResult<Settings> {
        match error {
            SyncError::Revoked(RevokedBy::Administrator) => {
                self.change_consent(|settings| settings.telemetry_admin_revoked = true)
            }
            SyncError::Revoked(RevokedBy::Itself) => self.change_consent(Settings::forget_identity),
            error => {
                eprintln!("the usage-data service was not told what was consented to: {error:?}");
                Ok(settings)
            }
        }
    }

    /// Runs `call` against the configured service on a thread of its own: `reqwest`'s blocking
    /// client must not run inside the async runtime Tauri commands use. The thread is scoped and
    /// joined here, so `call` may borrow this state to save what the service tells it.
    fn off_the_runtime<T: Send>(
        &self,
        call: impl FnOnce(&dyn telemetry_sync::Service) -> Result<T, SyncError> + Send,
    ) -> Result<T, SyncError> {
        std::thread::scope(|threads| {
            threads.spawn(|| call(&telemetry_sync::Http::configured()?)).join()
        })
        .unwrap_or(Err(SyncError::Unreachable))
    }

    /// Saves the change, then makes the consent it leaves behind visible to every open Project.
    fn change_consent(&self, change: impl FnOnce(&mut Settings)) -> AppResult<Settings> {
        let settings = self.updated_settings(change)?;
        *locked(&self.consent) = settings.consent();
        Ok(settings.clone())
    }

    /// Saves the flags, then tells running Traits which are on.
    fn change_features(&self, change: impl FnOnce(&mut Settings)) -> AppResult<()> {
        let settings = self.updated_settings(change)?;
        self.runs.set_active_features(active_feature_ids(&settings, self.is_canary));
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
        for message_id in conversations::stop_reply(project, conversation_id)? {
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
        projects::list(&self.data_root, &HashMap::new())?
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
        let project =
            Arc::new(projects::open(&summary, self.settings().origin(), Arc::clone(&self.consent))?);
        open.insert(project_id, Arc::clone(&project));
        Ok(project)
    }
}

struct ChannelSink(Channel<Vec<Event>>);

impl EventSink for ChannelSink {
    fn send(&self, events: &[Event]) -> bool {
        self.0.send(events.to_vec()).is_ok()
    }
}

#[tauri::command(rename_all = "snake_case")]
pub async fn list_projects(state: State<'_, AppState>) -> AppResult<Vec<ProjectSummary>> {
    projects::list(&state.data_root, &state.settings().recent_projects)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn create_project(state: State<'_, AppState>, name: String) -> AppResult<ProjectSummary> {
    projects::create(&state.data_root, &name)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn open_project(state: State<'_, AppState>, project_id: Uuid) -> AppResult<ProjectSummary> {
    let summary = state.find_summary(project_id)?;
    state.project(project_id)?;
    state.update_settings(|settings| {
        settings.recent_projects.insert(project_id, now_ms());
    })?;
    Ok(summary)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn list_conversations(
    state: State<'_, AppState>,
    project_id: Uuid,
) -> AppResult<Vec<ConversationSummary>> {
    let mut list = conversations::list(&*state.project(project_id)?)?;
    let running = state.runs.running();
    for conversation in list.iter_mut().filter(|c| c.status.is_none()) {
        conversation.status = runs::running_status(&running, project_id, conversation.id);
    }
    Ok(list)
}

/// `None`, changing nothing, when already titled, no model is set or the model fails, so a missing
/// key never fails anything.
#[tauri::command(rename_all = "snake_case")]
pub async fn name_conversation(
    state: State<'_, AppState>,
    project_id: Uuid,
    conversation_id: Uuid,
) -> AppResult<Option<String>> {
    let project = state.project(project_id)?;
    let Some(material) = conversations::first_message_to_name(&project, conversation_id)? else {
        return Ok(None);
    };
    let Some(model) = state.settings().ai.model() else {
        return Ok(None);
    };
    let runs = Arc::clone(&state.runs);
    let written = blocking("title_failed", move || {
        runs.summarize(model, material, SummaryKind::Title, TITLE_TIMEOUT)
    })
    .await?;
    let Ok(title) = written else {
        return Ok(None);
    };
    let named = conversations::set_title_if_default(&project, conversation_id, &title)?;
    Ok(named.then(|| title.trim().to_string()))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn rename_conversation(
    state: State<'_, AppState>,
    project_id: Uuid,
    conversation_id: Uuid,
    title: String,
) -> AppResult<()> {
    conversations::rename(&*state.project(project_id)?, conversation_id, &title)
}

/// Stops its running reply first.
#[tauri::command(rename_all = "snake_case")]
pub async fn delete_conversation(
    state: State<'_, AppState>,
    project_id: Uuid,
    conversation_id: Uuid,
) -> AppResult<()> {
    let project = state.project(project_id)?;
    state.stop_replies(&project, conversation_id)?;
    conversations::delete(&project, conversation_id)
}

/// Only the name changes, never the folder.
#[tauri::command(rename_all = "snake_case")]
pub async fn rename_project(
    state: State<'_, AppState>,
    project_id: Uuid,
    name: String,
) -> AppResult<ProjectSummary> {
    let summary = state.find_summary(project_id)?;
    // Through the open Project, so running replies and every other holder share one instance.
    let name = state.project(project_id)?.rename(&name)?;
    Ok(ProjectSummary { name, ..summary })
}

/// How long a delete waits for stopped replies to release the Project: cancel timeout plus margin.
const RELEASE_WAIT: Duration = Duration::from_secs(CANCEL_TIMEOUT.as_secs() + 3);

/// Deletes the folder too, after stopping every running reply.
#[tauri::command(rename_all = "snake_case")]
pub async fn delete_project(state: State<'_, AppState>, project_id: Uuid) -> AppResult<()> {
    let summary = state.find_summary(project_id)?;
    let project = state.project(project_id)?;
    for conversation in conversations::list(&project)? {
        state.stop_replies(&project, conversation.id)?;
    }
    locked(&state.open_projects).remove(&project_id);
    // A stopped run holds the database until it ends; removing the folder sooner fails on Windows.
    let (project, released) = blocking("storage", move || {
        let released = projects::wait_until_alone(&project, RELEASE_WAIT);
        (project, released)
    })
    .await?;
    if !released {
        locked(&state.open_projects).insert(project_id, project);
        return Err(AppError::storage(
            "The Project is still stopping its replies, so it was not deleted. Try again in a moment.",
        ));
    }
    // Read while the Project's own database is still there. Reads the conversations recorded as
    // shared, not only those with a deletion already queued: an acknowledged operation leaves no
    // queue row.
    let owed = outbox::owed_deletes(&project.lock().conn)?;
    drop(project);
    // Written down before the folder goes, because the instructions live nowhere else once it
    // has; sendable only once it is really gone, because a remote deletion published for a
    // Project that is then kept -- a file Windows holds open is enough -- would tombstone
    // Conversations that still exist, and a tombstone is permanent.
    state.keep_owed_deletes(&summary.folder, &owed)?;
    if let Err(not_deleted) = projects::delete(&summary.folder) {
        // A whole Project can be opened again and read these back, so dropping them is tidying
        // up and failing at that changes nothing. One the removal already took the database
        // from cannot: these are then the only record that its Conversations were ever shared,
        // and without them the service keeps them for ever.
        if projects::is_whole(&summary.folder) {
            let _ = state.forget_owed_deletes(&summary.folder);
        }
        return Err(not_deleted);
    }
    state.update_settings(|settings| {
        settings.recent_projects.remove(&project_id);
    })
}

#[tauri::command(rename_all = "snake_case")]
pub async fn create_conversation(
    state: State<'_, AppState>,
    project_id: Uuid,
) -> AppResult<ConversationSummary> {
    conversations::create(&*state.project(project_id)?)
}

/// The stored Conversation, then every later event to `on_events`.
#[tauri::command(rename_all = "snake_case")]
pub async fn open_conversation(
    state: State<'_, AppState>,
    project_id: Uuid,
    conversation_id: Uuid,
    on_events: Channel<Vec<Event>>,
) -> AppResult<OpenedConversation> {
    state
        .project(project_id)?
        .open(conversation_id, Box::new(ChannelSink(on_events)))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn unsubscribe_conversation(
    state: State<'_, AppState>,
    project_id: Uuid,
    subscription_id: Uuid,
) -> AppResult<()> {
    state.project(project_id)?.unsubscribe(subscription_id);
    Ok(())
}

/// Called when the UI starts, so subscriptions of a reloaded view end.
#[tauri::command(rename_all = "snake_case")]
pub async fn reset_subscriptions(state: State<'_, AppState>) -> AppResult<()> {
    let open = locked(&state.open_projects);
    for project in open.values() {
        project.unsubscribe_all();
    }
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn send_message(
    state: State<'_, AppState>,
    project_id: Uuid,
    conversation_id: Uuid,
    input: SendMessageInput,
) -> AppResult<Message> {
    if state.sidecar.status().state != SidecarState::Ready {
        return Err(AppError::new(
            "sidecar_unavailable",
            "Mini-Me cannot answer yet. Wait until it is ready, then send your message.",
        ));
    }
    let project = state.project(project_id)?;
    let settings = state.settings();
    let route = RouteSettings {
        model: settings.ai.model(),
        threshold: settings.routing.threshold,
        timeout: ROUTE_TIMEOUT,
        // Jev's debug record is a developer aid, kept only while Developer mode is on.
        show_answers: settings.routing.show_answers && state.developer_mode(),
        show_asked: settings.routing.show_asked && state.developer_mode(),
        reaction_chance: REACTION_CHANCE,
    };
    state.routing.send(
        Arc::clone(&state.runs),
        route,
        project,
        conversation_id,
        input,
        settings.user_id,
    )
}

#[tauri::command(rename_all = "snake_case")]
pub async fn set_routing_threshold(state: State<'_, AppState>, threshold: f64) -> AppResult<()> {
    let mut settings = locked(&state.settings);
    settings.routing.set_threshold(threshold)?;
    settings.save(&state.config_dir)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn set_show_jev_answers(state: State<'_, AppState>, show: bool) -> AppResult<()> {
    state.update_settings(|settings| settings.routing.show_answers = show)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn set_show_jev_asked(state: State<'_, AppState>, show: bool) -> AppResult<()> {
    state.update_settings(|settings| settings.routing.show_asked = show)
}

/// True once per new app version, never in Mini-Me Canary.
#[tauri::command(rename_all = "snake_case")]
pub async fn take_whats_new(state: State<'_, AppState>) -> AppResult<bool> {
    let mut settings = locked(&state.settings);
    if !settings.take_whats_new(&state.app_version, state.is_canary) {
        return Ok(false);
    }
    settings.save(&state.config_dir)?;
    Ok(true)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn get_developer_mode(state: State<'_, AppState>) -> AppResult<bool> {
    Ok(state.developer_mode())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn set_developer_mode(state: State<'_, AppState>, on: bool) -> AppResult<()> {
    let settings = state.updated_settings(|settings| settings.developer_mode = Some(on))?;
    state.runs.set_debug(settings.reply_debug(state.is_canary));
    Ok(())
}

/// Applies to runs started from now on.
/// What Settings shows about sharing usage data.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct UsageSharing {
    pub share_usage_metrics: bool,
    pub share_conversation_history: bool,
    /// This installation was revoked administratively, so turning a toggle on shares nothing.
    pub unavailable: bool,
    /// The telemetry identity data is shared under; none until something has enrolled.
    pub identity: Option<Uuid>,
    /// Why the last attempt to register did not succeed, while none has. Registering is retried
    /// every drain, so without this a user whose keychain refuses sees "waiting to register"
    /// for ever and cannot tell it apart from the second before it works.
    pub trouble: Option<Trouble>,
}

/// What stopped an identity being registered, in the terms the person reading Settings can act
/// on: everything they cannot do anything about reads the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Trouble {
    /// This build has no service address, so sharing can never start.
    Unconfigured,
    /// The address configured is not encrypted, and nothing is sent to one that is not.
    Insecure,
    /// This computer's keychain refused, so the credential could not be kept.
    Keychain,
    /// The service did not answer. Trying again is all that is needed.
    Offline,
    /// The identity could not be saved, so no credential was minted for it.
    Unwritable,
    /// Something answered, but not in a way this version understands.
    Unanswerable,
}

impl Trouble {
    fn of(error: &SyncError) -> Option<Self> {
        match error {
            SyncError::NotConfigured => Some(Trouble::Unconfigured),
            SyncError::Insecure => Some(Trouble::Insecure),
            SyncError::Keychain => Some(Trouble::Keychain),
            SyncError::Unrecorded => Some(Trouble::Unwritable),
            SyncError::Unreachable => Some(Trouble::Offline),
            SyncError::Unexpected => Some(Trouble::Unanswerable),
            // Revocation has its own state, and a lost or duplicate credential is answered by
            // registering afresh rather than by telling the user to do something.
            SyncError::CredentialLost | SyncError::Revoked(_) | SyncError::AlreadyEnrolled => None,
        }
    }
}

#[tauri::command(rename_all = "snake_case")]
pub async fn get_usage_sharing(state: State<'_, AppState>) -> AppResult<UsageSharing> {
    Ok(state.sharing(&state.settings()))
}

/// Technical telemetry only: timings, tokens and error codes, never a title or message text.
#[tauri::command(rename_all = "snake_case")]
pub async fn set_share_usage_metrics(
    state: State<'_, AppState>,
    on: bool,
) -> AppResult<UsageSharing> {
    state.share(on, Settings::set_share_metrics)
}

/// Conversation titles and message text.
#[tauri::command(rename_all = "snake_case")]
pub async fn set_share_conversation_history(
    state: State<'_, AppState>,
    on: bool,
) -> AppResult<UsageSharing> {
    state.share(on, Settings::set_share_history)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn set_reply_debug(state: State<'_, AppState>, debug: DebugSettings) -> AppResult<()> {
    let settings = state.updated_settings(|settings| settings.debug = debug)?;
    state.runs.set_debug(settings.reply_debug(state.is_canary));
    Ok(())
}

fn active_feature_ids(settings: &Settings, is_canary: bool) -> Vec<String> {
    let active = settings.active_features(is_canary);
    active.iter().map(|feature| feature.id.to_string()).collect()
}

fn active_flags(settings: &Settings, is_canary: bool) -> HashSet<String> {
    active_feature_ids(settings, is_canary).into_iter().collect()
}

#[tauri::command(rename_all = "snake_case")]
pub async fn list_feature_flags(state: State<'_, AppState>) -> AppResult<Vec<FeatureFlag>> {
    let active = state.settings().active_features(state.is_canary);
    Ok(active.into_iter().map(FeatureFlag::from).collect())
}

/// Fails with `wrong_id` when `id` is no flag's.
#[tauri::command(rename_all = "snake_case")]
pub async fn unlock_feature_flag(state: State<'_, AppState>, id: String) -> AppResult<FeatureFlag> {
    let feature = features::matching(FEATURES, &id)
        .ok_or_else(|| AppError::new("wrong_id", "This ID doesn't match any feature flag."))?;
    state.change_features(|settings| settings.unlock_feature(feature.id))?;
    Ok(FeatureFlag::from(feature))
}

/// Only its key turns it on again.
#[tauri::command(rename_all = "snake_case")]
pub async fn lock_feature_flag(state: State<'_, AppState>, id: String) -> AppResult<()> {
    state.change_features(|settings| settings.lock_feature(&id))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn get_home_settings(state: State<'_, AppState>) -> AppResult<HomeSettings> {
    Ok(state.settings().home)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn set_show_home_mini_mes(state: State<'_, AppState>, show: bool) -> AppResult<()> {
    state.update_settings(|settings| settings.home.show_mini_mes = show)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn get_code_approval(state: State<'_, AppState>) -> AppResult<CodeApproval> {
    Ok(state.settings().code_approval)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn set_code_approval(state: State<'_, AppState>, approval: CodeApproval) -> AppResult<()> {
    state.update_settings(|settings| settings.code_approval = approval)?;
    state.runs.set_code_approval(approval);
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn list_mini_mes(state: State<'_, AppState>) -> AppResult<Vec<MiniMeSummary>> {
    let settings = state.settings();
    let on = active_flags(&settings, state.is_canary);
    Ok(state.library.current().summaries(&on))
}

/// Everything the Library view shows.
#[derive(serde::Serialize)]
pub struct LibraryView {
    mini_mes: Vec<MiniMeSummary>,
    traits: Vec<TraitSummary>,
    /// User-made entries left out because they break a rule.
    skipped: Vec<Skipped>,
    /// Why `library.json` could not be read; user-made definitions are read-only while set.
    unreadable: Option<String>,
}

fn library_view(state: &AppState) -> LibraryView {
    let settings = state.settings();
    let on = active_flags(&settings, state.is_canary);
    let library = state.library.current();
    LibraryView {
        mini_mes: library.summaries(&on),
        traits: library.trait_summaries(&on),
        skipped: state.library.skipped(),
        unreadable: state.library.unreadable(),
    }
}

/// A saved definition's ID, with the library as it now is.
#[derive(serde::Serialize)]
pub struct Saved {
    id: Uuid,
    library: LibraryView,
}

#[tauri::command(rename_all = "snake_case")]
pub async fn list_library(state: State<'_, AppState>) -> AppResult<LibraryView> {
    Ok(library_view(&state))
}

/// A Mini-Me with its Workflow, for its editor.
#[derive(serde::Serialize)]
pub struct MiniMeDetail {
    #[serde(flatten)]
    mini_me: MiniMe,
    built_in: bool,
}

#[tauri::command(rename_all = "snake_case")]
pub async fn get_mini_me(state: State<'_, AppState>, id: Uuid) -> AppResult<MiniMeDetail> {
    let library = state.library.current();
    let mini_me = library.mini_me(id).ok_or_else(|| AppError::not_found("Mini-Me not found"))?;
    Ok(MiniMeDetail { mini_me: mini_me.clone(), built_in: library.is_built_in(id) })
}

/// A nil ID creates; any other replaces.
#[tauri::command(rename_all = "snake_case")]
pub async fn save_mini_me(state: State<'_, AppState>, mini_me: MiniMe) -> AppResult<Saved> {
    let id = state.library.save_mini_me(mini_me)?.id;
    Ok(Saved { id, library: library_view(&state) })
}

/// A nil ID creates; any other replaces.
#[tauri::command(rename_all = "snake_case")]
pub async fn save_trait(state: State<'_, AppState>, draft: TraitDraft) -> AppResult<Saved> {
    let id = state.library.save_trait(draft)?.id;
    Ok(Saved { id, library: library_view(&state) })
}

#[tauri::command(rename_all = "snake_case")]
pub async fn delete_mini_me(state: State<'_, AppState>, id: Uuid) -> AppResult<LibraryView> {
    state.library.delete_mini_me(id)?;
    Ok(library_view(&state))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn delete_trait(state: State<'_, AppState>, id: Uuid) -> AppResult<LibraryView> {
    state.library.delete_trait(id)?;
    Ok(library_view(&state))
}

/// Keys themselves never leave the core.
#[derive(serde::Serialize)]
pub struct AiSettingsView {
    provider: String,
    model: String,
    custom: CustomEndpoint,
    saved_keys: Vec<String>,
    threshold: f64,
    show_answers: bool,
    show_asked: bool,
    debug: DebugSettings,
}

#[tauri::command(rename_all = "snake_case")]
pub async fn get_user_profile(state: State<'_, AppState>) -> AppResult<UserProfile> {
    Ok(state.profile.current())
}

/// An empty `name` clears it.
#[tauri::command(rename_all = "snake_case")]
pub async fn save_user_name(state: State<'_, AppState>, name: String) -> AppResult<UserProfile> {
    state.profile.save_name(&name)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn get_ai_settings(state: State<'_, AppState>) -> AppResult<AiSettingsView> {
    let settings = state.settings();
    Ok(AiSettingsView {
        provider: settings.ai.provider,
        model: settings.ai.model,
        custom: settings.ai.custom,
        saved_keys: KeychainSecrets::saved(),
        threshold: settings.routing.threshold,
        show_answers: settings.routing.show_answers,
        show_asked: settings.routing.show_asked,
        debug: settings.debug,
    })
}

/// One small request needing a tool call, which Mini-Mes depend on; fails with why it did not pass.
#[tauri::command(rename_all = "snake_case")]
pub async fn test_model(
    state: State<'_, AppState>,
    provider: String,
    model: String,
    endpoint: String,
    api_format: ApiFormat,
) -> AppResult<()> {
    let model = AiSettings::new(&provider, &model, CustomEndpoint { endpoint, api_format })?
        .model()
        .ok_or_else(|| AppError::invalid_input("Type a model ID first."))?;
    let runs = Arc::clone(&state.runs);
    blocking("summary_failed", move || {
        runs.summarize(model, String::new(), SummaryKind::Test, MODEL_TEST_TIMEOUT)
    })
    .await??;
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn set_ai_model(
    state: State<'_, AppState>,
    provider: String,
    model: String,
    endpoint: String,
    api_format: ApiFormat,
) -> AppResult<()> {
    let ai = AiSettings::new(&provider, &model, CustomEndpoint { endpoint, api_format })?;
    state.update_settings(|settings| settings.ai = ai)
}

/// Opens the page where the user confirms the code.
#[tauri::command(rename_all = "snake_case")]
pub async fn ai2_start_sign_in(app: AppHandle, state: State<'_, AppState>) -> AppResult<()> {
    let ai2 = Arc::clone(&state.ai2);
    let page = blocking("ai2_unavailable", move || ai2.start_sign_in()).await??;
    app.opener()
        .open_url(page, None::<&str>)
        .map_err(|e| AppError::new("open_failed", e.to_string()))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn subscribe_ai2_status(
    state: State<'_, AppState>,
    on_status: Channel<Ai2Status>,
) -> AppResult<()> {
    state
        .ai2
        .subscribe(Box::new(move |status| on_status.send(status.clone()).is_ok()));
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn ai2_sign_out(state: State<'_, AppState>) -> AppResult<()> {
    state.ai2.sign_out()
}

#[tauri::command(rename_all = "snake_case")]
pub async fn save_api_key(
    state: State<'_, AppState>,
    provider: String,
    key: String,
) -> AppResult<()> {
    if provider == crate::accounts::ai2::AI2_ACCOUNT {
        return Err(AppError::invalid_input("The Ai2 account is managed by signing in and out."));
    }
    KeychainSecrets::save(&provider, &key)?;
    if provider == secrets::TYPESAFE {
        state.routing.key_saved(true);
    }
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn remove_api_key(state: State<'_, AppState>, provider: String) -> AppResult<()> {
    if provider == crate::accounts::ai2::AI2_ACCOUNT {
        return Err(AppError::invalid_input("The Ai2 account is managed by signing in and out."));
    }
    KeychainSecrets::remove(&provider)?;
    if provider == secrets::TYPESAFE {
        state.routing.key_saved(false);
    }
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn stop_reply(
    state: State<'_, AppState>,
    project_id: Uuid,
    conversation_id: Uuid,
) -> AppResult<()> {
    state.stop_replies(&*state.project(project_id)?, conversation_id)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn answer_code_run(
    state: State<'_, AppState>,
    project_id: Uuid,
    message_id: Uuid,
    component_id: Uuid,
    approved: bool,
) -> AppResult<()> {
    let project = state.project(project_id)?;
    state.runs.answer_code_run(&project, message_id, component_id, approved)
}

/// Rejecting ends the reply with the output so far; every other answer resumes the run.
#[tauri::command(rename_all = "snake_case")]
pub async fn answer_approval(
    state: State<'_, AppState>,
    project_id: Uuid,
    message_id: Uuid,
    component_id: Uuid,
    answer: conversations::Answer,
) -> AppResult<()> {
    let project = state.project(project_id)?;
    // Checked first so the answer is not recorded when the run could not resume.
    conversations::paused_run(&project, message_id, component_id)?;
    if answer.resumes() && state.sidecar.status().state != SidecarState::Ready {
        return Err(AppError::new(
            "sidecar_unavailable",
            "Mini-Me cannot continue yet. Wait until it is ready, then approve again.",
        ));
    }
    let answered = conversations::answer_approval(&project, message_id, component_id, &answer)?;
    if answer.resumes() {
        let conversation_id = project
            .lock()
            .message_place(message_id)?
            .map(|(conversation, _)| conversation)
            .ok_or_else(|| AppError::not_found("Message not found"))?;
        let model = state.settings().ai.model();
        state.runs.resume(project, conversation_id, answered.paused, model, answered.output);
    }
    Ok(())
}

/// Across all Projects, newest first.
#[tauri::command(rename_all = "snake_case")]
pub async fn list_paused_approvals(state: State<'_, AppState>) -> AppResult<Vec<PausedApproval>> {
    approvals::list(&state.data_root)
}

/// `None` once the message is gone; a final status is stored before the reply stops running.
#[tauri::command(rename_all = "snake_case")]
pub async fn get_message_status(
    state: State<'_, AppState>,
    project_id: Uuid,
    message_id: Uuid,
) -> AppResult<Option<MessageStatus>> {
    let project = state.project(project_id)?;
    let place = project.lock().message_place(message_id)?;
    Ok(place.map(|(_, status)| status))
}

/// What Home's Project cards show beyond each Project's name.
#[tauri::command(rename_all = "snake_case")]
pub async fn list_project_activity(state: State<'_, AppState>) -> AppResult<Vec<ProjectActivity>> {
    project_activity::list(&state.data_root)
}

/// Sends the whole list now and on every change.
#[tauri::command(rename_all = "snake_case")]
pub async fn subscribe_running_replies(
    state: State<'_, AppState>,
    on_change: Channel<Vec<RunningReply>>,
) -> AppResult<()> {
    state
        .runs
        .subscribe(Box::new(move |running| on_change.send(running.to_vec()).is_ok()));
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn subscribe_sidecar_status(
    state: State<'_, AppState>,
    on_status: Channel<SidecarStatus>,
) -> AppResult<()> {
    state
        .sidecar
        .subscribe(Box::new(move |status| on_status.send(status.clone()).is_ok()));
    Ok(())
}

/// `None` while Jev chooses; sent now and on every change.
#[tauri::command(rename_all = "snake_case")]
pub async fn subscribe_routing_warning(
    state: State<'_, AppState>,
    on_warning: Channel<Option<String>>,
) -> AppResult<()> {
    state
        .routing
        .subscribe(Box::new(move |warning| on_warning.send(warning.map(str::to_string)).is_ok()));
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn restart_sidecar(state: State<'_, AppState>) -> AppResult<()> {
    state.sidecar.restart();
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn subscribe_update_status(
    state: State<'_, AppState>,
    on_status: Channel<UpdateStatus>,
) -> AppResult<()> {
    state
        .updates
        .subscribe(Box::new(move |status| on_status.send(status.clone()).is_ok()));
    Ok(())
}

/// Stops the sidecar first; a failed install still restarts, on the old version.
#[tauri::command(rename_all = "snake_case")]
pub async fn restart_to_update(app: AppHandle, state: State<'_, AppState>) -> AppResult<()> {
    state.sidecar.shutdown();
    state.updates.install_pending();
    app.restart()
}

/// A page of CIP Dataverse's datasets matching `search`.
#[tauri::command(rename_all = "snake_case")]
pub async fn dataverse_search(search: Search) -> AppResult<SearchPage> {
    dataverse::search(&search)
}

/// A file of a CIP Dataverse dataset, with the Asset it already is in the Project, if any.
#[derive(Debug, Serialize)]
pub struct DatasetFile {
    #[serde(flatten)]
    pub file: DataverseFile,
    pub asset: Option<AssetRef>,
}

/// Marks the files already in the Project.
#[tauri::command(rename_all = "snake_case")]
pub async fn dataverse_files(
    state: State<'_, AppState>,
    project_id: Uuid,
    dataset_id: String,
) -> AppResult<Vec<DatasetFile>> {
    let project = state.project(project_id)?;
    let files = dataverse::files(&dataset_id)?;
    let mut in_project = assets::dataverse_files(&project.lock())?;
    Ok(files
        .into_iter()
        .map(|file| DatasetFile { asset: in_project.remove(&file.id), file })
        .collect())
}

#[derive(Debug, Deserialize)]
pub struct FileToDownload {
    pub id: u64,
    pub name: String,
}

/// What became of one file of a download: the Asset it is now, or why it failed.
#[derive(Debug, Serialize)]
pub struct Downloaded {
    pub file_id: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asset: Option<AssetRef>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// One at a time; a file that fails leaves the others downloaded.
#[tauri::command(rename_all = "snake_case")]
pub async fn dataverse_download(
    state: State<'_, AppState>,
    project_id: Uuid,
    dataset: Dataset,
    files: Vec<FileToDownload>,
) -> AppResult<Vec<Downloaded>> {
    let project = state.project(project_id)?;
    let user = state.user();
    let mut results = Vec::new();
    for file in files {
        let origin = AssetOrigin::Dataverse {
            file_id: file.id,
            dataset_id: dataset.id.clone(),
            title: dataset.title.clone(),
            url: dataset.url.clone(),
        };
        // Downloaded outside the Project first, so a failed download leaves nothing in it.
        let temporary = std::env::temp_dir().join(format!("mini-me-dataverse-{}", new_id()));
        let stored = dataverse::download(file.id, &temporary).and_then(|()| {
            assets::import_downloaded(&project, &temporary, &file.name, &user, &origin)
        });
        let _ = std::fs::remove_file(&temporary);
        results.push(match stored {
            Ok(asset) => Downloaded { file_id: file.id, asset: Some(asset), error: None },
            Err(error) => Downloaded { file_id: file.id, asset: None, error: Some(error.message) },
        });
    }
    Ok(results)
}

/// Paths come only from the native dialog, never the UI: the single exception to confinement.
#[tauri::command(rename_all = "snake_case")]
pub async fn import_assets(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: Uuid,
) -> AppResult<Vec<AssetRef>> {
    let project = state.project(project_id)?;
    let picked = blocking("storage", move || {
        app.dialog().file().blocking_pick_files()
    })
    .await?
    .unwrap_or_default();

    let mut imported = Vec::new();
    for file in picked {
        let path = file
            .into_path()
            .map_err(|e| AppError::invalid_input(e.to_string()))?;
        imported.push(assets::import(&project, &path, &state.user())?);
    }
    Ok(imported)
}

/// Raw body bytes; headers carry `project-id`, `media-type` and a percent-encoded `name`.
#[tauri::command]
pub async fn import_pasted_image(
    state: State<'_, AppState>,
    request: tauri::ipc::Request<'_>,
) -> AppResult<AssetRef> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err(AppError::invalid_input("A pasted image is sent as raw bytes."));
    };
    let header = |name: &str| {
        request.headers().get(name).and_then(|value| value.to_str().ok()).unwrap_or_default()
    };
    let project_id = Uuid::parse_str(header("project-id"))
        .map_err(|_| AppError::invalid_input("A pasted image needs its Project."))?;
    let name = percent_encoding::percent_decode_str(header("name")).decode_utf8_lossy();
    let media_type = header("media-type");
    let project = state.project(project_id)?;
    let name = assets::pasted_name(&name, media_type);
    assets::import_bytes(&project, &name, media_type, bytes, &state.user())
}

/// Only paths of the latest drop are accepted.
#[tauri::command(rename_all = "snake_case")]
pub async fn import_dropped(
    state: State<'_, AppState>,
    project_id: Uuid,
    paths: Vec<PathBuf>,
) -> AppResult<Vec<AssetRef>> {
    let dropped = locked(&state.dropped).clone();
    assets::import_dropped(&*state.project(project_id)?, &paths, &dropped, &state.user())
}

/// The bytes of an image Asset, for its thumbnail in the composer.
#[tauri::command(rename_all = "snake_case")]
pub async fn read_image_asset(
    state: State<'_, AppState>,
    project_id: Uuid,
    asset_id: Uuid,
) -> AppResult<tauri::ipc::Response> {
    let (_, bytes) = assets::read_image(&*state.project(project_id)?, asset_id)?;
    Ok(tauri::ipc::Response::new(bytes))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn list_assets(
    state: State<'_, AppState>,
    project_id: Uuid,
    query: Option<String>,
) -> AppResult<Vec<AssetRef>> {
    assets::list(&*state.project(project_id)?, query.as_deref())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn list_project_files(
    state: State<'_, AppState>,
    project_id: Uuid,
) -> AppResult<Vec<assets::FileEntry>> {
    assets::project_files(&*state.project(project_id)?)
}

/// The Project Overview: its header, summary, featured component and outputs.
#[tauri::command(rename_all = "snake_case")]
pub async fn get_overview(
    state: State<'_, AppState>,
    project_id: Uuid,
) -> AppResult<overview::Overview> {
    overview::overview(&*state.project(project_id)?)
}

/// Features a chart or table on the Overview, or clears the featured component with `null`.
#[tauri::command(rename_all = "snake_case")]
pub async fn feature_component(
    state: State<'_, AppState>,
    project_id: Uuid,
    component_id: Option<Uuid>,
) -> AppResult<()> {
    overview::feature(&*state.project(project_id)?, component_id)
}

/// On any failure the previous summary stays; returns the updated Overview.
#[tauri::command(rename_all = "snake_case")]
pub async fn update_overview_summary(
    state: State<'_, AppState>,
    project_id: Uuid,
) -> AppResult<overview::Overview> {
    let project = state.project(project_id)?;
    let model = state
        .settings()
        .ai
        .model()
        .ok_or_else(|| AppError::new("model_not_set", "Choose an AI model in Settings first."))?;
    let material =
        overview::summary_material(&project, &state.library.current(), SUMMARY_BUDGET_CHARS)?;
    if material.is_empty() {
        return Err(AppError::invalid_input("There are no messages to summarise yet."));
    }
    let runs = Arc::clone(&state.runs);
    let text = blocking("summary_failed", move || {
        runs.summarize(model, material, SummaryKind::Overview, SUMMARY_TIMEOUT)
    })
    .await??;
    overview::save_summary(&project, &text, now_ms())?;
    overview::overview(&project)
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

/// From the last lookup; the error says why document work is blocked.
async fn require_quarto(state: &AppState) -> AppResult<PathBuf> {
    let known = Arc::clone(&state.quarto);
    blocking("quarto_failed", move || known.require()).await?
}

/// Looks Quarto up again when a render could not start it, so the notice shows; returns `result`.
fn looked_again<T>(known: &quarto::Known, result: AppResult<T>) -> AppResult<T> {
    if result.as_ref().is_err_and(|e| e.code == quarto::NOT_STARTED) {
        known.refresh();
    }
    result
}

/// As of the last lookup: at start, on request, and when its location changes.
#[tauri::command(rename_all = "snake_case")]
pub async fn quarto_status(state: State<'_, AppState>) -> AppResult<quarto::Status> {
    let known = Arc::clone(&state.quarto);
    blocking("quarto_failed", move || known.status()).await
}

/// For a Quarto installed after the app started.
#[tauri::command(rename_all = "snake_case")]
pub async fn recheck_quarto(state: State<'_, AppState>) -> AppResult<quarto::Status> {
    let known = Arc::clone(&state.quarto);
    blocking("quarto_failed", move || known.refresh()).await
}

/// `None` or an empty path clears it so the app looks again; returns the new status.
#[tauri::command(rename_all = "snake_case")]
pub async fn set_quarto_path(
    state: State<'_, AppState>,
    path: Option<String>,
) -> AppResult<quarto::Status> {
    let chosen = path.map(|p| p.trim().to_string()).filter(|p| !p.is_empty());
    {
        // Saved before it takes effect, so a failed save leaves the old location in use.
        let mut settings = locked(&state.settings);
        let mut updated = settings.clone();
        updated.quarto_path = chosen.clone();
        updated.save(&state.config_dir)?;
        *settings = updated;
    }
    let known = Arc::clone(&state.quarto);
    blocking("quarto_failed", move || known.set_setting(chosen)).await
}

/// The user's name, if set, is the author.
#[tauri::command(rename_all = "snake_case")]
pub async fn create_document(
    state: State<'_, AppState>,
    project_id: Uuid,
    title: String,
) -> AppResult<AssetRef> {
    require_quarto(&state).await?;
    let author = state.profile.current().name;
    documents::create(&*state.project(project_id)?, &title, author.as_deref(), &state.user())
}

/// Streams text to `on_event`; what was written is saved after the header however the draft ends.
#[tauri::command(rename_all = "snake_case")]
pub async fn draft_document(
    state: State<'_, AppState>,
    project_id: Uuid,
    asset_id: Uuid,
    conversation_id: Uuid,
    draft_id: Uuid,
    on_event: Channel<DraftEvent>,
) -> AppResult<()> {
    require_quarto(&state).await?;
    let model = state
        .settings()
        .ai
        .model()
        .ok_or_else(|| AppError::new("model_not_set", "Choose an AI model in Settings first."))?;
    let project = state.project(project_id)?;
    let title = conversations::title(&project, conversation_id)?;
    let material = overview::conversation_material(
        &project,
        &state.library.current(),
        conversation_id,
        HISTORY_BUDGET_CHARS,
    )?;
    if material.is_empty() {
        return Err(AppError::invalid_input("There are no messages to draft from yet."));
    }
    let header = documents::read(&project, asset_id)?;
    let runs = Arc::clone(&state.runs);
    let (body, ending) = blocking("draft_failed", move || {
        runs.draft(draft_id, model, title, material, DRAFT_IDLE, |event| {
            let _ = on_event.send(event.clone());
        })
    })
    .await?;
    documents::save_draft(&project, asset_id, &header, &body)?;
    ending.map_or(Ok(()), Err)
}

/// Stops the draft `draft_id`; `draft_document` then saves what was written.
#[tauri::command(rename_all = "snake_case")]
pub async fn stop_draft(state: State<'_, AppState>, draft_id: Uuid) -> AppResult<()> {
    state.runs.cancel_draft(draft_id);
    Ok(())
}

/// One SVG per page; Project files the text names are available to the render.
#[tauri::command(rename_all = "snake_case")]
pub async fn preview_document(
    state: State<'_, AppState>,
    project_id: Uuid,
    source: String,
) -> AppResult<Vec<String>> {
    let program = require_quarto(&state).await?;
    let project = state.project(project_id)?;
    let known = Arc::clone(&state.quarto);
    blocking("preview_failed", move || {
        looked_again(&known, quarto::preview_pages(&project, &program, &source))
    })
    .await?
}

/// A new PDF Asset named after the document.
#[tauri::command(rename_all = "snake_case")]
pub async fn export_document_pdf(
    state: State<'_, AppState>,
    project_id: Uuid,
    asset_id: Uuid,
) -> AppResult<AssetRef> {
    let program = require_quarto(&state).await?;
    let project = state.project(project_id)?;
    let name = assets::find(&project.lock(), asset_id)?.name;
    let source = documents::read(&project, asset_id)?;
    let rendered = Arc::clone(&project);
    let known = Arc::clone(&state.quarto);
    let pdf = blocking("export_failed", move || {
        looked_again(&known, quarto::export_pdf(&rendered, &program, &source))
    })
    .await??;
    documents::store_pdf(&project, asset_id, &name, &pdf, &state.user())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn read_document(
    state: State<'_, AppState>,
    project_id: Uuid,
    asset_id: Uuid,
) -> AppResult<documents::OpenedDocument> {
    documents::open(&*state.project(project_id)?, asset_id)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn save_document(
    state: State<'_, AppState>,
    project_id: Uuid,
    asset_id: Uuid,
    text: String,
    anchors: documents::Anchors,
) -> AppResult<()> {
    documents::save(&*state.project(project_id)?, asset_id, &text, &anchors)
}

/// Keeps the extension.
#[tauri::command(rename_all = "snake_case")]
pub async fn rename_asset(
    state: State<'_, AppState>,
    project_id: Uuid,
    asset_id: Uuid,
    name: String,
) -> AppResult<AssetRef> {
    assets::rename(&*state.project(project_id)?, asset_id, &name)
}

/// Adds a copy of the file `asset_id` named "<name> copy".
#[tauri::command(rename_all = "snake_case")]
pub async fn duplicate_asset(
    state: State<'_, AppState>,
    project_id: Uuid,
    asset_id: Uuid,
) -> AppResult<AssetRef> {
    assets::duplicate(&*state.project(project_id)?, asset_id, &state.user())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn delete_asset(
    state: State<'_, AppState>,
    project_id: Uuid,
    asset_id: Uuid,
) -> AppResult<()> {
    let project = state.project(project_id)?;
    for thread in comments::list(&project, asset_id)? {
        state.stop_replies(&project, thread.conversation_id)?;
    }
    assets::delete(&project, asset_id)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn clear_debug_records(state: State<'_, AppState>, project_id: Uuid) -> AppResult<()> {
    state.project(project_id)?.lock().clear_debug_records()
}

/// In the system's default app.
#[tauri::command(rename_all = "snake_case")]
pub async fn open_sidecar_log(app: AppHandle) -> AppResult<()> {
    let dir = app.path().app_log_dir().map_err(|e| AppError::storage(e.to_string()))?;
    let path = dir.join(LOG_FILE);
    if !path.exists() {
        return Err(AppError::not_found("No sidecar log yet."));
    }
    app.opener()
        .open_path(path.to_string_lossy(), None::<&str>)
        .map_err(|e| AppError::new("open_failed", e.to_string()))
}

/// `third-party.json` written by `scripts/third-party.mjs`; `None` in dev builds.
#[tauri::command(rename_all = "snake_case")]
pub async fn get_third_party(app: AppHandle) -> AppResult<Option<Value>> {
    let dir = app.path().resource_dir().map_err(|e| AppError::storage(e.to_string()))?;
    let path = dir.join("third-party.json");
    if !path.exists() {
        return Ok(None);
    }
    Ok(Some(serde_json::from_str(&std::fs::read_to_string(path)?)?))
}

/// In the order written; read when the debug block is expanded.
#[tauri::command(rename_all = "snake_case")]
pub async fn get_debug_records(
    state: State<'_, AppState>,
    project_id: Uuid,
    message_id: Uuid,
    kind: String,
) -> AppResult<Vec<Value>> {
    state.project(project_id)?.lock().debug_records(message_id, &kind)
}

/// In the system's file manager.
#[tauri::command(rename_all = "snake_case")]
pub async fn reveal_asset(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: Uuid,
    asset_id: Uuid,
) -> AppResult<()> {
    let path = assets::file_path(&*state.project(project_id)?, asset_id)?;
    app.opener()
        .reveal_item_in_dir(path)
        .map_err(|e| AppError::new("open_failed", e.to_string()))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn open_asset(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: Uuid,
    asset_id: Uuid,
) -> AppResult<()> {
    let path = assets::file_path(&*state.project(project_id)?, asset_id)?;
    app.opener()
        .open_path(path.to_string_lossy(), None::<&str>)
        .map_err(|e| AppError::new("open_failed", e.to_string()))
}

/// `csv` is already written; the file is named after `title` and added by the user.
#[tauri::command(rename_all = "snake_case")]
pub async fn save_table_csv(
    state: State<'_, AppState>,
    project_id: Uuid,
    title: String,
    csv: String,
) -> AppResult<AssetRef> {
    let project = state.project(project_id)?;
    let name = assets::table_file_name(&title);
    assets::import_bytes(&project, &name, "text/csv", csv.as_bytes(), &state.user())
}

/// On `start..end`, which reads `quote`; comments go through `send_message` on its Conversation.
#[tauri::command(rename_all = "snake_case")]
pub async fn create_thread(
    state: State<'_, AppState>,
    project_id: Uuid,
    asset_id: Uuid,
    start: u32,
    end: u32,
    quote: String,
) -> AppResult<comments::CommentThread> {
    comments::create(&*state.project(project_id)?, asset_id, (start, end), &quote)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn list_threads(
    state: State<'_, AppState>,
    project_id: Uuid,
    asset_id: Uuid,
) -> AppResult<Vec<comments::CommentThread>> {
    comments::list(&*state.project(project_id)?, asset_id)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn set_thread_resolved(
    state: State<'_, AppState>,
    project_id: Uuid,
    thread_id: Uuid,
    resolved: bool,
) -> AppResult<()> {
    comments::set_resolved(&*state.project(project_id)?, thread_id, resolved)
}

/// Stops its running reply first.
#[tauri::command(rename_all = "snake_case")]
pub async fn delete_thread(
    state: State<'_, AppState>,
    project_id: Uuid,
    thread_id: Uuid,
) -> AppResult<()> {
    let project = state.project(project_id)?;
    state.stop_replies(&project, thread_id)?;
    comments::delete(&project, thread_id)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn list_suggestions(
    state: State<'_, AppState>,
    project_id: Uuid,
    asset_id: Uuid,
) -> AppResult<Vec<suggestions::Suggestion>> {
    suggestions::list(&*state.project(project_id)?, asset_id)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn accept_suggestion(
    state: State<'_, AppState>,
    project_id: Uuid,
    suggestion_id: Uuid,
) -> AppResult<suggestions::Accepted> {
    suggestions::accept(&*state.project(project_id)?, suggestion_id)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn discard_suggestion(
    state: State<'_, AppState>,
    project_id: Uuid,
    suggestion_id: Uuid,
) -> AppResult<()> {
    suggestions::discard(&*state.project(project_id)?, suggestion_id)
}
