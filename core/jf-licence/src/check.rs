//! The Pro code check's rules (ADR-0032 §3), shared by the core and by
//! Jellyfesh Web's jf-web: what a device keeps ([`Kept`]), when it reads the
//! list ([`at_launch`], [`on_request`], [`at_wake`], [`network_back`]), what
//! a list it read changes ([`apply`], [`enter`]) and what the apps show
//! ([`status`]). Nothing here does I/O or reads a clock: every rule takes
//! the time it is asked at, in ms since the Unix epoch.
//!
//! * **Enter Code** keeps a code only if the list lists it.
//! * **At launch, while the switch is on**, the list is read and the code
//!   checked: listed keeps Pro on, not listed turns it off ("removed").
//!   When the list can't be read or doesn't verify, the last answer holds
//!   for [`GRACE_MS`] from the last successful check, then Pro pauses until
//!   a check succeeds. While a check has failed it is tried again when the
//!   network comes back and every [`RETRY_MS`].
//! * **While the switch is off** nothing is checked and nothing revoked: the
//!   last answer holds. The list is read at most once a day
//!   ([`SWITCH_READ_MS`]), only to see the switch; a list that says it is
//!   on again is used for the check at once.
//! * A list older than the newest one read (a cached copy) counts as not
//!   reached.

use serde::{Deserialize, Serialize};

use crate::codes::{Code, CodeHash};
use crate::list::{List, ListError};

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
    /// The list could not be reached: no connection, or no answer in time.
    Offline,
    /// The server answered without the list (it doesn't exist, or an error),
    /// or with one older than the newest read.
    Unavailable,
    /// The list could not be read or did not verify.
    Invalid,
}

impl From<ListError> for Problem {
    fn from(_: ListError) -> Problem {
        Problem::Invalid
    }
}

/// What reading the list gave.
#[derive(Debug, Clone, Copy)]
pub enum Fetched<'a> {
    List(&'a List),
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
        }
    }
}

/// The code a device keeps. The code itself is kept apart, with the other
/// secrets: the check needs only its hash.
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
    /// When a list last answered for it (the last successful check).
    pub checked_ms: i64,
    /// Why the last check failed, until one succeeds.
    #[serde(default)]
    pub problem: Option<Problem>,
    /// When a check was last tried.
    #[serde(default)]
    pub attempt_ms: Option<i64>,
}

/// What to read the list for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Plan {
    Nothing,
    /// Read the list and check the code against it.
    Check,
    /// Read the list only to see the switch, which is off.
    ReadSwitch,
}

/// What to do when the app starts.
pub fn at_launch(kept: &Kept, now_ms: i64) -> Plan {
    match &kept.code {
        None => Plan::Nothing,
        Some(_) if kept.check_at_launch => Plan::Check,
        Some(_) => match kept.switch_read_ms {
            // A clock that went back counts as due.
            Some(at) if (at..at.saturating_add(SWITCH_READ_MS)).contains(&now_ms) => Plan::Nothing,
            _ => Plan::ReadSwitch,
        },
    }
}

/// Check Again: check now while the switch is on, else read the switch.
pub fn on_request(kept: &Kept) -> Plan {
    match &kept.code {
        None => Plan::Nothing,
        Some(_) if kept.check_at_launch => Plan::Check,
        Some(_) => Plan::ReadSwitch,
    }
}

/// Whether the last check failed while the switch is on: worth trying again
/// when the network comes back.
pub fn network_back(kept: &Kept) -> Plan {
    match &kept.code {
        Some(code) if kept.check_at_launch && !code.removed && code.problem.is_some() => Plan::Check,
        _ => Plan::Nothing,
    }
}

