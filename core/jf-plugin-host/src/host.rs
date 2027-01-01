//! [`PluginHost`]: the API the core calls.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use jf_net::address::{Resolve, SystemResolver};
use parking_lot::RwLock;

use crate::accounts;
use crate::bindings::exports::jellyfesh::plugin::{catalog, playback};
use crate::bindings::jellyfesh::plugin::types as wit;
use crate::error::{CallError, HostError};
use crate::install::{self, MAX_PACKAGE_FILE};
use crate::maker::MakeJob;
use crate::package::{self, Package};
use crate::plugin::{Job, JobContext, Plugin};
use crate::pool::{Scheduler, WORKERS};
use crate::runtime::{Budget, Limits, Protected, Runtime};
use crate::runtime::{Instance, MakerCall, SortCall};
use crate::sanitize;
use crate::schema::Format;
use crate::secrets::SecretStore;
use crate::services::{Services, effective_settings};
use crate::sorter::SortJob;
use crate::storage::{PluginPaths, PluginState, read_json, write_atomic, write_json};
use crate::trust::TrustList;
use crate::types::{
    Capability, CommentPage, DownloadInfo, DownloadQuality, ImageRef, Item, ItemDetails, ItemKind, ItemPage,
    Look, LyricPayload, Made, MakerPlan, PageRequest, PlaylistPage, PluginInfo, Quality, RemoteDevice,
    RemoteRepeat, RemoteState, Reply, SearchFilters, Shelf, SignatureStatus, SortVerdict, SorterPlan,
    SpeechModel, StreamInfo, TextModel,
};

/// What every plugin's imports share across the host: whether Jellyfesh Pro
/// is active (ADR-0021), the language the person reads and the speech models
/// the app offers (ADR-0019).
#[derive(Debug, Default)]
pub(crate) struct Global {
    pro: AtomicBool,
    language: RwLock<String>,
    speech_models: RwLock<Vec<SpeechModel>>,
    text_models: RwLock<Vec<TextModel>>,
}

impl Global {
    /// The language the person reads; empty until the app says so.
    pub(crate) fn language(&self) -> String {
        self.language.read().clone()
    }

    /// The models `speech.models` lists.
    pub(crate) fn speech_models(&self) -> Vec<SpeechModel> {
        self.speech_models.read().clone()
    }

    /// The models `text.models` lists (ADR-0030).
    pub(crate) fn text_models(&self) -> Vec<TextModel> {
        self.text_models.read().clone()
    }
}

/// Track handles of `maker.make` calls: each call gets a new one.
static NEXT_TRACK: AtomicU64 = AtomicU64::new(1);

/// Set once to drop the calls given it that have not started yet
/// ([`PluginHost::search_unless`]). A call already running finishes.
/// Clones share the flag.
#[derive(Debug, Clone, Default)]
pub struct Cancel(Arc<AtomicBool>);

impl Cancel {
    pub fn new() -> Cancel {
        Cancel::default()
    }

    /// Drops the calls that have not started.
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// Where the host keeps its files and secrets.
#[derive(Debug, Clone)]
pub struct HostConfig {
    /// Installed packages (`packages/<id>.jfpkg`) and per-plugin data
    /// (`data/<id>/`): app-private storage.
    pub dir: PathBuf,
    /// Compiled components (`compiled/`, ADR-0003 step 3, ADR-0037), once
    /// [`PluginHost::keep_compiled_components`] turns them on.
    pub cache_dir: PathBuf,
    /// Tokens, API keys and cookie-jar keys (the OS keystore in the app).
    pub secrets: Arc<dyn SecretStore>,
    /// Allow Unofficial Plugins (ADR-0012, ADR-0033): packages not signed by
    /// a key in the trust list cannot be called while this is off, and are
    /// refused at install unless the app ships them
    /// ([`PluginHost::install_bundled`]).
    pub allow_community: bool,
}

/// Knobs with production defaults; tests change them.
#[derive(Debug, Clone)]
pub struct HostOptions {
    /// Keys that make a package official. Default: [`TrustList::builtin`].
    pub trust: TrustList,
    /// Name resolution for the `http` import. Default: the system resolver.
    pub resolver: Arc<dyn Resolve>,
    /// The proxies requests go through. Default: this process's, which the
    /// core sets from the Proxy setting ([`jf_net::shared`]).
    pub proxies: Arc<jf_net::Proxies>,
    /// Sandbox limits. Default: ADR-0004's.
    pub limits: Limits,
    /// Worker threads. Default: [`WORKERS`] (8).
    pub workers: usize,
}

impl Default for HostOptions {
    fn default() -> Self {
        HostOptions {
            trust: TrustList::builtin(),
            resolver: Arc::new(SystemResolver),
            proxies: jf_net::shared().clone(),
            limits: Limits::default(),
            workers: WORKERS,
        }
    }
}

/// The plugin host. Cheap to share: clones refer to the same host.
#[derive(Debug, Clone)]
pub struct PluginHost {
    pub(crate) inner: Arc<Inner>,
    /// Its calls wait behind the ones the person waits for.
    background: bool,
}

#[derive(Debug)]
pub(crate) struct Inner {
    pub config: HostConfig,
    pub options: HostOptions,
    pub runtime: Arc<Runtime>,
    pub scheduler: Scheduler,
    pub plugins: RwLock<BTreeMap<String, Arc<Plugin>>>,
    allow_community: AtomicBool,
    pub global: Arc<Global>,
}

impl Drop for Inner {
    fn drop(&mut self) {
        // Workers finish the call they are running (bounded by its budget)
        // and exit; queued calls are dropped, which disconnects their replies.
        self.scheduler.shutdown();
    }
}

impl PluginHost {
    /// Opens the host on `config.dir` with production options, loading
    /// every installed plugin (components compile on first use).
    pub fn new(config: HostConfig) -> Result<PluginHost, HostError> {
        PluginHost::with_options(config, HostOptions::default())
    }

    /// Like [`PluginHost::new`] with explicit options.
    pub fn with_options(config: HostConfig, options: HostOptions) -> Result<PluginHost, HostError> {
        std::fs::create_dir_all(config.dir.join("packages"))?;
        std::fs::create_dir_all(config.dir.join("data"))?;
        std::fs::create_dir_all(&config.cache_dir)?;
        let runtime = Arc::new(Runtime::new(options.limits.clone())?);
        let (scheduler, _workers) = Scheduler::start(runtime.clone(), options.workers)?;
        let host = PluginHost {
            background: false,
            inner: Arc::new(Inner {
                allow_community: AtomicBool::new(config.allow_community),
                config,
                options,
                runtime,
                scheduler,
                plugins: RwLock::new(BTreeMap::new()),
                global: Arc::new(Global::default()),
            }),
        };
        host.load_installed();
        Ok(host)
    }

    /// The same host for work nobody is waiting for, such as the rest of a
    /// long list that already plays: a plugin runs one call at a time, and
    /// the calls made through this one run only when no other is pending, so
    /// they do not hold up a search or the next song (ADR-0053).
    pub fn in_background(&self) -> PluginHost {
        PluginHost {
            inner: self.inner.clone(),
            background: true,
        }
    }

    fn package_path(&self, id: &str) -> PathBuf {
        self.inner.config.dir.join("packages").join(format!("{id}.jfpkg"))
    }

    fn load_installed(&self) {
        let Ok(entries) = std::fs::read_dir(self.inner.config.dir.join("packages")) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("jfpkg") {
                continue;
            }
            let loaded = read_limited(&path)
                .and_then(|bytes| package::read(&bytes, &self.inner.options.trust))
                .and_then(|package| {
                    let expected = self.package_path(&package.manifest.id);
                    if expected != path {
                        return Err(HostError::Package(format!(
                            "{} holds plugin {}",
                            path.display(),
                            package.manifest.id
                        )));
                    }
                    let paths = PluginPaths::new(&self.inner.config.dir, &package.manifest.id);
                    let mut state: PluginState = read_json(&paths.state()).unwrap_or_default();
                    if accounts::migrate(&mut state, &paths)
                        && let Err(error) = write_json(&paths.state(), &state)
                    {
                        tracing::warn!(%error, "could not save the plugin's first account");
                    }
                    Ok(self.make_plugin(package, state, None))
                });
            match loaded {
                Ok(plugin) => {
                    if plugin.services.state().accounts.iter().any(|a| a.pending) {
                        // A login the app quit during: delete what it stored,
                        // away from the start (the keystore may be slow).
                        let services = plugin.services.clone();
                        let _ = std::thread::Builder::new()
                            .name("jf-plugin-leftovers".into())
                            .spawn(move || services.forget_leftovers());
                    }
                    self.inner
                        .plugins
                        .write()
                        .insert(plugin.id().to_string(), Arc::new(plugin));
                }
                Err(error) => {
                    tracing::warn!(path = %path.display(), %error, "skipping an installed package");
                }
            }
        }
    }

