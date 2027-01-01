//! The Pro code check's rules (ADR-0032 §3, ADR-0043 §3, ADR-0054 §2),
//! shared by the core and by Jellyfesh Web's jf-web: what a device keeps
//! ([`Kept`]), when it asks ([`at_launch`], [`on_request`], [`at_wake`],
//! [`network_back`]) and whom ([`asks`]), what an answer changes ([`apply`],
//! [`enter`], [`Entry`]) and what the apps show ([`status`]). Nothing here
//! does I/O or reads a clock: every rule takes the time it is asked at, in ms
//! since the Unix epoch.
//!
//! An answer is the signed list ([`Fetched::List`]) or the Pro server's signed
//! answer ([`Fetched::Server`]). The server is the one the newest list names,
//! else the one built into the app ([`server`]). A device signed in with it
//! asks it; any other asks the list.
//!
//! * **Enter Code** signs this device in with the server when one is known
//!   (the app has said beforehand what that sends). When none is, it reads the
//!   list and keeps the code if it is listed and has not expired; if that list
//!   names a server, the code waits, with Pro off, until the person signs this
//!   device in. The server refuses a code signed in on as many devices as it
//!   allows.
//! * **A code entered before there was a server** works on: the app offers
//!   once to sign this device in ([`Offer`]), and Pro pauses [`GRACE_MS`]
//!   after the list first named the server unless it is. Nothing is sent to a
//!   server before the person signs the device in.
//! * **A server that doesn't answer** may have moved, so the list is read to
//!   see ([`Plan::FindServer`]). Another address is asked at once; a server
//!   with other keys knows this device no more, and is offered like the
//!   first; without any, the list decides alone.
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
//!
//! A device signed in to an account (ADR-0057) has rules of its own beside
//! these, in [`account`]. It may keep a code too: the two are checked apart.

pub mod account;

use serde::{Deserialize, Serialize};

use crate::codes::{Code, CodeHash};
use crate::list::{LIST_FORMAT_V2, List, ListError, Standing};
use crate::server::{Answer, AnswerError, Server, Verdict};

/// One day, in ms.
pub const DAY_MS: i64 = 86_400_000;
/// How long the last answer holds while checks fail, and how long a code
/// entered before there was a server works before this device must sign in.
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
    /// The list was asked for and not had.
    Failed(Problem),
    /// The Pro server was asked, and gave no answer that verified.
    ServerFailed(Problem),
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
    /// first time this device signs in with one; Remove Code keeps it.
    #[serde(default)]
    pub device_id: Option<String>,
    /// The Pro server the newest list read names (ADR-0054 §1).
    #[serde(default)]
    pub server: Option<KeptServer>,
    /// The account this device is signed in to, and the last answer about it
    /// (ADR-0057).
    #[serde(default)]
    pub account: Option<account::KeptAccount>,
    /// The Pro server built into the app, which holds while no list names
    /// one: the caller sets it, and it is not kept.
    #[serde(skip)]
    pub built_in: Option<Server>,
}

/// The Pro server a list named, as kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeptServer {
    pub url: String,
    /// `id:hex,id:hex`.
    pub keys: String,
}

impl KeptServer {
    fn of(server: &Server) -> KeptServer {
        let keys: Vec<String> = server.keys.iter().map(crate::public_key_text).collect();
        KeptServer {
            url: server.url.clone(),
            keys: keys.join(","),
        }
    }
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
            server: None,
            account: None,
            built_in: None,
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
    /// The code's proof for the Pro server ([`Code::proof`] as hex), once
    /// this device signed in with one.
    #[serde(default)]
    pub proof: Option<String>,
    /// When the code stops working, as the last answer said.
    #[serde(default)]
    pub expires_ms: Option<i64>,
    /// The server said the code has expired (this device's clock may say
    /// otherwise).
    #[serde(default)]
    pub expired: bool,
    /// This device is signed in with the Pro server.
    #[serde(default)]
    pub signed_in: bool,
    /// The server said this device is signed out, or no longer knows it:
    /// Pro is off until the code is entered again.
    #[serde(default)]
    pub signed_out: bool,
    /// The key that signed the server's last answer that this device is signed
    /// in (`id:hex`): which server that was, wherever it moves.
    #[serde(default)]
    pub server_key: Option<String>,
    /// While there is a server this device isn't signed in with: when Pro
    /// pauses unless it signs in. The moment the code was entered, if the list
    /// named the server then; else [`GRACE_MS`] after it was first seen to.
    #[serde(default)]
    pub sign_in_by_ms: Option<i64>,
    /// The app has shown the offer to sign this device in.
    #[serde(default)]
    pub offer_seen: bool,
}

