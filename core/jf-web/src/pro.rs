//! Jellyfesh Pro in Jellyfesh Web (ADR-0021, ADR-0032), as the core's `pro.rs`: from a Pro
//! Preview build (`JF_PRO_PREVIEW=1` when jf-web was built) or a code the person entered, accepted
//! only when the owner's signed list lists it and checked again at every visit while the list's
//! switch is on. The rules are `jf_licence::check`, the core's own; the page reads the list
//! (`fetch`, a simple GET) and hands each answer here with the time. Jellyfesh Web is sold in no
//! store, so codes always work here and there are no store entitlements; Pro Preview comes first,
//! as in the core.

use jf_licence::PublicKey;
use jf_licence::check::{self, CodeStatus, EntryError, Fetched, Kept, Plan, Problem};
use jf_licence::codes::Code;
use jf_licence::list;
use serde::Serialize;

/// Whether this build is a Pro Preview build: only `JF_PRO_PREVIEW=1` counts.
pub fn preview_build() -> bool {
    option_env!("JF_PRO_PREVIEW") == Some("1")
}

/// Where Pro comes from (the core's `ProSource`, without stores).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum ProSource {
    None,
    Preview,
    Code {
        /// The code's last group: "code …-ABCDE".
        suffix: String,
    },
}

/// The Pro slice (the core's `ProSnapshot`, without stores).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProSnapshot {
    pub active: bool,
    pub source: ProSource,
    pub preview: bool,
    /// Whether Enter Code… is offered (always on the web).
    pub codes: bool,
    /// The code kept in this browser, and what its checks said.
    pub code: Option<CodeStatus>,
    /// Enter Code is reading the list: Activate reads "Checking…".
    pub entering: bool,
    /// Why the last code entered was refused.
    pub code_error: Option<EntryError>,
}

/// Pro as the page holds it.
#[derive(Debug)]
pub struct Pro {
    preview: bool,
    keys: Vec<PublicKey>,
    kept: Kept,
    /// A check of the kept code is waiting for the list.
    checking: Option<Plan>,
    /// Enter Code is waiting for the list.
    entering: Option<Code>,
    code_error: Option<EntryError>,
}

/// What the page's `fetch` of the list gave: the HTTP status (0 when it could not be reached) and
/// the text.
pub fn read(keys: &[PublicKey], status: u16, body: Option<&str>) -> Result<list::List, Problem> {
    match (status, body) {
        (0, _) | (200..=299, None) => Err(Problem::Offline),
        (200..=299, Some(body)) => list::verify(body.as_bytes(), keys).map_err(Problem::from),
        _ => Err(Problem::Unavailable),
    }
}

impl Pro {
    /// Pro for this build and these keys, with what an earlier visit kept (`kept`, the JSON
    /// [`Pro::kept`] gave; anything unreadable counts as nothing kept).
    pub fn new(preview: bool, keys: Vec<PublicKey>, kept: Option<&str>) -> Pro {
        Pro {
            preview,
            keys,
            kept: kept
                .and_then(|text| serde_json::from_str(text).ok())
                .unwrap_or_default(),
            checking: None,
            entering: None,
            code_error: None,
        }
    }

    /// Pro for this release: its preview setting and its keys.
    pub fn for_release(kept: Option<&str>) -> Pro {
        Pro::new(preview_build(), jf_licence::release_keys(), kept)
    }

    /// Where this build reads the list (ADR-0032 §2).
    pub fn list_url() -> String {
        list::release_url()
    }

    fn status(&self, now_ms: i64) -> Option<CodeStatus> {
        check::status(&self.kept, now_ms, self.checking.is_some())
    }

    fn source(&self, now_ms: i64) -> ProSource {
        if self.preview {
            return ProSource::Preview;
        }
        match self.status(now_ms) {
            Some(status) if status.active => ProSource::Code {
                suffix: status.suffix,
            },
            _ => ProSource::None,
        }
    }

    /// Whether Pro features work at `now_ms`.
    pub fn active(&self, now_ms: i64) -> bool {
        self.source(now_ms) != ProSource::None
    }

    pub fn snapshot(&self, now_ms: i64) -> ProSnapshot {
        ProSnapshot {
            active: self.active(now_ms),
            source: self.source(now_ms),
            preview: self.preview,
            codes: true,
            code: self.status(now_ms),
            entering: self.entering.is_some(),
            code_error: self.code_error,
        }
    }

    /// What the page keeps between visits (JSON; no code, only its hash and last group).
    pub fn kept(&self) -> String {
        serde_json::to_string(&self.kept).unwrap_or_default()
    }

