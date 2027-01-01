//! Accounts (ADR-0057): a second way to hold Jellyfesh Pro, with a name and a
//! password instead of a code.
//!
//! The Pro server keeps the accounts ([`crate::server`]). A device that signs
//! in to one is recorded, counted and checked as one signed in with a code,
//! under the account's id ([`AccountId`]) where a code stands under its hash.
//! What a device keeps about its account, and when it asks, is in
//! [`crate::check::account`].
//!
//! * **A name** ([`Name`]) has 3 to 64 letters, digits and `. _ - @ +` of any
//!   script. Two names are the same when their folded forms are.
//! * **A password** ([`Password`]) has 8 to 128 characters and never leaves
//!   the device. What is sent is a [`Key`] made from it with 600,000 rounds of
//!   PBKDF2 and a salt made from the folded name, so the same name and
//!   password give the same key wherever they are typed.
//! * **This device's secret** ([`Secret`]) is made anew for each sign-in and
//!   shows the server from then on that this device is the one that signed in.
//!   The password is not needed again and is not kept.
//! * **Requests** ([`Request`]) are `POST {server}/v1/account/…`; the answers
//!   ([`Answer`]) are signed by the server's own key, like the others, over
//!   [`ANSWER_CONTEXT`] and the payload's exact bytes, and repeat the nonce and
//!   the device they answer. Who may make accounts ([`SignUp`]) is in the
//!   server's public status.
//!
//! Passwords, keys and secrets are wiped when they are let go of, and `Debug`
//! never shows them.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;
use zeroize::Zeroizing;

use crate::PublicKey;
use crate::codes::{Code, CodeHash, CodeLock, CodeProof};
use crate::server::{self, AnswerError, Server};

/// The domain of a name's salt: `SHA-256(SALT_CONTEXT ‖ the folded name)`.
pub const SALT_CONTEXT: &[u8] = b"jellyfesh pro account salt v1\0";
/// The domain of what the server keeps of a key:
/// `SHA-256(VERIFIER_CONTEXT ‖ the account's id ‖ the key)`.
pub const VERIFIER_CONTEXT: &[u8] = b"jellyfesh pro account verifier v1\0";
/// The signed-message prefix of the answers to [`Request`]s.
pub const ANSWER_CONTEXT: &[u8] = b"jellyfesh pro account v1\0";
/// The rounds of PBKDF2 a key takes.
pub const ROUNDS: u32 = 600_000;
/// The shortest and longest name, in characters.
pub const NAME_CHARS: std::ops::RangeInclusive<usize> = 3..=64;
/// The shortest and longest password, in characters.
pub const PASSWORD_CHARS: std::ops::RangeInclusive<usize> = 8..=128;
/// The most of an answer an app reads: an account without a limit may list
/// many devices.
pub const MAX_ANSWER_BYTES: usize = 1024 * 1024;
/// The path of the server's public status, after its address.
pub const STATUS_PATH: &str = "/v1/status";

// ---- names -------------------------------------------------------------------------------------

/// An account's name, as it can be one.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Name {
    kept: String,
    folded: String,
}

impl Name {
    /// The name in `text`, or `None` when it cannot be one: in NFKC, 3 to 64
    /// characters, each a letter, a mark or a digit of any script or one of
    /// `. _ - @ +`, and none that nobody can see.
    pub fn parse(text: &str) -> Option<Name> {
        // One more than the longest is enough to know that it is too long.
        let kept: String = text.nfkc().take(NAME_CHARS.end() + 1).collect();
        let fits = NAME_CHARS.contains(&kept.chars().count()) && kept.chars().all(belongs_in_a_name);
        fits.then(|| Name {
            folded: kept.to_lowercase(),
            kept,
        })
    }

    /// The name as the server keeps it and answers with: its NFKC form.
    pub fn as_str(&self) -> &str {
        &self.kept
    }

    /// Its lower case, in no language's way: two names are the same when
    /// theirs are.
    pub fn folded(&self) -> &str {
        &self.folded
    }

