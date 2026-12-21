use std::path::PathBuf;
use std::sync::Arc;

use tauri::State;
use tauri::ipc::Channel;
use uuid::Uuid;

use crate::conversations;
use crate::conversations::history::HISTORY_BUDGET_CHARS;
use crate::documents;
use crate::documents::comments;
use crate::documents::quarto;
use crate::documents::suggestions;
use crate::documents::templates;
use crate::error::{AppError, AppResult};
use crate::projects::assets;
use crate::projects::overview;
use crate::protocol::AssetRef;
use crate::sidecar::runs::asks::DraftEvent;
use crate::sync::locked;

use super::{AppState, blocking, model_wait};

/// How long a draft may go without new text before it is stopped.
const DRAFT_IDLE: std::time::Duration = std::time::Duration::from_secs(90);

/// From the last lookup; the error says why document work is blocked.
async fn require_quarto(state: &AppState) -> AppResult<PathBuf> {
    let known = Arc::clone(&state.quarto);
    blocking("quarto_failed", move || known.require()).await?
}

/// Looks Quarto up again when a render could not start it, so the notice shows; returns `result`.
fn looked_again<T>(known: &quarto::Known, result: AppResult<T>) -> AppResult<T> {
    if result
        .as_ref()
        .is_err_and(|e| e.code == quarto::NOT_STARTED)
    {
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

#[tauri::command(rename_all = "snake_case")]
pub async fn list_document_templates(
    state: State<'_, AppState>,
) -> AppResult<Vec<templates::TemplateInfo>> {
    templates::list(&state.templates)
}

/// The user's name, if set, is the author; a `template` gives the format, and the body `with_body`.
#[tauri::command(rename_all = "snake_case")]
pub async fn create_document(
    state: State<'_, AppState>,
    project_id: Uuid,
    title: String,
    template: Option<String>,
    with_body: bool,
) -> AppResult<AssetRef> {
    require_quarto(&state).await?;
    let author = state.profile.current().name;
    let template = template
        .map(|id| templates::read(&state.templates, &id))
        .transpose()?;
    documents::create(
        &*state.project(project_id)?,
        &title,
        author.as_deref(),
        template
            .as_ref()
            .filter(|_| with_body)
            .map_or("", |t| t.body.as_str()),
        template.as_ref().map(|t| t.format.as_str()),
        &state.user(),
    )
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
    let model =
        state.settings().ai.model().ok_or_else(|| {
            AppError::new("model_not_set", "Choose an AI model in Settings first.")
        })?;
    let project = state.project(project_id)?;
    let title = conversations::title(&project, conversation_id)?;
    let material = overview::conversation_material(
        &project,
        &state.library.current(),
        conversation_id,
        HISTORY_BUDGET_CHARS,
    )?;
    if material.is_empty() {
        return Err(AppError::invalid_input(
            "There are no messages to draft from yet.",
        ));
    }
    let header = documents::read(&project, asset_id)?;
    let runs = Arc::clone(&state.runs);
    let idle = model_wait(&model, DRAFT_IDLE);
    let (body, ending) = blocking("draft_failed", move || {
        runs.draft(draft_id, model, title, material, idle, |event| {
            let _ = on_event.send(event.clone());
        })
    })
    .await?;
    documents::save_draft(&project, asset_id, &header, &body, &state.user())?;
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
    documents::keep_references(&project, &source, &state.user())?;
    let layout = templates::layout_of(&state.templates, &source);
    let known = Arc::clone(&state.quarto);
    blocking("preview_failed", move || {
        let pages = quarto::preview_pages(&project, &program, &source, layout.as_ref());
        looked_again(&known, pages)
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
    documents::record_version(&project, asset_id, &state.user())?;
    documents::keep_references(&project, &source, &state.user())?;
    let rendered = Arc::clone(&project);
    let layout = templates::layout_of(&state.templates, &source);
    let known = Arc::clone(&state.quarto);
    let pdf = blocking("export_failed", move || {
        let pdf = quarto::export_pdf(&rendered, &program, &source, layout.as_ref());
        looked_again(&known, pdf)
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
    let project = state.project(project_id)?;
    blocking("storage", move || documents::open(&project, asset_id)).await?
}

#[tauri::command(rename_all = "snake_case")]
pub async fn save_document(
    state: State<'_, AppState>,
    project_id: Uuid,
    asset_id: Uuid,
    text: String,
    anchors: documents::Anchors,
    record_version: bool,
) -> AppResult<()> {
    let project = state.project(project_id)?;
    if record_version {
        let user = state.user();
        return blocking("storage", move || {
            documents::save_version(&project, asset_id, &text, &anchors, &user)
        })
        .await?;
    }
    documents::save(&project, asset_id, &text, &anchors)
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
    suggestions::accept(&*state.project(project_id)?, suggestion_id, &state.user())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn discard_suggestion(
    state: State<'_, AppState>,
    project_id: Uuid,
    suggestion_id: Uuid,
) -> AppResult<()> {
    suggestions::discard(&*state.project(project_id)?, suggestion_id)
}
