//! Jellyfesh Web's Pro codes follow the core's rules (ADR-0032 §3, ADR-0043, ADR-0054): the same
//! scenario, step by step, through `jf_web::pro` (fed what the page's `fetch` would give) and through
//! `jf-core` (reading a local list, or asking a local Pro server, with a test clock), and the two
//! say the same at every step. The list and the server's answers are signed with key pairs made for
//! the test; codes are invented. Runs on the host only.

#![cfg(not(target_arch = "wasm32"))]

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use jf_core::{
    CodeError, CodeProblem, CodeState, Command, Config, Core, Distribution, Event, MemorySecretStore,
    OutputKind, ProClock, ProConfig, ProSource, SecretStore,
};
use jf_licence::check::{self, DAY_MS, EntryError, Problem};
use jf_licence::codes::Code;
use jf_licence::list::{self, Entry, EntryV2, ServerEntry};
use jf_licence::server::{AnswerOut, Verdict};
use jf_web::pro::{self, Pro};

const T0: i64 = 1_796_688_000_000;
const CODE: &str = "7K3QF-9XH2M-R4TWZ-0CBND";

/// The owner's list as GitHub would serve it: a status and a body; status 0 refuses the connection.
#[derive(Clone)]
struct Served(Arc<Mutex<(u16, String)>>);

impl Served {
    fn set(&self, status: u16, body: String) {
        *self.0.lock().unwrap() = (status, body);
    }

    fn get(&self) -> (u16, String) {
        self.0.lock().unwrap().clone()
    }
}

/// A one-answer-per-connection HTTP server on 127.0.0.1 serving `served`.
fn serve(served: Served) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!(
        "http://{}/pro-codes/pro-codes.json",
        listener.local_addr().unwrap()
    );
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            while reader.read_line(&mut line).is_ok_and(|n| n > 2) {
                line.clear();
            }
            let (status, body) = served.get();
            let reason = if status == 200 { "OK" } else { "Error" };
            let _ = write!(
                stream,
                "HTTP/1.1 {status} {reason}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    url
}

/// The owner's key pair, made for the test.
struct Owner {
    secret: [u8; 32],
    public: jf_licence::PublicKey,
    updated_ms: i64,
}

impl Owner {
    fn new() -> Owner {
        let (secret, public) = jf_licence::generate_keypair_with_id(6);
        Owner {
            secret,
            public,
            updated_ms: T0,
        }
    }

    /// A newer list of `codes` with the switch as given.
    fn publish(&mut self, codes: &[&str], check_at_launch: bool) -> String {
        self.updated_ms += 60_000;
        let entries: Vec<Entry> = codes
            .iter()
            .map(|c| Entry {
                hash: Code::parse(c).unwrap().hash().to_hex(),
                added: "2026-12-07".into(),
                note: None,
            })
            .collect();
        list::sign(
            &list::payload(1, self.updated_ms, check_at_launch, &entries),
            &self.secret,
            6,
        )
    }
}

impl Owner {
    /// A newer list of `CODE` naming `server`, or none.
    fn publish_naming(&mut self, server: Option<&ProServer>) -> String {
        self.updated_ms += 60_000;
        let code = Code::parse(CODE).unwrap();
        let entry = EntryV2 {
            hash: code.hash().to_hex(),
            lock: Some(code.proof().lock().to_hex()),
            added: "2026-12-07".into(),
            expires_ms: None,
            devices: Some(2),
            removed: None,
            note: None,
            code: None,
        };
        let server = server.map(|server| ServerEntry {
            url: server.url.clone(),
            keys: jf_licence::public_key_text(&server.key),
        });
        list::sign_v2(
            &list::payload_v2_with(1, self.updated_ms, true, server.as_ref(), &[entry]),
            &self.secret,
            6,
        )
    }
}

/// What both sides show, in one shape.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Shown {
    active: bool,
    suffix: Option<String>,
    state: Option<&'static str>,
    checked_ms: Option<i64>,
    until_ms: Option<i64>,
    problem: Option<&'static str>,
    check_at_launch: Option<bool>,
    code_error: Option<&'static str>,
    expires_ms: Option<i64>,
    signed_in: Option<bool>,
    devices_in_use: Option<u32>,
    /// Entering a code signs this device in.
    signs_in: bool,
    /// The offer to sign this device in.
    sign_in: Option<SignIn>,
}

/// The offer to sign this device in (`ProSignIn`), but for whether it is running.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct SignIn {
    until_ms: i64,
    needed: bool,
    prompt: bool,
    error: Option<&'static str>,
    devices_in_use: Option<u32>,
    code_needed: bool,
}