    fn make_plugin(
        &self,
        package: Package,
        state: PluginState,
        prepared: Option<crate::runtime::Prepared>,
    ) -> Plugin {
        let id = package.manifest.id.clone();
        let paths = PluginPaths::new(&self.inner.config.dir, &id);
        let settings = effective_settings(&package.settings_schema, read_json(&paths.settings()));
        let services = Arc::new(Services::new(
            &id,
            paths,
            package.manifest.allow.clone(),
            package.manifest.max_rps,
            package.manifest.cookie_import.clone(),
            settings,
            state,
            self.inner.config.secrets.clone(),
            self.inner.options.resolver.clone(),
            self.inner.options.proxies.clone(),
            package.manifest.permissions.clone(),
            package.translations,
            self.inner.global.clone(),
        ));
        Plugin::new(
            package.manifest,
            package.settings_schema,
            package.signature,
            package.icon,
            package.wasm,
            prepared,
            services,
        )
    }

    /// Installs (or updates) the package at `path` and returns its info.
    ///
    /// Checks the package, its signature and API version; refuses community
    /// packages while they are turned off and packages signed by a different
    /// key than the installed version; compiles the component, links it
    /// against the host's imports (no WASI, matching WIT version), starts it
    /// once and checks that the capabilities it reports are declared.
    /// Official packages start enabled; community ones start disabled until
    /// the app turns them on with [`PluginHost::set_enabled`] (the core does
    /// while Allow Unofficial Plugins is on, ADR-0033). An update keeps the
    /// settings, account and secrets.
    pub fn install(&self, path: &Path) -> Result<PluginInfo, HostError> {
        self.install_package(path, self.allow_community())
    }

    /// Installs (or updates) a package the app ships, as
    /// [`PluginHost::install`] does, except that a community package is
    /// installed while community plugins are off too (ADR-0033: the apps
    /// bundle the unofficial plugins, installed but off until the person
    /// allows them). It stays off and cannot be called until they are
    /// allowed. Store builds do not hand community packages to this.
    pub fn install_bundled(&self, path: &Path) -> Result<PluginInfo, HostError> {
        self.install_package(path, true)
    }

    fn install_package(&self, path: &Path, allow_community: bool) -> Result<PluginInfo, HostError> {
        let bytes = read_limited(path)?;
        let package = package::read(&bytes, &self.inner.options.trust)?;
        let official = matches!(package.signature, SignatureStatus::Trusted { .. });
        let id = package.manifest.id.clone();
        let signer = install::signer(&package.signature);
        let paths = PluginPaths::new(&self.inner.config.dir, &id);
        let installed = self.inner.plugins.read().contains_key(&id);
        let remembered = read_json::<PluginState>(&paths.state())
            .filter(|_| installed)
            .map(|mut state| {
                accounts::migrate(&mut state, &paths);
                state
            });
        install::check(
            &id,
            &package.signature,
            remembered.as_ref().map(|state| state.signer.as_deref()),
            allow_community,
        )?;
        let state = remembered.unwrap_or_else(|| PluginState {
            enabled: official,
            signer,
            ..PluginState::default()
        });

        let prepared = self.inner.runtime.prepare(
            &id,
            &package.wasm,
            &package.manifest.capabilities,
            package.manifest.streams_beyond_lossless(),
            package.manifest.qr_code_link,
        )?;
        let plugin = Arc::new(self.make_plugin(package, state, Some(prepared.clone())));

        // Start it once: instantiation, settings, and its capabilities.
        let mut instance = self
            .inner
            .runtime
            .instantiate(&prepared, &plugin.services, &plugin.services.active())
            .map_err(|e| HostError::Start(e.to_string()))?;
        let reported = instance
            .call(
                Budget::start(&self.inner.runtime.limits),
                Protected::default(),
                |exports, store| exports.source.jellyfesh_plugin_meta().call_capabilities(store),
            )
            .map_err(|e| HostError::Start(e.to_string()))?;
        let reported: Vec<Capability> = reported.into_iter().map(Into::into).collect();
        if let Some(extra) = reported
            .iter()
            .find(|c| !plugin.manifest.capabilities.contains(c))
        {
            return Err(HostError::Manifest(format!(
                "the plugin reports capability {extra}, which the manifest does not declare"
            )));
        }

        write_atomic(&self.package_path(&id), &bytes)?;
        write_json(&plugin.services.paths.state(), &plugin.services.state())?;
        write_json(&plugin.services.paths.settings(), &plugin.services.settings())?;
        plugin.slot.lock().instance = Some(instance);
        if let Some(old) = self.inner.plugins.write().insert(id.clone(), plugin.clone()) {
            close(&old);
        }
        tracing::info!(plugin = %id, version = %plugin.manifest.version, "installed plugin");
        Ok(self.info_of(&plugin))
    }

    /// Removes a plugin with its package, settings, kv values, cookies and
    /// secrets, every account's. Pending calls are dropped.
    pub fn uninstall(&self, id: &str) -> Result<(), HostError> {
        let plugin = self
            .inner
            .plugins
            .write()
            .remove(id)
            .ok_or_else(|| HostError::NotInstalled(id.to_string()))?;
        close(&plugin);
        plugin.services.forget_all();
        self.inner.options.proxies.set_own_servers(id, Vec::new());
        if let Some(compiled) = self.inner.runtime.compiled.get() {
            compiled.forget(id);
        }
        let _ = std::fs::remove_dir_all(&plugin.services.paths.data);
        std::fs::remove_file(self.package_path(id))?;
        tracing::info!(plugin = %id, "uninstalled plugin");
        Ok(())
    }

    /// Keeps compiled components in `<cache_dir>/compiled` from now on
    /// (ADR-0003 step 3, ADR-0037): a plugin's first call after a start then
    /// loads its compiled code (about a millisecond) instead of compiling it
    /// (0.1–0.6 s). Each file is tagged with a key the host keeps in the
    /// secret store (`jellyfesh/~host/~compiled-code-key`), and only files
    /// that verify, made for the same component and engine, are loaded.
    /// The apps turn it on; without it, every start compiles each plugin on
    /// its first call.
    pub fn keep_compiled_components(&self) {
        let config = &self.inner.config;
        let _ = self
            .inner
            .runtime
            .compiled
            .set(crate::compiled::CompiledCache::new(
                &config.cache_dir,
                config.secrets.clone(),
                &self.inner.runtime.engine,
            ));
    }

    /// How many components this host compiled, and how many it loaded
    /// compiled from its cache instead (ADR-0037): what tests count.
    #[doc(hidden)]
    pub fn compile_counts(&self) -> (u64, u64) {
        self.inner.runtime.compiled.get().map_or((0, 0), |compiled| {
            (
                compiled.compiled.load(Ordering::Relaxed),
                compiled.loaded.load(Ordering::Relaxed),
            )
        })
    }

    /// Every installed plugin, by id.
    pub fn plugins(&self) -> Vec<PluginInfo> {
        let plugins: Vec<Arc<Plugin>> = self.inner.plugins.read().values().cloned().collect();
        plugins.iter().map(|p| self.info_of(p)).collect()
    }

    /// One installed plugin.
    pub fn plugin(&self, id: &str) -> Option<PluginInfo> {
        let plugin = self.inner.plugins.read().get(id).cloned()?;
        Some(self.info_of(&plugin))
    }

    /// The package's `icon.png`, if it has one.
    pub fn icon(&self, id: &str) -> Option<Vec<u8>> {
        self.inner.plugins.read().get(id)?.icon.clone()
    }

