//! The account's rules (ADR-0057 §6), beside the code's and shared in the same
//! way: what a device keeps about its account ([`KeptAccount`]), when it asks
//! ([`at_launch`], [`on_request`], [`at_wake`], [`network_back`]) and whom
//! ([`asks`]), what an answer changes ([`apply`]), what the person does with
//! accounts ([`Act`]) and what the apps show ([`status`]).
//!
//! * **Signing in is the person's act.** Nothing is sent about them before it,
//!   and nothing asks them to.
//! * **At launch, while the switch is on**, the server is asked whether this
//!   device is still signed in and whether the account has Pro. When no answer
//!   comes, the last one holds for [`GRACE_MS`], then Pro pauses; the end of the
//!   account's Pro holds whatever else does. An account without Pro keeps this
//!   device signed in, and the next check may turn Pro on. Check Again asks at
//!   once, whatever the switch says.
//! * **While the switch is off** nothing is taken away, as for a code.
//! * **The signed list says nothing about an account.** It is read to see the
//!   switch, and to find a server that moved. A server with other keys doesn't
//!   know this device: the person signs in again. When the list names no server
//!   any more, the days of grace run.
//! * **A code kept here** goes along when the person makes an account or signs
//!   in, so that it can be joined. It stays, and works on, until the account's
//!   own Pro works ([`let_code_go`]).

pub mod acts;

use serde::{Deserialize, Serialize};

use super::{
    Asks, EntryError, Fetched, GRACE_MS, Kept, KeptCode, Plan, Problem, SWITCH_READ_MS, Step, retry_at,
    server, settle_sign_in, take_list, take_switch, usable,
};
use crate::PublicKey;
use crate::account::{
    Account, AccountId, Answer, Device, Name, Outcome, Pass, Request, Secret, ShownCode, SignUp,
};
use crate::codes::{Code, CodeHash, CodeProof};
use crate::list::List;
use crate::server::{Answer as Checked, Server, Verdict};

/// The account this device is signed in to. This device's secret for it is
/// kept apart, with the other secrets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeptAccount {
    /// [`AccountId::to_hex`].
    pub id: String,
    pub name: String,
    /// When this device signed in to it.
    pub signed_in_ms: i64,
    /// The key that signed the server's last answer (`id:hex`): which server
    /// that was, wherever it moves.
    pub server_key: String,
    /// The last answer: the account's Pro works…
    pub pro: bool,
    /// …until then; without `pro`, it ended then.
    #[serde(default)]
    pub until_ms: Option<i64>,
    /// How many devices it allows, if it has a limit.
    #[serde(default)]
    pub limit: Option<u32>,
    /// How many are signed in.
    #[serde(default)]
    pub devices: u32,
    /// A code is joined to it.
    #[serde(default)]
    pub from_code: bool,
    /// The owner made its password: the person should choose one.
    #[serde(default)]
    pub temporary: bool,
    /// The server said this device is signed out, or no longer knows it: Pro
    /// is off until the person signs in again.
    #[serde(default)]
    pub signed_out: bool,
    /// When the server last answered for it (the last successful check).
    pub checked_ms: i64,
    /// Why the last check failed, until one succeeds.
    #[serde(default)]
    pub problem: Option<Problem>,
    /// When a check was last tried.
    #[serde(default)]
    pub attempt_ms: Option<i64>,
}

impl KeptAccount {
    /// The account as the answer to a sign-in says it.
    fn signed_in(account: &Account, key: &PublicKey, now_ms: i64) -> KeptAccount {
        KeptAccount {
            id: account.id.to_hex(),
            name: account.name.clone(),
            signed_in_ms: now_ms,
            server_key: crate::public_key_text(key),
            pro: account.pro,
            until_ms: account.until_ms,
            limit: account.limit,
            devices: account.devices,
            from_code: account.code,
            temporary: account.temporary,
            signed_out: false,
            checked_ms: now_ms,
            problem: None,
            attempt_ms: Some(now_ms),
        }
    }