    /// The salt of this name's keys.
    pub fn salt(&self) -> [u8; 32] {
        let mut hasher = Sha256::new();
        hasher.update(SALT_CONTEXT);
        hasher.update(self.folded.as_bytes());
        hasher.finalize().into()
    }

    /// [`Name::salt`] as 64 lower-case hex digits, for a page that makes the
    /// key itself.
    pub fn salt_hex(&self) -> String {
        crate::hex(&self.salt())
    }
}

fn belongs_in_a_name(c: char) -> bool {
    let seen = !matches!(
        c,
        '\u{034f}'
            | '\u{115f}'..='\u{1160}'
            | '\u{17b4}'..='\u{17b5}'
            | '\u{180b}'..='\u{180f}'
            | '\u{fe00}'..='\u{fe0f}'
            | '\u{e0100}'..='\u{e01ef}'
    );
    seen && (c.is_alphabetic()
        || c.is_numeric()
        || is_combining_mark(c)
        || matches!(c, '.' | '_' | '-' | '@' | '+'))
}

// ---- passwords and keys ------------------------------------------------------------------------

/// A password as it was typed.
#[derive(Clone, PartialEq, Eq)]
pub struct Password(Zeroizing<String>);

/// Never the password.
impl std::fmt::Debug for Password {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Password(…)")
    }
}

impl From<String> for Password {
    fn from(text: String) -> Password {
        Password(Zeroizing::new(text))
    }
}

impl From<&str> for Password {
    fn from(text: &str) -> Password {
        Password::from(text.to_owned())
    }
}

impl Password {
    /// The password as it was typed, to hand it on.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether it can be an account's: 8 to 128 characters in NFKC, any at
    /// all.
    pub fn fits(&self) -> bool {
        PASSWORD_CHARS.contains(&self.0.nfkc().take(PASSWORD_CHARS.end() + 1).count())
    }

    /// Its NFKC form, which the key is made from: an accent may be typed in
    /// two ways, and a keyboard may type full-width letters.
    pub fn normalized(&self) -> Zeroizing<String> {
        // Room for the longest form there is, so that it never moves and leaves a copy behind.
        let mut text = Zeroizing::new(String::with_capacity(4 * (PASSWORD_CHARS.end() + 1)));
        text.extend(self.0.nfkc().take(PASSWORD_CHARS.end() + 1));
        text
    }

    /// The key of this password for the name whose salt is `salt`. It takes a
    /// tenth of a second or more: never on a thread something waits for.
    pub fn key(&self, salt: &[u8; 32]) -> Key {
        let mut key = Zeroizing::new([0u8; 32]);
        derive(self.normalized().as_bytes(), salt, ROUNDS, key.as_mut_slice());
        Key(key)
    }

    /// [`Password::key`] for a salt as [`Name::salt_hex`] writes it.
    pub fn key_for(&self, salt_hex: &str) -> Option<Key> {
        crate::unhex::<32>(salt_hex).map(|salt| self.key(&salt))
    }
}

/// What the server gets for a password: whoever has it can sign in to the
/// account, so it is kept no longer than the request takes.
#[derive(Clone, PartialEq, Eq)]
pub struct Key(Zeroizing<[u8; 32]>);

/// Never the key.
impl std::fmt::Debug for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Key(…)")
    }
}

impl Key {
    pub fn to_hex(&self) -> Zeroizing<String> {
        secret_hex(&self.0)
    }

    /// 64 hex digits (either case), or `None`.
    pub fn from_hex(text: &str) -> Option<Key> {
        crate::unhex::<32>(text).map(|bytes| Key(Zeroizing::new(bytes)))
    }

    /// What the server keeps of this key for the account `id`.
    pub fn verifier(&self, id: &AccountId) -> [u8; 32] {
        let mut hasher = Sha256::new();
        hasher.update(VERIFIER_CONTEXT);
        hasher.update(id.0);
        hasher.update(self.0.as_slice());
        hasher.finalize().into()
    }
}

