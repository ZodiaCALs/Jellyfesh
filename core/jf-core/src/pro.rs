//! Jellyfesh Pro (ADR-0021, ADR-0032, ADR-0043): where it comes from, the
//! Pro code and its checks, and the `Pro` slice.
//!
//! Sources, strongest first: a Pro Preview build (`JF_PRO_PREVIEW=1` when
//! the core was built), an active store entitlement the app reported, a code
//! the person entered. A code is accepted only when the owner's signed list
//! lists it, and checked again at every launch while the list's switch is on
//! (`jf_licence::check` holds the rules, which Jellyfesh Web shares).
//!
//! Builds with a Pro server (ADR-0043: `JF_PRO_SERVER_URL` and
//! `JF_PRO_SERVER_KEYS`) ask it instead: Enter Code signs this device in,
//! within the code's device limit, and the launch check asks whether it is
//! still signed in; Remove Code signs it out. The requests carry the code's
//! hash and proof (never the code), this install's random id and the device
//! the app describes ([`crate::DeviceDetails`]); the server's answers are
//! signed and checked against the request. While the switch is off the list
//! is still read, a plain GET, only for the switch.
//!
//! A thread of its own reads the list and talks to the server, so start-up
//! never waits for them. What the check needs is kept in
//! `<data>/pro-code.json`: the code's hash, proof and last group and the
//! install's id, never the code. The code itself goes to the keystore entry
//! [`CODE_SECRET`], where the core keeps the other secrets.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use crossbeam_channel::{Sender, unbounded};
use jf_licence::check::{self, Fetched, Kept, Plan};
use jf_licence::codes::{Code, CodeHash, CodeProof};
use jf_licence::list::List;
use jf_licence::server::{self as pro_server, Answer, Kind};
use jf_licence::{PublicKey, list};
use jf_plugin_host::SecretStore;

use crate::actor::Msg;
use crate::types::{
    CodeError, CodeProblem, CodeState, CommandId, DeviceDetails, Distribution, ProClock, ProCodeStatus,
    ProConfig, ProSnapshot, ProSource, Store, StoreEntitlement,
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
    /// Keep the code entered with the other secrets.
    Store(Code),
    /// Forget it.
    Forget,
}

/// A request to the Pro server about the code: what it asks, and the code's
/// hash and proof with this install's id.
#[derive(Debug, Clone)]
pub(crate) struct ServerAsk {
    kind: Kind,
    hash: CodeHash,
    proof: CodeProof,
    device_id: String,
}

/// The Pro server as the code thread knows it.
#[derive(Debug, Clone)]
pub(crate) struct Server {
    url: String,
    keys: Vec<PublicKey>,
    device: pro_server::Device,
}

impl Server {
    /// The server `config` names, if it has one, with this device as `device`
    /// describes it (the platform the core was built for when the app left
    /// it out).
    pub(crate) fn for_config(config: &ProConfig, device: &DeviceDetails) -> Option<Server> {
        if !config.has_server() {
            return None;
        }
        let device = pro_server::Device {
            platform: device.platform.clone(),
            os: device.os.clone(),
            model: device.model.clone(),
            app: env!("CARGO_PKG_VERSION").to_owned(),
        }
        .tidy(std::env::consts::OS);
        Some(Server {
            url: config.server_url.clone()?,
            keys: config.server_keys.clone(),
            device,
        })
    }
}

/// Why the list is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Purpose {
    /// A check (or a read of the switch) of the code kept.
    Check(Plan),
    /// Enter Code, the entry `generation`.
    Enter(u64),
}

/// What the code thread got: the list, or the server's answer.
#[derive(Debug)]
pub(crate) enum Got {
    List(List),
    Server(Answer),
}

/// The list or the server's answer as the code thread got it.
#[derive(Debug)]
pub(crate) struct CodeRead {
    purpose: Purpose,
    result: Result<Got, check::Problem>,
}

