//! The Pro code check's rules (ADR-0032 §3, ADR-0043 §3), shared by the
//! core and by Jellyfesh Web's jf-web: what a device keeps ([`Kept`]), when
//! it asks ([`at_launch`], [`on_request`], [`at_wake`], [`network_back`]),
//! what an answer changes ([`apply`], [`enter`]) and what the apps show
//! ([`status`]). Nothing here does I/O or reads a clock: every rule takes
//! the time it is asked at, in ms since the Unix epoch.
//!
//! An answer is the signed list ([`Fetched::List`]) or, in builds with a Pro
//! server, the server's signed answer ([`Fetched::Server`]): the caller
//! asks the server for Enter Code and checks, and reads the list only to see
//! the switch while it is off.
//!
//! * **Enter Code** keeps a code only if the list lists it and it has not
//!   expired, or the server signed this device in with it. The server
//!   refuses a code signed in on as many devices as it allows.
//! * **At launch, while the switch is on**, the code is checked: listed (or
//!   signed in) keeps Pro on; not listed turns it off ("removed"); signed
//!   out by the owner or by Remove Code elsewhere turns it off until the
//!   code is entered again. When no answer comes or it doesn't verify, the
//!   last answer holds for [`GRACE_MS`] from the last successful check, then
//!   Pro pauses until a check succeeds. While a check has failed it is tried
//!   again when the network comes back and every [`RETRY_MS`].
//! * **A code's expiry** ends it whatever else holds: the grace period
//!   never runs past it, and the switch being off doesn't keep it on.
//! * **While the switch is off** nothing is checked and nothing revoked: the
//!   last answer holds, up to the expiry. The list is read at most once a
//!   day ([`SWITCH_READ_MS`]), only to see the switch and the code's
//!   expiry; a list that says the switch is on again asks for a check at
//!   once (the caller uses the same list, or asks the server).
//! * A list older than the newest one read (a cached copy) counts as not
//!   reached.

use serde::{Deserialize, Serialize};

use crate::codes::{Code, CodeHash};
use crate::list::{List, ListError, Standing};
use crate::server::{Answer, AnswerError, Verdict};

/// One day, in ms.
pub const DAY_MS: i64 = 86_400_000;
/// How long the last answer holds while checks fail.
pub const GRACE_MS: i64 = 14 * DAY_MS;
/// How often the list is read while the switch is off.
pub const SWITCH_READ_MS: i64 = DAY_MS;
/// How often a running app tries again while a check has failed.
pub const RETRY_MS: i64 = 6 * 60 * 60 * 1000;

/// Why a check could not answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Problem {
    /// The list or the server could not be reached: no connection, or no
    /// answer in time.
    Offline,
    /// The server answered without the list or an answer (it doesn't exist,
    /// or an error), or with a list older than the newest read.
    Unavailable,
    /// The list or the answer could not be read or did not verify.
    Invalid,
}

impl From<ListError> for Problem {
    fn from(_: ListError) -> Problem {
        Problem::Invalid
    }
}

impl From<AnswerError> for Problem {
    fn from(_: AnswerError) -> Problem {
        Problem::Invalid
    }
}

/// What asking gave.
#[derive(Debug, Clone, Copy)]
pub enum Fetched<'a> {
    /// The list, verified.
    List(&'a List),
    /// The Pro server's answer, verified against the request.
    Server(&'a Answer),
    Failed(Problem),
}

/// What a device keeps between runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    /// The code entered, and the last answer about it.
    #[serde(default)]
    pub code: Option<KeptCode>,
    /// The controller's switch as the newest list read said it (on until a
    /// list says otherwise).
    #[serde(default = "on")]
    pub check_at_launch: bool,
    /// `updated_ms` of the newest list read.
    #[serde(default)]
    pub newest_list_ms: Option<i64>,
    /// When the list was last read only to see the switch.
    #[serde(default)]
    pub switch_read_ms: Option<i64>,
    /// This install's random id for the Pro server (ADR-0043 §2), made the
    /// first time a code is entered in a build with a server; Remove Code
    /// keeps it.
    #[serde(default)]
    pub device_id: Option<String>,
}

fn on() -> bool {
    true
}

impl Default for Kept {
    fn default() -> Kept {
        Kept {
            code: None,
            check_at_launch: true,
            newest_list_ms: None,
            switch_read_ms: None,
            device_id: None,
        }
    }
}