/// A password, or the key that was made from it already (a browser makes it
/// faster than this crate can there).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pass {
    Word(Password),
    Key(Key),
}

impl Pass {
    /// Whether an account can have it ([`Password::fits`]); a key was made of
    /// one that can.
    pub fn fits(&self) -> bool {
        match self {
            Pass::Word(password) => password.fits(),
            Pass::Key(_) => true,
        }
    }

    fn key(&self, salt: &[u8; 32]) -> Key {
        match self {
            Pass::Word(password) => password.key(salt),
            Pass::Key(key) => key.clone(),
        }
    }
}

/// PBKDF2 with HMAC-SHA-256 (RFC 8018).
fn derive(password: &[u8], salt: &[u8], rounds: u32, out: &mut [u8]) {
    pbkdf2::pbkdf2_hmac::<Sha256>(password, salt, rounds, out);
}

/// Lower-case hex that never moves while it is written, and is wiped.
fn secret_hex(bytes: &[u8; 32]) -> Zeroizing<String> {
    let mut text = Zeroizing::new(String::with_capacity(64));
    for byte in bytes {
        for digit in [byte >> 4, byte & 15] {
            text.push(char::from_digit(u32::from(digit), 16).unwrap_or('0'));
        }
    }
    text
}

// ---- ids and secrets ---------------------------------------------------------------------------

/// An account's id: 32 random bytes the server or the control panel made,
/// written as 64 lower-case hex digits.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AccountId(pub [u8; 32]);

impl std::fmt::Debug for AccountId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "AccountId({})", self.to_hex())
    }
}

impl AccountId {
    pub fn to_hex(&self) -> String {
        crate::hex(&self.0)
    }

    /// 64 hex digits (either case), or `None`.
    pub fn from_hex(text: &str) -> Option<AccountId> {
        crate::unhex::<32>(text).map(AccountId)
    }
}

impl Serialize for AccountId {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_hex())
    }
}

impl<'de> Deserialize<'de> for AccountId {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<AccountId, D::Error> {
        let text = String::deserialize(deserializer)?;
        AccountId::from_hex(&text).ok_or_else(|| serde::de::Error::custom("an id is not 64 hex digits"))
    }
}

/// What shows the server that this device is the one that signed in: 32
/// random bytes, made for one sign-in and kept with the other secrets.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(Zeroizing<[u8; 32]>);

/// Never the secret.
impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(…)")
    }
}

impl Secret {
    /// A new one.
    pub fn random() -> Secret {
        let mut bytes = Zeroizing::new([0u8; 32]);
        // As for ids and nonces: without random numbers nothing secure can be made.
        getrandom::fill(bytes.as_mut_slice()).expect("the system's random numbers");
        Secret(bytes)
    }

    pub fn to_hex(&self) -> Zeroizing<String> {
        secret_hex(&self.0)
    }

    /// 64 hex digits (either case), or `None`.
    pub fn from_hex(text: &str) -> Option<Secret> {
        crate::unhex::<32>(text).map(|bytes| Secret(Zeroizing::new(bytes)))
    }

    /// What the server keeps of it, as it keeps a proof's.
    pub fn lock(&self) -> CodeLock {
        CodeProof(*self.0).lock()
    }
}

// ---- requests ----------------------------------------------------------------------------------

/// A code as the server takes it ([`crate::server::request_body`]): never the
/// code itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShownCode {
    pub hash: CodeHash,
    pub proof: CodeProof,
}

impl ShownCode {
    pub fn of(code: &Code) -> ShownCode {
        ShownCode {
            hash: code.hash(),
            proof: code.proof(),
        }
    }
}