    fn info_of(&self, plugin: &Plugin) -> PluginInfo {
        let state = plugin.services.state();
        let manifest = &plugin.manifest;
        let model_setting = |kind| plugin.schema.model_setting(kind).map(|p| p.name.clone());
        PluginInfo {
            id: manifest.id.clone(),
            name: manifest.name.clone(),
            version: manifest.version.to_string(),
            author: manifest.author.clone(),
            description: manifest.description.clone(),
            official: matches!(plugin.signature, SignatureStatus::Trusted { .. }),
            signature: plugin.signature.clone(),
            api_version: manifest.api_version.to_string(),
            capabilities: manifest.capabilities.clone(),
            playback_mode: manifest.playback_mode,
            auth_kinds: manifest.auth.clone(),
            enabled: state.enabled,
            disabled_reason: state.disabled_reason,
            account: match &state.active {
                Some(active) => state
                    .accounts
                    .iter()
                    .find(|a| &a.id == active)
                    .map(|a| a.name.clone()),
                None => state.account,
            },
            accounts: plugin.services.accounts(),
            settings_schema: plugin.schema.json().clone(),
            settings_schema_text: plugin.schema.text().to_owned(),
            settings_form_text: plugin.schema.form_text().to_owned(),
            speech_model_setting: model_setting(Format::SpeechModel),
            text_model_setting: model_setting(Format::TextModel),
            settings: plugin.services.settings(),
            content_policy: manifest.content_policy.clone(),
            links: manifest.links.clone(),
            has_icon: plugin.icon.is_some(),
            permissions: manifest.permissions.clone(),
            languages: plugin
                .services
                .translations
                .iter()
                .map(|t| t.language.clone())
                .collect(),
            server_settings: manifest
                .referenced_settings()
                .into_iter()
                .map(str::to_owned)
                .collect(),
        }
    }

    /// A picture URL the plugin may hand the host to fetch (an http link
    /// moved to https where only that is allowed), checked against its
    /// current allowlist; `None` when the allowlist does not cover it, or no
    /// such plugin is installed. For pictures a list stored in an earlier
    /// run, whose headers are gone.
    pub fn checked_image(&self, id: &str, url: &str) -> Option<ImageRef> {
        let plugin = self.inner.plugins.read().get(id).cloned()?;
        let services = &plugin.services;
        let allows = |url: &url::Url| services.allows(url);
        sanitize::image(
            ImageRef {
                url: url.to_owned(),
                headers: Vec::new(),
                width: None,
                height: None,
            },
            &services.checker(&allows),
        )
    }

    /// The plugin's settings schema for a form in `language` (a BCP 47 tag
    /// such as `zh-Hans` or `ja-JP`; English when the package has no
    /// translation for it), with the properties in the package's order (API
    /// 1.2), without the settings that choose an on-device model (API 1.8).
    /// `None` when no such plugin is installed.
    pub fn localized_settings_schema(&self, id: &str, language: &str) -> Option<String> {
        let plugin = self.inner.plugins.read().get(id).cloned()?;
        let translations = &plugin.services.translations;
        let languages: Vec<String> = translations.iter().map(|t| t.language.clone()).collect();
        let translation = crate::l10n::best_language(&languages, language)
            .and_then(|tag| translations.iter().find(|t| t.language == tag));
        Some(crate::l10n::localize(&plugin.schema, translation))
    }

    /// The language the person reads, a BCP 47 tag such as `zh-Hans` or
    /// `ja-JP`. From now on the steps of a sign-in and the reasons why a song
    /// does not play come in it, where the plugin (API 1.8) or the host has
    /// words for it; English otherwise, and until this is called.
    pub fn set_language(&self, language: &str) {
        *self.inner.global.language.write() = language.to_owned();
    }

    /// What the plugin `id` or the host said, in the person's language
    /// ([`PluginHost::set_language`]): for the text of a [`CallError`], which
    /// stays English so that it can be told from others.
    pub fn say(&self, id: &str, text: &str) -> String {
        let plugin = self.inner.plugins.read().get(id).cloned();
        match plugin {
            Some(plugin) => plugin.services.voice().say(text),
            None => crate::messages::Voice::new(&[], &self.inner.global.language()).say(text),
        }
    }

    /// Turns Jellyfesh Pro on or off for the whole host (ADR-0021): while it
    /// is off, calls to Pro capabilities (`make_lyrics`, `appearance`)
    /// answer [`CallError::ProRequired`].
    pub fn set_pro(&self, active: bool) {
        self.inner.global.pro.store(active, Ordering::SeqCst);
    }

    /// Whether Jellyfesh Pro is active.
    pub fn pro(&self) -> bool {
        self.inner.global.pro.load(Ordering::SeqCst)
    }

    /// The speech models the app offers, as `speech.models` lists them to
    /// plugins with the `speech` permission (ADR-0019).
    pub fn set_speech_models(&self, models: Vec<SpeechModel>) {
        *self.inner.global.speech_models.write() = models;
    }

    /// The text models the app offers, as `text.models` lists them to
    /// plugins with the `text` permission (ADR-0030).
    pub fn set_text_models(&self, models: Vec<TextModel>) {
        *self.inner.global.text_models.write() = models;
    }

    /// Turns a plugin on or off. Turning it on clears the strikes and the
    /// reason it was turned off; a community plugin can only be turned on
    /// while community plugins are allowed.
    pub fn set_enabled(&self, id: &str, enabled: bool) -> Result<(), HostError> {
        let plugin = self.get(id)?;
        if enabled && !is_official(&plugin) && !self.allow_community() {
            return Err(HostError::CommunityDisabled);
        }
        plugin.services.update_state(|state| {
            state.enabled = enabled;
            if enabled {
                state.strikes = 0;
                state.disabled_reason = None;
            }
        });
        Ok(())
    }

    /// Whether community plugins are allowed.
    pub fn allow_community(&self) -> bool {
        self.inner.allow_community.load(Ordering::Relaxed)
    }

    /// The Allow Unofficial Plugins switch (ADR-0033).
    pub fn set_allow_community(&self, allow: bool) {
        self.inner.allow_community.store(allow, Ordering::Relaxed);
    }

