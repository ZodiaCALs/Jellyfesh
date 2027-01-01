//! Jellyfesh Pro in Jellyfesh Web (ADR-0021, ADR-0032, ADR-0043, ADR-0054), as the core's `pro.rs`: from
//! a Pro Preview build (`JF_PRO_PREVIEW=1` when jf-web was built), the account this browser is signed
//! in to (ADR-0057, [`accounts`]) or a code the person entered, accepted only when the owner's signed
//! list lists it and checked again at every visit while the list's switch is on. The rules are
//! `jf_licence::check`, the core's own. Jellyfesh Web is sold in no store, so codes always work here and
//! there are no store entitlements; Pro Preview comes first, as in the core.
//!
//! The page does the fetching: [`Pro::request`] says what to fetch for the step that waits (a
//! simple GET of the list, or a POST to the Pro server the list names, once this browser signs in
//! with it, carrying the code's hash and proof, this browser's random id, a nonce and the device the
//! page describes), and the page hands the answer back with the time ([`Pro::apply`],
//! [`Pro::entered`]), which is read against what was asked.

pub mod accounts;

use jf_licence::PublicKey;
use jf_licence::check::{self, Asks, CodeStatus, EntryError, Fetched, Kept, Plan, Problem};
use jf_licence::codes::{Code, CodeHash, CodeProof};
use jf_licence::list;
pub use jf_licence::server::Server;
use jf_licence::server::{self as pro_server, Answer, Kind};
use serde::Serialize;

/// Whether this build is a Pro Preview build: only `JF_PRO_PREVIEW=1` counts.
pub fn preview_build() -> bool {
    option_env!("JF_PRO_PREVIEW") == Some("1")
}

/// Where Pro comes from (the core's `ProSource`, without stores).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum ProSource {
    None,
    Preview,
    Code {
        /// The code's last group: "code …-ABCDE".
        suffix: String,
    },
    /// The account this browser is signed in to.
    Account {
        name: String,
    },
}

/// The Pro slice (the core's `ProSnapshot`, without stores).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProSnapshot {
    pub active: bool,
    pub source: ProSource,
    pub preview: bool,
    /// Whether Enter Code… is offered (always on the web).
    pub codes: bool,
    /// The code kept in this browser, and what its checks said.
    pub code: Option<CodeStatus>,
    /// Enter Code is reading the list: Activate reads "Checking…".
    pub entering: bool,
    /// Why the last code entered was refused.
    pub code_error: Option<EntryError>,
    /// With `code_error` Limit: how many devices the code is signed in on.
    pub devices_in_use: Option<u32>,
    /// Entering a code signs this browser in with the Jellyfesh Pro server (ADR-0043).
    pub signs_in: bool,
    /// The offer to sign this browser in with it (ADR-0054), while there is one.
    pub sign_in: Option<ProSignIn>,
    /// What it says about accounts (ADR-0057), its fields beside these.
    #[serde(flatten)]
    pub accounts: accounts::AccountsSnapshot,
}

/// The offer to sign this browser in with the Jellyfesh Pro server (the core's `ProSignIn`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProSignIn {
    /// When Pro pauses unless this browser signs in.
    pub until_ms: i64,
    /// Pro is paused until this browser signs in.
    pub needed: bool,
    /// The person hasn't seen the offer: show it now, by itself.
    pub prompt: bool,
    /// The sign-in is running.
    pub signing_in: bool,
    /// Why the last try didn't sign this browser in.
    pub error: Option<EntryError>,
    /// With `error` Limit: how many devices the code is signed in on.
    pub devices_in_use: Option<u32>,
    /// The page has no code to sign in with any more: open Enter Code.
    pub code_needed: bool,
}

/// What the page fetched: the list, or the server's answer.
#[derive(Debug, Clone)]
pub enum Got {
    List(list::List),
    Server(Answer),
}

/// What the page is asked to fetch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Request {
    /// `GET` (the list) or `POST` (the server).
    pub method: &'static str,
    pub url: String,
    /// The POST's body.
    pub body: Option<String>,
    /// The POST's `Content-Type`: text, so the browser's request needs no preflight (the server
    /// reads the JSON whatever the type says).
    pub content_type: Option<&'static str>,
}

impl Request {
    fn get(url: String) -> Request {
        Request {
            method: "GET",
            url,
            body: None,
            content_type: None,
        }
    }

    fn post(url: String, body: String) -> Request {
        Request {
            method: "POST",
            url,
            body: Some(body),
            content_type: Some("text/plain;charset=UTF-8"),
        }
    }
}

/// How Enter Code or Sign In This Device goes on after an answer ([`Pro::entry_answered`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entered {
    /// There is more to fetch ([`Pro::request`]).
    Again,
    /// The code is kept: the page keeps its 20 characters with the other secrets.
    Kept(String),
    /// The code is joined to the account this browser is signed in to: none is kept here.
    Joined,
    /// It was refused, and with Limit it is signed in on this many devices.
    Refused(EntryError, Option<u32>),
}

/// What was asked and waits for its answer.
#[derive(Debug, Clone)]
enum Pending {
    List,
    Server {
        keys: Vec<PublicKey>,
        nonce: String,
        hash: String,
        device: String,
    },
}

/// Why a code was refused, and with Limit on how many devices it is signed in.
#[derive(Debug, Clone, Copy)]
struct Refused {
    error: EntryError,
    devices: Option<u32>,
}

