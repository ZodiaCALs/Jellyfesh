//! Jellyfesh Pro accounts in the core (ADR-0057): what the person does with
//! them, and the account's own checks beside the code's. The rules, and what
//! the apps show of them, are `jf_licence::check::account`, which Jellyfesh Web
//! shares; here are the commands and the requests on the code thread.
//!
//! What is kept about the account (its id and name, never a secret) is in
//! `<data>/pro-code.json` beside the code's state. This device's secret for it
//! goes to the keystore entry [`ACCOUNT_SECRET`], and only the code thread ever
//! reads it; passwords become keys there too, which takes a tenth of a second
//! or more.

use std::sync::Arc;

use jf_licence::account::{self, AccountId, Device, Pass, Password, Request, Secret, ShownCode, SignUp};
use jf_licence::check::account::acts::{Acts, Failed, Leave, Next, Over, Refusal};
use jf_licence::check::account::{self as rules, Doing, Joined, Told};
use jf_licence::check::{self, Asks, Fetched, Plan};
use jf_licence::codes::Code;
use jf_licence::server::{self as pro_server, Kind, Server};
use jf_plugin_host::SecretStore;
use zeroize::Zeroizing;

use super::{CODE_SECRET, CodeJob, CodeRead, Entering, Got, Pro, Purpose, Refused, entry_error, problem};
use crate::secrets::Selection;
use crate::types::{
    AccountDevice, AccountError, AccountState, AccountTask, CommandId, ProAccount, ProSnapshot,
    SignUp as Makes,
};

/// The keystore entry of this device's secret for the account it is signed in
/// to. No plugin can name it, as [`CODE_SECRET`].
pub(crate) const ACCOUNT_SECRET: &str = "jellyfesh/~pro-account";

const IN_A_STORE: &str =
    "accounts are not used in this edition of Jellyfesh: Jellyfesh Pro comes from its store";

// ---- on the code thread --------------------------------------------------------------------------

/// What the code thread does for accounts.
#[derive(Debug)]
pub(crate) enum Job {
    /// Asks what the act with this number needs next.
    Act { number: u64, ask: Ask },
    /// Asks the server whether this device is still signed in to the account.
    Check {
        plan: Plan,
        server: Server,
        id: AccountId,
        device_id: String,
    },
    /// Keeps this device's secret for the account it signed in to.
    Keep(Secret),
    /// This device leaves an account: the server hears so, shown the secret
    /// that comes with it or the one kept, in whose place `next` comes.
    Leave {
        leave: Leave,
        device_id: String,
        next: Option<Secret>,
    },
    /// This device is signed in to no account: forgets the secret.
    Forget,
}

/// What an act asks, and whom.
#[derive(Debug)]
pub(crate) enum Ask {
    List,
    /// Who makes accounts: the server's public status.
    Status(Server),
    Request(Box<AccountAsk>),
}

#[derive(Debug)]
pub(crate) struct AccountAsk {
    server: Server,
    request: Request,
    /// A sign-in's new secret; else the one kept is shown.
    secret: Option<Secret>,
    /// The code in the keystore goes along.
    kept_code: bool,
    device_id: String,
}

/// This device's secret for the account, as the keystore has it.
enum Found {
    Secret(Secret),
    /// It is not where it was kept.
    Gone,
    /// The keystore can't be read now, or never took it.
    Unreadable,
}

/// The code thread's part with accounts: it alone has the secret.
pub(super) struct Keeper {
    device: pro_server::Device,
    secrets: Option<Arc<Selection>>,
    /// Read from the keystore once.
    secret: Option<Secret>,
}

impl Keeper {
    pub(super) fn new(device: pro_server::Device, secrets: Option<Arc<Selection>>) -> Keeper {
        Keeper {
            device,
            secrets,
            secret: None,
        }
    }