/// What a device asks the server about accounts (ADR-0057 §4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    /// Make the account, with the code that is joined to it, and sign this
    /// device in to it.
    Make {
        name: Name,
        pass: Pass,
        code: Option<ShownCode>,
    },
    /// Sign this device in, after signing `instead_of` out; the code is joined
    /// when the account has no Pro.
    SignIn {
        name: Name,
        pass: Pass,
        code: Option<ShownCode>,
        instead_of: Option<String>,
    },
    /// Join the code to the account.
    Join { id: AccountId, code: ShownCode },
    /// List the account's devices.
    Devices { id: AccountId },
    /// Sign another device out, or all others.
    SignOut { id: AccountId, other: Option<String> },
    /// Change the password.
    Password {
        id: AccountId,
        name: Name,
        current: Pass,
        new: Pass,
    },
    /// Delete the account with its devices and history.
    Delete { id: AccountId, name: Name, pass: Pass },
}

#[derive(Serialize)]
struct CodeOut {
    hash: String,
    proof: String,
}

#[derive(Serialize)]
struct RequestOut<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    hash: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    key: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    new_key: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    code: Option<CodeOut>,
    #[serde(skip_serializing_if = "Option::is_none")]
    instead_of: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    other: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    others: Option<bool>,
    proof: &'a str,
    device: &'a str,
    nonce: &'a str,
    platform: &'a str,
    os: &'a str,
    model: &'a str,
    app: &'a str,
}

impl Request {
    /// The path, after the server's address.
    pub fn path(&self) -> &'static str {
        match self {
            Request::Make { .. } => "/v1/account/make",
            Request::SignIn { .. } => "/v1/account/sign-in",
            Request::Join { .. } => "/v1/account/code",
            Request::Devices { .. } => "/v1/account/devices",
            Request::SignOut { .. } => "/v1/account/sign-out",
            Request::Password { .. } => "/v1/account/password",
            Request::Delete { .. } => "/v1/account/delete",
        }
    }

    /// The code that goes along.
    pub fn code(&self) -> Option<&ShownCode> {
        match self {
            Request::Make { code, .. } | Request::SignIn { code, .. } => code.as_ref(),
            Request::Join { code, .. } => Some(code),
            _ => None,
        }
    }

    /// Takes `shown` along, or no code, when it makes an account or signs in.
    pub fn take_code(&mut self, shown: Option<ShownCode>) {
        if let Request::Make { code, .. } | Request::SignIn { code, .. } = self {
            *code = shown;
        }
    }

    /// The JSON body, from the device whose `secret`, `device_id` and
    /// description these are. Passwords become keys here, which takes a tenth
    /// of a second or more each: never on a thread something waits for.
    pub fn body(
        &self,
        secret: &Secret,
        device_id: &str,
        nonce: &str,
        device: &server::Device,
    ) -> Zeroizing<String> {
        let (name, id) = match self {
            Request::Make { name, .. } | Request::SignIn { name, .. } => (Some(name), None),
            Request::Join { id, .. }
            | Request::Devices { id }
            | Request::SignOut { id, .. }
            | Request::Password { id, .. }
            | Request::Delete { id, .. } => (None, Some(id)),
        };
        let (key, new_key) = match self {
            Request::Make { name, pass, .. }
            | Request::SignIn { name, pass, .. }
            | Request::Delete { name, pass, .. } => (Some(pass.key(&name.salt()).to_hex()), None),
            Request::Password {
                name, current, new, ..
            } => {
                let salt = name.salt();
                (Some(current.key(&salt).to_hex()), Some(new.key(&salt).to_hex()))
            }
            _ => (None, None),
        };
        let (other, others) = match self {
            Request::SignOut {
                other: Some(other), ..
            } => (Some(other.as_str()), None),
            Request::SignOut { other: None, .. } => (None, Some(true)),
            _ => (None, None),
        };
        let proof = secret.to_hex();
        write(&RequestOut {
            name: name.map(Name::as_str),
            hash: id.map(AccountId::to_hex),
            key: key.as_ref().map(|key| key.as_str()),
            new_key: new_key.as_ref().map(|key| key.as_str()),
            code: self.code().map(|code| CodeOut {
                hash: code.hash.to_hex(),
                proof: code.proof.to_hex(),
            }),
            instead_of: match self {
                Request::SignIn { instead_of, .. } => instead_of.as_deref(),
                _ => None,
            },
            other,
            others,
            proof: &proof,
            device: device_id,
            nonce,
            platform: &device.platform,
            os: &device.os,
            model: &device.model,
            app: &device.app,
        })
    }
}