/// The code a device keeps. The code itself is kept apart, with the other
/// secrets: the check needs only its hash and proof.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeptCode {
    /// [`CodeHash::to_hex`].
    pub hash: String,
    /// The last group, shown as "…-ABCDE".
    pub suffix: String,
    pub entered_ms: i64,
    /// The last answer: the list no longer lists it.
    #[serde(default)]
    pub removed: bool,
    /// When a list or the server last answered for it (the last successful
    /// check).
    pub checked_ms: i64,
    /// Why the last check failed, until one succeeds.
    #[serde(default)]
    pub problem: Option<Problem>,
    /// When a check was last tried.
    #[serde(default)]
    pub attempt_ms: Option<i64>,
    /// The code's proof for the Pro server ([`Code::proof`] as hex), when
    /// it was entered through one.
    #[serde(default)]
    pub proof: Option<String>,
    /// When the code stops working, as the last answer said.
    #[serde(default)]
    pub expires_ms: Option<i64>,
    /// The server said the code has expired (this device's clock may say
    /// otherwise).
    #[serde(default)]
    pub expired: bool,
    /// Entered through the Pro server: this device is signed in with it.
    #[serde(default)]
    pub signed_in: bool,
    /// The server said this device is signed out, or no longer knows it:
    /// Pro is off until the code is entered again.
    #[serde(default)]
    pub signed_out: bool,
}

/// What to ask.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Plan {
    Nothing,
    /// Check the code: against the list, or with the Pro server.
    Check,
    /// Read the list only to see the switch, which is off.
    ReadSwitch,
}

/// Whether the kept code is worth asking about: there is one, and it was
/// not signed out (only Enter Code signs it in again).
fn askable(kept: &Kept) -> bool {
    kept.code.as_ref().is_some_and(|code| !code.signed_out)
}

/// What to do when the app starts.
pub fn at_launch(kept: &Kept, now_ms: i64) -> Plan {
    if !askable(kept) {
        return Plan::Nothing;
    }
    if kept.check_at_launch {
        return Plan::Check;
    }
    match kept.switch_read_ms {
        // A clock that went back counts as due.
        Some(at) if (at..at.saturating_add(SWITCH_READ_MS)).contains(&now_ms) => Plan::Nothing,
        _ => Plan::ReadSwitch,
    }
}

/// Check Again: check now while the switch is on, else read the switch.
pub fn on_request(kept: &Kept) -> Plan {
    if !askable(kept) {
        Plan::Nothing
    } else if kept.check_at_launch {
        Plan::Check
    } else {
        Plan::ReadSwitch
    }
}

/// Whether the last check failed while the switch is on: worth trying again
/// when the network comes back.
pub fn network_back(kept: &Kept) -> Plan {
    match &kept.code {
        Some(code) if kept.check_at_launch && !code.removed && !code.signed_out && code.problem.is_some() => {
            Plan::Check
        }
        _ => Plan::Nothing,
    }
}

/// When the status changes or a retry is due without anything happening:
/// the end of the grace period, the next retry while a check has failed, or
/// the code's expiry.
pub fn next_wake(kept: &Kept, now_ms: i64) -> Option<i64> {
    let code = kept.code.as_ref()?;
    let retry = (network_back(kept) == Plan::Check).then(|| {
        let retry = code
            .attempt_ms
            .filter(|&at| at <= now_ms)
            .map_or(now_ms, |at| at.saturating_add(RETRY_MS));
        let grace_end = code.checked_ms.saturating_add(GRACE_MS);
        if grace_end > now_ms {
            retry.min(grace_end)
        } else {
            retry
        }
    });
    let expiry = code
        .expires_ms
        .filter(|&at| at > now_ms && !code.removed && !code.signed_out && !code.expired);
    match (retry, expiry) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}

/// At a wake ([`next_wake`]): check again when a retry is due.
pub fn at_wake(kept: &Kept, now_ms: i64) -> Plan {
    match &kept.code {
        Some(code) if network_back(kept) == Plan::Check => {
            let due = code
                .attempt_ms
                .is_none_or(|at| now_ms < at || now_ms.saturating_sub(at) >= RETRY_MS);
            if due { Plan::Check } else { Plan::Nothing }
        }
        _ => Plan::Nothing,
    }
}

/// The list `list`, unless it is older than the newest read.
fn usable<'a>(kept: &Kept, list: &'a List) -> Result<&'a List, Problem> {
    if kept.newest_list_ms.is_some_and(|newest| list.updated_ms < newest) {
        Err(Problem::Unavailable)
    } else {
        Ok(list)
    }
}

/// Takes the switch from a server's answer whose list is not older than the
/// newest one read (an older one leaves the switch as the newer list said).
/// The answer itself counts whatever its list's age: it is fresh, made for
/// this request, and the server is where sign-ins are decided.
fn take_answer_switch(kept: &mut Kept, answer: &Answer) {
    if kept.newest_list_ms.is_none_or(|newest| answer.list_ms >= newest) {
        kept.newest_list_ms = Some(answer.list_ms);
        kept.check_at_launch = answer.check_at_launch;
    }
}