fn core_error(error: CodeError) -> &'static str {
    match error {
        CodeError::Malformed => "malformed",
        CodeError::NotListed => "not-listed",
        CodeError::Offline => "offline",
        CodeError::Unavailable => "unavailable",
        CodeError::Invalid => "invalid",
        CodeError::Limit => "limit",
        CodeError::Expired => "expired",
        CodeError::Taken => "taken",
    }
}

fn web_error(error: EntryError) -> &'static str {
    match error {
        EntryError::Malformed => "malformed",
        EntryError::NotListed => "not-listed",
        EntryError::Offline => "offline",
        EntryError::Unavailable => "unavailable",
        EntryError::Invalid => "invalid",
        EntryError::Limit => "limit",
        EntryError::Expired => "expired",
        EntryError::Taken => "taken",
    }
}

fn core_shown(core: &Core) -> Shown {
    let pro = core.snapshot().pro;
    let code = pro.code.clone();
    Shown {
        active: pro.active,
        suffix: match &pro.source {
            ProSource::Code { suffix } => Some(suffix.clone()),
            _ => None,
        },
        state: code.as_ref().map(|c| match c.state {
            CodeState::On => "on",
            CodeState::Checking => "checking",
            CodeState::Unchecked => "unchecked",
            CodeState::Paused => "paused",
            CodeState::Removed => "removed",
            CodeState::Expired => "expired",
            CodeState::SignedOut => "signed-out",
        }),
        checked_ms: code.as_ref().map(|c| c.checked_at_ms),
        until_ms: code.as_ref().and_then(|c| c.until_ms),
        problem: code.as_ref().and_then(|c| c.problem).map(|p| match p {
            CodeProblem::Offline => "offline",
            CodeProblem::Unavailable => "unavailable",
            CodeProblem::Invalid => "invalid",
        }),
        check_at_launch: code.as_ref().map(|c| c.check_at_launch),
        code_error: pro.code_error.map(core_error),
        expires_ms: code.as_ref().and_then(|c| c.expires_ms),
        signed_in: code.as_ref().map(|c| c.signed_in),
        devices_in_use: pro.devices_in_use,
        signs_in: pro.signs_in,
        sign_in: pro.sign_in.as_ref().map(|offer| SignIn {
            until_ms: offer.until_ms,
            needed: offer.needed,
            prompt: offer.prompt,
            error: offer.error.map(core_error),
            devices_in_use: offer.devices_in_use,
            code_needed: offer.code_needed,
        }),
    }
}

fn web_shown(pro: &Pro, now_ms: i64) -> Shown {
    let snapshot = pro.snapshot(now_ms);
    let code = snapshot.code.clone();
    Shown {
        active: snapshot.active,
        suffix: match &snapshot.source {
            pro::ProSource::Code { suffix } => Some(suffix.clone()),
            _ => None,
        },
        state: code.as_ref().map(|c| match c.state {
            check::CodeState::On => "on",
            check::CodeState::Checking => "checking",
            check::CodeState::Unchecked => "unchecked",
            check::CodeState::Paused => "paused",
            check::CodeState::Removed => "removed",
            check::CodeState::Expired => "expired",
            check::CodeState::SignedOut => "signed-out",
        }),
        checked_ms: code.as_ref().map(|c| c.checked_ms),
        until_ms: code.as_ref().and_then(|c| c.until_ms),
        problem: code.as_ref().and_then(|c| c.problem).map(|p| match p {
            Problem::Offline => "offline",
            Problem::Unavailable => "unavailable",
            Problem::Invalid => "invalid",
        }),
        check_at_launch: code.as_ref().map(|c| c.check_at_launch),
        code_error: snapshot.code_error.map(web_error),
        expires_ms: code.as_ref().and_then(|c| c.expires_ms),
        signed_in: code.as_ref().map(|c| c.signed_in),
        devices_in_use: snapshot.devices_in_use,
        signs_in: snapshot.signs_in,
        sign_in: snapshot.sign_in.as_ref().map(|offer| SignIn {
            until_ms: offer.until_ms,
            needed: offer.needed,
            prompt: offer.prompt,
            error: offer.error.map(web_error),
            devices_in_use: offer.devices_in_use,
            code_needed: offer.code_needed,
        }),
    }
}

/// The core side: a direct download in `dir` reading `url` with its clock at `now_ms`.
fn start_core(dir: &std::path::Path, url: &str, public: jf_licence::PublicKey, now_ms: i64) -> Core {
    start_core_keeping(dir, url, public, now_ms, None)
}

