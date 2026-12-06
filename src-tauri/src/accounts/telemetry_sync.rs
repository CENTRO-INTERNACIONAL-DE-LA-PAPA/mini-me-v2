//! The usage-data service client: enrolling this installation, and telling apart the reasons a
//! call can fail -- which the app answers very differently. Only a credential that can never be
//! proven again leads to a fresh identity; a credential the service refuses while it is still
//! held locally does not.

use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::accounts::secrets::{KeychainSecrets, TELEMETRY_TOKEN};
use crate::error::{AppError, AppResult};
use crate::protocol::new_id;

/// Where the service runs. There is no default: until an address is configured, nothing is sent
/// anywhere, whatever the consent toggles say.
const SERVICE_URL: &str = "MINI_ME_TELEMETRY_URL";

/// Enrolling is one small request; a slow network must not hold a Settings toggle open.
const TIMEOUT: Duration = Duration::from_secs(10);

/// 256 bits, as the API contract asks of the token.
const TOKEN_BYTES: usize = 32;

/// Who revoked an identity, which decides whether the app may ever enroll again on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RevokedBy {
    /// The app's own earlier "stop sharing": it already knows, and nothing here is a surprise.
    Itself,
    /// An administrative action the app did not ask for, which it must not work around.
    Administrator,
}

/// Why a call to the service did not go through.
#[derive(Debug)]
pub enum SyncError {
    /// No service address is configured, so nothing is sent at all.
    NotConfigured,
    /// The keychain could not be used this time; whatever it holds may well still be there.
    Keychain,
    /// The service could not be reached, did not answer in time, or asked for a slower pace.
    Unreachable,
    /// The keychain holds nothing for this installation: its identity can never be proven again.
    CredentialLost,
    /// The service holds this identity as revoked.
    Revoked(RevokedBy),
    /// The service already holds a different credential for this identity.
    AlreadyEnrolled,
    /// An answer this version does not understand.
    Unexpected,
}

/// What the app does after a failed call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NextStep {
    /// Leave everything queued and try again on the next drain.
    Wait,
    /// Register a fresh identity and sync new data under it.
    EnrollAfresh,
    /// Share nothing until the user does something about it.
    Stop,
}

/// Only a credential that can never be presented again earns a fresh identity. A revocation
/// never does: the app still holds its credential, the service simply refuses it, and minting a
/// new identity in answer would undo exactly what the revocation was for. An administrative
/// revocation the app remembers stops even the lost-credential path, so turning a consent toggle
/// off and back on cannot quietly route around it.
pub fn next_step(error: &SyncError, admin_revoked: bool) -> NextStep {
    match error {
        _ if admin_revoked => NextStep::Stop,
        SyncError::CredentialLost | SyncError::AlreadyEnrolled => NextStep::EnrollAfresh,
        SyncError::Keychain | SyncError::Unreachable => NextStep::Wait,
        SyncError::NotConfigured | SyncError::Revoked(_) | SyncError::Unexpected => NextStep::Stop,
    }
}

/// The identity this installation shares under, enrolling one if it has none yet. `current` is
/// what `Settings` holds; a different identity comes back only when the one it named can never
/// be used again, and that one's data is then left behind rather than claimed.
///
/// Nothing at all is enrolled while `admin_revoked` stands, however the consent toggles move.
pub fn ensure_identity(
    current: Option<Uuid>,
    channel: &str,
    admin_revoked: bool,
) -> Result<Uuid, SyncError> {
    if admin_revoked {
        return Err(SyncError::Revoked(RevokedBy::Administrator));
    }
    let installation_id = match current {
        // A known identity needs the credential that proves it. Nothing in the keychain means
        // it can never be proven again, so it is left behind -- with everything already synced
        // under it -- rather than patched up with a token the service never issued it.
        Some(id) => match held_credential() {
            Ok(_) => id,
            Err(SyncError::CredentialLost) => fresh_start()?,
            Err(other) => return Err(other),
        },
        None => fresh_start()?,
    };
    let Err(error) = enroll(installation_id, channel) else {
        return Ok(installation_id);
    };
    if next_step(&error, admin_revoked) != NextStep::EnrollAfresh {
        return Err(error);
    }
    let fresh = fresh_start()?;
    enroll(fresh, channel)?;
    Ok(fresh)
}

/// Drops whatever credential is held and names a new identity for it; nothing of the old one is
/// carried over.
fn fresh_start() -> Result<Uuid, SyncError> {
    forget_credential().map_err(|_| SyncError::Keychain)?;
    Ok(new_id())
}

/// The credential an authenticated call presents. Nothing in the keychain is told apart from
/// not being able to ask: only the first can ever lead to a new identity.
pub fn held_credential() -> Result<String, SyncError> {
    match KeychainSecrets::find(TELEMETRY_TOKEN).map_err(|_| SyncError::Keychain)? {
        Some(held) => Ok(held.expose().to_string()),
        None => Err(SyncError::CredentialLost),
    }
}

