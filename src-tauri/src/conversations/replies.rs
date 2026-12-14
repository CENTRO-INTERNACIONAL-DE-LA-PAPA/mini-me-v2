use std::collections::HashSet;

use rusqlite::params;
use serde::Deserialize;
use uuid::Uuid;

use crate::conversations::outbox::{self, Entity};
use crate::conversations::usage;
use crate::error::{AppError, AppResult};
use crate::projects::assets;
use crate::projects::store::reads::MessageAt;
use crate::projects::store::{Project, ProjectState};
use crate::protocol::{
    Author, AuthorKind, ErrorInfo, EventKind, LogicEntry, LogicKind, Message, MessageStatus,
    TextComponent, TextComponentKind,
};
use crate::sidecar::link::RunFile;

pub const INTERRUPTED: &str = "interrupted";

const MAX_EMOJI_CHARS: usize = 16;

pub const MAX_LOGIC_CHARS: usize = 2000;

#[derive(Debug, Clone, Deserialize)]
pub struct SendMessageInput {
    pub content: String,
    #[serde(default)]
    pub attachments: Vec<Uuid>,
    #[serde(default)]
    pub text_components: Vec<TextComponent>,
}

fn validate_text_components(
    state: &ProjectState,
    content: &str,
    components: &[TextComponent],
) -> AppResult<()> {
    let length = content.encode_utf16().count() as u32;
    for component in components {
        if component.start >= component.end || component.end > length {
            return Err(AppError::invalid_input(
                "A reference points outside the message text.",
            ));
        }
        if component.label.trim().is_empty() {
            return Err(AppError::invalid_input("A reference has no label."));
        }
        match component.kind {
            TextComponentKind::Asset => {
                assets::find(state, component.id)?;
            }
            // Mini-Mes are not Project data; `routing::send` checks mentions against the
            // library before the message gets here.
            TextComponentKind::MiniMe => {}
        }
    }
    Ok(())
}

/// Fails with `reply_in_progress` while a reply in the Conversation is streaming or paused.
pub fn send_message(
    project: &Project,
    conversation_id: Uuid,
    input: SendMessageInput,
    user_id: Uuid,
) -> AppResult<Message> {
    if input.content.trim().is_empty() {
        return Err(AppError::invalid_input("A message cannot be empty."));
    }
    let mut state = project.lock();
    state.require_conversation(conversation_id)?;
    let in_progress = [MessageStatus::Streaming, MessageStatus::Paused];
    if !state
        .messages_with_status(&in_progress, Some(conversation_id))?
        .is_empty()
    {
        return Err(AppError::new(
            "reply_in_progress",
            "Wait for the current reply to finish, or stop it, before sending another message.",
        ));
    }
    let attachments = input
        .attachments
        .iter()
        .map(|id| assets::find(&state, *id))
        .collect::<AppResult<Vec<_>>>()?;
    validate_text_components(&state, &input.content, &input.text_components)?;

    let author = Author {
        kind: AuthorKind::User,
        id: user_id.to_string(),
    };
    let message = Message {
        attachments,
        text_components: input.text_components,
        ..Message::new(author, input.content, MessageStatus::Complete, None)
    };
    create_message(&mut state, conversation_id, message)
}

/// Stores `kind` as an event of the reply `message_id`, which must still be streaming.
pub(super) fn reply_event(project: &Project, message_id: Uuid, kind: EventKind) -> AppResult<()> {
    let mut state = project.lock();
    let conversation = streaming_reply(&state, message_id)?;
    state.persist(conversation, kind)?;
    Ok(())
}

/// The reply's Conversation; `reply_finished` unless the reply is still streaming.
pub(super) fn streaming_reply(state: &ProjectState, message_id: Uuid) -> AppResult<Uuid> {
    match state.message_place(message_id)? {
        Some((conversation, MessageStatus::Streaming)) => Ok(conversation),
        Some(_) => Err(AppError::new(
            "reply_finished",
            "This reply has already finished.",
        )),
        None => Err(AppError::not_found("Message not found")),
    }
}

/// Starts a reply to `reply_to`: an empty message with status `streaming`.
pub fn start_reply(
    project: &Project,
    conversation_id: Uuid,
    reply_to: Uuid,
    author: Author,
) -> AppResult<Uuid> {
    let message = Message::new(
        author,
        String::new(),
        MessageStatus::Streaming,
        Some(reply_to),
    );
    let id = message.id;
    project
        .lock()
        .persist(conversation_id, EventKind::MessageCreated { message })?;
    Ok(id)
}

