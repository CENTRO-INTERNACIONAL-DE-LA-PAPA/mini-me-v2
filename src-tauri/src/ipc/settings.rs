use serde::Serialize;
use tauri::State;

use crate::accounts::settings::{CodeApproval, FilesSettings, HomeSettings, MIN_VERSION_LIMIT};
use crate::app::features::{self, FEATURES, FeatureFlag};
use crate::error::{AppError, AppResult};
use crate::sync::locked;

use super::AppState;
use super::usage_data::UsageSharing;

#[tauri::command(rename_all = "snake_case")]
pub async fn set_routing_threshold(state: State<'_, AppState>, threshold: f64) -> AppResult<()> {
    let mut settings = locked(&state.settings);
    settings.routing.set_threshold(threshold)?;
    settings.save(&state.config_dir)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn set_show_debug(state: State<'_, AppState>, show: bool) -> AppResult<()> {
    state.update_settings(|settings| settings.show_debug = show)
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
pub async fn get_onboarding_due(state: State<'_, AppState>) -> AppResult<bool> {
    Ok(!state.settings().onboarding_done)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn finish_onboarding(state: State<'_, AppState>) -> AppResult<()> {
    state.update_settings(|settings| settings.onboarding_done = true)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn get_developer_mode(state: State<'_, AppState>) -> AppResult<bool> {
    Ok(state.developer_mode())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn set_developer_mode(state: State<'_, AppState>, on: bool) -> AppResult<()> {
    state.update_settings(|settings| settings.developer_mode = Some(on))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn get_usage_sharing(state: State<'_, AppState>) -> AppResult<UsageSharing> {
    Ok(state.sharing(&state.settings()))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn set_share_usage_data(state: State<'_, AppState>, on: bool) -> AppResult<UsageSharing> {
    let settings = state.change_consent(|settings| settings.set_share_usage_data(on))?;
    Ok(state.sharing(&settings))
}

#[derive(serde::Serialize)]
pub struct FeatureFlags {
    flags: Vec<FeatureFlag>,
    entering_ids: bool,
}

#[tauri::command(rename_all = "snake_case")]
pub async fn list_feature_flags(state: State<'_, AppState>) -> AppResult<FeatureFlags> {
    Ok(FeatureFlags {
        flags: state.settings().feature_flags(state.is_canary),
        entering_ids: !state.is_canary,
    })
}

/// Fails with `wrong_id` when `id` is no flag's.
#[tauri::command(rename_all = "snake_case")]
pub async fn add_feature_flag(state: State<'_, AppState>, id: String) -> AppResult<()> {
    let feature = features::matching(FEATURES, &id)
        .ok_or_else(|| AppError::new("wrong_id", "This ID doesn't match any feature flag."))?;
    state.change_features(|settings| settings.add_feature(feature.id))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn set_feature_flag(state: State<'_, AppState>, id: String, on: bool) -> AppResult<()> {
    let is_canary = state.is_canary;
    state.change_features(|settings| settings.set_feature(&id, on, is_canary))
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
pub async fn set_code_approval(
    state: State<'_, AppState>,
    approval: CodeApproval,
) -> AppResult<()> {
    state.update_settings(|settings| settings.code_approval = approval)?;
    state.runs.set_code_approval(approval);
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
pub struct FilesSettingsView {
    version_limit: u32,
    min_version_limit: u32,
}

impl From<FilesSettings> for FilesSettingsView {
    fn from(files: FilesSettings) -> Self {
        Self {
            version_limit: files.version_limit(),
            min_version_limit: MIN_VERSION_LIMIT,
        }
    }
}

#[tauri::command(rename_all = "snake_case")]
pub async fn get_files_settings(state: State<'_, AppState>) -> AppResult<FilesSettingsView> {
    Ok(state.settings().files.into())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn set_version_limit(
    state: State<'_, AppState>,
    limit: u32,
) -> AppResult<FilesSettingsView> {
    let mut settings = locked(&state.settings);
    settings.files.set_version_limit(limit)?;
    settings.save(&state.config_dir)?;
    Ok(settings.files.into())
}