impl KeptCode {
    /// The server's answer that this device is signed in with `code`.
    fn sign_in(&mut self, code: &Code, answer: &Answer, now_ms: i64) {
        self.proof = Some(code.proof().to_hex());
        self.answered(answer);
        self.checked_ms = now_ms;
        self.attempt_ms = Some(now_ms);
        self.problem = None;
    }

    /// What the server's answer Active says.
    fn answered(&mut self, answer: &Answer) {
        self.removed = false;
        self.signed_out = false;
        self.expired = false;
        self.expires_ms = answer.expires_ms;
        self.signed_in = true;
        self.server_key = Some(crate::public_key_text(&answer.key));
        self.sign_in_by_ms = None;
        self.offer_seen = false;
    }
}

/// What to ask.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Plan {
    Nothing,
    /// Check the code: against the list, or with the Pro server ([`asks`]).
    Check,
    /// Read the list only to see the switch, which is off.
    ReadSwitch,
    /// The Pro server didn't answer: read the list, which may name another
    /// one by now.
    FindServer,
}

/// Whom to ask.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asks {
    /// The list: a plain GET of a public file, with nothing about the code or
    /// the device.
    List,
    /// The Pro server.
    Server(Server),
}

/// The Pro server: the one the newest list names, else the one built in.
pub fn server(kept: &Kept) -> Option<Server> {
    kept.server
        .as_ref()
        // Kept from a list that verified; one on this computer only a test's list names.
        .and_then(|server| Server::named(&server.url, &server.keys, true))
        .or_else(|| kept.built_in.clone())
}