    /// Does `job`, and returns what the actor waits for. `list` reads the
    /// list.
    pub(super) fn run(
        &mut self,
        job: Job,
        list: impl FnOnce() -> Result<Got, check::Problem>,
    ) -> Option<CodeRead> {
        match job {
            Job::Act { number, ask } => {
                let (server, result) = match ask {
                    Ask::List => (false, list()),
                    Ask::Status(server) => (true, who_makes_accounts(&server).map(Got::Status)),
                    Ask::Request(ask) => (true, self.ask(*ask)),
                };
                Some(CodeRead {
                    purpose: Purpose::Act(number),
                    server,
                    result,
                })
            }
            Job::Check {
                plan,
                server,
                id,
                device_id,
            } => {
                let result = match self.secret() {
                    Found::Secret(secret) => self
                        .ask_about(&server, Kind::Check, &id, &secret, &device_id)
                        .map(Got::Server),
                    Found::Gone => Ok(Got::NoSecret { gone: true }),
                    Found::Unreadable => Ok(Got::NoSecret { gone: false }),
                };
                Some(CodeRead {
                    purpose: Purpose::CheckAccount(plan),
                    server: true,
                    result,
                })
            }
            Job::Keep(secret) => {
                self.keep(secret);
                None
            }
            Job::Leave {
                leave: Leave { server, id, secret },
                device_id,
                next,
            } => {
                // A sign-in that came too late never had its secret kept.
                let kept = secret.is_none();
                let secret = secret.or_else(|| match self.secret() {
                    Found::Secret(secret) => Some(secret),
                    Found::Gone | Found::Unreadable => None,
                });
                match next {
                    Some(next) => self.keep(next),
                    None if kept => self.forget(),
                    None => {}
                }
                if let Some(secret) = secret {
                    match self.ask_about(&server, Kind::Leave, &id, &secret, &device_id) {
                        Ok(answer) => {
                            tracing::info!(verdict = ?answer.verdict, "signed out of the account")
                        }
                        Err(problem) => tracing::info!(?problem, "could not sign out of the account"),
                    }
                }
                None
            }
            Job::Forget => {
                self.forget();
                None
            }
        }
    }

    fn secret(&mut self) -> Found {
        if let Some(secret) = &self.secret {
            return Found::Secret(secret.clone());
        }
        let Some(secrets) = &self.secrets else {
            return Found::Unreadable;
        };
        match secrets.get(ACCOUNT_SECRET) {
            Ok(Some(text)) => match Secret::from_hex(&Zeroizing::new(text)) {
                Some(secret) => {
                    self.secret = Some(secret.clone());
                    Found::Secret(secret)
                }
                None => Found::Gone,
            },
            Ok(None) if secrets.lasts() => Found::Gone,
            Ok(None) => Found::Unreadable,
            Err(e) => {
                tracing::warn!("could not read the account's secret from the keystore: {e}");
                Found::Unreadable
            }
        }
    }

    fn keep(&mut self, secret: Secret) {
        if let Some(secrets) = &self.secrets
            && let Err(e) = secrets.set(ACCOUNT_SECRET, &secret.to_hex())
        {
            tracing::warn!("could not keep the account's secret in the keystore: {e}");
        }
        // For this run it is here all the same.
        self.secret = Some(secret);
    }

    fn forget(&mut self) {
        self.secret = None;
        if let Some(secrets) = &self.secrets
            && let Err(e) = secrets.delete(ACCOUNT_SECRET)
        {
            tracing::warn!("could not forget the account's secret: {e}");
        }
    }

    /// The code in the keystore, as the server takes it.
    fn kept_code(&self) -> Option<ShownCode> {
        let text = self.secrets.as_ref()?.get(CODE_SECRET).ok()??;
        Code::parse(&Zeroizing::new(text)).map(|code| ShownCode::of(&code))
    }

