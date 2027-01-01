//! Jellyfesh Pro (ADR-0021, ADR-0032, ADR-0043; docs/ui.md "AI Lyrics,
//! Customize and Pro" and "Settings"): what Settings › Extensions › Jellyfesh
//! Pro says for the `Pro` slice (the status line, the code's expiry, and what
//! entering a code sends), which buttons it offers, and which message a
//! refused code shows. The core decides whether Pro is active and checks the
//! codes (with the Pro server, in builds that have one); this picks the words.
//!
//! From v0.1.2 (ADR-0054; docs/sign-in-this-device.md) a code entered earlier
//! may ask for this device to be signed in: what the offer says.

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
    /// A Pro Preview build: "Pro features are free in this preview build."
    Preview,
    /// "Jellyfesh Pro · Purchased".
    Purchased,
    /// "Pro is on · code …-ABCDE · checked today" (or "checked {date}"); with
    /// `signed_in`, "… · signed in on this device · …".
    On {
        suffix: String,
        checked: Checked,
        signed_in: bool,
    },
    /// "Checking your code…".
    Checking,
    /// "Couldn't check your code; Pro stays on until {date}."
    Unchecked { until_ms: i64 },
    /// "Pro is paused: …", saying why.
    Paused(CodeProblem),
    /// "Pro is paused: sign in this device to use your code."
    SignIn,
    /// "This code was removed, so Pro is off."
    Removed,
    /// "This code expired on {date}, so Pro is off." (the last moment it
    /// worked, ms since the epoch).
    Expired { last_ms: i64 },
    /// "This device was signed out of this code, so Pro is off. Enter the code
    /// again to sign it back in."
    SignedOut,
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
        ProSource::Code { .. } | ProSource::Account { .. } | ProSource::None => {}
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
            signed_in: code.signed_in,
        },
        CodeState::Checking => Status::Checking,
        CodeState::Unchecked => Status::Unchecked {
            until_ms: code.until_ms.unwrap_or(code.checked_at_ms),
        },
        // Whatever else is wrong, signing in is what turns it on again.
        CodeState::Paused if pro.sign_in.as_ref().is_some_and(|s| s.needed) => Status::SignIn,
        CodeState::Paused => Status::Paused(code.problem.unwrap_or(CodeProblem::Offline)),
        CodeState::Removed => Status::Removed,
        CodeState::Expired => Status::Expired {
            last_ms: code.expires_ms.unwrap_or(code.checked_at_ms + 1) - 1,
        },
        CodeState::SignedOut => Status::SignedOut,
    }
}

/// The line under the status while this device should be signed in and Pro
/// still works: "Sign in this device by {date} to keep Pro on." (ms since the
/// epoch).
pub fn sign_in_by(pro: &ProSnapshot) -> Option<i64> {
    pro.sign_in.as_ref().filter(|s| !s.needed).map(|s| s.until_ms)
}

/// What the Sign In This Device dialog shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Offer {
    /// "Jellyfesh Pro stays on until {date} without it, …"; `None`: "Jellyfesh
    /// Pro is paused until you sign in."
    pub until_ms: Option<i64>,
    /// The button reads "Signing In…".
    pub signing_in: bool,
    /// Why the last try failed.
    pub error: Option<CodeProblemWords>,
    /// The code is no longer in the keystore: Enter Code opens instead, and
    /// signs this device in.
    pub code_needed: bool,
}

pub fn offer(pro: &ProSnapshot) -> Option<Offer> {
    pro.sign_in.as_ref().map(|s| Offer {
        until_ms: (!s.needed).then_some(s.until_ms),
        signing_in: s.signing_in,
        error: s
            .error
            .filter(|_| !s.signing_in)
            .map(|e| code_problem(e, s.devices_in_use)),
        code_needed: s.code_needed,
    })
}

/// Whether the dialog opens by itself: the person has not seen the offer.
pub fn offers_itself(pro: &ProSnapshot) -> bool {
    pro.sign_in.as_ref().is_some_and(|s| s.prompt)
}

