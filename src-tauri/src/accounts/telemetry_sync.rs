//! The usage-data service client. Only a lost credential leads to a fresh identity.

use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::accounts::secrets::KeychainSecrets;
use crate::error::{AppError, AppResult};
use crate::protocol::new_id;

/// Unset in a build means nothing is ever sent.
const SERVICE_URL: Option<&str> = option_env!("MINI_ME_TELEMETRY_URL");

const TIMEOUT: Duration = Duration::from_secs(10);

const TOKEN_BYTES: usize = 32;

pub trait Service {
    fn post(&self, path: &str, token: Option<&str>, body: &Value) -> Result<Answer, SyncError>;
}

pub struct Answer {
    pub status: u16,
    pub body: Value,
    pub retry_after: Option<Duration>,
}

const LOOPBACK: [&str; 3] = ["localhost", "127.0.0.1", "[::1]"];

pub struct Http {
    base: String,
}

impl Http {
    pub fn configured() -> Result<Self, SyncError> {
        Ok(Self {
            base: service_url()?,
        })
    }
}

/// Follows no redirect: one would resend the body, message text included, to another host.
fn client() -> Result<reqwest::blocking::Client, SyncError> {
    reqwest::blocking::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| SyncError::Unreachable)
}

impl Service for Http {
    fn post(&self, path: &str, token: Option<&str>, body: &Value) -> Result<Answer, SyncError> {
        let base = &self.base;
        let mut request = client()?
            .post(format!("{base}{path}"))
            .timeout(TIMEOUT)
            .json(body);
        if let Some(token) = token {
            request = request.bearer_auth(token);
        }
        let response = request.send().map_err(|_| SyncError::Unreachable)?;
        let status = response.status().as_u16();
        let retry_after = response
            .headers()
            .get(reqwest::header::RETRY_AFTER)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.trim().parse::<u64>().ok())
            .map(Duration::from_secs);
        Ok(Answer {
            status,
            body: response.json().unwrap_or(Value::Null),
            retry_after,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RevokedBy {
    Itself,
    Administrator,
}

#[derive(Debug)]
pub enum SyncError {
    NotConfigured,
    Insecure,
    Keychain,
    Unreachable,
    CredentialLost,
    Revoked(RevokedBy),
    AlreadyEnrolled,
    Unrecorded,
    Unexpected,
}

/// False while another identity's registration holds the keychain: its credential proves only it.
pub fn credential_proves(active: Uuid, enrolling: Option<Uuid>) -> bool {
    enrolling.is_none_or(|registering| registering == active)
}

/// An unconfirmed identity is kept and registered again: `/v1/enroll` is idempotent per credential.
pub struct Attempt {
    pub installation_id: Uuid,
    pub confirmed: Result<(), SyncError>,
}

pub type RecordPending<'a> = &'a dyn Fn(Uuid) -> Result<(), SyncError>;

/// Enrolls nothing while `admin_revoked` stands.
pub fn ensure_identity(
    service: &dyn Service,
    pending: Option<Uuid>,
    channel: &str,
    admin_revoked: bool,
    record_pending: RecordPending,
) -> Result<Attempt, SyncError> {
    if admin_revoked {
        return Err(SyncError::Revoked(RevokedBy::Administrator));
    }
    let installation_id = match pending {
        // No credential left means `id` can never be proven again, so it is left behind.
        Some(id) => match held_credential() {
            Ok(_) => id,
            Err(SyncError::CredentialLost) => fresh_start(record_pending)?,
            Err(other) => return Err(other),
        },
        None => fresh_start(record_pending)?,
    };
    let Err(error) = enroll(service, installation_id, channel) else {
        return Ok(Attempt {
            installation_id,
            confirmed: Ok(()),
        });
    };
    if !matches!(
        error,
        SyncError::CredentialLost | SyncError::AlreadyEnrolled
    ) {
        return Ok(Attempt {
            installation_id,
            confirmed: Err(error),
        });
    }
    let installation_id = fresh_start(record_pending)?;
    let confirmed = enroll(service, installation_id, channel);
    Ok(Attempt {
        installation_id,
        confirmed,
    })
}

/// Records the new identity before dropping the old credential, never the other way round.
fn fresh_start(record_pending: RecordPending) -> Result<Uuid, SyncError> {
    let installation_id = new_id();
    record_pending(installation_id)?;
    forget_credential().map_err(|_| SyncError::Keychain)?;
    Ok(installation_id)
}

pub fn held_credential() -> Result<String, SyncError> {
    match KeychainSecrets::find_telemetry_token().map_err(|_| SyncError::Keychain)? {
        Some(held) => Ok(held.expose().to_string()),
        None => Err(SyncError::CredentialLost),
    }
}

fn enroll(service: &dyn Service, installation_id: Uuid, channel: &str) -> Result<(), SyncError> {
    let token = credential()?;
    let body = json!({
        "installation_id": installation_id,
        "channel": channel,
        "token_hash": token_hash(&token),
    });
    let answer = service.post("/v1/enroll", None, &body)?;
    match answer.status {
        200 | 201 => Ok(()),
        409 => Err(refusal(&answer.body)),
        429 => Err(SyncError::Unreachable),
        _ => Err(SyncError::Unexpected),
    }
}

fn refusal(body: &Value) -> SyncError {
    if let Some(by) = revoked_by(body) {
        return SyncError::Revoked(by);
    }
    match body["error"].as_str() {
        Some("already_enrolled") => SyncError::AlreadyEnrolled,
        _ => SyncError::Unexpected,
    }
}

pub fn revoked_by(body: &Value) -> Option<RevokedBy> {
    if body["error"].as_str() != Some("revoked") {
        return None;
    }
    match body["reason"].as_str() {
        Some("admin") => Some(RevokedBy::Administrator),
        _ => Some(RevokedBy::Itself),
    }
}

fn credential() -> Result<String, SyncError> {
    match held_credential() {
        Err(SyncError::CredentialLost) => {
            let token = new_token().map_err(|_| SyncError::Keychain)?;
            KeychainSecrets::save_telemetry_token(&token).map_err(|_| SyncError::Keychain)?;
            Ok(token)
        }
        held => held,
    }
}

fn forget_credential() -> AppResult<()> {
    KeychainSecrets::remove_telemetry_token()
}

fn new_token() -> AppResult<String> {
    let mut bytes = [0u8; TOKEN_BYTES];
    getrandom::fill(&mut bytes)
        .map_err(|_| AppError::new("keychain", "A telemetry credential could not be generated."))?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

fn token_hash(token: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(token.as_bytes()))
}

fn service_url() -> Result<String, SyncError> {
    match SERVICE_URL {
        Some(url) if !url.trim().is_empty() => checked_url(url),
        _ => Err(SyncError::NotConfigured),
    }
}

/// Plain HTTP is refused except to loopback.
fn checked_url(configured: &str) -> Result<String, SyncError> {
    let url = configured.trim().trim_end_matches('/');
    if url.is_empty() {
        return Err(SyncError::NotConfigured);
    }
    if url.starts_with("https://") || loopback(url) {
        return Ok(url.to_string());
    }
    Err(SyncError::Insecure)
}

fn loopback(url: &str) -> bool {
    let Some(authority) = url.strip_prefix("http://") else {
        return false;
    };
    let authority = authority.split(['/', '?', '#']).next().unwrap_or(authority);
    let host = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    let host = match host.rsplit_once(':') {
        Some((before, port)) if !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) => {
            before
        }
        _ => host,
    };
    LOOPBACK.contains(&host)
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    use super::*;

    #[test]
    fn nothing_is_sent_to_an_address_that_would_carry_it_in_the_clear() {
        assert_eq!(
            checked_url("https://usage.example.org/").unwrap(),
            "https://usage.example.org"
        );
        assert!(matches!(
            checked_url("http://usage.example.org"),
            Err(SyncError::Insecure)
        ));
        assert!(matches!(checked_url(""), Err(SyncError::NotConfigured)));

        assert_eq!(
            checked_url("http://localhost:8787").unwrap(),
            "http://localhost:8787"
        );
        assert!(checked_url("http://127.0.0.1:8787").is_ok());
        assert!(checked_url("http://[::1]:8787").is_ok());
        assert!(matches!(
            checked_url("http://localhost.example.org"),
            Err(SyncError::Insecure)
        ));
        assert!(matches!(
            checked_url("http://localhost@example.org"),
            Err(SyncError::Insecure)
        ));
    }

    #[test]
    fn a_redirect_is_never_followed_wherever_it_points() {
        let elsewhere = TcpListener::bind("127.0.0.1:0").unwrap();
        elsewhere.set_nonblocking(true).unwrap();
        let moved_to = format!("https://{}/v1/ingest", elsewhere.local_addr().unwrap());

        let redirecting = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", redirecting.local_addr().unwrap());
        std::thread::spawn(move || {
            let (mut answered, _) = redirecting.accept().unwrap();
            answered
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let _ = answered.read(&mut [0u8; 4096]);
            let answer = format!(
                "HTTP/1.1 307 Temporary Redirect\r\nLocation: {moved_to}\r\n\
                 Content-Length: 0\r\nConnection: close\r\n\r\n"
            );
            let _ = answered.write_all(answer.as_bytes());
        });

        let answer = Http { base }
            .post(
                "/v1/ingest",
                Some("held"),
                &json!({ "messages": ["what a user wrote"] }),
            )
            .unwrap();

        assert_eq!(
            answer.status, 307,
            "the redirect is the answer, not a request to where it points"
        );
        assert!(
            elsewhere.accept().is_err(),
            "the message text reached another host"
        );
    }

    struct Unreached;

    impl Service for Unreached {
        fn post(&self, _: &str, _: Option<&str>, _: &Value) -> Result<Answer, SyncError> {
            panic!("no request belongs in this case");
        }
    }

    fn unrecordable(_: Uuid) -> Result<(), SyncError> {
        Err(SyncError::Unrecorded)
    }

    #[test]
    fn nothing_is_registered_for_an_identity_that_could_not_be_written_down_first() {
        let attempt = ensure_identity(&Unreached, None, "dev", false, &unrecordable);
        assert!(
            matches!(attempt, Err(SyncError::Unrecorded)),
            "{:?}",
            attempt.err()
        );
    }

    #[test]
    fn the_service_reports_who_revoked_an_identity() {
        let admin = json!({ "error": "revoked", "reason": "admin" });
        assert!(matches!(
            refusal(&admin),
            SyncError::Revoked(RevokedBy::Administrator)
        ));
        let own = json!({ "error": "revoked", "reason": "self" });
        assert!(matches!(
            refusal(&own),
            SyncError::Revoked(RevokedBy::Itself)
        ));
        let taken = json!({ "error": "already_enrolled" });
        assert!(matches!(refusal(&taken), SyncError::AlreadyEnrolled));
    }

    #[test]
    fn a_token_is_hashed_the_way_the_service_looks_it_up() {
        // The service looks an installation up by this hash (docs/usage-data-api-contract.md).
        assert_eq!(
            token_hash("token"),
            "PEaenWxYddN6Q_NT1PiOYfz4EsZu7jRXRlpAsNpBU-A"
        );
    }
}
