//! Jellyfesh Pro in Jellyfesh Web (ADR-0021, ADR-0032, ADR-0043), as the core's `pro.rs`: from a
//! Pro Preview build (`JF_PRO_PREVIEW=1` when jf-web was built) or a code the person entered,
//! accepted only when the owner's signed list lists it and checked again at every visit while the
//! list's switch is on. The rules are `jf_licence::check`, the core's own. Jellyfesh Web is sold in
//! no store, so codes always work here and there are no store entitlements; Pro Preview comes
//! first, as in the core.
//!
//! The page does the fetching: [`Pro::request`] says what to fetch for the step that waits (a
//! simple GET of the list, or in builds with a Pro server a POST to it carrying the code's hash
//! and proof, this browser's random id, a nonce and the device the page describes), and the page
//! hands the answer back with the time ([`Pro::apply`], [`Pro::entered`]), which is read against
//! what was asked.

use jf_licence::PublicKey;
use jf_licence::check::{self, CodeStatus, EntryError, Fetched, Kept, Plan, Problem};
use jf_licence::codes::{Code, CodeHash, CodeProof};
use jf_licence::list;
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
}

/// The Pro server this build signs in with.
#[derive(Debug, Clone)]
pub struct Server {
    pub url: String,
    pub keys: Vec<PublicKey>,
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

/// What was asked and waits for its answer.
#[derive(Debug, Clone)]
enum Pending {
    List,
    Server {
        nonce: String,
        hash: String,
        device: String,
    },
}

/// Pro as the page holds it.
#[derive(Debug)]
pub struct Pro {
    preview: bool,
    keys: Vec<PublicKey>,
    server: Option<Server>,
    /// This browser as the page described it (ADR-0043 §2).
    device: pro_server::Device,
    kept: Kept,
    /// A check of the kept code is waiting for an answer.
    checking: Option<Plan>,
    /// Enter Code is waiting for an answer.
    entering: Option<Code>,
    /// What the page was asked to fetch.
    pending: Option<Pending>,
    code_error: Option<EntryError>,
    devices_in_use: Option<u32>,
}

/// What the page's `fetch` of the list gave: the HTTP status (0 when it could not be reached) and
/// the text.
pub fn read(keys: &[PublicKey], status: u16, body: Option<&str>) -> Result<list::List, Problem> {
    match (status, body) {
        (0, _) | (200..=299, None) => Err(Problem::Offline),
        (200..=299, Some(body)) => list::verify(body.as_bytes(), keys).map_err(Problem::from),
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
    /// Pro for this build, these keys and this server, with what an earlier visit kept (`kept`,
    /// the JSON [`Pro::kept`] gave; anything unreadable counts as nothing kept).
    pub fn new(preview: bool, keys: Vec<PublicKey>, server: Option<Server>, kept: Option<&str>) -> Pro {
        let server = server.filter(|server| !server.keys.is_empty());
        let mut kept: Kept = kept
            .and_then(|text| serde_json::from_str(text).ok())
            .unwrap_or_default();
        // With a server, a code counts only while this browser is signed in with it (as the core).
        if server.is_some()
            && let Some(code) = kept.code.as_mut()
            && code.proof.is_none()
        {
            code.signed_out = true;
        }
        Pro {
            preview,
            keys,
            server,
            device: pro_server::Device {
                platform: "web".into(),
                app: env!("CARGO_PKG_VERSION").into(),
                ..pro_server::Device::default()
            },
            kept,
            checking: None,
            entering: None,
            pending: None,
            code_error: None,
            devices_in_use: None,
        }
    }

    /// Pro for this release: its preview setting, its keys and its server.
    pub fn for_release(kept: Option<&str>) -> Pro {
        let server = pro_server::release_url().map(|url| Server {
            url,
            keys: pro_server::release_keys(),
        });
        Pro::new(preview_build(), jf_licence::release_keys(), server, kept)
    }

    /// Where this build reads the list (ADR-0032 §2).
    pub fn list_url() -> String {
        list::release_url()
    }

    /// This build's Pro server, if it signs in with one.
    pub fn server_url(&self) -> Option<&str> {
        self.server.as_ref().map(|server| server.url.as_str())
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
        ProSnapshot {
            active: self.active(now_ms),
            source: self.source(now_ms),
            preview: self.preview,
            codes: true,
            code: self.status(now_ms),
            entering: self.entering.is_some(),
            code_error: self.code_error,
            devices_in_use: self
                .devices_in_use
                .filter(|_| self.code_error == Some(EntryError::Limit)),
            signs_in: self.server.is_some(),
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
        // With a server, a check needs something to ask with.
        if plan == Plan::Check && self.server.is_some() && self.server_ask(Kind::Check).is_none() {
            return Plan::Nothing;
        }
        self.checking = Some(plan);
        plan
    }

    /// The hash, proof and id to ask the server with about the kept code.
    fn server_ask(&self, kind: Kind) -> Option<(Kind, CodeHash, CodeProof, String)> {
        self.server.as_ref()?;
        let code = self.kept.code.as_ref()?;
        Some((
            kind,
            CodeHash::from_hex(&code.hash)?,
            CodeProof::from_hex(code.proof.as_deref()?)?,
            self.kept.device_id.clone()?,
        ))
    }

    /// A POST to the server, remembering what it must answer.
    fn post(&mut self, kind: Kind, hash: CodeHash, proof: CodeProof, device: String) -> Option<Request> {
        let server = self.server.as_ref()?;
        let nonce = pro_server::new_nonce();
        let body = pro_server::request_body(&hash, &proof, &device, &nonce, &self.device);
        let request = Request {
            method: "POST",
            url: pro_server::endpoint(&server.url, kind),
            body: Some(body),
            content_type: Some("text/plain;charset=UTF-8"),
        };
        if kind != Kind::Leave {
            self.pending = Some(Pending::Server {
                nonce,
                hash: hash.to_hex(),
                device,
            });
        }
        Some(request)
    }

    /// What to fetch for the step that waits: Enter Code, or a check (or a read of the switch);
    /// `None` when nothing waits.
    pub fn request(&mut self) -> Option<Request> {
        let list = Request {
            method: "GET",
            url: Pro::list_url(),
            body: None,
            content_type: None,
        };
        if let Some(code) = self.entering.clone() {
            if self.server.is_some() {
                let device = check::device_id(&mut self.kept);
                return self.post(Kind::Activate, code.hash(), code.proof(), device);
            }
            self.pending = Some(Pending::List);
            return Some(list);
        }
        match self.checking? {
            Plan::Check if self.server.is_some() => {
                let (kind, hash, proof, device) = self.server_ask(Kind::Check)?;
                self.post(kind, hash, proof, device)
            }
            Plan::Nothing => None,
            _ => {
                self.pending = Some(Pending::List);
                Some(list)
            }
        }
    }

    /// The page's answer to what [`Pro::request`] asked: the HTTP status (0 when it could not be
    /// reached) and the text, read as the list or the server's answer.
    pub fn read_fetched(&mut self, status: u16, body: Option<&str>) -> Result<Got, Problem> {
        match self.pending.take() {
            Some(Pending::List) => read(&self.keys, status, body).map(Got::List),
            Some(Pending::Server { nonce, hash, device }) => {
                let keys = self.server.as_ref().map(|s| s.keys.clone()).unwrap_or_default();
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

    /// Remove Code's message to the server, sent before [`Pro::remove`] (its answer only goes to
    /// the log): this browser leaves the code, so its place in the device limit is free.
    pub fn leave_request(&mut self) -> Option<Request> {
        if self.kept.code.as_ref().is_none_or(|code| code.signed_out) {
            return None;
        }
        let (kind, hash, proof, device) = self.server_ask(Kind::Leave)?;
        self.post(kind, hash, proof, device)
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
    /// that found it on asks the server for a check at once (without a server, the same list
    /// answers it here).
    pub fn apply(&mut self, result: Result<&Got, Problem>, now_ms: i64) -> Plan {
        let Some(plan) = self.checking.take() else {
            return Plan::Nothing;
        };
        let fetched = match result {
            Ok(Got::List(list)) => Fetched::List(list),
            Ok(Got::Server(answer)) => Fetched::Server(answer),
            Err(problem) => Fetched::Failed(problem),
        };
        let follow = check::apply(&mut self.kept, plan, fetched, now_ms);
        if follow != Plan::Check {
            return Plan::Nothing;
        }
        match result {
            Ok(Got::List(list)) if self.server.is_none() => {
                check::apply(&mut self.kept, Plan::Check, Fetched::List(list), now_ms);
                Plan::Nothing
            }
            _ => self.start(Plan::Check),
        }
    }

    /// Enter Code: checks the text. A code waits for the list ([`Pro::entered`]); anything else is
    /// refused at once.
    pub fn enter(&mut self, text: &str) -> Result<(), EntryError> {
        match Code::parse(text) {
            Some(code) => {
                self.entering = Some(code);
                self.code_error = None;
                self.devices_in_use = None;
                Ok(())
            }
            None => {
                self.entering = None;
                self.code_error = Some(EntryError::Malformed);
                Err(EntryError::Malformed)
            }
        }
    }

    /// The answer for Enter Code: the code to keep with the other secrets (its 20 characters), or
    /// why it was refused.
    pub fn entered(&mut self, result: Result<&Got, Problem>, now_ms: i64) -> Result<String, EntryError> {
        let Some(code) = self.entering.take() else {
            return Err(EntryError::Malformed);
        };
        let fetched = match result {
            Ok(Got::List(list)) => Fetched::List(list),
            Ok(Got::Server(answer)) => Fetched::Server(answer),
            Err(problem) => Fetched::Failed(problem),
        };
        match check::enter(&mut self.kept, &code, fetched, now_ms) {
            Ok(()) => {
                self.code_error = None;
                self.devices_in_use = None;
                Ok(code.as_str().to_owned())
            }
            Err(error) => {
                self.code_error = Some(error);
                self.devices_in_use = match result {
                    Ok(Got::Server(answer)) if error == EntryError::Limit => Some(answer.devices),
                    _ => None,
                };
                Err(error)
            }
        }
    }

    /// Remove Code. The browser keeps its device id.
    pub fn remove(&mut self) {
        check::remove(&mut self.kept);
        self.checking = None;
        self.entering = None;
        self.pending = None;
        self.code_error = None;
        self.devices_in_use = None;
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
        assert_eq!(kept.as_deref(), Ok("7K3QF9XH2MR4TWZ0CBND"));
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
        let read = |status, body: Option<&str>| super::read(pro.keys(), status, body);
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
        assert_eq!(pro.server_url(), Some("https://pro.example.workers.dev"));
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
            pro.entered(got.as_ref().map_err(|p| *p), T0).as_deref(),
            Ok("7K3QF9XH2MR4TWZ0CBND")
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
        assert_eq!(pro.entered(Err(Problem::Invalid), T0), Err(EntryError::Invalid));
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
        // A code kept without a proof (from a build without a server) is entered again.
        let mut plain = Pro::new(false, keys(), None, None);
        plain.enter(CODE).unwrap();
        let body = list(T0, true, &[CODE]);
        let fetched = answer(&mut plain, 200, Some(&body));
        plain.entered(fetched.as_ref().map_err(|p| *p), T0).unwrap();
        let mut pro = Pro::new(false, keys(), Some(server()), Some(&plain.kept()));
        assert_eq!(pro.snapshot(T0).code.unwrap().state, CodeState::SignedOut);
        assert_eq!(pro.at_launch(T0 + DAY_MS), Plan::Nothing);
    }
}