    /// Asks the server about accounts: a POST whose answer must be signed by a
    /// server key and repeat the nonce and this install's id.
    fn ask(&mut self, ask: AccountAsk) -> Result<Got, check::Problem> {
        let AccountAsk {
            server,
            mut request,
            secret,
            kept_code,
            device_id,
        } = ask;
        let secret = match secret.map_or_else(|| self.secret(), Found::Secret) {
            Found::Secret(secret) => secret,
            Found::Gone => return Ok(Got::NoSecret { gone: true }),
            Found::Unreadable => return Ok(Got::NoSecret { gone: false }),
        };
        if kept_code {
            request.take_code(self.kept_code());
        }
        let nonce = pro_server::new_nonce();
        let body = request.body(&secret, &device_id, &nonce, &self.device);
        let url = account::endpoint(&server, request.path());
        let answer = super::post(&url, body.as_bytes(), account::MAX_ANSWER_BYTES)?;
        account::verify_answer(&answer, &server.keys, &nonce, &device_id)
            .map(Got::Account)
            .map_err(super::not_accepted)
    }

    /// `/v1/check` and `/v1/leave` for the account `id`.
    fn ask_about(
        &self,
        server: &Server,
        kind: Kind,
        id: &AccountId,
        secret: &Secret,
        device_id: &str,
    ) -> Result<pro_server::Answer, check::Problem> {
        let nonce = pro_server::new_nonce();
        let body = account::check_body(id, secret, device_id, &nonce, &self.device);
        let url = pro_server::endpoint(&server.url, kind);
        let answer = super::post(&url, body.as_bytes(), pro_server::MAX_ANSWER_BYTES)?;
        let expected = pro_server::Expected {
            nonce: &nonce,
            hash: &id.to_hex(),
            device: device_id,
        };
        pro_server::verify_answer(&answer, &server.keys, &expected).map_err(super::not_accepted)
    }
}

/// Who makes accounts at `server`: a plain GET of its public status, with
/// nothing about the person. `None`: it knows no accounts.
fn who_makes_accounts(server: &Server) -> Result<Option<SignUp>, check::Problem> {
    let url = account::endpoint(server, account::STATUS_PATH);
    let status = super::get(&url, pro_server::MAX_ANSWER_BYTES)?;
    Ok(account::sign_up(&status))
}

// ---- on the actor --------------------------------------------------------------------------------

/// Accounts as the actor holds them, beside what is kept.
#[derive(Debug, Default)]
pub(super) struct Accounts {
    /// A check of the account is running.
    checking: Option<Plan>,
    pub(super) acts: Acts,
    /// The commands that wait for the acts, by number.
    waiting: Vec<(u64, CommandId)>,
}

impl Pro {
    /// The account's status, in builds that use accounts.
    pub(super) fn account_status(&self) -> Option<rules::AccountStatus> {
        if !self.codes() {
            return None;
        }
        let checking = self.accounts.checking.is_some();
        rules::status(&self.kept, self.clock.now_ms(), checking)
    }

    /// `snapshot` with what it says about accounts.
    pub(super) fn with_accounts(&self, snapshot: ProSnapshot) -> ProSnapshot {
        let acts = &self.accounts.acts;
        let this_device = self.kept.device_id.as_deref();
        ProSnapshot {
            accounts: self.codes(),
            account: self.account_status().map(pro_account),
            account_task: acts.doing().and_then(account_task),
            account_error: acts.error().map(account_error),
            account_wait_ms: acts.wait_ms(),
            account_devices: acts
                .devices()
                .map(|devices| devices.iter().map(|d| account_device(d, this_device)).collect()),
            sign_up: acts.sign_up().map(|sign_up| match sign_up {
                SignUp::Open => Makes::Open,
                SignUp::WithCode => Makes::WithCode,
                SignUp::Closed => Makes::Closed,
            }),
            ..snapshot
        }
    }

    // ---- the account's checks ----------------------------------------------------------------------