    /// Validates `json` against the plugin's settings schema, stores it,
    /// updates the network allowlist and tells the running plugin
    /// (`meta.settings-changed`; its answer is only logged).
    pub fn set_settings(&self, id: &str, json: &str) -> Result<(), HostError> {
        let value = self.check_settings(id, json)?;
        let plugin = self.get(id)?;
        plugin.services.set_settings(value)?;
        let job: Job = Box::new(|ctx: &mut JobContext<'_>| {
            if !ctx.is_live() {
                return; // a new instance gets the settings when it starts
            }
            let settings = ctx.plugin.services.settings_json();
            let budget = Budget::call(&ctx.runtime.limits);
            match ctx.call(budget, Protected::default(), |source, store| {
                source
                    .jellyfesh_plugin_meta()
                    .call_settings_changed(store, &settings)
            }) {
                Ok(Ok(())) => {}
                Ok(Err(error)) => tracing::warn!(
                    plugin = %ctx.plugin.id(),
                    error = %crate::error::plugin_error_text(&error.into()),
                    "the plugin did not accept its new settings"
                ),
                Err(error) => tracing::warn!(plugin = %ctx.plugin.id(), %error, "settings update failed"),
            }
        });
        self.inner.scheduler.submit(&plugin, job, false);
        Ok(())
    }

    /// Starts the plugin anew before its next call, so that nothing it read
    /// earlier and keeps in its memory answers it: Refresh asks to see what
    /// changed. Its settings, accounts, cookies and stored values stay.
    pub fn refresh(&self, id: &str) {
        if let Ok(plugin) = self.get(id) {
            let job: Job = Box::new(|ctx: &mut JobContext<'_>| ctx.restart());
            self.inner.scheduler.submit(&plugin, job, self.background);
        }
    }

    /// How much longer the plugin's service asked to be left alone
    /// (`Retry-After` with HTTP 429 or 503), if it did. The plugin's own
    /// answer has no room for it: it says only that the service is busy.
    pub fn retry_after(&self, id: &str) -> Option<Duration> {
        self.get(id).ok()?.services.http.retry_after()
    }

    /// Checks `json` against the plugin's settings schema without storing it: the settings as
    /// [`PluginHost::set_settings`] would store them, defaults filled in. No form shows the
    /// settings that choose an on-device model (API 1.8), so settings that leave one out keep the
    /// model chosen.
    pub fn check_settings(&self, id: &str, json: &str) -> Result<serde_json::Value, HostError> {
        let plugin = self.get(id)?;
        let mut value: serde_json::Value =
            serde_json::from_str(json).map_err(|e| HostError::Settings(format!("not JSON: {e}")))?;
        if let Some(settings) = value.as_object_mut() {
            let stored = plugin.services.settings();
            for kind in [Format::SpeechModel, Format::TextModel] {
                if let Some(property) = plugin.schema.model_setting(kind)
                    && !settings.contains_key(&property.name)
                    && let Some(chosen) = stored.get(&property.name)
                {
                    settings.insert(property.name.clone(), chosen.clone());
                }
            }
        }
        plugin.schema.validate(&value).map_err(HostError::Settings)
    }

    pub(crate) fn get(&self, id: &str) -> Result<Arc<Plugin>, HostError> {
        self.inner
            .plugins
            .read()
            .get(id)
            .cloned()
            .ok_or_else(|| HostError::NotInstalled(id.to_string()))
    }

    /// The plugin, if it may be called for `capability` right now.
    pub(crate) fn callable(
        &self,
        id: &str,
        capability: Option<Capability>,
    ) -> Result<Arc<Plugin>, CallError> {
        let plugin = self
            .inner
            .plugins
            .read()
            .get(id)
            .cloned()
            .ok_or_else(|| CallError::NotInstalled(id.to_string()))?;
        if !is_official(&plugin) && !self.allow_community() {
            return Err(CallError::CommunityDisabled);
        }
        check_enabled(&plugin)?;
        if let Some(capability) = capability {
            if !plugin.manifest.capabilities.contains(&capability) {
                return Err(CallError::NotDeclared(capability.to_string()));
            }
            if capability.requires_pro() && !self.pro() {
                return Err(CallError::ProRequired);
            }
        }
        Ok(plugin)
    }

    /// Runs `f` on the plugin's worker and returns the reply channel.
    fn call<T: Send + 'static>(
        &self,
        id: &str,
        capability: Option<Capability>,
        f: impl FnOnce(&mut JobContext<'_>) -> Result<T, CallError> + Send + 'static,
    ) -> Reply<T> {
        self.call_unless(id, capability, None, f)
    }

    /// Like [`PluginHost::call`]; once `cancel` is set, the call answers
    /// [`CallError::Cancelled`] without running if it has not started.
    fn call_unless<T: Send + 'static>(
        &self,
        id: &str,
        capability: Option<Capability>,
        cancel: Option<Cancel>,
        f: impl FnOnce(&mut JobContext<'_>) -> Result<T, CallError> + Send + 'static,
    ) -> Reply<T> {
        let (tx, rx) = crossbeam_channel::bounded(1);
        match self.callable(id, capability) {
            Err(error) => {
                let _ = tx.send(Err(error));
            }
            Ok(plugin) => {
                let job: Job = Box::new(move |ctx: &mut JobContext<'_>| {
                    if cancel.as_ref().is_some_and(Cancel::is_cancelled) {
                        let _ = tx.send(Err(CallError::Cancelled));
                        return;
                    }
                    // It may have been turned off while the call waited.
                    let result = check_enabled(ctx.plugin).and_then(|()| f(ctx));
                    let _ = tx.send(result);
                });
                if !self.inner.scheduler.submit(&plugin, job, self.background) {
                    let (tx, rx) = crossbeam_channel::bounded(1);
                    let _ = tx.send(Err(CallError::Shutdown));
                    return rx;
                }
            }
        }
        rx
    }

    /// What the plugin says it can do right now (`meta.capabilities`),
    /// limited to what its manifest declares. The capabilities added after
    /// 1.0 (`remote`, ADR-0018; the 1.2 ones) are manifest-only: they are
    /// listed whenever the manifest declares them.
    pub fn capabilities(&self, id: &str) -> Reply<Vec<Capability>> {
        self.call(id, None, |ctx| {
            let budget = Budget::call(&ctx.runtime.limits);
            let reported: Vec<Capability> = ctx
                .call(budget, Protected::default(), |source, store| {
                    source.jellyfesh_plugin_meta().call_capabilities(store)
                })?
                .into_iter()
                .map(Into::into)
                .collect();
            let declared = &ctx.plugin.manifest.capabilities;
            Ok(declared
                .iter()
                .copied()
                .filter(|c| c.manifest_only() || reported.contains(c))
                .collect())
        })
    }

    /// `catalog.search`.
    pub fn search(
        &self,
        id: &str,
        query: &str,
        filters: SearchFilters,
        page: PageRequest,
    ) -> Reply<ItemPage> {
        self.search_unless(id, query, filters, page, None)
    }

    /// `catalog.search`, dropped before it starts once `cancel` is set: a
    /// newer search makes an older one's waiting calls pointless, and they
    /// would hold up the newer one's (a plugin runs one call at a time). A
    /// dropped call answers [`CallError::Cancelled`].
    pub fn search_unless(
        &self,
        id: &str,
        query: &str,
        filters: SearchFilters,
        page: PageRequest,
        cancel: Option<Cancel>,
    ) -> Reply<ItemPage> {
        let query = sanitize::text(query, 1024);
        let page = clamp_page(page);
        self.call_unless(id, Some(Capability::Search), cancel, move |ctx| {
            let budget = Budget::call(&ctx.runtime.limits);
            let (filters, request) = (
                catalog::SearchFilters::from(filters),
                wit::PageRequest::from(page.clone()),
            );
            let result = ctx.call(budget, Protected::default(), |source, store| {
                source
                    .jellyfesh_plugin_catalog()
                    .call_search(store, &query, &filters, &request)
            })?;
            let answer = result.map_err(|e| CallError::Plugin(e.into()))?;
            Ok(checked_page(answer, page.limit, &ctx.plugin.services))
        })
    }

    /// `catalog.browse`; `node` none lists the plugin's root sections.
    pub fn browse(&self, id: &str, node: Option<Item>, page: PageRequest) -> Reply<ItemPage> {
        let page = clamp_page(page);
        self.call(id, Some(Capability::Browse), move |ctx| {
            let budget = Budget::call(&ctx.runtime.limits);
            let (node, request) = (node.map(wit::Item::from), wit::PageRequest::from(page.clone()));
            let result = ctx.call(budget, Protected::default(), |source, store| {
                source
                    .jellyfesh_plugin_catalog()
                    .call_browse(store, node.as_ref(), &request)
            })?;
            let answer = result.map_err(|e| CallError::Plugin(e.into()))?;
            Ok(checked_page(answer, page.limit, &ctx.plugin.services))
        })
    }

    /// `playback.resolve-stream`. The URL must be on the plugin's allowlist.
    pub fn resolve_stream(&self, id: &str, item: Item, quality: Quality) -> Reply<StreamInfo> {
        self.resolve_stream_unless(id, item, quality, None)
    }

    /// `playback.resolve-stream`, dropped before it starts once `cancel` is
    /// set: someone who presses Next five times wants the stream of the last
    /// song, not five of them (as [`PluginHost::search_unless`]).
    pub fn resolve_stream_unless(
        &self,
        id: &str,
        item: Item,
        quality: Quality,
        cancel: Option<Cancel>,
    ) -> Reply<StreamInfo> {
        self.call_unless(id, Some(Capability::ResolveStream), cancel, move |ctx| {
            let budget = Budget::call(&ctx.runtime.limits);
            let item = wit::Item::from(item);
            // API 1.4 plugins that list levels above lossless are asked
            // through `streaming`; the others at the nearest level they know
            // (ADR-0029 §2).
            let result = if ctx.plugin.manifest.streams_beyond_lossless() {
                let level =
                    crate::bindings::streaming::exports::jellyfesh::plugin::streaming::Quality::from(quality);
                ctx.call_part(
                    budget,
                    "streaming",
                    |exports| exports.streaming.as_ref(),
                    |streaming, store| {
                        streaming
                            .jellyfesh_plugin_streaming()
                            .call_resolve_stream(store, &item, level)
                    },
                )?
            } else {
                let quality = playback::Quality::from(quality);
                ctx.call(budget, Protected::default(), |source, store| {
                    source
                        .jellyfesh_plugin_playback()
                        .call_resolve_stream(store, &item, quality)
                })?
            };
            let info = result.map_err(|e| CallError::Plugin(e.into()))?;
            let services = &ctx.plugin.services;
            let allows = |url: &url::Url| services.allows(url);
            sanitize::stream(info.into(), &services.checker(&allows))
        })
    }

    /// `lyrics.lyrics`.
    pub fn lyrics(&self, id: &str, item: Item) -> Reply<Option<LyricPayload>> {
        self.call(id, Some(Capability::Lyrics), move |ctx| {
            let budget = Budget::call(&ctx.runtime.limits);
            let item = wit::Item::from(item);
            let result = ctx.call(budget, Protected::default(), |source, store| {
                source.jellyfesh_plugin_lyrics().call_lyrics(store, &item)
            })?;
            result
                .map_err(|e| CallError::Plugin(e.into()))?
                .map(|payload| sanitize::lyrics(payload.into()))
                .transpose()
        })
    }

    /// `artwork.artwork` for about `size` pixels (clamped to 64–3000). The
    /// URL must be on the plugin's allowlist.
    pub fn artwork(&self, id: &str, item: Item, size: u32) -> Reply<Option<ImageRef>> {
        let size = size.clamp(64, 3000);
        self.call(id, Some(Capability::Artwork), move |ctx| {
            let budget = Budget::call(&ctx.runtime.limits);
            let item = wit::Item::from(item);
            let result = ctx.call(budget, Protected::default(), |source, store| {
                source.jellyfesh_plugin_artwork().call_artwork(store, &item, size)
            })?;
            let services = ctx.plugin.services.clone();
            let allows = |url: &url::Url| services.allows(url);
            let checker = services.checker(&allows);
            result
                .map_err(|e| CallError::Plugin(e.into()))?
                .map(|image| sanitize::artwork(image.into(), &checker))
                .transpose()
        })
    }

    /// `recommendations.for-item`.
    pub fn recommendations_for_item(&self, id: &str, item: Item, page: PageRequest) -> Reply<ItemPage> {
        let page = clamp_page(page);
        self.call(id, Some(Capability::Recommendations), move |ctx| {
            let budget = Budget::call(&ctx.runtime.limits);
            let (item, request) = (wit::Item::from(item), wit::PageRequest::from(page.clone()));
            let result = ctx.call(budget, Protected::default(), |source, store| {
                source
                    .jellyfesh_plugin_recommendations()
                    .call_for_item(store, &item, &request)
            })?;
            let answer = result.map_err(|e| CallError::Plugin(e.into()))?;
            Ok(checked_page(answer, page.limit, &ctx.plugin.services))
        })
    }

    /// `recommendations.for-user`.
    pub fn recommendations_for_user(&self, id: &str, page: PageRequest) -> Reply<ItemPage> {
        let page = clamp_page(page);
        self.call(id, Some(Capability::Recommendations), move |ctx| {
            let budget = Budget::call(&ctx.runtime.limits);
            let request = wit::PageRequest::from(page.clone());
            let result = ctx.call(budget, Protected::default(), |source, store| {
                source
                    .jellyfesh_plugin_recommendations()
                    .call_for_user(store, &request)
            })?;
            let answer = result.map_err(|e| CallError::Plugin(e.into()))?;
            Ok(checked_page(answer, page.limit, &ctx.plugin.services))
        })
    }

    /// `remote.devices`: where the remote source can play (API 1.1).
    pub fn remote_devices(&self, id: &str) -> Reply<Vec<RemoteDevice>> {
        self.call(id, Some(Capability::Remote), |ctx| {
            let budget = Budget::call(&ctx.runtime.limits);
            let result = ctx.call_remote(budget, |remote, store| {
                remote.jellyfesh_plugin_remote().call_devices(store)
            })?;
            let devices = result.map_err(|e| CallError::Plugin(e.into()))?;
            Ok(sanitize::remote_devices(
                devices.into_iter().map(Into::into).collect(),
            ))
        })
    }

    /// `remote.state`: what the remote player is doing, `None` when nothing
    /// plays anywhere.
    pub fn remote_state(&self, id: &str) -> Reply<Option<RemoteState>> {
        self.call(id, Some(Capability::Remote), |ctx| {
            let budget = Budget::call(&ctx.runtime.limits);
            let result = ctx.call_remote(budget, |remote, store| {
                remote.jellyfesh_plugin_remote().call_state(store)
            })?;
            let state = result.map_err(|e| CallError::Plugin(e.into()))?;
            let services = ctx.plugin.services.clone();
            let allows = |url: &url::Url| services.allows(url);
            let checker = services.checker(&allows);
            Ok(state.map(|s| sanitize::remote_state(s.into(), &checker)))
        })
    }

    /// `remote.play`: plays `tracks` from `start`, or `context` (an album or
    /// playlist) from its track `start`, on `device` (the active device when
    /// `None`). At most [`sanitize::MAX_REMOTE_TRACKS`] tracks are handed on.
    pub fn remote_play(
        &self,
        id: &str,
        device: Option<String>,
        context: Option<Item>,
        tracks: Vec<Item>,
        start: u32,
    ) -> Reply<()> {
        let device = device.filter(|d| !d.is_empty() && d.len() <= 1024);
        self.call(id, Some(Capability::Remote), move |ctx| {
            let budget = Budget::call(&ctx.runtime.limits);
            let context = context.map(wit::Item::from);
            let tracks: Vec<wit::Item> = tracks
                .into_iter()
                .take(sanitize::MAX_REMOTE_TRACKS)
                .map(wit::Item::from)
                .collect();
            // Tracks start within the list; a container (empty `tracks`)
            // plays from its own track `start`, which only the service knows.
            let start = if tracks.is_empty() {
                start
            } else {
                start.min(u32::try_from(tracks.len() - 1).unwrap_or(u32::MAX))
            };
            let result = ctx.call_remote(budget, |remote, store| {
                remote.jellyfesh_plugin_remote().call_play(
                    store,
                    device.as_deref(),
                    context.as_ref(),
                    &tracks,
                    start,
                )
            })?;
            result.map_err(|e| CallError::Plugin(e.into()))
        })
    }

    /// `remote.resume`.
    pub fn remote_resume(&self, id: &str) -> Reply<()> {
        self.remote_command(id, |remote, store| remote.call_resume(store))
    }

    /// `remote.pause`.
    pub fn remote_pause(&self, id: &str) -> Reply<()> {
        self.remote_command(id, |remote, store| remote.call_pause(store))
    }

    /// `remote.next`.
    pub fn remote_next(&self, id: &str) -> Reply<()> {
        self.remote_command(id, |remote, store| remote.call_next(store))
    }

    /// `remote.previous`.
    pub fn remote_previous(&self, id: &str) -> Reply<()> {
        self.remote_command(id, |remote, store| remote.call_previous(store))
    }

    /// `remote.seek` to `position_ms`.
    pub fn remote_seek(&self, id: &str, position_ms: u32) -> Reply<()> {
        self.remote_command(id, move |remote, store| remote.call_seek(store, position_ms))
    }

    /// `remote.set-volume`, cut to 0–100.
    pub fn remote_set_volume(&self, id: &str, percent: u32) -> Reply<()> {
        let percent = percent.min(100);
        self.remote_command(id, move |remote, store| remote.call_set_volume(store, percent))
    }

    /// `remote.set-shuffle`.
    pub fn remote_set_shuffle(&self, id: &str, on: bool) -> Reply<()> {
        self.remote_command(id, move |remote, store| remote.call_set_shuffle(store, on))
    }

    /// `remote.set-repeat`.
    pub fn remote_set_repeat(&self, id: &str, mode: RemoteRepeat) -> Reply<()> {
        self.remote_command(id, move |remote, store| {
            remote.call_set_repeat(store, mode.into())
        })
    }

    /// `remote.transfer`: moves playback to `device`, playing if `play`.
    pub fn remote_transfer(&self, id: &str, device: String, play: bool) -> Reply<()> {
        if device.is_empty() || device.len() > 1024 {
            let (tx, rx) = crossbeam_channel::bounded(1);
            let _ = tx.send(Err(CallError::InvalidResponse("no such device".into())));
            return rx;
        }
        self.remote_command(id, move |remote, store| {
            remote.call_transfer(store, &device, play)
        })
    }

    /// A `remote` call that answers nothing but success or an error.
    fn remote_command(
        &self,
        id: &str,
        f: impl FnOnce(
            &crate::bindings::remote::exports::jellyfesh::plugin::remote::Guest,
            &mut wasmtime::Store<crate::runtime::HostState>,
        ) -> wasmtime::Result<Result<(), wit::PluginError>>
        + Send
        + 'static,
    ) -> Reply<()> {
        self.call(id, Some(Capability::Remote), move |ctx| {
            let budget = Budget::call(&ctx.runtime.limits);
            let result =
                ctx.call_remote(budget, |remote, store| f(remote.jellyfesh_plugin_remote(), store))?;
            result.map_err(|e| CallError::Plugin(e.into()))
        })
    }

    // ---- API 1.2 ----------------------------------------------------------------------------

    /// `maker.plan`: what making lyrics would do now and needs first
    /// (ADR-0019). `upload_to` is checked to be an origin on the plugin's
    /// allowlist. A Pro capability.
    pub fn maker_plan(&self, id: &str) -> Reply<MakerPlan> {
        self.call(id, Some(Capability::MakeLyrics), |ctx| {
            let budget = Budget::call(&ctx.runtime.limits);
            let result = ctx.call_part(
                budget,
                "make_lyrics",
                |exports| exports.maker.as_ref(),
                |maker, store| maker.jellyfesh_plugin_maker().call_plan(store),
            )?;
            let plan = result.map_err(|e| CallError::Plugin(e.into()))?;
            let services = &ctx.plugin.services;
            let allows = |url: &url::Url| services.allows(url);
            sanitize::plan(plan.into(), &services.checker(&allows))
        })
    }

    /// `maker.make`: makes synced lyrics for `job.song`, whose audio and
    /// recognition `job.access` serves (ADR-0019). Runs in an instance of
    /// its own on a thread of its own, under `maker.make`'s limits (30
    /// minutes, 10 s of plugin CPU, 128 MiB), so the plugin's other calls go
    /// on meanwhile; `job.cancel` stops it. A Pro capability.
    pub fn make_lyrics(&self, id: &str, job: MakeJob) -> Reply<Made> {
        let (tx, rx) = crossbeam_channel::bounded(1);
        let plugin = match self.callable(id, Some(Capability::MakeLyrics)) {
            Ok(plugin) => plugin,
            Err(error) => {
                let _ = tx.send(Err(error));
                return rx;
            }
        };
        let runtime = self.inner.runtime.clone();
        let spawned = std::thread::Builder::new()
            .name("jf-plugin-make".into())
            .spawn(move || {
                let _ = tx.send(make(&runtime, &plugin, job));
            });
        if spawned.is_err() {
            let (tx, rx) = crossbeam_channel::bounded(1);
            let _ = tx.send(Err(CallError::Load("could not start a thread".into())));
            return rx;
        }
        rx
    }

    // ---- API 1.4: grouping songs (ADR-0030) ----------------------------------------------

    /// `sorter.plan`: what grouping would do now and needs first, facet by
    /// facet. A Pro capability.
    pub fn sorter_plan(&self, id: &str) -> Reply<SorterPlan> {
        self.call(id, Some(Capability::SortSongs), |ctx| {
            let budget = Budget::call(&ctx.runtime.limits);
            let result = ctx.call_part(
                budget,
                "sort_songs",
                |exports| exports.sorter.as_ref(),
                |sorter, store| sorter.jellyfesh_plugin_sorter().call_plan(store),
            )?;
            let plan = result.map_err(|e| CallError::Plugin(e.into()))?;
            Ok(sanitize::sorter_plan(plan.into()))
        })
    }

    /// `sorter.classify`: a group for each of `job.songs` by `job.facet`,
    /// the plugin's `text.embed` served by `job.access` (ADR-0030). Runs in
    /// an instance of its own on a thread of its own, under its limits (5
    /// minutes, 5 s of plugin CPU, 128 MiB), so the plugin's other calls go
    /// on meanwhile; `job.cancel` stops it. At most 64 songs and 1 MiB of
    /// text. A Pro capability.
    pub fn sort_songs(&self, id: &str, job: SortJob) -> Reply<Vec<SortVerdict>> {
        let (tx, rx) = crossbeam_channel::bounded(1);
        let plugin = match self.callable(id, Some(Capability::SortSongs)) {
            Ok(plugin) => plugin,
            Err(error) => {
                let _ = tx.send(Err(error));
                return rx;
            }
        };
        let runtime = self.inner.runtime.clone();
        let spawned = std::thread::Builder::new()
            .name("jf-plugin-sort".into())
            .spawn(move || {
                let _ = tx.send(sort(&runtime, &plugin, job));
            });
        if spawned.is_err() {
            let (tx, rx) = crossbeam_channel::bounded(1);
            let _ = tx.send(Err(CallError::Load("could not start a thread".into())));
            return rx;
        }
        rx
    }

    /// `appearance.look`, checked (ADR-0020 §1): numbers clamped, NaN
    /// dropped, duplicates removed, a library place kept. A Pro capability.
    pub fn appearance_look(&self, id: &str) -> Reply<Look> {
        self.call(id, Some(Capability::Appearance), |ctx| {
            let budget = Budget::call(&ctx.runtime.limits);
            let result = ctx.call_part(
                budget,
                "appearance",
                |exports| exports.appearance.as_ref(),
                |appearance, store| appearance.jellyfesh_plugin_appearance().call_look(store),
            )?;
            let look = result.map_err(|e| CallError::Plugin(e.into()))?;
            Ok(sanitize::look(look.into()))
        })
    }

    /// The look the plugin would give with `settings_json` (ADR-0046: a look being tried),
    /// checked like [`PluginHost::appearance_look`]. The settings are checked against the
    /// plugin's schema (an error says why they do not fit) and are never stored: in one job, the
    /// running plugin is told them (`meta.settings-changed`), asked for its look, and told its
    /// stored settings again, so no other call sees them. Unlike `appearance_look`, it answers
    /// while Pro is off: the app shows the look only while it is being tried, and keeping it
    /// needs Pro.
    pub fn appearance_look_for(&self, id: &str, settings_json: &str) -> Reply<Look> {
        let tried = match self.check_settings(id, settings_json) {
            Ok(tried) => tried.to_string(),
            Err(error) => {
                let error = match error {
                    HostError::NotInstalled(id) => CallError::NotInstalled(id),
                    other => CallError::Plugin(crate::types::PluginError::InvalidInput(other.to_string())),
                };
                let (tx, rx) = crossbeam_channel::bounded(1);
                let _ = tx.send(Err(error));
                return rx;
            }
        };
        self.call(id, None, move |ctx| {
            if !ctx.plugin.manifest.capabilities.contains(&Capability::Appearance) {
                return Err(CallError::NotDeclared(Capability::Appearance.to_string()));
            }
            let budget = || Budget::call(&ctx.runtime.limits);
            ctx.call(budget(), Protected::default(), |source, store| {
                source
                    .jellyfesh_plugin_meta()
                    .call_settings_changed(store, &tried)
            })?
            .map_err(|e| CallError::Plugin(e.into()))?;
            let result = ctx.call_part(
                budget(),
                "appearance",
                |exports| exports.appearance.as_ref(),
                |appearance, store| appearance.jellyfesh_plugin_appearance().call_look(store),
            );
            // Its own settings again, unless the call stopped the instance (a new one starts
            // with them).
            if ctx.is_live() {
                let stored = ctx.plugin.services.settings_json();
                let restored = ctx.call(budget(), Protected::default(), |source, store| {
                    source
                        .jellyfesh_plugin_meta()
                        .call_settings_changed(store, &stored)
                });
                if !matches!(restored, Ok(Ok(()))) {
                    // Whatever it said, it may still hold the tried settings: start afresh.
                    ctx.restart();
                }
            }
            let look = result?.map_err(|e| CallError::Plugin(e.into()))?;
            Ok(sanitize::look(look.into()))
        })
    }

    /// `discover.discover`: the source's Discover page, checked (at most 12
    /// shelves of 50 items, images from the allowlist).
    pub fn discover(&self, id: &str) -> Reply<Vec<Shelf>> {
        self.call(id, Some(Capability::Discover), |ctx| {
            let budget = Budget::call(&ctx.runtime.limits);
            let result = ctx.call_part(
                budget,
                "discover",
                |exports| exports.discover.as_ref(),
                |discover, store| discover.jellyfesh_plugin_discover().call_discover(store),
            )?;
            let shelves: Vec<Shelf> = result
                .map_err(|e| CallError::Plugin(e.into()))?
                .into_iter()
                .map(Into::into)
                .collect();
            let services = &ctx.plugin.services;
            let allows = |url: &url::Url| services.allows(url);
            Ok(sanitize::shelves(shelves, &services.checker(&allows)))
        })
    }

    /// `details.details`: notes, biography, a large picture and facts for
    /// `item`, checked (at most 32 facts, texts cut, the image from the
    /// allowlist).
    pub fn details(&self, id: &str, item: Item) -> Reply<ItemDetails> {
        self.call(id, Some(Capability::Details), move |ctx| {
            let budget = Budget::call(&ctx.runtime.limits);
            let item = wit::Item::from(item);
            let result = ctx.call_part(
                budget,
                "details",
                |exports| exports.details.as_ref(),
                |details, store| details.jellyfesh_plugin_details().call_details(store, &item),
            )?;
            let details = result.map_err(|e| CallError::Plugin(e.into()))?;
            let services = &ctx.plugin.services;
            let allows = |url: &url::Url| services.allows(url);
            Ok(sanitize::details(details.into(), &services.checker(&allows)))
        })
    }

    /// `comments.comments`: a page of comments on `item`, checked (at most
    /// 50 of each kind, 2 000 characters each, avatars from the allowlist).
    pub fn comments(&self, id: &str, item: Item, page: PageRequest) -> Reply<CommentPage> {
        let page = clamp_page(PageRequest {
            limit: page.limit.min(sanitize::MAX_COMMENTS as u32),
            ..page
        });
        self.call(id, Some(Capability::Comments), move |ctx| {
            let budget = Budget::call(&ctx.runtime.limits);
            let (item, request) = (wit::Item::from(item), wit::PageRequest::from(page));
            let result = ctx.call_part(
                budget,
                "comments",
                |exports| exports.comments.as_ref(),
                |comments, store| {
                    comments
                        .jellyfesh_plugin_comments()
                        .call_comments(store, &item, &request)
                },
            )?;
            let page = result.map_err(|e| CallError::Plugin(e.into()))?;
            let services = &ctx.plugin.services;
            let allows = |url: &url::Url| services.allows(url);
            Ok(sanitize::comments(page.into(), &services.checker(&allows)))
        })
    }

    // ---- API 1.3 ----------------------------------------------------------------------------

    /// `library.likes`: the person's liked tracks, albums or artists
    /// (`kind`; playlists and folders answer `unsupported` without asking
    /// the plugin), checked like any page: cut to the limit, unusable items
    /// and items of another kind dropped, images only from the allowlist.
    pub fn library_likes(&self, id: &str, kind: ItemKind, page: PageRequest) -> Reply<ItemPage> {
        if !matches!(kind, ItemKind::Track | ItemKind::Album | ItemKind::Artist) {
            let (tx, rx) = crossbeam_channel::bounded(1);
            let _ = tx.send(Err(CallError::Plugin(crate::types::PluginError::Unsupported)));
            return rx;
        }
        let page = clamp_page(page);
        self.call(id, Some(Capability::Library), move |ctx| {
            let budget = Budget::call(&ctx.runtime.limits);
            let (wit_kind, request) = (wit::ItemKind::from(kind), wit::PageRequest::from(page.clone()));
            let result = ctx.call_part(
                budget,
                "library",
                |exports| exports.library.as_ref(),
                |library, store| {
                    library
                        .jellyfesh_plugin_library()
                        .call_likes(store, wit_kind, &request)
                },
            )?;
            let answer = result.map_err(|e| CallError::Plugin(e.into()))?;
            let services = &ctx.plugin.services;
            let allows = |url: &url::Url| services.allows(url);
            Ok(sanitize::likes(
                answer.into(),
                kind,
                page.limit,
                &services.checker(&allows),
            ))
        })
    }

    /// `library.playlists`: the person's own and followed playlists,
    /// checked: cut to the limit, entries that are not usable playlists
    /// dropped, images only from the allowlist.
    pub fn library_playlists(&self, id: &str, page: PageRequest) -> Reply<PlaylistPage> {
        let page = clamp_page(page);
        self.call(id, Some(Capability::Library), move |ctx| {
            let budget = Budget::call(&ctx.runtime.limits);
            let request = wit::PageRequest::from(page.clone());
            let result = ctx.call_part(
                budget,
                "library",
                |exports| exports.library.as_ref(),
                |library, store| library.jellyfesh_plugin_library().call_playlists(store, &request),
            )?;
            let answer = result.map_err(|e| CallError::Plugin(e.into()))?;
            let services = &ctx.plugin.services;
            let allows = |url: &url::Url| services.allows(url);
            Ok(sanitize::playlists(
                answer.into(),
                page.limit,
                &services.checker(&allows),
            ))
        })
    }

    /// `download.download`: where to fetch `item` at `quality` (ADR-0025).
    /// Only for plugins whose manifest declares `download` (the host refuses
    /// the others with [`CallError::NotDeclared`]); the URL must be on the
    /// plugin's allowlist, `container` is a short extension. A plugin answers
    /// `unsupported` when the server does not let the account download.
    pub fn download(&self, id: &str, item: Item, quality: DownloadQuality) -> Reply<DownloadInfo> {
        self.call(id, Some(Capability::Download), move |ctx| {
            let budget = Budget::call(&ctx.runtime.limits);
            let item = wit::Item::from(item);
            let quality =
                crate::bindings::download::exports::jellyfesh::plugin::download::DownloadQuality::from(
                    quality,
                );
            let result = ctx.call_part(
                budget,
                "download",
                |exports| exports.download.as_ref(),
                |download, store| {
                    download
                        .jellyfesh_plugin_download()
                        .call_download(store, &item, quality)
                },
            )?;
            let info = result.map_err(|e| CallError::Plugin(e.into()))?;
            let services = &ctx.plugin.services;
            let allows = |url: &url::Url| services.allows(url);
            sanitize::download(info.into(), &services.checker(&allows))
        })
    }

    // ---- API 1.5 ----------------------------------------------------------------------------

    /// `similar.similar`: up to `count` playable tracks like `item`, one of
    /// the plugin's tracks (API 1.5, ADR-0035: what Radio plays). Only for
    /// plugins whose manifest declares `similar` (the others answer
    /// [`CallError::NotDeclared`]). The plugin is asked for 1–50 songs
    /// ([`sanitize::similar_count`]) under the usual limits of a call (CPU,
    /// wall-clock time, memory); the answer is checked like a page: unusable
    /// items, items that are not playable tracks, the song itself and
    /// repeated ids are left out, images must be on the allowlist, and at
    /// most `count` tracks are kept, however many the plugin sent.
    pub fn similar(&self, id: &str, item: Item, count: u32) -> Reply<Vec<Item>> {
        let count = sanitize::similar_count(count);
        self.call(id, Some(Capability::Similar), move |ctx| {
            let budget = Budget::call(&ctx.runtime.limits);
            let seed = item.id.clone();
            let item = wit::Item::from(item);
            let result = ctx.call_part(
                budget,
                "similar",
                |exports| exports.similar.as_ref(),
                |similar, store| {
                    similar
                        .jellyfesh_plugin_similar()
                        .call_similar(store, &item, count)
                },
            )?;
            let items = result.map_err(|e| CallError::Plugin(e.into()))?;
            let services = &ctx.plugin.services;
            let allows = |url: &url::Url| services.allows(url);
            Ok(sanitize::similar(
                items.into_iter().map(Into::into).collect(),
                &seed,
                count,
                &services.checker(&allows),
            ))
        })
    }

    /// Logs out of the active account (ADR-0029 §1; a plugin without
    /// accounts: its own sign-in). See [`PluginHost::logout_account`].
    pub fn logout(&self, id: &str) -> Reply<()> {
        let owner = self.get(id).ok().and_then(|plugin| plugin.services.active());
        self.logout_owner(id, owner)
    }

    /// Logs out of one account: calls the plugin's `auth.logout` in that
    /// account (so it can revoke tokens), then deletes the account's
    /// secrets, cookie jar and kv values whatever the plugin answered
    /// (ADR-0015, ADR-0029 §1); when it was active, the first account left
    /// becomes active. The reply carries the plugin's own error, if any,
    /// after the credentials are gone. A plugin that cannot be called now
    /// (turned off, or community plugins are off) is not asked; the
    /// credentials are deleted all the same and the reply is `Ok`.
    pub fn logout_account(&self, id: &str, account: &str) -> Reply<()> {
        let known = self
            .get(id)
            .is_ok_and(|plugin| plugin.services.accounts().iter().any(|a| a.id == account));
        if !known {
            let (tx, rx) = crossbeam_channel::bounded(1);
            let _ = tx.send(Err(CallError::Plugin(crate::types::PluginError::InvalidInput(
                format!("there is no account {account}"),
            ))));
            return rx;
        }
        self.logout_owner(id, Some(account.to_owned()))
    }

    fn logout_owner(&self, id: &str, owner: crate::accounts::Owner) -> Reply<()> {
        if let Ok(plugin) = self.get(id)
            && plugin.manifest.capabilities.contains(&Capability::Auth)
            && matches!(
                self.callable(id, Some(Capability::Auth)),
                Err(CallError::Disabled(_) | CallError::CommunityDisabled)
            )
        {
            plugin.services.forget(&owner);
            let (tx, rx) = crossbeam_channel::bounded(1);
            let _ = tx.send(Ok(()));
            return rx;
        }
        self.call(id, Some(Capability::Auth), move |ctx| {
            ctx.owner = owner;
            let budget = Budget::auth_step(&ctx.runtime.limits);
            let result = ctx.call(budget, Protected::default(), |source, store| {
                source.jellyfesh_plugin_auth().call_logout(store)
            });
            ctx.restart();
            ctx.plugin.services.forget(&ctx.owner);
            result?.map_err(|e| CallError::Plugin(e.into()))
        })
    }

    /// Makes `account` the plugin's active account (ADR-0029 §1). The next
    /// call starts a fresh instance in it.
    pub fn switch_account(&self, id: &str, account: &str) -> Result<(), HostError> {
        let plugin = self.get(id)?;
        if plugin.services.switch_to(account) {
            Ok(())
        } else {
            Err(HostError::Other(format!(
                "{} has no account {account}",
                plugin.manifest.name
            )))
        }
    }
}

