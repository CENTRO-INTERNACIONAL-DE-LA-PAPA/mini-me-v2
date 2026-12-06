//! The usage-data service client: enrolling this installation, and telling apart the reasons a
//! call can fail -- which the app answers very differently. Only a credential that can never be
//! proven again leads to a fresh identity; a credential the service refuses while it is still
//! held locally does not.

use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::Deserialize;
use serde_json::{Value, json};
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

/// One call to the service. Everything that talks to it goes through this, so a test can answer
/// without a service running anywhere.
pub trait Service {
    /// POSTs `body` to `path`, presenting `token` as the bearer when the endpoint is
    /// authenticated.
    fn post(&self, path: &str, token: Option<&str>, body: &Value) -> Result<Answer, SyncError>;
}

/// What the service answered.
pub struct Answer {
    pub status: u16,
    pub body: Value,
    /// How long `Retry-After` asked the caller to wait before trying again, when it said.
    pub retry_after: Option<Duration>,
}

/// The addresses that never leave the machine, which is what makes plain HTTP acceptable for a
/// service a developer runs beside the app.
const LOOPBACK: [&str; 3] = ["localhost", "127.0.0.1", "[::1]"];

/// The service over HTTPS, at the address the environment names.
pub struct Http {
    base: String,
}

impl Http {
    /// Fails while no address is configured, which is what keeps the app from sending anything
    /// anywhere until one is.
    pub fn configured() -> Result<Self, SyncError> {
        Ok(Self { base: service_url()? })
    }
}

/// A client that follows no redirect at all. The one configured address is the only place the
/// usage-data service answers from, so it has no reason to send a call elsewhere; following one
/// would resend the body -- an ingest batch's titles and message text -- to whatever host the
/// `Location` names, which stripping the bearer token does nothing to prevent. A `3xx` is
/// therefore read as the unexpected answer it is.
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
    /// The configured address is not encrypted, so nothing is sent to it either.
    Insecure,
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
    /// The identity about to be registered could not be written down first, so no credential was
    /// minted for it.
    Unrecorded,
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
        SyncError::Keychain | SyncError::Unreachable | SyncError::Unrecorded => NextStep::Wait,
        SyncError::NotConfigured
        | SyncError::Insecure
        | SyncError::Revoked(_)
        | SyncError::Unexpected => NextStep::Stop,
    }
}

/// Whether the credential in the keychain can prove `active`.
///
/// A registration started in place of `active` -- the only thing `enrolling` ever holds for a
/// different identity -- emptied the keychain and minted a credential for the identity it is
/// registering. That credential proves only that one, so a row queued under `active` presented
/// with it would be stored by the service under the other identity: the attribution this whole
/// design exists to keep straight. Nothing is sent or reported as `active` until the registration
/// settles and `active` is whichever identity it left behind.
pub fn credential_proves(active: Uuid, enrolling: Option<Uuid>) -> bool {
    enrolling.is_none_or(|registering| registering == active)
}

/// One registration attempt: the identity it used, and whether the service confirmed it.
///
/// The identity comes back whether or not the attempt was confirmed, and the caller is expected
/// to keep an unconfirmed one: `/v1/enroll` is idempotent for the credential already in the
/// keychain, so the same identity can be registered again until an answer arrives. Minting
/// another one instead would strand whatever the first request did reach the service with.
pub struct Attempt {
    pub installation_id: Uuid,
    pub confirmed: Result<(), SyncError>,
}

/// Writes down the identity a registration is about to mint a credential for, durably enough to
/// survive the app stopping, before that credential exists anywhere.
pub type RecordPending<'a> = &'a dyn Fn(Uuid) -> Result<(), SyncError>;

/// Registers the identity this installation shares under. `pending` is an identity minted for an
/// earlier attempt that was never confirmed, to be registered again; a different identity comes
/// back only when the credential `pending` was minted with can never be used again, and that
/// one's data is then left behind rather than claimed.
///
/// Nothing at all is enrolled while `admin_revoked` stands, however the consent toggles move.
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
        // Registering it again needs the credential it was registered with. Nothing in the
        // keychain means that one can never be proven again, so it is left behind -- with
        // anything already synced under it -- rather than patched up with a token the service
        // never issued it.
        Some(id) => match held_credential() {
            Ok(_) => id,
            Err(SyncError::CredentialLost) => fresh_start(record_pending)?,
            Err(other) => return Err(other),
        },
        None => fresh_start(record_pending)?,
    };
    let Err(error) = enroll(service, installation_id, channel) else {
        return Ok(Attempt { installation_id, confirmed: Ok(()) });
    };
    if next_step(&error, admin_revoked) != NextStep::EnrollAfresh {
        return Ok(Attempt { installation_id, confirmed: Err(error) });
    }
    let installation_id = fresh_start(record_pending)?;
    let confirmed = enroll(service, installation_id, channel);
    Ok(Attempt { installation_id, confirmed })
}

