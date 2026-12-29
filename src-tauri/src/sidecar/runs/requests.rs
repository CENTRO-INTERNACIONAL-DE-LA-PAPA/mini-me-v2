//! The requests a running Trait call makes to the core: reading and saving files, adding and
//! reading components, results, history, features, Dataverse and document suggestions.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::sync::Arc;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::accounts::dataverse;
use crate::conversations;
use crate::conversations::components;
use crate::conversations::components::NewComponent;
use crate::conversations::history::{HISTORY_BUDGET_CHARS, ResultAsset, Results, history, results};
use crate::documents::comments;
use crate::documents::suggestions;
use crate::error::{AppError, AppResult};
use crate::library::Library;
use crate::projects::assets;
use crate::projects::pdf_library;
use crate::projects::store::{Project, ProjectState};
use crate::projects::versions;
use crate::protocol::{Author, ErrorInfo};
use crate::sidecar::link::CoreFrame;
use crate::sync::locked;

use super::{CallKind, Runs};

pub const ASSET_CHUNK_BYTES: u64 = 1024 * 1024;

#[derive(Deserialize)]
struct ComponentAddParams {
    kind: String,
    version: u32,
    preview: Value,
    text: String,
    #[serde(default)]
    source_asset_id: Option<Uuid>,
}

#[derive(Deserialize)]
struct DocumentSuggestParams {
    asset_id: Uuid,
    find: String,
    text: String,
}

#[derive(Deserialize)]
struct ComponentReadParams {
    component_id: Uuid,
}

#[derive(Deserialize)]
struct DocumentWriteParams {
    title: String,
    body: String,
}

#[derive(Deserialize)]
struct AssetWriteParams {
    name: String,
    media_type: String,
    data: String,
    #[serde(default)]
    hidden: bool,
}

#[derive(Deserialize)]
struct AssetReadParams {
    asset_id: Uuid,
    offset: u64,
    length: u64,
}

#[derive(Deserialize)]
struct LibrarySearchParams {
    query: String,
    #[serde(default)]
    limit: Option<usize>,
}

#[derive(Deserialize)]
struct LibraryListParams {
    #[serde(default)]
    limit: Option<usize>,
}

/// What answering a call's request needs, read under the lock.
pub(super) struct Place {
    pub(super) project: Arc<Project>,
    pub(super) conversation_id: Uuid,
    pub(super) answers: Uuid,
    pub(super) reply: Uuid,
    /// The Mini-Me that adds what the call saves.
    pub(super) author: Author,
    pub(super) provider: Option<String>,
    /// The Step the call runs.
    pub(super) step_id: String,
    pub(super) call: CallKind,
}

impl Place {
    pub(super) fn conversation_results(
        &self,
        state: &ProjectState,
        library: &Library,
    ) -> AppResult<Results> {
        let messages = state.conversation_messages(self.conversation_id)?;
        Ok(results(
            &messages,
            self.answers,
            self.reply,
            library,
            |id| assets::find_with_hidden(state, id).ok(),
        ))
    }
}

/// The bytes of a written Asset, refused with `invalid_input` past `MAX_WRITE_BYTES`.
fn decode_asset(data: &str) -> AppResult<Vec<u8>> {
    let too_large = || AppError::invalid_input("A file a Trait writes may be at most 32 MiB.");
    if data.len() / 4 * 3 > assets::MAX_WRITE_BYTES + 3 {
        return Err(too_large());
    }
    let bytes = BASE64
        .decode(data)
        .map_err(|_| AppError::invalid_input("The file's data is not valid base64."))?;
    if bytes.len() > assets::MAX_WRITE_BYTES {
        return Err(too_large());
    }
    Ok(bytes)
}

/// A reply stopped while its call winds down takes no more output, as if the call had ended.
pub(super) fn reply_ended(err: AppError) -> AppError {
    if err.code == "reply_finished" {
        AppError::new("call_not_active", "This Trait call has ended.")
    } else {
        err
    }
}

pub(super) fn parse_params<T: for<'de> Deserialize<'de>>(params: Value) -> AppResult<T> {
    serde_json::from_value(params).map_err(|e| AppError::invalid_input(e.to_string()))
}

fn search_dataverse(search: dataverse::Search) -> AppResult<Value> {
    Ok(serde_json::to_value(dataverse::search(&search)?)?)
}

fn read_component(place: &Place, p: ComponentReadParams) -> AppResult<Value> {
    components::read(&place.project.lock(), place.conversation_id, p.component_id)
}

fn add_library_document(place: &Place, p: pdf_library::AddLibraryDocument) -> AppResult<Value> {
    let added = pdf_library::add(&place.project, p)?;
    if let Some(old_extracted) = added.replaced_extracted_asset_id {
        let _ = assets::remove(&place.project, old_extracted);
    }
    Ok(json!({ "document": added.document, "total_count": added.total_count }))
}

fn search_library_documents(place: &Place, p: LibrarySearchParams) -> AppResult<Value> {
    let (documents, total_count) = pdf_library::search(&place.project, &p.query, p.limit)?;
    Ok(json!({ "documents": documents, "total_count": total_count }))
}

