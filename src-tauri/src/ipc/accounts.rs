use std::sync::Arc;

use tauri::ipc::Channel;
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

use crate::accounts::ai2::Ai2Status;
use crate::accounts::models::{self, ModelInfo};
use crate::accounts::secrets::{self, KeychainSecrets, SecretSource};
use crate::accounts::settings::{AiSettings, CustomEndpoint};
use crate::accounts::user_profile::UserProfile;
use crate::error::{AppError, AppResult};
use crate::sidecar::link::{ApiFormat, SummaryKind};

use super::{AppState, blocking, model_wait};

const MODEL_TEST_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(60);

/// Keys themselves never leave the core.
#[derive(serde::Serialize)]
pub struct AiSettingsView {
    provider: String,
    model: String,
    custom: CustomEndpoint,
    saved_keys: Vec<String>,
    providers: Vec<secrets::AccountName>,
    accounts: Vec<secrets::AccountName>,
    threshold: f64,
    show_debug: bool,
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
        providers: secrets::providers(),
        accounts: secrets::key_accounts(),
        threshold: settings.routing.threshold,
        show_debug: settings.show_debug,
    })
}

#[tauri::command(rename_all = "snake_case")]
pub async fn list_models(
    provider: String,
    endpoint: String,
    api_format: ApiFormat,
) -> AppResult<Vec<ModelInfo>> {
    let ai = AiSettings::new(
        &provider,
        "",
        CustomEndpoint {
            endpoint,
            api_format,
        },
    )?;
    blocking("models_unavailable", move || {
        models::list(&ai.provider, &ai.custom, KeychainSecrets.get(&ai.provider))
    })
    .await?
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
    let model = AiSettings::new(
        &provider,
        &model,
        CustomEndpoint {
            endpoint,
            api_format,
        },
    )?
    .model()
    .ok_or_else(|| AppError::invalid_input("Type a model ID first."))?;
    let runs = Arc::clone(&state.runs);
    let wait = model_wait(&model, MODEL_TEST_TIMEOUT);
    blocking("summary_failed", move || {
        runs.summarize(model, String::new(), SummaryKind::Test, wait)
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
    let ai = AiSettings::new(
        &provider,
        &model,
        CustomEndpoint {
            endpoint,
            api_format,
        },
    )?;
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
    state.ai2.subscribe(Box::new(move |status| {
        on_status.send(status.clone()).is_ok()
    }));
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
        return Err(AppError::invalid_input(
            "The Ai2 account is managed by signing in and out.",
        ));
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
        return Err(AppError::invalid_input(
            "The Ai2 account is managed by signing in and out.",
        ));
    }
    KeychainSecrets::remove(&provider)?;
    if provider == secrets::TYPESAFE {
        state.routing.key_saved(false);
    }
    Ok(())
}
