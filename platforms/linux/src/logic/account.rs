//! Accounts of Jellyfesh Pro (ADR-0057; docs/accounts.md): what the `Pro` slice's
//! account says in Settings, what its sheets show when, and how a sign-in ended. The
//! rules, the requests and the checks are the core's; this picks what is said, and
//! `ui::account` has the words.

use jf_core::{
    AccountDevice, AccountError, AccountState, AccountTask, CodeProblem, ProAccount, ProSnapshot, ProSource,
    SignUp,
};

use crate::logic::comments::{self, Ago};
use crate::logic::pro::{Checked, same_day};

/// The line for the account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    /// "Signed in as {name} · Pro is on · checked today" (or "checked {date}").
    On { name: String, checked: Checked },
    /// "Signed in as {name}. This account has no Pro yet."
    NoPro { name: String },
    /// "Checking your account…"
    Checking,
    /// "Couldn't check your account; Pro stays on until {date}."
    Unchecked { until_ms: i64 },
    /// "Pro is paused: …", saying why.
    Paused(CodeProblem),
    /// "Signed in as {name}. Pro of this account ended on {date}." (the last moment it
    /// worked, ms since the epoch).
    Expired { name: String, last_ms: i64 },
    /// "This device was signed out of {name}, so Pro is off. Sign in again to use it
    /// here."
    SignedOut { name: String },
}

/// The account's line at `now_ms`, in a time zone `utc_offset_s` east of UTC.
pub fn line(account: &ProAccount, now_ms: i64, utc_offset_s: i64) -> Line {
    let name = account.name.clone();
    let at = account.checked_at_ms;
    match account.state {
        AccountState::On => Line::On {
            name,
            checked: if same_day(at, now_ms, utc_offset_s) {
                Checked::Today
            } else {
                Checked::On(at)
            },
        },
        AccountState::NoPro => Line::NoPro { name },
        AccountState::Checking => Line::Checking,
        AccountState::Unchecked => Line::Unchecked {
            until_ms: account.until_ms.unwrap_or(at),
        },
        AccountState::Paused => Line::Paused(account.problem.unwrap_or(CodeProblem::Offline)),
        AccountState::Expired => Line::Expired {
            name,
            last_ms: account.expires_ms.unwrap_or(at + 1) - 1,
        },
        AccountState::SignedOut => Line::SignedOut { name },
    }
}

/// "Pro of this account works until {date}.", under the line while it does and has an
/// end: the last moment it works, ms since the epoch.
pub fn works_until(account: &ProAccount) -> Option<i64> {
    let works = matches!(account.state, AccountState::On | AccountState::Unchecked);
    account.expires_ms.filter(|_| works).map(|at| at - 1)
}

/// Why Check Again failed for an account whose line does not say it.
pub fn check_failed(account: &ProAccount) -> Option<AccountError> {
    let silent = matches!(account.state, AccountState::NoPro | AccountState::Expired);
    account.problem.filter(|_| silent).map(|problem| match problem {
        CodeProblem::Offline => AccountError::Offline,
        CodeProblem::Unavailable => AccountError::Unavailable,
        CodeProblem::Invalid => AccountError::Invalid,
    })
}

/// What Settings › Extensions › Jellyfesh Pro offers for accounts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Offers {
    /// Sign In…: without Pro, and after this device was signed out.
    pub sign_in: bool,
    /// Your Account…
    pub your_account: bool,
    /// "Your password was made for you. Choose your own." with Change Password….
    pub choose_password: bool,
    /// Check Again, and whether a check runs already.
    pub check_again: bool,
    pub checking: bool,
    /// Sign Out…
    pub sign_out: bool,
}

pub fn offers(pro: &ProSnapshot) -> Offers {
    let sold = matches!(pro.source, ProSource::Store { .. });
    let Some(account) = pro.account.as_ref().filter(|_| pro.accounts) else {
        return Offers {
            sign_in: pro.accounts && !pro.active && !sold,
            ..Offers::default()
        };
    };
    let here = account.state != AccountState::SignedOut;
    Offers {
        sign_in: !here,
        your_account: here,
        choose_password: here && account.temporary_password,
        check_again: here && account.state != AccountState::On,
        checking: account.state == AccountState::Checking,
        sign_out: true,
    }
}

// ---- The sheet that signs in ------------------------------------------------------------

/// Whether Make an Account… is there: until the server says that only the seller makes
/// them.
pub fn can_make(pro: &ProSnapshot) -> bool {
    pro.sign_up != Some(SignUp::Closed)
}

