//! The Jellyfesh Pro server (ADR-0043): what the apps send it and how they
//! check what it answers.
//!
//! The server is a Cloudflare Worker on the owner's account
//! (`server/pro/`). It signs devices in with a code, enforces the code's
//! device limit, and remembers each device until the owner signs it out.
//! The owner's signed list says where it is and which keys sign its answers
//! ([`Server`], [`crate::list::List::server`]; ADR-0054), so the owner can set
//! it up, move it or stop it without a new release. An address built into the
//! app (`JF_PRO_SERVER_URL`, with `JF_PRO_SERVER_KEYS` written like
//! `JF_LICENCE_PUBLIC_KEYS`) holds while no list names one. Without either,
//! an app reads only the list and sends nothing.
//!
//! * **Requests** are `POST {server}/v1/activate` (Enter Code),
//!   `/v1/check` (the launch check) and `/v1/leave` (Remove Code), with
//!   [`request_body`]: the code's hash and [`CodeProof`] (never the code), a
//!   random id of this install, a random nonce, and the device's platform,
//!   system, model and Jellyfesh version.
//! * **Answers** are signed like the list, by the server's own key, over
//!   [`ANSWER_CONTEXT`] and the payload's exact bytes:
//!   `{"format": 1, "key_id": 1, "payload": "{…}", "signature": "…"}`. The
//!   payload repeats the nonce, hash and device id it answers, so an answer
//!   can't be replayed to another request or device, and a proxy that
//!   intercepts the connection can't write one.
//! * **Admin requests** from the owner's controller are signed with the
//!   owner's list key over [`ADMIN_CONTEXT`], with the time and a nonce
//!   (the Worker checks both); the Rust side only makes them for the golden
//!   vectors.
//!
//! A device signed in to an account (ADR-0057) asks `/v1/check` and
//! `/v1/leave` too, with the account's id where a code's hash stands and its
//! own secret where the proof does; what else it asks is in
//! [`crate::account`].

use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};

use crate::PublicKey;
use crate::codes::{CodeHash, CodeProof};

/// The signed-message prefix of the server's answers.
pub const ANSWER_CONTEXT: &[u8] = b"jellyfesh pro server v1\0";
/// The signed-message prefix of the controller's admin requests.
pub const ADMIN_CONTEXT: &[u8] = b"jellyfesh pro admin v1\0";
/// The answer format this crate reads and writes.
pub const ANSWER_FORMAT: u32 = 1;
/// The most of an answer an app reads.
pub const MAX_ANSWER_BYTES: usize = 64 * 1024;
/// Random bytes in a request's nonce.
pub const NONCE_BYTES: usize = 16;
/// Random bytes in an install's device id.
pub const DEVICE_ID_BYTES: usize = 16;
/// The longest system or model text a request carries.
pub const MAX_TEXT: usize = 64;

/// A Pro server: where it is, and the keys that sign its answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Server {
    /// Its address, without a slash at the end: `https://….workers.dev`.
    pub url: String,
    pub keys: Vec<PublicKey>,
}

impl Server {
    /// The server a signed list names with `url` and `keys` (written like
    /// `JF_PRO_SERVER_KEYS`), or `None` when it is not one an app uses. Only
    /// a host with `https://` counts, with a port if it has one and nothing
    /// after it; with `local`, so does `http://` to this computer (a list the
    /// tests serve from there).
    pub fn named(url: &str, keys: &str, local: bool) -> Option<Server> {
        let url = url.strip_suffix('/').unwrap_or(url);
        let host = match url.strip_prefix("https://") {
            Some(host) => host,
            None => url
                .strip_prefix("http://")
                .filter(|host| local && is_this_computer(host))?,
        };
        let (name, port) = match host.split_once(':') {
            Some((name, port)) => (name, Some(port)),
            None => (host, None),
        };
        let named = !name.is_empty()
            && name.len() <= 253
            && name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.'));
        let ported = port.is_none_or(|port| {
            port.bytes().all(|b| b.is_ascii_digit()) && port.parse::<u16>().is_ok_and(|port| port > 0)
        });
        let keys = crate::parse_public_keys(keys)
            .ok()
            .filter(|keys| !keys.is_empty())?;
        (named && ported).then(|| Server {
            url: url.to_owned(),
            keys,
        })
    }

