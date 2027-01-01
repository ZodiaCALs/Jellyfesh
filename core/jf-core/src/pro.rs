//! Jellyfesh Pro (ADR-0021, ADR-0032, ADR-0043, ADR-0054): where it comes
//! from, the Pro code and its checks, and the `Pro` slice. Accounts
//! (ADR-0057) are in [`accounts`].
//!
//! Sources, strongest first: a Pro Preview build (`JF_PRO_PREVIEW=1` when
//! the core was built), an active store entitlement the app reported, the
//! account this device is signed in to, a code the person entered. A code is
//! accepted only when the owner's signed list lists it, and checked again at
//! every launch while the list's switch is on (`jf_licence::check` holds the
//! rules, which Jellyfesh Web shares).
//!
//! The list may name a Pro server (ADR-0054; `JF_PRO_SERVER_URL` and
//! `JF_PRO_SERVER_KEYS` build one in, for as long as no list names one). A
//! device signed in with it asks it instead (ADR-0043): Enter Code signs this
//! device in, within the code's device limit, and the launch check asks
//! whether it is still signed in; Remove Code signs it out. The requests carry
//! the code's hash and proof (never the code), this install's random id and
//! the device the app describes ([`crate::DeviceDetails`]); the server's
//! answers are signed and checked against the request. While the switch is off
//! the list is still read, a plain GET, only for the switch. A device whose
//! code was entered before there was a server hears of it from the list and
//! offers to sign in ([`ProSignIn`]); until the person does, nothing is sent.
//!
//! A thread of its own reads the list and talks to the server, so start-up
//! never waits for them. What the check needs is kept in
//! `<data>/pro-code.json`: the code's hash, proof and last group, the server
//! the list named and the install's id, never the code. The code itself goes
//! to the keystore entry [`CODE_SECRET`], where the core keeps the other
//! secrets.

mod accounts;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use crossbeam_channel::{Sender, unbounded};
use jf_licence::check::{self, Asks, Fetched, Kept, Plan};
use jf_licence::codes::{Code, CodeHash, CodeProof};
use jf_licence::list::List;
use jf_licence::server::{self as pro_server, Answer, Kind, Server};
use jf_licence::{PublicKey, list};
use jf_plugin_host::SecretStore;

use crate::actor::Msg;
use crate::secrets::Selection;
use crate::types::{
    CodeError, CodeProblem, CodeState, CommandId, DeviceDetails, Distribution, ProClock, ProCodeStatus,
    ProConfig, ProSignIn, ProSnapshot, ProSource, Store, StoreEntitlement,
};

/// The keystore entry of the code entered. Plugin secrets are
/// `jellyfesh/<plugin-id>/<name>` and plugin ids never start with `~`, so no
/// plugin can name it.
pub(crate) const CODE_SECRET: &str = "jellyfesh/~pro-code";
/// The longest the actor sleeps before it looks at the code's status again
/// (a computer asleep does not count down a timer).
const LONGEST_WAIT: Duration = Duration::from_secs(60 * 60);

/// Whether this build is a Pro Preview build: only `JF_PRO_PREVIEW=1`
/// counts (the release workflow sends `0` when it is off).
pub fn preview_build() -> bool {
    option_env!("JF_PRO_PREVIEW") == Some("1")
}

/// The product id a store sells Pro as.
fn product(store: Store) -> &'static str {
    match store {
        Store::GooglePlay => "pro",
        Store::AppStore | Store::MicrosoftStore => "org.jellyfesh.pro",
    }
}

/// What the code thread does.
pub(crate) enum CodeJob {
    /// Read the list for `purpose`, or ask the Pro server when `server` says
    /// what.
    Read {
        purpose: Purpose,
        server: Option<ServerAsk>,
    },
    /// Tell the Pro server this device leaves the code (Remove Code); the
    /// answer only goes to the log.
    Leave(ServerAsk),
    /// Read the code kept with the other secrets, to sign this device in
    /// with it.
    Recall(u64),
    /// Keep the code entered with the other secrets.
    Store(Code),
    /// Forget it.
    Forget,
    /// What the person does with accounts, and the account's checks.
    Account(accounts::Job),
}

