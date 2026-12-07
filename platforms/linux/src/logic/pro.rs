//! Jellyfesh Pro (ADR-0021, ADR-0032; docs/ui.md "AI Lyrics, Customize and
//! Pro" and "Settings"): what Settings › Extensions › Jellyfesh Pro says for
//! the `Pro` slice, which buttons it offers, and which message a refused
//! code shows. The core decides whether Pro is active and checks the codes;
//! this picks the words.

use jf_core::{CodeError, CodeProblem, CodeState, ProSnapshot, ProSource};

/// When the code was last checked, as the status line says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Checked {
    /// "checked today".
    Today,
    /// "checked {date}", at this time (ms since the epoch).
    On(i64),
}

/// The Jellyfesh Pro group's status line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// A Pro Preview build: "Pro features are free during the public beta."
    Preview,
    /// "Jellyfesh Pro · Purchased".
    Purchased,
    /// "Pro is on · code …-ABCDE · checked today" (or "checked {date}").
    On { suffix: String, checked: Checked },
    /// "Checking your code…".
    Checking,
    /// "Couldn't check your code; Pro stays on until {date}."
    Unchecked { until_ms: i64 },
    /// "Pro is paused: …", saying why.
    Paused(CodeProblem),
    /// "This code was removed, so Pro is off."
    Removed,
    /// "AI Lyrics, AI Sorting and Customize are part of Jellyfesh Pro."
    Inactive,
}

/// Whether two moments fall on the same calendar day `utc_offset_s` east of
/// UTC (the device's time zone).
pub fn same_day(a_ms: i64, b_ms: i64, utc_offset_s: i64) -> bool {
    let day = |ms: i64| (ms + utc_offset_s * 1_000).div_euclid(86_400_000);
    day(a_ms) == day(b_ms)
}

/// The status line at `now_ms`, in a time zone `utc_offset_s` east of UTC.
pub fn status(pro: &ProSnapshot, now_ms: i64, utc_offset_s: i64) -> Status {
    match &pro.source {
        ProSource::Preview => return Status::Preview,
        ProSource::Store { .. } => return Status::Purchased,
        ProSource::Code { .. } | ProSource::None => {}
    }
    let Some(code) = &pro.code else {
        return Status::Inactive;
    };
    match code.state {
        CodeState::On => Status::On {
            suffix: code.suffix.clone(),
            checked: if same_day(code.checked_at_ms, now_ms, utc_offset_s) {
                Checked::Today
            } else {
                Checked::On(code.checked_at_ms)
            },
        },
        CodeState::Checking => Status::Checking,
        CodeState::Unchecked => Status::Unchecked {
            until_ms: code.until_ms.unwrap_or(code.checked_at_ms),
        },
        CodeState::Paused => Status::Paused(code.problem.unwrap_or(CodeProblem::Offline)),
        CodeState::Removed => Status::Removed,
    }
}

/// The group's buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Actions {
    /// Enter Code…: Pro is inactive in a build that takes codes.
    pub enter_code: bool,
    /// Check Again: the code's last check failed (dimmed while one runs).
    pub check_again: bool,
    /// A check is running: Check Again is dimmed.
    pub checking: bool,
    /// Remove Code…: a code is kept.
    pub remove_code: bool,
}

pub fn actions(pro: &ProSnapshot) -> Actions {
    let shown = pro.codes && !pro.preview && !matches!(pro.source, ProSource::Store { .. });
    let state = pro.code.as_ref().filter(|_| shown).map(|c| c.state);
    Actions {
        enter_code: pro.codes && !pro.active,
        check_again: matches!(
            state,
            Some(CodeState::Unchecked | CodeState::Paused | CodeState::Checking)
        ),
        checking: state == Some(CodeState::Checking),
        remove_code: pro.codes && pro.code.is_some(),
    }
}