/// What asking for `plan` changes. Returns the plan to follow at once: a
/// read of the switch that finds it on again asks for a check (in builds
/// without a server, the caller applies the same list for it).
pub fn apply(kept: &mut Kept, plan: Plan, fetched: Fetched<'_>, now_ms: i64) -> Plan {
    match plan {
        Plan::Nothing => Plan::Nothing,
        Plan::ReadSwitch => {
            kept.switch_read_ms = Some(now_ms);
            match fetched {
                Fetched::Failed(_) => return Plan::Nothing,
                Fetched::List(list) => {
                    let Ok(list) = usable(kept, list) else {
                        return Plan::Nothing;
                    };
                    kept.newest_list_ms = Some(list.updated_ms);
                    kept.check_at_launch = list.check_at_launch;
                    // The expiry, which ends a code whatever the switch says; nothing else.
                    if let Some(code) = kept.code.as_mut()
                        && let Some(hash) = CodeHash::from_hex(&code.hash)
                        && let Some(entry) = list.entry(&hash).filter(|entry| !entry.removed)
                    {
                        code.expires_ms = entry.expires_ms;
                    }
                }
                Fetched::Server(answer) => take_answer_switch(kept, answer),
            }
            if kept.check_at_launch && askable(kept) {
                Plan::Check
            } else {
                Plan::Nothing
            }
        }
        Plan::Check => {
            check(kept, fetched, now_ms);
            Plan::Nothing
        }
    }
}

/// A check's answer.
fn check(kept: &mut Kept, fetched: Fetched<'_>, now_ms: i64) {
    let failed = |kept: &mut Kept, problem| {
        if let Some(code) = kept.code.as_mut() {
            code.problem = Some(problem);
            code.attempt_ms = Some(now_ms);
        }
    };
    match fetched {
        Fetched::Failed(problem) => failed(kept, problem),
        Fetched::List(list) => {
            let list = match usable(kept, list) {
                Ok(list) => list,
                Err(problem) => return failed(kept, problem),
            };
            kept.newest_list_ms = Some(list.updated_ms);
            kept.check_at_launch = list.check_at_launch;
            let Some(code) = kept.code.as_mut() else { return };
            code.attempt_ms = Some(now_ms);
            code.problem = None;
            // Off: nothing is checked and nothing revoked.
            if list.check_at_launch {
                match CodeHash::from_hex(&code.hash).and_then(|hash| list.entry(&hash).copied()) {
                    Some(entry) if !entry.removed => {
                        code.removed = false;
                        code.expires_ms = entry.expires_ms;
                        code.expired = false;
                    }
                    _ => code.removed = true,
                }
                code.checked_ms = now_ms;
            }
        }
        Fetched::Server(answer) => {
            take_answer_switch(kept, answer);
            let check_at_launch = kept.check_at_launch;
            let Some(code) = kept.code.as_mut() else { return };
            code.attempt_ms = Some(now_ms);
            code.problem = None;
            if !check_at_launch {
                return;
            }
            match answer.verdict {
                Verdict::Active => {
                    code.removed = false;
                    code.signed_out = false;
                    code.expired = false;
                    code.signed_in = true;
                    code.expires_ms = answer.expires_ms;
                }
                Verdict::Expired => {
                    code.removed = false;
                    code.expired = true;
                    code.expires_ms = answer.expires_ms.or(code.expires_ms);
                }
                Verdict::NotListed => code.removed = true,
                Verdict::SignedOut | Verdict::Unknown | Verdict::Limit | Verdict::Left => {
                    code.signed_out = true;
                    code.signed_in = false;
                }
            }
            code.checked_ms = now_ms;
        }
    }
}

/// Why Enter Code refused a code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EntryError {
    /// Not a code: "That doesn't look like a Jellyfesh code."
    Malformed,
    /// The list does not list it: "This code isn't valid."
    NotListed,
    /// The list or the server could not be reached.
    Offline,
    /// The server answered without the list or an answer, or with an older
    /// list.
    Unavailable,
    /// The list or the answer could not be read or did not verify.
    Invalid,
    /// The code is signed in on as many devices as it allows (the server's
    /// answer says how many): "This code has reached its device limit
    /// ({count})."
    Limit,
    /// The code's expiry has passed: "This code has expired."
    Expired,
}

impl From<Problem> for EntryError {
    fn from(problem: Problem) -> EntryError {
        match problem {
            Problem::Offline => EntryError::Offline,
            Problem::Unavailable => EntryError::Unavailable,
            Problem::Invalid => EntryError::Invalid,
        }
    }
}