/// What Make an Account says about a code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeField {
    /// This device has one, which goes along.
    Kept,
    /// "Code": the server asks for one.
    Needed,
    /// "Code (Optional)".
    Optional,
}

pub fn code_field(pro: &ProSnapshot) -> CodeField {
    match pro.sign_up {
        _ if pro.code.is_some() => CodeField::Kept,
        Some(SignUp::WithCode) => CodeField::Needed,
        _ => CodeField::Optional,
    }
}

/// Whether the button can be pressed: the fields that must be are filled. Whether the
/// name and the password can be ones is the core's to say.
pub fn can_sign_in(name: &str, password: &str) -> bool {
    !name.trim().is_empty() && !password.is_empty()
}

/// [`can_sign_in`] for a new account, with what was typed as its code.
pub fn can_make_with(name: &str, password: &str, field: CodeField, code: &str) -> bool {
    can_sign_in(name, password) && (field != CodeField::Needed || !code.trim().is_empty())
}

/// The code to send with a new account: what was typed, where there is a field.
pub fn code_to_send(field: CodeField, code: &str) -> Option<String> {
    let code = code.trim();
    (field != CodeField::Kept && !code.is_empty()).then(|| code.to_owned())
}

/// How something asked of the account ended, from the `Pro` slice after it was sent at
/// slice version `sent_at`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    /// The core has not answered yet.
    Not,
    Done,
    /// The server has signed this device out meanwhile.
    SignedOut,
    Failed(AccountError),
}

pub fn ended(pro: &ProSnapshot, sent_at: u64) -> Ended {
    if pro.version <= sent_at || pro.account_task.is_some_and(|t| t != AccountTask::LookingUp) {
        return Ended::Not;
    }
    if let Some(error) = pro.account_error {
        return Ended::Failed(error);
    }
    match pro.account.as_ref().map(|a| a.state) {
        Some(AccountState::SignedOut) => Ended::SignedOut,
        _ => Ended::Done,
    }
}

/// The minutes to wait after too many tries, at least one.
pub fn minutes(wait_ms: Option<i64>) -> i64 {
    let wait = wait_ms.unwrap_or(0).max(0);
    (wait.div_euclid(60_000) + i64::from(wait.rem_euclid(60_000) > 0)).max(1)
}

// ---- Devices -------------------------------------------------------------------------------

/// A device as its row says it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    pub id: String,
    /// Its model and system; the platform's own name where it told neither.
    pub title: String,
    /// "Jellyfesh {version} · last used {time}": the version, if it told one.
    pub version: Option<String>,
    pub used: Ago,
    pub last_ms: i64,
    pub here: bool,
}

/// The account's devices for their list: this one first, then the last used.
pub fn devices(all: &[AccountDevice], now_ms: i64) -> Vec<Device> {
    let text = |text: &str| Some(text.trim().to_owned()).filter(|t| !t.is_empty());
    let mut rows: Vec<Device> = all
        .iter()
        .map(|device| {
            let told = [text(&device.model), text(&device.os)];
            let told: Vec<String> = told.into_iter().flatten().collect();
            Device {
                id: device.id.clone(),
                title: if told.is_empty() {
                    platform_name(&device.platform).to_owned()
                } else {
                    told.join(" · ")
                },
                version: text(&device.app),
                // "last used 1 minute ago", where "just now" would need its own words.
                used: match comments::ago(now_ms, device.last_ms) {
                    Ago::JustNow => Ago::Minutes(1),
                    used => used,
                },
                last_ms: device.last_ms,
                here: device.this_device,
            }
        })
        .collect();
    // They come with the last used first.
    rows.sort_by_key(|device| !device.here);
    rows
}