    /// Starts a check for `plan` unless one waits already; returns what to read the list for.
    fn start(&mut self, plan: Plan) -> Plan {
        if plan == Plan::Nothing || self.checking.is_some() {
            return Plan::Nothing;
        }
        self.checking = Some(plan);
        plan
    }

    /// The visit's check (ADR-0032 §3): what to read the list for, if anything.
    pub fn at_launch(&mut self, now_ms: i64) -> Plan {
        let plan = check::at_launch(&self.kept, now_ms);
        self.start(plan)
    }

    /// Check Again.
    pub fn on_request(&mut self) -> Plan {
        let plan = check::on_request(&self.kept);
        self.start(plan)
    }

    /// The browser is online again: a check that failed is tried again.
    pub fn network_back(&mut self) -> Plan {
        let plan = check::network_back(&self.kept);
        self.start(plan)
    }

    /// When the page should call [`Pro::at_wake`]: the grace period's end or a retry.
    pub fn next_wake(&self, now_ms: i64) -> Option<i64> {
        if self.checking.is_some() {
            return None;
        }
        check::next_wake(&self.kept, now_ms)
    }

    /// A wake: a retry may be due.
    pub fn at_wake(&mut self, now_ms: i64) -> Plan {
        let plan = check::at_wake(&self.kept, now_ms);
        self.start(plan)
    }

    /// The list's answer for the check that waits.
    pub fn apply(&mut self, result: Result<&list::List, Problem>, now_ms: i64) {
        let Some(plan) = self.checking.take() else {
            return;
        };
        let fetched = match result {
            Ok(list) => Fetched::List(list),
            Err(problem) => Fetched::Failed(problem),
        };
        check::apply(&mut self.kept, plan, fetched, now_ms);
    }

    /// Enter Code: checks the text. A code waits for the list ([`Pro::entered`]); anything else is
    /// refused at once.
    pub fn enter(&mut self, text: &str) -> Result<(), EntryError> {
        match Code::parse(text) {
            Some(code) => {
                self.entering = Some(code);
                self.code_error = None;
                Ok(())
            }
            None => {
                self.entering = None;
                self.code_error = Some(EntryError::Malformed);
                Err(EntryError::Malformed)
            }
        }
    }

    /// The list's answer for Enter Code: the code to keep with the other secrets (its 20
    /// characters), or why it was refused.
    pub fn entered(
        &mut self,
        result: Result<&list::List, Problem>,
        now_ms: i64,
    ) -> Result<String, EntryError> {
        let Some(code) = self.entering.take() else {
            return Err(EntryError::Malformed);
        };
        let fetched = match result {
            Ok(list) => Fetched::List(list),
            Err(problem) => Fetched::Failed(problem),
        };
        match check::enter(&mut self.kept, &code, fetched, now_ms) {
            Ok(()) => {
                self.code_error = None;
                Ok(code.as_str().to_owned())
            }
            Err(error) => {
                self.code_error = Some(error);
                Err(error)
            }
        }
    }

    /// Remove Code.
    pub fn remove(&mut self) {
        check::remove(&mut self.kept);
        self.checking = None;
        self.entering = None;
        self.code_error = None;
    }

    /// The keys the list is checked against.
    pub fn keys(&self) -> &[PublicKey] {
        &self.keys
    }
}

#[cfg(test)]
mod tests {
    use jf_licence::check::{CodeState, DAY_MS, GRACE_MS};
    use jf_licence::list::Entry;

    use super::*;

    /// A TEST SEED (the golden vectors' and `web.yml`'s test build's), never a release key.
    const SECRET: [u8; 32] = [7; 32];
    const T0: i64 = 1_796_688_000_000;
    const CODE: &str = "7K3QF-9XH2M-R4TWZ-0CBND";

    fn keys() -> Vec<PublicKey> {
        vec![jf_licence::public_key(&SECRET, 3)]
    }

    fn list(updated_ms: i64, check_at_launch: bool, codes: &[&str]) -> String {
        let entries: Vec<Entry> = codes
            .iter()
            .map(|c| Entry {
                hash: Code::parse(c).unwrap().hash().to_hex(),
                added: "2026-12-07".into(),
                note: None,
            })
            .collect();
        list::sign(
            &list::payload(1, updated_ms, check_at_launch, &entries),
            &SECRET,
            3,
        )
    }

    fn answer(pro: &Pro, status: u16, body: Option<&str>) -> Result<list::List, Problem> {
        read(pro.keys(), status, body)
    }

