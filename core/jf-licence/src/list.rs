//! The Pro code list (ADR-0032 §2, ADR-0043 §2): one JSON file on the
//! repository's `pro-codes` branch, signed by a key in
//! `JF_LICENCE_PUBLIC_KEYS`.
//!
//! ```json
//! {"format": 2, "key_id": 1, "payload": "{…}", "signature": "128 hex digits"}
//! ```
//!
//! The payload is a JSON text kept as a string: the signature is Ed25519
//! over the format's context followed by its exact UTF-8 bytes, so nothing
//! is re-serialised before checking. It holds `version`, `updated_ms`,
//! `check_at_launch` and `codes`.
//!
//! * **Format 1** (v0.1.0, [`LIST_CONTEXT`]): each code is `{hash, added,
//!   note}`.
//! * **Format 2** (v0.1.1, [`LIST_CONTEXT_V2`]): each code is `{hash, lock,
//!   added, expires_ms, devices, removed, note, code}`: the proof's
//!   [`CodeLock`] the Pro server checks, when the code stops working, how
//!   many devices it may be signed in on, the day the owner removed it (a
//!   removed entry stays, so the controller can show and restore it; apps
//!   treat it as not listed), and the owner's note and the code itself,
//!   sealed. Builds of v0.1.0 read only format 1 and refuse this one as a
//!   list they cannot verify, which tells their users to update.
//!
//! A format 2 payload may also name the Jellyfesh Pro server (ADR-0054), with
//! the keys that sign its answers: `"server": {"url": "https://…", "keys":
//! "1:64 hex digits"}`. The list's signature covers it. Builds of v0.1.1 leave
//! it alone and go on checking codes against the list.
//!
//! Licence keys sign [`crate::CONTEXT`] and a 16-byte payload; the list
//! prefixes differ from it at their 11th byte and from each other at their
//! 22nd, so no message is valid in two of them.
//!
//! Notes and codes are for the owner: AES-256-GCM under keys derived from
//! the signing seed ([`note_key`], [`code_key`]), with the entry's hash as
//! additional data. The apps never read them.

use std::collections::BTreeMap;

use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use serde::Deserialize;

use crate::PublicKey;
use crate::codes::{CodeHash, CodeLock};
use crate::server::Server;

/// The signed-message prefix of a format 1 list.
pub const LIST_CONTEXT: &[u8] = b"jellyfesh pro codes v1\0";
/// The signed-message prefix of a format 2 list.
pub const LIST_CONTEXT_V2: &[u8] = b"jellyfesh pro codes v2\0";
/// The first file format (v0.1.0): still read.
pub const LIST_FORMAT: u32 = 1;
/// The file format the controller writes since v0.1.1 (ADR-0043).
pub const LIST_FORMAT_V2: u32 = 2;
/// The most of a list an app reads.
pub const MAX_LIST_BYTES: usize = 4 * 1024 * 1024;
/// The most devices a code's limit may name.
pub const MAX_DEVICES: u32 = 1000;
/// The HKDF `info` of the notes' key.
pub const NOTE_KEY_INFO: &[u8] = b"jellyfesh pro code notes v1";
/// The HKDF `info` of the key that seals the codes themselves (ADR-0043 §5).
pub const CODE_KEY_INFO: &[u8] = b"jellyfesh pro code text v1";
/// The repository's file the apps read, on the branch [`BRANCH`].
pub const FILE: &str = "pro-codes.json";
/// The branch that holds [`FILE`], and nothing else.
pub const BRANCH: &str = "pro-codes";
/// The repository builds outside GitHub Actions read the list from.
pub const PROJECT_REPOSITORY: &str = "ZodiaCALs/Jellyfesh";

