//! Jellyfesh Web's accounts follow the core's (ADR-0057): the same scenario, step by step, through
//! `jf_web::pro` (fed what the page's `fetch` would give, and keeping what its errands say) and through
//! `jf-core` (over HTTP, with a test clock), each with a Pro server of its own that holds the same
//! accounts, and the two say the same at every step. The server is the core's tests' own
//! (`core/jf-core/tests/common/accounts.rs`). Names, passwords and codes are made up. Runs on the host
//! only.

#![cfg(not(target_arch = "wasm32"))]

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use jf_core::{
    Command, Config, Core, Distribution, MemorySecretStore, OutputKind, ProClock, ProConfig, ProSource,
    SecretStore,
};
use jf_licence::check::{DAY_MS, GRACE_MS, Plan};
use jf_licence::codes::Code;
use jf_licence::list::{self, EntryV2, ServerEntry};
use jf_licence::server::{AnswerOut, Verdict, sign_answer};
use jf_web::pro::{self, Entered, Pro, Request, accounts};
use serde_json::Value;

#[path = "../../jf-core/tests/common/accounts.rs"]
#[allow(dead_code, reason = "the core's tests use all of it")]
mod served;

use served::{Rest, ServedAccounts};

// What `served` needs of the file it is in.

/// A code as the server's list holds it.
#[derive(Debug, Clone)]
pub struct ServedCode {
    pub lock: String,
    pub limit: Option<u32>,
    pub expires_ms: Option<i64>,
    pub removed: bool,
}

/// A device signed in with a code itself.
#[derive(Debug, Clone)]
pub struct ServedDevice {
    pub active: bool,
    pub request: Value,
}

/// What the server answers.
#[derive(Debug, Clone)]
pub struct Response {
    status: u16,
    body: String,
}

impl Response {
    pub fn new(status: u16, body: impl Into<String>) -> Response {
        Response {
            status,
            body: body.into(),
        }
    }

    pub fn json(value: Value) -> Response {
        Response::new(200, value.to_string())
    }

    pub fn header(self, _: &str, _: &str) -> Response {
        self
    }
}

const T0: i64 = 1_796_688_000_000;
const CODE: &str = "7K3QF-9XH2M-R4TWZ-0CBND";
const PASSWORD: &str = "correct horse battery staple";
const PHONE: &str = "fedcba9876543210fedcba9876543210";
const LIST: &str = "/pro-codes/pro-codes.json";

/// TEST SEEDS, never release keys: the owner's list, and the server's answers.
const OWNER: [u8; 32] = [7; 32];
const SERVER: [u8; 32] = [5; 32];

/// The owner's list and Pro server in one: what both sides read, each from a world of its own.
struct World {
    accounts: ServedAccounts,
    codes: BTreeMap<String, ServedCode>,
    devices: BTreeMap<(String, String), ServedDevice>,
    now_ms: i64,
    list_ms: i64,
    check_at_launch: bool,
    /// The server answers 503.
    down: bool,
    /// Where the list says the server is.
    url: String,
}

impl World {
    fn new() -> World {
        let code = Code::parse(CODE).unwrap();
        let served = ServedCode {
            lock: code.proof().lock().to_hex(),
            limit: Some(3),
            expires_ms: None,
            removed: false,
        };
        World {
            accounts: ServedAccounts::default(),
            codes: BTreeMap::from([(code.hash().to_hex(), served)]),
            devices: BTreeMap::new(),
            now_ms: T0,
            list_ms: T0,
            check_at_launch: true,
            down: false,
            url: String::new(),
        }
    }

    fn list(&self) -> String {
        let entries: Vec<EntryV2> = self
            .codes
            .iter()
            .map(|(hash, code)| EntryV2 {
                hash: hash.clone(),
                lock: Some(code.lock.clone()),
                added: "2026-12-08".into(),
                ..EntryV2::default()
            })
            .collect();
        let server = ServerEntry {
            url: self.url.clone(),
            keys: jf_licence::public_key_text(&jf_licence::public_key(&SERVER, 2)),
        };
        let payload = list::payload_v2_with(1, self.list_ms, self.check_at_launch, Some(&server), &entries);
        list::sign_v2(&payload, &OWNER, 6)
    }