/// The two consent tiers as the user has them set, which the service stores and enforces for
/// itself: until it is told, a freshly enrolled identity shares neither.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Consented {
    pub share_metrics: bool,
    pub share_history: bool,
}

/// How the service answers a consent update it refuses.
#[derive(Deserialize)]
struct Standing {
    current_rev: u64,
    share_metrics: bool,
    share_history: bool,
}

/// Tells the service what the user consented to, returning the revision it holds afterward --
/// which the caller persists, so the next update names the right one.
///
/// `expected_rev` makes the update a compare-and-swap. A refusal carries the state that stands:
/// when that is already what was asked for there is nothing left to do, and otherwise the update
/// is made once more against the revision the refusal named.
///
/// `want` is asked again before that second update, never reused from the first: a refusal means
/// the revision moved while this call was in flight, which is exactly when the user may have
/// turned a tier off. Replaying the state the call started with would re-assert sharing the user
/// has since withdrawn.
pub fn report_consent(
    service: &dyn Service,
    token: &str,
    want: &dyn Fn() -> Consented,
    expected_rev: u64,
) -> Result<Reported, SyncError> {
    let asked = want();
    let standing = match update_consent(service, token, asked, expected_rev)? {
        Ok(rev) => return Ok(Reported { rev, consent: asked }),
        Err(standing) => standing,
    };
    let now = want();
    if (standing.share_metrics, standing.share_history) == (now.share_metrics, now.share_history) {
        return Ok(Reported { rev: standing.current_rev, consent: now });
    }
    let rev = update_consent(service, token, now, standing.current_rev)?
        .map_err(|_| SyncError::Unexpected)?;
    Ok(Reported { rev, consent: now })
}

/// The revision the service holds afterward, and the consent that produced it -- which the
/// caller compares against what `Settings` says now before recording the service as up to date.
pub struct Reported {
    pub rev: u64,
    pub consent: Consented,
}

/// `Ok(rev)` when the update applied, `Err(standing)` when the revision it named was stale.
fn update_consent(
    service: &dyn Service,
    token: &str,
    want: Consented,
    expected_rev: u64,
) -> Result<Result<u64, Standing>, SyncError> {
    let body = json!({
        "share_metrics": want.share_metrics,
        "share_history": want.share_history,
        "expected_rev": expected_rev,
    });
    let answer = service.post("/v1/consent", Some(token), &body)?;
    match answer.status {
        200 => match answer.body.get("consent_rev").and_then(Value::as_u64) {
            Some(rev) => Ok(Ok(rev)),
            None => Err(SyncError::Unexpected),
        },
        409 => match serde_json::from_value::<Standing>(answer.body) {
            Ok(standing) => Ok(Err(standing)),
            Err(_) => Err(SyncError::Unexpected),
        },
        401 => Err(refusal(serde_json::from_value(answer.body).ok())),
        429 => Err(SyncError::Unreachable),
        _ => Err(SyncError::Unexpected),
    }
}

