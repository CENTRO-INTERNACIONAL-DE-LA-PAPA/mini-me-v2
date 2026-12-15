//! Hand-offs: a call asking for another Mini-Me to continue, held until its reply ends, then passed
//! to routing.

use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::conversations;

use crate::conversations::components::NewComponent;
use crate::error::{AppError, AppResult};
use crate::library::{CODE_ADAPTER, PROMPT_ADAPTER};
use crate::projects::store::Project;
use crate::protocol::Message;
use crate::sidecar::link::{CallModel, RunFile};

use super::requests::{Place, reply_ended};
use super::{RouteSettings, Run, Runs};

/// An accepted hand-off: the Mini-Me, what to ask it, and the file to pass it.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct HandOff {
    mini_me_id: Uuid,
    request: String,
    file: Option<RunFile>,
}

/// A completed reply's hand-off, which routing turns into the other Mini-Me's reply.
pub struct HandedOff {
    pub project: Arc<Project>,
    pub conversation_id: Uuid,
    /// The reply that handed off, which the next reply answers.
    pub reply: Message,
    pub mini_me_id: Uuid,
    pub request: String,
    pub file: Option<RunFile>,
    pub model: Option<CallModel>,
    pub route: Option<RouteSettings>,
}

#[derive(Deserialize)]
pub(super) struct HandOffParams {
    mini_me_id: Uuid,
    request: String,
    asset_id: Option<Uuid>,
}

fn hand_off_refused(message: &str) -> AppError {
    AppError::new("hand_off_not_allowed", message)
}

impl Runs {
    pub(super) fn accept_hand_off(
        &self,
        call_id: Uuid,
        place: &Place,
        p: HandOffParams,
    ) -> AppResult<Value> {
        let hand_off = self.hand_off_allowed(place, p)?;
        let card = self.hand_off_card(&hand_off);
        self.hold_hand_off(call_id, hand_off)?;
        let step_id = Some(place.step_id.as_str());
        let added = conversations::components::add_core_component(
            &place.project,
            place.reply,
            step_id,
            card,
        );
        if let Err(err) = added {
            self.drop_hand_off(call_id);
            return Err(reply_ended(err));
        }
        Ok(json!({ "ok": true }))
    }

    fn hand_off_card(&self, hand_off: &HandOff) -> NewComponent {
        let library = self.library.current();
        let name = library
            .mini_me(hand_off.mini_me_id)
            .map_or("", |m| m.name.as_str());
        NewComponent {
            kind: "hand-off".into(),
            version: 1,
            preview: json!({
                "mini_me_id": hand_off.mini_me_id,
                "request": hand_off.request,
                "file": hand_off.file,
            }),
            text: format!("Handed to {name}: {}", hand_off.request),
            source_asset_id: None,
        }
    }

    /// Routing's recommended hand-off for a Mini-Me without a prompt or code Trait, shown on its
    /// reply.
    pub(super) fn hand_off_for(&self, run: &Run) -> Option<HandOff> {
        let mini_me_id = run.spec.hand_off.as_ref()?.mini_me_id;
        let has_model = |adapter: &str| matches!(adapter, PROMPT_ADAPTER | CODE_ADAPTER);
        if run.spec.traits.iter().any(|t| has_model(&t.adapter)) {
            return None;
        }
        let message = run
            .project
            .lock()
            .load_message_with(run.answers, false)
            .ok()??
            .1;
        let file = conversations::replies::message_files(&message)
            .into_iter()
            .next();
        let request = run.spec.input["text"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        let hand_off = HandOff {
            mini_me_id,
            request,
            file: file.or(run.spec.file.clone()),
        };
        let card = self.hand_off_card(&hand_off);
        conversations::components::add_core_component(&run.project, run.message_id, None, card)
            .ok()?;
        Some(hand_off)
    }

    /// Not to its own or an unknown Mini-Me, and only with a file of the Conversation.
    fn hand_off_allowed(&self, place: &Place, params: HandOffParams) -> AppResult<HandOff> {
        let library = self.library.current();
        if library.mini_me(params.mini_me_id).is_none() {
            return Err(hand_off_refused("There is no such Mini-Me."));
        }
        if place.author.id == params.mini_me_id.to_string() {
            return Err(hand_off_refused("A Mini-Me can't hand off to itself."));
        }
        let state = place.project.lock();
        let file = match params.asset_id {
            None => None,
            Some(id) => {
                let asset = place
                    .conversation_results(&state, &library)?
                    .assets
                    .into_iter()
                    .find(|a| a.asset.id == id)
                    .ok_or_else(|| {
                        hand_off_refused("That file is not one of this Conversation's.")
                    })?;
                Some(RunFile {
                    asset_id: asset.asset.id,
                    name: asset.asset.name,
                })
            }
        };
        let request = params
            .request
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        Ok(HandOff {
            mini_me_id: params.mini_me_id,
            request,
            file,
        })
    }

    /// A run may hand off once.
    fn hold_hand_off(&self, call_id: Uuid, hand_off: HandOff) -> AppResult<()> {
        let mut inner = self.lock();
        let run = inner
            .runs
            .values_mut()
            .find(|run| run.calls.contains_key(&call_id))
            .ok_or_else(|| AppError::new("call_not_active", "This Trait call has ended."))?;
        if run.hand_off.is_some() {
            return Err(hand_off_refused("This reply already hands off."));
        }
        run.hand_off = Some(hand_off);
        Ok(())
    }

    fn drop_hand_off(&self, call_id: Uuid) {
        let mut inner = self.lock();
        if let Some(run) = inner
            .runs
            .values_mut()
            .find(|run| run.calls.contains_key(&call_id))
        {
            run.hand_off = None;
        }
    }

    pub(super) fn hand_off(&self, run: &Run, reply: Message, hand_off: HandOff) {
        let _ = self.hand_offs.send(HandedOff {
            project: Arc::clone(&run.project),
            conversation_id: run.conversation_id,
            reply,
            mini_me_id: hand_off.mini_me_id,
            request: hand_off.request,
            file: hand_off.file,
            model: run.model.clone(),
            route: run.spec.route.clone(),
        });
    }
}