    /// The answer to a request for `path`.
    fn answer(&mut self, path: &str, body: &str) -> (u16, String) {
        if path == LIST {
            return (200, self.list());
        }
        if self.down {
            return (503, "busy".into());
        }
        let body: Value = serde_json::from_str(body).unwrap_or_default();
        let rest = Rest {
            codes: &self.codes,
            devices: &self.devices,
            now_ms: self.now_ms,
            check_at_launch: self.check_at_launch,
            list_ms: self.list_ms,
        };
        let response = match path {
            "/v1/status" => self.accounts.status(),
            "/v1/check" | "/v1/leave" => {
                let leave = path == "/v1/leave";
                let (verdict, devices, limit, expires_ms) = match self.accounts.check(leave, &body, &rest) {
                    Some(said) => said,
                    // (A code this device is signed in with, which nothing here does.)
                    None => (Verdict::NotListed, 0, None, None),
                };
                let text = |field: &str| body[field].as_str().unwrap_or_default().to_owned();
                let answer = AnswerOut {
                    nonce: text("nonce"),
                    hash: text("hash"),
                    device: text("device"),
                    at_ms: self.now_ms,
                    verdict,
                    devices,
                    limit,
                    expires_ms,
                    check_at_launch: self.check_at_launch,
                    list_ms: self.list_ms,
                };
                Response::new(200, sign_answer(&answer, &SERVER, 2))
            }
            path => match path.strip_prefix("/v1/account/") {
                Some(what) => self.accounts.answer(what, &body, &rest, &SERVER),
                None => Response::new(404, ""),
            },
        };
        (response.status, response.body)
    }
}

/// Serves `world` on 127.0.0.1, and returns its address.
fn serve(world: Arc<Mutex<World>>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            let _ = reader.read_line(&mut line);
            let path = line.split(' ').nth(1).unwrap_or_default().to_owned();
            let mut length = 0usize;
            line.clear();
            while reader.read_line(&mut line).is_ok_and(|n| n > 2) {
                if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    length = value.trim().parse().unwrap_or(0);
                }
                line.clear();
            }
            let mut body = vec![0u8; length];
            let _ = reader.read_exact(&mut body);
            let (status, body) = world
                .lock()
                .unwrap()
                .answer(&path, &String::from_utf8_lossy(&body));
            let _ = write!(
                stream,
                "HTTP/1.1 {status} Test\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    url
}

/// What both sides show about accounts and codes, in one shape.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Shown {
    active: bool,
    source: String,
    code: Option<String>,
    code_error: Option<String>,
    account: Option<Account>,
    error: Option<String>,
    wait_ms: Option<i64>,
    /// Whether each listed device is this one.
    devices: Option<Vec<bool>>,
    sign_up: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Account {
    name: String,
    state: String,
    checked_ms: i64,
    until_ms: Option<i64>,
    problem: Option<String>,
    expires_ms: Option<i64>,
    devices: u32,
    limit: Option<u32>,
    from_code: bool,
    temporary: bool,
}

/// An enum's value as both sides name it.
fn named(value: impl std::fmt::Debug) -> String {
    format!("{value:?}")
}

/// The page: jf-web, the browser's fetch and the secrets it keeps.
struct Page {
    world: Arc<Mutex<World>>,
    url: String,
    web: Pro,
    now_ms: i64,
    secrets: BTreeMap<String, String>,
}

impl Page {
    fn visit(
        world: Arc<Mutex<World>>,
        url: &str,
        kept: Option<&str>,
        secrets: BTreeMap<String, String>,
        now_ms: i64,
    ) -> Page {
        let keys = vec![jf_licence::public_key(&OWNER, 6)];
        let mut web = Pro::new(false, keys, None, kept).reading(&format!("{url}{LIST}"));
        web.set_device("Windows 11", "Chrome 131");
        web.set_account_secret(secrets.get("account").map(String::as_str), true);
        let mut page = Page {
            world,
            url: url.to_owned(),
            web,
            now_ms,
            secrets,
        };
        let plan = page.web.at_launch(now_ms);
        page.check(plan);
        let plan = page.web.account_at_launch(now_ms);
        page.check_account(plan);
        page
    }

    /// The browser's fetch.
    fn fetch(&self, request: &Request) -> (u16, String) {
        let path = request.url.strip_prefix(&self.url).expect("this test's server");
        let body = request.body.as_deref().unwrap_or_default();
        assert_eq!(request.method == "POST", request.body.is_some());
        self.world.lock().unwrap().answer(path, body)
    }

    fn check(&mut self, mut plan: Plan) {
        while plan != Plan::Nothing {
            let request = self.web.request().expect("something to fetch");
            let (status, body) = self.fetch(&request);
            let got = self.web.read_fetched(status, Some(&body));
            plan = self.web.apply(got.as_ref().map_err(|p| *p), self.now_ms);
        }
    }