/// A list whose signature checked out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct List {
    /// The signing key's id.
    pub key_id: u8,
    /// [`LIST_FORMAT`] or [`LIST_FORMAT_V2`].
    pub format: u32,
    /// One more at each publish.
    pub version: u64,
    /// When it was published, in ms since the Unix epoch.
    pub updated_ms: i64,
    /// The controller's switch: check codes at every launch.
    pub check_at_launch: bool,
    /// The Pro server the list names, if it names one an app can use.
    pub server: Option<Server>,
    entries: BTreeMap<CodeHash, Listed>,
}

/// What the list says about one code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Listed {
    /// The lock the Pro server checks a proof against (format 2).
    pub lock: Option<CodeLock>,
    /// When the code stops working, in ms since the Unix epoch.
    pub expires_ms: Option<i64>,
    /// How many devices it may be signed in on at once; `None`: no limit.
    pub devices: Option<u32>,
    /// The owner removed it: apps treat it as not listed.
    pub removed: bool,
}

/// What a list says about a code at a moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Standing {
    /// Listed and working, until `expires_ms` if it has an expiry.
    Listed { expires_ms: Option<i64> },
    /// Listed, but its expiry has passed.
    Expired { expires_ms: i64 },
    /// Not listed, or removed.
    NotListed,
}

impl List {
    /// The entry of `hash`, removed or not.
    pub fn entry(&self, hash: &CodeHash) -> Option<&Listed> {
        self.entries.get(hash)
    }

    /// Whether `hash` is listed and not removed (whatever its expiry).
    pub fn contains(&self, hash: &CodeHash) -> bool {
        self.entry(hash).is_some_and(|entry| !entry.removed)
    }

    /// What the list says about `hash` at `now_ms`: a code works while
    /// `now_ms` is before its expiry.
    pub fn standing(&self, hash: &CodeHash, now_ms: i64) -> Standing {
        match self.entry(hash) {
            None => Standing::NotListed,
            Some(entry) if entry.removed => Standing::NotListed,
            Some(Listed {
                expires_ms: Some(at), ..
            }) if now_ms >= *at => Standing::Expired { expires_ms: *at },
            Some(entry) => Standing::Listed {
                expires_ms: entry.expires_ms,
            },
        }
    }

    /// How many codes are listed (removed ones not counted).
    pub fn len(&self) -> usize {
        self.entries.values().filter(|entry| !entry.removed).count()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Why a list was not accepted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ListError {
    /// Not a list this build reads: the wrong JSON, format or field.
    Malformed(&'static str),
    /// Signed by a key this build does not know.
    UnknownKey,
    /// The signature does not match the payload.
    BadSignature,
}

impl std::fmt::Display for ListError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ListError::Malformed(what) => write!(f, "the code list could not be read: {what}"),
            ListError::UnknownKey => {
                f.write_str("the code list is signed with a key this build does not know")
            }
            ListError::BadSignature => f.write_str("the code list's signature does not match"),
        }
    }
}

impl std::error::Error for ListError {}

#[derive(Deserialize)]
struct FileJson {
    format: u32,
    key_id: u32,
    payload: String,
    signature: String,
}

#[derive(Deserialize)]
struct PayloadJson {
    version: u64,
    updated_ms: i64,
    check_at_launch: bool,
    /// Read apart ([`named_server`]), so a server this build can't use never
    /// makes the list unreadable.
    #[serde(default)]
    server: Option<serde_json::Value>,
    codes: Vec<EntryJson>,
}

/// An entry; `added`, `note` and `code` are the controller's and only
/// checked for their type. Format 1 entries have only `hash`, `added` and
/// `note`; fields this build does not know are ignored.
#[derive(Deserialize)]
struct EntryJson {
    hash: String,
    #[serde(default)]
    lock: Option<String>,
    #[serde(default)]
    #[allow(dead_code)]
    added: Option<String>,
    #[serde(default)]
    expires_ms: Option<i64>,
    #[serde(default)]
    devices: Option<u32>,
    #[serde(default)]
    removed: Option<String>,
    #[serde(default)]
    #[allow(dead_code)]
    note: Option<String>,
    #[serde(default)]
    #[allow(dead_code)]
    code: Option<String>,
}

