use std::sync::Arc;
use std::time::Duration;

use tauri::State;
use uuid::Uuid;

use crate::accounts::telemetry_db;
use crate::conversations::history::HISTORY_BUDGET_CHARS;
use crate::conversations::outbox;
use crate::conversations::{self};
use crate::error::{AppError, AppResult};
use crate::projects::overview;
use crate::projects::project_activity::{self, ProjectActivity};
use crate::projects::{self, ProjectSummary};
use crate::protocol::now_ms;
use crate::sidecar::link::SummaryKind;
use crate::sidecar::runs::CANCEL_TIMEOUT;
use crate::sync::locked;

use super::{AppState, blocking, model_wait};

/// Whole Conversations, newest first, up to four times one call's history.
const SUMMARY_BUDGET_CHARS: usize = HISTORY_BUDGET_CHARS * 4;

/// How long a summary may take; long material can keep the model writing for a while.
const SUMMARY_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(120);

#[tauri::command(rename_all = "snake_case")]
pub async fn list_projects(state: State<'_, AppState>) -> AppResult<Vec<ProjectSummary>> {
    projects::list(&state.data_root, &state.settings().recent_projects)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn create_project(state: State<'_, AppState>, name: String) -> AppResult<ProjectSummary> {
    projects::create(&state.data_root, &name)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn open_project(
    state: State<'_, AppState>,
    project_id: Uuid,
) -> AppResult<ProjectSummary> {
    let summary = state.find_summary(project_id)?;
    state.project(project_id)?;
    state.update_settings(|settings| {
        settings.recent_projects.insert(project_id, now_ms());
    })?;
    Ok(summary)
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
    // Shared conversations, not only queued deletions: an acknowledged operation leaves no row.
    let owed = outbox::owed_deletes(&project.lock().conn)?;
    drop(project);
    // Kept before the folder goes, sendable only once it is gone: a tombstone is permanent.
    if !owed.is_empty() {
        telemetry_db::keep(
            &telemetry_db::open(&state.config_dir)?,
            &summary.folder,
            &owed,
        )?;
    }
    if let Err(not_deleted) = projects::delete(&summary.folder) {
        if projects::is_whole(&summary.folder) {
            let _ = telemetry_db::open(&state.config_dir)
                .and_then(|conn| telemetry_db::forget(&conn, &summary.folder));
        }
        return Err(not_deleted);
    }
    state.update_settings(|settings| {
        settings.recent_projects.remove(&project_id);
    })
}

/// What Home's Project cards show beyond each Project's name.
#[tauri::command(rename_all = "snake_case")]
pub async fn list_project_activity(state: State<'_, AppState>) -> AppResult<Vec<ProjectActivity>> {
    project_activity::list(&state.data_root)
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
    let model =
        state.settings().ai.model().ok_or_else(|| {
            AppError::new("model_not_set", "Choose an AI model in Settings first.")
        })?;
    let material =
        overview::summary_material(&project, &state.library.current(), SUMMARY_BUDGET_CHARS)?;
    if material.is_empty() {
        return Err(AppError::invalid_input(
            "There are no messages to summarise yet.",
        ));
    }
    let runs = Arc::clone(&state.runs);
    let wait = model_wait(&model, SUMMARY_TIMEOUT);
    let text = blocking("summary_failed", move || {
        runs.summarize(model, material, SummaryKind::Overview, wait)
    })
    .await??;
    overview::save_summary(&project, &text, now_ms())?;
    overview::overview(&project)
}