    /// Whether the last answer's Pro still works at `now_ms`.
    fn works(&self, now_ms: i64) -> bool {
        self.pro && !self.signed_out && self.until_ms.is_none_or(|at| now_ms < at)
    }

    fn id(&self) -> Option<AccountId> {
        AccountId::from_hex(&self.id)
    }
}

/// The account of a device that is signed in to one.
fn signed_in(kept: &Kept) -> Option<&KeptAccount> {
    kept.account.as_ref().filter(|account| !account.signed_out)
}

/// Whom to ask for `plan`: the server for a check, when one is known; else the
/// list, which may name one.
pub fn asks(kept: &Kept, plan: Plan) -> Asks {
    match server(kept) {
        Some(server) if plan == Plan::Check && signed_in(kept).is_some() => Asks::Server(server),
        _ => Asks::List,
    }
}

/// What to do when the app starts.
pub fn at_launch(kept: &Kept, now_ms: i64) -> Plan {
    if signed_in(kept).is_none() {
        return Plan::Nothing;
    }
    if kept.check_at_launch {
        return Plan::Check;
    }
    match kept.switch_read_ms {
        Some(at) if (at..at.saturating_add(SWITCH_READ_MS)).contains(&now_ms) => Plan::Nothing,
        _ => Plan::ReadSwitch,
    }
}

/// Check Again: checks at once. The owner may have turned the account's Pro on,
/// which only the server knows.
pub fn on_request(kept: &Kept) -> Plan {
    match signed_in(kept) {
        Some(_) => Plan::Check,
        None => Plan::Nothing,
    }
}

/// Whether the last check failed while the switch is on: worth trying again
/// when the network comes back.
pub fn network_back(kept: &Kept) -> Plan {
    match signed_in(kept) {
        Some(account) if kept.check_at_launch && account.problem.is_some() => Plan::Check,
        _ => Plan::Nothing,
    }
}

/// When the status changes or a retry is due without anything happening: the
/// end of the days of grace or of the account's Pro, or the next retry while a
/// check has failed.
pub fn next_wake(kept: &Kept, now_ms: i64) -> Option<i64> {
    let account = signed_in(kept)?;
    let retry =
        (network_back(kept) == Plan::Check).then(|| retry_at(account.attempt_ms, account.checked_ms, now_ms));
    let end = account.until_ms.filter(|_| account.works(now_ms));
    [retry, end].into_iter().flatten().min()
}

/// At a wake ([`next_wake`]): check again when a retry is due.
pub fn at_wake(kept: &Kept, now_ms: i64) -> Plan {
    match signed_in(kept) {
        Some(account)
            if network_back(kept) == Plan::Check && super::retry_due(account.attempt_ms, now_ms) =>
        {
            Plan::Check
        }
        _ => Plan::Nothing,
    }
}

/// What asking for `plan` changes, and the plan to follow at once, as
/// [`super::apply`] has it for a code.
pub fn apply(kept: &mut Kept, plan: Plan, fetched: Fetched<'_>, now_ms: i64) -> Plan {
    match (plan, fetched) {
        (Plan::Nothing, _) => Plan::Nothing,
        (Plan::ReadSwitch, fetched) => {
            kept.switch_read_ms = Some(now_ms);
            let Fetched::List(list) = fetched else {
                return Plan::Nothing;
            };
            if !take(kept, list, now_ms) || !kept.check_at_launch {
                return Plan::Nothing;
            }
            on_request(kept)
        }
        (Plan::Check, Fetched::Server(answer)) => {
            checked(kept, answer, now_ms);
            Plan::Nothing
        }
        (Plan::Check, Fetched::ServerFailed(problem)) => {
            failed(kept, problem, now_ms);
            Plan::FindServer
        }
        (Plan::Check, Fetched::Failed(problem)) => {
            failed(kept, problem, now_ms);
            Plan::Nothing
        }
        // No server was known: the list names one again, or the days of grace run.
        (Plan::Check, Fetched::List(list)) => {
            if take(kept, list, now_ms) && server(kept).is_some() {
                return on_request(kept);
            }
            failed(kept, Problem::Unavailable, now_ms);
            Plan::Nothing
        }
        (Plan::FindServer, Fetched::List(list)) => {
            let before = server(kept);
            if take(kept, list, now_ms) && server(kept).is_some_and(|server| Some(&server) != before.as_ref())
            {
                on_request(kept)
            } else {
                Plan::Nothing
            }
        }
        (Plan::FindServer, _) => Plan::Nothing,
    }
}

