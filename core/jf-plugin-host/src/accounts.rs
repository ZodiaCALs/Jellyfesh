//! Several accounts per plugin (ADR-0029 §1).
//!
//! A plugin with `auth` keeps any number of signed-in accounts, one of them
//! active. Each has its own secrets (`jellyfesh/<plugin>/<account>/<name>`),
//! kv values and cookie jar (`data/<plugin>/accounts/<account>/`), its
//! [`Space`]; a plugin without accounts uses the plugin-wide ones. Every
//! instance belongs to one owner ([`Owner`]) for its whole life, because
//! plugins keep what they read in memory: a call for another owner starts a
//! fresh instance ([`crate::plugin::JobContext`]).
//!
//! The single account of earlier versions becomes the first account
//! ([`migrate`]): its files move when the host starts, its secrets the first
//! time each is used.

use std::collections::BTreeSet;
use std::sync::Arc;

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};

use crate::cookies::CookieJar;
use crate::secrets::{COOKIE_KEY_NAME, SecretError, account_key, secret_key};
use crate::services::Services;
use crate::storage::{KvStore, PluginPaths, PluginState};
use crate::types::AccountInfo;

/// Whose secrets and files a call uses: an account's id, or `None` for the
/// plugin's own (a plugin without accounts).
pub(crate) type Owner = Option<String>;

/// What the host remembers about one account.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct AccountState {
    /// `a1`, `a2`, …: never reused while the plugin stays installed.
    pub id: String,
    /// The display name from the login's `Done`.
    pub name: String,
    /// Names of its secrets, so signing out can delete them.
    pub secret_names: BTreeSet<String>,
    /// It is the single account of an earlier version, whose secrets were
    /// kept under the plugin-wide keys.
    pub migrated: bool,
    /// Its secrets still under the plugin-wide key (each moves on first use).
    pub legacy: BTreeSet<String>,
    /// A login is adding it: not listed, never active.
    pub pending: bool,
}

/// One owner's kv values and cookie jar, shared by its instances.
#[derive(Debug)]
pub(crate) struct Space {
    pub owner: Owner,
    pub kv: Mutex<KvStore>,
    pub cookies: Arc<CookieJar>,
}

/// Moves the single account of an earlier version into the first account:
/// its name and secret names, and its kv values and cookie jar into the
/// account's folder. Its secrets move the first time each is used
/// ([`Services::get_secret`]). Returns whether the state changed.
pub(crate) fn migrate(state: &mut PluginState, paths: &PluginPaths) -> bool {
    let Some(name) = state.account.take() else {
        return false;
    };
    let id = next_id(state);
    let secret_names = std::mem::take(&mut state.secret_names);
    let mut legacy = secret_names.clone();
    legacy.insert(COOKIE_KEY_NAME.to_owned());
    state.accounts.push(AccountState {
        id: id.clone(),
        name,
        secret_names,
        migrated: true,
        legacy,
        pending: false,
    });
    state.active = Some(id.clone());
    let dir = paths.account(&id);
    if let Err(error) = std::fs::create_dir_all(&dir) {
        tracing::warn!(%error, "could not make the first account's folder");
    }
    for (from, to) in [
        (paths.kv(), dir.join("kv.json")),
        (paths.cookies(), dir.join("cookies.jar")),
    ] {
        if from.exists()
            && let Err(error) = std::fs::rename(&from, &to)
        {
            tracing::warn!(%error, "could not move a file into the first account");
        }
    }
    true
}

/// A new account id.
pub(crate) fn next_id(state: &mut PluginState) -> String {
    state.next_account += 1;
    format!("a{}", state.next_account)
}

impl Services {
    /// Whose space calls use now: the active account, or the plugin's own
    /// when it has none.
    pub(crate) fn active(&self) -> Owner {
        self.state().active
    }

    /// The listed accounts (not the one a login is adding).
    pub(crate) fn accounts(&self) -> Vec<AccountInfo> {
        let state = self.state();
        state
            .accounts
            .iter()
            .filter(|a| !a.pending)
            .map(|a| AccountInfo {
                id: a.id.clone(),
                name: a.name.clone(),
                active: state.active.as_deref() == Some(a.id.as_str()),
            })
            .collect()
    }

