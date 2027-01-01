//! Jellyfesh Pro accounts in Jellyfesh Web (ADR-0057), as the core's `pro/accounts.rs`: the rules
//! and what is shown are `jf_licence::check::account`, the core's own.
//!
//! The page does the rest. It makes the key from the name's salt ([`salt`]) and the password
//! ([`password`]) with WebCrypto, or with [`key`] where a page has none (plain http); it fetches what
//! [`Pro::account_request`] and [`Pro::act_request`] say; and it keeps this browser's secret with its
//! encrypted secrets, handing it over at the start of a visit ([`Pro::set_account_secret`]). What
//! else there is to do after an answer is in [`Pro::errands`].

use jf_licence::PublicKey;
use jf_licence::account::{self, AccountId, Key, Name, Pass, Password, Secret, ShownCode, SignUp};
use jf_licence::check::account::acts::{Acts, Leave, Next, Over, Refusal};
use jf_licence::check::account::{self as rules, AccountError, AccountStatus, Doing, Joined, Told};
use jf_licence::check::{self, Asks, Fetched, Plan, Problem};
use jf_licence::codes::Code;
use jf_licence::server::{self as pro_server, Answer, Kind, Server};
use serde::Serialize;

use super::{Pro, Request, read, read_answer};

/// The salt of a name's keys (64 hex digits), or `None` when this can't be a name.
pub fn salt(name: &str) -> Option<String> {
    Name::parse(name.trim()).map(|name| name.salt_hex())
}

/// The form of a password the key is made from (NFKC), or `None` when it can't be an account's.
pub fn password(text: &str) -> Option<String> {
    let password = Password::from(text);
    password.fits().then(|| password.normalized().as_str().to_owned())
}

/// The key of a password for a salt (64 hex digits each), where the page has no WebCrypto. It takes
/// a second or so, and the page waits for it.
pub fn key(password: &str, salt: &str) -> Option<String> {
    let key = Password::from(password).key_for(salt)?;
    Some(key.to_hex().as_str().to_owned())
}

/// A device that is signed in to the account (the core's `AccountDevice`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AccountDevice {
    pub id: String,
    pub platform: String,
    pub os: String,
    pub model: String,
    pub app: String,
    pub first_ms: i64,
    pub last_ms: i64,
    pub this_device: bool,
}

/// What the slice says about accounts (the core's fields of `ProSnapshot`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AccountsSnapshot {
    /// Whether Sign In… is offered (always on the web).
    pub accounts: bool,
    pub account: Option<AccountStatus>,
    pub account_task: Option<Doing>,
    pub account_error: Option<AccountError>,
    pub account_wait_ms: Option<i64>,
    pub account_devices: Option<Vec<AccountDevice>>,
    pub sign_up: Option<SignUp>,
}

/// What the page does besides fetching.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Errands {
    /// Requests whose answers can be left unread: this browser leaves a code or an account.
    pub send: Vec<Request>,
    /// What to keep with the page's secrets, or to forget (`None`): `code` and `account`.
    pub secrets: Vec<(&'static str, Option<String>)>,
}

/// What was asked of the Pro server, and waits for its answer.
#[derive(Debug, Clone)]
enum Asked {
    List,
    Status,
    /// A request about accounts.
    Request {
        keys: Vec<PublicKey>,
        nonce: String,
        device: String,
    },
    /// The check of the account with this id.
    Check {
        keys: Vec<PublicKey>,
        nonce: String,
        id: String,
        device: String,
    },
}

/// Accounts as the page holds them, beside what is kept.
#[derive(Debug, Default)]
pub(super) struct Accounts {
    checking: Option<Plan>,
    /// What the check asked.
    checks: Option<Asked>,
    pub(super) acts: Acts,
    /// What each act asked, by number.
    asked: Vec<(u64, Asked)>,
    /// Enter Code waits for this act, which joins the code to the account.
    pub(super) joining: Option<u64>,
    /// This browser's secret for the account.
    secret: Option<Secret>,
    /// Whether the page's secrets outlive the visit.
    lasts: bool,
    errands: Errands,
}