/// A request to the Pro server about the code: whom and what it asks, and
/// the code's hash and proof with this install's id.
#[derive(Debug, Clone)]
pub(crate) struct ServerAsk {
    server: Server,
    kind: Kind,
    hash: CodeHash,
    proof: CodeProof,
    device_id: String,
}

/// This device as the Pro server is told about it: what `device` describes
/// (the platform the core was built for when the app left it out).
pub(crate) fn described(device: &DeviceDetails) -> pro_server::Device {
    pro_server::Device {
        platform: device.platform.clone(),
        os: device.os.clone(),
        model: device.model.clone(),
        app: env!("CARGO_PKG_VERSION").to_owned(),
    }
    .tidy(std::env::consts::OS)
}

/// Why the list is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Purpose {
    /// A check (or a read of the list) for the code kept.
    Check(Plan),
    /// Enter Code or Sign In This Device, the entry `generation`.
    Enter(u64),
    /// The code kept, for Sign In This Device `generation`.
    Recall(u64),
    /// A check (or a read of the list) for the account.
    CheckAccount(Plan),
    /// What the person does with accounts, the act with this number.
    Act(u64),
}

/// What the code thread got: the list, the server's answer, or the code kept
/// with the other secrets (if it is there).
#[derive(Debug)]
pub(crate) enum Got {
    List(List),
    Server(Answer),
    Code(Option<Code>),
    /// The server's answer about accounts.
    Account(jf_licence::account::Answer),
    /// Who makes accounts, if the server knows any.
    Status(Option<jf_licence::account::SignUp>),
    /// Nothing was asked: this device's secret for the account is not in the
    /// keystore any more (`gone`), or can't be read now.
    NoSecret {
        gone: bool,
    },
}

/// The list, the server's answer or the code as the code thread got it.
#[derive(Debug)]
pub(crate) struct CodeRead {
    purpose: Purpose,
    /// The server was asked, not the list.
    server: bool,
    result: Result<Got, check::Problem>,
}

impl CodeRead {
    /// What it means to the rules.
    fn fetched(&self) -> Fetched<'_> {
        match &self.result {
            Ok(Got::List(list)) => Fetched::List(list),
            Ok(Got::Server(answer)) => Fetched::Server(answer),
            // None of them is an answer to a check: whoever asks for them takes them as they are.
            Ok(Got::Code(_) | Got::Account(_) | Got::Status(_) | Got::NoSecret { .. }) => {
                Fetched::Failed(check::Problem::Unavailable)
            }
            Err(problem) if self.server => Fetched::ServerFailed(*problem),
            Err(problem) => Fetched::Failed(*problem),
        }
    }
}

/// Starts the thread that reads the list, talks to the Pro server about this
/// `device` and keeps the code in `secrets`.
pub(crate) fn spawn(
    url: String,
    keys: Vec<PublicKey>,
    device: pro_server::Device,
    secrets: Option<Arc<Selection>>,
    tx: Sender<Msg>,
) -> std::io::Result<Sender<CodeJob>> {
    let (jobs, rx) = unbounded::<CodeJob>();
    std::thread::Builder::new()
        .name("jf-pro-codes".into())
        .spawn(move || {
            let mut accounts = accounts::Keeper::new(device.clone(), secrets.clone());
            for job in rx {
                match job {
                    CodeJob::Account(job) => {
                        let list = || read_list(&url, &keys).map(Got::List);
                        if let Some(read) = accounts.run(job, list)
                            && tx.send(Msg::ProCode(read)).is_err()
                        {
                            return;
                        }
                    }
                    CodeJob::Read { purpose, server } => {
                        let result = match &server {
                            Some(ask) => ask_server(ask, &device).map(Got::Server),
                            None => read_list(&url, &keys).map(Got::List),
                        };
                        let read = CodeRead {
                            purpose,
                            server: server.is_some(),
                            result,
                        };
                        if tx.send(Msg::ProCode(read)).is_err() {
                            return;
                        }
                    }
                    CodeJob::Leave(ask) => match ask_server(&ask, &device) {
                        Ok(answer) => {
                            tracing::info!(verdict = ?answer.verdict, "signed out of the Pro server")
                        }
                        Err(problem) => {
                            tracing::info!(?problem, "could not sign out of the Pro server")
                        }
                    },
                    CodeJob::Recall(generation) => {
                        let code = secrets.as_ref().and_then(|secrets| {
                            secrets
                                .get(CODE_SECRET)
                                .map_err(|e| {
                                    tracing::warn!("could not read the Pro code from the keystore: {e}")
                                })
                                .ok()
                                .flatten()
                        });
                        let read = CodeRead {
                            purpose: Purpose::Recall(generation),
                            server: false,
                            result: Ok(Got::Code(code.as_deref().and_then(Code::parse))),
                        };
                        if tx.send(Msg::ProCode(read)).is_err() {
                            return;
                        }
                    }
                    CodeJob::Store(code) => {
                        if let Some(secrets) = &secrets
                            && let Err(e) = secrets.set(CODE_SECRET, code.as_str())
                        {
                            tracing::warn!("could not keep the Pro code in the keystore: {e}");
                        }
                    }
                    CodeJob::Forget => {
                        if let Some(secrets) = &secrets
                            && let Err(e) = secrets.delete(CODE_SECRET)
                        {
                            tracing::warn!("could not forget the Pro code: {e}");
                        }
                    }
                }
            }
        })?;
    Ok(jobs)
}