    fn check_account(&mut self, mut plan: Plan) {
        while plan != Plan::Nothing {
            let request = self.web.account_request().expect("something to fetch");
            let (status, body) = self.fetch(&request);
            plan = self.web.account_apply(status, Some(&body), self.now_ms);
            self.errands();
        }
    }

    /// Follows an act to its end.
    fn act(&mut self, number: Option<u64>) {
        let Some(number) = number else { return };
        loop {
            let (status, body) = match self.web.act_request(number) {
                Some(request) => self.fetch(&request),
                None => (0, String::new()),
            };
            let body = (status != 0).then_some(body.as_str());
            let more = self.web.act_answered(number, status, body, self.now_ms);
            self.errands();
            if !more {
                return;
            }
        }
    }

    fn errands(&mut self) {
        let errands = self.web.errands();
        for request in &errands.send {
            self.fetch(request);
        }
        for (name, value) in errands.secrets {
            match value {
                Some(value) => self.secrets.insert(name.into(), value),
                None => self.secrets.remove(name),
            };
        }
    }

    fn key(name: &str, password: &str) -> Option<String> {
        accounts::key(&accounts::password(password)?, &accounts::salt(name)?)
    }

    fn command(&mut self, command: Command) {
        let now = self.now_ms;
        let code = self.secrets.get("code").cloned();
        let own = |page: &Page| page.shown().account.map(|a| a.name).unwrap_or_default();
        let number = match command {
            Command::LookForAccounts => self.web.look_for_accounts(),
            Command::SignInAccount {
                name,
                password,
                instead_of,
            } => {
                let key = Page::key(&name, password.as_str());
                self.web
                    .sign_in_account(&name, key.as_deref(), instead_of, code.as_deref(), now)
            }
            Command::MakeAccount {
                name,
                password,
                code: typed,
            } => {
                let key = Page::key(&name, password.as_str());
                self.web
                    .make_account(&name, key.as_deref(), typed.as_deref(), code.as_deref(), now)
            }
            Command::ChangeAccountPassword { current, new } => {
                let name = own(self);
                let (current, new) = (Page::key(&name, current.as_str()), Page::key(&name, new.as_str()));
                self.web
                    .change_account_password(current.as_deref(), new.as_deref())
            }
            Command::LoadAccountDevices => self.web.load_account_devices(),
            Command::SignOutAccountDevices { device } => self.web.sign_out_account_devices(device),
            Command::DeleteAccount { password } => {
                let key = Page::key(&own(self), password.as_str());
                self.web.delete_account(key.as_deref())
            }
            Command::LeaveAccount => {
                self.web.leave_account();
                self.errands();
                None
            }
            Command::ForgetAccountError => {
                self.web.forget_account_error();
                None
            }
            Command::CheckCode => {
                let plan = self.web.on_request();
                self.check(plan);
                let plan = self.web.account_on_request(now);
                self.check_account(plan);
                None
            }
            Command::EnterCode { code } => {
                self.web.enter(&code).unwrap();
                loop {
                    let request = self.web.request().expect("something to fetch");
                    let (status, body) = self.fetch(&request);
                    match self.web.entry_answered(status, Some(&body), now) {
                        Entered::Again => continue,
                        Entered::Kept(code) => {
                            self.secrets.insert("code".into(), code);
                        }
                        Entered::Joined => {
                            self.secrets.remove("code");
                        }
                        Entered::Refused(..) => {}
                    }
                    break;
                }
                self.errands();
                None
            }
            other => panic!("{other:?}"),
        };
        self.act(number);
    }

    fn shown(&self) -> Shown {
        let slice = self.web.snapshot(self.now_ms);
        let accounts = slice.accounts;
        assert!(accounts.accounts && accounts.account_task.is_none() && !slice.entering);
        Shown {
            active: slice.active,
            source: match slice.source {
                pro::ProSource::Code { suffix } => format!("code {suffix}"),
                pro::ProSource::Account { name } => format!("account {name}"),
                other => named(other),
            },
            code: slice.code.map(|code| named(code.state)),
            code_error: slice.code_error.map(named),
            account: accounts.account.map(|account| Account {
                name: account.name,
                state: named(account.state),
                checked_ms: account.checked_ms,
                until_ms: account.until_ms,
                problem: account.problem.map(named),
                expires_ms: account.expires_ms,
                devices: account.devices,
                limit: account.limit,
                from_code: account.from_code,
                temporary: account.temporary_password,
            }),
            error: accounts.account_error.map(named),
            wait_ms: accounts.account_wait_ms,
            devices: accounts
                .account_devices
                .map(|devices| devices.iter().map(|d| d.this_device).collect()),
            sign_up: accounts.sign_up.map(named),
        }
    }
}