/// What came for something with an account, read as what was asked.
#[derive(Debug)]
enum Came {
    List(jf_licence::list::List),
    Status(Option<SignUp>),
    Account(account::Answer),
    Check(Answer),
    Failed(Problem),
    ServerFailed(Problem),
}

impl Came {
    fn told(&self) -> Told<'_> {
        match self {
            Came::List(list) => Told::List(list),
            Came::Status(sign_up) => Told::Status(*sign_up),
            Came::Account(answer) => Told::Answer(answer),
            Came::Failed(problem) => Told::Failed(*problem),
            Came::ServerFailed(problem) => Told::ServerFailed(*problem),
            Came::Check(_) => Told::ServerFailed(Problem::Unavailable),
        }
    }

    fn fetched(&self) -> Fetched<'_> {
        match self {
            Came::List(list) => Fetched::List(list),
            Came::Check(answer) => Fetched::Server(answer),
            Came::Failed(problem) => Fetched::Failed(*problem),
            Came::ServerFailed(problem) => Fetched::ServerFailed(*problem),
            Came::Status(_) | Came::Account(_) => Fetched::ServerFailed(Problem::Unavailable),
        }
    }
}

impl Pro {
    pub(super) fn accounts_snapshot(&self, now_ms: i64) -> AccountsSnapshot {
        let acts = &self.accounts.acts;
        let this_device = self.kept.device_id.as_deref();
        AccountsSnapshot {
            accounts: true,
            account: self.account_status(now_ms),
            account_task: acts.doing(),
            account_error: acts.error(),
            account_wait_ms: acts.wait_ms(),
            account_devices: acts.devices().map(|devices| {
                let device = |device: &account::Device| AccountDevice {
                    id: device.device.clone(),
                    platform: device.platform.clone(),
                    os: device.os.clone(),
                    model: device.model.clone(),
                    app: device.app.clone(),
                    first_ms: device.first_ms,
                    last_ms: device.last_ms,
                    this_device: this_device == Some(device.device.as_str()),
                };
                devices.iter().map(device).collect()
            }),
            sign_up: acts.sign_up(),
        }
    }

    pub(super) fn account_status(&self, now_ms: i64) -> Option<AccountStatus> {
        rules::status(&self.kept, now_ms, self.accounts.checking.is_some())
    }

    /// This browser's secret for the account as the page's secrets have it, or `None` when they
    /// don't. `lasts`: they outlive the visit, so a secret that is not there is gone.
    pub fn set_account_secret(&mut self, secret: Option<&str>, lasts: bool) {
        self.accounts.secret = secret.and_then(Secret::from_hex);
        self.accounts.lasts = lasts;
    }

    /// What the page does besides, since it last asked: after every answer.
    pub fn errands(&mut self) -> Errands {
        std::mem::take(&mut self.accounts.errands)
    }

    // ---- the account's checks --------------------------------------------------------------------

    /// The visit's check of the account: what to fetch, if anything ([`Pro::account_request`]).
    pub fn account_at_launch(&mut self, now_ms: i64) -> Plan {
        let plan = rules::at_launch(&self.kept, now_ms);
        self.start_account_check(plan, now_ms)
    }

    /// Check Again.
    pub fn account_on_request(&mut self, now_ms: i64) -> Plan {
        let plan = rules::on_request(&self.kept);
        self.start_account_check(plan, now_ms)
    }

    /// The browser is online again.
    pub fn account_network_back(&mut self, now_ms: i64) -> Plan {
        let plan = rules::network_back(&self.kept);
        self.start_account_check(plan, now_ms)
    }

    /// When the page should call [`Pro::account_at_wake`].
    pub fn account_next_wake(&self, now_ms: i64) -> Option<i64> {
        rules::next_wake(&self.kept, now_ms).filter(|_| self.accounts.checking.is_none())
    }

    /// A wake: a retry may be due.
    pub fn account_at_wake(&mut self, now_ms: i64) -> Plan {
        let plan = rules::at_wake(&self.kept, now_ms);
        self.start_account_check(plan, now_ms)
    }