    /// When the account's status changes or a retry is due.
    pub(super) fn next_account_wake(&self, now_ms: i64) -> Option<i64> {
        rules::next_wake(&self.kept, now_ms).filter(|_| self.accounts.checking.is_none())
    }

    /// Starts a check of the account for `plan`, unless one runs.
    pub(super) fn check_account(&mut self, plan: Plan) {
        if plan == Plan::Nothing || self.accounts.checking.is_some() || !self.codes() {
            return;
        }
        let asks = rules::asks(&self.kept, plan);
        let id = self.kept.account.as_ref().map(|account| account.id.as_str());
        let job = match (asks, id.and_then(AccountId::from_hex)) {
            (Asks::Server(server), Some(id)) => CodeJob::Account(Job::Check {
                plan,
                server,
                id,
                device_id: check::device_id(&mut self.kept),
            }),
            // Without anything to ask with, nothing is asked.
            (Asks::Server(_), None) => return,
            (Asks::List, _) => CodeJob::Read {
                purpose: Purpose::CheckAccount(plan),
                server: None,
            },
        };
        self.accounts.checking = Some(plan);
        self.changed();
        if !self.send(job) {
            self.on_account_check(CodeRead {
                purpose: Purpose::CheckAccount(plan),
                server: false,
                result: Err(check::Problem::Offline),
            });
        }
    }

    /// A check of the account has its answer.
    pub(super) fn on_account_check(&mut self, read: CodeRead) {
        let Purpose::CheckAccount(plan) = read.purpose else {
            return;
        };
        if self.accounts.checking != Some(plan) {
            return;
        }
        self.accounts.checking = None;
        let now = self.clock.now_ms();
        let follow = if let Ok(Got::NoSecret { gone }) = read.result {
            rules::no_secret(&mut self.kept, gone, now);
            Plan::Nothing
        } else {
            rules::apply(&mut self.kept, plan, read.fetched(), now)
        };
        self.let_code_go(now);
        self.save();
        self.changed();
        match (&read.result, follow) {
            // The list just read answers a check that has no server to ask.
            (Ok(Got::List(list)), Plan::Check) if rules::asks(&self.kept, Plan::Check) == Asks::List => {
                rules::apply(&mut self.kept, Plan::Check, Fetched::List(list), now);
                self.save();
            }
            _ => self.check_account(follow),
        }
    }

    /// Once the account's Pro works, the code kept here goes: out of the
    /// keystore, and off the server if this device is signed in with it.
    pub(super) fn let_code_go(&mut self, now_ms: i64) {
        let leave = self.signed_in_ask(Kind::Leave);
        if rules::let_code_go(&mut self.kept, now_ms).is_none() {
            return;
        }
        if let Some(ask) = leave {
            self.send(CodeJob::Leave(ask));
        }
        self.send(CodeJob::Forget);
        self.checking = None;
        self.recalling = None;
        self.sign_in_refused = None;
        self.code_needed = false;
        self.save();
    }

    // ---- what the person does ----------------------------------------------------------------------

    /// Sign In… was opened.
    pub(crate) fn look_for_accounts(&mut self, id: CommandId) -> Result<Option<CodeRead>, String> {
        self.act(id, |acts, kept, _| Ok(acts.look_up(kept)))
    }

    /// Sign In.
    pub(crate) fn sign_in_account(
        &mut self,
        id: CommandId,
        name: &str,
        password: Password,
        instead_of: Option<String>,
    ) -> Result<Option<CodeRead>, String> {
        self.act(id, |acts, kept, now| {
            acts.sign_in(kept, name, Pass::Word(password), instead_of, now)
        })
    }

    /// Make an Account.
    pub(crate) fn make_account(
        &mut self,
        id: CommandId,
        name: &str,
        password: Password,
        code: Option<&str>,
    ) -> Result<Option<CodeRead>, String> {
        self.act(id, |acts, kept, now| {
            acts.make(kept, name, Pass::Word(password), code, now)
        })
    }

