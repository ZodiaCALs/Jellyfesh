//! Jellyfesh Web's Pro codes follow the core's rules (ADR-0032 §3): the same scenario, step by
//! step, through `jf_web::pro` (fed what the page's `fetch` would give) and through `jf-core`
//! (reading a local list with a test clock), and the two say the same at every step. The list is
//! signed with a key pair made for the test; codes are invented. Runs on the host only.

#![cfg(not(target_arch = "wasm32"))]

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use jf_core::{
    CodeError, CodeProblem, CodeState, Command, Config, Core, Distribution, Event, OutputKind, ProClock,
    ProConfig, ProSource,
};
use jf_licence::check::{self, DAY_MS, EntryError, Problem};
use jf_licence::codes::Code;
use jf_licence::list::{self, Entry};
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
        }),
        checked_ms: code.as_ref().map(|c| c.checked_at_ms),
        until_ms: code.as_ref().and_then(|c| c.until_ms),
        problem: code.as_ref().and_then(|c| c.problem).map(|p| match p {
            CodeProblem::Offline => "offline",
            CodeProblem::Unavailable => "unavailable",
            CodeProblem::Invalid => "invalid",
        }),
        check_at_launch: code.as_ref().map(|c| c.check_at_launch),
        code_error: pro.code_error.map(|e| match e {
            CodeError::Malformed => "malformed",
            CodeError::NotListed => "not-listed",
            CodeError::Offline => "offline",
            CodeError::Unavailable => "unavailable",
            CodeError::Invalid => "invalid",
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
        }),
        checked_ms: code.as_ref().map(|c| c.checked_ms),
        until_ms: code.as_ref().and_then(|c| c.until_ms),
        problem: code.as_ref().and_then(|c| c.problem).map(|p| match p {
            Problem::Offline => "offline",
            Problem::Unavailable => "unavailable",
            Problem::Invalid => "invalid",
        }),
        check_at_launch: code.as_ref().map(|c| c.check_at_launch),
        code_error: snapshot.code_error.map(|e| match e {
            EntryError::Malformed => "malformed",
            EntryError::NotListed => "not-listed",
            EntryError::Offline => "offline",
            EntryError::Unavailable => "unavailable",
            EntryError::Invalid => "invalid",
        }),
    }
}

/// The core side: a direct download in `dir` reading `url` with its clock at `now_ms`.
fn start_core(dir: &std::path::Path, url: &str, public: jf_licence::PublicKey, now_ms: i64) -> Core {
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
        codes_url: url.to_owned(),
        server_url: None,
        server_keys: Vec::new(),
        clock: ProClock::manual(now_ms),
    };
    Core::start(c).unwrap()
}

/// What the page's `fetch` gives for `served`, read as jf-web reads it.
fn fetched(served: &Served, public: jf_licence::PublicKey) -> Result<list::List, Problem> {
    let (status, body) = served.get();
    pro::read(&[public], status, Some(&body))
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
    let mut web = Pro::new(false, vec![public], None);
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
        let _ = web.entered(fetched(&served, public).as_ref().map_err(|p| *p), T0);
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
    web.entered(fetched(&served, public).as_ref().map_err(|p| *p), T0)
        .unwrap();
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
        let mut web = Pro::new(false, vec![public], Some(&kept));
        let plan = web.at_launch(launch.at);
        if plan != check::Plan::Nothing {
            let answer = if launch.reachable {
                fetched(&served, public)
            } else {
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
    let mut web = Pro::new(false, vec![public], Some(&kept));
    core.send(Command::RemoveCode);
    web.remove();
    let shown = until(&core, |s| s.state.is_none());
    assert_eq!(web_shown(&web, T0 + 25 * DAY_MS), shown);
    core.shutdown();
}