/// Reads and verifies the list: a plain GET of a public file, carrying no
/// code and no identifier.
fn read_list(url: &str, keys: &[PublicKey]) -> Result<List, check::Problem> {
    let body = get(url, list::MAX_LIST_BYTES)?;
    list::verify_from(url, &body, keys).map_err(|e| {
        tracing::warn!(%e, "the Pro code list was not accepted");
        check::Problem::from(e)
    })
}

/// Asks the Pro server (ADR-0043): a POST of the code's hash and proof,
/// this install's id, a fresh nonce and the device; the answer must be signed
/// by a server key and repeat the nonce, hash and id.
fn ask_server(ask: &ServerAsk, device: &pro_server::Device) -> Result<Answer, check::Problem> {
    let nonce = pro_server::new_nonce();
    let body = pro_server::request_body(&ask.hash, &ask.proof, &ask.device_id, &nonce, device);
    let url = pro_server::endpoint(&ask.server.url, ask.kind);
    let body = post(&url, body.as_bytes(), pro_server::MAX_ANSWER_BYTES)?;
    let hash = ask.hash.to_hex();
    pro_server::verify_answer(
        &body,
        &ask.server.keys,
        &pro_server::Expected {
            nonce: &nonce,
            hash: &hash,
            device: &ask.device_id,
        },
    )
    .map_err(not_accepted)
}

/// A GET of something public: the list, or the Pro server's status.
fn get(url: &str, limit: usize) -> Result<Vec<u8>, check::Problem> {
    let response = url::Url::parse(url)
        .map_err(|e| e.to_string())
        .and_then(|url| crate::sources::http_get(&url, &[]));
    body_of(response, limit, |status| (200..300).contains(&status))
}

/// A POST to the Pro server.
fn post(url: &str, body: &[u8], limit: usize) -> Result<Vec<u8>, check::Problem> {
    let response = url::Url::parse(url)
        .map_err(|e| e.to_string())
        .and_then(|url| crate::sources::http_post_json(&url, body));
    body_of(response, limit, |status| status == 200)
}

/// The body of an answer whose status is `fine`, or what its absence means.
/// Nothing of it is logged but the status: an address or a body may say who
/// asked.
fn body_of(
    response: Result<ureq::http::Response<ureq::Body>, String>,
    limit: usize,
    fine: impl Fn(u16) -> bool,
) -> Result<Vec<u8>, check::Problem> {
    let mut response = response.map_err(|e| {
        tracing::info!(%e, "could not reach the Pro code list or the Pro server");
        check::Problem::Offline
    })?;
    let status = response.status().as_u16();
    if !fine(status) {
        tracing::info!(status, "the Pro code list or the Pro server gave no answer");
        return Err(check::Problem::Unavailable);
    }
    response
        .body_mut()
        .with_config()
        .limit(limit as u64)
        .read_to_vec()
        .map_err(|e| match e {
            ureq::Error::BodyExceedsLimit(_) => check::Problem::Invalid,
            e => {
                tracing::info!(%e, "the Pro code list or the Pro server's answer was cut off");
                check::Problem::Offline
            }
        })
}