/// The line under the status while a code with an expiry works: "This code
/// works until {date}." (the last moment it works, ms since the epoch).
pub fn expiry(pro: &ProSnapshot) -> Option<i64> {
    if pro.preview || matches!(pro.source, ProSource::Store { .. }) {
        return None;
    }
    let code = pro.code.as_ref()?;
    let working = matches!(
        code.state,
        CodeState::On | CodeState::Checking | CodeState::Unchecked | CodeState::Paused
    );
    code.expires_ms.filter(|_| working).map(|at| at - 1)
}

/// What entering a code sends (ADR-0043 §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sent {
    /// "Entering a code signs this device in with the Jellyfesh Pro server: …"
    Server,
    /// "Jellyfesh checks a code by downloading the public list of valid codes; …"
    List,
}

pub fn sent(pro: &ProSnapshot) -> Option<Sent> {
    // With an account's Pro there is no code to enter.
    let account = matches!(pro.source, ProSource::Account { .. }) && pro.code.is_none();
    if pro.preview || !pro.codes || account {
        return None;
    }
    Some(if pro.signs_in { Sent::Server } else { Sent::List })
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
            Some(CodeState::Unchecked | CodeState::Paused | CodeState::Checking | CodeState::Expired)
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
    /// "This code has reached its device limit ({count}). Remove it from one of
    /// its devices, or ask the seller to sign one out."
    Limit { devices: Option<u32> },
    /// "This code has expired."
    Expired,
    /// "This code belongs to another account. Sign in to that one."
    Taken,
}