/// Checks a list file (format 1 or 2) against `keys` and reads it.
pub fn verify(file: &[u8], keys: &[PublicKey]) -> Result<List, ListError> {
    read(file, keys, false)
}

/// [`verify`] for a list read at `url`: one served on this computer, as the
/// tests do, may name a server there, which has no `https://`.
pub fn verify_from(url: &str, file: &[u8], keys: &[PublicKey]) -> Result<List, ListError> {
    read(file, keys, crate::server::is_local(url))
}

/// The server a payload names, or `None` when it names none this build can
/// use.
fn named_server(server: Option<&serde_json::Value>, local: bool) -> Option<Server> {
    let server = server?;
    Server::named(server.get("url")?.as_str()?, server.get("keys")?.as_str()?, local)
}

fn read(file: &[u8], keys: &[PublicKey], local: bool) -> Result<List, ListError> {
    if file.len() > MAX_LIST_BYTES {
        return Err(ListError::Malformed("it is larger than 4 MiB"));
    }
    let file: FileJson =
        serde_json::from_slice(file).map_err(|_| ListError::Malformed("not the list's JSON"))?;
    let context = match file.format {
        LIST_FORMAT => LIST_CONTEXT,
        LIST_FORMAT_V2 => LIST_CONTEXT_V2,
        _ => return Err(ListError::Malformed("another format")),
    };
    let key_id = u8::try_from(file.key_id).map_err(|_| ListError::Malformed("a key id over 255"))?;
    let key = keys
        .iter()
        .find(|k| k.id == key_id)
        .ok_or(ListError::UnknownKey)?;
    let verifying = VerifyingKey::from_bytes(&key.bytes).map_err(|_| ListError::UnknownKey)?;
    let signature = crate::unhex::<64>(&file.signature)
        .ok_or(ListError::Malformed("the signature is not 128 hex digits"))?;
    let signature = Signature::from_bytes(&signature);
    verifying
        .verify(&signed_message(context, &file.payload), &signature)
        .map_err(|_| ListError::BadSignature)?;
    let payload: PayloadJson =
        serde_json::from_str(&file.payload).map_err(|_| ListError::Malformed("not the payload's JSON"))?;
    let mut entries = BTreeMap::new();
    for entry in payload.codes {
        let hash =
            CodeHash::from_hex(&entry.hash).ok_or(ListError::Malformed("a hash is not 64 hex digits"))?;
        let listed = if file.format == LIST_FORMAT {
            // Format 1 had none of these: a code listed there works on any number of devices,
            // with no expiry.
            Listed::default()
        } else {
            let lock = match entry.lock.as_deref() {
                None => None,
                Some(text) => Some(
                    CodeLock::from_hex(text).ok_or(ListError::Malformed("a lock is not 64 hex digits"))?,
                ),
            };
            if entry.devices.is_some_and(|n| n == 0 || n > MAX_DEVICES) {
                return Err(ListError::Malformed("a device limit is not from 1 to 1000"));
            }
            Listed {
                lock,
                expires_ms: entry.expires_ms,
                devices: entry.devices,
                removed: entry.removed.is_some(),
            }
        };
        // Format 1 lists merged repeated hashes; a format 2 entry says too much to guess which
        // of two is meant.
        if entries.insert(hash, listed).is_some() && file.format == LIST_FORMAT_V2 {
            return Err(ListError::Malformed("a hash is listed twice"));
        }
    }
    // Format 1 had no server: v0.1.0's apps never asked one.
    let server = if file.format == LIST_FORMAT {
        None
    } else {
        named_server(payload.server.as_ref(), local)
    };
    Ok(List {
        key_id,
        format: file.format,
        version: payload.version,
        updated_ms: payload.updated_ms,
        check_at_launch: payload.check_at_launch,
        server,
        entries,
    })
}