/// An answer of the Pro server that didn't verify.
fn not_accepted(error: pro_server::AnswerError) -> check::Problem {
    tracing::warn!(%error, "the Pro server's answer was not accepted");
    check::Problem::from(error)
}

/// Enter Code or Sign In This Device while it waits for its answers.
#[derive(Debug)]
struct Entering {
    id: CommandId,
    entry: check::Entry,
    generation: u64,
}

/// Why a code was refused, and with `Limit` on how many devices it is signed
/// in.
#[derive(Debug, Clone, Copy)]
struct Refused {
    error: CodeError,
    devices: Option<u32>,
}

/// Pro as the actor holds it.
#[derive(Debug)]
pub(crate) struct Pro {
    preview: bool,
    distribution: Distribution,
    clock: ProClock,
    /// What each store said last.
    entitlements: BTreeMap<StoreKey, bool>,
    /// The code's hash, the last answer, the switch and the server, as kept.
    kept: Kept,
    /// Where `kept` is saved, when the session is.
    file: Option<PathBuf>,
    /// The code thread, when it runs.
    jobs: Option<Sender<CodeJob>>,
    /// A check of the kept code is running.
    checking: Option<Plan>,
    entering: Option<Entering>,
    /// Sign In This Device waits for the code from the keystore.
    recalling: Option<(CommandId, u64)>,
    generation: u64,
    /// Why Enter Code refused the last code.
    refused: Option<Refused>,
    /// Why Sign In This Device didn't.
    sign_in_refused: Option<Refused>,
    /// The code isn't in the keystore: the person enters it again.
    code_needed: bool,
    accounts: accounts::Accounts,
    version: u64,
}

/// `Store` as a map key.
type StoreKey = u8;

fn store_key(store: Store) -> StoreKey {
    match store {
        Store::AppStore => 0,
        Store::MicrosoftStore => 1,
        Store::GooglePlay => 2,
    }
}

impl Pro {
    /// Pro for this build, with what was kept about a code in `file`.
    pub(crate) fn new(
        config: &ProConfig,
        distribution: Distribution,
        file: PathBuf,
        persist: bool,
        jobs: Option<Sender<CodeJob>>,
    ) -> Pro {
        let mut kept = std::fs::read(&file)
            .ok()
            .and_then(|bytes| {
                serde_json::from_slice::<Kept>(&bytes)
                    .map_err(|e| tracing::warn!("{}: {e}", file.display()))
                    .ok()
            })
            .unwrap_or_default();
        kept.built_in = pro_server::built_in(config.server_url.as_deref(), &config.server_keys);
        Pro {
            preview: config.preview,
            distribution,
            clock: config.clock.clone(),
            entitlements: BTreeMap::new(),
            kept,
            file: persist.then_some(file),
            jobs,
            checking: None,
            entering: None,
            recalling: None,
            generation: 0,
            refused: None,
            sign_in_refused: None,
            code_needed: false,
            accounts: accounts::Accounts::default(),
            version: 1,
        }
    }

    /// Whether codes work in this build (not in App Store and Google Play
    /// builds, which sell Pro only through their store).
    pub(crate) fn codes(&self) -> bool {
        !matches!(
            self.distribution,
            Distribution::AppStore | Distribution::GooglePlay
        )
    }

    /// The store this build sells Pro in, if any.
    fn store(&self) -> Option<Store> {
        self.distribution.store()
    }

    /// Whether Pro features work now.
    pub(crate) fn active(&self) -> bool {
        !matches!(self.source(), ProSource::None)
    }

    fn code_status(&self) -> Option<check::CodeStatus> {
        if !self.codes() {
            return None;
        }
        check::status(&self.kept, self.clock.now_ms(), self.checking.is_some())
    }