/// The same, with the keystore the code is kept in, if there is one (the core has none with its
/// sources off).
fn start_core_keeping(
    dir: &std::path::Path,
    url: &str,
    public: jf_licence::PublicKey,
    now_ms: i64,
    secrets: Option<Arc<MemorySecretStore>>,
) -> Core {
    let mut c = Config::new(dir.join("data"), dir.join("cache"));
    c.sources.enabled = secrets.is_some();
    c.sources.secrets = secrets.map(|secrets| secrets as Arc<dyn SecretStore>);
    c.output = OutputKind::Null { realtime: false };
    c.persist_session = true;
    c.restore_session = true;
    c.watch_folders = false;
    c.distribution = Distribution::Direct;
    c.update_url = "http://127.0.0.1:9/releases".into();
    c.pro = ProConfig {
        preview: false,
        keys: vec![public],
        codes_url: url.to_owned(),
        server_url: None,
        server_keys: Vec::new(),
        clock: ProClock::manual(now_ms),
    };
    Core::start(c).unwrap()
}

/// What the page's `fetch` gives for `served`, read as jf-web reads what it asked for.
fn fetched(web: &mut Pro, served: &Served) -> Result<pro::Got, Problem> {
    let request = web.request().expect("the page has something to fetch");
    assert_eq!(request.method, "GET");
    let (status, body) = served.get();
    web.read_fetched(status, Some(&body))
}

