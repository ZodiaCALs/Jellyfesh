//! Several accounts per source (ADR-0029 §1), as the core's host keeps them
//! (`jf_plugin_host::accounts`), for Jellyfesh Web, which keeps each
//! account's secrets and kv values in the browser under
//! `<plugin>/<account>`.
//!
//! A plugin with `auth` keeps any number of signed-in accounts, one of them
//! active. Ids are `a1`, `a2`, … and never reused while the plugin stays
//! installed; people see names, never ids. A login that adds an account runs
//! in a new, *pending* account, which is not listed until the login ends: on
//! `Done` it joins the list and becomes active, replacing an older entry of
//! the same name; on failure or cancel it is deleted. Signing out removes an
//! account, and when it was the active one the first account left becomes
//! active. The single account of earlier versions becomes the first account.
//!
//! [`apply`] is the whole of it: a state, an action, and the new state with
//! the accounts whose secrets, kv values and lists the page must delete.

use serde::{Deserialize, Serialize};

/// One account.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Account {
    /// `a1`, `a2`, …
    pub id: String,
    /// The display name from the login's `Done`.
    pub name: String,
    /// A login is adding it: not listed, never active.
    pub pending: bool,
}

/// A source's accounts.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Accounts {
    /// In the order they were added.
    pub accounts: Vec<Account>,
    /// The active account's id.
    pub active: Option<String>,
    /// The number of the last id given.
    pub next: u32,
}

/// What happens to a source's accounts.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub enum Action {
    /// The page opened: the single account of an earlier version (its name)
    /// becomes the first account, and accounts left pending by a login that
    /// never ended are deleted.
    Open { legacy: Option<String> },
    /// A login starts adding an account.
    BeginAdd,
    /// A login ended with `Done { account: name }` in the account `id`.
    SignedIn { id: String, name: String },
    /// A login that was adding `id` failed or was cancelled.
    Cancel { id: String },
    /// Makes `id` the active account.
    Switch { id: String },
    /// Signs `id` out.
    SignOut { id: String },
}

/// The outcome of an [`Action`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Outcome {
    pub state: Accounts,
    /// Accounts whose secrets, kv values and kept lists are to be deleted.
    pub forget: Vec<String>,
    /// The account a [`Action::BeginAdd`] made, or the first account an
    /// [`Action::Open`] made from an earlier version's sign-in.
    pub id: Option<String>,
    /// Whether the action applied (a switch to an unknown account does not).
    pub ok: bool,
}

/// A listed account, as views show it: names, never ids.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Listed {
    pub id: String,
    pub name: String,
    pub active: bool,
}

impl Accounts {
    fn next_id(&mut self) -> String {
        self.next += 1;
        format!("a{}", self.next)
    }

    /// The listed accounts, in the order they were added (not one a login is
    /// adding).
    pub fn listed(&self) -> Vec<Listed> {
        self.accounts
            .iter()
            .filter(|a| !a.pending)
            .map(|a| Listed {
                id: a.id.clone(),
                name: a.name.clone(),
                active: self.active.as_deref() == Some(a.id.as_str()),
            })
            .collect()
    }

    /// The active account's name.
    pub fn active_name(&self) -> Option<&str> {
        let id = self.active.as_deref()?;
        self.accounts.iter().find(|a| a.id == id).map(|a| a.name.as_str())
    }

    /// Removes `id`; the first account left becomes active if it was.
    fn remove(&mut self, id: &str) -> bool {
        let Some(at) = self.accounts.iter().position(|a| a.id == id) else {
            return false;
        };
        self.accounts.remove(at);
        if self.active.as_deref() == Some(id) {
            self.active = self.accounts.iter().find(|a| !a.pending).map(|a| a.id.clone());
        }
        true
    }
}

