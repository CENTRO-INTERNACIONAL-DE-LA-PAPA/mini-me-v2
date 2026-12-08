//! App settings stored in the OS app-config directory, outside Mini-Me Data, so Project
//! folders stay self-contained.

use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::accounts::secrets::is_provider;
use crate::app::features::{self, FEATURES, Feature};
use crate::error::{AppError, AppResult};
use crate::projects::paths::write_atomic;
use crate::protocol::{Origin, new_id};
use crate::sidecar::link::{ApiFormat, CallModel, DebugParts};

const FILE_NAME: &str = "settings.json";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub installation_id: Uuid,
    pub user_id: Uuid,
    /// Project ID → last time it was opened (Unix ms).
    #[serde(default)]
    pub recent_projects: HashMap<Uuid, i64>,
    #[serde(default)]
    pub ai: AiSettings,
    #[serde(default)]
    pub routing: RoutingSettings,
    #[serde(default)]
    pub debug: DebugSettings,
    #[serde(default)]
    pub home: HomeSettings,
    /// Shows developer options; while unset it follows the app (on in Mini-Me Canary, off in
    /// Mini-Me).
    #[serde(default)]
    pub developer_mode: Option<bool>,
    /// The Quarto program the user chose in Settings; when unset, the app looks for one.
    #[serde(default)]
    pub quarto_path: Option<String>,
    /// The version whose What's new was last shown, or that ran when settings were created; none
    /// shows What's new on the next launch.
    #[serde(default)]
    pub last_seen_version: Option<String>,
    /// The feature flags whose ID was entered, which are on in Mini-Me.
    #[serde(default)]
    pub unlocked_features: Vec<String>,
    /// The feature flags turned off, which stay off in Mini-Me Canary until their ID is entered.
    #[serde(default)]
    pub locked_features: Vec<String>,
    #[serde(default)]
    pub code_approval: CodeApproval,
    /// Whether a Conversation created from now on shares its title and message text. Usage
    /// metrics are always shared; a Conversation keeps the value this had when it was created.
    #[serde(default)]
    pub share_conversation_history: bool,
    /// The telemetry identity usage data is shared under; none until the app has enrolled.
    #[serde(default)]
    pub telemetry_installation_id: Option<Uuid>,
    /// The service revoked this installation administratively. While it stands, nothing ever
    /// enrolls a fresh identity.
    #[serde(default)]
    pub telemetry_admin_revoked: bool,
    /// The service reported this installation's identity as revoked by the app itself. While it
    /// stands, nothing enrolls a fresh identity on its own: turning the history switch off and on
    /// again is the explicit action that clears it.
    #[serde(default)]
    pub telemetry_self_revoked: bool,
    /// An identity minted for an enrollment whose answer never arrived. Registering it again is
    /// idempotent for the credential still in the keychain, so it is kept and retried rather than
    /// replaced -- a second identity would strand whatever the first request did reach.
    #[serde(default)]
    pub telemetry_enrolling: Option<Uuid>,
}

/// What an open Project needs to know about sharing, kept in step with `Settings` by the consent
/// IPC handlers. `share_history` is read once per Conversation, when it is created, and decides
/// that Conversation's `share_content` for good; the identity is read wherever a sync operation
/// is queued.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Consent {
    pub share_history: bool,
    pub telemetry_installation_id: Option<Uuid>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CodeApproval {
    #[default]
    Ask,
    Automatic,
}

/// How Home looks.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct HomeSettings {
    /// Whether the Mini-Mes appear on Home on their own; a key sequence brings them anyway.
    #[serde(default)]
    pub show_mini_mes: bool,
}

/// Which parts of each reply's debug records the Developer page shows. Model call details and
/// tool calls are stored for every reply whatever these say; what the AI read is stored only
/// while its switch and Developer mode are on, because it holds the whole prompt of every step.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct DebugSettings {
    #[serde(default)]
    pub reply_input: bool,
    #[serde(default)]
    pub reply_details: bool,
    #[serde(default)]
    pub reply_tools: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoutingSettings {
    /// Below this confidence in its choice, Jev's Mini-Me is replaced by the fallback Mini-Me
    /// and its reaction is left out; from 0 to 1.
    pub threshold: f64,
    /// A developer aid: show Jev's answers under each message.
    #[serde(default)]
    pub show_answers: bool,
    /// A developer aid: show what was sent to Jev under each message.
    #[serde(default)]
    pub show_asked: bool,
}

impl Default for RoutingSettings {
    fn default() -> Self {
        Self {
            threshold: 0.5,
            show_answers: false,
            show_asked: false,
        }
    }
}

impl RoutingSettings {
    /// Clamped to 0..=1; a value that is not finite is refused.
    pub fn set_threshold(&mut self, threshold: f64) -> AppResult<()> {
        if !threshold.is_finite() {
            return Err(AppError::invalid_input("The threshold must be a number from 0 to 1."));
        }
        self.threshold = threshold.clamp(0.0, 1.0);
        Ok(())
    }
}