/// What a list's signature covers.
fn signed_message(context: &[u8], payload: &str) -> Vec<u8> {
    let mut message = Vec::with_capacity(context.len() + payload.len());
    message.extend_from_slice(context);
    message.extend_from_slice(payload.as_bytes());
    message
}

// ---- the address built in --------------------------------------------------------------------

/// The list's address for a build: `explicit` (`JF_PRO_CODES_URL`) when
/// set, else the raw file on the `pro-codes` branch of `repository`
/// (`GITHUB_REPOSITORY`, `owner/name`), else of this project's repository.
pub fn url_for(explicit: Option<&str>, repository: Option<&str>) -> String {
    if let Some(url) = explicit.map(str::trim).filter(|u| !u.is_empty()) {
        return url.to_owned();
    }
    let repository = repository
        .map(str::trim)
        .filter(|r| {
            r.split_once('/')
                .is_some_and(|(owner, name)| !owner.is_empty() && !name.is_empty() && !name.contains('/'))
        })
        .unwrap_or(PROJECT_REPOSITORY);
    format!("https://raw.githubusercontent.com/{repository}/{BRANCH}/{FILE}")
}

/// Where this build reads the list (ADR-0032 §2).
pub fn release_url() -> String {
    url_for(option_env!("JF_PRO_CODES_URL"), option_env!("GITHUB_REPOSITORY"))
}

// ---- making lists (the controller's side, for tools and tests) -------------------------------

/// A list entry as the controller writes it.
#[cfg(feature = "issue")]
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Entry {
    /// [`CodeHash::to_hex`].
    pub hash: String,
    /// The day it was added, `YYYY-MM-DD` (UTC).
    pub added: String,
    /// [`seal_note`]'s output, if there is a note.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[cfg(feature = "issue")]
#[derive(serde::Serialize)]
struct PayloadOut<'a> {
    version: u64,
    updated_ms: i64,
    check_at_launch: bool,
    codes: &'a [Entry],
}

#[cfg(feature = "issue")]
#[derive(serde::Serialize)]
struct FileOut<'a> {
    format: u32,
    key_id: u8,
    payload: &'a str,
    signature: String,
}

/// The payload text, its fields in the controller's order (it writes the
/// same bytes with `JSON.stringify`).
#[cfg(feature = "issue")]
pub fn payload(version: u64, updated_ms: i64, check_at_launch: bool, codes: &[Entry]) -> String {
    serde_json::to_string(&PayloadOut {
        version,
        updated_ms,
        check_at_launch,
        codes,
    })
    .expect("a payload serialises")
}

/// The list file for `payload`, signed with `secret` as key `key_id`:
/// pretty JSON with two-space indents and a final newline, as the
/// controller writes it (format 1, as v0.1.0's controller did).
#[cfg(feature = "issue")]
pub fn sign(payload: &str, secret: &[u8; 32], key_id: u8) -> String {
    sign_format(LIST_FORMAT, LIST_CONTEXT, payload, secret, key_id)
}

/// [`sign`] for a format 2 payload ([`payload_v2`]).
#[cfg(feature = "issue")]
pub fn sign_v2(payload: &str, secret: &[u8; 32], key_id: u8) -> String {
    sign_format(LIST_FORMAT_V2, LIST_CONTEXT_V2, payload, secret, key_id)
}

#[cfg(feature = "issue")]
fn sign_format(format: u32, context: &[u8], payload: &str, secret: &[u8; 32], key_id: u8) -> String {
    use ed25519_dalek::Signer;
    let signature = ed25519_dalek::SigningKey::from_bytes(secret).sign(&signed_message(context, payload));
    let file = FileOut {
        format,
        key_id,
        payload,
        signature: crate::hex(&signature.to_bytes()),
    };
    let mut text = serde_json::to_string_pretty(&file).expect("a list serialises");
    text.push('\n');
    text
}