    /// The space of `owner`, made on first use.
    pub(crate) fn space(&self, owner: &Owner) -> Arc<Space> {
        if let Some(space) = self.spaces.lock().get(owner) {
            return space.clone();
        }
        let (dir, key, legacy) = match owner {
            None => (
                self.paths.data.clone(),
                secret_key(&self.id, COOKIE_KEY_NAME),
                None,
            ),
            Some(account) => {
                let moved_jar = self
                    .state()
                    .accounts
                    .iter()
                    .any(|a| &a.id == account && a.migrated);
                (
                    self.paths.account(account),
                    account_key(&self.id, account, COOKIE_KEY_NAME),
                    moved_jar.then(|| secret_key(&self.id, COOKIE_KEY_NAME)),
                )
            }
        };
        let space = Arc::new(Space {
            owner: owner.clone(),
            kv: Mutex::new(KvStore::new(dir.join("kv.json"))),
            cookies: Arc::new(CookieJar::new(
                &self.id,
                dir.join("cookies.jar"),
                self.secrets.clone(),
                key,
                legacy,
            )),
        });
        self.spaces.lock().entry(owner.clone()).or_insert(space).clone()
    }

    /// The keystore key of `owner`'s secret `name`.
    fn key_of(&self, owner: &Owner, name: &str) -> String {
        match owner {
            None => secret_key(&self.id, name),
            Some(account) => account_key(&self.id, account, name),
        }
    }

    /// Whether `owner`'s secret `name` is still under the plugin-wide key.
    fn is_legacy(&self, owner: &Owner, name: &str) -> bool {
        owner.as_ref().is_some_and(|id| {
            self.state()
                .accounts
                .iter()
                .any(|a| &a.id == id && a.legacy.contains(name))
        })
    }

    /// Changes `owner`'s record: the plugin-wide one (`None`) or an account's.
    fn update_owner(&self, owner: &Owner, f: impl FnOnce(&mut BTreeSet<String>, &mut BTreeSet<String>)) {
        let mut none = BTreeSet::new();
        self.update_state(|state| match owner {
            None => f(&mut state.secret_names, &mut none),
            Some(id) => {
                if let Some(account) = state.accounts.iter_mut().find(|a| &a.id == id) {
                    f(&mut account.secret_names, &mut account.legacy);
                }
            }
        });
    }

    /// Reads `owner`'s secret `name`. One still under the plugin-wide key
    /// moves first: written under the account's key, then deleted there (a
    /// failed write leaves it where it was, still answering).
    pub(crate) fn get_secret(&self, owner: &Owner, name: &str) -> Result<Option<String>, SecretError> {
        let key = self.key_of(owner, name);
        if self.is_legacy(owner, name) {
            let old = secret_key(&self.id, name);
            if let Some(value) = self.secrets.get(&old)? {
                if self.secrets.set(&key, &value).is_ok() {
                    let _ = self.secrets.delete(&old);
                    self.update_owner(owner, |_, legacy| {
                        legacy.remove(name);
                    });
                }
                return Ok(Some(value));
            }
            self.update_owner(owner, |_, legacy| {
                legacy.remove(name);
            });
        }
        self.secrets.get(&key)
    }

    /// Writes `owner`'s secret `name` and remembers the name.
    pub(crate) fn set_secret(&self, owner: &Owner, name: &str, value: &str) -> Result<(), SecretError> {
        self.secrets.set(&self.key_of(owner, name), value)?;
        let legacy = self.is_legacy(owner, name);
        if legacy {
            let _ = self.secrets.delete(&secret_key(&self.id, name));
        }
        let known = match owner {
            None => self.state().secret_names.contains(name),
            Some(id) => self
                .state()
                .accounts
                .iter()
                .any(|a| &a.id == id && a.secret_names.contains(name)),
        };
        if legacy || !known {
            self.update_owner(owner, |names, legacy| {
                names.insert(name.to_owned());
                legacy.remove(name);
            });
        }
        Ok(())
    }

    /// Deletes `owner`'s secret `name`.
    pub(crate) fn delete_secret(&self, owner: &Owner, name: &str) -> Result<(), SecretError> {
        self.secrets.delete(&self.key_of(owner, name))?;
        if self.is_legacy(owner, name) {
            self.secrets.delete(&secret_key(&self.id, name))?;
        }
        self.update_owner(owner, |names, legacy| {
            names.remove(name);
            legacy.remove(name);
        });
        Ok(())
    }