    fn source(&self) -> ProSource {
        if self.preview {
            return ProSource::Preview;
        }
        if let Some(store) = self.store()
            && self.entitlements.get(&store_key(store)) == Some(&true)
        {
            return ProSource::Store { store };
        }
        if let Some(account) = self.account_status().filter(|status| status.active) {
            return ProSource::Account { name: account.name };
        }
        match self.code_status() {
            Some(status) if status.active => ProSource::Code {
                suffix: status.suffix,
            },
            _ => ProSource::None,
        }
    }

    /// The `Pro` slice.
    pub(crate) fn snapshot(&self) -> ProSnapshot {
        let status = self.code_status();
        self.with_accounts(ProSnapshot {
            version: self.version,
            active: self.active(),
            source: self.source(),
            preview: self.preview,
            stores: self.store().into_iter().collect(),
            codes: self.codes(),
            sign_in: status
                .as_ref()
                .and_then(|status| status.sign_in)
                .and_then(|offer| self.sign_in_offer(offer)),
            code: status.map(code_status),
            entering: self.accounts.acts.joining()
                || self.entering.as_ref().is_some_and(|e| !e.entry.is_sign_in()),
            code_error: self.refused.map(|refused| refused.error),
            devices_in_use: self.refused.and_then(|refused| refused.devices),
            signs_in: self.codes() && check::server(&self.kept).is_some(),
            // What follows is the accounts' (`with_accounts`).
            accounts: false,
            account: None,
            account_task: None,
            account_error: None,
            account_wait_ms: None,
            account_devices: None,
            sign_up: None,
        })
    }

    /// The offer to sign this device in, unless Pro comes from somewhere the
    /// code isn't needed for.
    fn sign_in_offer(&self, offer: check::Offer) -> Option<ProSignIn> {
        if matches!(
            self.source(),
            ProSource::Preview | ProSource::Store { .. } | ProSource::Account { .. }
        ) {
            return None;
        }
        Some(ProSignIn {
            until_ms: offer.until_ms,
            needed: offer.needed,
            prompt: offer.prompt,
            signing_in: self.recalling.is_some()
                || self.entering.as_ref().is_some_and(|e| e.entry.is_sign_in()),
            error: self.sign_in_refused.map(|refused| refused.error),
            devices_in_use: self.sign_in_refused.and_then(|refused| refused.devices),
            code_needed: self.code_needed,
        })
    }

    fn changed(&mut self) {
        self.version += 1;
    }

    /// Saves what is kept about the code.
    fn save(&self) {
        let Some(file) = &self.file else { return };
        match serde_json::to_vec(&self.kept) {
            Ok(json) => {
                if let Err(e) = crate::sources::write_atomic(file, &json) {
                    tracing::warn!("could not save the Pro code's state: {e}");
                }
            }
            Err(e) => tracing::warn!("could not save the Pro code's state: {e}"),
        }
    }

    /// Gives the code thread `job`. Returns whether it runs.
    fn send(&self, job: CodeJob) -> bool {
        self.jobs.as_ref().is_some_and(|jobs| jobs.send(job).is_ok())
    }

    /// Asks the code thread to read the list, or ask the server, for
    /// `purpose`; without the thread, neither counts as reached.
    fn read(&mut self, purpose: Purpose, server: Option<ServerAsk>) -> Option<CodeRead> {
        let asks_server = server.is_some();
        if self.send(CodeJob::Read { purpose, server }) {
            None
        } else {
            Some(CodeRead {
                purpose,
                server: asks_server,
                result: Err(check::Problem::Offline),
            })
        }
    }

    /// The request to the server this device is signed in with about the kept
    /// code.
    fn signed_in_ask(&self, kind: Kind) -> Option<ServerAsk> {
        let Asks::Server(server) = check::asks(&self.kept, Plan::Check) else {
            return None;
        };
        let code = self.kept.code.as_ref()?;
        Some(ServerAsk {
            server,
            kind,
            hash: CodeHash::from_hex(&code.hash)?,
            proof: CodeProof::from_hex(code.proof.as_deref()?)?,
            device_id: self.kept.device_id.clone()?,
        })
    }