/// `body` as JSON, in a buffer with room for the longest the server takes, so
/// that it never moves and leaves a copy of its secrets behind.
fn write(body: &impl Serialize) -> Zeroizing<String> {
    let mut json = Vec::with_capacity(4096);
    serde_json::to_writer(&mut json, body).expect("a request serialises");
    Zeroizing::new(String::from_utf8(json).expect("JSON is UTF-8"))
}

/// The body of `/v1/check` and `/v1/leave` from a device signed in to the
/// account `id` ([`crate::server::Kind`]).
pub fn check_body(
    id: &AccountId,
    secret: &Secret,
    device_id: &str,
    nonce: &str,
    device: &server::Device,
) -> Zeroizing<String> {
    Zeroizing::new(server::body_about(
        &id.to_hex(),
        &secret.to_hex(),
        device_id,
        nonce,
        device,
    ))
}

/// `server` with `path` ([`Request::path`], [`STATUS_PATH`]).
pub fn endpoint(server: &Server, path: &str) -> String {
    format!("{}{path}", server.url.trim_end_matches('/'))
}

// ---- answers -----------------------------------------------------------------------------------

/// How the server answered a [`Request`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// It is done.
    Ok,
    /// No account has this name, or this is not its password: never which.
    Wrong,
    /// This cannot be a name.
    Name,
    /// Another account has the name.
    Taken,
    /// Only the owner makes accounts.
    Closed,
    /// An account is made only with a code.
    CodeNeeded,
    /// The code isn't listed, has expired, was removed, or has no lock.
    CodeInvalid,
    /// The code is joined to another account.
    CodeTaken,
    /// The account is signed in on as many devices as it allows ([`Answer::list`]).
    /// After `make` the account was made all the same.
    Limit,
    /// The owner blocked the account (said after the right password only).
    Blocked,
    /// Too many tries: [`Answer::wait_ms`] until the next one counts.
    Wait,
    /// The server takes no more accounts without Pro now.
    Full,
    /// This device is not signed in to the account.
    SignedOut,
}

/// An account, as an answer to one of its devices says it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    pub id: AccountId,
    /// Its name ([`Name::as_str`]).
    pub name: String,
    /// Whether its Pro works now.
    pub pro: bool,
    /// When its Pro ends, or ended when `pro` is false; `None`: it has no end,
    /// or there never was any.
    pub until_ms: Option<i64>,
    /// How many devices may be signed in; `None`: any number.
    pub limit: Option<u32>,
    /// How many are, those signed in with its code itself among them.
    pub devices: u32,
    /// A code is joined to it.
    pub code: bool,
    /// The owner made its password: the person should choose one.
    pub temporary: bool,
}

/// A device signed in to an account, or with its code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Device {
    /// The install's id ([`server::new_device_id`]).
    pub device: String,
    pub platform: String,
    pub os: String,
    pub model: String,
    pub app: String,
    pub first_ms: i64,
    pub last_ms: i64,
}

/// An answer whose signature, nonce and device id checked out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    /// The server key that signed it.
    pub key: PublicKey,
    pub result: Outcome,
    /// The account, with [`Outcome::Ok`] (but after deleting it) and
    /// [`Outcome::Limit`].
    pub account: Option<Account>,
    /// Its devices, the last used first: after listing them or signing one
    /// out, and with [`Outcome::Limit`].
    pub list: Option<Vec<Device>>,
    /// With [`Outcome::Wait`]: how long.
    pub wait_ms: Option<i64>,
    /// The controller's switch, as the list the server read says it.
    pub check_at_launch: bool,
    /// `updated_ms` of the list the server read.
    pub list_ms: i64,
    /// The server's clock when it answered.
    pub at_ms: i64,
}