    /// Change Password….
    pub(crate) fn change_account_password(
        &mut self,
        id: CommandId,
        current: Password,
        new: Password,
    ) -> Result<Option<CodeRead>, String> {
        self.act(id, |acts, kept, _| {
            acts.change_password(kept, Pass::Word(current), Pass::Word(new))
        })
    }

    /// The account's devices.
    pub(crate) fn load_account_devices(&mut self, id: CommandId) -> Result<Option<CodeRead>, String> {
        self.act(id, |acts, kept, _| acts.load_devices(kept))
    }

    /// Signs one of them out, or all but this one.
    pub(crate) fn sign_out_account_devices(
        &mut self,
        id: CommandId,
        device: Option<String>,
    ) -> Result<Option<CodeRead>, String> {
        if device.is_some() && device == self.kept.device_id {
            return self.leave_account();
        }
        self.act(id, |acts, kept, _| acts.sign_out(kept, device))
    }

    /// Delete Account….
    pub(crate) fn delete_account(
        &mut self,
        id: CommandId,
        password: Password,
    ) -> Result<Option<CodeRead>, String> {
        self.act(id, |acts, kept, _| acts.delete(kept, Pass::Word(password)))
    }

    /// Enter Code while signed in: joins the code to the account. `None` when
    /// this device isn't signed in to one.
    pub(super) fn join_code(&mut self, id: CommandId, code: &Code) -> Option<Option<CodeRead>> {
        self.act(id, |acts, kept, _| acts.join(kept, code)).ok()
    }

    /// Sign Out: forgets the account here, and tells the server this device
    /// leaves it, so that its place is free. (When the server can't be reached
    /// the place stays taken until another device or the owner signs it out.)
    pub(crate) fn leave_account(&mut self) -> Result<Option<CodeRead>, String> {
        self.takes_accounts()?;
        let leave = self.accounts.acts.leave(&mut self.kept);
        let job = match leave.map_err(refusal_text)? {
            Some(leave) => Job::Leave {
                leave,
                device_id: check::device_id(&mut self.kept),
                next: None,
            },
            None => Job::Forget,
        };
        self.send(CodeJob::Account(job));
        self.accounts.checking = None;
        self.save();
        self.changed();
        Ok(None)
    }

    /// The person read why it failed.
    pub(crate) fn forget_account_error(&mut self) {
        self.accounts.acts.forget_error();
        self.changed();
    }

    fn takes_accounts(&self) -> Result<(), String> {
        if self.codes() {
            Ok(())
        } else {
            Err(IN_A_STORE.into())
        }
    }

    /// Starts what the person does, and asks the first thing it needs.
    fn act(
        &mut self,
        id: CommandId,
        start: impl FnOnce(&mut Acts, &check::Kept, i64) -> Result<Option<u64>, Refusal>,
    ) -> Result<Option<CodeRead>, String> {
        self.takes_accounts()?;
        let now = self.clock.now_ms();
        self.changed();
        let started = start(&mut self.accounts.acts, &self.kept, now).map_err(refusal_text)?;
        Ok(started.and_then(|number| {
            self.accounts.waiting.push((number, id));
            self.ask_act(number)
        }))
    }

    /// Asks what the act with this number needs next. Returns an answer to take
    /// at once when nobody can be asked.
    fn ask_act(&mut self, number: u64) -> Option<CodeRead> {
        let device_id = check::device_id(&mut self.kept);
        let act = self.accounts.acts.act(number)?;
        let ask = match (act.asks(), act.request()) {
            (Asks::List, _) => Ask::List,
            (Asks::Server(server), None) => Ask::Status(server),
            (Asks::Server(server), Some(request)) => Ask::Request(Box::new(AccountAsk {
                server,
                request: request.clone(),
                secret: act.secret().cloned(),
                kept_code: act.wants_kept_code(),
                device_id,
            })),
        };
        let server = !matches!(ask, Ask::List);
        self.save();
        let sent = self.send(CodeJob::Account(Job::Act { number, ask }));
        (!sent).then_some(CodeRead {
            purpose: Purpose::Act(number),
            server,
            result: Err(check::Problem::Offline),
        })
    }