    /// Starts a check for `plan` unless one runs: a check goes to the server
    /// when this device is signed in with one, everything else to the list.
    /// Returns an answer to apply at once when neither can be asked.
    fn start_check(&mut self, plan: Plan) -> Option<CodeRead> {
        if plan == Plan::Nothing || self.checking.is_some() || !self.codes() {
            return None;
        }
        let server = match check::asks(&self.kept, plan) {
            // Without anything to ask with, nothing is asked.
            Asks::Server(_) => Some(self.signed_in_ask(Kind::Check)?),
            Asks::List => None,
        };
        self.checking = Some(plan);
        self.changed();
        self.read(Purpose::Check(plan), server)
    }

    /// Asks what Enter Code or Sign In This Device needs next: the server to
    /// sign this device in, or the list.
    fn ask_entry(&mut self) -> Option<CodeRead> {
        let entering = self.entering.as_ref()?;
        let purpose = Purpose::Enter(entering.generation);
        let server = match entering.entry.asks() {
            Asks::List => None,
            Asks::Server(server) => {
                let (hash, proof) = (entering.entry.code().hash(), entering.entry.code().proof());
                let device_id = check::device_id(&mut self.kept);
                self.save();
                Some(ServerAsk {
                    server,
                    kind: Kind::Activate,
                    hash,
                    proof,
                    device_id,
                })
            }
        };
        self.read(purpose, server)
    }

    /// The launch check (ADR-0032 §3): in the background, never waited for.
    /// The account's is beside it (ADR-0057 §6).
    pub(crate) fn launch(&mut self) -> Option<CodeRead> {
        let now = self.clock.now_ms();
        self.check_account(check::account::at_launch(&self.kept, now));
        self.start_check(check::at_launch(&self.kept, now))
    }