#[derive(Deserialize)]
struct PayloadJson {
    nonce: String,
    device: String,
    at_ms: i64,
    result: Outcome,
    #[serde(default)]
    account: Option<Account>,
    #[serde(default)]
    list: Option<Vec<Device>>,
    #[serde(default)]
    wait_ms: Option<i64>,
    check_at_launch: bool,
    list_ms: i64,
}

/// Checks the answer to a request with this `nonce` from this `device`
/// against the server's public `keys`.
pub fn verify_answer(
    file: &[u8],
    keys: &[PublicKey],
    nonce: &str,
    device: &str,
) -> Result<Answer, AnswerError> {
    if file.len() > MAX_ANSWER_BYTES {
        return Err(AnswerError::Malformed("it is larger than 1 MiB"));
    }
    let (key, payload) = server::open(file, keys, ANSWER_CONTEXT)?;
    let payload: PayloadJson =
        serde_json::from_str(&payload).map_err(|_| AnswerError::Malformed("not an answer's payload"))?;
    if payload.nonce != nonce || payload.device != device {
        return Err(AnswerError::NotOurs);
    }
    Ok(Answer {
        key,
        result: payload.result,
        account: payload.account,
        list: payload.list,
        wait_ms: payload.wait_ms,
        check_at_launch: payload.check_at_launch,
        list_ms: payload.list_ms,
        at_ms: payload.at_ms,
    })
}

// ---- who makes accounts ------------------------------------------------------------------------

/// Who makes accounts, as the owner chose in the control panel (ADR-0057 §3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SignUp {
    /// Anyone.
    Open,
    /// Whoever has a code, which is joined to the account.
    WithCode,
    /// Only the owner.
    Closed,
}

/// Who makes accounts at the server whose public status is `status`; `None`
/// when that is no Pro server's, or one that knows no accounts.
pub fn sign_up(status: &[u8]) -> Option<SignUp> {
    #[derive(Deserialize)]
    struct StatusJson {
        accounts: AccountsJson,
    }
    #[derive(Deserialize)]
    struct AccountsJson {
        sign_up: String,
    }
    let status: StatusJson = serde_json::from_slice(status).ok()?;
    match status.accounts.sign_up.as_str() {
        "open" => Some(SignUp::Open),
        "code" => Some(SignUp::WithCode),
        "off" => Some(SignUp::Closed),
        _ => None,
    }
}

// ---- answers (the server's side, for tests) ----------------------------------------------------

/// An answer's payload as the server writes it, its fields in the server's
/// order.
#[cfg(feature = "issue")]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AnswerOut {
    pub nonce: String,
    pub device: String,
    pub at_ms: i64,
    pub result: Outcome,
    pub account: Option<Account>,
    pub list: Option<Vec<Device>>,
    pub wait_ms: Option<i64>,
    pub check_at_launch: bool,
    pub list_ms: i64,
}