/// The words for a refused code; `devices_in_use` is the slice's count for a
/// code at its device limit.
pub fn code_problem(error: CodeError, devices_in_use: Option<u32>) -> CodeProblemWords {
    match error {
        CodeError::Malformed => CodeProblemWords::Malformed,
        CodeError::NotListed => CodeProblemWords::NotListed,
        CodeError::Taken => CodeProblemWords::Taken,
        CodeError::Offline => CodeProblemWords::Offline,
        CodeError::Unavailable => CodeProblemWords::Unavailable,
        CodeError::Invalid => CodeProblemWords::Invalid,
        CodeError::Limit => CodeProblemWords::Limit {
            devices: devices_in_use,
        },
        CodeError::Expired => CodeProblemWords::Expired,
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
    /// The code is kept, and Pro waits for this device to be signed in: the
    /// dialog that offers it follows.
    SignIn,
    /// Refused, and why.
    Refused(CodeError),
}

pub fn entry(pro: &ProSnapshot, sent_at: u64) -> Entry {
    if pro.version <= sent_at || pro.entering {
        return Entry::Waiting;
    }
    match pro.code_error {
        Some(error) => Entry::Refused(error),
        None if pro.active => Entry::Accepted,
        None if pro.sign_in.is_some() => Entry::SignIn,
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
            expires_ms: None,
            signed_in: false,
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
            devices_in_use: None,
            signs_in: false,
            sign_in: None,
            accounts: false,
            account: None,
            account_task: None,
            account_error: None,
            account_wait_ms: None,
            account_devices: None,
            sign_up: None,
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
                checked: Checked::Today,
                signed_in: false
            }
        );
        assert_eq!(
            status(&with_code(CodeState::On), T0 + DAY, 0),
            Status::On {
                suffix: "ABCDE".into(),
                checked: Checked::On(T0),
                signed_in: false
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
                checked: Checked::On(T0),
                signed_in: false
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
    fn a_code_entered_earlier_may_ask_for_this_device_to_be_signed_in() {
        let until = T0 + 14 * DAY;
        let sign_in = jf_core::ProSignIn {
            until_ms: until,
            needed: false,
            prompt: true,
            signing_in: false,
            error: None,
            devices_in_use: None,
            code_needed: false,
        };
        // Pro is still on: the usual line, and until when.
        let on = ProSnapshot {
            sign_in: Some(sign_in.clone()),
            ..with_code(CodeState::On)
        };
        assert!(matches!(status(&on, T0, 0), Status::On { .. }));
        assert_eq!(sign_in_by(&on), Some(until));
        assert!(offers_itself(&on));
        assert_eq!(offer(&on).unwrap().until_ms, Some(until));
        // That day has come: paused, whatever the last check said.
        let needed = ProSnapshot {
            sign_in: Some(jf_core::ProSignIn {
                needed: true,
                prompt: false,
                error: Some(CodeError::Limit),
                devices_in_use: Some(3),
                ..sign_in.clone()
            }),
            ..with_code(CodeState::Paused)
        };
        assert_eq!(status(&needed, T0, 0), Status::SignIn);
        assert_eq!(sign_in_by(&needed), None);
        assert!(!offers_itself(&needed));
        let shown = offer(&needed).unwrap();
        assert_eq!(shown.until_ms, None);
        assert_eq!(shown.error, Some(CodeProblemWords::Limit { devices: Some(3) }));
        // While it runs the last try's error is gone.
        let running = ProSnapshot {
            sign_in: Some(jf_core::ProSignIn {
                signing_in: true,
                ..needed.sign_in.clone().unwrap()
            }),
            ..needed.clone()
        };
        assert_eq!(offer(&running).unwrap().error, None);
        // A code just entered: kept, and Pro is not on yet.
        assert_eq!(entry(&ProSnapshot { version: 3, ..needed }, 1), Entry::SignIn);
        // Nothing to offer.
        assert_eq!(offer(&with_code(CodeState::On)), None);
    }

    #[test]
    fn refusals_read_as_the_ui_reference_words_them() {
        assert_eq!(
            code_problem(CodeError::Malformed, None),
            CodeProblemWords::Malformed
        );
        assert_eq!(
            code_problem(CodeError::NotListed, None),
            CodeProblemWords::NotListed
        );
        assert_eq!(code_problem(CodeError::Offline, None), CodeProblemWords::Offline);
        assert_eq!(
            code_problem(CodeError::Unavailable, None),
            CodeProblemWords::Unavailable
        );
        assert_eq!(code_problem(CodeError::Invalid, None), CodeProblemWords::Invalid);
        assert_eq!(
            code_problem(CodeError::Limit, Some(3)),
            CodeProblemWords::Limit { devices: Some(3) }
        );
        assert_eq!(code_problem(CodeError::Expired, None), CodeProblemWords::Expired);
        assert_eq!(code_problem(CodeError::Taken, None), CodeProblemWords::Taken);
        assert!(!can_activate("  "));
        assert!(can_activate("ABCDE-FGHJK-MNPQR-STVWX"));
    }

    #[test]
    fn the_pro_server_s_lines_follow_the_slice() {
        // Signed in with the Pro server, with an expiry.
        let expires = T0 + 30 * DAY;
        let signed_in = ProSnapshot {
            signs_in: true,
            code: Some(ProCodeStatus {
                signed_in: true,
                expires_ms: Some(expires),
                ..code(CodeState::On)
            }),
            ..with_code(CodeState::On)
        };
        assert_eq!(
            status(&signed_in, T0 + 60_000, 0),
            Status::On {
                suffix: "ABCDE".into(),
                checked: Checked::Today,
                signed_in: true
            }
        );
        assert_eq!(expiry(&signed_in), Some(expires - 1), "the last moment it works");
        assert_eq!(sent(&signed_in), Some(Sent::Server));
        assert_eq!(sent(&with_code(CodeState::On)), Some(Sent::List));
        assert_eq!(sent(&pro(ProSource::Preview, None)), None);
        let account = ProSource::Account { name: "mira".into() };
        assert_eq!(sent(&pro(account, None)), None, "no code is entered then");
        assert_eq!(
            sent(&ProSnapshot {
                codes: false,
                ..pro(ProSource::None, None)
            }),
            None
        );
        // Expired: its own line, Check Again (an extension brings it back) and Enter Code….
        let expired = ProSnapshot {
            code: Some(ProCodeStatus {
                expires_ms: Some(expires),
                ..code(CodeState::Expired)
            }),
            ..with_code(CodeState::Expired)
        };
        assert_eq!(
            status(&expired, expires, 0),
            Status::Expired { last_ms: expires - 1 }
        );
        assert_eq!(expiry(&expired), None);
        let buttons = actions(&expired);
        assert!(buttons.check_again && buttons.enter_code && buttons.remove_code);
        // Signed out by the owner: Enter Code… signs it back in; nothing to check.
        let out = with_code(CodeState::SignedOut);
        assert_eq!(status(&out, T0, 0), Status::SignedOut);
        let buttons = actions(&out);
        assert!(buttons.enter_code && buttons.remove_code && !buttons.check_again);
    }
}
