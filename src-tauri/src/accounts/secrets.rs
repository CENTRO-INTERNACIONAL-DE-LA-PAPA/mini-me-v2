//! Provider secrets handed to Traits during a call. Outside the OS keychain a secret lives
//! only in memory and prints as `[redacted]`, so it cannot leak through `Debug` output, logs
//! or error messages.

use std::sync::OnceLock;

use crate::error::{AppError, AppResult};
use crate::sidecar::link::REDACTED;

/// The AI providers, by ID, with the name shown to the user.
pub const PROVIDERS: [(&str, &str); 5] = [
    ("openai", "OpenAI"),
    ("anthropic", "Anthropic"),
    ("google", "Google"),
    ("openrouter", "OpenRouter"),
    ("custom", "Custom"),
];

pub const TYPESAFE: &str = "typesafe";
/// The credential this installation presents to the usage-data service. Self-generated, never
/// shown to the user, and the only proof of a telemetry identity there is.
pub const TELEMETRY_TOKEN: &str = "telemetry_token";

/// Every key the keychain holds: the AI providers, Typesafe for routing, the Ai2 account's
/// tokens for Asta, and the usage-data credential.
const KEY_ACCOUNTS: [(&str, &str); 9] = [
    PROVIDERS[0],
    PROVIDERS[1],
    PROVIDERS[2],
    PROVIDERS[3],
    PROVIDERS[4],
    (TYPESAFE, "Typesafe"),
    ("ai2", "Ai2"),
    ("dataverse", "CIP Dataverse"),
    (TELEMETRY_TOKEN, "Mini-Me usage data"),
];

/// One entry per key account under this service, until `use_keychain_service` names the app's.
const DEFAULT_KEYCHAIN_SERVICE: &str = "org.cipotato.mini-me";
static KEYCHAIN_SERVICE: OnceLock<String> = OnceLock::new();

/// Stores keychain entries under `service`, the running app's identifier, so Mini-Me Canary's
/// keys stay apart from Mini-Me's. Only the first call takes effect.
pub fn use_keychain_service(service: &str) {
    let _ = KEYCHAIN_SERVICE.set(service.to_string());
}

#[derive(serde::Serialize)]
pub struct AccountName {
    id: &'static str,
    name: &'static str,
}

pub fn providers() -> Vec<AccountName> {
    named(&PROVIDERS)
}

pub fn key_accounts() -> Vec<AccountName> {
    named(&KEY_ACCOUNTS)
}

fn named(accounts: &[(&'static str, &'static str)]) -> Vec<AccountName> {
    accounts.iter().map(|&(id, name)| AccountName { id, name }).collect()
}

fn keychain_service() -> &'static str {
    KEYCHAIN_SERVICE.get().map_or(DEFAULT_KEYCHAIN_SERVICE, String::as_str)
}

pub fn provider_name(id: &str) -> &str {
    KEY_ACCOUNTS
        .iter()
        .find(|(account, _)| *account == id)
        .map_or(id, |(_, name)| name)
}

/// Whether `id` is an AI provider a model can be chosen from.
pub fn is_provider(id: &str) -> bool {
    PROVIDERS.iter().any(|(provider, _)| *provider == id)
}

/// Whether the keychain may hold a key for `id`.
pub fn is_key_account(id: &str) -> bool {
    KEY_ACCOUNTS.iter().any(|(account, _)| *account == id)
}

pub struct Secret(String);

impl Secret {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// The secret itself. Use it only to build the `secret.get` response.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(REDACTED)
    }
}

impl std::fmt::Display for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(REDACTED)
    }
}

/// Where the core looks up a provider's secret.
pub trait SecretSource: Send + Sync {
    fn get(&self, provider: &str) -> Option<Secret>;
}

/// API keys in the OS keychain, read on every request and never cached, so a key removed in
/// Settings stops working at once.
pub struct KeychainSecrets;

impl KeychainSecrets {
    fn entry(provider: &str) -> AppResult<keyring::Entry> {
        if !is_key_account(provider) {
            return Err(AppError::invalid_input(format!("Unknown provider {provider:?}.")));
        }
        keyring::Entry::new(keychain_service(), provider).map_err(keychain_error)
    }

    pub fn save(provider: &str, key: &str) -> AppResult<()> {
        let key = key.trim();
        if key.is_empty() {
            return Err(AppError::invalid_input("The API key is empty."));
        }
        Self::entry(provider)?.set_password(key).map_err(keychain_error)
    }

    /// Does nothing if there is no key.
    pub fn remove(provider: &str) -> AppResult<()> {
        match Self::entry(provider)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(keychain_error(e)),
        }
    }

    /// The key `account` holds, told apart from the keychain not being usable: `Ok(None)` is
    /// the entry being gone for good, an error is not knowing.
    pub fn find(account: &str) -> AppResult<Option<Secret>> {
        match Self::entry(account)?.get_password() {
            Ok(key) => Ok(Some(Secret::new(key))),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(keychain_error(e)),
        }
    }

    /// The key accounts that have a saved key.
    pub fn saved() -> Vec<String> {
        KEY_ACCOUNTS
            .iter()
            .filter(|(provider, _)| KeychainSecrets.get(provider).is_some())
            .map(|(provider, _)| provider.to_string())
            .collect()
    }
}

impl SecretSource for KeychainSecrets {
    fn get(&self, provider: &str) -> Option<Secret> {
        Self::entry(provider).ok()?.get_password().ok().map(Secret::new)
    }
}

/// Keychain errors carry no secret, only what went wrong.
fn keychain_error(error: keyring::Error) -> AppError {
    AppError::new("keychain", format!("The system keychain could not be used: {error}"))
}

#[cfg(test)]
pub mod test_support {
    use std::collections::HashMap;

    use super::*;

    /// A source with no secrets: every lookup finds nothing.
    pub struct NoSecrets;

    impl SecretSource for NoSecrets {
        fn get(&self, _provider: &str) -> Option<Secret> {
            None
        }
    }

    pub struct MemorySecrets(pub HashMap<String, String>);

    impl MemorySecrets {
        pub fn dummy() -> Self {
            Self(HashMap::from([("dummy".to_string(), "sk-dummy-0123456789".to_string())]))
        }
    }

    impl SecretSource for MemorySecrets {
        fn get(&self, provider: &str) -> Option<Secret> {
            self.0.get(provider).map(Secret::new)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_print_redacted() {
        let secret = Secret::new("sk-dummy-0123456789");
        assert_eq!(format!("{secret:?}"), REDACTED);
        assert_eq!(format!("{secret}"), REDACTED);
        assert_eq!(secret.expose(), "sk-dummy-0123456789");
    }
}