    /// Check Again.
    pub(crate) fn check_now(&mut self) -> Result<Option<CodeRead>, &'static str> {
        if !self.codes() {
            return Err(
                "codes are not used in this edition of Jellyfesh: Jellyfesh Pro comes from its store",
            );
        }
        let account = check::account::on_request(&self.kept);
        let code = check::on_request(&self.kept);
        if account == Plan::Nothing && code == Plan::Nothing {
            return Err("there is no code to check");
        }
        self.check_account(account);
        Ok(self.start_check(code))
    }

    /// The network came back: a check that failed is tried again.
    pub(crate) fn network_back(&mut self) -> Option<CodeRead> {
        self.check_account(check::account::network_back(&self.kept));
        self.start_check(check::network_back(&self.kept))
    }

    /// How long until [`Pro::wake`] is due: the grace period's end or a
    /// retry, at most an hour away.
    pub(crate) fn next_wake(&self) -> Option<Duration> {
        if !self.codes() {
            return None;
        }
        let now = self.clock.now_ms();
        let code = check::next_wake(&self.kept, now).filter(|_| self.checking.is_none());
        let account = self.next_account_wake(now);
        let wake = code.into_iter().chain(account).min()?;
        let left = Duration::from_millis(u64::try_from(wake.saturating_sub(now)).unwrap_or(0));
        Some(left.min(LONGEST_WAIT))
    }

    /// A wake: the status may have moved on (the grace period ended), and a
    /// retry may be due.
    pub(crate) fn wake(&mut self) -> Option<CodeRead> {
        self.changed();
        let now = self.clock.now_ms();
        self.check_account(check::account::at_wake(&self.kept, now));
        self.start_check(check::at_wake(&self.kept, now))
    }

    /// Enter Code: checks the text and asks the server to sign this device
    /// in, or for the list while no server is known. A text that is not a
    /// code is refused at once.
    pub(crate) fn enter(&mut self, id: CommandId, text: &str) -> Result<Option<CodeRead>, String> {
        if !self.codes() {
            return Err(
                "codes are not used in this edition of Jellyfesh: Jellyfesh Pro comes from its store".into(),
            );
        }
        self.changed();
        let Some(code) = Code::parse(text) else {
            self.entering = None;
            self.refused = Some(Refused {
                error: CodeError::Malformed,
                devices: None,
            });
            return Err(code_error_text(CodeError::Malformed).into());
        };
        if let Some(read) = self.join_code(id, &code) {
            self.refused = None;
            return Ok(read);
        }
        self.generation += 1;
        self.entering = Some(Entering {
            id,
            entry: check::Entry::enter(&self.kept, code),
            generation: self.generation,
        });
        self.recalling = None;
        self.refused = None;
        Ok(self.ask_entry())
    }

    /// Sign In This Device (ADR-0054 §2): reads the code from the keystore,
    /// then asks the server to sign this device in with it.
    pub(crate) fn sign_in(&mut self, id: CommandId) -> Result<Option<CodeRead>, String> {
        if self.snapshot().sign_in.is_none() {
            return Err("there is no Pro server to sign this device in with".into());
        }
        if self.recalling.is_some() || self.entering.is_some() {
            return Ok(None);
        }
        self.changed();
        self.generation += 1;
        let generation = self.generation;
        self.recalling = Some((id, generation));
        self.sign_in_refused = None;
        self.code_needed = false;
        let sent = self
            .jobs
            .as_ref()
            .is_some_and(|jobs| jobs.send(CodeJob::Recall(generation)).is_ok());
        Ok((!sent).then_some(CodeRead {
            purpose: Purpose::Recall(generation),
            server: false,
            result: Ok(Got::Code(None)),
        }))
    }

    /// Not Now: the offer was seen.
    pub(crate) fn put_off_sign_in(&mut self) {
        check::put_off(&mut self.kept);
        self.save();
        self.changed();
    }

    /// What the code thread got. For a refused code, returns the command to
    /// fail and why.
    pub(crate) fn on_read(&mut self, read: CodeRead) -> Option<(CommandId, String)> {
        let now = self.clock.now_ms();
        match read.purpose {
            Purpose::CheckAccount(_) => {
                self.on_account_check(read);
                None
            }
            Purpose::Act(number) => self.on_act(number, read),
            Purpose::Check(plan) => {
                if self.checking != Some(plan) {
                    return None;
                }
                self.checking = None;
                let follow = check::apply(&mut self.kept, plan, read.fetched(), now);
                self.save();
                self.changed();
                match (&read.result, follow) {
                    // The list just read answers a check that asks the list.
                    (Ok(Got::List(list)), Plan::Check)
                        if check::asks(&self.kept, Plan::Check) == Asks::List =>
                    {
                        check::apply(&mut self.kept, Plan::Check, Fetched::List(list), now);
                        self.save();
                        None
                    }
                    _ => {
                        let read = self.start_check(follow)?;
                        self.on_read(read)
                    }
                }
            }
            Purpose::Recall(generation) => {
                let (id, _) = self.recalling.take_if(|(_, waits)| *waits == generation)?;
                self.changed();
                let code = match read.result {
                    Ok(Got::Code(code)) => code,
                    _ => None,
                };
                let Some(entry) = code.and_then(|code| check::Entry::sign_in(&self.kept, code)) else {
                    self.code_needed = true;
                    return Some((id, "the code is not in the keystore: enter it again".into()));
                };
                self.entering = Some(Entering {
                    id,
                    entry,
                    generation,
                });
                let read = self.ask_entry()?;
                self.on_read(read)
            }
            Purpose::Enter(generation) => {
                let mut entering = self.entering.take_if(|e| e.generation == generation)?;
                self.changed();
                let result = entering.entry.answered(&mut self.kept, read.fetched(), now);
                self.save();
                let Some(result) = result else {
                    self.entering = Some(entering);
                    let read = self.ask_entry()?;
                    return self.on_read(read);
                };
                let refused = result.err().map(|error| {
                    let error = entry_error(error);
                    Refused {
                        error,
                        devices: match &read.result {
                            Ok(Got::Server(answer)) if error == CodeError::Limit => Some(answer.devices),
                            _ => None,
                        },
                    }
                });
                if entering.entry.is_sign_in() {
                    self.sign_in_refused = refused;
                } else {
                    self.refused = refused;
                    if refused.is_none() {
                        self.sign_in_refused = None;
                        self.code_needed = false;
                        self.send(CodeJob::Store(entering.entry.code().clone()));
                        // (An account whose Pro came on meanwhile needs no code.)
                        self.let_code_go(now);
                    }
                }
                refused.map(|refused| (entering.id, code_error_text(refused.error).into()))
            }
        }
    }

    /// Remove Code: forgets the code, here and in the keystore. A device
    /// signed in with the server tells it that it leaves the code, so its place
    /// in the device limit is free (when the server can't be reached, the owner
    /// can sign the device out).
    pub(crate) fn remove_code(&mut self) {
        // A sign-in under way may still succeed there: it is left too, after it.
        let under_way = self.entering.as_ref().and_then(|entering| {
            let Asks::Server(server) = entering.entry.asks() else {
                return None;
            };
            Some(ServerAsk {
                server,
                kind: Kind::Leave,
                hash: entering.entry.code().hash(),
                proof: entering.entry.code().proof(),
                device_id: self.kept.device_id.clone()?,
            })
        });
        for ask in [self.signed_in_ask(Kind::Leave), under_way].into_iter().flatten() {
            self.send(CodeJob::Leave(ask));
        }
        check::remove(&mut self.kept);
        self.entering = None;
        self.recalling = None;
        self.refused = None;
        self.sign_in_refused = None;
        self.code_needed = false;
        self.checking = None;
        self.save();
        self.changed();
        self.send(CodeJob::Forget);
    }

    /// What a store reported. Returns whether anything changed; stores the
    /// build does not sell in, and other products, are ignored.
    pub(crate) fn set_entitlement(&mut self, entitlement: &StoreEntitlement) -> bool {
        if self.store() != Some(entitlement.store) || entitlement.product != product(entitlement.store) {
            tracing::info!(
                store = ?entitlement.store,
                product = %entitlement.product,
                "ignoring an entitlement this build does not sell"
            );
            return false;
        }
        let key = store_key(entitlement.store);
        if self.entitlements.get(&key) == Some(&entitlement.active) {
            return false;
        }
        self.entitlements.insert(key, entitlement.active);
        self.changed();
        true
    }
}