    /// Whether `key` (as [`crate::public_key_text`] writes it) signs this
    /// server's answers.
    pub fn has_key(&self, key: &str) -> bool {
        self.keys.iter().any(|k| crate::public_key_text(k) == key)
    }
}

/// Whether `host` (what follows `http://`) is this computer.
fn is_this_computer(host: &str) -> bool {
    let name = host.split(['/', ':']).next().unwrap_or_default();
    matches!(name, "127.0.0.1" | "localhost")
}

/// Whether `url` is an `http://` address on this computer, where only tests
/// serve anything.
pub(crate) fn is_local(url: &str) -> bool {
    url.strip_prefix("http://").is_some_and(is_this_computer)
}

/// What a request asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Enter Code: sign this device in.
    Activate,
    /// The launch check: is this device still signed in?
    Check,
    /// Remove Code: sign this device out.
    Leave,
}

impl Kind {
    /// The path, after the server's address.
    pub fn path(self) -> &'static str {
        match self {
            Kind::Activate => "/v1/activate",
            Kind::Check => "/v1/check",
            Kind::Leave => "/v1/leave",
        }
    }
}

/// `server` (`JF_PRO_SERVER_URL`) with the path of `kind`.
pub fn endpoint(server: &str, kind: Kind) -> String {
    format!("{}{}", server.trim().trim_end_matches('/'), kind.path())
}

/// The platforms the server knows.
pub const PLATFORMS: &[&str] = &["macos", "windows", "linux", "android", "web"];

/// What a request says about the device (ADR-0043 §2).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Device {
    /// One of [`PLATFORMS`].
    pub platform: String,
    /// The system and its version: "macOS 15.2", "Android 15".
    pub os: String,
    /// The device's model, never the name its owner gave it: "Mac14,2",
    /// "Pixel 9". Empty when unknown.
    pub model: String,
    /// The Jellyfesh version.
    pub app: String,
}

impl Device {
    /// The device as a request carries it: a known platform (else
    /// `fallback`), the texts without control characters, trimmed and cut to
    /// [`MAX_TEXT`] characters, and the version cut to 32.
    pub fn tidy(&self, fallback: &str) -> Device {
        let platform = self.platform.trim().to_ascii_lowercase();
        let platform = if PLATFORMS.contains(&platform.as_str()) {
            platform
        } else {
            fallback.to_owned()
        };
        Device {
            platform,
            os: tidy_text(&self.os, MAX_TEXT),
            model: tidy_text(&self.model, MAX_TEXT),
            app: self
                .app
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+'))
                .take(32)
                .collect(),
        }
    }
}

/// `text` without control characters, its runs of white space as one space,
/// trimmed, at most `max` characters.
fn tidy_text(text: &str, max: usize) -> String {
    text.split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(max)
        .collect()
}

#[derive(Serialize)]
struct RequestOut<'a> {
    hash: &'a str,
    proof: &'a str,
    device: &'a str,
    nonce: &'a str,
    platform: &'a str,
    os: &'a str,
    model: &'a str,
    app: &'a str,
}

/// A request's JSON body. `device_id` and `nonce` are [`DEVICE_ID_BYTES`]
/// and [`NONCE_BYTES`] of hex ([`new_device_id`], [`new_nonce`]).
pub fn request_body(
    hash: &CodeHash,
    proof: &CodeProof,
    device_id: &str,
    nonce: &str,
    device: &Device,
) -> String {
    body_about(&hash.to_hex(), &proof.to_hex(), device_id, nonce, device)
}

/// [`request_body`] about what stands under `hash` (a code, or an account's
/// id) with what shows that this device may ask.
pub(crate) fn body_about(hash: &str, proof: &str, device_id: &str, nonce: &str, device: &Device) -> String {
    serde_json::to_string(&RequestOut {
        hash,
        proof,
        device: device_id,
        nonce,
        platform: &device.platform,
        os: &device.os,
        model: &device.model,
        app: &device.app,
    })
    .expect("a request serialises")
}