/// Takes the switch and the server from a list, unless it is older than the
/// newest read. Returns whether it was taken.
fn take(kept: &mut Kept, list: &List, now_ms: i64) -> bool {
    let Ok(list) = usable(kept, list) else {
        return false;
    };
    take_list(kept, list);
    settle_sign_in(kept, now_ms);
    true
}

/// After a list was read: a server with other keys has never heard of this
/// device.
pub(super) fn settle(kept: &mut Kept, now_ms: i64) {
    let server = server(kept);
    let checks = kept.check_at_launch;
    if let Some(account) = kept.account.as_mut()
        && server.is_some_and(|server| !server.has_key(&account.server_key))
        // The switch is off: nothing is taken away.
        && (checks || !account.works(now_ms))
    {
        account.signed_out = true;
    }
}

fn failed(kept: &mut Kept, problem: Problem, now_ms: i64) {
    if let Some(account) = kept.account.as_mut() {
        account.problem = Some(problem);
        account.attempt_ms = Some(now_ms);
    }
}

/// A check's answer.
fn checked(kept: &mut Kept, answer: &Checked, now_ms: i64) {
    take_switch(kept, answer.check_at_launch, answer.list_ms);
    let checks = kept.check_at_launch;
    let Some(account) = kept.account.as_mut() else {
        return;
    };
    account.attempt_ms = Some(now_ms);
    account.problem = None;
    // The switch is off: nothing is taken away.
    if !checks && account.works(now_ms) && answer.verdict != Verdict::Active {
        return;
    }
    match answer.verdict {
        Verdict::Active => {
            account.pro = true;
            account.until_ms = answer.expires_ms;
        }
        Verdict::NoPro => {
            account.pro = false;
            account.until_ms = None;
        }
        Verdict::Expired => {
            account.pro = false;
            let ended = answer.expires_ms.or(account.until_ms);
            account.until_ms = Some(ended.unwrap_or(answer.at_ms));
        }
        // Signed out by the owner or from another device, forgotten, or the account is gone.
        Verdict::SignedOut | Verdict::Unknown | Verdict::NotListed | Verdict::Limit | Verdict::Left => {
            account.signed_out = true;
        }
    }
    if !account.signed_out {
        account.devices = answer.devices;
        account.limit = answer.limit;
        account.server_key = crate::public_key_text(&answer.key);
    }
    account.checked_ms = now_ms;
}

/// Takes what an answer to this device says of the account it is signed in to:
/// as good as a check.
fn take_account(kept: &mut Kept, answer: &Answer, now_ms: i64) {
    let checks = kept.check_at_launch;
    let Some(says) = answer.account.as_ref() else {
        return;
    };
    let Some(account) = kept
        .account
        .as_mut()
        .filter(|account| account.id == says.id.to_hex())
    else {
        return;
    };
    account.name = says.name.clone();
    account.limit = says.limit;
    account.devices = says.devices;
    account.from_code = says.code;
    account.temporary = says.temporary;
    account.server_key = crate::public_key_text(&answer.key);
    account.attempt_ms = Some(now_ms);
    account.problem = None;
    if checks || says.pro || !account.works(now_ms) {
        account.pro = says.pro;
        account.until_ms = says.until_ms;
        account.checked_ms = now_ms;
    }
}