/// Enter Code: keeps `code` if `fetched` lists it (and it has not expired),
/// or the server signed this device in with it. A refused code leaves the
/// code there was as it was.
pub fn enter(kept: &mut Kept, code: &Code, fetched: Fetched<'_>, now_ms: i64) -> Result<(), EntryError> {
    let hash = code.hash();
    let (expires_ms, signed_in) = match fetched {
        Fetched::Failed(problem) => return Err(problem.into()),
        Fetched::List(list) => {
            let list = usable(kept, list)?;
            kept.newest_list_ms = Some(list.updated_ms);
            kept.check_at_launch = list.check_at_launch;
            match list.standing(&hash, now_ms) {
                Standing::NotListed => return Err(EntryError::NotListed),
                Standing::Expired { .. } => return Err(EntryError::Expired),
                Standing::Listed { expires_ms } => (expires_ms, false),
            }
        }
        Fetched::Server(answer) => {
            take_answer_switch(kept, answer);
            match answer.verdict {
                Verdict::Active => (answer.expires_ms, true),
                Verdict::Limit => return Err(EntryError::Limit),
                Verdict::Expired => return Err(EntryError::Expired),
                Verdict::NotListed => return Err(EntryError::NotListed),
                // Not answers to Enter Code.
                Verdict::SignedOut | Verdict::Unknown | Verdict::Left => return Err(EntryError::Unavailable),
            }
        }
    };
    kept.code = Some(KeptCode {
        hash: hash.to_hex(),
        suffix: code.suffix().to_owned(),
        entered_ms: now_ms,
        removed: false,
        checked_ms: now_ms,
        problem: None,
        attempt_ms: Some(now_ms),
        proof: signed_in.then(|| code.proof().to_hex()),
        expires_ms,
        expired: false,
        signed_in,
        signed_out: false,
    });
    Ok(())
}

/// This install's device id, made now if it has none.
pub fn device_id(kept: &mut Kept) -> String {
    kept.device_id
        .get_or_insert_with(crate::server::new_device_id)
        .clone()
}

/// Remove Code. The device id stays.
pub fn remove(kept: &mut Kept) {
    kept.code = None;
}

/// What the apps show about the code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CodeState {
    /// Listed at the last check, or the switch is off: "Pro is on · code
    /// …-ABCDE · checked today".
    On,
    /// A check is running and the code is not On: "Checking your code…".
    Checking,
    /// The last check failed; Pro stays on until `until_ms`.
    Unchecked,
    /// Checks have failed for longer than the grace period: Pro is paused.
    Paused,
    /// The list no longer lists it: "This code was removed, so Pro is off."
    Removed,
    /// Its expiry has passed: "This code expired on {date}, so Pro is off."
    Expired,
    /// The server signed this device out: "This device was signed out of
    /// this code, so Pro is off."
    SignedOut,
}

/// The code's status at a moment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CodeStatus {
    /// The code's last group.
    pub suffix: String,
    pub state: CodeState,
    /// Pro features work from this code.
    pub active: bool,
    /// When a list or the server last answered for it.
    pub checked_ms: i64,
    /// While Unchecked (or Checking after it): when Pro pauses (never after
    /// the expiry).
    pub until_ms: Option<i64>,
    /// While Unchecked or Paused (or Checking after them): why the last check
    /// failed.
    pub problem: Option<Problem>,
    /// The controller's switch, as the newest list read said it.
    pub check_at_launch: bool,
    /// When the code stops working, if it has an expiry.
    pub expires_ms: Option<i64>,
    /// This device is signed in with the Pro server.
    pub signed_in: bool,
}

/// The code's status at `now_ms`, with a check running or not.
pub fn status(kept: &Kept, now_ms: i64, checking: bool) -> Option<CodeStatus> {
    let code = kept.code.as_ref()?;
    let expired = code.expired || code.expires_ms.is_some_and(|at| now_ms >= at);
    let (state, active, until_ms, problem) = if code.removed {
        (CodeState::Removed, false, None, None)
    } else if code.signed_out {
        (CodeState::SignedOut, false, None, None)
    } else if expired {
        (CodeState::Expired, false, None, None)
    } else {
        match code.problem.filter(|_| kept.check_at_launch) {
            None => (CodeState::On, true, None, None),
            Some(problem) => {
                let grace_end = code.checked_ms.saturating_add(GRACE_MS);
                let until = code.expires_ms.map_or(grace_end, |at| at.min(grace_end));
                if now_ms < until {
                    (CodeState::Unchecked, true, Some(until), Some(problem))
                } else {
                    (CodeState::Paused, false, None, Some(problem))
                }
            }
        }
    };
    let state = if checking
        && matches!(
            state,
            CodeState::Unchecked | CodeState::Paused | CodeState::Expired
        ) {
        CodeState::Checking
    } else {
        state
    };
    Some(CodeStatus {
        suffix: code.suffix.clone(),
        state,
        active,
        checked_ms: code.checked_ms,
        until_ms,
        problem,
        check_at_launch: kept.check_at_launch,
        expires_ms: code.expires_ms,
        signed_in: code.signed_in && !code.signed_out,
    })
}