    /// Deletes `owner`'s secrets and cookie jar. An account also loses its
    /// kv values and folder and leaves the list; when it was the active one,
    /// the first account left becomes active. The plugin's own space (no
    /// account) keeps its kv values, as logout always has.
    pub(crate) fn forget(&self, owner: &Owner) {
        let space = self.space(owner);
        let (names, migrated) = self.update_state(|state| match owner {
            None => {
                state.account = None;
                (std::mem::take(&mut state.secret_names), false)
            }
            Some(id) => {
                let Some(at) = state.accounts.iter().position(|a| &a.id == id) else {
                    return (BTreeSet::new(), false);
                };
                let gone = state.accounts.remove(at);
                if state.active.as_ref() == Some(id) {
                    state.active = state.accounts.iter().find(|a| !a.pending).map(|a| a.id.clone());
                }
                let mut names = gone.secret_names;
                names.extend(gone.legacy);
                names.remove(COOKIE_KEY_NAME);
                (names, gone.migrated)
            }
        });
        for name in &names {
            if let Err(error) = self.secrets.delete(&self.key_of(owner, name)) {
                tracing::warn!(plugin = %self.id, %error, "could not delete a secret");
            }
            if migrated {
                let _ = self.secrets.delete(&secret_key(&self.id, name));
            }
        }
        space.cookies.clear();
        if let Some(id) = owner {
            space.kv.lock().clear();
            let _ = std::fs::remove_dir_all(self.paths.account(id));
            self.spaces.lock().remove(owner);
        }
    }

    /// Deletes every account, the one a login was adding included, and the
    /// plugin's own secrets, cookie jar and kv values (uninstall).
    pub(crate) fn forget_all(&self) {
        let accounts: Vec<String> = self.state().accounts.iter().map(|a| a.id.clone()).collect();
        for id in accounts {
            self.forget(&Some(id));
        }
        self.forget(&None);
        self.space(&None).kv.lock().clear();
    }

    /// Accounts left `pending` by a login that never ended (the app quit
    /// meanwhile): deleted like a cancelled login's.
    pub(crate) fn forget_leftovers(&self) {
        let leftovers: Vec<String> = self
            .state()
            .accounts
            .iter()
            .filter(|a| a.pending)
            .map(|a| a.id.clone())
            .collect();
        for id in leftovers {
            self.forget(&Some(id));
        }
    }

    /// Starts the account a login adds: a new id, an empty space.
    pub(crate) fn add_pending(&self) -> String {
        self.update_state(|state| {
            let id = next_id(state);
            state.accounts.push(AccountState {
                id: id.clone(),
                pending: true,
                ..AccountState::default()
            });
            id
        })
    }

    /// A login ended with `Done { account: name }` in `owner`'s space. An
    /// added account joins the list and becomes active, replacing an older
    /// entry of the same name; a login to an existing account renames it.
    pub(crate) fn signed_in(&self, owner: &Owner, name: &str) {
        let Some(id) = owner else {
            self.update_state(|state| state.account = Some(name.to_owned()));
            return;
        };
        let replaced = self.update_state(|state| {
            let replaced: Vec<String> = state
                .accounts
                .iter()
                .filter(|a| &a.id != id && !a.pending && a.name == name)
                .map(|a| a.id.clone())
                .collect();
            if let Some(account) = state.accounts.iter_mut().find(|a| &a.id == id) {
                account.name = name.to_owned();
                account.pending = false;
                state.active = Some(id.clone());
            }
            replaced
        });
        for old in replaced {
            self.forget(&Some(old));
        }
    }

    /// Makes `account` the active one; `false` when there is no such account.
    pub(crate) fn switch_to(&self, account: &str) -> bool {
        self.update_state(|state| {
            let known = state.accounts.iter().any(|a| a.id == account && !a.pending);
            if known {
                state.active = Some(account.to_owned());
            }
            known
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_single_account_of_an_earlier_version_becomes_the_first() {
        let dir = tempfile::tempdir().unwrap();
        let paths = PluginPaths::new(dir.path(), "org.example.a");
        std::fs::create_dir_all(&paths.data).unwrap();
        std::fs::write(paths.kv(), b"{}").unwrap();
        std::fs::write(paths.cookies(), b"jar").unwrap();
        let mut state = PluginState {
            account: Some("Ann".into()),
            secret_names: ["token".to_owned()].into(),
            ..PluginState::default()
        };
        assert!(migrate(&mut state, &paths));
        assert_eq!(state.account, None);
        assert!(state.secret_names.is_empty());
        assert_eq!(state.active.as_deref(), Some("a1"));
        let first = &state.accounts[0];
        assert_eq!((first.id.as_str(), first.name.as_str()), ("a1", "Ann"));
        assert!(first.migrated && !first.pending);
        assert!(first.legacy.contains("token") && first.legacy.contains(COOKIE_KEY_NAME));
        assert!(paths.account("a1").join("kv.json").is_file());
        assert!(paths.account("a1").join("cookies.jar").is_file());
        assert!(!paths.kv().exists() && !paths.cookies().exists());
        // Once is enough; a plugin never signed in has nothing to move.
        assert!(!migrate(&mut state, &paths));
        assert!(!migrate(&mut PluginState::default(), &paths));
        assert_eq!(next_id(&mut state), "a2");
    }
}