/// This device's secret for the account is not with the other secrets. When it
/// is `gone` from where it was kept, this device can't show who it is any more,
/// and the person signs in again; when the keystore can't be read now, that is
/// a check that failed.
pub fn no_secret(kept: &mut Kept, gone: bool, now_ms: i64) {
    if !gone {
        failed(kept, Problem::Unavailable, now_ms);
    } else if let Some(account) = kept.account.as_mut() {
        account.signed_out = true;
    }
}

/// Once the account's Pro works, a code kept here has done its part. Lets go of
/// it and returns it, so that the caller forgets it with the other secrets and
/// tells the server this device leaves it, if it is signed in with it.
pub fn let_code_go(kept: &mut Kept, now_ms: i64) -> Option<KeptCode> {
    signed_in(kept).filter(|account| account.works(now_ms))?;
    kept.code.take()
}

/// Sign Out: this device leaves the account. Returns its id, to tell the
/// server, if this device was still signed in.
pub fn leave(kept: &mut Kept) -> Option<AccountId> {
    kept.account
        .take()
        .filter(|account| !account.signed_out)
        .and_then(|account| account.id())
}

// ---- what the person does ------------------------------------------------------------------------

/// What the person does with accounts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Doing {
    /// The sheet is open: whether there is a server, and who makes accounts.
    LookingUp,
    SigningIn,
    Making,
    /// Enter Code while signed in.
    Joining,
    ChangingPassword,
    LoadingDevices,
    /// Signing other devices out.
    SigningOut,
    Deleting,
}

/// Why it wasn't done. The apps word them (docs/accounts.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AccountError {
    /// This can't be a name.
    Name,
    /// This can't be a password: it is shorter than 8 characters, or longer
    /// than 128.
    Password,
    /// The name or the password is wrong: never which.
    Wrong,
    /// Another account has the name.
    Taken,
    /// Only the owner makes accounts.
    Closed,
    /// An account is made only with a code.
    CodeNeeded,
    /// The code isn't valid.
    CodeInvalid,
    /// The code is joined to another account.
    CodeTaken,
    /// The account is signed in on as many devices as it allows.
    Limit,
    /// The owner blocked the account.
    Blocked,
    /// Too many tries.
    TooManyTries,
    /// The server takes no more accounts now.
    Full,
    /// There is no server that has accounts.
    NoServer,
    /// The server or the list could not be reached.
    Offline,
    /// The server gave no answer, or the list couldn't be had.
    Unavailable,
    /// An answer or the list did not verify.
    Invalid,
}

impl From<Problem> for AccountError {
    fn from(problem: Problem) -> AccountError {
        match problem {
            Problem::Offline => AccountError::Offline,
            Problem::Unavailable => AccountError::Unavailable,
            Problem::Invalid => AccountError::Invalid,
        }
    }
}

/// What asking for an [`Act`] gave.
#[derive(Debug, Clone, Copy)]
pub enum Told<'a> {
    /// The list, verified.
    List(&'a List),
    /// The server's answer, verified against the request.
    Answer(&'a Answer),
    /// Who makes accounts, from the server's public status; `None`: it knows
    /// none.
    Status(Option<SignUp>),
    /// The list was asked for and not had.
    Failed(Problem),
    /// The server was asked, and gave no answer that verified.
    ServerFailed(Problem),
}

/// How an [`Act`] ended.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ended {
    /// Why it wasn't done; `None` when it was, or this device is signed out.
    pub error: Option<AccountError>,
    /// The server doesn't know this device for the account any more, which the
    /// account's state says ([`AccountState::SignedOut`]).
    pub signed_out: bool,
    /// With [`AccountError::TooManyTries`]: how long to wait.
    pub wait_ms: Option<i64>,
    /// The account's devices, when the server listed them; with
    /// [`AccountError::Limit`], those of the account this device didn't get in
    /// to.
    pub devices: Option<Vec<Device>>,
    /// Signed in: this device's secret, to keep with the other secrets.
    pub secret: Option<Secret>,
    /// Signed in in place of another account, which this device leaves.
    pub left: Option<AccountId>,
    /// The account was deleted: its secret is forgotten.
    pub deleted: bool,
    /// Who makes accounts, once the server said it.
    pub sign_up: Option<SignUp>,
}

