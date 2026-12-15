//! App settings stored in the OS app-config directory, outside Mini-Me Data, so Project
//! folders stay self-contained.

use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::accounts::secrets::is_provider;
use crate::accounts::telemetry_sync::RevokedBy;
use crate::app::features::{self, FEATURES, FeatureFlag, StoredFlag};
use crate::error::{AppError, AppResult};
use crate::projects::paths::write_atomic;
use crate::protocol::{Origin, new_id, now_ms};
use crate::sidecar::link::{ApiFormat, CallModel};

const FILE_NAME: &str = "settings.json";
pub const DEFAULT_VERSION_LIMIT: u32 = 15;
pub const MIN_VERSION_LIMIT: u32 = 5;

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
    pub show_debug: bool,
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
    #[serde(default)]
    pub onboarding_done: bool,
    /// The feature flags added or switched, each with its switch.
    #[serde(default)]
    pub feature_flags: Vec<StoredFlag>,
    #[serde(default)]
    pub code_approval: CodeApproval,
    #[serde(default)]
    pub files: FilesSettings,
    #[serde(default = "sharing_by_default")]
    pub share_usage_data: bool,
    /// When sharing was last turned on, in Unix ms; anything queued earlier is never sent.
    #[serde(default)]
    pub sharing_since: Option<i64>,
    #[serde(default)]
    pub telemetry_installation_id: Option<Uuid>,
    /// Blocks enrolling. Only the app's own revocation clears, when sharing is turned on.
    #[serde(default)]
    pub telemetry_revoked: Option<RevokedBy>,
    /// An identity whose enrollment was never answered, registered again rather than replaced.
    #[serde(default)]
    pub telemetry_enrolling: Option<Uuid>,
}

fn sharing_by_default() -> bool {
    true
}

/// `share` decides a Conversation's `share_content` once, when it is created.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Consent {
    pub share: bool,
    pub telemetry_installation_id: Option<Uuid>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CodeApproval {
    #[default]
    Ask,
    Automatic,
}

fn default_version_limit() -> u32 {
    DEFAULT_VERSION_LIMIT
}

/// Settings for Project files and their version history.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FilesSettings {
    /// Undeleted versions a file reaches before Mini-Me asks what to keep; at least 5.
    #[serde(default = "default_version_limit")]
    pub version_limit: u32,
}

impl Default for FilesSettings {
    fn default() -> Self {
        Self {
            version_limit: DEFAULT_VERSION_LIMIT,
        }
    }
}

impl FilesSettings {
    pub fn version_limit(&self) -> u32 {
        self.version_limit.max(MIN_VERSION_LIMIT)
    }

    pub fn set_version_limit(&mut self, limit: u32) -> AppResult<()> {
        if limit < MIN_VERSION_LIMIT {
            return Err(AppError::invalid_input(format!(
                "The version limit must be at least {MIN_VERSION_LIMIT}."
            )));
        }
        self.version_limit = limit;
        Ok(())
    }
}

/// How Home looks.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct HomeSettings {
    /// Whether the Mini-Mes appear on Home on their own; a key sequence brings them anyway.
    #[serde(default)]
    pub show_mini_mes: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoutingSettings {
    /// Below this confidence in its choice, Jev's Mini-Me is replaced by the fallback Mini-Me
    /// and its reaction is left out; from 0 to 1.
    pub threshold: f64,
}

impl Default for RoutingSettings {
    fn default() -> Self {
        Self { threshold: 0.5 }
    }
}

impl RoutingSettings {
    /// Clamped to 0..=1; a value that is not finite is refused.
    pub fn set_threshold(&mut self, threshold: f64) -> AppResult<()> {
        if !threshold.is_finite() {
            return Err(AppError::invalid_input(
                "The threshold must be a number from 0 to 1.",
            ));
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
            return Err(AppError::invalid_input(format!(
                "Unknown provider {provider:?}."
            )));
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
        return Err(AppError::invalid_input(
            "Type the URL of the custom endpoint.",
        ));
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
            show_debug: false,
            home: HomeSettings::default(),
            developer_mode: None,
            quarto_path: None,
            last_seen_version: Some(version.to_string()),
            onboarding_done: false,
            feature_flags: Vec::new(),
            code_approval: CodeApproval::Ask,
            files: FilesSettings::default(),
            share_usage_data: true,
            sharing_since: None,
            telemetry_installation_id: None,
            telemetry_revoked: None,
            telemetry_enrolling: None,
        };
        settings.save(config_dir)?;
        Ok(settings)
    }

    /// Writes to a temporary file and renames it, so a crash never leaves a half-written file.
    pub fn save(&self, config_dir: &Path) -> AppResult<()> {
        std::fs::create_dir_all(config_dir)?;
        write_atomic(
            &config_dir.join(FILE_NAME),
            serde_json::to_string_pretty(self)?.as_bytes(),
        )?;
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

    pub fn feature_flags(&self, is_canary: bool) -> Vec<FeatureFlag> {
        features::listed(FEATURES, &self.feature_flags, is_canary)
    }

    pub fn active_features(&self, is_canary: bool) -> Vec<String> {
        let listed = self.feature_flags(is_canary).into_iter();
        listed.filter(|flag| flag.on).map(|flag| flag.id).collect()
    }

    /// Lists the flag `id` switched on, as entering its ID does.
    pub fn add_feature(&mut self, id: &str) {
        self.switch_feature(id, true);
    }

    /// Switches the flag `id`; in Mini-Me only a listed flag.
    pub fn set_feature(&mut self, id: &str, on: bool, is_canary: bool) {
        if is_canary || self.feature_flags.iter().any(|flag| flag.id == id) {
            self.switch_feature(id, on);
        }
    }

    fn switch_feature(&mut self, id: &str, on: bool) {
        match self.feature_flags.iter_mut().find(|flag| flag.id == id) {
            Some(flag) => flag.on = on,
            None => self.feature_flags.push(StoredFlag {
                id: id.to_string(),
                on,
            }),
        }
    }

    pub fn set_share_usage_data(&mut self, on: bool) {
        if on && !self.share_usage_data {
            self.sharing_since = Some(now_ms());
            if !self.admin_revoked() {
                self.telemetry_revoked = None;
            }
        }
        self.share_usage_data = on;
    }

    pub fn sharing_cutoff(&self) -> i64 {
        match (self.share_usage_data, self.sharing_since) {
            (true, Some(since)) => since,
            (true, None) => i64::MIN,
            (false, _) => i64::MAX,
        }
    }

    pub fn enrolled(&mut self, identity: Uuid) {
        self.telemetry_installation_id = Some(identity);
        self.telemetry_enrolling = None;
    }

    /// Nothing registers a fresh identity until the sharing switch goes off and on again.
    pub fn forget_identity(&mut self) {
        self.telemetry_installation_id = None;
        self.telemetry_enrolling = None;
        self.telemetry_revoked = Some(RevokedBy::Itself);
    }

    pub fn admin_revoked(&self) -> bool {
        self.telemetry_revoked == Some(RevokedBy::Administrator)
    }

    pub fn consent(&self) -> Consent {
        Consent {
            share: self.share_usage_data,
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
        assert!(settings.feature_flags.is_empty());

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