/// An answer signed as the server signs it.
#[cfg(feature = "issue")]
pub fn sign_answer(answer: &AnswerOut, secret: &[u8; 32], key_id: u8) -> String {
    let payload = serde_json::to_string(answer).expect("an answer serialises");
    server::sign_with(ANSWER_CONTEXT, &payload, secret, key_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_the_published_numbers() {
        let derived = |password: &[u8], salt: &[u8], rounds| {
            let mut out = [0u8; 64];
            derive(password, salt, rounds, &mut out);
            crate::hex(&out)
        };
        // RFC 7914 §11.
        assert_eq!(
            derived(b"passwd", b"salt", 1),
            "55ac046e56e3089fec1691c22544b605f94185216dde0465e68b9d57c20dacbc\
             49ca9cccf179b645991664b39d77ef317c71b845b1e30bd509112041d3a19783"
        );
        assert_eq!(
            derived(b"Password", b"NaCl", 80_000),
            "4ddcd8f60b98be21830cee5ef22701f9641a4418d04c0414aeff08876b34ab56\
             a1d425a1225833549adb841b51c9b3176a272bdebba1d078478f62b397f33c8d"
        );
        // A password longer than a block of SHA-256 (Python's hashlib).
        assert_eq!(
            derived(&[b'x'; 100], b"salt", 3)[..64],
            *"59bfa49750dd5462ce38370a1e7abe0736ff334cf1c2f0d84f23a03435d660d1"
        );
        // OpenSSL's, with few rounds, as the server's and the panel's tests have them.
        let vectors: serde_json::Value = serde_json::from_slice(
            &std::fs::read(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../tests/contract/pro-accounts.json"
            ))
            .unwrap(),
        )
        .unwrap();
        for vector in vectors["quick_keys"].as_array().unwrap() {
            let password = Password::from(vector["password"].as_str().unwrap());
            let salt = crate::unhex::<32>(vector["salt"].as_str().unwrap()).unwrap();
            let rounds = u32::try_from(vector["rounds"].as_u64().unwrap()).unwrap();
            let mut key = [0u8; 32];
            derive(password.normalized().as_bytes(), &salt, rounds, &mut key);
            assert_eq!(crate::hex(&key), vector["key"].as_str().unwrap(), "{vector}");
        }
    }

    #[test]
    fn secrets_are_never_shown() {
        let password = Password::from("correct horse battery");
        let key = Key::from_hex(&"ab".repeat(32)).unwrap();
        let secret = Secret::random();
        let name = Name::parse("Ada").unwrap();
        let request = Request::Password {
            id: AccountId([1; 32]),
            name,
            current: Pass::Word(password.clone()),
            new: Pass::Key(key.clone()),
        };
        let shown = format!("{password:?} {key:?} {secret:?} {request:?}");
        assert!(!shown.contains("horse") && !shown.contains("abab"), "{shown}");
        assert!(!shown.contains(secret.to_hex().as_str()));
        assert_ne!(secret, Secret::random(), "each sign-in has its own");
        assert_eq!(Secret::from_hex(&secret.to_hex()), Some(secret));
        assert_eq!(Secret::from_hex("ab"), None);
    }

    #[test]
    fn a_password_is_read_in_one_form_and_measured_in_characters() {
        assert!(!Password::from("").fits() && !Password::from("1234567").fits());
        assert!(Password::from("        ").fits(), "any characters count");
        let long = "𝄞".repeat(128);
        assert!(Password::from(long.as_str()).fits());
        assert!(!Password::from(format!("{long}x")).fits());
        // A ligature that NFKC writes out counts as what it becomes.
        assert!(Password::from("\u{fdfa}").fits());
        assert_eq!(Password::from("ｐａ\u{308}ss").normalized().as_str(), "päss");
    }

    #[test]
    fn the_status_says_who_makes_accounts() {
        for (text, says) in [
            ("open", Some(SignUp::Open)),
            ("code", Some(SignUp::WithCode)),
            ("off", Some(SignUp::Closed)),
            ("later", None),
        ] {
            let status = format!(r#"{{"server":"jellyfesh-pro","api":3,"accounts":{{"sign_up":"{text}"}}}}"#);
            assert_eq!(sign_up(status.as_bytes()), says);
        }
        assert_eq!(sign_up(br#"{"server":"jellyfesh-pro","api":2}"#), None);
        assert_eq!(sign_up(b"<html>"), None);
    }

    #[test]
    fn the_domains_meet_no_other() {
        let all: [&[u8]; 9] = [
            SALT_CONTEXT,
            VERIFIER_CONTEXT,
            ANSWER_CONTEXT,
            server::ANSWER_CONTEXT,
            server::ADMIN_CONTEXT,
            crate::CONTEXT,
            crate::list::LIST_CONTEXT,
            crate::list::LIST_CONTEXT_V2,
            crate::codes::LOCK_CONTEXT,
        ];
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                assert!(!a.starts_with(b) && !b.starts_with(a), "{a:?} {b:?}");
            }
        }
    }
}