    /// The act with this number has an answer. For one that failed, returns the
    /// command to fail and why.
    pub(super) fn on_act(&mut self, number: u64, read: CodeRead) -> Option<(CommandId, String)> {
        let now = self.clock.now_ms();
        let (acts, kept) = (&mut self.accounts.acts, &mut self.kept);
        let next = match &read.result {
            Ok(Got::NoSecret { gone }) => acts.take_no_secret(kept, number, *gone, now),
            Ok(Got::List(list)) => acts.take(kept, number, Told::List(list), now),
            Ok(Got::Account(answer)) => acts.take(kept, number, Told::Answer(answer), now),
            Ok(Got::Status(sign_up)) => acts.take(kept, number, Told::Status(*sign_up), now),
            // Neither is an answer to an act.
            Ok(Got::Server(_) | Got::Code(_)) => {
                acts.take(kept, number, Told::Failed(check::Problem::Unavailable), now)
            }
            Err(problem) if read.server => acts.take(kept, number, Told::ServerFailed(*problem), now),
            Err(problem) => acts.take(kept, number, Told::Failed(*problem), now),
        };
        self.changed();
        match next {
            Next::Nothing => None,
            Next::Ask => {
                let read = self.ask_act(number)?;
                self.on_read(read)
            }
            Next::Over(over) => {
                let at = self.accounts.waiting.iter().position(|(n, _)| *n == number)?;
                let (_, id) = self.accounts.waiting.remove(at);
                self.act_over(id, *over, now)
            }
        }
    }

    /// Does what is left after an act.
    fn act_over(&mut self, id: CommandId, over: Over, now_ms: i64) -> Option<(CommandId, String)> {
        let job = match (over.leave, over.keep) {
            (Some(leave), next) => Some(Job::Leave {
                leave,
                device_id: check::device_id(&mut self.kept),
                next,
            }),
            (None, Some(secret)) => Some(Job::Keep(secret)),
            (None, None) => over.forget.then_some(Job::Forget),
        };
        if let Some(job) = job {
            self.send(CodeJob::Account(job));
        }
        self.let_code_go(now_ms);
        self.save();
        match over.joined {
            None => over.failed.map(|failed| (id, failed_text(failed).into())),
            Some((_, Joined::Yes)) => {
                self.refused = None;
                None
            }
            // The code is entered for this device alone.
            Some((code, Joined::EnterHere)) => {
                self.generation += 1;
                self.entering = Some(Entering {
                    id,
                    entry: check::Entry::enter(&self.kept, code),
                    generation: self.generation,
                });
                let read = self.ask_entry()?;
                self.on_read(read)
            }
            Some((_, Joined::Refused(error))) => {
                let error = entry_error(error);
                self.refused = Some(Refused { error, devices: None });
                Some((id, super::code_error_text(error).into()))
            }
        }
    }
}

fn account_device(device: &Device, this_device: Option<&str>) -> AccountDevice {
    AccountDevice {
        id: device.device.clone(),
        platform: device.platform.clone(),
        os: device.os.clone(),
        model: device.model.clone(),
        app: device.app.clone(),
        first_ms: device.first_ms,
        last_ms: device.last_ms,
        this_device: this_device == Some(device.device.as_str()),
    }
}

/// What the apps say is being done. (Enter Code says itself that it runs,
/// `ProSnapshot::entering`.)
fn account_task(doing: Doing) -> Option<AccountTask> {
    match doing {
        Doing::LookingUp => Some(AccountTask::LookingUp),
        Doing::SigningIn => Some(AccountTask::SigningIn),
        Doing::Making => Some(AccountTask::Making),
        Doing::ChangingPassword => Some(AccountTask::ChangingPassword),
        Doing::LoadingDevices => Some(AccountTask::LoadingDevices),
        Doing::SigningOut => Some(AccountTask::SigningOut),
        Doing::Deleting => Some(AccountTask::Deleting),
        Doing::Joining => None,
    }
}