/// Pro as the page holds it.
#[derive(Debug)]
pub struct Pro {
    preview: bool,
    keys: Vec<PublicKey>,
    /// Where the page reads the list.
    list_url: String,
    /// This browser as the page described it (ADR-0043 §2).
    device: pro_server::Device,
    kept: Kept,
    /// A check of the kept code is waiting for an answer.
    checking: Option<Plan>,
    /// Enter Code or Sign In This Device is waiting for an answer.
    entering: Option<check::Entry>,
    /// What the page was asked to fetch.
    pending: Option<Pending>,
    /// The page was last asked to ask the server, not the list.
    asked_server: bool,
    /// Why Enter Code refused the last code.
    refused: Option<Refused>,
    /// Why Sign In This Device didn't.
    sign_in_refused: Option<Refused>,
    code_needed: bool,
    accounts: accounts::Accounts,
    /// What became of a code entered while signed in to an account.
    joined: Option<Result<(), EntryError>>,
}

/// What the page's `fetch` of the list at `url` gave: the HTTP status (0 when it could not be
/// reached) and the text.
pub fn read(url: &str, keys: &[PublicKey], status: u16, body: Option<&str>) -> Result<list::List, Problem> {
    match (status, body) {
        (0, _) | (200..=299, None) => Err(Problem::Offline),
        (200..=299, Some(body)) => list::verify_from(url, body.as_bytes(), keys).map_err(Problem::from),
        _ => Err(Problem::Unavailable),
    }
}

/// What the page's POST to the Pro server gave, checked against what was asked.
pub fn read_answer(
    keys: &[PublicKey],
    status: u16,
    body: Option<&str>,
    expected: &pro_server::Expected<'_>,
) -> Result<Answer, Problem> {
    match (status, body) {
        (0, _) | (200, None) => Err(Problem::Offline),
        (200, Some(body)) => {
            pro_server::verify_answer(body.as_bytes(), keys, expected).map_err(Problem::from)
        }
        _ => Err(Problem::Unavailable),
    }
}

impl Pro {
    /// Pro for this build, these keys and the server built in, if one is, with what an earlier
    /// visit kept (`kept`, the JSON [`Pro::kept`] gave; anything unreadable counts as nothing kept).
    pub fn new(preview: bool, keys: Vec<PublicKey>, server: Option<Server>, kept: Option<&str>) -> Pro {
        let mut kept: Kept = kept
            .and_then(|text| serde_json::from_str(text).ok())
            .unwrap_or_default();
        kept.built_in = server.filter(|server| !server.keys.is_empty());
        Pro {
            preview,
            keys,
            list_url: Pro::list_url(),
            device: pro_server::Device {
                platform: "web".into(),
                app: env!("CARGO_PKG_VERSION").into(),
                ..pro_server::Device::default()
            },
            kept,
            checking: None,
            entering: None,
            pending: None,
            asked_server: false,
            refused: None,
            sign_in_refused: None,
            code_needed: false,
            accounts: accounts::Accounts::default(),
            joined: None,
        }
    }

    /// Pro for this release: its preview setting, its keys and the server built in.
    pub fn for_release(kept: Option<&str>) -> Pro {
        let url = pro_server::release_url();
        let server = pro_server::built_in(url.as_deref(), &pro_server::release_keys());
        Pro::new(preview_build(), jf_licence::release_keys(), server, kept)
    }

    /// The same, reading the list at `url` (tests serve their own).
    pub fn reading(mut self, url: &str) -> Pro {
        self.list_url = url.to_owned();
        self
    }

    /// Where this build reads the list (ADR-0032 §2).
    pub fn list_url() -> String {
        list::release_url()
    }

    /// The Pro server, if one is known: the one the list names, else the one built in.
    pub fn server_url(&self) -> Option<String> {
        check::server(&self.kept).map(|server| server.url)
    }

    /// This browser, as the page describes it from User-Agent Client Hints (or the user agent):
    /// "Windows 11", "Chrome 131".
    pub fn set_device(&mut self, os: &str, model: &str) {
        self.device = pro_server::Device {
            platform: "web".into(),
            os: os.into(),
            model: model.into(),
            app: env!("CARGO_PKG_VERSION").into(),
        }
        .tidy("web");
    }

    fn status(&self, now_ms: i64) -> Option<CodeStatus> {
        check::status(&self.kept, now_ms, self.checking.is_some())
    }

    fn source(&self, now_ms: i64) -> ProSource {
        if self.preview {
            return ProSource::Preview;
        }
        if let Some(account) = self.account_status(now_ms).filter(|status| status.active) {
            return ProSource::Account { name: account.name };
        }
        match self.status(now_ms) {
            Some(status) if status.active => ProSource::Code {
                suffix: status.suffix,
            },
            _ => ProSource::None,
        }
    }

    /// Whether Pro features work at `now_ms`.
    pub fn active(&self, now_ms: i64) -> bool {
        self.source(now_ms) != ProSource::None
    }

    pub fn snapshot(&self, now_ms: i64) -> ProSnapshot {
        let code = self.status(now_ms);
        let offer = code.as_ref().and_then(|code| code.sign_in);
        let by_account = self.account_status(now_ms).is_some_and(|account| account.active);
        ProSnapshot {
            active: self.active(now_ms),
            source: self.source(now_ms),
            preview: self.preview,
            codes: true,
            code,
            entering: self.accounts.acts.joining() || self.entering.as_ref().is_some_and(|e| !e.is_sign_in()),
            code_error: self.refused.map(|refused| refused.error),
            devices_in_use: self.refused.and_then(|refused| refused.devices),
            signs_in: check::server(&self.kept).is_some(),
            // Pro Preview has Pro for everyone, and an account whose Pro works needs no code: nothing to
            // sign in for.
            sign_in: offer
                .filter(|_| !self.preview && !by_account)
                .map(|offer| ProSignIn {
                    until_ms: offer.until_ms,
                    needed: offer.needed,
                    prompt: offer.prompt,
                    signing_in: self.entering.as_ref().is_some_and(|e| e.is_sign_in()),
                    error: self.sign_in_refused.map(|refused| refused.error),
                    devices_in_use: self.sign_in_refused.and_then(|refused| refused.devices),
                    code_needed: self.code_needed,
                }),
            accounts: self.accounts_snapshot(now_ms),
        }
    }

