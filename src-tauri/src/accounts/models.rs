//! The models a provider offers, read from its models API, for picking the AI model in Settings.

use std::time::Duration;

use serde::Serialize;
use serde_json::Value;

use crate::accounts::secrets::{Secret, provider_name};
use crate::accounts::settings::CustomEndpoint;
use crate::error::{AppError, AppResult};
use crate::sidecar::link::ApiFormat;

const ANTHROPIC_VERSION: &str = "2023-06-01";
const MAX_PAGES: usize = 20;
const NOT_CHAT: [&str; 10] = [
    "embedding",
    "whisper",
    "tts",
    "dall-e",
    "image",
    "moderation",
    "audio",
    "realtime",
    "transcribe",
    "search",
];

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ModelInfo {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Shape {
    OpenAi,
    Anthropic,
    Google,
}

struct Page {
    models: Vec<ModelInfo>,
    next: Option<String>,
}

pub fn list(
    provider: &str,
    custom: &CustomEndpoint,
    key: Option<Secret>,
) -> AppResult<Vec<ModelInfo>> {
    let name = provider_name(provider).to_string();
    let (url, shape) = source(provider, custom);
    let needs_key = matches!(provider, "openai" | "anthropic" | "google");
    if needs_key && key.is_none() {
        return Err(unavailable(format!("Add a {name} key first.")));
    }
    let mut models = Vec::new();
    let mut next: Option<String> = None;
    for _ in 0..MAX_PAGES {
        let body = fetch(
            &page_url(&url, shape, next.as_deref()),
            shape,
            key.as_ref(),
            &name,
        )?;
        let page = parse(shape, &body)
            .ok_or_else(|| unavailable(format!("{name} sent a model list Mini-Me can't read.")))?;
        models.extend(page.models);
        next = page.next;
        if next.is_none() {
            break;
        }
    }
    if provider == "openai" {
        chat_only(&mut models);
    }
    models.sort_by_key(|m| m.name.to_lowercase());
    models.dedup_by(|a, b| a.id == b.id);
    Ok(models)
}

fn chat_only(models: &mut Vec<ModelInfo>) {
    models.retain(|m| !NOT_CHAT.iter().any(|word| m.id.contains(word)));
}

fn source(provider: &str, custom: &CustomEndpoint) -> (String, Shape) {
    match provider {
        "anthropic" => (
            "https://api.anthropic.com/v1/models".into(),
            Shape::Anthropic,
        ),
        "google" => (
            "https://generativelanguage.googleapis.com/v1beta/models".into(),
            Shape::Google,
        ),
        "openrouter" => ("https://openrouter.ai/api/v1/models".into(), Shape::OpenAi),
        "custom" => {
            let endpoint = custom.endpoint.trim_end_matches('/');
            match custom.api_format {
                ApiFormat::Openai => (format!("{endpoint}/models"), Shape::OpenAi),
                ApiFormat::Anthropic => (format!("{endpoint}/v1/models"), Shape::Anthropic),
            }
        }
        _ => ("https://api.openai.com/v1/models".into(), Shape::OpenAi),
    }
}

fn page_url(url: &str, shape: Shape, next: Option<&str>) -> String {
    match (shape, next) {
        (Shape::Anthropic, None) => format!("{url}?limit=1000"),
        (Shape::Anthropic, Some(after)) => format!("{url}?limit=1000&after_id={after}"),
        (Shape::Google, None) => format!("{url}?pageSize=1000"),
        (Shape::Google, Some(token)) => format!("{url}?pageSize=1000&pageToken={token}"),
        (Shape::OpenAi, _) => url.to_string(),
    }
}

fn fetch(url: &str, shape: Shape, key: Option<&Secret>, name: &str) -> AppResult<Value> {
    let url = url.to_string();
    let key = key.map(|k| k.expose().to_string());
    let name = name.to_string();
    std::thread::spawn(move || {
        let mut request = reqwest::blocking::Client::new()
            .get(&url)
            .timeout(Duration::from_secs(30));
        if let Some(key) = &key {
            request = match shape {
                Shape::Anthropic => request
                    .header("x-api-key", key)
                    .header("anthropic-version", ANTHROPIC_VERSION),
                Shape::Google => request.header("x-goog-api-key", key),
                Shape::OpenAi => request.bearer_auth(key),
            };
        } else if shape == Shape::Anthropic {
            request = request.header("anthropic-version", ANTHROPIC_VERSION);
        }
        let response = request
            .send()
            .map_err(|e| unavailable(format!("Couldn't reach {name}: {e}")))?;
        let status = response.status().as_u16();
        if status == 401 || status == 403 {
            return Err(unavailable(format!("{name} refused the key.")));
        }
        if !response.status().is_success() {
            return Err(unavailable(format!("{name} answered with HTTP {status}.")));
        }
        response
            .json::<Value>()
            .map_err(|_| unavailable(format!("{name} sent a model list Mini-Me can't read.")))
    })
    .join()
    .unwrap_or_else(|_| Err(unavailable("The model list request failed.".into())))
}

fn parse(shape: Shape, body: &Value) -> Option<Page> {
    match shape {
        Shape::Google => {
            let models = body
                .get("models")?
                .as_array()?
                .iter()
                .filter(|m| {
                    m.get("supportedGenerationMethods")
                        .and_then(Value::as_array)
                        .is_some_and(|ways| ways.iter().any(|w| w == "generateContent"))
                })
                .filter_map(|m| {
                    let id = m.get("name")?.as_str()?;
                    let id = id.strip_prefix("models/").unwrap_or(id).to_string();
                    let name = text(m, "displayName").unwrap_or(&id).to_string();
                    Some(ModelInfo { id, name })
                })
                .collect();
            let next = text(body, "nextPageToken")
                .filter(|t| !t.is_empty())
                .map(str::to_string);
            Some(Page { models, next })
        }
        Shape::OpenAi | Shape::Anthropic => {
            let models = body
                .get("data")?
                .as_array()?
                .iter()
                .filter_map(|m| {
                    let id = text(m, "id")?.to_string();
                    let name = text(m, "display_name")
                        .or_else(|| text(m, "name"))
                        .unwrap_or(&id)
                        .to_string();
                    Some(ModelInfo { id, name })
                })
                .collect();
            let more = body.get("has_more").and_then(Value::as_bool) == Some(true);
            let next = (shape == Shape::Anthropic && more)
                .then(|| text(body, "last_id").map(str::to_string))
                .flatten();
            Some(Page { models, next })
        }
    }
}

fn text<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Value::as_str)
}