    fn start_account_check(&mut self, plan: Plan, now_ms: i64) -> Plan {
        if plan == Plan::Nothing || self.accounts.checking.is_some() {
            return Plan::Nothing;
        }
        if rules::asks(&self.kept, plan) != Asks::List && self.accounts.secret.is_none() {
            rules::no_secret(&mut self.kept, self.accounts.lasts, now_ms);
            return Plan::Nothing;
        }
        self.accounts.checking = Some(plan);
        plan
    }

    /// What to fetch for the check of the account that waits.
    pub fn account_request(&mut self) -> Option<Request> {
        let plan = self.accounts.checking?;
        match rules::asks(&self.kept, plan) {
            Asks::List => {
                self.accounts.checks = Some(Asked::List);
                Some(self.list_request())
            }
            Asks::Server(server) => {
                let id = AccountId::from_hex(&self.kept.account.as_ref()?.id)?;
                let secret = self.accounts.secret.clone()?;
                let (request, nonce, device) = self.ask_about(&server, Kind::Check, &id, &secret);
                self.accounts.checks = Some(Asked::Check {
                    keys: server.keys,
                    nonce,
                    id: id.to_hex(),
                    device,
                });
                Some(request)
            }
        }
    }

    /// The page's answer to [`Pro::account_request`]: the HTTP status (0 when it could not be
    /// reached) and the text. Returns what to fetch next, as [`Pro::apply`].
    pub fn account_apply(&mut self, status: u16, body: Option<&str>, now_ms: i64) -> Plan {
        let Some(plan) = self.accounts.checking.take() else {
            return Plan::Nothing;
        };
        let asked = self.accounts.checks.take();
        let came = self.came(asked.as_ref(), status, body);
        let follow = rules::apply(&mut self.kept, plan, came.fetched(), now_ms);
        self.let_code_go(now_ms);
        match (&came, follow) {
            (Came::List(list), Plan::Check) if rules::asks(&self.kept, Plan::Check) == Asks::List => {
                rules::apply(&mut self.kept, Plan::Check, Fetched::List(list), now_ms);
                Plan::Nothing
            }
            _ => self.start_account_check(follow, now_ms),
        }
    }

    // ---- what the person does --------------------------------------------------------------------
    //
    // Each returns the number of the act that now waits ([`Pro::act_request`]), or `None` when it was
    // refused at once (the slice says why) or the same is being done already. A key is `None` when the
    // password can't be one ([`password`]).

    /// Sign In… was opened.
    pub fn look_for_accounts(&mut self) -> Option<u64> {
        self.accounts.acts.look_up(&self.kept)
    }

    /// Sign In. `code` is the code the page keeps with its secrets, if any: it goes along.
    pub fn sign_in_account(
        &mut self,
        name: &str,
        key: Option<&str>,
        instead_of: Option<String>,
        code: Option<&str>,
        now_ms: i64,
    ) -> Option<u64> {
        let (acts, kept) = (&mut self.accounts.acts, &self.kept);
        let started = acts.sign_in(kept, name, pass(key), instead_of, now_ms);
        self.entrance(started, code)
    }

    /// Make an Account, with the code that was `typed` or the one the page keeps (`code`).
    pub fn make_account(
        &mut self,
        name: &str,
        key: Option<&str>,
        typed: Option<&str>,
        code: Option<&str>,
        now_ms: i64,
    ) -> Option<u64> {
        let (acts, kept) = (&mut self.accounts.acts, &self.kept);
        let started = acts.make(kept, name, pass(key), typed, now_ms);
        self.entrance(started, code)
    }

    fn entrance(&mut self, started: Result<Option<u64>, Refusal>, code: Option<&str>) -> Option<u64> {
        let number = started.ok()??;
        let shown = code.and_then(Code::parse).map(|code| ShownCode::of(&code));
        self.accounts.acts.take_kept_code(number, shown);
        Some(number)
    }

    /// Change Password….
    pub fn change_account_password(&mut self, current: Option<&str>, new: Option<&str>) -> Option<u64> {
        let (acts, kept) = (&mut self.accounts.acts, &self.kept);
        acts.change_password(kept, pass(current), pass(new)).ok()?
    }