    /// What the page keeps between visits (JSON; no code, only its hash and last group).
    pub fn kept(&self) -> String {
        serde_json::to_string(&self.kept).unwrap_or_default()
    }

    /// Starts a check for `plan` unless one waits already; returns what to ask for.
    fn start(&mut self, plan: Plan) -> Plan {
        if plan == Plan::Nothing || self.checking.is_some() {
            return Plan::Nothing;
        }
        // The server needs something to be asked with.
        if check::asks(&self.kept, plan) != Asks::List && self.signed_in_ask().is_none() {
            return Plan::Nothing;
        }
        self.checking = Some(plan);
        plan
    }

    /// The server this browser is signed in with, and the hash, proof and id to ask it with about
    /// the kept code.
    fn signed_in_ask(&self) -> Option<(Server, CodeHash, CodeProof, String)> {
        let Asks::Server(server) = check::asks(&self.kept, Plan::Check) else {
            return None;
        };
        let code = self.kept.code.as_ref()?;
        Some((
            server,
            CodeHash::from_hex(&code.hash)?,
            CodeProof::from_hex(code.proof.as_deref()?)?,
            self.kept.device_id.clone()?,
        ))
    }

    /// A POST to the server, remembering what it must answer.
    fn post(
        &mut self,
        server: Server,
        kind: Kind,
        hash: CodeHash,
        proof: CodeProof,
        device: String,
    ) -> Request {
        let nonce = pro_server::new_nonce();
        let body = pro_server::request_body(&hash, &proof, &device, &nonce, &self.device);
        let request = Request::post(pro_server::endpoint(&server.url, kind), body);
        if kind != Kind::Leave {
            self.pending = Some(Pending::Server {
                keys: server.keys,
                nonce,
                hash: hash.to_hex(),
                device,
            });
            self.asked_server = true;
        }
        request
    }

    /// A GET of the list.
    fn get_list(&mut self) -> Request {
        self.pending = Some(Pending::List);
        self.asked_server = false;
        self.list_request()
    }

    fn list_request(&self) -> Request {
        Request::get(self.list_url.clone())
    }

    /// What to fetch for the step that waits: Enter Code or Sign In This Device, or a check (or a
    /// read of the list); `None` when nothing waits.
    pub fn request(&mut self) -> Option<Request> {
        if let Some(number) = self.accounts.joining {
            return self.act_request(number);
        }
        if let Some(entry) = self.entering.clone() {
            return Some(match entry.asks() {
                Asks::List => self.get_list(),
                Asks::Server(server) => {
                    let device = check::device_id(&mut self.kept);
                    let code = entry.code();
                    self.post(server, Kind::Activate, code.hash(), code.proof(), device)
                }
            });
        }
        let plan = self.checking?;
        match check::asks(&self.kept, plan) {
            Asks::List => Some(self.get_list()),
            Asks::Server(_) => {
                let (server, hash, proof, device) = self.signed_in_ask()?;
                Some(self.post(server, Kind::Check, hash, proof, device))
            }
        }
    }

    /// The page's answer to what [`Pro::request`] asked: the HTTP status (0 when it could not be
    /// reached) and the text, read as the list or the server's answer.
    pub fn read_fetched(&mut self, status: u16, body: Option<&str>) -> Result<Got, Problem> {
        match self.pending.take() {
            Some(Pending::List) => read(&self.list_url, &self.keys, status, body).map(Got::List),
            Some(Pending::Server {
                keys,
                nonce,
                hash,
                device,
            }) => {
                let expected = pro_server::Expected {
                    nonce: &nonce,
                    hash: &hash,
                    device: &device,
                };
                read_answer(&keys, status, body, &expected).map(Got::Server)
            }
            // Nothing was asked: not an answer.
            None => Err(Problem::Unavailable),
        }
    }

