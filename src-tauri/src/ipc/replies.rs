use tauri::State;
use tauri::ipc::Channel;
use uuid::Uuid;

use crate::conversations;
use crate::error::{AppError, AppResult};
use crate::projects::approvals::{self, PausedApproval};
use crate::protocol::MessageStatus;
use crate::sidecar::SidecarState;
use crate::sidecar::runs::RunningReply;

use super::AppState;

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
    state
        .runs
        .answer_code_run(&project, message_id, component_id, approved)
}

/// Rejecting ends the reply with the output so far; every other answer resumes the run.
#[tauri::command(rename_all = "snake_case")]
pub async fn answer_approval(
    state: State<'_, AppState>,
    project_id: Uuid,
    message_id: Uuid,
    component_id: Uuid,
    answer: conversations::pauses::Answer,
) -> AppResult<()> {
    let project = state.project(project_id)?;
    // Checked first so the answer is not recorded when the run could not resume.
    conversations::pauses::paused_run(&project, message_id, component_id)?;
    if answer.resumes() && state.sidecar.status().state != SidecarState::Ready {
        return Err(AppError::new(
            "sidecar_unavailable",
            "Mini-Me cannot continue yet. Wait until it is ready, then approve again.",
        ));
    }
    let answered =
        conversations::pauses::answer_approval(&project, message_id, component_id, &answer)?;
    if answer.resumes() {
        let conversation_id = project
            .lock()
            .message_place(message_id)?
            .map(|(conversation, _)| conversation)
            .ok_or_else(|| AppError::not_found("Message not found"))?;
        let model = state.settings().ai.model();
        state.runs.resume(
            project,
            conversation_id,
            answered.paused,
            model,
            answered.output,
        );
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

/// Sends the whole list now and on every change.
#[tauri::command(rename_all = "snake_case")]
pub async fn subscribe_running_replies(
    state: State<'_, AppState>,
    on_change: Channel<Vec<RunningReply>>,
) -> AppResult<()> {
    state.runs.subscribe(Box::new(move |running| {
        on_change.send(running.to_vec()).is_ok()
    }));
    Ok(())
}