    /// Loads the account's devices.
    pub fn load_account_devices(&mut self) -> Option<u64> {
        self.accounts.acts.load_devices(&self.kept).ok()?
    }

    /// Signs another device out of the account, or all others. This one leaves it
    /// ([`Pro::leave_account`]).
    pub fn sign_out_account_devices(&mut self, device: Option<String>) -> Option<u64> {
        if device.is_some() && device == self.kept.device_id {
            self.leave_account();
            return None;
        }
        self.accounts.acts.sign_out(&self.kept, device).ok()?
    }

    /// Delete Account….
    pub fn delete_account(&mut self, key: Option<&str>) -> Option<u64> {
        self.accounts.acts.delete(&self.kept, pass(key)).ok()?
    }

    /// Sign Out: this browser leaves the account at once; [`Pro::errands`] tells the server.
    pub fn leave_account(&mut self) {
        let Ok(leave) = self.accounts.acts.leave(&mut self.kept) else {
            return;
        };
        self.accounts.checking = None;
        self.accounts.checks = None;
        if let Some(leave) = leave {
            self.leave(leave);
        }
        self.keep_secret(None);
    }

    /// The person read why it failed.
    pub fn forget_account_error(&mut self) {
        self.accounts.acts.forget_error();
    }

    /// What to fetch for the act with this number; `None` when there is nothing it can ask with, which
    /// [`Pro::act_answered`] then finds.
    pub fn act_request(&mut self, number: u64) -> Option<Request> {
        let act = self.accounts.acts.act(number)?;
        let (asks, request, secret) = (act.asks(), act.request().cloned(), act.secret().cloned());
        let (asked, request) = match (asks, request) {
            (Asks::List, _) => (Asked::List, self.list_request()),
            (Asks::Server(server), None) => {
                let url = account::endpoint(&server, account::STATUS_PATH);
                (Asked::Status, Request::get(url))
            }
            (Asks::Server(server), Some(request)) => {
                let secret = secret.or_else(|| self.accounts.secret.clone())?;
                let nonce = pro_server::new_nonce();
                let device = check::device_id(&mut self.kept);
                let body = request.body(&secret, &device, &nonce, &self.device);
                let url = account::endpoint(&server, request.path());
                let asked = Asked::Request {
                    keys: server.keys,
                    nonce,
                    device,
                };
                (asked, Request::post(url, body.as_str().to_owned()))
            }
        };
        self.accounts.asked.retain(|(n, _)| *n != number);
        self.accounts.asked.push((number, asked));
        Some(request)
    }

    /// The page's answer to [`Pro::act_request`]. Returns whether there is more to fetch for it.
    pub fn act_answered(&mut self, number: u64, status: u16, body: Option<&str>, now_ms: i64) -> bool {
        let at = self.accounts.asked.iter().position(|(n, _)| *n == number);
        let asked = at.map(|at| self.accounts.asked.remove(at).1);
        let secretless = asked.is_none() && self.accounts.secret.is_none();
        let came = self.came(asked.as_ref(), status, body);
        let (acts, kept) = (&mut self.accounts.acts, &mut self.kept);
        let next = if secretless {
            acts.take_no_secret(kept, number, self.accounts.lasts, now_ms)
        } else {
            acts.take(kept, number, came.told(), now_ms)
        };
        self.next(number, next, now_ms)
    }

    /// Does what an answer leaves to do. Returns whether the act has more to fetch.
    fn next(&mut self, number: u64, next: Next, now_ms: i64) -> bool {
        let over = match next {
            Next::Nothing => return false,
            Next::Ask => return true,
            Next::Over(over) => *over,
        };
        let Over {
            keep,
            forget,
            leave,
            joined,
            failed: _,
        } = over;
        if let Some(leave) = leave {
            self.leave(leave);
        }
        if let Some(secret) = keep {
            self.keep_secret(Some(secret));
        } else if forget {
            self.keep_secret(None);
        }
        self.let_code_go(now_ms);
        if self.accounts.joining == Some(number)
            && let Some((code, joined)) = joined
        {
            self.accounts.joining = None;
            self.code_joined(code, joined);
        }
        false
    }