/// Waits until the core's Pro slice passes `done`.
fn until(core: &Core, done: impl Fn(&Shown) -> bool) -> Shown {
    let end = Instant::now() + Duration::from_secs(30);
    loop {
        let shown = core_shown(core);
        if done(&shown) && !core.snapshot().pro.entering {
            return shown;
        }
        assert!(Instant::now() < end, "the core never got there: {shown:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn the_web_follows_the_cores_rules_step_by_step() {
    let dir = tempfile::tempdir().unwrap();
    let mut owner = Owner::new();
    let served = Served(Arc::new(Mutex::new((404, "404: Not Found".into()))));
    let url = serve(served.clone());
    let dead = "http://127.0.0.1:9/pro-codes/pro-codes.json";
    let public = owner.public;

    // Enter Code with no list yet, then with a list that lists another code, then the right one.
    let core = start_core(dir.path(), &url, public, T0);
    let mut web = Pro::new(false, vec![public], None, None);
    let events = core.subscribe();
    let wait_failed = |id| {
        let end = Instant::now() + Duration::from_secs(30);
        while let Some(left) = end.checked_duration_since(Instant::now()) {
            if let Ok(Event::CommandFailed { id: failed, .. }) = events.recv_timeout(left)
                && failed == id
            {
                return;
            }
        }
        panic!("the command did not fail");
    };
    for (body, error) in [
        (None, "unavailable"),
        (
            Some(owner.publish(&["A1B2C-D3E4F-G5H6J-K7M8N"], true)),
            "not-listed",
        ),
    ] {
        if let Some(body) = body {
            served.set(200, body);
        }
        wait_failed(core.send(Command::EnterCode { code: CODE.into() }));
        web.enter(CODE).unwrap();
        let answer = fetched(&mut web, &served);
        let _ = web.entered(answer.as_ref().map_err(|p| *p), T0);
        let shown = until(&core, |s| s.code_error.is_some());
        assert_eq!(shown.code_error, Some(error));
        assert_eq!(web_shown(&web, T0), shown, "a refused code");
    }
    assert_eq!(web.enter("JFP1-NOPE"), Err(EntryError::Malformed));
    wait_failed(core.send(Command::EnterCode {
        code: "JFP1-NOPE".into(),
    }));
    assert_eq!(
        web_shown(&web, T0),
        until(&core, |s| s.code_error == Some("malformed"))
    );

    served.set(200, owner.publish(&[CODE], true));
    core.send(Command::EnterCode {
        code: "7k3qf 9xh2m r4twz ocbnd".into(),
    });
    web.enter("7k3qf 9xh2m r4twz ocbnd").unwrap();
    let answer = fetched(&mut web, &served);
    web.entered(answer.as_ref().map_err(|p| *p), T0).unwrap();
    let shown = until(&core, |s| s.active);
    assert_eq!(web_shown(&web, T0), shown, "the code is on");
    assert_eq!(shown.suffix.as_deref(), Some("0CBND"));
    core.shutdown();

    // Each later launch: (when, the list's answer, the core's address).
    struct Launch {
        at: i64,
        list: Option<(u16, String)>,
        reachable: bool,
        expect: &'static str,
    }
    let launches = [
        Launch {
            at: T0 + DAY_MS,
            list: None,
            reachable: true,
            expect: "on",
        },
        Launch {
            at: T0 + 2 * DAY_MS,
            list: Some((200, owner.publish(&[], true))),
            reachable: true,
            expect: "removed",
        },
        Launch {
            at: T0 + 3 * DAY_MS,
            list: Some((200, owner.publish(&[CODE], true))),
            reachable: true,
            expect: "on",
        },
        Launch {
            at: T0 + 5 * DAY_MS,
            list: None,
            reachable: false,
            expect: "unchecked",
        },
        Launch {
            at: T0 + 20 * DAY_MS,
            list: Some((503, "busy".into())),
            reachable: true,
            expect: "paused",
        },
        Launch {
            at: T0 + 21 * DAY_MS,
            list: Some((
                200,
                list::sign(&list::payload(9, T0 + 99_999_999, true, &[]), &[5; 32], 6),
            )),
            reachable: true,
            expect: "paused",
        },
        Launch {
            at: T0 + 22 * DAY_MS,
            list: Some((200, owner.publish(&[], false))),
            reachable: true,
            expect: "on",
        },
        Launch {
            at: T0 + 22 * DAY_MS + 3_600_000,
            list: None,
            reachable: false,
            expect: "on",
        },
        Launch {
            at: T0 + 24 * DAY_MS,
            list: Some((200, owner.publish(&[], true))),
            reachable: true,
            expect: "removed",
        },
    ];
    let mut kept = web.kept();
    for launch in launches {
        if let Some((status, body)) = &launch.list {
            served.set(*status, body.clone());
        }
        let core = start_core(
            dir.path(),
            if launch.reachable { &url } else { dead },
            public,
            launch.at,
        );
        let mut web = Pro::new(false, vec![public], None, Some(&kept));
        let plan = web.at_launch(launch.at);
        if plan != check::Plan::Nothing {
            let answer = if launch.reachable {
                fetched(&mut web, &served)
            } else {
                web.request().unwrap();
                Err(Problem::Offline)
            };
            web.apply(answer.as_ref().map_err(|p| *p), launch.at);
        }
        let want = web_shown(&web, launch.at);
        assert_eq!(want.state, Some(launch.expect), "the web at {}", launch.at);
        let shown = until(&core, |s| *s == want);
        assert_eq!(shown, want, "at {}", launch.at);
        // Both keep the same: the core in its data folder once its read has answered, the web for
        // the page's storage.
        kept = web.kept();
        let theirs: check::Kept = serde_json::from_str(&kept).unwrap();
        let saved = || -> Option<check::Kept> {
            serde_json::from_slice(&std::fs::read(dir.path().join("data/pro-code.json")).ok()?).ok()
        };
        let end = Instant::now() + Duration::from_secs(30);
        while saved().as_ref() != Some(&theirs) && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(saved(), Some(theirs), "what was kept at {}", launch.at);
        core.shutdown();
    }

    // Remove Code, on both.
    let core = start_core(dir.path(), &url, public, T0 + 25 * DAY_MS);
    let mut web = Pro::new(false, vec![public], None, Some(&kept));
    core.send(Command::RemoveCode);
    web.remove();
    let shown = until(&core, |s| s.state.is_none());
    assert_eq!(web_shown(&web, T0 + 25 * DAY_MS), shown);
    core.shutdown();
}

// ---- the Pro server (ADR-0043) ----------------------------------------------------------------

/// What the mock Pro server says to every request until told otherwise, and when the code expires.
#[derive(Clone)]
struct Says(Arc<Mutex<(Verdict, Option<i64>)>>);

impl Says {
    fn set(&self, verdict: Verdict, expires_ms: Option<i64>) {
        *self.0.lock().unwrap() = (verdict, expires_ms);
    }
}

/// A Pro server on 127.0.0.1 that answers every POST with `says`, signed with `secret` as key 2.
fn serve_pro(says: Says, secret: [u8; 32]) -> String {
    serve_pro_unless(says, secret, Arc::default())
}

/// The same, which answers 503 while it is `down`.
fn serve_pro_unless(says: Says, secret: [u8; 32], down: Arc<AtomicBool>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let (mut line, mut length) = (String::new(), 0usize);
            while reader.read_line(&mut line).is_ok_and(|n| n > 2) {
                if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    length = value.trim().parse().unwrap_or(0);
                }
                line.clear();
            }
            let mut body = vec![0u8; length];
            let _ = std::io::Read::read_exact(&mut reader, &mut body);
            if down.load(Ordering::SeqCst) {
                let _ = write!(
                    stream,
                    "HTTP/1.1 503 Error\r\ncontent-length: 4\r\nconnection: close\r\n\r\nbusy"
                );
                continue;
            }
            let request: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
            let text = |key: &str| request[key].as_str().unwrap_or_default().to_owned();
            let (verdict, expires_ms) = *says.0.lock().unwrap();
            let answer = signed_answer(
                &secret,
                &text("nonce"),
                &text("hash"),
                &text("device"),
                verdict,
                expires_ms,
            );
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{answer}",
                answer.len()
            );
        }
    });
    url
}