/// What Enter Code says about a refused code (docs/ui.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeProblemWords {
    /// "That doesn't look like a Jellyfesh code."
    Malformed,
    /// "This code isn't valid. If you just got it, try again in a few minutes."
    NotListed,
    /// "Couldn't check the code: connect to the internet and try again."
    Offline,
    /// "Couldn't check the code: Jellyfesh couldn't get the code list. Try again later."
    Unavailable,
    /// "Couldn't check the code: the code list couldn't be verified. Update Jellyfesh, then try again."
    Invalid,
}

pub fn code_problem(error: CodeError) -> CodeProblemWords {
    match error {
        CodeError::Malformed => CodeProblemWords::Malformed,
        CodeError::NotListed => CodeProblemWords::NotListed,
        CodeError::Offline => CodeProblemWords::Offline,
        CodeError::Unavailable => CodeProblemWords::Unavailable,
        CodeError::Invalid => CodeProblemWords::Invalid,
    }
}

/// How Enter Code ended, from the `Pro` slice after the code was sent at
/// slice version `sent_at`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    /// The core has not answered yet: "Checking…".
    Waiting,
    /// Pro comes from the code now.
    Accepted,
    /// Refused, and why.
    Refused(CodeError),
}

pub fn entry(pro: &ProSnapshot, sent_at: u64) -> Entry {
    if pro.version <= sent_at || pro.entering {
        return Entry::Waiting;
    }
    match pro.code_error {
        Some(error) => Entry::Refused(error),
        None if pro.code.is_some() => Entry::Accepted,
        None => Entry::Waiting,
    }
}

/// Whether Activate can send what was typed (the core checks the rest).
pub fn can_activate(code: &str) -> bool {
    !code.trim().is_empty()
}

#[cfg(test)]
mod tests {
    use jf_core::{ProCodeStatus, Store};

    use super::*;

    const DAY: i64 = 86_400_000;
    /// 2026-12-08T00:00:00Z.
    const T0: i64 = 1_796_688_000_000;

    fn code(state: CodeState) -> ProCodeStatus {
        ProCodeStatus {
            suffix: "ABCDE".into(),
            state,
            checked_at_ms: T0,
            until_ms: (state == CodeState::Unchecked).then_some(T0 + 14 * DAY),
            problem: matches!(state, CodeState::Unchecked | CodeState::Paused)
                .then_some(CodeProblem::Invalid),
            check_at_launch: true,
        }
    }

    fn pro(source: ProSource, code: Option<ProCodeStatus>) -> ProSnapshot {
        ProSnapshot {
            version: 1,
            active: source != ProSource::None,
            preview: source == ProSource::Preview,
            source,
            stores: Vec::new(),
            codes: true,
            code,
            entering: false,
            code_error: None,
        }
    }

    fn with_code(state: CodeState) -> ProSnapshot {
        let active = matches!(state, CodeState::On | CodeState::Unchecked);
        let source = if active {
            ProSource::Code {
                suffix: "ABCDE".into(),
            }
        } else {
            ProSource::None
        };
        pro(source, Some(code(state)))
    }

    #[test]
    fn the_status_follows_the_slice() {
        assert_eq!(status(&pro(ProSource::None, None), T0, 0), Status::Inactive);
        assert_eq!(
            status(&pro(ProSource::Preview, Some(code(CodeState::On))), T0, 0),
            Status::Preview
        );
        let store = pro(
            ProSource::Store {
                store: Store::MicrosoftStore,
            },
            Some(code(CodeState::Removed)),
        );
        assert_eq!(status(&store, T0, 0), Status::Purchased);
        assert_eq!(
            status(&with_code(CodeState::On), T0 + 3_600_000, 0),
            Status::On {
                suffix: "ABCDE".into(),
                checked: Checked::Today
            }
        );
        assert_eq!(
            status(&with_code(CodeState::On), T0 + DAY, 0),
            Status::On {
                suffix: "ABCDE".into(),
                checked: Checked::On(T0)
            }
        );
        assert_eq!(status(&with_code(CodeState::Checking), T0, 0), Status::Checking);
        assert_eq!(
            status(&with_code(CodeState::Unchecked), T0, 0),
            Status::Unchecked {
                until_ms: T0 + 14 * DAY
            }
        );
        assert_eq!(
            status(&with_code(CodeState::Paused), T0, 0),
            Status::Paused(CodeProblem::Invalid)
        );
        assert_eq!(status(&with_code(CodeState::Removed), T0, 0), Status::Removed);
    }