    /// What the page fetched, as the rules take it.
    fn fetched<'a>(&self, result: Result<&'a Got, Problem>) -> Fetched<'a> {
        match result {
            Ok(Got::List(list)) => Fetched::List(list),
            Ok(Got::Server(answer)) => Fetched::Server(answer),
            Err(problem) if self.asked_server => Fetched::ServerFailed(problem),
            Err(problem) => Fetched::Failed(problem),
        }
    }

    /// Remove Code's message to the server, sent before [`Pro::remove`] (its answer only goes to
    /// the log): this browser leaves the code, so its place in the device limit is free. `None`
    /// when this browser isn't signed in.
    pub fn leave_request(&mut self) -> Option<Request> {
        let (server, hash, proof, device) = self.signed_in_ask()?;
        Some(self.post(server, Kind::Leave, hash, proof, device))
    }

    /// The visit's check (ADR-0032 §3): what to read the list for, if anything.
    pub fn at_launch(&mut self, now_ms: i64) -> Plan {
        let plan = check::at_launch(&self.kept, now_ms);
        self.start(plan)
    }

    /// Check Again.
    pub fn on_request(&mut self) -> Plan {
        let plan = check::on_request(&self.kept);
        self.start(plan)
    }

    /// The browser is online again: a check that failed is tried again.
    pub fn network_back(&mut self) -> Plan {
        let plan = check::network_back(&self.kept);
        self.start(plan)
    }

    /// When the page should call [`Pro::at_wake`]: the grace period's end or a retry.
    pub fn next_wake(&self, now_ms: i64) -> Option<i64> {
        if self.checking.is_some() {
            return None;
        }
        check::next_wake(&self.kept, now_ms)
    }

    /// A wake: a retry may be due.
    pub fn at_wake(&mut self, now_ms: i64) -> Plan {
        let plan = check::at_wake(&self.kept, now_ms);
        self.start(plan)
    }

    /// The answer for the check that waits. Returns what to ask for next: a read of the switch
    /// that found it on asks for a check at once, and a server that didn't answer for a look at the
    /// list. A check that asks the list is answered here by the one just read.
    pub fn apply(&mut self, result: Result<&Got, Problem>, now_ms: i64) -> Plan {
        let Some(plan) = self.checking.take() else {
            return Plan::Nothing;
        };
        let fetched = self.fetched(result);
        let follow = check::apply(&mut self.kept, plan, fetched, now_ms);
        match (result, follow) {
            (Ok(Got::List(list)), Plan::Check) if check::asks(&self.kept, Plan::Check) == Asks::List => {
                check::apply(&mut self.kept, Plan::Check, Fetched::List(list), now_ms);
                Plan::Nothing
            }
            _ => self.start(follow),
        }
    }

    /// Enter Code: checks the text. A code waits for its answers ([`Pro::entered`]); anything else
    /// is refused at once.
    pub fn enter(&mut self, text: &str) -> Result<(), EntryError> {
        match Code::parse(text) {
            Some(code) => {
                self.refused = None;
                // While signed in to an account, the code is joined to it.
                match self.accounts.acts.join(&self.kept, &code) {
                    Ok(Some(number)) => self.accounts.joining = Some(number),
                    Ok(None) => {}
                    Err(_) => self.entering = Some(check::Entry::enter(&self.kept, code)),
                }
                Ok(())
            }
            None => {
                self.entering = None;
                self.refused = Some(Refused {
                    error: EntryError::Malformed,
                    devices: None,
                });
                Err(EntryError::Malformed)
            }
        }
    }

    /// Sign In This Device (ADR-0054 §2), with the code the page keeps with its secrets, if it is
    /// still there. Returns whether to fetch what [`Pro::request`] says and hand it to
    /// [`Pro::entered`]; if not, the person enters the code again (`code_needed`).
    pub fn sign_in(&mut self, code: Option<&str>) -> bool {
        self.sign_in_refused = None;
        self.entering = code
            .and_then(Code::parse)
            .and_then(|code| check::Entry::sign_in(&self.kept, code));
        self.code_needed = self.entering.is_none();
        self.entering.is_some()
    }

    /// Not Now: the offer was seen.
    pub fn put_off_sign_in(&mut self) {
        check::put_off(&mut self.kept);
    }

    /// The answer for Enter Code or Sign In This Device: the code to keep with the other secrets
    /// (its 20 characters), `None` when there is something else to fetch first ([`Pro::request`]), or
    /// why it was refused.
    pub fn entered(
        &mut self,
        result: Result<&Got, Problem>,
        now_ms: i64,
    ) -> Result<Option<String>, EntryError> {
        let Some(mut entry) = self.entering.take() else {
            return Err(EntryError::Malformed);
        };
        let fetched = self.fetched(result);
        let Some(answer) = entry.answered(&mut self.kept, fetched, now_ms) else {
            self.entering = Some(entry);
            return Ok(None);
        };
        let refused = answer.err().map(|error| Refused {
            error,
            devices: match result {
                Ok(Got::Server(answer)) if error == EntryError::Limit => Some(answer.devices),
                _ => None,
            },
        });
        if entry.is_sign_in() {
            self.sign_in_refused = refused;
        } else {
            self.refused = refused;
            if refused.is_none() {
                self.sign_in_refused = None;
                self.code_needed = false;
            }
        }
        match refused {
            None => Ok(Some(entry.code().as_str().to_owned())),
            Some(refused) => Err(refused.error),
        }
    }

    /// The page's answer for Enter Code or Sign In This Device, to what [`Pro::request`] asked: the HTTP
    /// status (0 when it could not be reached) and the text.
    pub fn entry_answered(&mut self, status: u16, body: Option<&str>, now_ms: i64) -> Entered {
        if let Some(number) = self.accounts.joining {
            if self.act_answered(number, status, body, now_ms) || self.entering.is_some() {
                return Entered::Again;
            }
            self.accounts.joining = None;
            return match self.joined.take() {
                Some(Ok(())) => Entered::Joined,
                Some(Err(error)) => {
                    self.refused = Some(Refused { error, devices: None });
                    Entered::Refused(error, None)
                }
                // The person signed out meanwhile.
                None => Entered::Refused(EntryError::Unavailable, None),
            };
        }
        let result = self.read_fetched(status, body);
        let devices = match &result {
            Ok(Got::Server(answer)) => Some(answer.devices),
            _ => None,
        };
        match self.entered(result.as_ref().map_err(|p| *p), now_ms) {
            Ok(Some(code)) => {
                // (An account whose Pro came on meanwhile needs no code.)
                self.let_code_go(now_ms);
                Entered::Kept(code)
            }
            Ok(None) => Entered::Again,
            Err(error) => Entered::Refused(error, devices.filter(|_| error == EntryError::Limit)),
        }
    }

    /// Nothing that was being done with the code goes on: it is gone.
    fn forget_code_steps(&mut self) {
        self.checking = None;
        self.entering.take_if(|entry| entry.is_sign_in());
        self.sign_in_refused = None;
        self.code_needed = false;
    }

    /// Remove Code. The browser keeps its device id.
    pub fn remove(&mut self) {
        check::remove(&mut self.kept);
        self.checking = None;
        self.entering = None;
        self.pending = None;
        self.refused = None;
        self.sign_in_refused = None;
        self.code_needed = false;
    }

    /// The keys the list is checked against.
    pub fn keys(&self) -> &[PublicKey] {
        &self.keys
    }
}

