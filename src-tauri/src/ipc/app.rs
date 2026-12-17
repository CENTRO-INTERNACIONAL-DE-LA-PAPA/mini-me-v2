use serde_json::Value;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;
use uuid::Uuid;

use crate::app::updates::UpdateStatus;
use crate::error::{AppError, AppResult};
use crate::sidecar::{LOG_FILE, SidecarStatus};

use super::{AppState, blocking};

#[tauri::command(rename_all = "snake_case")]
pub async fn subscribe_sidecar_status(
    state: State<'_, AppState>,
    on_status: Channel<SidecarStatus>,
) -> AppResult<()> {
    state.sidecar.subscribe(Box::new(move |status| {
        on_status.send(status.clone()).is_ok()
    }));
    Ok(())
}

/// `None` while Jev chooses; sent now and on every change.
#[tauri::command(rename_all = "snake_case")]
pub async fn subscribe_routing_warning(
    state: State<'_, AppState>,
    on_warning: Channel<Option<String>>,
) -> AppResult<()> {
    state.routing.subscribe(Box::new(move |warning| {
        on_warning.send(warning.map(str::to_string)).is_ok()
    }));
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
    state.updates.subscribe(Box::new(move |status| {
        on_status.send(status.clone()).is_ok()
    }));
    Ok(())
}

/// Stops the sidecar first; a failed install still restarts, on the old version.
#[tauri::command(rename_all = "snake_case")]
pub async fn restart_to_update(app: AppHandle, state: State<'_, AppState>) -> AppResult<()> {
    state.sidecar.shutdown();
    state.updates.install_pending();
    app.restart()
}

#[tauri::command(rename_all = "snake_case")]
pub async fn clear_debug_records(state: State<'_, AppState>, project_id: Uuid) -> AppResult<()> {
    state.project(project_id)?.lock().clear_debug_records()
}

/// In the system's default app.
#[tauri::command(rename_all = "snake_case")]
pub async fn open_sidecar_log(app: AppHandle) -> AppResult<()> {
    let dir = app
        .path()
        .app_log_dir()
        .map_err(|e| AppError::storage(e.to_string()))?;
    let path = dir.join(LOG_FILE);
    if !path.exists() {
        return Err(AppError::not_found("No sidecar log yet."));
    }
    app.opener()
        .open_path(path.to_string_lossy(), None::<&str>)
        .map_err(|e| AppError::new("open_failed", e.to_string()))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn save_file_as(app: AppHandle, name: String, bytes: Vec<u8>) -> AppResult<()> {
    let picked = blocking("storage", move || {
        app.dialog().file().set_file_name(name).blocking_save_file()
    })
    .await?;
    let Some(file) = picked else { return Ok(()) };
    let path = file
        .into_path()
        .map_err(|e| AppError::invalid_input(e.to_string()))?;
    Ok(std::fs::write(path, bytes)?)
}

/// `third-party.json` written by `scripts/third-party.mjs`; `None` in dev builds.
#[tauri::command(rename_all = "snake_case")]
pub async fn get_third_party(app: AppHandle) -> AppResult<Option<Value>> {
    let dir = app
        .path()
        .resource_dir()
        .map_err(|e| AppError::storage(e.to_string()))?;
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
    state
        .project(project_id)?
        .lock()
        .debug_records(message_id, &kind)
}