fn list_library_documents(place: &Place, p: LibraryListParams) -> AppResult<Value> {
    let (documents, total_count) = pdf_library::list(&place.project, p.limit)?;
    Ok(json!({ "documents": documents, "total_count": total_count }))
}

/// Adds the document's `document` card to the reply, unless the reply already shows it.
fn show_document(place: &Place, asset_id: Uuid) -> AppResult<()> {
    let name = {
        let state = place.project.lock();
        let (_, reply) = state
            .load_message_with(place.reply, true)?
            .ok_or_else(|| AppError::not_found("Message not found"))?;
        let shown = reply
            .components
            .iter()
            .any(|c| c.kind == "document" && c.preview["asset_id"] == json!(asset_id));
        if shown {
            return Ok(());
        }
        assets::find(&state, asset_id)?.name
    };
    let title = name
        .strip_suffix(crate::documents::EXTENSION)
        .unwrap_or(&name)
        .to_string();
    let card = NewComponent {
        kind: "document".into(),
        version: 1,
        text: format!("Document: {title}"),
        preview: json!({ "asset_id": asset_id, "title": title }),
        source_asset_id: None,
    };
    let step_id = Some(place.step_id.as_str());
    conversations::components::add_core_component(&place.project, place.reply, step_id, card)?;
    Ok(())
}

fn add_component(place: &Place, p: ComponentAddParams) -> AppResult<Value> {
    let component = NewComponent {
        kind: p.kind,
        version: p.version,
        preview: p.preview,
        text: p.text,
        source_asset_id: p.source_asset_id,
    };
    let step_id = Some(place.step_id.as_str());
    let id =
        conversations::components::add_component(&place.project, place.reply, step_id, component)
            .map_err(reply_ended)?;
    Ok(json!({ "component_id": id }))
}

/// Up to one chunk; `assets::file_path` confines the read to this Project's folder.
fn read_asset(place: &Place, params: AssetReadParams) -> AppResult<Value> {
    let path = assets::file_path(&place.project, params.asset_id)?;
    if params.offset == 0 {
        versions::record_read(&place.project, place.reply, params.asset_id)?;
    }
    let mut file = File::open(&path)?;
    let size = file.metadata()?.len();
    let offset = params.offset.min(size);
    file.seek(SeekFrom::Start(offset))?;
    let mut data = Vec::new();
    file.take(params.length.min(ASSET_CHUNK_BYTES))
        .read_to_end(&mut data)?;
    Ok(json!({
        "data": BASE64.encode(&data),
        "size_bytes": size,
        "eof": offset + data.len() as u64 >= size,
    }))
}

impl Runs {
    /// The `core.response` to a request from a call or a routing request.
    pub fn respond(
        &self,
        request_id: String,
        call_id: Uuid,
        method: &str,
        params: Value,
    ) -> CoreFrame {
        let outcome = self.answer(call_id, method, params);
        match outcome {
            Ok(result) => CoreFrame::CoreResponse {
                request_id,
                result: Some(result),
                error: None,
            },
            Err(err) => CoreFrame::CoreResponse {
                request_id,
                result: None,
                error: Some(ErrorInfo {
                    code: err.code,
                    message: err.message,
                }),
            },
        }
    }

    fn answer(&self, call_id: Uuid, method: &str, params: Value) -> AppResult<Value> {
        let (place, is_route, summary_provider) = {
            let inner = self.lock();
            let place = inner
                .run_of_call(call_id)
                .map(|(run, step_id, kind)| Place {
                    project: Arc::clone(&run.project),
                    conversation_id: run.conversation_id,
                    answers: run.answers,
                    reply: run.message_id,
                    author: run.spec.author.clone(),
                    provider: run.provider.clone(),
                    step_id: step_id.to_string(),
                    call: kind.clone(),
                });
            // A summary or a draft may only get its own model's key.
            let summary_provider = inner.key_providers.get(&call_id).cloned();
            (place, inner.routes.contains_key(&call_id), summary_provider)
        };
        let Some(place) = place else {
            if is_route {
                return self.routing_key(method, params);
            }
            if let Some(provider) = summary_provider {
                return self.answer_key("summary request", Some(&provider), method, params);
            }
            return Err(AppError::new(
                "call_not_active",
                "This Trait call has ended.",
            ));
        };
        let CallKind::Trait { adapter } = &place.call else {
            return self.answer_key(
                "Workflow decision",
                place.provider.as_deref(),
                method,
                params,
            );
        };
        match method {
            "asset.read" => read_asset(&place, parse_params(params)?),
            "conversation.history" => self.conversation_history(&place),
            "features.active" => self.active_features(),
            "dataverse.search" => search_dataverse(parse_params(params)?),
            "secret.get" => self.secret(adapter, place.provider.as_deref(), parse_params(params)?),
            "asset.write" => self.write_asset(&place, parse_params(params)?),
            "document.write" => self.write_document(&place, parse_params(params)?),
            "conversation.results" => self.conversation_results(&place),
            "component.read" => read_component(&place, parse_params(params)?),
            "component.add" => add_component(&place, parse_params(params)?),
            "document.suggest" => self.suggest(&place, parse_params(params)?),
            "reply.hand_off" => self.accept_hand_off(call_id, &place, parse_params(params)?),
            "code.run" => self.run_code(call_id, &place, adapter, parse_params(params)?),
            "library.add" => add_library_document(&place, parse_params(params)?),
            "library.search" => search_library_documents(&place, parse_params(params)?),
            "library.list" => list_library_documents(&place, parse_params(params)?),
            other => Err(AppError::new(
                "unknown_method",
                format!("The core has no request method called '{other}'."),
            )),
        }
    }