pub fn append_delta(project: &Project, message_id: Uuid, text: &str) -> AppResult<()> {
    reply_event(
        project,
        message_id,
        EventKind::MessageDelta {
            message_id,
            text: text.to_string(),
        },
    )
}

/// Records that a Step of a streaming reply's Workflow started.
pub fn append_step_started(
    project: &Project,
    message_id: Uuid,
    step_id: &str,
    step_type: &str,
    name: &str,
) -> AppResult<()> {
    let kind = EventKind::StepStarted {
        message_id,
        step_id: step_id.to_string(),
        step_type: step_type.to_string(),
        name: name.to_string(),
    };
    reply_event(project, message_id, kind)
}

pub fn append_step_completed(
    project: &Project,
    message_id: Uuid,
    step_id: &str,
    output: Option<String>,
) -> AppResult<()> {
    let kind = EventKind::StepCompleted {
        message_id,
        step_id: step_id.to_string(),
        output,
    };
    reply_event(project, message_id, kind)
}

/// A logic entry before the core bounds its text, resolves its Step and filters `component_ids`.
pub struct NewLogicEntry {
    pub kind: LogicKind,
    pub text: String,
    pub correction: Option<String>,
    pub component_ids: Vec<Uuid>,
}

/// Appends a logic entry to a streaming reply; ignores blank text and drops foreign component IDs.
pub fn append_logic(
    project: &Project,
    message_id: Uuid,
    step_id: Option<&str>,
    entry: NewLogicEntry,
) -> AppResult<()> {
    let text: String = entry.text.trim().chars().take(MAX_LOGIC_CHARS).collect();
    let mut state = project.lock();
    let conversation = streaming_reply(&state, message_id)?;
    if text.is_empty() {
        return Ok(());
    }
    // Keep trailing space in `correction` so pre-filling the composer leaves room to type.
    let correction = entry
        .correction
        .filter(|c| !c.trim().is_empty())
        .map(|c| c.chars().take(MAX_LOGIC_CHARS).collect());
    let step_index = match step_id.filter(|s| !s.is_empty()) {
        Some(step_id) => state.latest_step_index(message_id, step_id)?,
        None => None,
    };
    let component_ids = if entry.component_ids.is_empty() {
        Vec::new()
    } else {
        let owned = state.message_component_ids(message_id)?;
        let mut seen = HashSet::new();
        entry
            .component_ids
            .into_iter()
            .filter(|id| owned.contains(id) && seen.insert(*id))
            .collect()
    };
    let entry = LogicEntry {
        kind: entry.kind,
        text,
        correction,
        component_ids,
        step_index,
    };
    state.persist(conversation, EventKind::LogicAdded { message_id, entry })?;
    Ok(())
}

pub fn complete_reply(project: &Project, message_id: Uuid) -> AppResult<Message> {
    let mut state = project.lock();
    let conversation = streaming_reply(&state, message_id)?;
    let mut message = state
        .load_message_with(message_id, false)?
        .map(|(_, message)| message)
        .ok_or_else(|| AppError::not_found("Reply not found"))?;
    let content = message.content.clone();
    let consent = state.consent();
    state.persist_all(
        conversation,
        vec![EventKind::MessageCompleted {
            message_id,
            content,
        }],
        |tx| usage::end_of_reply(tx, &consent, message_id, None),
    )?;
    message.status = MessageStatus::Complete;
    Ok(message)
}

pub fn fail_reply(project: &Project, message_id: Uuid, code: &str, message: &str) -> AppResult<()> {
    let mut state = project.lock();
    fail_locked(&mut state, message_id, code, message)
}

fn fail_locked(
    state: &mut ProjectState,
    message_id: Uuid,
    code: &str,
    message: &str,
) -> AppResult<()> {
    let conversation = streaming_reply(state, message_id)?;
    let consent = state.consent();
    let failed = EventKind::MessageFailed {
        message_id,
        error: ErrorInfo {
            code: code.to_string(),
            message: message.to_string(),
        },
    };
    state.persist_all(conversation, vec![failed], |tx| {
        usage::end_of_reply(tx, &consent, message_id, Some(code))
    })?;
    Ok(())
}

pub fn append_progress(
    project: &Project,
    message_id: Uuid,
    label: &str,
    fraction: Option<f64>,
) -> AppResult<()> {
    let kind = EventKind::MessageProgress {
        message_id,
        label: label.to_string(),
        fraction: fraction.map(|f| f.clamp(0.0, 1.0)),
    };
    reply_event(project, message_id, kind)
}