/// Whom to ask for `plan`: only a device signed in with the Pro server asks
/// it, and only for a check.
pub fn asks(kept: &Kept, plan: Plan) -> Asks {
    let signed_in = kept.code.as_ref().is_some_and(|code| code.signed_in);
    match server(kept) {
        Some(server) if plan == Plan::Check && signed_in => Asks::Server(server),
        _ => Asks::List,
    }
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
/// the end of the grace period, the next retry while a check has failed, the
/// code's expiry, or the moment this device must be signed in.
pub fn next_wake(kept: &Kept, now_ms: i64) -> Option<i64> {
    let code = kept.code.as_ref()?;
    let retry =
        (network_back(kept) == Plan::Check).then(|| retry_at(code.attempt_ms, code.checked_ms, now_ms));
    let works = !code.removed && !code.signed_out && !code.expired;
    let expiry = code.expires_ms.filter(|&at| at > now_ms && works);
    let sign_in = code.sign_in_by_ms.filter(|&at| at > now_ms && works);
    [retry, expiry, sign_in].into_iter().flatten().min()
}

/// When to look again after a check tried at `attempt_ms` failed: at its next
/// retry, or sooner when the grace period after the last successful check
/// (`checked_ms`) ends before it.
fn retry_at(attempt_ms: Option<i64>, checked_ms: i64, now_ms: i64) -> i64 {
    let retry = attempt_ms
        .filter(|&at| at <= now_ms)
        .map_or(now_ms, |at| at.saturating_add(RETRY_MS));
    let grace_end = checked_ms.saturating_add(GRACE_MS);
    if grace_end > now_ms {
        retry.min(grace_end)
    } else {
        retry
    }
}

/// Whether a check that failed when it was tried at `attempt_ms` is due again.
fn retry_due(attempt_ms: Option<i64>, now_ms: i64) -> bool {
    attempt_ms.is_none_or(|at| now_ms < at || now_ms.saturating_sub(at) >= RETRY_MS)
}

/// At a wake ([`next_wake`]): check again when a retry is due.
pub fn at_wake(kept: &Kept, now_ms: i64) -> Plan {
    match &kept.code {
        Some(code) if network_back(kept) == Plan::Check && retry_due(code.attempt_ms, now_ms) => Plan::Check,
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

/// Takes the switch and the server from a list that is [`usable`]. Once it
/// has taken what the list says of the code too, the caller settles the
/// sign-in ([`settle_sign_in`]).
fn take_list(kept: &mut Kept, list: &List) {
    kept.newest_list_ms = Some(list.updated_ms);
    kept.check_at_launch = list.check_at_launch;
    kept.server = list.server.as_ref().map(KeptServer::of);
}

/// Takes the switch from a server's answer whose list is not older than the
/// newest one read (an older one leaves the switch as the newer list said).
/// The answer itself counts whatever its list's age: it is fresh, made for
/// this request, and the server is where sign-ins are decided.
fn take_answer_switch(kept: &mut Kept, answer: &Answer) {
    take_switch(kept, answer.check_at_launch, answer.list_ms);
}

/// [`take_answer_switch`] with what the answer says of the switch and its list.
fn take_switch(kept: &mut Kept, check_at_launch: bool, list_ms: i64) {
    if kept.newest_list_ms.is_none_or(|newest| list_ms >= newest) {
        kept.newest_list_ms = Some(list_ms);
        kept.check_at_launch = check_at_launch;
    }
}

/// After a list was read: whether this device is still signed in with the
/// server there is now, and when it must be.
fn settle_sign_in(kept: &mut Kept, now_ms: i64) {
    account::settle(kept, now_ms);
    let server = server(kept);
    let checks = kept.check_at_launch;
    let Some(code) = kept.code.as_mut() else { return };
    // A server with other keys has never heard of this device; one that only moved has.
    let known = server
        .as_ref()
        .is_some_and(|server| code.server_key.as_deref().is_none_or(|key| server.has_key(key)));
    if !known {
        code.signed_in = false;
    }
    if server.is_none() || code.signed_in || code.signed_out || code.removed {
        code.sign_in_by_ms = None;
        code.offer_seen = false;
        return;
    }
    code.sign_in_by_ms = match code.sign_in_by_ms {
        None if checks => Some(now_ms.saturating_add(GRACE_MS)),
        // The switch is off: nothing is taken away from a code that worked before the server.
        Some(by) if !checks && by > code.entered_ms => None,
        by => by,
    };
}

/// What asking for `plan` changes. Returns the plan to follow at once: a
/// read of the switch that finds it on again asks for a check, a server that
/// didn't answer for a look at the list, and a list that names another server
/// for a check again. When [`asks`] says that check reads the list, the caller
/// applies the list it has just read.
pub fn apply(kept: &mut Kept, plan: Plan, fetched: Fetched<'_>, now_ms: i64) -> Plan {
    match plan {
        Plan::Nothing => Plan::Nothing,
        Plan::ReadSwitch => {
            kept.switch_read_ms = Some(now_ms);
            match fetched {
                Fetched::Failed(_) | Fetched::ServerFailed(_) => return Plan::Nothing,
                Fetched::List(list) => {
                    let Ok(list) = usable(kept, list) else {
                        return Plan::Nothing;
                    };
                    take_list(kept, list);
                    // The expiry, which ends a code whatever the switch says; nothing else.
                    if let Some(code) = kept.code.as_mut()
                        && let Some(hash) = CodeHash::from_hex(&code.hash)
                        && let Some(entry) = list.entry(&hash).filter(|entry| !entry.removed)
                    {
                        code.expires_ms = entry.expires_ms;
                    }
                    settle_sign_in(kept, now_ms);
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
            match fetched {
                Fetched::ServerFailed(_) => Plan::FindServer,
                _ => Plan::Nothing,
            }
        }
        Plan::FindServer => {
            // The check that failed stays failed: only the server's answer counts as one, or a
            // person could keep a code by keeping the server out of reach.
            let Fetched::List(list) = fetched else {
                return Plan::Nothing;
            };
            let Ok(list) = usable(kept, list) else {
                return Plan::Nothing;
            };
            let before = server(kept);
            take_list(kept, list);
            // What the owner did to the code holds without the server too, while the switch is on.
            // (A format 1 list knows no expiry, so it says nothing about one.)
            if kept.check_at_launch
                && let Some(code) = kept.code.as_mut()
                && let Some(hash) = CodeHash::from_hex(&code.hash)
            {
                match list.entry(&hash) {
                    Some(entry) if !entry.removed => {
                        code.removed = false;
                        if list.format == LIST_FORMAT_V2 {
                            code.expires_ms = entry.expires_ms;
                            code.expired = false;
                        }
                    }
                    _ => code.removed = true,
                }
            }
            settle_sign_in(kept, now_ms);
            if kept.check_at_launch && server(kept) != before {
                Plan::Check
            } else {
                Plan::Nothing
            }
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
        Fetched::Failed(problem) | Fetched::ServerFailed(problem) => failed(kept, problem),
        Fetched::List(list) => {
            let list = match usable(kept, list) {
                Ok(list) => list,
                Err(problem) => return failed(kept, problem),
            };
            take_list(kept, list);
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
            settle_sign_in(kept, now_ms);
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
                Verdict::Active => code.answered(answer),
                Verdict::Expired => {
                    code.removed = false;
                    code.expired = true;
                    code.expires_ms = answer.expires_ms.or(code.expires_ms);
                }
                Verdict::NotListed => code.removed = true,
                // (No Pro is said about accounts only.)
                Verdict::SignedOut | Verdict::Unknown | Verdict::Limit | Verdict::Left | Verdict::NoPro => {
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
    /// While this device is signed in to an account whose Pro works: the code
    /// is joined to another account.
    Taken,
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

/// Why the server didn't sign a device in, or `Ok` when it did.
fn signed_in(answer: &Answer) -> Result<(), EntryError> {
    match answer.verdict {
        Verdict::Active => Ok(()),
        Verdict::Limit => Err(EntryError::Limit),
        Verdict::Expired => Err(EntryError::Expired),
        Verdict::NotListed => Err(EntryError::NotListed),
        // Not answers to a sign-in.
        Verdict::SignedOut | Verdict::Unknown | Verdict::Left | Verdict::NoPro => {
            Err(EntryError::Unavailable)
        }
    }
}

/// Enter Code: keeps `code` if `fetched` lists it (and it has not expired),
/// or the server signed this device in with it. When a list lists it that
/// names a server, the code is kept with Pro off until this device signs in. A
/// refused code leaves the code there was as it was.
pub fn enter(kept: &mut Kept, code: &Code, fetched: Fetched<'_>, now_ms: i64) -> Result<(), EntryError> {
    let mut entered = KeptCode {
        hash: code.hash().to_hex(),
        suffix: code.suffix().to_owned(),
        entered_ms: now_ms,
        removed: false,
        checked_ms: now_ms,
        problem: None,
        attempt_ms: Some(now_ms),
        proof: None,
        expires_ms: None,
        expired: false,
        signed_in: false,
        signed_out: false,
        server_key: None,
        sign_in_by_ms: None,
        offer_seen: false,
    };
    match fetched {
        Fetched::Failed(problem) | Fetched::ServerFailed(problem) => return Err(problem.into()),
        Fetched::List(list) => {
            let list = usable(kept, list)?;
            take_list(kept, list);
            settle_sign_in(kept, now_ms);
            match list.standing(&code.hash(), now_ms) {
                Standing::NotListed => return Err(EntryError::NotListed),
                Standing::Expired { .. } => return Err(EntryError::Expired),
                Standing::Listed { expires_ms } => entered.expires_ms = expires_ms,
            }
            entered.sign_in_by_ms = server(kept).map(|_| now_ms);
        }
        Fetched::Server(answer) => {
            take_answer_switch(kept, answer);
            signed_in(answer)?;
            entered.sign_in(code, answer, now_ms);
        }
    }
    kept.code = Some(entered);
    Ok(())
}

/// Sign In This Device: signs the kept code in if the server did. A refusal
/// leaves the code and its days as they were.
fn sign_in(kept: &mut Kept, code: &Code, fetched: Fetched<'_>, now_ms: i64) -> Result<(), EntryError> {
    match fetched {
        Fetched::Failed(problem) | Fetched::ServerFailed(problem) => Err(problem.into()),
        // There is no server any more: nothing to sign in with, and nothing waits for it.
        Fetched::List(_) => Ok(()),
        Fetched::Server(answer) => {
            take_answer_switch(kept, answer);
            signed_in(answer)?;
            let hash = code.hash().to_hex();
            if let Some(kept) = kept.code.as_mut().filter(|kept| kept.hash == hash) {
                kept.sign_in(code, answer, now_ms);
            }
            Ok(())
        }
    }
}

/// Enter Code or Sign In This Device while it waits for answers: the caller
/// fetches what [`Entry::asks`] says and hands it to [`Entry::answered`] until
/// that is over.
#[derive(Debug, Clone)]
pub struct Entry {
    code: Code,
    /// Sign In This Device, with the code kept here; else Enter Code.
    kept: bool,
    step: Step,
}

#[derive(Debug, Clone)]
enum Step {
    /// The server; `last`: the one the list names now, after another didn't
    /// answer.
    Server { server: Server, last: bool },
    /// The list, since this server didn't answer.
    FindServer { server: Server, problem: Problem },
    /// The list, as no server is known.
    List,
}

impl Entry {
    /// Enter Code with `code`.
    pub fn enter(kept: &Kept, code: Code) -> Entry {
        let step = match server(kept) {
            Some(server) => Step::Server { server, last: false },
            None => Step::List,
        };
        Entry {
            code,
            kept: false,
            step,
        }
    }

    /// Sign In This Device with `code`, the one kept here; `None` when it is
    /// another or there is no server to sign in with.
    pub fn sign_in(kept: &Kept, code: Code) -> Option<Entry> {
        let server = server(kept)?;
        let hash = code.hash().to_hex();
        kept.code.as_ref().filter(|kept| kept.hash == hash)?;
        Some(Entry {
            code,
            kept: true,
            step: Step::Server { server, last: false },
        })
    }

    pub fn code(&self) -> &Code {
        &self.code
    }

    /// Whether this is Sign In This Device.
    pub fn is_sign_in(&self) -> bool {
        self.kept
    }

    /// Whom to ask now: the server to sign this device in, or the list.
    pub fn asks(&self) -> Asks {
        match &self.step {
            Step::Server { server, .. } => Asks::Server(server.clone()),
            Step::FindServer { .. } | Step::List => Asks::List,
        }
    }

    /// Takes the answer. `None`: ask again ([`Entry::asks`]); else the code is
    /// kept or signed in, or was refused.
    pub fn answered(
        &mut self,
        kept: &mut Kept,
        fetched: Fetched<'_>,
        now_ms: i64,
    ) -> Option<Result<(), EntryError>> {
        match (&self.step, fetched) {
            (Step::Server { server, last: false }, Fetched::ServerFailed(problem)) => {
                self.step = Step::FindServer {
                    server: server.clone(),
                    problem,
                };
                return None;
            }
            (
                Step::FindServer {
                    server: asked,
                    problem,
                },
                fetched,
            ) => {
                let Fetched::List(list) = fetched else {
                    return Some(Err((*problem).into()));
                };
                let Ok(list) = usable(kept, list) else {
                    return Some(Err((*problem).into()));
                };
                take_list(kept, list);
                settle_sign_in(kept, now_ms);
                match server(kept) {
                    Some(server) if server != *asked => {
                        self.step = Step::Server { server, last: true };
                        return None;
                    }
                    Some(_) => return Some(Err((*problem).into())),
                    // No server any more: the list decides.
                    None => {}
                }
            }
            _ => {}
        }
        Some(if self.kept {
            sign_in(kept, &self.code, fetched, now_ms)
        } else {
            enter(kept, &self.code, fetched, now_ms)
        })
    }
}

/// Not Now: the offer was seen. It stays in Settings, and its day stays too.
pub fn put_off(kept: &mut Kept) {
    if let Some(code) = kept.code.as_mut() {
        code.offer_seen = true;
    }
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
    /// Checks have failed for longer than the grace period, or this device must
    /// sign in first ([`Offer::needed`]): Pro is paused.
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
    /// There is a Pro server this device isn't signed in with: the app offers
    /// to.
    pub sign_in: Option<Offer>,
}

/// The offer to sign this device in with the Pro server (ADR-0054 §2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offer {
    /// When Pro pauses unless this device signs in.
    pub until_ms: i64,
    /// That moment has come: Pro is paused until this device signs in.
    pub needed: bool,
    /// The person hasn't seen it: the app shows it by itself, once.
    pub prompt: bool,
}

/// The code's status at `now_ms`, with a check running or not.
pub fn status(kept: &Kept, now_ms: i64, checking: bool) -> Option<CodeStatus> {
    let code = kept.code.as_ref()?;
    let expired = code.expired || code.expires_ms.is_some_and(|at| now_ms >= at);
    let offer = code
        .sign_in_by_ms
        .filter(|_| !code.removed && !code.signed_out && !expired)
        .map(|until_ms| Offer {
            until_ms,
            needed: now_ms >= until_ms,
            prompt: !code.offer_seen,
        });
    let (state, active, until_ms, problem) = if code.removed {
        (CodeState::Removed, false, None, None)
    } else if code.signed_out {
        (CodeState::SignedOut, false, None, None)
    } else if expired {
        (CodeState::Expired, false, None, None)
    } else {
        let problem = code.problem.filter(|_| kept.check_at_launch);
        match problem {
            _ if offer.is_some_and(|offer| offer.needed) => (CodeState::Paused, false, None, problem),
            None => (CodeState::On, true, None, None),
            Some(problem) => {
                let grace_end = code.checked_ms.saturating_add(GRACE_MS);
                let until = [code.expires_ms, code.sign_in_by_ms]
                    .into_iter()
                    .flatten()
                    .fold(grace_end, i64::min);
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
        sign_in: offer,
    })
}