/// A platform's own name, the same in every language.
fn platform_name(platform: &str) -> &str {
    match platform {
        "macos" => "macOS",
        "windows" => "Windows",
        "linux" => "Linux",
        "android" => "Android",
        "web" => "Jellyfesh Web",
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use jf_core::{CodeState, ProCodeStatus, Store};

    use super::*;

    const DAY: i64 = 86_400_000;
    /// 2026-12-08T00:00:00Z.
    const T0: i64 = 1_796_688_000_000;

    fn account(state: AccountState) -> ProAccount {
        ProAccount {
            name: "mira".into(),
            state,
            checked_at_ms: T0,
            until_ms: (state == AccountState::Unchecked).then_some(T0 + 14 * DAY),
            problem: matches!(state, AccountState::Unchecked | AccountState::Paused)
                .then_some(CodeProblem::Unavailable),
            expires_ms: None,
            devices: 2,
            limit: Some(3),
            from_code: false,
            temporary_password: false,
        }
    }

    fn pro(account: Option<ProAccount>) -> ProSnapshot {
        let works = account
            .as_ref()
            .filter(|a| matches!(a.state, AccountState::On | AccountState::Unchecked));
        ProSnapshot {
            version: 1,
            active: works.is_some(),
            preview: false,
            source: works.map_or(ProSource::None, |a| ProSource::Account { name: a.name.clone() }),
            stores: Vec::new(),
            codes: true,
            code: None,
            entering: false,
            code_error: None,
            devices_in_use: None,
            signs_in: true,
            sign_in: None,
            accounts: true,
            account,
            account_task: None,
            account_error: None,
            account_wait_ms: None,
            account_devices: None,
            sign_up: None,
        }
    }

    fn code() -> ProCodeStatus {
        ProCodeStatus {
            suffix: "ABCDE".into(),
            state: CodeState::On,
            checked_at_ms: T0,
            until_ms: None,
            problem: None,
            check_at_launch: true,
            expires_ms: None,
            signed_in: true,
        }
    }

    #[test]
    fn the_line_says_who_and_what() {
        let of = |state| line(&account(state), T0 + 3_600_000, 0);
        let name = || "mira".to_owned();
        assert_eq!(
            of(AccountState::On),
            Line::On {
                name: name(),
                checked: Checked::Today
            }
        );
        assert_eq!(
            line(&account(AccountState::On), T0 + 2 * DAY, 0),
            Line::On {
                name: name(),
                checked: Checked::On(T0)
            }
        );
        assert_eq!(of(AccountState::NoPro), Line::NoPro { name: name() });
        assert_eq!(of(AccountState::Checking), Line::Checking);
        assert_eq!(
            of(AccountState::Unchecked),
            Line::Unchecked {
                until_ms: T0 + 14 * DAY
            }
        );
        assert_eq!(of(AccountState::Paused), Line::Paused(CodeProblem::Unavailable));
        assert_eq!(of(AccountState::SignedOut), Line::SignedOut { name: name() });
        let ended = ProAccount {
            expires_ms: Some(T0 - DAY),
            ..account(AccountState::Expired)
        };
        assert_eq!(
            line(&ended, T0, 0),
            Line::Expired {
                name: name(),
                last_ms: T0 - DAY - 1
            },
            "the day of the last moment it worked"
        );
    }

    #[test]
    fn under_the_line() {
        let ends = |state| {
            works_until(&ProAccount {
                expires_ms: Some(T0 + DAY),
                ..account(state)
            })
        };
        assert_eq!(ends(AccountState::On), Some(T0 + DAY - 1));
        assert_eq!(ends(AccountState::Unchecked), Some(T0 + DAY - 1));
        assert_eq!(ends(AccountState::Paused), None);
        assert_eq!(works_until(&account(AccountState::On)), None);
        // Check Again failed for one without Pro, whose line says nothing of it.
        let without = ProAccount {
            problem: Some(CodeProblem::Offline),
            ..account(AccountState::NoPro)
        };
        assert_eq!(check_failed(&without), Some(AccountError::Offline));
        assert_eq!(
            check_failed(&account(AccountState::Paused)),
            None,
            "its line does"
        );
        assert_eq!(check_failed(&account(AccountState::NoPro)), None);
    }

    #[test]
    fn what_settings_offers() {
        // Nobody signed in, without Pro.
        let none = offers(&pro(None));
        assert_eq!(
            none,
            Offers {
                sign_in: true,
                ..Offers::default()
            }
        );
        // With a code, or from a store, or where the build has no accounts.
        let on = ProSnapshot {
            active: true,
            ..pro(None)
        };
        assert_eq!(offers(&on), Offers::default());
        let store = ProSnapshot {
            source: ProSource::Store {
                store: Store::MicrosoftStore,
            },
            ..pro(None)
        };
        assert_eq!(offers(&store), Offers::default());
        let no_accounts = ProSnapshot {
            accounts: false,
            ..pro(None)
        };
        assert_eq!(offers(&no_accounts), Offers::default());

        let of = |state| offers(&pro(Some(account(state))));
        let on = of(AccountState::On);
        assert!(on.your_account && on.sign_out && !on.check_again && !on.sign_in);
        for state in [
            AccountState::NoPro,
            AccountState::Unchecked,
            AccountState::Paused,
            AccountState::Expired,
        ] {
            let shown = of(state);
            assert!(
                shown.your_account && shown.sign_out && !shown.sign_in,
                "{state:?}"
            );
            assert!(shown.check_again && !shown.checking, "{state:?}");
        }
        assert!(of(AccountState::Checking).checking);
        // Signed out elsewhere: in again, or forgotten here.
        let out = of(AccountState::SignedOut);
        assert!(out.sign_in && out.sign_out && !out.your_account && !out.check_again);
        let temporary = ProAccount {
            temporary_password: true,
            ..account(AccountState::On)
        };
        assert!(offers(&pro(Some(temporary))).choose_password);
    }

    #[test]
    fn making_an_account_asks_for_a_code_as_the_server_wants_it() {
        let with = |sign_up| ProSnapshot { sign_up, ..pro(None) };
        assert_eq!(code_field(&with(None)), CodeField::Optional);
        assert_eq!(code_field(&with(Some(SignUp::Open))), CodeField::Optional);
        assert_eq!(code_field(&with(Some(SignUp::WithCode))), CodeField::Needed);
        let kept = ProSnapshot {
            code: Some(code()),
            ..with(Some(SignUp::WithCode))
        };
        assert_eq!(code_field(&kept), CodeField::Kept);
        assert!(can_make(&with(None)) && can_make(&with(Some(SignUp::WithCode))));
        assert!(!can_make(&with(Some(SignUp::Closed))));

        assert!(can_sign_in(" mira ", "secret"));
        assert!(!can_sign_in("  ", "secret") && !can_sign_in("mira", ""));
        assert!(!can_make_with("mira", "secret", CodeField::Needed, " "));
        assert!(can_make_with("mira", "secret", CodeField::Optional, ""));
        assert_eq!(
            code_to_send(CodeField::Needed, " ABCDE "),
            Some("ABCDE".to_owned())
        );
        assert_eq!(code_to_send(CodeField::Optional, " "), None);
        assert_eq!(code_to_send(CodeField::Kept, "ABCDE"), None);
    }

    #[test]
    fn what_was_asked_ends_when_the_core_says_so() {
        let sent = pro(None);
        assert_eq!(ended(&sent, 1), Ended::Not);
        let running = ProSnapshot {
            version: 2,
            account_task: Some(AccountTask::SigningIn),
            ..sent.clone()
        };
        assert_eq!(ended(&running, 1), Ended::Not);
        let wrong = ProSnapshot {
            version: 3,
            account_error: Some(AccountError::Wrong),
            ..sent.clone()
        };
        assert_eq!(ended(&wrong, 1), Ended::Failed(AccountError::Wrong));
        let inside = ProSnapshot {
            version: 3,
            ..pro(Some(account(AccountState::NoPro)))
        };
        assert_eq!(ended(&inside, 1), Ended::Done);
        let out = ProSnapshot {
            version: 3,
            ..pro(Some(account(AccountState::SignedOut)))
        };
        assert_eq!(ended(&out, 1), Ended::SignedOut);
    }

    #[test]
    fn how_long_to_wait() {
        assert_eq!(minutes(Some(60_000)), 1);
        assert_eq!(minutes(Some(60_001)), 2);
        assert_eq!(minutes(Some(900_000)), 15);
        assert_eq!(minutes(Some(3)), 1);
        assert_eq!(minutes(None), 1);
    }

    #[test]
    fn this_device_stands_first() {
        let device = |id: &str, os: &str, model: &str, this_device| AccountDevice {
            id: id.into(),
            platform: "windows".into(),
            os: os.into(),
            model: model.into(),
            app: "0.2.0".into(),
            first_ms: T0 - DAY,
            last_ms: T0 - 5 * 60_000,
            this_device,
        };
        let all = [
            device("a", "Windows 11", "Surface", false),
            device("b", "", "", false),
            AccountDevice {
                last_ms: T0,
                ..device("c", "GNOME 51", "", true)
            },
        ];
        let rows = devices(&all, T0);
        let titles: Vec<&str> = rows.iter().map(|d| d.title.as_str()).collect();
        assert_eq!(titles, ["GNOME 51", "Surface · Windows 11", "Windows"]);
        assert!(rows[0].here && !rows[1].here);
        assert_eq!((rows[0].used, rows[1].used), (Ago::Minutes(1), Ago::Minutes(5)));
        assert_eq!(rows[0].version.as_deref(), Some("0.2.0"));
    }
}