#[cfg(test)]
mod tests {
    use jf_licence::check::{CodeState, DAY_MS, GRACE_MS};
    use jf_licence::list::Entry;
    use jf_licence::server::{AnswerOut, Verdict};

    use super::*;

    /// A TEST SEED (the golden vectors' and `web.yml`'s test build's), never a release key.
    const SECRET: [u8; 32] = [7; 32];
    /// The Pro server's TEST SEED (the golden vectors'), never a release key.
    const SERVER_SECRET: [u8; 32] = [5; 32];
    const T0: i64 = 1_796_688_000_000;
    const CODE: &str = "7K3QF-9XH2M-R4TWZ-0CBND";

    fn keys() -> Vec<PublicKey> {
        vec![jf_licence::public_key(&SECRET, 3)]
    }

    fn server() -> Server {
        Server {
            url: "https://pro.example.workers.dev".into(),
            keys: vec![jf_licence::public_key(&SERVER_SECRET, 1)],
        }
    }

    fn list(updated_ms: i64, check_at_launch: bool, codes: &[&str]) -> String {
        let entries: Vec<Entry> = codes
            .iter()
            .map(|c| Entry {
                hash: Code::parse(c).unwrap().hash().to_hex(),
                added: "2026-12-07".into(),
                note: None,
            })
            .collect();
        list::sign(
            &list::payload(1, updated_ms, check_at_launch, &entries),
            &SECRET,
            3,
        )
    }

    /// Fetches what the page is asked to (the list is `body`) and reads it.
    fn answer(pro: &mut Pro, status: u16, body: Option<&str>) -> Result<Got, Problem> {
        let request = pro.request().expect("something to fetch");
        assert_eq!(request.method, "GET");
        pro.read_fetched(status, body)
    }

    /// What the server would answer the request the page is asked to make.
    fn server_answer(
        pro: &mut Pro,
        verdict: Verdict,
        check_at_launch: bool,
    ) -> (Request, Result<Got, Problem>) {
        let request = pro.request().expect("something to ask");
        assert_eq!(request.method, "POST");
        let body: serde_json::Value = serde_json::from_str(request.body.as_deref().unwrap()).unwrap();
        let text = |key: &str| body[key].as_str().unwrap().to_owned();
        let out = AnswerOut {
            nonce: text("nonce"),
            hash: text("hash"),
            device: text("device"),
            at_ms: T0,
            verdict,
            devices: 3,
            limit: Some(3),
            expires_ms: None,
            check_at_launch,
            list_ms: T0,
        };
        let file = jf_licence::server::sign_answer(&out, &SERVER_SECRET, 1);
        let got = pro.read_fetched(200, Some(&file));
        (request, got)
    }

    #[test]
    fn a_listed_code_turns_pro_on_and_is_kept_without_the_code() {
        let mut pro = Pro::new(false, keys(), None, None);
        assert!(!pro.active(T0));
        assert!(!pro.snapshot(T0).signs_in, "no server: nothing sent");
        assert_eq!(pro.at_launch(T0), Plan::Nothing, "no code: the list is not read");
        assert_eq!(pro.enter("not a code"), Err(EntryError::Malformed));
        assert_eq!(pro.snapshot(T0).code_error, Some(EntryError::Malformed));
        pro.enter("7k3qf 9xh2m r4twz ocbnd").unwrap();
        assert!(pro.snapshot(T0).entering);
        let body = list(T0, true, &[CODE]);
        let fetched = answer(&mut pro, 200, Some(&body));
        let kept = pro.entered(fetched.as_ref().map_err(|p| *p), T0);
        assert_eq!(kept, Ok(Some("7K3QF9XH2MR4TWZ0CBND".into())));
        let snapshot = pro.snapshot(T0);
        assert!(snapshot.active && !snapshot.entering);
        assert_eq!(
            snapshot.source,
            ProSource::Code {
                suffix: "0CBND".into()
            }
        );
        assert!(!pro.kept().contains("7K3QF"), "{}", pro.kept());
        // The next visit reads what was kept and checks again.
        let mut pro = Pro::new(false, keys(), None, Some(&pro.kept()));
        assert!(pro.active(T0 + DAY_MS));
        assert_eq!(pro.at_launch(T0 + DAY_MS), Plan::Check);
        assert_eq!(pro.at_launch(T0 + DAY_MS), Plan::Nothing, "one check at a time");
        let removed = list(T0 + 1, true, &[]);
        let fetched = answer(&mut pro, 200, Some(&removed));
        assert_eq!(
            pro.apply(fetched.as_ref().map_err(|p| *p), T0 + DAY_MS),
            Plan::Nothing
        );
        let snapshot = pro.snapshot(T0 + DAY_MS);
        assert!(!snapshot.active);
        assert_eq!(snapshot.code.unwrap().state, CodeState::Removed);
        assert_eq!(pro.leave_request(), None, "no server: nothing to tell");
    }