/// When the status changes or a retry is due without anything happening:
/// the end of the grace period, or the next retry while a check has failed.
pub fn next_wake(kept: &Kept, now_ms: i64) -> Option<i64> {
    let code = kept.code.as_ref()?;
    if network_back(kept) == Plan::Nothing {
        return None;
    }
    let retry = code
        .attempt_ms
        .filter(|&at| at <= now_ms)
        .map_or(now_ms, |at| at.saturating_add(RETRY_MS));
    let grace_end = code.checked_ms.saturating_add(GRACE_MS);
    Some(if grace_end > now_ms {
        retry.min(grace_end)
    } else {
        retry
    })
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

/// The list `fetched`, unless it is older than the newest read.
fn usable<'a>(kept: &Kept, fetched: Fetched<'a>) -> Result<&'a List, Problem> {
    match fetched {
        Fetched::Failed(problem) => Err(problem),
        Fetched::List(list) if kept.newest_list_ms.is_some_and(|newest| list.updated_ms < newest) => {
            Err(Problem::Unavailable)
        }
        Fetched::List(list) => Ok(list),
    }
}

/// What reading the list for `plan` changes.
pub fn apply(kept: &mut Kept, plan: Plan, fetched: Fetched<'_>, now_ms: i64) {
    if plan == Plan::Nothing {
        return;
    }
    if plan == Plan::ReadSwitch {
        kept.switch_read_ms = Some(now_ms);
    }
    match usable(kept, fetched) {
        Err(problem) => {
            if plan == Plan::Check
                && let Some(code) = kept.code.as_mut()
            {
                code.problem = Some(problem);
                code.attempt_ms = Some(now_ms);
            }
        }
        Ok(list) => {
            kept.newest_list_ms = Some(list.updated_ms);
            kept.check_at_launch = list.check_at_launch;
            if let Some(code) = kept.code.as_mut() {
                code.attempt_ms = Some(now_ms);
                code.problem = None;
                // Off: nothing is checked and nothing revoked.
                if list.check_at_launch {
                    code.removed = !CodeHash::from_hex(&code.hash).is_some_and(|hash| list.contains(&hash));
                    code.checked_ms = now_ms;
                }
            }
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
    /// The list could not be reached.
    Offline,
    /// The server answered without the list, or with an older one.
    Unavailable,
    /// The list could not be read or did not verify.
    Invalid,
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

/// Enter Code: keeps `code` if `fetched` lists it. A refused code leaves the
/// code there was as it was.
pub fn enter(kept: &mut Kept, code: &Code, fetched: Fetched<'_>, now_ms: i64) -> Result<(), EntryError> {
    let list = usable(kept, fetched)?;
    kept.newest_list_ms = Some(list.updated_ms);
    kept.check_at_launch = list.check_at_launch;
    let hash = code.hash();
    if !list.contains(&hash) {
        return Err(EntryError::NotListed);
    }
    kept.code = Some(KeptCode {
        hash: hash.to_hex(),
        suffix: code.suffix().to_owned(),
        entered_ms: now_ms,
        removed: false,
        checked_ms: now_ms,
        problem: None,
        attempt_ms: Some(now_ms),
    });
    Ok(())
}

/// Remove Code.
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
}

/// The code's status at a moment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CodeStatus {
    /// The code's last group.
    pub suffix: String,
    pub state: CodeState,
    /// Pro features work from this code.
    pub active: bool,
    /// When a list last answered for it.
    pub checked_ms: i64,
    /// While Unchecked (or Checking after it): when Pro pauses.
    pub until_ms: Option<i64>,
    /// While Unchecked or Paused (or Checking after them): why the last check
    /// failed.
    pub problem: Option<Problem>,
    /// The controller's switch, as the newest list read said it.
    pub check_at_launch: bool,
}

/// The code's status at `now_ms`, with a check running or not.
pub fn status(kept: &Kept, now_ms: i64, checking: bool) -> Option<CodeStatus> {
    let code = kept.code.as_ref()?;
    let (state, active, until_ms, problem) = if code.removed {
        (CodeState::Removed, false, None, None)
    } else {
        match code.problem.filter(|_| kept.check_at_launch) {
            None => (CodeState::On, true, None, None),
            Some(problem) => {
                let until = code.checked_ms.saturating_add(GRACE_MS);
                if now_ms < until {
                    (CodeState::Unchecked, true, Some(until), Some(problem))
                } else {
                    (CodeState::Paused, false, None, Some(problem))
                }
            }
        }
    };
    let state = if checking && matches!(state, CodeState::Unchecked | CodeState::Paused) {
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
    })
}