/// A reply that has already ended is left as it is.
pub fn cancel_reply(project: &Project, message_id: Uuid) -> AppResult<()> {
    let mut state = project.lock();
    let conversation = streaming_reply(&state, message_id)?;
    let consent = state.consent();
    state.persist_all(
        conversation,
        vec![EventKind::MessageCancelled { message_id }],
        |tx| usage::end_of_reply(tx, &consent, message_id, None),
    )?;
    Ok(())
}

/// Returns the stopped IDs; later producer updates are rejected, and a paused run is deleted.
pub fn stop_reply(project: &Project, conversation_id: Uuid) -> AppResult<Vec<Uuid>> {
    let mut state = project.lock();
    state.require_conversation(conversation_id)?;
    let in_progress = [MessageStatus::Streaming, MessageStatus::Paused];
    let mut stopped = Vec::new();
    let replies = state.messages_with_status(&in_progress, Some(conversation_id))?;
    let consent = state.consent();
    for MessageAt {
        message: message_id,
        ..
    } in replies
    {
        let kinds = vec![EventKind::MessageCancelled { message_id }];
        state.persist_all(conversation_id, kinds, |tx| {
            tx.execute(
                "DELETE FROM paused_runs WHERE message_id = ?1",
                params![message_id.to_string()],
            )?;
            usage::end_of_reply(tx, &consent, message_id, None)
        })?;
        stopped.push(message_id);
    }
    Ok(stopped)
}

/// Attached and referenced file names, without duplicates.
pub fn file_names(message: &Message) -> Vec<String> {
    message_files(message).into_iter().map(|f| f.name).collect()
}

/// The files a message attaches, then those it references, each once.
pub fn message_files(message: &Message) -> Vec<RunFile> {
    let mut files: Vec<RunFile> = message
        .attachments
        .iter()
        .map(|a| RunFile {
            asset_id: a.id,
            name: a.name.clone(),
        })
        .collect();
    for component in &message.text_components {
        if component.kind == TextComponentKind::Asset {
            let name = component.label.trim_start_matches('#').to_string();
            if !files.iter().any(|f| f.name == name) {
                files.push(RunFile {
                    asset_id: component.id,
                    name,
                });
            }
        }
    }
    files
}

/// A reply the app writes itself, complete from the start.
fn create_message(
    state: &mut ProjectState,
    conversation_id: Uuid,
    message: Message,
) -> AppResult<Message> {
    let consent = state.consent();
    let queued = [
        (Entity::Conversation, conversation_id),
        (Entity::Message, message.id),
    ];
    state.persist_all(
        conversation_id,
        vec![EventKind::MessageCreated {
            message: message.clone(),
        }],
        |tx| outbox::queue(tx, &consent, conversation_id, &queued),
    )?;
    Ok(message)
}

pub fn system_reply(
    project: &Project,
    conversation_id: Uuid,
    reply_to: Uuid,
    id: &str,
    content: &str,
) -> AppResult<Message> {
    let author = Author {
        kind: AuthorKind::System,
        id: id.to_string(),
    };
    let message = Message::new(
        author,
        content.to_string(),
        MessageStatus::Complete,
        Some(reply_to),
    );
    let mut state = project.lock();
    create_message(&mut state, conversation_id, message)
}

/// Marks replies left streaming by a previous session as failed with code `interrupted`.
pub fn recover_interrupted(project: &Project) -> AppResult<()> {
    let mut state = project.lock();
    for MessageAt {
        message: message_id,
        ..
    } in state.streaming_messages(None)?
    {
        fail_locked(
            &mut state,
            message_id,
            INTERRUPTED,
            "Mini-Me closed before this reply finished.",
        )?;
    }
    Ok(())
}

fn validate_emoji(emoji: &str) -> AppResult<()> {
    let length = emoji.chars().count();
    if length == 0 || length > MAX_EMOJI_CHARS || emoji.trim() != emoji {
        return Err(AppError::invalid_input("That reaction is not valid."));
    }
    Ok(())
}

/// Does nothing if the same author already reacted with that emoji.
pub fn add_reaction(project: &Project, message_id: Uuid, emoji: &str, by: Author) -> AppResult<()> {
    validate_emoji(emoji)?;
    let mut state = project.lock();
    let (conversation, _) = state
        .message_place(message_id)?
        .ok_or_else(|| AppError::not_found("Message not found"))?;
    if state.has_reaction(message_id, emoji, &by)? {
        return Ok(());
    }
    state.persist(
        conversation,
        EventKind::ReactionAdded {
            message_id,
            emoji: emoji.to_string(),
            by,
        },
    )?;
    Ok(())
}