    #[test]
    fn a_listed_code_turns_pro_on_and_is_kept_without_the_code() {
        let mut pro = Pro::new(false, keys(), None);
        assert!(!pro.active(T0));
        assert_eq!(pro.at_launch(T0), Plan::Nothing, "no code: the list is not read");
        assert_eq!(pro.enter("not a code"), Err(EntryError::Malformed));
        assert_eq!(pro.snapshot(T0).code_error, Some(EntryError::Malformed));
        pro.enter("7k3qf 9xh2m r4twz ocbnd").unwrap();
        assert!(pro.snapshot(T0).entering);
        let body = list(T0, true, &[CODE]);
        let fetched = answer(&pro, 200, Some(&body));
        let kept = pro.entered(fetched.as_ref().map_err(|p| *p), T0);
        assert_eq!(kept.as_deref(), Ok("7K3QF9XH2MR4TWZ0CBND"));
        let snapshot = pro.snapshot(T0);
        assert!(snapshot.active && !snapshot.entering);
        assert_eq!(
            snapshot.source,
            ProSource::Code {
                suffix: "0CBND".into()
            }
        );
        assert!(!pro.kept().contains("7K3QF"), "{}", pro.kept());
        // The next visit reads what was kept and checks again.
        let mut pro = Pro::new(false, keys(), Some(&pro.kept()));
        assert!(pro.active(T0 + DAY_MS));
        assert_eq!(pro.at_launch(T0 + DAY_MS), Plan::Check);
        assert_eq!(pro.at_launch(T0 + DAY_MS), Plan::Nothing, "one check at a time");
        let removed = list(T0 + 1, true, &[]);
        let fetched = answer(&pro, 200, Some(&removed));
        pro.apply(fetched.as_ref().map_err(|p| *p), T0 + DAY_MS);
        let snapshot = pro.snapshot(T0 + DAY_MS);
        assert!(!snapshot.active);
        assert_eq!(snapshot.code.unwrap().state, CodeState::Removed);
    }

    #[test]
    fn what_the_page_fetched_reads_as_the_core_reads_it() {
        let pro = Pro::new(false, keys(), None);
        assert_eq!(answer(&pro, 0, None).unwrap_err(), Problem::Offline);
        assert_eq!(
            answer(&pro, 404, Some("404: Not Found")).unwrap_err(),
            Problem::Unavailable
        );
        assert_eq!(answer(&pro, 503, None).unwrap_err(), Problem::Unavailable);
        assert_eq!(answer(&pro, 200, Some("{}")).unwrap_err(), Problem::Invalid);
        let other = list::sign(&list::payload(1, T0, true, &[]), &[9; 32], 3);
        assert_eq!(answer(&pro, 200, Some(&other)).unwrap_err(), Problem::Invalid);
        assert!(answer(&pro, 200, Some(&list(T0, true, &[]))).is_ok());
    }

    #[test]
    fn unreachable_for_fourteen_days_pauses_and_the_network_coming_back_tries_again() {
        let mut pro = Pro::new(false, keys(), None);
        pro.enter(CODE).unwrap();
        let body = list(T0, true, &[CODE]);
        let fetched = answer(&pro, 200, Some(&body));
        pro.entered(fetched.as_ref().map_err(|p| *p), T0).unwrap();
        let mut pro = Pro::new(false, keys(), Some(&pro.kept()));
        assert_eq!(pro.at_launch(T0 + 2 * DAY_MS), Plan::Check);
        pro.apply(Err(Problem::Offline), T0 + 2 * DAY_MS);
        let code = pro.snapshot(T0 + 2 * DAY_MS).code.unwrap();
        assert_eq!(
            (code.state, code.until_ms),
            (CodeState::Unchecked, Some(T0 + GRACE_MS))
        );
        assert!(pro.active(T0 + GRACE_MS - 1));
        assert!(!pro.active(T0 + GRACE_MS));
        assert_eq!(
            pro.next_wake(T0 + 2 * DAY_MS + 1),
            Some(T0 + 2 * DAY_MS + check::RETRY_MS)
        );
        assert_eq!(pro.network_back(), Plan::Check);
        assert_eq!(
            pro.snapshot(T0 + 2 * DAY_MS).code.unwrap().state,
            CodeState::Checking
        );
        let fetched = answer(&pro, 200, Some(&body));
        pro.apply(fetched.as_ref().map_err(|p| *p), T0 + 3 * DAY_MS);
        assert_eq!(pro.snapshot(T0 + 3 * DAY_MS).code.unwrap().state, CodeState::On);
        pro.remove();
        assert_eq!(pro.snapshot(T0).code, None);
    }

    #[test]
    fn preview_comes_first() {
        let pro = Pro::new(true, keys(), None);
        assert_eq!(pro.snapshot(T0).source, ProSource::Preview);
        assert!(pro.snapshot(T0).preview && pro.snapshot(T0).codes);
        assert!(Pro::list_url().starts_with("http"));
    }
}