fn code_status(status: check::CodeStatus) -> ProCodeStatus {
    ProCodeStatus {
        suffix: status.suffix,
        state: match status.state {
            check::CodeState::On => CodeState::On,
            check::CodeState::Checking => CodeState::Checking,
            check::CodeState::Unchecked => CodeState::Unchecked,
            check::CodeState::Paused => CodeState::Paused,
            check::CodeState::Removed => CodeState::Removed,
            check::CodeState::Expired => CodeState::Expired,
            check::CodeState::SignedOut => CodeState::SignedOut,
        },
        checked_at_ms: status.checked_ms,
        until_ms: status.until_ms,
        problem: status.problem.map(problem),
        check_at_launch: status.check_at_launch,
        expires_ms: status.expires_ms,
        signed_in: status.signed_in,
    }
}

fn problem(problem: check::Problem) -> CodeProblem {
    match problem {
        check::Problem::Offline => CodeProblem::Offline,
        check::Problem::Unavailable => CodeProblem::Unavailable,
        check::Problem::Invalid => CodeProblem::Invalid,
    }
}

fn entry_error(error: check::EntryError) -> CodeError {
    match error {
        check::EntryError::Malformed => CodeError::Malformed,
        check::EntryError::NotListed => CodeError::NotListed,
        check::EntryError::Offline => CodeError::Offline,
        check::EntryError::Unavailable => CodeError::Unavailable,
        check::EntryError::Invalid => CodeError::Invalid,
        check::EntryError::Limit => CodeError::Limit,
        check::EntryError::Expired => CodeError::Expired,
        check::EntryError::Taken => CodeError::Taken,
    }
}

/// Why a code was refused, for `CommandFailed` (the apps word the
/// `code_error` themselves).
pub(crate) fn code_error_text(error: CodeError) -> &'static str {
    match error {
        CodeError::Malformed => "that does not look like a Jellyfesh code",
        CodeError::NotListed => "this code is not valid",
        CodeError::Offline => "could not check the code: the code list could not be reached",
        CodeError::Unavailable => "could not check the code: the code list is not available",
        CodeError::Invalid => "could not check the code: the code list could not be verified",
        CodeError::Limit => "this code is signed in on as many devices as it allows",
        CodeError::Expired => "this code has expired",
        CodeError::Taken => "this code belongs to another account",
    }
}