/// Names a new identity, writes it down, and only then drops whatever credential is held;
/// nothing of the old one is carried over.
///
/// The order is the point. A credential the keychain holds proves whichever identity it was
/// minted for, and the drainer presents it for whatever identity `Settings` names: between
/// minting one and recording the identity it belongs to there must be no instant at all, or an
/// app that stops in it comes back presenting the new identity's credential for the old
/// identity's queue -- storing one tenant's conversations under another's.
fn fresh_start(record_pending: RecordPending) -> Result<Uuid, SyncError> {
    let installation_id = new_id();
    record_pending(installation_id)?;
    forget_credential().map_err(|_| SyncError::Keychain)?;
    Ok(installation_id)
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
pub fn enroll(
    service: &dyn Service,
    installation_id: Uuid,
    channel: &str,
) -> Result<(), SyncError> {
    let token = credential()?;
    let body = json!({
        "installation_id": installation_id,
        "channel": channel,
        "token_hash": token_hash(&token),
    });
    let answer = service.post("/v1/enroll", None, &body)?;
    match answer.status {
        200 | 201 => Ok(()),
        409 => Err(refusal(serde_json::from_value(answer.body).ok())),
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
        Ok(url) => checked_url(&url),
        Err(_) => Err(SyncError::NotConfigured),
    }
}

/// The address to send to, refused unless it is encrypted. The bearer token travels in every
/// authenticated request and message text travels in the ingest body, so an `http://` address
/// would hand both to anything on the path. Loopback is the one exception: it reaches no network
/// at all, and refusing it would leave no way to run the service beside the app while building it.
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

/// Whether `url` is plain HTTP to this machine and nowhere else. The host is taken apart by hand
/// rather than matched as a prefix: `http://localhost.example.com` is somebody else's server.
fn loopback(url: &str) -> bool {
    let Some(authority) = url.strip_prefix("http://") else {
        return false;
    };
    let authority = authority.split(['/', '?', '#']).next().unwrap_or(authority);
    let host = authority.rsplit_once('@').map_or(authority, |(_, host)| host);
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
    use std::sync::Mutex;

    use super::*;

    /// Stands in for the service, keeping consent the way it really does: a state that starts
    /// shared-nothing, a revision that only advances, and a refusal carrying what stands.
    struct FakeConsent {
        stored: Mutex<(Consented, u64)>,
        calls: Mutex<usize>,
    }

    impl FakeConsent {
        fn holding(share_metrics: bool, share_history: bool, rev: u64) -> Self {
            Self {
                stored: Mutex::new((Consented { share_metrics, share_history }, rev)),
                calls: Mutex::new(0),
            }
        }

        fn consent(&self) -> Consented {
            self.stored.lock().unwrap().0
        }

        /// How many requests the last call took, counted from zero again.
        fn requests(&self) -> usize {
            std::mem::take(&mut *self.calls.lock().unwrap())
        }
    }

    impl Service for FakeConsent {
        fn post(&self, path: &str, token: Option<&str>, body: &Value) -> Result<Answer, SyncError> {
            assert_eq!(path, "/v1/consent");
            assert_eq!(token, Some("held"), "the consent call is authenticated");
            *self.calls.lock().unwrap() += 1;
            let mut stored = self.stored.lock().unwrap();
            let want = Consented {
                share_metrics: body["share_metrics"].as_bool().unwrap(),
                share_history: body["share_history"].as_bool().unwrap(),
            };
            if body["expected_rev"].as_u64().unwrap() != stored.1 {
                return Ok(Answer {
                    status: 409,
                    body: json!({
                        "current_rev": stored.1,
                        "share_metrics": stored.0.share_metrics,
                        "share_history": stored.0.share_history,
                    }),
                    retry_after: None,
                });
            }
            *stored = (want, stored.1 + 1);
            Ok(Answer { status: 200, body: json!({ "consent_rev": stored.1 }), retry_after: None })
        }
    }

    /// What `Settings` says, as the consent call reads it: a closure, so a test can change it
    /// between the first request and the retry the way a second toggle would.
    fn fixed(want: Consented) -> impl Fn() -> Consented {
        move || want
    }

    #[test]
    fn the_service_is_told_what_was_consented_to_however_stale_the_revision() {
        // A freshly enrolled identity shares nothing until it is told otherwise.
        let service = FakeConsent::holding(false, false, 0);
        let metrics_only = Consented { share_metrics: true, share_history: false };
        assert_eq!(report_consent(&service, "held", &fixed(metrics_only), 0).unwrap().rev, 1);
        assert_eq!(service.consent(), metrics_only);
        assert_eq!(service.requests(), 1);

        let both = Consented { share_metrics: true, share_history: true };
        assert_eq!(report_consent(&service, "held", &fixed(both), 1).unwrap().rev, 2);
        assert_eq!(service.consent(), both);
        service.requests();

        // The stored revision has moved on without this app knowing, so its update is refused.
        *service.stored.lock().unwrap() = (both, 5);
        let history_only = Consented { share_metrics: false, share_history: true };
        assert_eq!(
            report_consent(&service, "held", &fixed(history_only), 2).unwrap().rev,
            6,
            "the refusal carried the revision that stands, and the update was made again on it"
        );
        assert_eq!(service.consent(), history_only);
        assert_eq!(service.requests(), 2);

        // A refusal whose state is already the one asked for leaves nothing to do.
        *service.stored.lock().unwrap() = (history_only, 9);
        assert_eq!(report_consent(&service, "held", &fixed(history_only), 6).unwrap().rev, 9);
        assert_eq!(service.requests(), 1, "nothing is sent twice to say what already stands");
    }

    #[test]
    fn a_retried_consent_update_says_what_stands_now_not_what_it_set_out_to_say() {
        // Sharing everything, and a call that sets out to say so.
        let service = FakeConsent::holding(true, true, 3);
        let both = Consented { share_metrics: true, share_history: true };
        let metrics_only = Consented { share_metrics: true, share_history: false };

        // History is turned off while that call is in flight, which is also what moved the
        // revision out from under it: its retry must not re-assert the sharing just withdrawn.
        let withdrawn = Mutex::new(false);
        let want = || {
            if std::mem::replace(&mut *withdrawn.lock().unwrap(), true) { metrics_only } else { both }
        };
        let reported = report_consent(&service, "held", &want, 2).unwrap();

        assert_eq!(service.consent(), metrics_only, "history stayed off");
        assert_eq!(reported.consent, metrics_only);
        assert_eq!(reported.rev, 4);
    }

    #[test]
    fn nothing_is_sent_to_an_address_that_would_carry_it_in_the_clear() {
        assert_eq!(checked_url("https://usage.example.org/").unwrap(), "https://usage.example.org");
        assert!(matches!(checked_url("http://usage.example.org"), Err(SyncError::Insecure)));
        assert!(matches!(checked_url(""), Err(SyncError::NotConfigured)));

        // Loopback never reaches a network, so the service can be run beside the app in the open.
        assert_eq!(checked_url("http://localhost:8787").unwrap(), "http://localhost:8787");
        assert!(checked_url("http://127.0.0.1:8787").is_ok());
        assert!(checked_url("http://[::1]:8787").is_ok());
        // A host that only begins like loopback is somebody else's server.
        assert!(matches!(checked_url("http://localhost.example.org"), Err(SyncError::Insecure)));
        assert!(matches!(checked_url("http://localhost@example.org"), Err(SyncError::Insecure)));
    }

    #[test]
    fn a_redirect_is_never_followed_wherever_it_points() {
        // Encrypted and still somebody else's host: the body -- the titles and message text of
        // an ingest batch -- is what must not arrive there, and no scheme makes that acceptable.
        let elsewhere = TcpListener::bind("127.0.0.1:0").unwrap();
        elsewhere.set_nonblocking(true).unwrap();
        let moved_to = format!("https://{}/v1/ingest", elsewhere.local_addr().unwrap());

        let redirecting = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", redirecting.local_addr().unwrap());
        std::thread::spawn(move || {
            let (mut answered, _) = redirecting.accept().unwrap();
            answered.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            let _ = answered.read(&mut [0u8; 4096]);
            let answer = format!(
                "HTTP/1.1 307 Temporary Redirect\r\nLocation: {moved_to}\r\n\
                 Content-Length: 0\r\nConnection: close\r\n\r\n"
            );
            let _ = answered.write_all(answer.as_bytes());
        });

        let answer = Http { base }
            .post("/v1/ingest", Some("held"), &json!({ "messages": ["what a user wrote"] }))
            .unwrap();

        assert_eq!(
            answer.status, 307,
            "the redirect is the answer, not a request to where it points"
        );
        assert!(elsewhere.accept().is_err(), "the message text reached another host");
    }

    /// Answers nothing: the cases it is used for are settled before any request is made.
    struct Unreached;

    impl Service for Unreached {
        fn post(&self, _: &str, _: Option<&str>, _: &Value) -> Result<Answer, SyncError> {
            panic!("no request belongs in this case");
        }
    }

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
        let refused = ensure_identity(&Unreached, None, "dev", true, &unrecordable).err();
        assert!(
            matches!(refused, Some(SyncError::Revoked(RevokedBy::Administrator))),
            "{refused:?}"
        );
    }

    /// Stands in for a `Settings` save that fails, which must stop the registration before it
    /// mints anything.
    fn unrecordable(_: Uuid) -> Result<(), SyncError> {
        Err(SyncError::Unrecorded)
    }

    #[test]
    fn nothing_is_registered_for_an_identity_that_could_not_be_written_down_first() {
        // `Unreached` panics on any request, so reaching the service at all is the failure: the
        // identity has to be recorded before a credential is minted and offered for it.
        let attempt = ensure_identity(&Unreached, None, "dev", false, &unrecordable);
        assert!(matches!(attempt, Err(SyncError::Unrecorded)), "{:?}", attempt.err());
        assert_eq!(next_step(&SyncError::Unrecorded, false), NextStep::Wait);
    }

    #[test]
    fn a_credential_minted_for_a_replacement_identity_proves_nothing_for_the_one_it_replaces() {
        let active = new_id();
        assert!(credential_proves(active, None));
        assert!(credential_proves(active, Some(active)), "the same identity, registered again");
        assert!(
            !credential_proves(active, Some(new_id())),
            "the keychain was emptied for the identity being registered, so it holds only its own"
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