    #[test]
    fn what_the_page_fetched_reads_as_the_core_reads_it() {
        let pro = Pro::new(false, keys(), None, None);
        let read = |status, body: Option<&str>| super::read(&Pro::list_url(), pro.keys(), status, body);
        assert_eq!(read(0, None).unwrap_err(), Problem::Offline);
        assert_eq!(
            read(404, Some("404: Not Found")).unwrap_err(),
            Problem::Unavailable
        );
        assert_eq!(read(503, None).unwrap_err(), Problem::Unavailable);
        assert_eq!(read(200, Some("{}")).unwrap_err(), Problem::Invalid);
        let other = list::sign(&list::payload(1, T0, true, &[]), &[9; 32], 3);
        assert_eq!(read(200, Some(&other)).unwrap_err(), Problem::Invalid);
        assert!(read(200, Some(&list(T0, true, &[]))).is_ok());
        // An answer nobody asked for is not one.
        let mut pro = Pro::new(false, keys(), None, None);
        assert_eq!(
            pro.read_fetched(200, Some(&list(T0, true, &[]))).unwrap_err(),
            Problem::Unavailable
        );
    }

    #[test]
    fn unreachable_for_fourteen_days_pauses_and_the_network_coming_back_tries_again() {
        let mut pro = Pro::new(false, keys(), None, None);
        pro.enter(CODE).unwrap();
        let body = list(T0, true, &[CODE]);
        let fetched = answer(&mut pro, 200, Some(&body));
        pro.entered(fetched.as_ref().map_err(|p| *p), T0).unwrap();
        let mut pro = Pro::new(false, keys(), None, Some(&pro.kept()));
        assert_eq!(pro.at_launch(T0 + 2 * DAY_MS), Plan::Check);
        pro.request().unwrap();
        pro.apply(Err(Problem::Offline), T0 + 2 * DAY_MS);
        let code = pro.snapshot(T0 + 2 * DAY_MS).code.unwrap();
        assert_eq!(
            (code.state, code.until_ms),
            (CodeState::Unchecked, Some(T0 + GRACE_MS))
        );
        assert!(pro.active(T0 + GRACE_MS - 1));
        assert!(!pro.active(T0 + GRACE_MS));
        assert_eq!(
            pro.next_wake(T0 + 2 * DAY_MS + 1),
            Some(T0 + 2 * DAY_MS + check::RETRY_MS)
        );
        assert_eq!(pro.network_back(), Plan::Check);
        assert_eq!(
            pro.snapshot(T0 + 2 * DAY_MS).code.unwrap().state,
            CodeState::Checking
        );
        let fetched = answer(&mut pro, 200, Some(&body));
        pro.apply(fetched.as_ref().map_err(|p| *p), T0 + 3 * DAY_MS);
        assert_eq!(pro.snapshot(T0 + 3 * DAY_MS).code.unwrap().state, CodeState::On);
        pro.remove();
        assert_eq!(pro.snapshot(T0).code, None);
    }

    #[test]
    fn preview_comes_first() {
        let pro = Pro::new(true, keys(), None, None);
        assert_eq!(pro.snapshot(T0).source, ProSource::Preview);
        assert!(pro.snapshot(T0).preview && pro.snapshot(T0).codes);
        assert!(Pro::list_url().starts_with("http"));
    }

    #[test]
    fn with_a_server_the_page_signs_this_browser_in_and_out() {
        let mut pro = Pro::new(false, keys(), Some(server()), None);
        pro.set_device("Windows 11", "Chrome 131");
        assert!(pro.snapshot(T0).signs_in);
        assert_eq!(
            pro.server_url().as_deref(),
            Some("https://pro.example.workers.dev")
        );
        // Enter Code: a POST to the server with the hash, the proof, an id, a nonce and the
        // browser, as text so it needs no preflight. Never the code.
        pro.enter(CODE).unwrap();
        let (request, got) = server_answer(&mut pro, Verdict::Active, true);
        assert_eq!(request.url, "https://pro.example.workers.dev/v1/activate");
        assert_eq!(request.content_type, Some("text/plain;charset=UTF-8"));
        let body: serde_json::Value = serde_json::from_str(request.body.as_deref().unwrap()).unwrap();
        let code = Code::parse(CODE).unwrap();
        assert_eq!(body["hash"], code.hash().to_hex());
        assert_eq!(body["proof"], code.proof().to_hex());
        assert_eq!(
            (&body["platform"], &body["os"], &body["model"]),
            (
                &serde_json::json!("web"),
                &serde_json::json!("Windows 11"),
                &serde_json::json!("Chrome 131")
            )
        );
        assert!(!request.body.as_deref().unwrap().contains("7K3QF"));
        let device = body["device"].as_str().unwrap().to_owned();
        assert_eq!(
            pro.entered(got.as_ref().map_err(|p| *p), T0),
            Ok(Some("7K3QF9XH2MR4TWZ0CBND".into()))
        );
        let status = pro.snapshot(T0).code.unwrap();
        assert!(status.signed_in && status.state == CodeState::On);
        assert!(pro.kept().contains(&device));
        // The next visit asks the server, with the same id; signed out by the owner, Pro is off
        // and the page stops asking.
        let mut pro = Pro::new(false, keys(), Some(server()), Some(&pro.kept()));
        assert_eq!(pro.at_launch(T0 + DAY_MS), Plan::Check);
        let (request, got) = server_answer(&mut pro, Verdict::SignedOut, true);
        assert!(request.url.ends_with("/v1/check") && request.body.as_deref().unwrap().contains(&device));
        assert_eq!(
            pro.apply(got.as_ref().map_err(|p| *p), T0 + DAY_MS),
            Plan::Nothing
        );
        assert_eq!(
            pro.snapshot(T0 + DAY_MS).code.unwrap().state,
            CodeState::SignedOut
        );
        assert_eq!(pro.at_launch(T0 + 2 * DAY_MS), Plan::Nothing);
        assert_eq!(pro.leave_request(), None, "already signed out");
        // Signed in again; Remove Code tells the server, under the same id.
        pro.enter(CODE).unwrap();
        let (_, got) = server_answer(&mut pro, Verdict::Active, true);
        pro.entered(got.as_ref().map_err(|p| *p), T0 + 2 * DAY_MS)
            .unwrap();
        let leave = pro.leave_request().unwrap();
        assert!(leave.url.ends_with("/v1/leave") && leave.body.as_deref().unwrap().contains(&device));
        pro.remove();
        assert_eq!(pro.snapshot(T0).code, None);
        assert!(pro.kept().contains(&device), "the browser keeps its id");
    }