/// Starts the thread that reads the list, talks to the Pro server (when the
/// build has one) and keeps the code in `secrets`.
pub(crate) fn spawn(
    url: String,
    keys: Vec<PublicKey>,
    server: Option<Server>,
    secrets: Option<Arc<dyn SecretStore>>,
    tx: Sender<Msg>,
) -> std::io::Result<Sender<CodeJob>> {
    let (jobs, rx) = unbounded::<CodeJob>();
    std::thread::Builder::new()
        .name("jf-pro-codes".into())
        .spawn(move || {
            for job in rx {
                match job {
                    CodeJob::Read { purpose, server: ask } => {
                        let result = match (&server, ask) {
                            (Some(server), Some(ask)) => ask_server(server, &ask).map(Got::Server),
                            _ => read_list(&url, &keys).map(Got::List),
                        };
                        if tx.send(Msg::ProCode(CodeRead { purpose, result })).is_err() {
                            return;
                        }
                    }
                    CodeJob::Leave(ask) => {
                        if let Some(server) = &server {
                            match ask_server(server, &ask) {
                                Ok(answer) => {
                                    tracing::info!(verdict = ?answer.verdict, "signed out of the Pro server")
                                }
                                Err(problem) => {
                                    tracing::info!(?problem, "could not sign out of the Pro server")
                                }
                            }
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
    let mut response = crate::sources::http_agent().get(url).call().map_err(|e| {
        tracing::info!(%e, "could not reach the Pro code list");
        check::Problem::Offline
    })?;
    let status = response.status().as_u16();
    if !(200..300).contains(&status) {
        tracing::info!(status, "the Pro code list answered without the list");
        return Err(check::Problem::Unavailable);
    }
    let body = response
        .body_mut()
        .with_config()
        .limit(list::MAX_LIST_BYTES as u64)
        .read_to_vec()
        .map_err(|e| match e {
            ureq::Error::BodyExceedsLimit(_) => check::Problem::Invalid,
            e => {
                tracing::info!(%e, "the Pro code list was cut off");
                check::Problem::Offline
            }
        })?;
    list::verify(&body, keys).map_err(|e| {
        tracing::warn!(%e, "the Pro code list was not accepted");
        check::Problem::from(e)
    })
}

/// Asks the Pro server (ADR-0043): a POST of the code's hash and proof,
/// this install's id, a fresh nonce and the device; the answer must be signed
/// by a server key and repeat the nonce, hash and id.
fn ask_server(server: &Server, ask: &ServerAsk) -> Result<Answer, check::Problem> {
    let nonce = pro_server::new_nonce();
    let body = pro_server::request_body(&ask.hash, &ask.proof, &ask.device_id, &nonce, &server.device);
    let url = pro_server::endpoint(&server.url, ask.kind);
    let mut response = crate::sources::http_agent()
        .post(&url)
        .header("content-type", "application/json")
        .send(body.as_bytes())
        .map_err(|e| {
            tracing::info!(%e, "could not reach the Pro server");
            check::Problem::Offline
        })?;
    let status = response.status().as_u16();
    if status != 200 {
        tracing::info!(status, "the Pro server answered without an answer");
        return Err(check::Problem::Unavailable);
    }
    let body = response
        .body_mut()
        .with_config()
        .limit(pro_server::MAX_ANSWER_BYTES as u64)
        .read_to_vec()
        .map_err(|e| match e {
            ureq::Error::BodyExceedsLimit(_) => check::Problem::Invalid,
            e => {
                tracing::info!(%e, "the Pro server's answer was cut off");
                check::Problem::Offline
            }
        })?;
    let hash = ask.hash.to_hex();
    pro_server::verify_answer(
        &body,
        &server.keys,
        &pro_server::Expected {
            nonce: &nonce,
            hash: &hash,
            device: &ask.device_id,
        },
    )
    .map_err(|e| {
        tracing::warn!(%e, "the Pro server's answer was not accepted");
        check::Problem::from(e)
    })
}

/// Enter Code while it reads the list.
#[derive(Debug)]
struct Entering {
    id: CommandId,
    code: Code,
    generation: u64,
}

/// Pro as the actor holds it.
#[derive(Debug)]
pub(crate) struct Pro {
    preview: bool,
    distribution: Distribution,
    clock: ProClock,
    /// This build signs devices in with a Pro server (ADR-0043).
    server: bool,
    /// What each store said last.
    entitlements: BTreeMap<StoreKey, bool>,
    /// The code's hash, the last answer and the switch, as kept.
    kept: Kept,
    /// Where `kept` is saved, when the session is.
    file: Option<PathBuf>,
    /// The code thread, when it runs.
    jobs: Option<Sender<CodeJob>>,
    /// A check of the kept code is running.
    checking: Option<Plan>,
    entering: Option<Entering>,
    generation: u64,
    code_error: Option<CodeError>,
    /// With `code_error` Limit: the devices the code is signed in on.
    devices_in_use: Option<u32>,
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
        let kept = std::fs::read(&file)
            .ok()
            .and_then(|bytes| {
                serde_json::from_slice::<Kept>(&bytes)
                    .map_err(|e| tracing::warn!("{}: {e}", file.display()))
                    .ok()
            })
            .unwrap_or_default();
        let mut pro = Pro {
            preview: config.preview,
            distribution,
            clock: config.clock.clone(),
            server: config.has_server(),
            entitlements: BTreeMap::new(),
            kept,
            file: persist.then_some(file),
            jobs,
            checking: None,
            entering: None,
            generation: 0,
            code_error: None,
            devices_in_use: None,
            version: 1,
        };
        // In a build with a server, a code counts only while this device is signed in with it:
        // one kept without a proof (entered in a build without one) is entered again.
        if pro.server
            && let Some(code) = pro.kept.code.as_mut()
            && code.proof.is_none()
            && !code.signed_out
        {
            code.signed_out = true;
            pro.save();
        }
        pro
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
        match self.code_status() {
            Some(status) if status.active => ProSource::Code {
                suffix: status.suffix,
            },
            _ => ProSource::None,
        }
    }

    /// The `Pro` slice.
    pub(crate) fn snapshot(&self) -> ProSnapshot {
        ProSnapshot {
            version: self.version,
            active: self.active(),
            source: self.source(),
            preview: self.preview,
            stores: self.store().into_iter().collect(),
            codes: self.codes(),
            code: self.code_status().map(code_status),
            entering: self.entering.is_some(),
            code_error: self.code_error,
            devices_in_use: self
                .devices_in_use
                .filter(|_| self.code_error == Some(CodeError::Limit)),
            signs_in: self.server && self.codes(),
        }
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

    /// Asks the code thread to read the list, or ask the server, for
    /// `purpose`; without the thread, neither counts as reached.
    fn read(&mut self, purpose: Purpose, server: Option<ServerAsk>) -> Option<CodeRead> {
        let sent = self
            .jobs
            .as_ref()
            .is_some_and(|jobs| jobs.send(CodeJob::Read { purpose, server }).is_ok());
        if sent {
            None
        } else {
            Some(CodeRead {
                purpose,
                result: Err(check::Problem::Offline),
            })
        }
    }

    /// The request to the server about the kept code, in builds with one.
    fn server_ask(&self, kind: Kind) -> Option<ServerAsk> {
        if !self.server {
            return None;
        }
        let code = self.kept.code.as_ref()?;
        Some(ServerAsk {
            kind,
            hash: CodeHash::from_hex(&code.hash)?,
            proof: CodeProof::from_hex(code.proof.as_deref()?)?,
            device_id: self.kept.device_id.clone()?,
        })
    }

    /// Starts a check for `plan` unless one runs: a check goes to the server
    /// in builds with one, a read of the switch always to the list. Returns
    /// an answer to apply at once when neither can be asked.
    fn start_check(&mut self, plan: Plan) -> Option<CodeRead> {
        if plan == Plan::Nothing || self.checking.is_some() || !self.codes() {
            return None;
        }
        let server = match plan {
            // Without anything to ask with, nothing is asked (Pro::new marks such a code to be
            // entered again).
            Plan::Check if self.server => Some(self.server_ask(Kind::Check)?),
            _ => None,
        };
        self.checking = Some(plan);
        self.changed();
        self.read(Purpose::Check(plan), server)
    }

    /// The launch check (ADR-0032 §3): in the background, never waited for.
    pub(crate) fn launch(&mut self) -> Option<CodeRead> {
        let plan = check::at_launch(&self.kept, self.clock.now_ms());
        self.start_check(plan)
    }

    /// Check Again.
    pub(crate) fn check_now(&mut self) -> Result<Option<CodeRead>, &'static str> {
        if !self.codes() {
            return Err(
                "codes are not used in this edition of Jellyfesh: Jellyfesh Pro comes from its store",
            );
        }
        match check::on_request(&self.kept) {
            Plan::Nothing => Err("there is no code to check"),
            plan => Ok(self.start_check(plan)),
        }
    }

    /// The network came back: a check that failed is tried again.
    pub(crate) fn network_back(&mut self) -> Option<CodeRead> {
        let plan = check::network_back(&self.kept);
        self.start_check(plan)
    }

    /// How long until [`Pro::wake`] is due: the grace period's end or a
    /// retry, at most an hour away.
    pub(crate) fn next_wake(&self) -> Option<Duration> {
        if self.checking.is_some() || !self.codes() {
            return None;
        }
        let now = self.clock.now_ms();
        let wake = check::next_wake(&self.kept, now)?;
        let left = Duration::from_millis(u64::try_from(wake.saturating_sub(now)).unwrap_or(0));
        Some(left.min(LONGEST_WAIT))
    }

    /// A wake: the status may have moved on (the grace period ended), and a
    /// retry may be due.
    pub(crate) fn wake(&mut self) -> Option<CodeRead> {
        self.changed();
        let plan = check::at_wake(&self.kept, self.clock.now_ms());
        self.start_check(plan)
    }

    /// Enter Code: checks the text and asks for the list. A text that is not
    /// a code is refused at once.
    pub(crate) fn enter(&mut self, id: CommandId, text: &str) -> Result<Option<CodeRead>, String> {
        if !self.codes() {
            return Err(
                "codes are not used in this edition of Jellyfesh: Jellyfesh Pro comes from its store".into(),
            );
        }
        self.changed();
        let Some(code) = Code::parse(text) else {
            self.entering = None;
            self.code_error = Some(CodeError::Malformed);
            return Err(code_error_text(CodeError::Malformed).into());
        };
        self.generation += 1;
        let generation = self.generation;
        let server = self.server.then(|| {
            let device_id = check::device_id(&mut self.kept);
            self.save();
            ServerAsk {
                kind: Kind::Activate,
                hash: code.hash(),
                proof: code.proof(),
                device_id,
            }
        });
        self.entering = Some(Entering { id, code, generation });
        self.code_error = None;
        self.devices_in_use = None;
        Ok(self.read(Purpose::Enter(generation), server))
    }

    /// What the code thread got. For a refused code, returns the command to
    /// fail and why.
    pub(crate) fn on_read(&mut self, read: CodeRead) -> Option<(CommandId, String)> {
        let now = self.clock.now_ms();
        let fetched = match &read.result {
            Ok(Got::List(list)) => Fetched::List(list),
            Ok(Got::Server(answer)) => Fetched::Server(answer),
            Err(problem) => Fetched::Failed(*problem),
        };
        match read.purpose {
            Purpose::Check(plan) => {
                if self.checking != Some(plan) {
                    return None;
                }
                self.checking = None;
                let follow = check::apply(&mut self.kept, plan, fetched, now);
                self.save();
                self.changed();
                // The switch is on again: check now. Without a server the list just read
                // answers; with one, the server is asked.
                if follow == Plan::Check {
                    match &read.result {
                        Ok(Got::List(list)) if !self.server => {
                            check::apply(&mut self.kept, Plan::Check, Fetched::List(list), now);
                            self.save();
                        }
                        _ => {
                            if let Some(read) = self.start_check(Plan::Check) {
                                return self.on_read(read);
                            }
                        }
                    }
                }
                None
            }
            Purpose::Enter(generation) => {
                let entering = self.entering.take_if(|e| e.generation == generation)?;
                self.changed();
                let result = check::enter(&mut self.kept, &entering.code, fetched, now);
                self.save();
                match result {
                    Ok(()) => {
                        self.code_error = None;
                        self.devices_in_use = None;
                        if let Some(jobs) = &self.jobs {
                            let _ = jobs.send(CodeJob::Store(entering.code));
                        }
                        None
                    }
                    Err(error) => {
                        let error = entry_error(error);
                        self.code_error = Some(error);
                        self.devices_in_use = match &read.result {
                            Ok(Got::Server(answer)) if error == CodeError::Limit => Some(answer.devices),
                            _ => None,
                        };
                        Some((entering.id, code_error_text(error).into()))
                    }
                }
            }
        }
    }

    /// Remove Code: forgets the code, here and in the keystore; in builds
    /// with a server, tells it this device leaves the code, so its place in
    /// the device limit is free (when it can't be reached, the owner can sign
    /// the device out).
    pub(crate) fn remove_code(&mut self) {
        if let Some(ask) = self.server_ask(Kind::Leave)
            && !self.kept.code.as_ref().is_some_and(|code| code.signed_out)
            && let Some(jobs) = &self.jobs
        {
            let _ = jobs.send(CodeJob::Leave(ask));
        }
        check::remove(&mut self.kept);
        self.entering = None;
        self.code_error = None;
        self.devices_in_use = None;
        self.checking = None;
        self.save();
        self.changed();
        if let Some(jobs) = &self.jobs {
            let _ = jobs.send(CodeJob::Forget);
        }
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
    }
}