/// Registers `installation_id`, reusing the credential already stored when there is one -- that
/// retry is what makes a lost answer harmless -- and generating and storing one first when there
/// is not, so the credential exists locally before anything is told about it.
pub fn enroll(installation_id: Uuid, channel: &str) -> Result<(), SyncError> {
    let base = service_url()?;
    let token = credential()?;
    let body = serde_json::json!({
        "installation_id": installation_id,
        "channel": channel,
        "token_hash": token_hash(&token),
    });
    let response = reqwest::blocking::Client::new()
        .post(format!("{base}/v1/enroll"))
        .timeout(TIMEOUT)
        .json(&body)
        .send()
        .map_err(|_| SyncError::Unreachable)?;
    match response.status().as_u16() {
        200 | 201 => Ok(()),
        409 => Err(refusal(response.json::<Refusal>().ok())),
        429 => Err(SyncError::Unreachable),
        _ => Err(SyncError::Unexpected),
    }
}

/// How the service names a refusal it can explain.
#[derive(Deserialize)]
struct Refusal {
    error: String,
    reason: Option<String>,
}

fn refusal(body: Option<Refusal>) -> SyncError {
    match body {
        Some(refusal) if refusal.error == "revoked" => match refusal.reason.as_deref() {
            Some("admin") => SyncError::Revoked(RevokedBy::Administrator),
            _ => SyncError::Revoked(RevokedBy::Itself),
        },
        Some(refusal) if refusal.error == "already_enrolled" => SyncError::AlreadyEnrolled,
        _ => SyncError::Unexpected,
    }
}

/// The credential in the keychain, or a fresh one stored there first.
fn credential() -> Result<String, SyncError> {
    if let Some(held) = KeychainSecrets::find(TELEMETRY_TOKEN).map_err(|_| SyncError::Keychain)? {
        return Ok(held.expose().to_string());
    }
    let token = new_token().map_err(|_| SyncError::Keychain)?;
    KeychainSecrets::save(TELEMETRY_TOKEN, &token).map_err(|_| SyncError::Keychain)?;
    Ok(token)
}

fn forget_credential() -> AppResult<()> {
    KeychainSecrets::remove(TELEMETRY_TOKEN)
}

fn new_token() -> AppResult<String> {
    let mut bytes = [0u8; TOKEN_BYTES];
    getrandom::fill(&mut bytes)
        .map_err(|_| AppError::new("keychain", "A telemetry credential could not be generated."))?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

/// What the service stores and looks an installation up by; the token itself never leaves here.
fn token_hash(token: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(token.as_bytes()))
}

fn service_url() -> Result<String, SyncError> {
    match std::env::var(SERVICE_URL) {
        Ok(url) if !url.trim().is_empty() => Ok(url.trim().trim_end_matches('/').to_string()),
        _ => Err(SyncError::NotConfigured),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_credential_that_can_never_be_proven_again_earns_a_fresh_identity() {
        let lost = SyncError::CredentialLost;
        assert_eq!(next_step(&lost, false), NextStep::EnrollAfresh);
        assert_eq!(
            next_step(&SyncError::Revoked(RevokedBy::Itself), false),
            NextStep::Stop,
            "the app still holds the credential the service refused"
        );
        assert_eq!(next_step(&SyncError::Revoked(RevokedBy::Administrator), false), NextStep::Stop);
        assert_eq!(next_step(&SyncError::Unreachable, false), NextStep::Wait);
        assert_eq!(
            next_step(&SyncError::Keychain, false),
            NextStep::Wait,
            "not being able to ask the keychain is not the credential being gone"
        );

        // Remembered administrative revocation: nothing enrolls, not even the one case that
        // otherwise would, so turning a toggle off and back on cannot work around it.
        assert_eq!(next_step(&lost, true), NextStep::Stop);
        assert_eq!(next_step(&SyncError::AlreadyEnrolled, true), NextStep::Stop);
        let refused = ensure_identity(None, "dev", true);
        assert!(
            matches!(refused, Err(SyncError::Revoked(RevokedBy::Administrator))),
            "{refused:?}"
        );
    }

    #[test]
    fn the_service_reports_who_revoked_an_identity() {
        let admin = serde_json::from_str::<Refusal>(r#"{"error":"revoked","reason":"admin"}"#);
        assert!(matches!(
            refusal(admin.ok()),
            SyncError::Revoked(RevokedBy::Administrator)
        ));
        let own = serde_json::from_str::<Refusal>(r#"{"error":"revoked","reason":"self"}"#);
        assert!(matches!(refusal(own.ok()), SyncError::Revoked(RevokedBy::Itself)));
        let taken = serde_json::from_str::<Refusal>(r#"{"error":"already_enrolled"}"#);
        assert!(matches!(refusal(taken.ok()), SyncError::AlreadyEnrolled));
    }

    #[test]
    fn a_token_is_hashed_the_way_the_service_looks_it_up() {
        // The SHA-256 of the token as it travels in the Authorization header, base64url without
        // padding -- the service looks an installation up by exactly this, so the two have to
        // agree (services/telemetry/src/tokens.ts).
        assert_eq!(token_hash("token"), "PEaenWxYddN6Q_NT1PiOYfz4EsZu7jRXRlpAsNpBU-A");
    }
}