impl Ended {
    fn refused(error: impl Into<AccountError>) -> Ended {
        Ended {
            error: Some(error.into()),
            ..Ended::default()
        }
    }

    /// Whether it was done.
    pub fn done(&self) -> bool {
        self.error.is_none() && !self.signed_out
    }
}

/// Something the person does with accounts, while it waits for answers: the
/// caller asks whom [`Act::asks`] says ([`Act::request`]) and hands what comes
/// to [`Act::answered`] until that is over.
#[derive(Debug, Clone)]
pub struct Act {
    doing: Doing,
    /// What the server is asked; `None`: its public status.
    request: Option<Request>,
    /// A sign-in's new secret of this device.
    secret: Option<Secret>,
    /// The code kept here goes along.
    kept_code: bool,
    /// Why the code kept here was left out after all.
    left_out: Option<AccountError>,
    step: Step,
}

impl Act {
    fn new(kept: &Kept, doing: Doing, request: Option<Request>) -> Act {
        let step = match server(kept) {
            Some(server) => Step::Server { server, last: false },
            None => Step::List,
        };
        Act {
            doing,
            request,
            secret: None,
            kept_code: false,
            left_out: None,
            step,
        }
    }

    /// The sheet was opened: finds the server, and asks it who makes accounts.
    /// Nothing about the person is sent.
    pub fn look_up(kept: &Kept) -> Act {
        Act::new(kept, Doing::LookingUp, None)
    }

    /// Signs this device in, after signing the device `instead_of` out. A code
    /// kept here goes along.
    pub fn sign_in(kept: &Kept, name: Name, pass: Pass, instead_of: Option<String>, now_ms: i64) -> Act {
        let request = Request::SignIn {
            name,
            pass,
            code: None,
            instead_of,
        };
        Act::entrance(kept, Doing::SigningIn, request, now_ms)
    }

    /// Makes an account with the code that was typed, or the one kept here.
    pub fn make(kept: &Kept, name: Name, pass: Pass, typed: Option<&Code>, now_ms: i64) -> Act {
        let request = Request::Make {
            name,
            pass,
            code: typed.map(ShownCode::of),
        };
        Act::entrance(kept, Doing::Making, request, now_ms)
    }

    fn entrance(kept: &Kept, doing: Doing, request: Request, now_ms: i64) -> Act {
        let mut act = Act::new(kept, doing, Some(request));
        act.secret = Some(Secret::random());
        if act
            .request
            .as_ref()
            .is_some_and(|request| request.code().is_none())
            && let Some(code) = kept.code.as_ref().filter(|code| worth_taking(code, now_ms))
        {
            act.kept_code = true;
            act.take_kept_code(shown(code));
        }
        act
    }

    /// Joins `code` to the account this device is signed in to; `None` when it
    /// isn't to any.
    pub fn join(kept: &Kept, code: &Code) -> Option<Act> {
        let id = signed_in(kept)?.id()?;
        let code = ShownCode::of(code);
        Some(Act::new(kept, Doing::Joining, Some(Request::Join { id, code })))
    }

    /// Changes the account's password.
    pub fn change_password(kept: &Kept, current: Pass, new: Pass) -> Option<Act> {
        let account = signed_in(kept)?;
        let request = Request::Password {
            id: account.id()?,
            name: Name::parse(&account.name)?,
            current,
            new,
        };
        Some(Act::new(kept, Doing::ChangingPassword, Some(request)))
    }