fn unavailable(message: String) -> AppError {
    AppError::new("models_unavailable", message)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn ids(page: Page) -> Vec<String> {
        page.models.into_iter().map(|m| m.id).collect()
    }

    #[test]
    fn reads_each_provider_keeps_chat_models_and_refuses_malformed_lists() {
        let google = json!({ "models": [
            { "name": "models/gemini-3-flash", "displayName": "Gemini 3 Flash",
              "supportedGenerationMethods": ["generateContent"] },
            { "name": "models/text-embedding-005", "supportedGenerationMethods": ["embedContent"] }
        ], "nextPageToken": "" });
        let page = parse(Shape::Google, &google).unwrap();
        assert_eq!(page.models[0].name, "Gemini 3 Flash");
        assert_eq!(page.next, None);
        assert_eq!(ids(page), ["gemini-3-flash"]);

        let anthropic = json!({ "data": [{ "id": "claude-haiku-5-5", "display_name": "Claude Haiku 5.5" }],
                                "has_more": true, "last_id": "claude-haiku-5-5" });
        let page = parse(Shape::Anthropic, &anthropic).unwrap();
        assert_eq!(page.models[0].name, "Claude Haiku 5.5");
        assert_eq!(page.next.as_deref(), Some("claude-haiku-5-5"));

        let openai = json!({ "object": "list", "data": [{ "id": "gpt-6" }, { "id": 7 }] });
        assert_eq!(ids(parse(Shape::OpenAi, &openai).unwrap()), ["gpt-6"]);

        assert!(parse(Shape::OpenAi, &json!({ "models": [] })).is_none());
        assert!(parse(Shape::Google, &json!("not a list")).is_none());

        let listed = json!({ "data": [{ "id": "gpt-6" }, { "id": "text-embedding-3-large" },
                                       { "id": "gpt-4o-mini-tts" }] });
        let mut models = parse(Shape::OpenAi, &listed).unwrap().models;
        chat_only(&mut models);
        assert_eq!(
            models,
            [ModelInfo {
                id: "gpt-6".into(),
                name: "gpt-6".into()
            }]
        );
    }
}