fn core_shown(core: &Core) -> Shown {
    let slice = core.snapshot().pro;
    Shown {
        active: slice.active,
        source: match &slice.source {
            ProSource::Code { suffix } => format!("code {suffix}"),
            ProSource::Account { name } => format!("account {name}"),
            other => named(other),
        },
        code: slice.code.as_ref().map(|code| named(code.state)),
        code_error: slice.code_error.map(named),
        account: slice.account.as_ref().map(|account| Account {
            name: account.name.clone(),
            state: named(account.state),
            checked_ms: account.checked_at_ms,
            until_ms: account.until_ms,
            problem: account.problem.map(named),
            expires_ms: account.expires_ms,
            devices: account.devices,
            limit: account.limit,
            from_code: account.from_code,
            temporary: account.temporary_password,
        }),
        error: slice.account_error.map(named),
        wait_ms: slice.account_wait_ms,
        devices: slice
            .account_devices
            .as_ref()
            .map(|devices| devices.iter().map(|d| d.this_device).collect()),
        sign_up: slice.sign_up.map(named),
    }
}

/// The core and the page, each with its own world.
struct Both {
    dir: tempfile::TempDir,
    worlds: [Arc<Mutex<World>>; 2],
    urls: [String; 2],
    keystore: Arc<MemorySecretStore>,
    /// None between two launches.
    core: Option<Core>,
    page: Page,
}

impl Both {
    fn start() -> Both {
        let worlds = [0, 1].map(|_| Arc::new(Mutex::new(World::new())));
        let urls = [0, 1].map(|i: usize| serve(worlds[i].clone()));
        for (world, url) in worlds.iter().zip(&urls) {
            world.lock().unwrap().url.clone_from(url);
        }
        let dir = tempfile::tempdir().unwrap();
        let keystore = Arc::new(MemorySecretStore::new());
        let core = Some(Both::core(&dir, &urls[0], &keystore, T0));
        let page = Page::visit(worlds[1].clone(), &urls[1], None, BTreeMap::new(), T0);
        Both {
            dir,
            worlds,
            urls,
            keystore,
            core,
            page,
        }
    }

    fn core(dir: &tempfile::TempDir, url: &str, keystore: &Arc<MemorySecretStore>, now_ms: i64) -> Core {
        let mut c = Config::new(dir.path().join("data"), dir.path().join("cache"));
        c.sources.secrets = Some(keystore.clone() as Arc<dyn SecretStore>);
        c.output = OutputKind::Null { realtime: false };
        c.watch_folders = false;
        c.distribution = Distribution::Direct;
        c.update_url = "http://127.0.0.1:9/releases".into();
        c.pro = ProConfig {
            preview: false,
            keys: vec![jf_licence::public_key(&OWNER, 6)],
            codes_url: format!("{url}{LIST}"),
            server_url: None,
            server_keys: Vec::new(),
            clock: ProClock::manual(now_ms),
        };
        Core::start(c).unwrap()
    }

    /// Changes both worlds alike, as the owner or another device does.
    fn world(&self, change: impl Fn(&mut World)) {
        for world in &self.worlds {
            change(&mut world.lock().unwrap());
        }
    }

    /// The next launch and the next visit, at `now_ms`.
    fn launch(&mut self, now_ms: i64, what: &str) -> Shown {
        self.world(|world| world.now_ms = now_ms);
        self.stop();
        self.core = Some(Both::core(&self.dir, &self.urls[0], &self.keystore, now_ms));
        let (kept, secrets) = (self.page.web.kept(), self.page.secrets.clone());
        let (world, url) = (self.worlds[1].clone(), &self.urls[1]);
        self.page = Page::visit(world, url, Some(&kept), secrets, now_ms);
        self.alike(what)
    }

    /// Quits the app.
    fn stop(&mut self) {
        if let Some(core) = self.core.take() {
            core.shutdown();
        }
    }

    /// Does `command` on both.
    fn does(&mut self, command: Command, what: &str) -> Shown {
        self.core.as_ref().expect("the app runs").send(command.clone());
        self.page.command(command);
        self.alike(what)
    }