/// Runs one `maker.make` call in an instance of its own.
fn make(runtime: &Runtime, plugin: &Arc<Plugin>, job: MakeJob) -> Result<Made, CallError> {
    let prepared = plugin
        .prepared(runtime)
        .map_err(|e| CallError::Load(e.to_string()))?;
    let mut instance: Instance = runtime
        .instantiate_with(
            &prepared,
            &plugin.services,
            &plugin.services.active(),
            runtime.limits.make_memory,
        )
        .inspect_err(|error| plugin.record_violation(error, runtime))?;
    let track = NEXT_TRACK.fetch_add(1, Ordering::Relaxed);
    let allowed: Vec<String> = job
        .allowed_origins
        .iter()
        .filter_map(|o| sanitize::origin(o))
        .collect();
    let maker = MakerCall {
        track,
        access: job.access.clone(),
        allowed,
        upload_to: job.upload_to.clone(),
        read_audio: false,
        stage: None,
    };
    let song = crate::convert::song(job.song, track);
    let started = std::time::Instant::now();
    let call = Instance::make_call(Budget::make(&runtime.limits), maker, job.cancel.clone());
    let result = instance.call_with(call, |exports, store| match &exports.maker {
        Some(maker) => maker.jellyfesh_plugin_maker().call_make(store, &song).map(Some),
        None => Ok(None),
    });
    match &result {
        Ok(_) => plugin.services.reset_strikes(),
        Err(error) => plugin.record_violation(error, runtime),
    }
    let answer = result?.ok_or_else(|| CallError::NotDeclared("make_lyrics".into()))?;
    if job.cancel.load(Ordering::Relaxed) {
        return Err(CallError::Cancelled);
    }
    // Its requests may outlast the deadline without the plugin's code running
    // into it; the answer is late all the same. The time the app's recogniser
    // took is not the plugin's.
    if started.elapsed() > runtime.limits.make_wall + instance.store.data().call.given {
        return Err(CallError::Timeout);
    }
    let made = answer.map_err(|e| CallError::Plugin(e.into()))?;
    sanitize::made(made.into())
}

