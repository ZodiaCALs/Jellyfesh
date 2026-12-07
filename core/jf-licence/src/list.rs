//! The Pro code list (ADR-0032 §2): one JSON file on the repository's
//! `pro-codes` branch, signed by a key in `JF_LICENCE_PUBLIC_KEYS`.
//!
//! ```json
//! {"format": 1, "key_id": 1, "payload": "{…}", "signature": "128 hex digits"}
//! ```
//!
//! The payload is a JSON text kept as a string: the signature is Ed25519
//! over [`LIST_CONTEXT`] followed by its exact UTF-8 bytes, so nothing is
//! re-serialised before checking. It holds `version`, `updated_ms`,
//! `check_at_launch` and `codes`, each `{hash, added, note}`. Licence keys
//! sign [`crate::CONTEXT`] and a 16-byte payload; the two prefixes differ
//! at their 11th byte, so no message is valid as both.
//!
//! Notes are for the owner: AES-256-GCM under a key derived from the signing
//! seed ([`note_key`]), with the entry's hash as additional data. The apps
//! never read them.

use std::collections::BTreeSet;

use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use serde::Deserialize;

use crate::PublicKey;
use crate::codes::CodeHash;

/// The signed-message prefix of a list.
pub const LIST_CONTEXT: &[u8] = b"jellyfesh pro codes v1\0";
/// The file format this crate reads and writes.
pub const LIST_FORMAT: u32 = 1;
/// The most of a list an app reads.
pub const MAX_LIST_BYTES: usize = 4 * 1024 * 1024;
/// The HKDF `info` of the notes' key.
pub const NOTE_KEY_INFO: &[u8] = b"jellyfesh pro code notes v1";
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
    /// One more at each publish.
    pub version: u64,
    /// When it was published, in ms since the Unix epoch.
    pub updated_ms: i64,
    /// The controller's switch: check codes at every launch.
    pub check_at_launch: bool,
    hashes: BTreeSet<CodeHash>,
}

impl List {
    /// Whether `hash` is listed.
    pub fn contains(&self, hash: &CodeHash) -> bool {
        self.hashes.contains(hash)
    }

    /// How many codes are listed.
    pub fn len(&self) -> usize {
        self.hashes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.hashes.is_empty()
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
    codes: Vec<EntryJson>,
}

/// An entry; `added` and `note` are the controller's and only checked for
/// their type.
#[derive(Deserialize)]
struct EntryJson {
    hash: String,
    #[serde(default)]
    #[allow(dead_code)]
    added: Option<String>,
    #[serde(default)]
    #[allow(dead_code)]
    note: Option<String>,
}

/// Checks a list file against `keys` and reads it.
pub fn verify(file: &[u8], keys: &[PublicKey]) -> Result<List, ListError> {
    if file.len() > MAX_LIST_BYTES {
        return Err(ListError::Malformed("it is larger than 4 MiB"));
    }
    let file: FileJson =
        serde_json::from_slice(file).map_err(|_| ListError::Malformed("not the list's JSON"))?;
    if file.format != LIST_FORMAT {
        return Err(ListError::Malformed("another format"));
    }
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
        .verify(&signed_message(&file.payload), &signature)
        .map_err(|_| ListError::BadSignature)?;
    let payload: PayloadJson =
        serde_json::from_str(&file.payload).map_err(|_| ListError::Malformed("not the payload's JSON"))?;
    let mut hashes = BTreeSet::new();
    for entry in &payload.codes {
        let hash =
            CodeHash::from_hex(&entry.hash).ok_or(ListError::Malformed("a hash is not 64 hex digits"))?;
        hashes.insert(hash);
    }
    Ok(List {
        key_id,
        version: payload.version,
        updated_ms: payload.updated_ms,
        check_at_launch: payload.check_at_launch,
        hashes,
    })
}

/// What a list's signature covers.
fn signed_message(payload: &str) -> Vec<u8> {
    let mut message = Vec::with_capacity(LIST_CONTEXT.len() + payload.len());
    message.extend_from_slice(LIST_CONTEXT);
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
/// controller writes it.
#[cfg(feature = "issue")]
pub fn sign(payload: &str, secret: &[u8; 32], key_id: u8) -> String {
    use ed25519_dalek::Signer;
    let signature = ed25519_dalek::SigningKey::from_bytes(secret).sign(&signed_message(payload));
    let file = FileOut {
        format: LIST_FORMAT,
        key_id,
        payload,
        signature: crate::hex(&signature.to_bytes()),
    };
    let mut text = serde_json::to_string_pretty(&file).expect("a list serialises");
    text.push('\n');
    text
}

/// The notes' AES-256-GCM key: HKDF-SHA256 of the signing seed, no salt,
/// info [`NOTE_KEY_INFO`].
#[cfg(feature = "issue")]
pub fn note_key(secret: &[u8; 32]) -> [u8; 32] {
    let mut key = [0u8; 32];
    hkdf::Hkdf::<sha2::Sha256>::new(None, secret)
        .expand(NOTE_KEY_INFO, &mut key)
        .expect("32 bytes is a valid HKDF length");
    key
}

/// A note sealed for the entry `hash`: base64 of the 12-byte `nonce`, the
/// ciphertext and the tag.
#[cfg(feature = "issue")]
pub fn seal_note(secret: &[u8; 32], hash: &str, note: &str, nonce: [u8; 12]) -> String {
    use aes_gcm::aead::{Aead, KeyInit, Payload};
    use base64::Engine as _;
    let cipher = aes_gcm::Aes256Gcm::new_from_slice(&note_key(secret)).expect("a 32-byte key");
    let sealed = cipher
        .encrypt(
            &aes_gcm::Nonce::from(nonce),
            Payload {
                msg: note.as_bytes(),
                aad: hash.as_bytes(),
            },
        )
        .expect("AES-GCM seals any note");
    let mut out = nonce.to_vec();
    out.extend_from_slice(&sealed);
    base64::engine::general_purpose::STANDARD.encode(out)
}

/// A note [`seal_note`] made for `hash`, or `None` when it was sealed with
/// another key, for another entry, or changed.
#[cfg(feature = "issue")]
pub fn open_note(secret: &[u8; 32], hash: &str, sealed: &str) -> Option<String> {
    use aes_gcm::aead::{Aead, KeyInit, Payload};
    use base64::Engine as _;
    let bytes = base64::engine::general_purpose::STANDARD.decode(sealed).ok()?;
    if bytes.len() < 12 + 16 {
        return None;
    }
    let (nonce, sealed) = bytes.split_at(12);
    let cipher = aes_gcm::Aes256Gcm::new_from_slice(&note_key(secret)).ok()?;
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
    fn the_two_signing_domains_never_meet() {
        assert_ne!(LIST_CONTEXT, crate::CONTEXT);
        assert!(!LIST_CONTEXT.starts_with(crate::CONTEXT) && !crate::CONTEXT.starts_with(LIST_CONTEXT));
        let first_difference = LIST_CONTEXT
            .iter()
            .zip(crate::CONTEXT)
            .position(|(a, b)| a != b)
            .unwrap();
        assert_eq!(first_difference, 10, "\"jellyfesh \" then 'p' against 'l'");
    }
}