fn signed_answer(
    secret: &[u8; 32],
    nonce: &str,
    hash: &str,
    device: &str,
    verdict: Verdict,
    expires_ms: Option<i64>,
) -> String {
    jf_licence::server::sign_answer(
        &AnswerOut {
            nonce: nonce.into(),
            hash: hash.into(),
            device: device.into(),
            at_ms: T0,
            verdict,
            devices: 2,
            limit: Some(2),
            expires_ms,
            check_at_launch: true,
            list_ms: T0,
        },
        secret,
        2,
    )
}

/// The page's POST, answered as the mock server answers it.
fn web_ask(web: &mut Pro, secret: &[u8; 32], says: &Says) -> Result<pro::Got, Problem> {
    let request = web.request().expect("the page has something to ask");
    assert_eq!(request.method, "POST");
    let body: serde_json::Value = serde_json::from_str(request.body.as_deref().unwrap()).unwrap();
    let text = |key: &str| body[key].as_str().unwrap().to_owned();
    let (verdict, expires_ms) = *says.0.lock().unwrap();
    let answer = signed_answer(
        secret,
        &text("nonce"),
        &text("hash"),
        &text("device"),
        verdict,
        expires_ms,
    );
    web.read_fetched(200, Some(&answer))
}

/// The core side with a Pro server.
fn start_core_with_server(
    dir: &std::path::Path,
    server: &str,
    public: jf_licence::PublicKey,
    server_key: jf_licence::PublicKey,
    now_ms: i64,
) -> Core {
    let mut c = Config::new(dir.join("data"), dir.join("cache"));
    c.output = OutputKind::Null { realtime: false };
    c.persist_session = true;
    c.restore_session = true;
    c.watch_folders = false;
    c.sources.enabled = false;
    c.distribution = Distribution::Direct;
    c.update_url = "http://127.0.0.1:9/releases".into();
    c.pro = ProConfig {
        preview: false,
        keys: vec![public],
        codes_url: "http://127.0.0.1:9/pro-codes/pro-codes.json".into(),
        server_url: Some(server.to_owned()),
        server_keys: vec![server_key],
        clock: ProClock::manual(now_ms),
    };
    Core::start(c).unwrap()
}

