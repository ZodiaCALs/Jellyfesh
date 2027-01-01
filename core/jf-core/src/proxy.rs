//! The Proxy setting at work: the address tidied, its password in the
//! keystore, and both handed to everything that fetches (`jf_net::shared`).

use std::sync::Arc;

use jf_net::{ProxyChoice, parse_proxy, plain_address};
use jf_plugin_host::SecretStore;
use serde::{Deserialize, Serialize};
use url::Url;

use crate::types::{ProxyMode, ProxySettings};

/// The keystore entry of the proxy's password. Plugin ids never start with
/// `~`, so no plugin can name it.
const PASSWORD_SECRET: &str = "jellyfesh/~proxy";

/// Whether `address` is one the Proxy setting can use (`http://…`,
/// `https://…`, `socks5://…`, or a server and its port alone), for the
/// settings page to say so while it is typed.
pub fn proxy_address_ok(address: &str) -> bool {
    parse_proxy(address, "", "").is_ok()
}

/// A password, with the proxy and the name it is for: another proxy never
/// gets it.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Login {
    proxy: String,
    name: String,
    password: String,
}

/// The password part of the setting.
pub(crate) struct Proxy {
    secrets: Option<Arc<dyn SecretStore>>,
    login: Option<Login>,
}

impl std::fmt::Debug for Proxy {
    /// Never the password.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Proxy")
            .field("login", &self.login.is_some())
            .finish_non_exhaustive()
    }
}

impl Proxy {
    /// The setting as it was kept, in force from now on. The keystore is
    /// asked only when it has a password: it may be slow, and the first
    /// request must not go out without it. Also when another mode is chosen
    /// now, so that Custom is complete again when the person comes back to it.
    pub(crate) fn start(settings: &mut ProxySettings, secrets: Option<Arc<dyn SecretStore>>) -> Proxy {
        let login = secrets
            .as_ref()
            .filter(|_| settings.has_password)
            .and_then(|secrets| {
                secrets
                    .get(PASSWORD_SECRET)
                    .map_err(|e| tracing::warn!("could not read the proxy's password: {e}"))
                    .ok()
                    .flatten()
            })
            .and_then(|text| serde_json::from_str(&text).ok());
        let proxy = Proxy { secrets, login };
        settings.has_password = proxy.password(settings).is_some();
        proxy.apply(settings);
        proxy
    }

    /// Tidies what the app sent and puts it in force.
    pub(crate) fn set(&mut self, settings: &mut ProxySettings) {
        settings.name = settings.name.trim().to_owned();
        settings.address = settings.address.trim().to_owned();
        if let Some((address, name, password)) = login_in(&settings.address) {
            settings.address = address;
            settings.name = name;
            self.keep(settings, password);
        }
        settings.has_password = self.password(settings).is_some();
        self.apply(settings);
    }

    /// Takes the password for the name and address in `settings`; blank
    /// forgets the one there is.
    pub(crate) fn set_password(&mut self, settings: &mut ProxySettings, password: String) {
        self.keep(settings, password);
        settings.has_password = self.password(settings).is_some();
        self.apply(settings);
    }

    fn keep(&mut self, settings: &ProxySettings, password: String) {
        self.login = (!password.is_empty()).then(|| Login {
            proxy: host_and_port(settings),
            name: settings.name.clone(),
            password,
        });
        let Some(secrets) = self.secrets.clone() else {
            return;
        };
        let text = self.login.as_ref().and_then(|l| serde_json::to_string(l).ok());
        // The keystore may ask the person first: never on the core's own thread.
        let kept = std::thread::Builder::new()
            .name("jf-proxy-password".into())
            .spawn(move || {
                let result = match text {
                    Some(text) => secrets.set(PASSWORD_SECRET, &text),
                    None => secrets.delete(PASSWORD_SECRET),
                };
                if let Err(e) = result {
                    tracing::warn!("the keystore did not take the proxy's password: {e}");
                }
            });
        if let Err(e) = kept {
            tracing::warn!("could not keep the proxy's password: {e}");
        }
    }

    /// The password, if it is for this name and address.
    fn password(&self, settings: &ProxySettings) -> Option<&str> {
        self.login
            .as_ref()
            .filter(|l| !settings.name.is_empty() && l.name == settings.name)
            .filter(|l| l.proxy == host_and_port(settings))
            .map(|l| l.password.as_str())
    }

    fn apply(&self, settings: &ProxySettings) {
        jf_net::shared().set_choice(choice(settings, self.password(settings).unwrap_or_default()));
    }
}

fn choice(settings: &ProxySettings, password: &str) -> ProxyChoice {
    match settings.mode {
        ProxyMode::System => ProxyChoice::System,
        ProxyMode::None => ProxyChoice::None,
        // Chosen, and not typed yet: nothing changes until it is.
        ProxyMode::Custom if settings.address.trim().is_empty() => ProxyChoice::System,
        ProxyMode::Custom => match parse_proxy(&settings.address, &settings.name, password) {
            Ok(proxy) => ProxyChoice::Custom(proxy),
            Err(error) => {
                tracing::info!(%error, "the proxy address cannot be used");
                ProxyChoice::Unusable
            }
        },
    }
}