fn pro_account(status: rules::AccountStatus) -> ProAccount {
    ProAccount {
        name: status.name,
        state: match status.state {
            rules::AccountState::On => AccountState::On,
            rules::AccountState::NoPro => AccountState::NoPro,
            rules::AccountState::Checking => AccountState::Checking,
            rules::AccountState::Unchecked => AccountState::Unchecked,
            rules::AccountState::Paused => AccountState::Paused,
            rules::AccountState::Expired => AccountState::Expired,
            rules::AccountState::SignedOut => AccountState::SignedOut,
        },
        checked_at_ms: status.checked_ms,
        until_ms: status.until_ms,
        problem: status.problem.map(problem),
        expires_ms: status.expires_ms,
        devices: status.devices,
        limit: status.limit,
        from_code: status.from_code,
        temporary_password: status.temporary_password,
    }
}

fn account_error(error: rules::AccountError) -> AccountError {
    match error {
        rules::AccountError::Name => AccountError::Name,
        rules::AccountError::Password => AccountError::Password,
        rules::AccountError::Wrong => AccountError::Wrong,
        rules::AccountError::Taken => AccountError::Taken,
        rules::AccountError::Closed => AccountError::Closed,
        rules::AccountError::CodeNeeded => AccountError::CodeNeeded,
        rules::AccountError::CodeInvalid => AccountError::CodeInvalid,
        rules::AccountError::CodeTaken => AccountError::CodeTaken,
        rules::AccountError::Limit => AccountError::Limit,
        rules::AccountError::Blocked => AccountError::Blocked,
        rules::AccountError::TooManyTries => AccountError::TooManyTries,
        rules::AccountError::Full => AccountError::Full,
        rules::AccountError::NoServer => AccountError::NoServer,
        rules::AccountError::Offline => AccountError::Offline,
        rules::AccountError::Unavailable => AccountError::Unavailable,
        rules::AccountError::Invalid => AccountError::Invalid,
    }
}

fn refusal_text(refusal: Refusal) -> String {
    match refusal {
        Refusal::Error(error) => account_error_text(error).into(),
        Refusal::NotSignedIn => "this device is not signed in to an account".into(),
    }
}

fn failed_text(failed: Failed) -> &'static str {
    match failed {
        Failed::Error(error) => account_error_text(error),
        Failed::SignedOut => "this device is signed out of the account",
    }
}

/// Why it wasn't done, for `CommandFailed` (the apps word `account_error`
/// themselves).
fn account_error_text(error: rules::AccountError) -> &'static str {
    match error {
        rules::AccountError::Name => "this cannot be an account's name",
        rules::AccountError::Password => "this password is too short, or too long",
        rules::AccountError::Wrong => "the name or the password is wrong",
        rules::AccountError::Taken => "another account has this name",
        rules::AccountError::Closed => "only the seller makes accounts",
        rules::AccountError::CodeNeeded => "an account is made only with a code",
        rules::AccountError::CodeInvalid => "this code cannot be used for an account",
        rules::AccountError::CodeTaken => "this code belongs to another account",
        rules::AccountError::Limit => "the account is signed in on as many devices as it allows",
        rules::AccountError::Blocked => "this account cannot sign in now",
        rules::AccountError::TooManyTries => "there were too many tries: wait before the next one",
        rules::AccountError::Full => "no new accounts can be made now",
        rules::AccountError::NoServer => "there is no Pro server with accounts",
        rules::AccountError::Offline => "the Pro server could not be reached",
        rules::AccountError::Unavailable => "the Pro server is not available",
        rules::AccountError::Invalid => "the Pro server's answer could not be verified",
    }
}