    #[test]
    fn today_is_the_devices_calendar_day() {
        // 2026-12-08 00:00 UTC is 09:00 in Tokyo and 16:00 on the 7th in Los Angeles.
        assert!(same_day(T0, T0 + 23 * 3_600_000, 0));
        assert!(!same_day(T0 - 1, T0, 0));
        assert!(
            same_day(T0 - 3_600_000, T0, 9 * 3_600),
            "Tokyo: 08:00 and 09:00 on the 8th"
        );
        assert!(
            !same_day(T0, T0 + 9 * 3_600_000, -8 * 3_600),
            "Los Angeles: the 7th and the 8th"
        );
        assert_eq!(
            status(&with_code(CodeState::On), T0 + 15 * 3_600_000, 9 * 3_600),
            Status::On {
                suffix: "ABCDE".into(),
                checked: Checked::On(T0)
            },
            "midnight passed in Tokyo"
        );
    }

    #[test]
    fn the_buttons_follow_the_slice() {
        let none = actions(&pro(ProSource::None, None));
        assert_eq!(
            none,
            Actions {
                enter_code: true,
                ..Actions::default()
            }
        );
        let on = actions(&with_code(CodeState::On));
        assert!(on.remove_code && !on.enter_code && !on.check_again);
        let unchecked = actions(&with_code(CodeState::Unchecked));
        assert!(
            unchecked.check_again && unchecked.remove_code && !unchecked.enter_code && !unchecked.checking
        );
        let paused = actions(&with_code(CodeState::Paused));
        assert!(paused.check_again && paused.enter_code && paused.remove_code);
        let checking = actions(&with_code(CodeState::Checking));
        assert!(checking.check_again && checking.checking);
        let removed = actions(&with_code(CodeState::Removed));
        assert!(removed.enter_code && removed.remove_code && !removed.check_again);
        // Store builds that take no codes offer none of it.
        let store = ProSnapshot {
            codes: false,
            ..pro(ProSource::None, None)
        };
        assert_eq!(actions(&store), Actions::default());
        // Under Preview a kept code can still be removed, but is not checked from here.
        let preview = actions(&pro(ProSource::Preview, Some(code(CodeState::Unchecked))));
        assert!(preview.remove_code && !preview.check_again && !preview.enter_code);
    }

    #[test]
    fn enter_code_waits_for_the_answer() {
        let sent = pro(ProSource::None, None);
        assert_eq!(entry(&sent, 1), Entry::Waiting);
        let checking = ProSnapshot {
            version: 2,
            entering: true,
            ..sent.clone()
        };
        assert_eq!(entry(&checking, 1), Entry::Waiting, "Checking…");
        let refused = ProSnapshot {
            version: 3,
            code_error: Some(CodeError::NotListed),
            ..sent.clone()
        };
        assert_eq!(entry(&refused, 1), Entry::Refused(CodeError::NotListed));
        let accepted = ProSnapshot {
            version: 3,
            ..with_code(CodeState::On)
        };
        assert_eq!(entry(&accepted, 1), Entry::Accepted);
    }

    #[test]
    fn refusals_read_as_the_ui_reference_words_them() {
        assert_eq!(code_problem(CodeError::Malformed), CodeProblemWords::Malformed);
        assert_eq!(code_problem(CodeError::NotListed), CodeProblemWords::NotListed);
        assert_eq!(code_problem(CodeError::Offline), CodeProblemWords::Offline);
        assert_eq!(
            code_problem(CodeError::Unavailable),
            CodeProblemWords::Unavailable
        );
        assert_eq!(code_problem(CodeError::Invalid), CodeProblemWords::Invalid);
        assert!(!can_activate("  "));
        assert!(can_activate("ABCDE-FGHJK-MNPQR-STVWX"));
    }
}