fn host_and_port(settings: &ProxySettings) -> String {
    parse_proxy(&settings.address, "", "")
        .map(|proxy| plain_address(&proxy))
        .unwrap_or_default()
}

/// The address without the name and password written in it, and those two.
fn login_in(address: &str) -> Option<(String, String, String)> {
    let proxy = parse_proxy(address, "", "").ok()?;
    let name = proxy.username()?.to_owned();
    let password = proxy.password().unwrap_or_default().to_owned();
    let (scheme, _) = address.split_once("://").unwrap_or(("http", ""));
    let plain = format!("{}://{}", scheme.to_ascii_lowercase(), plain_address(&proxy));
    // Only what is left without them may stay in the settings.
    Url::parse(&plain)
        .ok()
        .filter(|url| url.username().is_empty() && url.password().is_none())?;
    Some((plain, name, password))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn custom(address: &str, name: &str) -> ProxySettings {
        ProxySettings {
            mode: ProxyMode::Custom,
            address: address.into(),
            name: name.into(),
            has_password: false,
        }
    }

    #[test]
    fn a_chosen_proxy_without_an_address_changes_nothing_yet() {
        assert_eq!(choice(&ProxySettings::default(), ""), ProxyChoice::System);
        assert_eq!(choice(&custom("  ", ""), ""), ProxyChoice::System);
        assert_eq!(choice(&custom("ftp://proxy", ""), ""), ProxyChoice::Unusable);
        let none = ProxySettings {
            mode: ProxyMode::None,
            ..custom("http://127.0.0.1:7890", "")
        };
        assert_eq!(choice(&none, ""), ProxyChoice::None);
        assert!(
            matches!(choice(&custom("127.0.0.1:7890", ""), ""), ProxyChoice::Custom(p) if p.port() == 7890)
        );
        assert!(proxy_address_ok("socks5://127.0.0.1:1080"));
        assert!(!proxy_address_ok("") && !proxy_address_ok("ftp://proxy"));
    }

    #[test]
    fn a_login_in_the_address_leaves_the_settings() {
        assert_eq!(
            login_in("HTTP://ada:p%40ss@proxy.example.com:8080/"),
            Some((
                "http://proxy.example.com:8080".into(),
                "ada".into(),
                "p@ss".into()
            ))
        );
        assert_eq!(
            login_in("ada:word@127.0.0.1:7890"),
            Some(("http://127.0.0.1:7890".into(), "ada".into(), "word".into()))
        );
        assert_eq!(login_in("http://127.0.0.1:7890"), None);
        assert_eq!(login_in("nonsense://ada:word@x"), None);
    }

    #[test]
    fn a_password_outlives_a_start_with_another_mode() {
        let secrets = Arc::new(jf_plugin_host::MemorySecretStore::new());
        let login = Login {
            proxy: "127.0.0.1:7890".into(),
            name: "ada".into(),
            password: "word".into(),
        };
        secrets
            .set(PASSWORD_SECRET, &serde_json::to_string(&login).unwrap())
            .unwrap();
        let kept = ProxySettings {
            mode: ProxyMode::System,
            has_password: true,
            ..custom("http://127.0.0.1:7890", "ada")
        };
        let mut settings = kept.clone();
        let proxy = Proxy::start(&mut settings, Some(secrets.clone()));
        assert_eq!(settings, kept, "there is one for this proxy still");
        assert_eq!(proxy.password(&custom("127.0.0.1:7890", "ada")), Some("word"));
        // Gone from the keystore: the settings no longer say so.
        secrets.delete(PASSWORD_SECRET).unwrap();
        Proxy::start(&mut settings, Some(secrets));
        assert!(!settings.has_password);
    }

    #[test]
    fn a_password_is_for_one_proxy_and_one_name() {
        let mut proxy = Proxy {
            secrets: None,
            login: None,
        };
        let settings = custom("http://127.0.0.1:7890", "ada");
        proxy.keep(&settings, "word".into());
        assert_eq!(proxy.password(&settings), Some("word"));
        // The same proxy, written another way.
        assert_eq!(proxy.password(&custom("127.0.0.1:7890", "ada")), Some("word"));
        for other in [
            custom("http://127.0.0.1:7891", "ada"),
            custom("http://proxy.example.com:7890", "ada"),
            custom("http://127.0.0.1:7890", "eve"),
            custom("http://127.0.0.1:7890", ""),
        ] {
            assert_eq!(proxy.password(&other), None, "{other:?}");
        }
        assert!(!format!("{proxy:?}").contains("word"));
        proxy.keep(&settings, String::new());
        assert_eq!(proxy.password(&settings), None);
    }
}
