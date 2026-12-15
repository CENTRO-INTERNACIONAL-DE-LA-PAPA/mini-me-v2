//! Which API key a Trait call, a routing request, a summary, a draft or a Workflow decision may
//! get.

use serde::Deserialize;
use serde_json::{Value, json};

use crate::accounts::dataverse;
use crate::accounts::secrets::{self, is_provider, provider_name};
use crate::error::{AppError, AppResult};

use super::Runs;
use super::requests::parse_params;

/// The only key a routing request may get.
const ROUTING_KEY: &str = secrets::TYPESAFE;

#[derive(Deserialize)]
pub(super) struct SecretGetParams {
    provider: String,
}

#[derive(Deserialize)]
struct RoutingKeyParams {
    provider: Option<String>,
}

fn require_secret_get(what: &str, method: &str) -> AppResult<()> {
    if method == "secret.get" {
        return Ok(());
    }
    Err(AppError::new(
        "unknown_method",
        format!("A {what} cannot use '{method}'."),
    ))
}

fn not_allowed(what: &str, provider: &str) -> AppError {
    AppError::new(
        "secret_not_allowed",
        format!(
            "This {what} cannot use the {} API key.",
            provider_name(provider)
        ),
    )
}

impl Runs {
    /// Answers a routing, summary or decision request: only `secret.get` for `allowed`.
    pub(super) fn answer_key(
        &self,
        what: &str,
        allowed: Option<&str>,
        method: &str,
        params: Value,
    ) -> AppResult<Value> {
        require_secret_get(what, method)?;
        let params: SecretGetParams = parse_params(params)?;
        if allowed != Some(params.provider.as_str()) {
            return Err(not_allowed(what, &params.provider));
        }
        self.secret_value(&params.provider)
    }

    pub(super) fn routing_key(&self, method: &str, params: Value) -> AppResult<Value> {
        let what = "routing request";
        require_secret_get(what, method)?;
        let params: RoutingKeyParams = parse_params(params)?;
        if let Some(provider) = params.provider {
            return Err(not_allowed(what, &provider));
        }
        self.secret_value(ROUTING_KEY)
    }

    /// Only declared secrets; for an AI provider, only the run model's.
    pub(super) fn secret(
        &self,
        adapter: &str,
        provider: Option<&str>,
        params: SecretGetParams,
    ) -> AppResult<Value> {
        let declared = self
            .lock()
            .adapters
            .get(adapter)
            .is_some_and(|info| info.providers.contains(&params.provider));
        // The CIP Dataverse token is the core's own, for its requests to Dataverse.
        let allowed = params.provider != dataverse::ACCOUNT
            && (!is_provider(&params.provider) || provider == Some(params.provider.as_str()));
        if !declared || !allowed {
            return Err(not_allowed("Trait", &params.provider));
        }
        self.secret_value(&params.provider)
    }