/// `N` random bytes as lower-case hex.
fn random_hex<const N: usize>() -> String {
    let mut bytes = [0u8; N];
    // Without the system's random numbers nothing secure can be made; this happens only on
    // platforms Jellyfesh does not run on.
    getrandom::fill(&mut bytes).expect("the system's random numbers");
    crate::hex(&bytes)
}

/// A new random nonce for one request.
pub fn new_nonce() -> String {
    random_hex::<NONCE_BYTES>()
}

/// A new random id for this install.
pub fn new_device_id() -> String {
    random_hex::<DEVICE_ID_BYTES>()
}

/// Whether `text` is `bytes` bytes of lower-case hex: a device id or nonce.
pub fn is_hex_id(text: &str, bytes: usize) -> bool {
    text.len() == 2 * bytes
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// What the server says about the code and this device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// This device is signed in with the code.
    Active,
    /// The code is signed in on as many devices as it allows (`devices`):
    /// this one wasn't signed in.
    Limit,
    /// This device was signed out (by the owner, or by Remove Code).
    SignedOut,
    /// The code's expiry has passed.
    Expired,
    /// The code isn't listed, was removed, or the proof doesn't match.
    NotListed,
    /// The server doesn't know this device for the code (its record was
    /// deleted): it signs in again only with Enter Code.
    Unknown,
    /// This device is signed in to the account, which has no Pro (ADR-0057):
    /// never said about a code.
    NoPro,
    /// Remove Code: this device is signed out.
    Left,
}

/// An answer whose signature, nonce, hash and device id checked out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Answer {
    /// The server key that signed it.
    pub key: PublicKey,
    pub verdict: Verdict,
    /// The devices the code is signed in on now.
    pub devices: u32,
    /// The code's device limit, if it has one.
    pub limit: Option<u32>,
    /// When the code stops working, if it has an expiry.
    pub expires_ms: Option<i64>,
    /// The controller's switch, as the list the server read says it.
    pub check_at_launch: bool,
    /// `updated_ms` of the list the server read.
    pub list_ms: i64,
    /// The server's clock when it answered.
    pub at_ms: i64,
}

/// Why an answer was not accepted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AnswerError {
    /// Not an answer this build reads.
    Malformed(&'static str),
    /// Signed by a key this build does not know.
    UnknownKey,
    /// The signature does not match.
    BadSignature,
    /// A valid answer to another request: another nonce, code or device.
    NotOurs,
}

impl std::fmt::Display for AnswerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AnswerError::Malformed(what) => write!(f, "the Pro server's answer could not be read: {what}"),
            AnswerError::UnknownKey => {
                f.write_str("the Pro server's answer is signed with a key this build does not know")
            }
            AnswerError::BadSignature => f.write_str("the Pro server's answer's signature does not match"),
            AnswerError::NotOurs => f.write_str("the Pro server's answer is for another request"),
        }
    }
}

impl std::error::Error for AnswerError {}

/// What the answer must repeat.
#[derive(Debug, Clone, Copy)]
pub struct Expected<'a> {
    /// The request's nonce.
    pub nonce: &'a str,
    /// The code's hash, as hex.
    pub hash: &'a str,
    /// This install's device id.
    pub device: &'a str,
}

#[derive(Deserialize)]
struct FileJson {
    format: u32,
    key_id: u32,
    payload: String,
    signature: String,
}

#[derive(Deserialize)]
struct PayloadJson {
    nonce: String,
    hash: String,
    device: String,
    at_ms: i64,
    verdict: Verdict,
    devices: u32,
    #[serde(default)]
    limit: Option<u32>,
    #[serde(default)]
    expires_ms: Option<i64>,
    check_at_launch: bool,
    list_ms: i64,
}

/// The payload of a file the server signed in `context`, and the one of
/// `keys` that signed it.
pub(crate) fn open(
    file: &[u8],
    keys: &[PublicKey],
    context: &[u8],
) -> Result<(PublicKey, String), AnswerError> {
    let file: FileJson =
        serde_json::from_slice(file).map_err(|_| AnswerError::Malformed("not an answer's JSON"))?;
    if file.format != ANSWER_FORMAT {
        return Err(AnswerError::Malformed("another format"));
    }
    let key_id = u8::try_from(file.key_id).map_err(|_| AnswerError::Malformed("a key id over 255"))?;
    let key = keys
        .iter()
        .find(|k| k.id == key_id)
        .ok_or(AnswerError::UnknownKey)?;
    let verifying = VerifyingKey::from_bytes(&key.bytes).map_err(|_| AnswerError::UnknownKey)?;
    let signature = crate::unhex::<64>(&file.signature)
        .ok_or(AnswerError::Malformed("the signature is not 128 hex digits"))?;
    verifying
        .verify(
            &signed(context, &file.payload),
            &Signature::from_bytes(&signature),
        )
        .map_err(|_| AnswerError::BadSignature)?;
    Ok((*key, file.payload))
}