#[test]
fn with_a_server_the_web_follows_the_cores_rules_step_by_step() {
    let dir = tempfile::tempdir().unwrap();
    let owner = Owner::new();
    let (secret, server_key) = jf_licence::generate_keypair_with_id(2);
    let says = Says(Arc::new(Mutex::new((Verdict::Limit, None))));
    let url = serve_pro(says.clone(), secret);
    let server = || {
        Some(pro::Server {
            url: url.clone(),
            keys: vec![server_key],
        })
    };

    // Full: both refuse, with the same count.
    let core = start_core_with_server(dir.path(), &url, owner.public, server_key, T0);
    let mut web = Pro::new(false, vec![owner.public], server(), None);
    core.send(Command::EnterCode { code: CODE.into() });
    web.enter(CODE).unwrap();
    let answer = web_ask(&mut web, &secret, &says);
    assert_eq!(
        web.entered(answer.as_ref().map_err(|p| *p), T0),
        Err(EntryError::Limit)
    );
    let shown = until(&core, |s| s.code_error.is_some());
    assert_eq!((shown.code_error, shown.devices_in_use), (Some("limit"), Some(2)));
    assert_eq!(web_shown(&web, T0), shown);
    // Signed in.
    says.set(Verdict::Active, Some(T0 + 10 * DAY_MS));
    core.send(Command::EnterCode { code: CODE.into() });
    web.enter(CODE).unwrap();
    let answer = web_ask(&mut web, &secret, &says);
    web.entered(answer.as_ref().map_err(|p| *p), T0).unwrap();
    let shown = until(&core, |s| s.active);
    assert_eq!(shown.signed_in, Some(true));
    assert_eq!(web_shown(&web, T0), shown);
    core.shutdown();

    // Later launches: what the server says, and what both show.
    let mut kept = web.kept();
    for (at, verdict, expires_ms, expect) in [
        (T0 + DAY_MS, Verdict::Active, Some(T0 + 10 * DAY_MS), "on"),
        (T0 + 2 * DAY_MS, Verdict::Expired, Some(T0 + DAY_MS), "expired"),
        (T0 + 3 * DAY_MS, Verdict::Active, Some(T0 + 30 * DAY_MS), "on"),
        (T0 + 4 * DAY_MS, Verdict::NotListed, None, "removed"),
        (T0 + 5 * DAY_MS, Verdict::Active, None, "on"),
        (T0 + 6 * DAY_MS, Verdict::SignedOut, None, "signed-out"),
    ] {
        says.set(verdict, expires_ms);
        let core = start_core_with_server(dir.path(), &url, owner.public, server_key, at);
        let mut web = Pro::new(false, vec![owner.public], server(), Some(&kept));
        if web.at_launch(at) != check::Plan::Nothing {
            let answer = web_ask(&mut web, &secret, &says);
            web.apply(answer.as_ref().map_err(|p| *p), at);
        }
        let want = web_shown(&web, at);
        assert_eq!(want.state, Some(expect), "the web at {at}");
        assert_eq!(until(&core, |s| *s == want), want, "at {at}");
        kept = web.kept();
        let theirs: check::Kept = serde_json::from_str(&kept).unwrap();
        let saved = || -> Option<check::Kept> {
            serde_json::from_slice(&std::fs::read(dir.path().join("data/pro-code.json")).ok()?).ok()
        };
        let end = Instant::now() + Duration::from_secs(30);
        // The two installs have their own device ids; everything else is the same.
        let same = |a: &check::Kept, b: &check::Kept| {
            check::Kept {
                device_id: None,
                ..a.clone()
            } == check::Kept {
                device_id: None,
                ..b.clone()
            }
        };
        while !saved().is_some_and(|s| same(&s, &theirs)) && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(
            saved().is_some_and(|s| same(&s, &theirs)),
            "what was kept at {at}"
        );
        core.shutdown();
    }
}

// ---- the server the list names (ADR-0054) -----------------------------------------------------

/// A Pro server of this test: where it is, its key pair, what it says and whether it is down.
struct ProServer {
    url: String,
    secret: [u8; 32],
    key: jf_licence::PublicKey,
    says: Says,
    down: Arc<AtomicBool>,
}

impl ProServer {
    /// One that signs devices in, with its own key or `like` another's (the same server moved).
    fn start(like: Option<&ProServer>) -> ProServer {
        let (secret, key) = match like {
            Some(other) => (other.secret, other.key),
            None => jf_licence::generate_keypair_with_id(2),
        };
        let says = Says(Arc::new(Mutex::new((Verdict::Active, None))));
        let down = Arc::new(AtomicBool::new(false));
        ProServer {
            url: serve_pro_unless(says.clone(), secret, down.clone()),
            secret,
            key,
            says,
            down,
        }
    }

    fn set_down(&self, down: bool) {
        self.down.store(down, Ordering::SeqCst);
    }
}

/// What the page's `fetch` gives for whatever it is asked to fetch: the list, or one of `servers`.
fn page_fetch(web: &mut Pro, served: &Served, servers: &[&ProServer]) -> Result<pro::Got, Problem> {
    let request = web.request().expect("the page has something to fetch");
    let Some(body) = request.body.as_deref() else {
        let (status, body) = served.get();
        return web.read_fetched(status, Some(&body));
    };
    let server = servers
        .iter()
        .find(|server| request.url.starts_with(&server.url))
        .expect("a server of this test");
    if server.down.load(Ordering::SeqCst) {
        return web.read_fetched(503, Some("busy"));
    }
    let body: serde_json::Value = serde_json::from_str(body).unwrap();
    let text = |key: &str| body[key].as_str().unwrap().to_owned();
    let (verdict, expires_ms) = *server.says.0.lock().unwrap();
    let answer = signed_answer(
        &server.secret,
        &text("nonce"),
        &text("hash"),
        &text("device"),
        verdict,
        expires_ms,
    );
    web.read_fetched(200, Some(&answer))
}