    /// A `custom` endpoint may need no key, so a missing one is answered as empty.
    pub(super) fn secret_value(&self, provider: &str) -> AppResult<Value> {
        match self.secrets.get(provider) {
            Some(secret) => Ok(json!({ "value": secret.expose() })),
            None if provider == "custom" => Ok(json!({ "value": "" })),
            None => Err(AppError::new(
                "secret_unavailable",
                format!(
                    "There is no saved {} API key. Add one in Settings.",
                    provider_name(provider)
                ),
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support::{
        STEP, dummy_model, error_code, fixture, papers, result, spec, start_draft, start_route,
        start_summary,
    };
    use super::super::*;
    use super::*;
    use crate::accounts::secrets::test_support::MemorySecrets;
    use crate::accounts::secrets::test_support::NoSecrets;
    use crate::library::Step;
    use crate::sidecar::link::SidecarFrame;

    /// A run of `adapter` whose Workflow is a condition with one Trait Step per branch.
    fn deciding_spec(adapter: &str) -> RunSpec {
        let mut run = spec(adapter, json!({ "text": "late blight" }));
        let branch = |label: &str| crate::library::Branch {
            label: label.into(),
            steps: vec![Step {
                id: label.into(),
                label: None,
                kind: StepKind::Trait {
                    trait_id: Uuid::nil(),
                },
            }],
        };
        run.workflow.steps = vec![Step {
            id: "pick".into(),
            label: None,
            kind: StepKind::Condition {
                question: "Which?".into(),
                branches: vec![branch("one"), branch("two")],
            },
        }];
        run
    }

    #[test]
    fn a_trait_call_gets_only_the_key_of_its_runs_provider() {
        let secrets = MemorySecrets(HashMap::from([
            ("dummy".to_string(), "sk-dummy-0123456789".to_string()),
            ("dataverse".to_string(), "dv-token".to_string()),
        ]));
        let f = fixture(Box::new(secrets), CANCEL_TIMEOUT);
        let ask = |call: Uuid, provider: &str| {
            f.runs.respond(
                "r".into(),
                call,
                "secret.get",
                json!({ "provider": provider }),
            )
        };
        // An adapter that declares no provider gets no key.
        let (echo_call, _) = f.start_call("echo");
        assert_eq!(
            error_code(ask(echo_call, "dummy")).as_deref(),
            Some("secret_not_allowed")
        );
        // One that declares several gets only the run's, and never the Dataverse token.
        let (prompt_call, _) = f.start_call("prompt");
        assert_eq!(
            error_code(ask(prompt_call, "openai")).as_deref(),
            Some("secret_not_allowed")
        );
        let (run_id, reply) = f.start("test-use-secret");
        let secret_call = f.step(run_id, STEP);
        assert_eq!(
            error_code(ask(secret_call, "dataverse")).as_deref(),
            Some("secret_not_allowed")
        );
        assert_eq!(
            result(ask(secret_call, "dummy"))["value"],
            json!("sk-dummy-0123456789")
        );
        f.runs.handle(SidecarFrame::RunDone { run_id });
        let persisted = format!("{:?}", f.reply_events(reply));
        assert!(!persisted.contains("sk-dummy"));

        let g = fixture(Box::new(NoSecrets), CANCEL_TIMEOUT);
        let (call, _) = g.start_call("test-use-secret");
        let response = g.runs.respond(
            "r".into(),
            call,
            "secret.get",
            json!({ "provider": "dummy" }),
        );
        assert_eq!(error_code(response).as_deref(), Some("secret_unavailable"));
        assert_eq!(
            g.runs.secret_value("custom").unwrap(),
            json!({ "value": "" })
        );

        let f = fixture(Box::new(MemorySecrets::dummy()), CANCEL_TIMEOUT);
        let (run_id, _) = f.start_spec(deciding_spec("echo"), dummy_model());
        let summary = new_id();
        let ask = |provider: &str| {
            f.runs.respond(
                "r".into(),
                summary,
                "secret.get",
                json!({ "provider": provider }),
            )
        };
        assert_eq!(error_code(ask("dummy")).as_deref(), Some("call_not_active"));
        f.runs.handle(SidecarFrame::RunSummary {
            run_id,
            call_id: summary,
        });
        assert_eq!(result(ask("dummy"))["value"], json!("sk-dummy-0123456789"));
        assert_eq!(
            error_code(ask("openai")).as_deref(),
            Some("secret_not_allowed")
        );

        let f = fixture(Box::new(MemorySecrets::dummy()), CANCEL_TIMEOUT);
        let (run_id, _) = f.start_spec(deciding_spec("echo"), dummy_model());
        let decision = f.step(run_id, "pick");
        let ask =
            |method: &str, params: Value| f.runs.respond("r".into(), decision, method, params);
        let read = json!({ "asset_id": Uuid::nil(), "offset": 0, "length": 1 });
        assert_eq!(
            error_code(ask("asset.read", read)).as_deref(),
            Some("unknown_method")
        );
        let add =
            json!({ "kind": "paper-sources", "version": 1, "preview": papers(), "text": "t" });
        assert_eq!(
            error_code(ask("component.add", add)).as_deref(),
            Some("unknown_method")
        );
        assert_eq!(
            error_code(ask("conversation.results", json!({}))).as_deref(),
            Some("unknown_method")
        );
        let read_component = json!({ "component_id": Uuid::nil() });
        assert_eq!(
            error_code(ask("component.read", read_component)).as_deref(),
            Some("unknown_method")
        );
        assert_eq!(
            error_code(ask("secret.get", json!({ "provider": "openai" }))).as_deref(),
            Some("secret_not_allowed")
        );
        let key = result(ask("secret.get", json!({ "provider": "dummy" })));
        assert_eq!(key["value"], json!("sk-dummy-0123456789"));

        let secrets = MemorySecrets(HashMap::from([
            ("typesafe".to_string(), "ts-key".to_string()),
            ("openai".to_string(), "sk-openai".to_string()),
        ]));
        let f = fixture(Box::new(secrets), CANCEL_TIMEOUT);
        let key = |id: Uuid, provider: &str| {
            f.runs.respond(
                "r".into(),
                id,
                "secret.get",
                json!({ "provider": provider }),
            )
        };

        // A summary or a draft gets only its model's key.
        let (summary_id, summary) = start_summary(&f, CANCEL_TIMEOUT);
        let (draft_id, draft) = start_draft(&f, CANCEL_TIMEOUT);
        for id in [summary_id, draft_id] {
            assert_eq!(
                error_code(key(id, "typesafe")).as_deref(),
                Some("secret_not_allowed")
            );
            assert_eq!(error_code(key(id, "openai")), None);
        }
        f.runs.handle(SidecarFrame::SummaryDone {
            summary_id,
            text: String::new(),
        });
        f.runs.handle(SidecarFrame::DraftDone { draft_id });
        summary.join().unwrap().unwrap();
        draft.join().unwrap();

        // A routing request gets only Typesafe's key, without naming it, and no other core request.
        let (route_id, handle) = start_route(&f, CANCEL_TIMEOUT);
        let ask =
            |method: &str, params: Value| f.runs.respond("r".into(), route_id, method, params);
        let read = json!({ "asset_id": Uuid::nil(), "offset": 0, "length": 1 });
        assert_eq!(
            error_code(ask("asset.read", read)).as_deref(),
            Some("unknown_method")
        );
        assert_eq!(
            error_code(key(route_id, "openai")).as_deref(),
            Some("secret_not_allowed")
        );
        assert_eq!(
            error_code(key(route_id, "typesafe")).as_deref(),
            Some("secret_not_allowed")
        );
        assert_eq!(
            result(ask("secret.get", json!({})))["value"],
            json!("ts-key")
        );
        f.runs.handle(SidecarFrame::RouteError {
            route_id,
            error: ErrorInfo {
                code: "jev_unavailable".into(),
                message: String::new(),
            },
            asked: Value::Null,
        });
        assert_eq!(
            handle.join().unwrap().answers.unwrap_err().code,
            "jev_unavailable"
        );
    }
}
