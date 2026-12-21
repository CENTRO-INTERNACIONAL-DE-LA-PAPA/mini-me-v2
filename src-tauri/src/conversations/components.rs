//! Adding Interactive Components to a reply, and the check one from a Trait passes before it is
//! stored. Each kind is drawn by `src/components/interactive/<kind>.tsx`; the kind is not checked
//! against the Trait, since its adapter decides which kinds it adds.

use serde_json::{Value, json};
use uuid::Uuid;

use crate::conversations::replies::streaming_reply;
use crate::documents;
use crate::error::{AppError, AppResult};
use crate::projects::assets;
use crate::projects::store::{Project, ProjectState};
use crate::protocol::{AssetRef, Author, Component, EventKind, new_id};

/// The most bytes a component's `preview` may take as JSON.
pub const MAX_PREVIEW_BYTES: usize = 2 * 1024 * 1024;

/// Kinds only the core creates, such as a paused Workflow's approval and a reply's hand-off.
const CORE_KINDS: [&str; 4] = ["approval", "hand-off", "code-run", "code-output"];

/// Refuses a component of a kind only the core creates (`component_not_allowed`), and one
/// with an empty `text`, a `preview` larger than `MAX_PREVIEW_BYTES` or a source that is not an
/// Asset of the Project (`invalid_component`).
pub fn check(
    state: &ProjectState,
    kind: &str,
    (preview, text): (&Value, &str),
    source_asset_id: Option<Uuid>,
) -> AppResult<()> {
    if CORE_KINDS.contains(&kind) {
        return Err(AppError::new(
            "component_not_allowed",
            format!("Only Mini-Me itself adds \"{kind}\" components."),
        ));
    }
    if text.trim().is_empty() {
        return Err(AppError::new(
            "invalid_component",
            "The component's text is empty.",
        ));
    }
    if serde_json::to_vec(preview)?.len() > MAX_PREVIEW_BYTES {
        return Err(AppError::new(
            "invalid_component",
            format!("The {kind} component's preview is larger than 2 MiB."),
        ));
    }
    if source_asset_id.is_some_and(|id| assets::find(state, id).is_err()) {
        return Err(AppError::new(
            "invalid_component",
            format!("The {kind} component's source file is not part of this Project."),
        ));
    }
    Ok(())
}

/// The answer to a call's `component.read`: a component of `conversation_id` without its
/// preview, with the Asset holding its data (`source_asset_id`, `null` when it has none or the
/// file was deleted).
pub fn read(state: &ProjectState, conversation_id: Uuid, component_id: Uuid) -> AppResult<Value> {
    let component = state
        .conversation_component(conversation_id, component_id)?
        .ok_or_else(|| AppError::not_found("No such component in this Conversation."))?;
    let source_asset_id = component
        .source_asset_id
        .filter(|id| assets::find(state, *id).is_ok());
    Ok(json!({
        "kind": component.kind,
        "version": component.version,
        "text": component.text,
        "source_asset_id": source_asset_id,
    }))
}

/// A component a reply adds; its ID, answer and Step are set when it is added.
pub struct NewComponent {
    pub kind: String,
    pub version: u32,
    pub preview: serde_json::Value,
    pub text: String,
    pub source_asset_id: Option<Uuid>,
}

/// Returns the new ID; the component records the latest run of `step_id`, the Step that added it.
pub fn add_component(
    project: &Project,
    message_id: Uuid,
    step_id: Option<&str>,
    component: NewComponent,
) -> AppResult<Uuid> {
    let NewComponent {
        kind,
        preview,
        text,
        source_asset_id,
        ..
    } = &component;
    check(&project.lock(), kind, (preview, text), *source_asset_id)?;
    add_core_component(project, message_id, step_id, component)
}

/// For kinds `add_component` refuses from a Trait; returns the new ID.
pub fn add_core_component(
    project: &Project,
    message_id: Uuid,
    step_id: Option<&str>,
    NewComponent {
        kind,
        version,
        preview,
        text,
        source_asset_id,
    }: NewComponent,
) -> AppResult<Uuid> {
    let mut state = project.lock();
    let conversation = streaming_reply(&state, message_id)?;
    let step_index = match step_id {
        Some(step_id) => state.latest_step_index(message_id, step_id)?,
        None => None,
    };
    let component = Component {
        id: new_id(),
        kind,
        version,
        preview,
        text,
        source_asset_id,
        answer: serde_json::Value::Null,
        step_index,
    };
    let id = component.id;
    state.persist(
        conversation,
        EventKind::ComponentAdded {
            message_id,
            component,
        },
    )?;
    Ok(id)
}

/// Stores a Trait's file as a generated Asset and attaches it unless `hidden`; removed if the
/// reply ends first.
pub fn attach_generated(
    project: &Project,
    message_id: Uuid,
    author: &Author,
    (name, media_type, bytes): (&str, &str, &[u8]),
    hidden: bool,
) -> AppResult<AssetRef> {
    streaming_reply(&project.lock(), message_id)?;
    let asset = assets::write_generated(project, name, media_type, bytes, author, hidden)?;
    attach_new(project, message_id, asset, hidden)
}

pub fn attach_document(
    project: &Project,
    message_id: Uuid,
    author: &Author,
    (title, body): (&str, &str),
) -> AppResult<AssetRef> {
    streaming_reply(&project.lock(), message_id)?;
    let asset = documents::create(project, title, None, body, None, author)?;
    attach_new(project, message_id, asset, false)
}

fn attach_new(
    project: &Project,
    message_id: Uuid,
    asset: AssetRef,
    hidden: bool,
) -> AppResult<AssetRef> {
    let attached = {
        let mut state = project.lock();
        streaming_reply(&state, message_id).and_then(|conversation| {
            if hidden {
                return Ok(());
            }
            let event = EventKind::AttachmentAdded {
                message_id,
                asset: asset.clone(),
            };
            state.persist(conversation, event).map(|_| ())
        })
    };
    if let Err(err) = attached {
        let _ = assets::remove(project, asset.id);
        return Err(err);
    }
    Ok(asset)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projects::test_support::{temp_project, user};
    use serde_json::json;

    #[test]
    fn a_traits_component_needs_text_a_small_preview_a_known_source_and_a_kind_traits_may_add() {
        let (_dir, project) = temp_project();
        let asset =
            assets::import::import_bytes(&project, "trial.csv", "text/csv", b"yield\n1", &user())
                .unwrap();
        let state = project.lock();
        let code = |kind, preview: &Value, text, source| {
            check(&state, kind, (preview, text), source)
                .err()
                .map(|e| e.code)
        };

        assert_eq!(
            code("paper-sources", &json!({ "papers": [] }), "none", None),
            None
        );
        assert_eq!(code("table", &json!({}), "t", Some(asset.id)), None);
        for kind in CORE_KINDS {
            assert_eq!(
                code(kind, &json!({}), "t", None).as_deref(),
                Some("component_not_allowed")
            );
        }
        let big = json!({ "papers": "x".repeat(MAX_PREVIEW_BYTES) });
        for (preview, text, source) in [
            (json!({}), "  ", None),
            (big, "t", None),
            (json!({}), "t", Some(Uuid::now_v7())),
        ] {
            assert_eq!(
                code("table", &preview, text, source).as_deref(),
                Some("invalid_component")
            );
        }
    }
}