/// Checks an answer against the server's public `keys` and the request it
/// answers.
pub fn verify_answer(
    file: &[u8],
    keys: &[PublicKey],
    expected: &Expected<'_>,
) -> Result<Answer, AnswerError> {
    if file.len() > MAX_ANSWER_BYTES {
        return Err(AnswerError::Malformed("it is larger than 64 KiB"));
    }
    let (key, payload) = open(file, keys, ANSWER_CONTEXT)?;
    let payload: PayloadJson =
        serde_json::from_str(&payload).map_err(|_| AnswerError::Malformed("not an answer's payload"))?;
    if payload.nonce != expected.nonce
        || !payload.hash.eq_ignore_ascii_case(expected.hash)
        || payload.device != expected.device
    {
        return Err(AnswerError::NotOurs);
    }
    Ok(Answer {
        key,
        verdict: payload.verdict,
        devices: payload.devices,
        limit: payload.limit,
        expires_ms: payload.expires_ms,
        check_at_launch: payload.check_at_launch,
        list_ms: payload.list_ms,
        at_ms: payload.at_ms,
    })
}

/// `context ‖ payload`.
fn signed(context: &[u8], payload: &str) -> Vec<u8> {
    let mut message = Vec::with_capacity(context.len() + payload.len());
    message.extend_from_slice(context);
    message.extend_from_slice(payload.as_bytes());
    message
}

// ---- the server built in ---------------------------------------------------------------------

/// `JF_PRO_SERVER_KEYS` at build time: `id:hex,id:hex`, as
/// `JF_LICENCE_PUBLIC_KEYS`; empty or unset means none.
const RELEASE_SERVER_KEY_TEXT: &str = match option_env!("JF_PRO_SERVER_KEYS") {
    Some(text) => text,
    None => "",
};

/// The server keys, parsed while compiling: a malformed variable stops the
/// build.
const RELEASE_SERVER_KEYS: ([PublicKey; crate::MAX_RELEASE_KEYS], usize) =
    crate::parse_keys(RELEASE_SERVER_KEY_TEXT);

/// The server's address for a build: `explicit` (`JF_PRO_SERVER_URL`)
/// when it is an `https://` address (or `http://` to this computer, for
/// tests), else none.
pub fn url_for(explicit: Option<&str>) -> Option<String> {
    let url = explicit.map(str::trim).filter(|u| !u.is_empty())?;
    let local = ["http://127.0.0.1", "http://localhost", "http://[::1]"]
        .iter()
        .any(|prefix| url.starts_with(prefix));
    (url.starts_with("https://") || local).then(|| url.trim_end_matches('/').to_owned())
}

/// Where this build's Pro server is, if it has one (ADR-0043 §1).
pub fn release_url() -> Option<String> {
    url_for(option_env!("JF_PRO_SERVER_URL"))
}

/// The public keys of the server's answers built into this build.
pub fn release_keys() -> Vec<PublicKey> {
    RELEASE_SERVER_KEYS.0[..RELEASE_SERVER_KEYS.1].to_vec()
}

/// The server with `url` and `keys` as a build gives them: none unless it
/// has both.
pub fn built_in(url: Option<&str>, keys: &[PublicKey]) -> Option<Server> {
    let url = url_for(url)?;
    (!keys.is_empty()).then(|| Server {
        url,
        keys: keys.to_vec(),
    })
}

// ---- answers and admin requests (the server's and the controller's side, for tests) ----------

/// An answer's payload as the server writes it, its fields in the server's
/// order.
#[cfg(feature = "issue")]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AnswerOut {
    pub nonce: String,
    pub hash: String,
    pub device: String,
    pub at_ms: i64,
    pub verdict: Verdict,
    pub devices: u32,
    pub limit: Option<u32>,
    pub expires_ms: Option<i64>,
    pub check_at_launch: bool,
    pub list_ms: i64,
}