    #[test]
    fn with_a_server_a_full_code_says_how_many_devices_and_answers_must_match_the_request() {
        let mut pro = Pro::new(false, keys(), Some(server()), None);
        pro.enter(CODE).unwrap();
        let (_, got) = server_answer(&mut pro, Verdict::Limit, true);
        assert_eq!(
            pro.entered(got.as_ref().map_err(|p| *p), T0),
            Err(EntryError::Limit)
        );
        let snapshot = pro.snapshot(T0);
        assert_eq!(
            (snapshot.code_error, snapshot.devices_in_use),
            (Some(EntryError::Limit), Some(3))
        );
        // Another request's answer, or another key's, is refused as unverified.
        pro.enter(CODE).unwrap();
        pro.request().unwrap();
        let stale = AnswerOut {
            nonce: "00".repeat(16),
            hash: Code::parse(CODE).unwrap().hash().to_hex(),
            device: pro.kept.device_id.clone().unwrap(),
            at_ms: T0,
            verdict: Verdict::Active,
            devices: 1,
            limit: None,
            expires_ms: None,
            check_at_launch: true,
            list_ms: T0,
        };
        let file = jf_licence::server::sign_answer(&stale, &SERVER_SECRET, 1);
        assert_eq!(pro.read_fetched(200, Some(&file)).unwrap_err(), Problem::Invalid);
        // The list may name another server by now; it doesn't, so the refusal stands.
        assert_eq!(pro.entered(Err(Problem::Invalid), T0), Ok(None));
        let same = list(T0, true, &[CODE]);
        let fetched = answer(&mut pro, 200, Some(&same));
        assert_eq!(
            pro.entered(fetched.as_ref().map_err(|p| *p), T0),
            Err(EntryError::Invalid)
        );
        // The server down, or unreachable.
        pro.enter(CODE).unwrap();
        pro.request().unwrap();
        assert_eq!(
            pro.read_fetched(503, Some("{}")).unwrap_err(),
            Problem::Unavailable
        );
        pro.enter(CODE).unwrap();
        pro.request().unwrap();
        assert_eq!(pro.read_fetched(0, None).unwrap_err(), Problem::Offline);
    }

    #[test]
    fn with_a_server_the_switch_is_read_from_the_list_and_turning_on_asks_the_server() {
        let mut pro = Pro::new(false, keys(), Some(server()), None);
        pro.enter(CODE).unwrap();
        let (_, got) = server_answer(&mut pro, Verdict::Active, false);
        pro.entered(got.as_ref().map_err(|p| *p), T0).unwrap();
        // Off: the visit reads the list (a GET) for the switch only.
        assert_eq!(pro.at_launch(T0 + DAY_MS), Plan::ReadSwitch);
        let on = list(T0 + 5, true, &[CODE]);
        let fetched = answer(&mut pro, 200, Some(&on));
        // On again: a server check follows at once.
        assert_eq!(
            pro.apply(fetched.as_ref().map_err(|p| *p), T0 + DAY_MS),
            Plan::Check
        );
        let (request, got) = server_answer(&mut pro, Verdict::Active, true);
        assert!(request.url.ends_with("/v1/check"));
        assert_eq!(
            pro.apply(got.as_ref().map_err(|p| *p), T0 + DAY_MS),
            Plan::Nothing
        );
        assert_eq!(pro.snapshot(T0 + DAY_MS).code.unwrap().checked_ms, T0 + DAY_MS);
        // A code kept without a sign-in (from a build without a server) works on, and the offer to
        // sign this browser in comes with the next check, which reads the list (ADR-0054).
        let mut plain = Pro::new(false, keys(), None, None);
        plain.enter(CODE).unwrap();
        let body = list(T0, true, &[CODE]);
        let fetched = answer(&mut plain, 200, Some(&body));
        plain.entered(fetched.as_ref().map_err(|p| *p), T0).unwrap();
        let mut pro = Pro::new(false, keys(), Some(server()), Some(&plain.kept()));
        assert!(pro.active(T0));
        assert_eq!(pro.at_launch(T0 + DAY_MS), Plan::Check);
        let fetched = answer(&mut pro, 200, Some(&body));
        pro.apply(fetched.as_ref().map_err(|p| *p), T0 + DAY_MS);
        let snapshot = pro.snapshot(T0 + DAY_MS);
        assert!(snapshot.active && snapshot.sign_in.unwrap().prompt);
    }