/// Runs one `sorter.classify` call in an instance of its own.
fn sort(runtime: &Runtime, plugin: &Arc<Plugin>, job: SortJob) -> Result<Vec<SortVerdict>, CallError> {
    let songs = sanitize::sort_songs(job.songs)?;
    let prepared = plugin
        .prepared(runtime)
        .map_err(|e| CallError::Load(e.to_string()))?;
    let mut instance: Instance = runtime
        .instantiate_with(
            &prepared,
            &plugin.services,
            &plugin.services.active(),
            runtime.limits.sort_memory,
        )
        .inspect_err(|error| plugin.record_violation(error, runtime))?;
    let wit_songs: Vec<crate::bindings::sorter::exports::jellyfesh::plugin::sorter::Song> =
        songs.iter().cloned().map(Into::into).collect();
    let facet = job.facet.into();
    let started = std::time::Instant::now();
    let call = Instance::sort_call(
        Budget::sort(&runtime.limits),
        SortCall {
            access: job.access.clone(),
        },
        job.cancel.clone(),
    );
    let result = instance.call_with(call, |exports, store| match &exports.sorter {
        Some(sorter) => sorter
            .jellyfesh_plugin_sorter()
            .call_classify(store, facet, &wit_songs)
            .map(Some),
        None => Ok(None),
    });
    match &result {
        Ok(_) => plugin.services.reset_strikes(),
        Err(error) => plugin.record_violation(error, runtime),
    }
    let answer = result?.ok_or_else(|| CallError::NotDeclared("sort_songs".into()))?;
    if job.cancel.load(Ordering::Relaxed) {
        return Err(CallError::Cancelled);
    }
    // Embedding in the host may outlast the deadline without the plugin's
    // code running into it; the answer is late all the same.
    if started.elapsed() > runtime.limits.sort_wall {
        return Err(CallError::Timeout);
    }
    let verdicts = answer.map_err(|e| CallError::Plugin(e.into()))?;
    sanitize::verdicts(verdicts.into_iter().map(Into::into).collect(), &songs)
}