#[cfg(feature = "issue")]
#[derive(Serialize)]
struct FileOut<'a> {
    format: u32,
    key_id: u8,
    payload: &'a str,
    signature: String,
}

/// `payload` signed with `secret` as key `key_id` in `context`, as compact
/// JSON.
#[cfg(feature = "issue")]
pub(crate) fn sign_with(context: &[u8], payload: &str, secret: &[u8; 32], key_id: u8) -> String {
    use ed25519_dalek::Signer;
    let signature = ed25519_dalek::SigningKey::from_bytes(secret).sign(&signed(context, payload));
    serde_json::to_string(&FileOut {
        format: ANSWER_FORMAT,
        key_id,
        payload,
        signature: crate::hex(&signature.to_bytes()),
    })
    .expect("an answer serialises")
}

/// An answer signed as the server signs it.
#[cfg(feature = "issue")]
pub fn sign_answer(answer: &AnswerOut, secret: &[u8; 32], key_id: u8) -> String {
    let payload = serde_json::to_string(answer).expect("an answer serialises");
    sign_with(ANSWER_CONTEXT, &payload, secret, key_id)
}

/// An admin request's body: `payload` (the operation's JSON text) signed
/// with the owner's list key, as the controller signs it:
/// `{"key_id", "payload", "signature"}`.
#[cfg(feature = "issue")]
pub fn sign_admin(payload: &str, secret: &[u8; 32], key_id: u8) -> String {
    use ed25519_dalek::Signer;
    #[derive(Serialize)]
    struct AdminOut<'a> {
        key_id: u8,
        payload: &'a str,
        signature: String,
    }
    let signature = ed25519_dalek::SigningKey::from_bytes(secret).sign(&signed(ADMIN_CONTEXT, payload));
    serde_json::to_string(&AdminOut {
        key_id,
        payload,
        signature: crate::hex(&signature.to_bytes()),
    })
    .expect("an admin request serialises")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_go_to_the_server_built_in() {
        assert_eq!(
            endpoint("https://pro.example.workers.dev/", Kind::Activate),
            "https://pro.example.workers.dev/v1/activate"
        );
        assert_eq!(
            endpoint(" https://pro.example.workers.dev ", Kind::Check),
            "https://pro.example.workers.dev/v1/check"
        );
        assert_eq!(
            endpoint("http://127.0.0.1:9", Kind::Leave),
            "http://127.0.0.1:9/v1/leave"
        );
        assert_eq!(
            url_for(Some(" https://pro.example.workers.dev/ ")).as_deref(),
            Some("https://pro.example.workers.dev")
        );
        assert_eq!(
            url_for(Some("http://127.0.0.1:4651")).as_deref(),
            Some("http://127.0.0.1:4651")
        );
        for refused in [
            None,
            Some(""),
            Some("  "),
            Some("http://pro.example.com"),
            Some("ftp://x"),
        ] {
            assert_eq!(url_for(refused), None, "{refused:?}");
        }
        if option_env!("JF_PRO_SERVER_URL").is_none_or(str::is_empty) {
            assert_eq!(release_url(), None, "builds without the variable send nothing");
        }
        if option_env!("JF_PRO_SERVER_KEYS").is_none_or(str::is_empty) {
            assert!(release_keys().is_empty());
        }
    }

    #[test]
    fn a_list_names_a_server_by_its_host_and_keys() {
        let key = format!("1:{}", "ab".repeat(32));
        let other = format!("2:{}", "cd".repeat(32));
        let server = Server::named(
            "https://pro.example.workers.dev/",
            &format!("{key},{other}"),
            false,
        );
        let server = server.expect("a server");
        assert_eq!(server.url, "https://pro.example.workers.dev");
        assert_eq!(server.keys.len(), 2);
        assert!(server.has_key(&key) && server.has_key(&other));
        assert!(!server.has_key(&format!("1:{}", "cd".repeat(32))));
        assert!(Server::named("https://pro.example.com:8443", &key, false).is_some());
        for refused in [
            "",
            "pro.example.com",
            "http://pro.example.com",
            "HTTPS://pro.example.com",
            "https://",
            "https:///",
            "https://pro.example.com/v1",
            "https://pro.example.com//",
            "https://pro.example.com?x",
            "https://pro.example.com#x",
            "https://pro.example.com:",
            "https://pro.example.com:0",
            "https://pro.example.com:99999",
            "https://me@pro.example.com",
            "https://pro.example.com:80:80",
            "https://pro example.com",
            " https://pro.example.com",
            "https://pro.example.com\n",
            "https://пример.рф",
        ] {
            assert_eq!(Server::named(refused, &key, true), None, "{refused:?}");
        }
        for keys in ["", " ", "1:abc", "abc", &format!("{key},{key}")] {
            assert_eq!(
                Server::named("https://pro.example.com", keys, false),
                None,
                "{keys:?}"
            );
        }
        // Only a list on this computer (a test's) may name a server there, and only by its real name.
        for local in ["http://127.0.0.1:4651", "http://localhost:4651/"] {
            assert_eq!(Server::named(local, &key, false), None);
            assert!(Server::named(local, &key, true).is_some(), "{local}");
        }
        for pretends in [
            "http://127.0.0.1.example.com",
            "http://localhost.example.com:80",
            "http://127.0.0.1@example.com",
        ] {
            assert_eq!(Server::named(pretends, &key, true), None, "{pretends}");
        }
        assert!(is_local("http://127.0.0.1:4650/pro-codes.json"));
        assert!(
            !is_local("https://raw.githubusercontent.com/a/b") && !is_local("http://127.0.0.1.example.com/")
        );
    }

    #[test]
    fn a_build_has_a_server_only_with_its_address_and_a_key() {
        let key = crate::parse_public_keys(&format!("1:{}", "ab".repeat(32))).unwrap();
        let url = Some("https://pro.example.workers.dev/");
        assert_eq!(
            built_in(url, &key).unwrap().url,
            "https://pro.example.workers.dev"
        );
        assert_eq!(built_in(url, &[]), None);
        assert_eq!(built_in(None, &key), None);
        assert_eq!(built_in(Some("http://pro.example.com"), &key), None);
    }

    #[test]
    fn a_device_is_tidied_before_it_is_sent() {
        let device = Device {
            platform: " MacOS ".into(),
            os: "macOS\t15.2\n(24C101)".into(),
            model: format!("Mac14,2{}", " x".repeat(100)),
            app: "0.1.1-beta.1; rm -rf".into(),
        }
        .tidy("linux");
        assert_eq!(device.platform, "macos");
        assert_eq!(device.os, "macOS 15.2 (24C101)");
        assert_eq!(device.model.chars().count(), MAX_TEXT);
        assert_eq!(device.app, "0.1.1-beta.1rm-rf");
        assert_eq!(
            Device {
                platform: "beos".into(),
                ..Device::default()
            }
            .tidy("linux")
            .platform,
            "linux"
        );
    }

    #[test]
    fn ids_and_nonces_are_random_hex() {
        let (a, b) = (new_nonce(), new_nonce());
        assert_ne!(a, b);
        assert!(is_hex_id(&a, NONCE_BYTES) && is_hex_id(&new_device_id(), DEVICE_ID_BYTES));
        assert!(!is_hex_id(&a.to_uppercase(), NONCE_BYTES));
        assert!(!is_hex_id(&a[1..], NONCE_BYTES));
    }

    #[test]
    fn the_server_and_admin_domains_meet_no_other() {
        for (a, b) in [
            (ANSWER_CONTEXT, ADMIN_CONTEXT),
            (ANSWER_CONTEXT, crate::list::LIST_CONTEXT),
            (ANSWER_CONTEXT, crate::list::LIST_CONTEXT_V2),
            (ADMIN_CONTEXT, crate::list::LIST_CONTEXT),
            (ADMIN_CONTEXT, crate::list::LIST_CONTEXT_V2),
            (ADMIN_CONTEXT, crate::CONTEXT),
            (ANSWER_CONTEXT, crate::CONTEXT),
        ] {
            assert!(!a.starts_with(b) && !b.starts_with(a), "{a:?} {b:?}");
        }
    }
}