/// A format 2 entry as the controller writes it (ADR-0043 §2), its fields
/// in the controller's order; the ones it leaves out are `None`.
#[cfg(feature = "issue")]
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize)]
pub struct EntryV2 {
    /// [`CodeHash::to_hex`].
    pub hash: String,
    /// [`CodeLock::to_hex`] of the code's proof.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lock: Option<String>,
    /// The day it was added, `YYYY-MM-DD` (UTC).
    pub added: String,
    /// When it stops working, in ms since the Unix epoch.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_ms: Option<i64>,
    /// How many devices it may be signed in on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub devices: Option<u32>,
    /// The day the owner removed it, `YYYY-MM-DD` (UTC).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub removed: Option<String>,
    /// [`seal_note`]'s output.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// [`seal_code`]'s output.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
}

/// The Pro server as a payload names it: its address, and its keys as
/// `JF_PRO_SERVER_KEYS` takes them (`id:hex,id:hex`).
#[cfg(feature = "issue")]
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ServerEntry {
    pub url: String,
    pub keys: String,
}

#[cfg(feature = "issue")]
#[derive(serde::Serialize)]
struct PayloadV2Out<'a> {
    version: u64,
    updated_ms: i64,
    check_at_launch: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    server: Option<&'a ServerEntry>,
    codes: &'a [EntryV2],
}

/// A format 2 payload's text, as the controller writes it with
/// `JSON.stringify`.
#[cfg(feature = "issue")]
pub fn payload_v2(version: u64, updated_ms: i64, check_at_launch: bool, codes: &[EntryV2]) -> String {
    payload_v2_with(version, updated_ms, check_at_launch, None, codes)
}

/// [`payload_v2`], naming the Pro server (ADR-0054).
#[cfg(feature = "issue")]
pub fn payload_v2_with(
    version: u64,
    updated_ms: i64,
    check_at_launch: bool,
    server: Option<&ServerEntry>,
    codes: &[EntryV2],
) -> String {
    serde_json::to_string(&PayloadV2Out {
        version,
        updated_ms,
        check_at_launch,
        server,
        codes,
    })
    .expect("a payload serialises")
}

/// HKDF-SHA256 of the signing seed, no salt, with `info`: 32 bytes.
#[cfg(feature = "issue")]
fn derived_key(secret: &[u8; 32], info: &[u8]) -> [u8; 32] {
    let mut key = [0u8; 32];
    hkdf::Hkdf::<sha2::Sha256>::new(None, secret)
        .expand(info, &mut key)
        .expect("32 bytes is a valid HKDF length");
    key
}

/// The notes' AES-256-GCM key: HKDF-SHA256 of the signing seed, no salt,
/// info [`NOTE_KEY_INFO`].
#[cfg(feature = "issue")]
pub fn note_key(secret: &[u8; 32]) -> [u8; 32] {
    derived_key(secret, NOTE_KEY_INFO)
}

/// The sealed codes' AES-256-GCM key: HKDF-SHA256 of the signing seed, no
/// salt, info [`CODE_KEY_INFO`]. Apart from the notes' key, so a note can
/// never open as a code or the reverse.
#[cfg(feature = "issue")]
pub fn code_key(secret: &[u8; 32]) -> [u8; 32] {
    derived_key(secret, CODE_KEY_INFO)
}

/// `text` sealed with `key` for the entry `hash`: base64 of the 12-byte
/// `nonce`, the ciphertext and the tag.
#[cfg(feature = "issue")]
fn seal(key: &[u8; 32], hash: &str, text: &str, nonce: [u8; 12]) -> String {
    use aes_gcm::aead::{Aead, KeyInit, Payload};
    use base64::Engine as _;
    let cipher = aes_gcm::Aes256Gcm::new_from_slice(key).expect("a 32-byte key");
    let sealed = cipher
        .encrypt(
            &aes_gcm::Nonce::from(nonce),
            Payload {
                msg: text.as_bytes(),
                aad: hash.as_bytes(),
            },
        )
        .expect("AES-GCM seals any text");
    let mut out = nonce.to_vec();
    out.extend_from_slice(&sealed);
    base64::engine::general_purpose::STANDARD.encode(out)
}