    /// Waits until the core shows what the page does, and returns it.
    fn alike(&self, what: &str) -> Shown {
        let want = self.page.shown();
        let core = self.core.as_ref().expect("the app runs");
        let end = Instant::now() + Duration::from_secs(30);
        loop {
            let slice = core.snapshot().pro;
            let quiet = slice.account_task.is_none() && !slice.entering;
            let shown = core_shown(core);
            if quiet && shown == want {
                return want;
            }
            assert!(
                Instant::now() < end,
                "{what}: the core shows {shown:#?}\nand the page {want:#?}"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

fn sign_in(name: &str, password: &str) -> Command {
    Command::SignInAccount {
        name: name.into(),
        password: password.into(),
        instead_of: None,
    }
}

fn make(name: &str, password: &str, code: Option<&str>) -> Command {
    Command::MakeAccount {
        name: name.into(),
        password: password.into(),
        code: code.map(str::to_owned),
    }
}

#[test]
fn an_account_made_in_the_browser_goes_as_in_the_core() {
    let mut both = Both::start();
    let shown = both.does(Command::LookForAccounts, "the sheet opens");
    assert_eq!((shown.sign_up.as_deref(), shown.error), (Some("WithCode"), None));
    for (command, error) in [
        (make("two words", PASSWORD, None), "Name"),
        (make("Taro", "1234567", None), "Password"),
        (make("Taro", PASSWORD, Some("nope")), "CodeInvalid"),
        (make("Taro", PASSWORD, None), "CodeNeeded"),
        (sign_in("Taro", "1234567"), "Wrong"),
        (sign_in("Taro", PASSWORD), "Wrong"),
    ] {
        let what = format!("{command:?}");
        assert_eq!(both.does(command, &what).error.as_deref(), Some(error), "{what}");
    }
    let shown = both.does(Command::ForgetAccountError, "read");
    assert_eq!(shown.error, None);
    let shown = both.does(make(" ＴＡＲＯ ", PASSWORD, Some(CODE)), "made");
    assert_eq!(shown.source, "account TARO");
    let account = shown.account.unwrap();
    assert_eq!((account.state.as_str(), account.from_code), ("On", true));

    // What the page keeps between visits has no secret, and its secrets no password.
    let secret = both.page.secrets["account"].clone();
    assert_eq!(secret.len(), 64);
    assert!(!both.page.web.kept().contains(&secret));
    assert!(!both.page.secrets.contains_key("code"));

    // Launches: as it is, down, down for too long, back, and its code expired, then extended.
    both.launch(T0 + DAY_MS, "the next day");
    both.world(|world| world.down = true);
    let shown = both.launch(T0 + 3 * DAY_MS, "the server is down");
    assert_eq!(shown.account.unwrap().state, "Unchecked");
    let shown = both.launch(T0 + DAY_MS + GRACE_MS, "for fourteen days");
    assert!(!shown.active && shown.account.unwrap().state == "Paused");
    both.world(|world| world.down = false);
    let shown = both.does(Command::CheckCode, "Check Again");
    assert!(shown.active);
    let day = T0 + 20 * DAY_MS;
    let expires =
        |at: Option<i64>| move |world: &mut World| world.codes.values_mut().for_each(|c| c.expires_ms = at);
    both.world(expires(Some(day)));
    let shown = both.launch(day + 1, "its code expired");
    assert!(!shown.active);
    both.world(expires(Some(day + 90 * DAY_MS)));
    let shown = both.does(Command::CheckCode, "extended");
    assert_eq!(shown.account.unwrap().expires_ms, Some(day + 90 * DAY_MS));

    // Signed out elsewhere, and in again.
    both.world(|world| world.accounts.named("taro").devices.clear());
    let shown = both.launch(day + 2 * DAY_MS, "signed out elsewhere");
    assert_eq!(shown.account.unwrap().state, "SignedOut");
    both.does(sign_in("taro", "another password"), "a wrong password");
    let shown = both.does(sign_in("taro", PASSWORD), "signed in again");
    assert!(shown.active);
    assert_ne!(both.page.secrets["account"], secret, "a new secret");
    // Sign Out.
    let shown = both.does(Command::LeaveAccount, "signed out");
    assert!(!shown.active && shown.account.is_none());
    assert!(both.page.secrets.is_empty());
    for world in &both.worlds {
        let end = Instant::now() + Duration::from_secs(10);
        let left = || {
            let mut world = world.lock().unwrap();
            world
                .accounts
                .named("taro")
                .devices
                .values()
                .all(|(_, active, _)| !active)
        };
        while !left() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(left(), "the server knows");
    }
    both.stop();
}

#[test]
fn a_browser_manages_its_account_as_the_core_does() {
    let mut both = Both::start();
    both.world(|world| {
        world
            .accounts
            .add("mio@example.com", "made for mio", true, Some(2));
        let named = "mio@example.com";
        world.accounts.sign_in_elsewhere(named, PHONE, T0 - DAY_MS);
        world
            .accounts
            .sign_in_elsewhere(named, &"ab".repeat(16), T0 - 2 * DAY_MS);
    });
    let shown = both.does(sign_in("Mio@Example.com", "made for mio"), "full");
    assert_eq!(
        (shown.error.as_deref(), shown.devices),
        (Some("Limit"), Some(vec![false, false]))
    );
    let instead = Command::SignInAccount {
        name: "Mio@Example.com".into(),
        password: "made for mio".into(),
        instead_of: Some(PHONE.into()),
    };
    let shown = both.does(instead, "in the place of the phone");
    let account = shown.account.unwrap();
    assert!(account.temporary && account.devices == 2 && shown.devices.is_none());
    let shown = both.does(Command::LoadAccountDevices, "its devices");
    assert_eq!(shown.devices, Some(vec![true, false]));
    let shown = both.does(Command::SignOutAccountDevices { device: None }, "the others");
    assert_eq!(shown.devices, Some(vec![true]));
    let change = |current: &str, new: &str| Command::ChangeAccountPassword {
        current: current.into(),
        new: new.into(),
    };
    for (command, error) in [
        (change("made for mio", "short"), Some("Password")),
        (change("not made for mio", PASSWORD), Some("Wrong")),
        (change("made for mio", PASSWORD), None),
    ] {
        let shown = both.does(command, "a password of their own");
        assert_eq!(shown.error.as_deref(), error);
    }
    let delete = |password: &str| Command::DeleteAccount {
        password: password.into(),
    };
    let shown = both.does(delete("made for mio"), "the old password");
    assert_eq!(shown.error.as_deref(), Some("Wrong"));
    let shown = both.does(delete(PASSWORD), "deleted");
    assert!(shown.account.is_none() && shown.devices.is_none() && !shown.active);
    both.stop();
}

#[test]
fn a_code_entered_while_signed_in_goes_to_the_account_in_both() {
    let mut both = Both::start();
    both.world(|world| {
        world.accounts.add("taro", PASSWORD, false, None);
    });
    let shown = both.does(sign_in("taro", PASSWORD), "signed in without Pro");
    assert_eq!(shown.account.unwrap().state, "NoPro");
    let enter = |code: &str| Command::EnterCode { code: code.into() };
    let shown = both.does(enter("A1B2C-D3E4F-G5H6J-K7M8N"), "no code of this list");
    assert!(shown.code_error.is_some() && !shown.active);
    let shown = both.does(enter(CODE), "joined");
    assert_eq!(
        (shown.source.as_str(), shown.code, shown.code_error),
        ("account taro", None, None)
    );
    assert!(!both.page.secrets.contains_key("code"));
    both.stop();
}

#[test]
fn a_page_whose_secrets_do_not_last_is_not_signed_out() {
    let both = Both::start();
    both.world(|world| {
        world.accounts.add("taro", PASSWORD, true, None);
    });
    let Both { mut page, worlds, .. } = both;
    page.command(sign_in("taro", PASSWORD));
    let kept = page.web.kept();
    let visit = |lasts: bool| {
        let keys = vec![jf_licence::public_key(&OWNER, 6)];
        let mut web = Pro::new(false, keys, None, Some(&kept)).reading(&format!("{}{LIST}", page.url));
        web.set_account_secret(None, lasts);
        assert_eq!(
            web.account_at_launch(T0 + DAY_MS),
            Plan::Nothing,
            "there is nothing to ask with"
        );
        let account = web.snapshot(T0 + DAY_MS).accounts.account.unwrap();
        (named(account.state), account.active)
    };
    // Served over plain http the page can't keep secrets: a check that failed, for fourteen days.
    assert_eq!(visit(false), ("Unchecked".into(), true));
    // Where they last, a secret that isn't there is gone.
    assert_eq!(visit(true), ("SignedOut".into(), false));
    drop(worlds);
}