    fn conversation_history(&self, place: &Place) -> AppResult<Value> {
        let (messages, labels) = {
            let state = place.project.lock();
            let messages = state.conversation_messages(place.conversation_id)?;
            (messages, state.component_labels(place.conversation_id)?)
        };
        let library = self.library.current();
        let history = history(
            &messages,
            place.answers,
            (&library, &labels),
            HISTORY_BUDGET_CHARS,
        );
        Ok(serde_json::to_value(history)?)
    }

    fn active_features(&self) -> AppResult<Value> {
        let features = locked(&self.features).clone();
        Ok(json!({ "features": features }))
    }

    fn write_asset(&self, place: &Place, p: AssetWriteParams) -> AppResult<Value> {
        if crate::documents::is_document(&p.name) {
            self.document_allowed()?;
        }
        let bytes = decode_asset(&p.data)?;
        let file = (p.name.as_str(), p.media_type.as_str(), bytes.as_slice());
        let asset = conversations::components::attach_generated(
            &place.project,
            place.reply,
            &place.author,
            file,
            p.hidden,
        )
        .map_err(reply_ended)?;
        Ok(json!({ "asset": asset }))
    }

    fn write_document(&self, place: &Place, p: DocumentWriteParams) -> AppResult<Value> {
        self.document_allowed()?;
        let document = (p.title.as_str(), p.body.as_str());
        let asset = conversations::components::attach_document(
            &place.project,
            place.reply,
            &place.author,
            document,
        )
        .map_err(reply_ended)?;
        Ok(json!({ "asset": asset }))
    }

    fn conversation_results(&self, place: &Place) -> AppResult<Value> {
        let state = place.project.lock();
        let mut found = place.conversation_results(&state, &self.library.current())?;
        // A thread's document is part of what its comment is about.
        if let Some(document) = comments::document_of(&state, place.conversation_id)? {
            found.assets.retain(|a| a.asset.id != document.id);
            let message_id = place.answers;
            let listed = ResultAsset {
                asset: document,
                message_id,
                current: true,
                hidden: false,
            };
            found.assets.insert(0, listed);
        }
        Ok(serde_json::to_value(found)?)
    }

    fn suggest(&self, place: &Place, p: DocumentSuggestParams) -> AppResult<Value> {
        self.document_allowed()?;
        let id = suggestions::add(&place.project, p.asset_id, &place.author, &p.find, &p.text)?;
        if !comments::is_thread(&place.project.lock(), place.conversation_id)? {
            show_document(place, p.asset_id).map_err(reply_ended)?;
        }
        Ok(json!({ "suggestion_id": id }))
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support::{error_code, quick, result};
    use super::*;
    use crate::projects::test_support::{temp_project, user};

    #[test]
    fn assets_are_read_in_chunks_within_the_project() {
        let f = quick();
        let (call_id, _) = f.start_call("echo");
        let content: Vec<u8> = (0..(ASSET_CHUNK_BYTES * 5 / 2))
            .map(|i| (i % 251) as u8)
            .collect();
        let store = |project| {
            assets::import::import_bytes(project, "trial.bin", "", &content, &user()).unwrap()
        };
        let asset = store(&f.project);

        let mut read = Vec::new();
        let mut responses = 0;
        loop {
            let chunk = result(f.runs.respond(
                "r".into(),
                call_id,
                "asset.read",
                json!({ "asset_id": asset.id, "offset": read.len(), "length": ASSET_CHUNK_BYTES * 4 }),
            ));
            responses += 1;
            read.extend(BASE64.decode(chunk["data"].as_str().unwrap()).unwrap());
            if chunk["eof"].as_bool().unwrap() {
                break;
            }
        }
        assert_eq!(responses, 3);
        assert_eq!(read, content);

        let (_other_dir, other) = temp_project();
        let foreign = store(&other);
        let response = f.runs.respond(
            "r".into(),
            call_id,
            "asset.read",
            json!({ "asset_id": foreign.id, "offset": 0, "length": 10 }),
        );
        assert_eq!(error_code(response).as_deref(), Some("not_found"));

        let response = f
            .runs
            .respond("r".into(), call_id, "files.delete", json!({}));
        assert_eq!(error_code(response).as_deref(), Some("unknown_method"));
    }
}