    /// Lists the account's devices.
    pub fn devices(kept: &Kept) -> Option<Act> {
        let id = signed_in(kept)?.id()?;
        Some(Act::new(
            kept,
            Doing::LoadingDevices,
            Some(Request::Devices { id }),
        ))
    }

    /// Signs the device `other` out of the account, or all but this one.
    pub fn sign_out(kept: &Kept, other: Option<String>) -> Option<Act> {
        let id = signed_in(kept)?.id()?;
        Some(Act::new(
            kept,
            Doing::SigningOut,
            Some(Request::SignOut { id, other }),
        ))
    }

    /// Deletes the account.
    pub fn delete(kept: &Kept, pass: Pass) -> Option<Act> {
        let account = signed_in(kept)?;
        let request = Request::Delete {
            id: account.id()?,
            name: Name::parse(&account.name)?,
            pass,
        };
        Some(Act::new(kept, Doing::Deleting, Some(request)))
    }

    pub fn doing(&self) -> Doing {
        self.doing
    }

    /// Whom to ask now.
    pub fn asks(&self) -> Asks {
        match &self.step {
            Step::Server { server, .. } => Asks::Server(server.clone()),
            Step::FindServer { .. } | Step::List => Asks::List,
        }
    }

    /// What to ask the server; `None`: its public status
    /// ([`crate::account::STATUS_PATH`]).
    pub fn request(&self) -> Option<&Request> {
        self.request.as_ref()
    }

    /// The secret the request shows: the one a sign-in made, or `None` for the
    /// one this device keeps.
    pub fn secret(&self) -> Option<&Secret> {
        self.secret.as_ref()
    }

    /// Whether the code kept here should go along, and only the code itself
    /// (kept with the other secrets) says how to show it
    /// ([`Act::take_kept_code`]).
    pub fn wants_kept_code(&self) -> bool {
        self.kept_code
            && self
                .request
                .as_ref()
                .is_some_and(|request| request.code().is_none())
    }

    /// The code kept here, if it is still there.
    pub fn take_kept_code(&mut self, code: Option<ShownCode>) {
        if let Some(request) = self.request.as_mut() {
            request.take_code(code);
        }
    }

    /// Takes what came. `None`: ask again ([`Act::asks`]); else it is over.
    pub fn answered(&mut self, kept: &mut Kept, told: Told<'_>, now_ms: i64) -> Option<Ended> {
        match told {
            Told::Status(Some(sign_up)) => Some(Ended {
                sign_up: Some(sign_up),
                ..Ended::default()
            }),
            Told::Status(None) => Some(Ended::refused(AccountError::NoServer)),
            Told::Answer(answer) => self.heard(kept, answer, now_ms),
            Told::ServerFailed(problem) => match &self.step {
                // It may have moved: the list knows.
                Step::Server { server, last: false } => {
                    self.step = Step::FindServer {
                        server: server.clone(),
                        problem,
                    };
                    None
                }
                _ => Some(Ended::refused(problem)),
            },
            Told::Failed(problem) => Some(Ended::refused(match self.step {
                Step::FindServer { problem, .. } => problem,
                _ => problem,
            })),
            Told::List(list) => self.looked(kept, list, now_ms),
        }
    }

    /// The list was read to find the server.
    fn looked(&mut self, kept: &mut Kept, list: &List, now_ms: i64) -> Option<Ended> {
        let (asked, problem): (Option<Server>, Problem) = match &self.step {
            Step::FindServer { server, problem } => (Some(server.clone()), *problem),
            _ => (None, Problem::Unavailable),
        };
        if !take(kept, list, now_ms) {
            return Some(Ended::refused(problem));
        }
        let Some(server) = server(kept) else {
            return Some(Ended::refused(AccountError::NoServer));
        };
        if asked.as_ref() == Some(&server) {
            return Some(Ended::refused(problem));
        }
        // Another server doesn't know this device for the account.
        if self.is_about_the_account() && signed_in(kept).is_none() {
            return Some(Ended {
                signed_out: true,
                ..Ended::default()
            });
        }
        self.step = Step::Server { server, last: true };
        None
    }

