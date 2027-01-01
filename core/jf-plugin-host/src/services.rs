//! What one plugin's host imports need, shared by all of its instances:
//! HTTP client, the accounts' spaces (kv store and cookie jar,
//! [`crate::accounts`]), secret namespace, log limiter, allowlist, settings
//! and persisted state.

use std::collections::HashMap;
use std::sync::Arc;

use jf_net::Proxies;
use jf_net::address::Resolve;
use parking_lot::{Mutex, RwLock};
use serde_json::Value;

use crate::accounts::{Owner, Space};
use crate::allow::Allowlist;
use crate::http::HttpClient;
use crate::l10n::Translation;
use crate::manifest::{AllowRule, CookieImport, CookieUrl};
use crate::messages::Voice;
use crate::plugin_log::LogLimiter;
use crate::sanitize::Checker;
use crate::schema::SettingsSchema;
use crate::secrets::SecretStore;
use crate::storage::{PluginPaths, PluginState, write_json};
use crate::types::Permission;

/// Per-plugin services.
#[derive(Debug)]
pub(crate) struct Services {
    pub id: String,
    pub paths: PluginPaths,
    pub http: HttpClient,
    /// Each owner's kv values and cookie jar ([`Services::space`]).
    pub(crate) spaces: Mutex<HashMap<Owner, Arc<Space>>>,
    pub secrets: Arc<dyn SecretStore>,
    pub log: Mutex<LogLimiter>,
    allowlist: Arc<RwLock<Allowlist>>,
    rules: Vec<AllowRule>,
    proxies: Arc<Proxies>,
    pub cookie_import: Option<CookieImport>,
    state: Mutex<PluginState>,
    settings: RwLock<Value>,
    /// The host imports the manifest declares (API 1.2).
    pub permissions: Vec<Permission>,
    /// The package's translations: of its settings (API 1.2) and its messages
    /// (API 1.8).
    pub translations: Vec<Translation>,
    /// Host-wide state: Jellyfesh Pro, the person's language, the speech
    /// models.
    pub global: Arc<crate::host::Global>,
}

impl Services {
    #[allow(clippy::too_many_arguments, reason = "constructed in one place")]
    pub(crate) fn new(
        id: &str,
        paths: PluginPaths,
        rules: Vec<AllowRule>,
        max_rps: u32,
        cookie_import: Option<CookieImport>,
        settings: Value,
        state: PluginState,
        secrets: Arc<dyn SecretStore>,
        resolve: Arc<dyn Resolve>,
        proxies: Arc<Proxies>,
        permissions: Vec<Permission>,
        translations: Vec<Translation>,
        global: Arc<crate::host::Global>,
    ) -> Services {
        let allowed = Allowlist::new(&rules, &settings);
        proxies.set_own_servers(id, allowed.own_hosts());
        let allowlist = Arc::new(RwLock::new(allowed));
        Services {
            id: id.to_string(),
            http: HttpClient::new(id, allowlist.clone(), max_rps, resolve, proxies.clone()),
            spaces: Mutex::new(HashMap::new()),
            secrets,
            log: Mutex::new(LogLimiter::default()),
            allowlist,
            rules,
            proxies,
            cookie_import,
            state: Mutex::new(state),
            settings: RwLock::new(settings),
            paths,
            permissions,
            translations,
            global,
        }
    }

    /// How the plugin and the host speak to the person: in their language,
    /// where there are words for it.
    pub(crate) fn voice(&self) -> Voice {
        Voice::new(&self.translations, &self.global.language())
    }

    /// The checks for the plugin's answers.
    pub(crate) fn checker<'a>(&'a self, allows: &'a dyn Fn(&url::Url) -> bool) -> Checker<'a> {
        Checker::new(&self.id, allows).with_voice(self.voice())
    }

    /// Whether the manifest declares `permission`.
    pub(crate) fn permits(&self, permission: Permission) -> bool {
        self.permissions.contains(&permission)
    }

    /// The settings as JSON text, for `meta.settings-changed`.
    pub(crate) fn settings_json(&self) -> String {
        self.settings.read().to_string()
    }

    /// The settings.
    pub(crate) fn settings(&self) -> Value {
        self.settings.read().clone()
    }

    /// Replaces the settings (already validated) and rebuilds the allowlist.
    pub(crate) fn set_settings(&self, settings: Value) -> std::io::Result<()> {
        write_json(&self.paths.settings(), &settings)?;
        let allowed = Allowlist::new(&self.rules, &settings);
        self.proxies.set_own_servers(&self.id, allowed.own_hosts());
        *self.allowlist.write() = allowed;
        *self.settings.write() = settings;
        Ok(())
    }

    /// A copy of the persisted state.
    pub(crate) fn state(&self) -> PluginState {
        self.state.lock().clone()
    }

    /// Changes the persisted state and writes it.
    pub(crate) fn update_state<R>(&self, f: impl FnOnce(&mut PluginState) -> R) -> R {
        let mut state = self.state.lock();
        let result = f(&mut state);
        if let Err(error) = write_json(&self.paths.state(), &*state) {
            tracing::warn!(plugin = %self.id, %error, "could not save the plugin state");
        }
        result
    }

    /// Clears the strike count after a successful call (writes only if needed).
    pub(crate) fn reset_strikes(&self) {
        let mut state = self.state.lock();
        if state.strikes != 0 {
            state.strikes = 0;
            if let Err(error) = write_json(&self.paths.state(), &*state) {
                tracing::warn!(plugin = %self.id, %error, "could not save the plugin state");
            }
        }
    }

    /// The URL a cookie import stores cookies for, if it is configured.
    pub(crate) fn cookie_import_url(&self) -> Option<url::Url> {
        match &self.cookie_import.as_ref()?.url {
            CookieUrl::Fixed(url) => Some(url.clone()),
            CookieUrl::Setting(key) => {
                let text = self.settings.read().get(key)?.as_str()?.to_string();
                url::Url::parse(&text).ok()
            }
        }
    }

    /// Whether the plugin's allowlist covers `url`.
    pub(crate) fn allows(&self, url: &url::Url) -> bool {
        self.http.allows(url)
    }
}

/// The settings a plugin starts with: the stored ones fitted to the schema
/// (an update may have changed it), or the defaults.
pub(crate) fn effective_settings(schema: &SettingsSchema, stored: Option<Value>) -> Value {
    match stored {
        Some(value) => schema.fit(&value),
        None => schema.defaults(),
    }
}