/// The page's visit at `at`: everything it fetches until nothing is left to.
fn visit(web: &mut Pro, served: &Served, servers: &[&ProServer], at: i64) {
    let mut plan = web.at_launch(at);
    while plan != check::Plan::Nothing {
        let got = page_fetch(web, served, servers);
        plan = web.apply(got.as_ref().map_err(|p| *p), at);
    }
}

/// Enter Code or Sign In This Device on the page, until it is over.
fn finish_entry(
    web: &mut Pro,
    served: &Served,
    servers: &[&ProServer],
    at: i64,
) -> Result<Option<String>, EntryError> {
    loop {
        let got = page_fetch(web, served, servers);
        match web.entered(got.as_ref().map_err(|p| *p), at) {
            Ok(None) => {}
            answer => return answer,
        }
    }
}

#[test]
fn a_server_the_list_names_is_offered_and_followed_in_step() {
    let dir = tempfile::tempdir().unwrap();
    let mut owner = Owner::new();
    let public = owner.public;
    let first = ProServer::start(None);
    let moved = ProServer::start(Some(&first));
    let another = ProServer::start(None);
    let servers = [&first, &moved, &another];
    let served = Served(Arc::new(Mutex::new((200, owner.publish(&[CODE], true)))));
    let url = serve(served.clone());
    let page = |kept: Option<&str>| Pro::new(false, vec![public], None, kept).reading(&url);
    let secrets = Arc::new(MemorySecretStore::new());
    let start = |at: i64| start_core_keeping(dir.path(), &url, public, at, Some(secrets.clone()));
    let offer = |until_ms: i64| SignIn {
        until_ms,
        ..SignIn::default()
    };

    // The code is entered while there is no server: nothing to sign in with.
    let core = start(T0);
    let mut web = page(None);
    core.send(Command::EnterCode { code: CODE.into() });
    web.enter(CODE).unwrap();
    let code = finish_entry(&mut web, &served, &servers, T0).unwrap().unwrap();
    let shown = until(&core, |s| s.active);
    assert_eq!(web_shown(&web, T0), shown);
    assert_eq!((shown.signs_in, shown.sign_in), (false, None));
    core.shutdown();

    /// What the person does once the launch check is over.
    enum Does {
        Nothing,
        NotNow,
        SignsIn,
    }
    struct Launch<'a> {
        day: i64,
        /// The server the list names from now on, if that changed.
        names: Option<Option<&'a ProServer>>,
        /// The servers that don't answer.
        down: &'a [&'a ProServer],
        does: Does,
        /// What the servers that do say.
        says: Verdict,
        /// The state after it all, whether this device is signed in, and the offer.
        expect: (&'static str, bool, Option<SignIn>),
    }
    let day = |day: i64| T0 + day * DAY_MS;
    let launches = [
        // The list names a server: the code works on, and the app offers to sign this device in.
        Launch {
            day: 1,
            names: Some(Some(&first)),
            down: &[],
            does: Does::Nothing,
            says: Verdict::Active,
            expect: (
                "on",
                false,
                Some(SignIn {
                    prompt: true,
                    ..offer(day(15))
                }),
            ),
        },
        Launch {
            day: 2,
            names: None,
            down: &[],
            does: Does::NotNow,
            says: Verdict::Active,
            expect: ("on", false, Some(offer(day(15)))),
        },
        // A full code: refused, and nothing else changes.
        Launch {
            day: 3,
            names: None,
            down: &[],
            does: Does::SignsIn,
            says: Verdict::Limit,
            expect: (
                "on",
                false,
                Some(SignIn {
                    error: Some("limit"),
                    devices_in_use: Some(2),
                    ..offer(day(15))
                }),
            ),
        },
        // Fourteen days after the list named the server, Pro waits.
        Launch {
            day: 15,
            names: None,
            down: &[],
            does: Does::Nothing,
            says: Verdict::Active,
            expect: (
                "paused",
                false,
                Some(SignIn {
                    needed: true,
                    ..offer(day(15))
                }),
            ),
        },
        Launch {
            day: 16,
            names: None,
            down: &[],
            does: Does::SignsIn,
            says: Verdict::Active,
            expect: ("on", true, None),
        },
        // The server doesn't answer, and the list still names it: the check has failed.
        Launch {
            day: 17,
            names: None,
            down: &[&first],
            does: Does::Nothing,
            says: Verdict::Active,
            expect: ("unchecked", true, None),
        },
        // It has moved: its key says it is the same one, so it is asked at once.
        Launch {
            day: 18,
            names: Some(Some(&moved)),
            down: &[&first],
            does: Does::Nothing,
            says: Verdict::Active,
            expect: ("on", true, None),
        },
        // Another one, with its own key, in its place: offered like the first.
        Launch {
            day: 19,
            names: Some(Some(&another)),
            down: &[&first, &moved],
            does: Does::Nothing,
            says: Verdict::Active,
            expect: (
                "on",
                false,
                Some(SignIn {
                    prompt: true,
                    ..offer(day(33))
                }),
            ),
        },
        Launch {
            day: 20,
            names: None,
            down: &[&first, &moved],
            does: Does::SignsIn,
            says: Verdict::Active,
            expect: ("on", true, None),
        },
        // The owner stops using one: the list decides alone.
        Launch {
            day: 21,
            names: Some(None),
            down: &servers,
            does: Does::Nothing,
            says: Verdict::Active,
            expect: ("on", false, None),
        },
    ];
    let mut kept = web.kept();
    for launch in launches {
        let at = day(launch.day);
        if let Some(server) = launch.names {
            served.set(200, owner.publish_naming(server));
        }
        for server in servers {
            server.says.set(launch.says, None);
            server.set_down(launch.down.iter().any(|down| down.url == server.url));
        }
        let core = start(at);
        let mut web = page(Some(&kept));
        visit(&mut web, &served, &servers, at);
        let want = web_shown(&web, at);
        assert_eq!(
            until(&core, |s| *s == want),
            want,
            "the launch on day {}",
            launch.day
        );
        match launch.does {
            Does::Nothing => {}
            Does::NotNow => {
                core.send(Command::PutOffSignIn);
                web.put_off_sign_in();
            }
            Does::SignsIn => {
                core.send(Command::SignInDevice);
                assert!(web.sign_in(Some(&code)));
                let _ = finish_entry(&mut web, &served, &servers, at);
            }
        }
        let want = web_shown(&web, at);
        let (state, signed_in, offered) = launch.expect;
        assert_eq!(
            (want.state, want.signed_in, want.sign_in.clone()),
            (Some(state), Some(signed_in), offered),
            "the web on day {}",
            launch.day
        );
        assert_eq!(until(&core, |s| *s == want), want, "on day {}", launch.day);
        kept = web.kept();
        kept_alike(dir.path(), &kept, launch.day);
        core.shutdown();
    }

    // A code entered where only the list knows the server: it waits, with Pro off, until the person
    // signs this device in.
    let at = day(22);
    served.set(200, owner.publish_naming(Some(&another)));
    another.set_down(false);
    let core = start(at);
    let mut web = page(Some(&kept));
    visit(&mut web, &served, &servers, at);
    core.send(Command::RemoveCode);
    web.remove();
    until(&core, |s| s.state.is_none());
    core.shutdown();
    // (An install that has never read a list.)
    std::fs::remove_file(dir.path().join("data/pro-code.json")).unwrap();
    let core = start(at);
    let mut web = page(None);
    core.send(Command::EnterCode { code: CODE.into() });
    web.enter(CODE).unwrap();
    assert_eq!(
        finish_entry(&mut web, &served, &servers, at),
        Ok(Some(code.clone()))
    );
    let want = web_shown(&web, at);
    assert_eq!(
        (want.active, want.state, want.sign_in.clone()),
        (
            false,
            Some("paused"),
            Some(SignIn {
                needed: true,
                prompt: true,
                ..offer(at)
            })
        )
    );
    assert_eq!(until(&core, |s| *s == want), want, "a new code waits");
    core.send(Command::SignInDevice);
    assert!(web.sign_in(Some(&code)));
    finish_entry(&mut web, &served, &servers, at).unwrap();
    let want = web_shown(&web, at);
    assert!(want.active && want.signed_in == Some(true) && want.sign_in.is_none());
    assert_eq!(until(&core, |s| *s == want), want, "signed in");
    core.shutdown();
}

/// Waits until the core in `dir` has saved what the page `kept`. The two installs have their own
/// device ids; everything else is the same.
fn kept_alike(dir: &std::path::Path, kept: &str, day: i64) {
    let without_id = |kept: check::Kept| check::Kept {
        device_id: None,
        ..kept
    };
    let theirs = without_id(serde_json::from_str(kept).unwrap());
    let saved = || -> Option<check::Kept> {
        let bytes = std::fs::read(dir.join("data/pro-code.json")).ok()?;
        serde_json::from_slice(&bytes).ok().map(without_id)
    };
    let end = Instant::now() + Duration::from_secs(30);
    while saved().as_ref() != Some(&theirs) && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(saved(), Some(theirs), "what was kept on day {day}");
}