    /// Whether it needs the account this device is signed in to.
    fn is_about_the_account(&self) -> bool {
        !matches!(self.doing, Doing::LookingUp | Doing::SigningIn | Doing::Making)
    }

    /// The server answered.
    fn heard(&mut self, kept: &mut Kept, answer: &Answer, now_ms: i64) -> Option<Ended> {
        take_switch(kept, answer.check_at_launch, answer.list_ms);
        let error = match answer.result {
            Outcome::Ok => return Some(self.done(kept, answer, now_ms)),
            Outcome::SignedOut => {
                if let Some(account) = kept.account.as_mut() {
                    account.signed_out = true;
                }
                return Some(Ended {
                    signed_out: true,
                    ..Ended::default()
                });
            }
            Outcome::Wrong => AccountError::Wrong,
            Outcome::Name => AccountError::Name,
            Outcome::Taken => AccountError::Taken,
            Outcome::Closed => AccountError::Closed,
            // The code kept here was left out because it can't be joined: that is why.
            Outcome::CodeNeeded => self.left_out.unwrap_or(AccountError::CodeNeeded),
            Outcome::CodeInvalid => AccountError::CodeInvalid,
            Outcome::CodeTaken => AccountError::CodeTaken,
            Outcome::Limit => AccountError::Limit,
            Outcome::Blocked => AccountError::Blocked,
            Outcome::Wait => AccountError::TooManyTries,
            Outcome::Full => AccountError::Full,
        };
        // The person asked for an account, not for the code kept here to be joined: where anyone
        // may make one, it is made without.
        if self.kept_code && matches!(error, AccountError::CodeInvalid | AccountError::CodeTaken) {
            self.kept_code = false;
            self.left_out = Some(error);
            self.take_kept_code(None);
            return None;
        }
        Some(Ended {
            wait_ms: answer.wait_ms,
            devices: answer.list.clone(),
            ..Ended::refused(error)
        })
    }

    /// The server did it.
    fn done(&mut self, kept: &mut Kept, answer: &Answer, now_ms: i64) -> Ended {
        let mut ended = Ended {
            devices: answer.list.clone(),
            ..Ended::default()
        };
        match self.doing {
            Doing::SigningIn | Doing::Making => {
                let Some(account) = &answer.account else {
                    return Ended::refused(AccountError::Invalid);
                };
                let signed_in = KeptAccount::signed_in(account, &answer.key, now_ms);
                let same = kept
                    .account
                    .as_ref()
                    .is_some_and(|before| before.id == signed_in.id);
                // Signing in once more to the same account gives this device a new secret there.
                ended.left = if same { None } else { leave(kept) };
                kept.account = Some(signed_in);
                ended.secret = self.secret.clone();
            }
            Doing::Deleting => {
                kept.account = None;
                ended.deleted = true;
            }
            _ => take_account(kept, answer, now_ms),
        }
        ended
    }
}

/// Whether a code kept here may still be joined to an account.
fn worth_taking(code: &KeptCode, now_ms: i64) -> bool {
    !code.removed && !code.signed_out && !code.expired && code.expires_ms.is_none_or(|at| now_ms < at)
}

/// The code kept here as the server takes it, when this device signed in with
/// it before; else only the code itself says it.
fn shown(code: &KeptCode) -> Option<ShownCode> {
    Some(ShownCode {
        hash: CodeHash::from_hex(&code.hash)?,
        proof: CodeProof::from_hex(code.proof.as_deref()?)?,
    })
}

/// What Enter Code does once the server answered whether the code is joined to
/// the account ([`Act::join`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Joined {
    /// It is.
    Yes,
    /// It can't be, and the account gives this device no Pro: the code is
    /// entered for this device alone, as without an account, which also says
    /// best what is wrong with it.
    EnterHere,
    /// It can't be, and Pro works without it.
    Refused(EntryError),
}