    /// Enter Code while signed in: the code is the account's now, is entered for this browser alone,
    /// or is refused.
    fn code_joined(&mut self, code: Code, joined: Joined) {
        match joined {
            Joined::Yes => self.joined = Some(Ok(())),
            Joined::EnterHere => self.entering = Some(check::Entry::enter(&self.kept, code)),
            Joined::Refused(error) => self.joined = Some(Err(error)),
        }
    }

    /// Once the account's Pro works, the code kept here goes, and this browser leaves it at the
    /// server if it is signed in with it.
    pub(super) fn let_code_go(&mut self, now_ms: i64) {
        let leave = self.leave_request();
        if rules::let_code_go(&mut self.kept, now_ms).is_none() {
            return;
        }
        self.accounts.errands.send.extend(leave);
        self.accounts.errands.secrets.push(("code", None));
        self.forget_code_steps();
    }

    /// This browser leaves an account: with the secret that comes along, or the one kept until now.
    fn leave(&mut self, leave: Leave) {
        let Leave { server, id, secret } = leave;
        if let Some(secret) = secret.or_else(|| self.accounts.secret.clone()) {
            let (request, ..) = self.ask_about(&server, Kind::Leave, &id, &secret);
            self.accounts.errands.send.push(request);
        }
    }

    fn keep_secret(&mut self, secret: Option<Secret>) {
        let text = secret.as_ref().map(|secret| secret.to_hex().as_str().to_owned());
        self.accounts.errands.secrets.push(("account", text));
        self.accounts.secret = secret;
    }

    // ---- requests and answers ----------------------------------------------------------------------

    /// `/v1/check` or `/v1/leave` for an account, with its nonce and this browser's id.
    fn ask_about(
        &mut self,
        server: &Server,
        kind: Kind,
        id: &AccountId,
        secret: &Secret,
    ) -> (Request, String, String) {
        let nonce = pro_server::new_nonce();
        let device = check::device_id(&mut self.kept);
        let body = account::check_body(id, secret, &device, &nonce, &self.device);
        let url = pro_server::endpoint(&server.url, kind);
        (Request::post(url, body.as_str().to_owned()), nonce, device)
    }

    /// What the page fetched, read as what it was asked for.
    fn came(&self, asked: Option<&Asked>, status: u16, body: Option<&str>) -> Came {
        match asked {
            Some(Asked::List) => match read(&self.list_url, &self.keys, status, body) {
                Ok(list) => Came::List(list),
                Err(problem) => Came::Failed(problem),
            },
            Some(Asked::Status) => match (status, body) {
                (200..=299, Some(body)) => Came::Status(account::sign_up(body.as_bytes())),
                (0, _) | (200..=299, None) => Came::ServerFailed(Problem::Offline),
                _ => Came::ServerFailed(Problem::Unavailable),
            },
            Some(Asked::Request { keys, nonce, device }) => match (status, body) {
                (200, Some(body)) => match account::verify_answer(body.as_bytes(), keys, nonce, device) {
                    Ok(answer) => Came::Account(answer),
                    Err(error) => Came::ServerFailed(error.into()),
                },
                (0, _) | (200, None) => Came::ServerFailed(Problem::Offline),
                _ => Came::ServerFailed(Problem::Unavailable),
            },
            Some(Asked::Check {
                keys,
                nonce,
                id,
                device,
            }) => {
                let expected = pro_server::Expected {
                    nonce,
                    hash: id,
                    device,
                };
                match read_answer(keys, status, body, &expected) {
                    Ok(answer) => Came::Check(answer),
                    Err(problem) => Came::ServerFailed(problem),
                }
            }
            // Nothing was asked: not an answer.
            None => Came::Failed(Problem::Unavailable),
        }
    }
}

/// The key the page made, or a password no account can have where it made none.
fn pass(key: Option<&str>) -> Pass {
    match key.and_then(Key::from_hex) {
        Some(key) => Pass::Key(key),
        None => Pass::Word(Password::from("")),
    }
}