/// The provider and model every AI Trait call uses. API keys are not here: they live in the
/// OS keychain.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiSettings {
    pub provider: String,
    /// Empty until the user types a model ID.
    pub model: String,
    /// Kept while another provider is chosen.
    #[serde(default)]
    pub custom: CustomEndpoint,
}

impl Default for AiSettings {
    fn default() -> Self {
        Self {
            provider: "openai".to_string(),
            model: String::new(),
            custom: CustomEndpoint::default(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomEndpoint {
    pub endpoint: String,
    pub api_format: ApiFormat,
}

impl AiSettings {
    /// Refuses `custom` without an http(s) endpoint; for other providers `custom` is kept unchecked.
    pub fn new(provider: &str, model: &str, custom: CustomEndpoint) -> AppResult<Self> {
        if !is_provider(provider) {
            return Err(AppError::invalid_input(format!("Unknown provider {provider:?}.")));
        }
        let custom = CustomEndpoint {
            endpoint: custom.endpoint.trim().to_string(),
            ..custom
        };
        if provider == "custom" {
            check_endpoint(&custom.endpoint)?;
        }
        Ok(Self {
            provider: provider.to_string(),
            model: model.trim().to_string(),
            custom,
        })
    }

    /// The model for AI Trait calls, or `None` while no model is set.
    pub fn model(&self) -> Option<CallModel> {
        let custom = (self.provider == "custom").then_some(&self.custom);
        (!self.model.is_empty()).then(|| CallModel {
            provider: self.provider.clone(),
            model: self.model.clone(),
            endpoint: custom.map(|c| c.endpoint.clone()),
            api_format: custom.map(|c| c.api_format),
        })
    }
}

fn check_endpoint(endpoint: &str) -> AppResult<()> {
    if endpoint.is_empty() {
        return Err(AppError::invalid_input("Type the URL of the custom endpoint."));
    }
    let is_web_address = reqwest::Url::parse(endpoint).is_ok_and(|url| {
        matches!(url.scheme(), "http" | "https") && url.host_str().is_some_and(|h| !h.is_empty())
    });
    if !is_web_address {
        return Err(AppError::invalid_input(
            "The endpoint must start with http:// or https://, such as http://localhost:1234/v1.",
        ));
    }
    Ok(())
}

impl Settings {
    /// Creates settings with fresh IDs on first launch, recording `version` as shown: a new install
    /// has nothing to announce.
    pub fn load_or_create(config_dir: &Path, version: &str) -> AppResult<Self> {
        let path = config_dir.join(FILE_NAME);
        if path.exists() {
            let raw = std::fs::read_to_string(&path)?;
            return Ok(serde_json::from_str(&raw)?);
        }
        let settings = Settings {
            installation_id: new_id(),
            user_id: new_id(),
            recent_projects: HashMap::new(),
            ai: AiSettings::default(),
            routing: RoutingSettings::default(),
            debug: DebugSettings::default(),
            home: HomeSettings::default(),
            developer_mode: None,
            quarto_path: None,
            last_seen_version: Some(version.to_string()),
            unlocked_features: Vec::new(),
            locked_features: Vec::new(),
            code_approval: CodeApproval::Ask,
            share_conversation_history: false,
            telemetry_installation_id: None,
            telemetry_admin_revoked: false,
            telemetry_self_revoked: false,
            telemetry_enrolling: None,
        };
        settings.save(config_dir)?;
        Ok(settings)
    }

    /// Writes to a temporary file and renames it, so a crash never leaves a half-written file.
    pub fn save(&self, config_dir: &Path) -> AppResult<()> {
        std::fs::create_dir_all(config_dir)?;
        write_atomic(&config_dir.join(FILE_NAME), serde_json::to_string_pretty(self)?.as_bytes())?;
        Ok(())
    }

    /// Whether to open What's new for the running `version`: it is not the version last shown,
    /// and this is not Mini-Me Canary. Records `version` as shown, so the caller saves.
    pub fn take_whats_new(&mut self, version: &str, is_canary: bool) -> bool {
        if is_canary || self.last_seen_version.as_deref() == Some(version) {
            return false;
        }
        self.last_seen_version = Some(version.to_string());
        true
    }

    pub fn developer_mode(&self, is_canary: bool) -> bool {
        self.developer_mode.unwrap_or(is_canary)
    }

    /// What every reply's debug records hold: details and tool calls always, the prompt only
    /// while its switch and Developer mode are on.
    pub fn reply_debug(&self, is_canary: bool) -> DebugParts {
        DebugParts {
            input: self.developer_mode(is_canary) && self.debug.reply_input,
            details: true,
            tools: true,
        }
    }

    pub fn active_features(&self, is_canary: bool) -> Vec<&'static Feature> {
        features::active(FEATURES, &self.unlocked_features, &self.locked_features, is_canary)
    }

    /// Records the flag `id` as on, as entering its ID does.
    pub fn unlock_feature(&mut self, id: &str) {
        self.locked_features.retain(|locked| locked != id);
        if !self.unlocked_features.iter().any(|unlocked| unlocked == id) {
            self.unlocked_features.push(id.to_string());
        }
    }

    /// Records the flag `id` as off, so only its ID turns it on again.
    pub fn lock_feature(&mut self, id: &str) {
        self.unlocked_features.retain(|unlocked| unlocked != id);
        if !self.locked_features.iter().any(|locked| locked == id) {
            self.locked_features.push(id.to_string());
        }
    }

    /// The off-to-on transition is the explicit action that lets sharing resume after the app's
    /// own revocation.
    pub fn set_share_history(&mut self, on: bool) {
        if on && !self.share_conversation_history {
            self.telemetry_self_revoked = false;
        }
        self.share_conversation_history = on;
    }

    /// Records the identity sharing now runs under.
    pub fn enrolled(&mut self, identity: Uuid) {
        self.telemetry_installation_id = Some(identity);
        self.telemetry_enrolling = None;
    }

    /// Drops an identity the service holds as revoked by the app itself, and remembers that it
    /// did: nothing registers a fresh one until the user turns the history switch off and on
    /// again. Everything queued under the dropped identity stays stamped with it and is never
    /// re-sent.
    pub fn forget_identity(&mut self) {
        self.telemetry_installation_id = None;
        self.telemetry_enrolling = None;
        self.telemetry_self_revoked = true;
    }

    pub fn consent(&self) -> Consent {
        Consent {
            share_history: self.share_conversation_history,
            telemetry_installation_id: self.telemetry_installation_id,
        }
    }

    pub fn origin(&self) -> Origin {
        Origin {
            installation_id: self.installation_id,
            user_id: self.user_id,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_and_recent_projects_are_kept_across_loads() {
        let dir = tempfile::tempdir().unwrap();
        let mut first = Settings::load_or_create(dir.path(), "0.5.2").unwrap();
        let project = new_id();
        first.recent_projects.insert(project, 42);
        first.save(dir.path()).unwrap();
        let second = Settings::load_or_create(dir.path(), "0.5.2").unwrap();
        assert_eq!(first.installation_id, second.installation_id);
        assert_eq!(first.user_id, second.user_id);
        assert_eq!(second.recent_projects.get(&project), Some(&42));
    }

    #[test]
    fn settings_without_ai_load_with_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let old = r#"{ "installation_id": "0199d0a0-0000-7000-8000-0000000000e1",
                      "user_id": "0199d0a0-0000-7000-8000-0000000000e2" }"#;
        std::fs::write(dir.path().join(FILE_NAME), old).unwrap();
        let settings = Settings::load_or_create(dir.path(), "0.5.2").unwrap();
        assert_eq!(settings.ai, AiSettings::default());
        assert_eq!(settings.routing, RoutingSettings::default());
        assert!(!settings.home.show_mini_mes);
        assert!(!settings.developer_mode(false));
        assert!(settings.developer_mode(true));
        assert_eq!(settings.ai.model(), None);
        assert!(settings.unlocked_features.is_empty() && settings.locked_features.is_empty());
        assert_eq!(
            settings.consent(),
            Consent::default(),
            "no Conversation shares its text, and nothing has enrolled, in a file written before \
             the switch existed"
        );
        assert!(!settings.telemetry_admin_revoked);

        let without_custom = r#"{ "installation_id": "0199d0a0-0000-7000-8000-0000000000e1",
                                  "user_id": "0199d0a0-0000-7000-8000-0000000000e2",
                                  "ai": { "provider": "google", "model": "g" } }"#;
        std::fs::write(dir.path().join(FILE_NAME), without_custom).unwrap();
        let settings = Settings::load_or_create(dir.path(), "0.5.2").unwrap();
        assert_eq!(settings.ai.custom, CustomEndpoint::default());
    }

    #[test]
    fn the_model_is_saved_without_any_key() {
        let dir = tempfile::tempdir().unwrap();
        let mut settings = Settings::load_or_create(dir.path(), "0.5.2").unwrap();
        settings.ai =
            AiSettings::new("anthropic", "  example-model ", CustomEndpoint::default()).unwrap();
        settings.save(dir.path()).unwrap();
        let saved = std::fs::read_to_string(dir.path().join(FILE_NAME)).unwrap();
        assert!(!saved.to_lowercase().contains("key"));
        let loaded = Settings::load_or_create(dir.path(), "0.5.2").unwrap();
        assert_eq!(
            loaded.ai.model(),
            Some(CallModel {
                provider: "anthropic".into(),
                model: "example-model".into(),
                ..Default::default()
            })
        );
        assert!(AiSettings::new("dummy", "m", CustomEndpoint::default()).is_err());
    }
}