/// Waits for a reply; a disconnected channel means the host shut down.
pub fn wait<T>(reply: &Reply<T>) -> Result<T, CallError> {
    reply.recv().unwrap_or(Err(CallError::Shutdown))
}

/// A page from the plugin, checked: invalid items dropped, cut to `limit`,
/// images only from the allowlist.
fn checked_page(answer: wit::ItemPage, limit: u32, services: &crate::services::Services) -> ItemPage {
    let allows = |url: &url::Url| services.allows(url);
    sanitize::page(answer.into(), limit, &services.checker(&allows))
}

fn clamp_page(page: PageRequest) -> PageRequest {
    PageRequest {
        cursor: page.cursor.filter(|c| c.len() <= 4096),
        limit: page.limit.clamp(1, sanitize::MAX_PAGE),
    }
}

fn is_official(plugin: &Plugin) -> bool {
    matches!(plugin.signature, SignatureStatus::Trusted { .. })
}

fn check_enabled(plugin: &Plugin) -> Result<(), CallError> {
    let state = plugin.services.state();
    if state.enabled {
        Ok(())
    } else {
        Err(CallError::Disabled(
            state
                .disabled_reason
                .unwrap_or_else(|| "turned off in Sources settings".into()),
        ))
    }
}

/// Stops a plugin: no more work, pending calls dropped, instance dropped.
fn close(plugin: &Plugin) {
    let mut slot = plugin.slot.lock();
    slot.closed = true;
    slot.clear();
    slot.instance = None;
}

fn read_limited(path: &Path) -> Result<Vec<u8>, HostError> {
    let size = std::fs::metadata(path)?.len();
    if size > MAX_PACKAGE_FILE {
        return Err(HostError::Package("the package is larger than 40 MiB".into()));
    }
    Ok(std::fs::read(path)?)
}
