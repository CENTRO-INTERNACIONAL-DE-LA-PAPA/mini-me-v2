use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Manager};
use uuid::Uuid;

use crate::accounts::settings::Settings;
use crate::accounts::telemetry_db;
use crate::accounts::telemetry_drain;
use crate::accounts::telemetry_sync::{self, RevokedBy, SyncError};
use crate::conversations::outbox;
use crate::projects::store::Project;
use crate::sync::locked;

use super::AppState;

impl AppState {
    /// Returns how long the service asked to be left alone for.
    fn drain_usage_data(&self) -> Option<Duration> {
        let settings = self.settings();
        if settings.admin_revoked() {
            return None;
        }
        let sharing = settings.share_usage_data;
        let Some(identity) = settings.telemetry_installation_id else {
            // One the app revoked itself waits for the sharing switch to go off and on.
            if sharing && settings.telemetry_revoked.is_none() {
                self.enroll(None);
            }
            return None;
        };
        // The keychain's credential proves only the identity being registered.
        if !telemetry_sync::credential_proves(identity, settings.telemetry_enrolling) {
            if sharing {
                self.enroll(Some(identity));
            }
            return None;
        }
        let service = telemetry_sync::Http::configured().ok()?;
        let token = match telemetry_sync::held_credential() {
            Ok(token) => token,
            Err(SyncError::CredentialLost) => {
                if sharing {
                    self.enroll(Some(identity));
                }
                return None;
            }
            Err(_) => return None,
        };
        let sender = telemetry_drain::Sender {
            service: &service,
            token: &token,
        };

        let projects: Vec<Arc<Project>> = locked(&self.open_projects).values().cloned().collect();
        for project in projects {
            let _ = outbox::discard_before(&project.lock().conn, settings.sharing_cutoff());
            let batch = telemetry_drain::batch(&project.lock().conn, project.id, identity);
            let Ok(batch) = batch else { continue };
            if batch.is_empty() {
                continue;
            }
            let rebuild = |operation_id| {
                telemetry_drain::rebuild(&project.lock().conn, project.id, identity, operation_id)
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
            let _ = telemetry_db::remove(&conn, &drained.settled);
            if let Some(wait) = self.stop_draining(&drained) {
                return wait;
            }
        }
        None
    }

    fn stop_draining(&self, drained: &telemetry_drain::Drained) -> Option<Option<Duration>> {
        match drained.revoked {
            Some(RevokedBy::Administrator) => {
                let _ = self.change_consent(|settings| {
                    settings.telemetry_revoked = Some(RevokedBy::Administrator)
                });
                Some(None)
            }
            Some(RevokedBy::Itself) => {
                let _ = self.change_consent(Settings::forget_identity);
                Some(None)
            }
            None => drained.retry_after.map(Some),
        }
    }

    /// Waits first: the state it needs is only managed once `init` has returned.
    pub(super) fn drain_periodically(app: &AppHandle) {
        loop {
            std::thread::sleep(DRAIN_EVERY);
            if let Some(state) = app.try_state::<AppState>()
                && let Some(wait) = state.drain_usage_data()
            {
                std::thread::sleep(wait.min(DRAIN_BACKOFF));
            }
        }
    }

    /// Registers in place of `replacing`, unless another registration already did.
    fn enroll(&self, replacing: Option<Uuid>) {
        let _one_at_a_time = locked(&self.enrolling);
        let settings = self.settings();
        if settings.telemetry_installation_id != replacing {
            return;
        }
        let channel = self.channel();
        let admin_revoked = settings.admin_revoked();
        let pending = settings.telemetry_enrolling;
        // Saved before its credential is minted, so every credential has a saved identity.
        let record_pending = |identity: Uuid| {
            self.updated_settings(|settings| settings.telemetry_enrolling = Some(identity))
                .map(drop)
                .map_err(|_| SyncError::Unrecorded)
        };
        let attempt = self.off_the_runtime(|service| {
            telemetry_sync::ensure_identity(
                service,
                pending,
                channel,
                admin_revoked,
                &record_pending,
            )
        });
        match attempt {
            Ok(attempt) => {
                *locked(&self.trouble) = attempt.confirmed.as_ref().err().and_then(Trouble::of);
                self.record_enrollment(attempt);
            }
            Err(error) => *locked(&self.trouble) = Trouble::of(&error),
        }
    }

    pub(super) fn sharing(&self, settings: &Settings) -> UsageSharing {
        UsageSharing {
            share_usage_data: settings.share_usage_data,
            unavailable: settings.admin_revoked(),
            identity: settings.telemetry_installation_id,
            // Read here, not remembered, so it still answers after a restart.
            trouble: telemetry_sync::Http::configured()
                .err()
                .as_ref()
                .and_then(Trouble::of)
                .or(*locked(&self.trouble)),
        }
    }

    fn record_enrollment(&self, attempt: telemetry_sync::Attempt) {
        let identity = attempt.installation_id;
        let _ = match attempt.confirmed {
            Ok(()) => self.change_consent(|settings| settings.enrolled(identity)),
            Err(SyncError::Revoked(by @ RevokedBy::Administrator)) => {
                self.change_consent(|settings| settings.telemetry_revoked = Some(by))
            }
            Err(SyncError::Revoked(RevokedBy::Itself)) => {
                self.change_consent(Settings::forget_identity)
            }
            Err(_) => return,
        };
    }
}

/// Also the retry backoff. Each request wakes the service's database, billed by the time awake.
const DRAIN_EVERY: Duration = Duration::from_secs(5 * 60);

/// Caps a `Retry-After`; a day matches the service's longest quota window.
const DRAIN_BACKOFF: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct UsageSharing {
    pub share_usage_data: bool,
    pub unavailable: bool,
    pub identity: Option<Uuid>,
    pub trouble: Option<Trouble>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Trouble {
    Unconfigured,
    Insecure,
    Keychain,
    Offline,
    Unwritable,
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
            SyncError::CredentialLost | SyncError::Revoked(_) | SyncError::AlreadyEnrolled => None,
        }
    }
}