/// Applies `action` to `state`.
pub fn apply(state: &Accounts, action: Action) -> Outcome {
    let mut state = state.clone();
    let mut forget = Vec::new();
    let mut id = None;
    let mut ok = true;
    match action {
        Action::Open { legacy } => {
            let leftovers: Vec<String> = state
                .accounts
                .iter()
                .filter(|a| a.pending)
                .map(|a| a.id.clone())
                .collect();
            for gone in leftovers {
                state.remove(&gone);
                forget.push(gone);
            }
            if let Some(name) = legacy
                && state.accounts.is_empty()
            {
                let first = state.next_id();
                state.accounts.push(Account {
                    id: first.clone(),
                    name,
                    pending: false,
                });
                state.active = Some(first.clone());
                id = Some(first);
            }
        }
        Action::BeginAdd => {
            let added = state.next_id();
            state.accounts.push(Account {
                id: added.clone(),
                name: String::new(),
                pending: true,
            });
            id = Some(added);
        }
        Action::SignedIn { id: signed, name } => {
            if state.accounts.iter().any(|a| a.id == signed) {
                let replaced: Vec<String> = state
                    .accounts
                    .iter()
                    .filter(|a| a.id != signed && !a.pending && a.name == name)
                    .map(|a| a.id.clone())
                    .collect();
                if let Some(account) = state.accounts.iter_mut().find(|a| a.id == signed) {
                    account.name = name;
                    account.pending = false;
                }
                state.active = Some(signed);
                for old in replaced {
                    state.remove(&old);
                    forget.push(old);
                }
            } else {
                ok = false;
            }
        }
        Action::Cancel { id: gone } => {
            let pending = state.accounts.iter().any(|a| a.id == gone && a.pending);
            if pending {
                state.remove(&gone);
                forget.push(gone);
            } else {
                ok = false;
            }
        }
        Action::Switch { id: to } => {
            if state.accounts.iter().any(|a| a.id == to && !a.pending) {
                state.active = Some(to);
            } else {
                ok = false;
            }
        }
        Action::SignOut { id: gone } => {
            if state.remove(&gone) {
                forget.push(gone);
            } else {
                ok = false;
            }
        }
    }
    Outcome {
        state,
        forget,
        id,
        ok,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(state: &Accounts) -> Vec<(String, bool)> {
        state.listed().into_iter().map(|a| (a.name, a.active)).collect()
    }

    fn added(state: &Accounts, name: &str) -> Accounts {
        let begun = apply(state, Action::BeginAdd);
        let id = begun.id.unwrap();
        assert!(
            begun.state.listed().iter().all(|a| a.id != id),
            "a pending account is not listed"
        );
        apply(
            &begun.state,
            Action::SignedIn {
                id,
                name: name.into(),
            },
        )
        .state
    }

    #[test]
    fn an_earlier_sign_in_becomes_the_first_account() {
        let opened = apply(
            &Accounts::default(),
            Action::Open {
                legacy: Some("Ann".into()),
            },
        );
        assert_eq!(opened.id.as_deref(), Some("a1"));
        assert_eq!(opened.state.active.as_deref(), Some("a1"));
        assert_eq!(names(&opened.state), vec![("Ann".into(), true)]);
        // Once is enough; a source never signed in has nothing to move.
        let again = apply(
            &opened.state,
            Action::Open {
                legacy: Some("Ann".into()),
            },
        );
        assert_eq!((again.id, again.state), (None, opened.state));
        assert_eq!(
            apply(&Accounts::default(), Action::Open { legacy: None }).state,
            Accounts::default()
        );
    }

    #[test]
    fn an_added_account_becomes_active_and_ids_are_never_reused() {
        let one = added(&Accounts::default(), "Ann");
        let two = added(&one, "Bob");
        assert_eq!(names(&two), vec![("Ann".into(), false), ("Bob".into(), true)]);
        let out = apply(&two, Action::SignOut { id: "a2".into() });
        assert_eq!(out.forget, vec!["a2".to_owned()]);
        let three = added(&out.state, "Cy");
        assert_eq!(three.accounts.last().unwrap().id, "a3", "a2 is not given again");
    }

    #[test]
    fn signing_in_again_with_the_same_name_replaces_the_older_entry() {
        let two = added(&added(&Accounts::default(), "Ann"), "Bob");
        let begun = apply(&two, Action::BeginAdd);
        let id = begun.id.clone().unwrap();
        let out = apply(
            &begun.state,
            Action::SignedIn {
                id,
                name: "Ann".into(),
            },
        );
        assert_eq!(out.forget, vec!["a1".to_owned()]);
        assert_eq!(
            names(&out.state),
            vec![("Bob".into(), false), ("Ann".into(), true)]
        );
        assert_eq!(out.state.active.as_deref(), Some("a3"));
    }

    #[test]
    fn a_cancelled_login_leaves_nothing_and_leftovers_go_when_the_page_opens() {
        let one = added(&Accounts::default(), "Ann");
        let begun = apply(&one, Action::BeginAdd);
        let id = begun.id.clone().unwrap();
        let cancelled = apply(&begun.state, Action::Cancel { id: id.clone() });
        assert_eq!(cancelled.forget, vec![id.clone()]);
        assert_eq!(names(&cancelled.state), names(&one));
        assert_eq!(cancelled.state.active.as_deref(), Some("a1"));
        // A login that never ended (the page closed): deleted when it opens again.
        let opened = apply(&begun.state, Action::Open { legacy: None });
        assert_eq!(opened.forget, vec![id]);
        assert_eq!(names(&opened.state), names(&one));
    }

    #[test]
    fn switching_and_signing_out() {
        let three = added(&added(&added(&Accounts::default(), "Ann"), "Bob"), "Cy");
        let switched = apply(&three, Action::Switch { id: "a1".into() });
        assert!(switched.ok && switched.forget.is_empty());
        assert_eq!(switched.state.active_name(), Some("Ann"));
        // Signing out the active account makes the first account left active.
        let out = apply(&switched.state, Action::SignOut { id: "a1".into() });
        assert_eq!(out.state.active_name(), Some("Bob"));
        // Signing out another one keeps the active one.
        let other = apply(&out.state, Action::SignOut { id: "a3".into() });
        assert_eq!(names(&other.state), vec![("Bob".into(), true)]);
        let last = apply(&other.state, Action::SignOut { id: "a2".into() });
        assert_eq!((last.state.active.clone(), last.state.listed().len()), (None, 0));
        // Unknown and pending accounts can't be switched to.
        assert!(!apply(&three, Action::Switch { id: "a9".into() }).ok);
        let begun = apply(&three, Action::BeginAdd);
        let pending = begun.id.clone().unwrap();
        assert!(!apply(&begun.state, Action::Switch { id: pending }).ok);
    }

    #[test]
    fn a_login_ending_in_a_gone_account_changes_nothing() {
        let one = added(&Accounts::default(), "Ann");
        let out = apply(
            &one,
            Action::SignedIn {
                id: "a7".into(),
                name: "Bob".into(),
            },
        );
        assert!(!out.ok);
        assert_eq!(out.state, one);
    }
}