/// How Enter Code goes on after [`Act::join`] `ended`.
pub fn joined(kept: &Kept, ended: &Ended, now_ms: i64) -> Joined {
    let error = match ended.error {
        None if ended.done() => return Joined::Yes,
        None | Some(AccountError::NoServer) => return Joined::EnterHere,
        Some(AccountError::Offline) => EntryError::Offline,
        Some(AccountError::Invalid) => EntryError::Invalid,
        Some(AccountError::CodeInvalid) => EntryError::NotListed,
        Some(AccountError::CodeTaken) => EntryError::Taken,
        Some(_) => EntryError::Unavailable,
    };
    let works = signed_in(kept).is_some_and(|account| account.works(now_ms));
    if matches!(error, EntryError::NotListed | EntryError::Taken) && !works {
        return Joined::EnterHere;
    }
    Joined::Refused(error)
}

// ---- what the apps show --------------------------------------------------------------------------

/// What the apps show about the account.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AccountState {
    /// Signed in, and its Pro works: "Pro is on · {name}".
    On,
    /// Signed in, and the account has no Pro.
    NoPro,
    /// A check is running and the account is not On.
    Checking,
    /// The last check failed; Pro stays on until `until_ms`.
    Unchecked,
    /// Checks have failed for longer than the days of grace: Pro is paused.
    Paused,
    /// The account's Pro has ended (`expires_ms`).
    Expired,
    /// This device is signed out of it: the person signs in again.
    SignedOut,
}

/// The account's status at a moment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountStatus {
    pub name: String,
    pub state: AccountState,
    /// Pro features work from this account.
    pub active: bool,
    /// When the server last answered for it.
    pub checked_ms: i64,
    /// While Unchecked (or Checking after it): when Pro pauses (never after
    /// `expires_ms`).
    pub until_ms: Option<i64>,
    /// Why the last check failed, until one succeeds; never while On or
    /// SignedOut.
    pub problem: Option<Problem>,
    /// When the account's Pro ends, or ended; `None`: it has no end.
    pub expires_ms: Option<i64>,
    /// How many devices are signed in, this one among them.
    pub devices: u32,
    /// How many may be; `None`: any number.
    pub limit: Option<u32>,
    /// Its Pro comes from a code that is joined to it.
    pub from_code: bool,
    /// The owner made its password: the person should choose one.
    pub temporary_password: bool,
}

/// The account's status at `now_ms`, with a check running or not.
pub fn status(kept: &Kept, now_ms: i64, checking: bool) -> Option<AccountStatus> {
    let account = kept.account.as_ref()?;
    let ended = account.until_ms.is_some_and(|at| !account.pro || now_ms >= at);
    let (state, active, until_ms) = if account.signed_out {
        (AccountState::SignedOut, false, None)
    } else if ended {
        (AccountState::Expired, false, None)
    } else if !account.pro {
        (AccountState::NoPro, false, None)
    } else if account.problem.is_none() || !kept.check_at_launch {
        (AccountState::On, true, None)
    } else {
        let grace_end = account.checked_ms.saturating_add(GRACE_MS);
        let until = account.until_ms.map_or(grace_end, |at| at.min(grace_end));
        if now_ms < until {
            (AccountState::Unchecked, true, Some(until))
        } else {
            (AccountState::Paused, false, None)
        }
    };
    let settled = matches!(state, AccountState::On | AccountState::SignedOut);
    Some(AccountStatus {
        name: account.name.clone(),
        state: if checking && !settled {
            AccountState::Checking
        } else {
            state
        },
        active,
        checked_ms: account.checked_ms,
        until_ms,
        problem: account.problem.filter(|_| !settled),
        expires_ms: account.until_ms,
        devices: account.devices,
        limit: account.limit,
        from_code: account.from_code,
        temporary_password: account.temporary,
    })
}