/// What [`seal`] sealed with `key` for `hash`, or `None`.
#[cfg(feature = "issue")]
fn open(key: &[u8; 32], hash: &str, sealed: &str) -> Option<String> {
    use aes_gcm::aead::{Aead, KeyInit, Payload};
    use base64::Engine as _;
    let bytes = base64::engine::general_purpose::STANDARD.decode(sealed).ok()?;
    if bytes.len() < 12 + 16 {
        return None;
    }
    let (nonce, sealed) = bytes.split_at(12);
    let cipher = aes_gcm::Aes256Gcm::new_from_slice(key).ok()?;
    let plain = cipher
        .decrypt(
            &aes_gcm::Nonce::try_from(nonce).ok()?,
            Payload {
                msg: sealed,
                aad: hash.as_bytes(),
            },
        )
        .ok()?;
    String::from_utf8(plain).ok()
}

/// A note sealed for the entry `hash`: base64 of the 12-byte `nonce`, the
/// ciphertext and the tag.
#[cfg(feature = "issue")]
pub fn seal_note(secret: &[u8; 32], hash: &str, note: &str, nonce: [u8; 12]) -> String {
    seal(&note_key(secret), hash, note, nonce)
}

/// A note [`seal_note`] made for `hash`, or `None` when it was sealed with
/// another key, for another entry, or changed.
#[cfg(feature = "issue")]
pub fn open_note(secret: &[u8; 32], hash: &str, sealed: &str) -> Option<String> {
    open(&note_key(secret), hash, sealed)
}

/// A code (its 20 characters) sealed for its own entry `hash`, so the
/// controller can show it again (ADR-0043 §5).
#[cfg(feature = "issue")]
pub fn seal_code(secret: &[u8; 32], hash: &str, code: &str, nonce: [u8; 12]) -> String {
    seal(&code_key(secret), hash, code, nonce)
}

/// A code [`seal_code`] sealed for `hash`, or `None`.
#[cfg(feature = "issue")]
pub fn open_code(secret: &[u8; 32], hash: &str, sealed: &str) -> Option<String> {
    open(&code_key(secret), hash, sealed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_address_comes_from_the_build() {
        assert_eq!(
            url_for(Some(" http://127.0.0.1:4650/list.json "), Some("a/b")),
            "http://127.0.0.1:4650/list.json"
        );
        assert_eq!(
            url_for(Some(""), Some("example/jellyfesh")),
            "https://raw.githubusercontent.com/example/jellyfesh/pro-codes/pro-codes.json"
        );
        for odd in [
            None,
            Some(""),
            Some("no-slash"),
            Some("/name"),
            Some("owner/"),
            Some("a/b/c"),
        ] {
            assert_eq!(
                url_for(None, odd),
                "https://raw.githubusercontent.com/ZodiaCALs/Jellyfesh/pro-codes/pro-codes.json",
                "{odd:?}"
            );
        }
        assert!(release_url().starts_with("http"));
    }

    #[test]
    fn the_signing_domains_never_meet() {
        let first_difference = |a: &[u8], b: &[u8]| a.iter().zip(b).position(|(x, y)| x != y).unwrap();
        for list in [LIST_CONTEXT, LIST_CONTEXT_V2] {
            assert_ne!(list, crate::CONTEXT);
            assert!(!list.starts_with(crate::CONTEXT) && !crate::CONTEXT.starts_with(list));
            assert_eq!(
                first_difference(list, crate::CONTEXT),
                10,
                "\"jellyfesh \" then 'p' against 'l'"
            );
        }
        assert_eq!(
            first_difference(LIST_CONTEXT, LIST_CONTEXT_V2),
            21,
            "v1 against v2"
        );
        assert_eq!(LIST_CONTEXT.len(), LIST_CONTEXT_V2.len());
    }
}
