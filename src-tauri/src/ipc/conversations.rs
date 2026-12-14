use std::sync::Arc;

use tauri::State;
use tauri::ipc::Channel;
use uuid::Uuid;

use crate::conversations::{self, ConversationSummary};

use crate::conversations::replies::SendMessageInput;
use crate::error::{AppError, AppResult};
use crate::projects::store::EventSink;
use crate::protocol::{Event, Message, OpenedConversation};
use crate::sidecar::SidecarState;
use crate::sidecar::link::SummaryKind;
use crate::sidecar::routing::{REACTION_CHANCE, ROUTE_TIMEOUT};
use crate::sidecar::runs::{self, RouteSettings};
use crate::sync::locked;

use super::{AppState, blocking, model_wait};

/// How long naming a Conversation may take; its title is a few words.
const TITLE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

struct ChannelSink(Channel<Vec<Event>>);

impl EventSink for ChannelSink {
    fn send(&self, events: &[Event]) -> bool {
        self.0.send(events.to_vec()).is_ok()
    }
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
    let wait = model_wait(&model, TITLE_TIMEOUT);
    let written = blocking("title_failed", move || {
        runs.summarize(model, material, SummaryKind::Title, wait)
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
