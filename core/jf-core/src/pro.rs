//! Jellyfesh Pro (ADR-0021, ADR-0032): where it comes from, the Pro code
//! and its checks, and the `Pro` slice.
//!
//! Sources, strongest first: a Pro Preview build (`JF_PRO_PREVIEW=1` when
//! the core was built), an active store entitlement the app reported, a code
//! the person entered. A code is accepted only when the owner's signed list
//! lists it, and checked again at every launch while the list's switch is on
//! (`jf_licence::check` holds the rules, which Jellyfesh Web shares). The
//! list is read by a thread of its own, so start-up never waits for it.
//!
//! What the check needs is kept in `<data>/pro-code.json`: the code's hash
//! and last group, never the code. The code itself goes to the keystore
//! entry [`CODE_SECRET`], where the core keeps the other secrets.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use crossbeam_channel::{Sender, unbounded};
use jf_licence::check::{self, Fetched, Kept, Plan};
use jf_licence::codes::Code;
use jf_licence::list::List;
use jf_licence::{PublicKey, list};
use jf_plugin_host::SecretStore;

use crate::actor::Msg;
use crate::types::{
    CodeError, CodeProblem, CodeState, CommandId, Distribution, ProClock, ProCodeStatus, ProConfig,
    ProSnapshot, ProSource, Store, StoreEntitlement,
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
    /// Read the list for `purpose`.
    Read(Purpose),
    /// Keep the code entered with the other secrets.
    Store(Code),
    /// Forget it.
    Forget,
}

/// Why the list is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Purpose {
    /// A check (or a read of the switch) of the code kept.
    Check(Plan),
    /// Enter Code, the entry `generation`.
    Enter(u64),
}

/// The list as the code thread read it.
#[derive(Debug)]
pub(crate) struct CodeRead {
    purpose: Purpose,
    result: Result<List, check::Problem>,
}

/// Starts the thread that reads the list and keeps the code in `secrets`.
pub(crate) fn spawn(
    url: String,
    keys: Vec<PublicKey>,
    secrets: Option<Arc<dyn SecretStore>>,
    tx: Sender<Msg>,
) -> std::io::Result<Sender<CodeJob>> {
    let (jobs, rx) = unbounded::<CodeJob>();
    std::thread::Builder::new()
        .name("jf-pro-codes".into())
        .spawn(move || {
            for job in rx {
                match job {
                    CodeJob::Read(purpose) => {
                        let result = read_list(&url, &keys);
                        if tx.send(Msg::ProCode(CodeRead { purpose, result })).is_err() {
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
            generation: 0,
            code_error: None,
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

    /// Asks the code thread to read the list for `purpose`; without the
    /// thread, the list counts as not reached.
    fn read(&mut self, purpose: Purpose) -> Option<CodeRead> {
        let sent = self
            .jobs
            .as_ref()
            .is_some_and(|jobs| jobs.send(CodeJob::Read(purpose)).is_ok());
        if sent {
            None
        } else {
            Some(CodeRead {
                purpose,
                result: Err(check::Problem::Offline),
            })
        }
    }

    /// Starts a check for `plan` unless one runs; returns an answer to apply
    /// at once when the list cannot be read at all.
    fn start_check(&mut self, plan: Plan) -> Option<CodeRead> {
        if plan == Plan::Nothing || self.checking.is_some() || !self.codes() {
            return None;
        }
        self.checking = Some(plan);
        self.changed();
        self.read(Purpose::Check(plan))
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
        self.entering = Some(Entering { id, code, generation });
        self.code_error = None;
        Ok(self.read(Purpose::Enter(generation)))
    }

    /// The list the code thread read. For a refused code, returns the
    /// command to fail and why.
    pub(crate) fn on_read(&mut self, read: CodeRead) -> Option<(CommandId, String)> {
        let now = self.clock.now_ms();
        let fetched = match &read.result {
            Ok(list) => Fetched::List(list),
            Err(problem) => Fetched::Failed(*problem),
        };
        match read.purpose {
            Purpose::Check(plan) => {
                if self.checking != Some(plan) {
                    return None;
                }
                self.checking = None;
                check::apply(&mut self.kept, plan, fetched, now);
                self.save();
                self.changed();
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
                        if let Some(jobs) = &self.jobs {
                            let _ = jobs.send(CodeJob::Store(entering.code));
                        }
                        None
                    }
                    Err(error) => {
                        let error = entry_error(error);
                        self.code_error = Some(error);
                        Some((entering.id, code_error_text(error).into()))
                    }
                }
            }
        }
    }

    /// Remove Code: forgets the code, here and in the keystore.
    pub(crate) fn remove_code(&mut self) {
        check::remove(&mut self.kept);
        self.entering = None;
        self.code_error = None;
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
        },
        checked_at_ms: status.checked_ms,
        until_ms: status.until_ms,
        problem: status.problem.map(problem),
        check_at_launch: status.check_at_launch,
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
    }
}