    /// The list of `codes`, naming the server at `url` (ADR-0054).
    fn named(updated_ms: i64, url: &str, codes: &[&str]) -> String {
        let entries: Vec<list::EntryV2> = codes
            .iter()
            .map(|c| list::EntryV2 {
                hash: Code::parse(c).unwrap().hash().to_hex(),
                added: "2026-12-07".into(),
                ..list::EntryV2::default()
            })
            .collect();
        let server = list::ServerEntry {
            url: url.into(),
            keys: jf_licence::public_key_text(&server().keys[0]),
        };
        list::sign_v2(
            &list::payload_v2_with(1, updated_ms, true, Some(&server), &entries),
            &SECRET,
            3,
        )
    }

    #[test]
    fn a_visit_learns_the_server_from_the_list_and_signs_in_only_when_asked() {
        let mut pro = Pro::new(false, keys(), None, None);
        pro.enter(CODE).unwrap();
        let body = list(T0, true, &[CODE]);
        let fetched = answer(&mut pro, 200, Some(&body));
        pro.entered(fetched.as_ref().map_err(|p| *p), T0).unwrap();
        assert_eq!(pro.snapshot(T0).sign_in, None);
        let day = T0 + DAY_MS;
        let mut pro = Pro::new(false, keys(), None, Some(&pro.kept()));
        assert_eq!(pro.at_launch(day), Plan::Check);
        let body = named(T0 + 1, "https://pro.example.workers.dev", &[CODE]);
        let fetched = answer(&mut pro, 200, Some(&body));
        assert_eq!(pro.apply(fetched.as_ref().map_err(|p| *p), day), Plan::Nothing);
        let snapshot = pro.snapshot(day);
        assert!(snapshot.active && snapshot.signs_in);
        let offer = snapshot.sign_in.unwrap();
        assert_eq!(
            (offer.until_ms, offer.needed, offer.prompt),
            (day + GRACE_MS, false, true)
        );
        pro.put_off_sign_in();
        assert!(!pro.snapshot(day).sign_in.unwrap().prompt);
        // The page has lost the code: Enter Code again.
        assert!(!pro.sign_in(None));
        assert!(pro.snapshot(day).sign_in.unwrap().code_needed);
        assert!(!pro.sign_in(Some("A1B2C-D3E4F-G5H6J-K7M8N")), "another code");
        // With it: a POST, and the answer signs this browser in.
        assert!(pro.sign_in(Some("7K3QF9XH2MR4TWZ0CBND")));
        let snapshot = pro.snapshot(day);
        assert!(snapshot.sign_in.unwrap().signing_in && !snapshot.entering);
        let (request, got) = server_answer(&mut pro, Verdict::Limit, true);
        assert_eq!(request.url, "https://pro.example.workers.dev/v1/activate");
        assert_eq!(
            pro.entered(got.as_ref().map_err(|p| *p), day),
            Err(EntryError::Limit)
        );
        let snapshot = pro.snapshot(day);
        assert_eq!(snapshot.code_error, None, "Enter Code refused nothing");
        let offer = snapshot.sign_in.unwrap();
        assert_eq!(
            (offer.error, offer.devices_in_use),
            (Some(EntryError::Limit), Some(3))
        );
        assert!(pro.sign_in(Some(CODE)));
        let (_, got) = server_answer(&mut pro, Verdict::Active, true);
        assert!(pro.entered(got.as_ref().map_err(|p| *p), day).unwrap().is_some());
        let snapshot = pro.snapshot(day);
        assert!(snapshot.active && snapshot.sign_in.is_none() && snapshot.code.unwrap().signed_in);
        // The server doesn't answer the next visit: the page looks at the list, which names another
        // address, and asks there.
        let mut pro = Pro::new(false, keys(), None, Some(&pro.kept()));
        assert_eq!(pro.at_launch(day + DAY_MS), Plan::Check);
        assert_eq!(pro.request().unwrap().method, "POST");
        assert_eq!(pro.apply(Err(Problem::Offline), day + DAY_MS), Plan::FindServer);
        let body = named(T0 + 2, "https://pro.example.com", &[CODE]);
        let fetched = answer(&mut pro, 200, Some(&body));
        assert_eq!(
            pro.apply(fetched.as_ref().map_err(|p| *p), day + DAY_MS),
            Plan::Check
        );
        let (request, got) = server_answer(&mut pro, Verdict::Active, true);
        assert_eq!(request.url, "https://pro.example.com/v1/check");
        pro.apply(got.as_ref().map_err(|p| *p), day + DAY_MS);
        let code = pro.snapshot(day + DAY_MS).code.unwrap();
        assert!(code.signed_in && code.checked_ms == day + DAY_MS);
        assert_eq!(pro.server_url().as_deref(), Some("https://pro.example.com"));
    }

    #[test]
    fn preview_offers_no_sign_in() {
        let mut pro = Pro::new(false, keys(), None, None);
        pro.enter(CODE).unwrap();
        let body = named(T0, "https://pro.example.com", &[CODE]);
        let fetched = answer(&mut pro, 200, Some(&body));
        pro.entered(fetched.as_ref().map_err(|p| *p), T0).unwrap();
        assert!(pro.snapshot(T0).sign_in.unwrap().needed && !pro.active(T0));
        let pro = Pro::new(true, keys(), None, Some(&pro.kept()));
        assert!(pro.snapshot(T0).sign_in.is_none() && pro.active(T0));
    }
}
