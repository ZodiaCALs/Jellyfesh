//! Running a plugin crate in a real [`PluginHost`]: building its component,
//! packing it with the crate's `manifest.toml`, settings schema and icon,
//! signing it with the published test key, and installing it into a host in
//! a temporary folder.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use jf_net::{Proxies, ProxyChoice};
use jf_plugin_build::Build;
use jf_plugin_host::package::{ICON, PackageBuilder};
use jf_plugin_host::trust::{TrustList, test_key_seed};
use jf_plugin_host::{
    AuthFlow, AuthKind, AuthStep, CallError, FieldValue, HostConfig, HostOptions, Item, ItemKind, Limits,
    MemorySecretStore, PageRequest, PluginHost, PluginInfo, Reply, Resolve, SearchFilters, SecretError,
    SecretStore,
};

/// The workspace root (this crate lives in `plugins/testkit`).
pub fn workspace_root() -> PathBuf {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    here.ancestors().nth(2).unwrap_or(here).to_path_buf()
}

/// The cargo target folder the running test binary was built in.
pub fn target_dir() -> PathBuf {
    let exe = std::env::current_exe().expect("test executable path");
    // <target>/<profile>/deps/<test binary>
    exe.ancestors().nth(3).expect("target folder").to_path_buf()
}

/// The component of a plugin package of the Jellyfesh workspace (debug
/// build), built once per test binary with the same steps as
/// `jf-plugin build`.
pub fn component(package: &str) -> Vec<u8> {
    component_in(&workspace_root(), package)
}

/// The component of the plugin package `package`, built by cargo run in
/// `dir` (the crate's folder, so a plugin outside this repository builds in
/// its own workspace), once per test binary.
pub fn component_in(dir: &Path, package: &str) -> Vec<u8> {
    static BUILT: OnceLock<Mutex<HashMap<String, Vec<u8>>>> = OnceLock::new();
    let cache = BUILT.get_or_init(|| Mutex::new(HashMap::new()));
    let mut cache = cache.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(wasm) = cache.get(package) {
        return wasm.clone();
    }
    let target = target_dir();
    let built = jf_plugin_build::build(&Build {
        target_dir: Some(target.clone()),
        out: Some(target.join("plugin-tests").join(format!("{package}.wasm"))),
        quiet: true,
        ..Build::new(dir, package)
    })
    .unwrap_or_else(|e| panic!("building {package}: {e:#}"));
    cache.insert(package.to_string(), built.component.clone());
    built.component
}

/// The files of a plugin crate that go into its package.
#[derive(Debug, Clone)]
pub struct PluginFiles {
    /// `manifest.toml`.
    pub manifest: String,
    /// The settings schema's file name and text, if the manifest names one.
    pub schema: Option<(String, String)>,
    /// `icon.png`, if the crate has one.
    pub icon: Option<Vec<u8>>,
    /// Translations of the settings schema (API 1.2): `l10n/<language>.json`
    /// entry names and texts, from the crate's `l10n/` folder.
    pub translations: Vec<(String, String)>,
}

impl PluginFiles {
    /// Reads `manifest.toml`, the schema it names, `icon.png` and the
    /// translations in `l10n/` from a plugin crate's folder.
    pub fn read(crate_dir: &Path) -> PluginFiles {
        let manifest = std::fs::read_to_string(crate_dir.join("manifest.toml")).expect("manifest.toml");
        let parsed = jf_plugin_host::manifest::parse(&manifest).expect("a valid manifest.toml");
        let schema = parsed.settings_schema.map(|name| {
            let text = std::fs::read_to_string(crate_dir.join(&name)).expect("the settings schema");
            (name, text)
        });
        let icon = std::fs::read(crate_dir.join(ICON)).ok();
        let mut translations = Vec::new();
        if let Ok(entries) = std::fs::read_dir(crate_dir.join("l10n")) {
            for entry in entries.flatten() {
                let file = entry.file_name().to_string_lossy().into_owned();
                let name = format!("{}{file}", jf_plugin_host::l10n::FOLDER);
                let text = std::fs::read_to_string(entry.path()).expect("a translation");
                translations.push((name, text));
            }
            translations.sort();
        }
        PluginFiles {
            manifest,
            schema,
            icon,
            translations,
        }
    }

    /// For a plugin of an online service, whose manifest allows only the
    /// service's own hosts: the same files with a string setting `key`
    /// (format `uri`) added to the settings schema and `${settings.<key>}` to
    /// `[network] allow`, so a test can point the plugin at a
    /// [`crate::TestServer`] instead of the service.
    ///
    /// Only test packages carry the setting. The host refuses settings that
    /// the package's schema does not name, so a published plugin never
    /// receives one and keeps to its fixed hosts. The manifest must list
    /// `allow = [` on one line under `[network]`.
    pub fn with_test_server_setting(mut self, key: &str) -> PluginFiles {
        let entry = format!("\"${{settings.{key}}}\"");
        let mut found = false;
        let lines: Vec<String> = self
            .manifest
            .lines()
            .map(|line| match line.trim_start().strip_prefix("allow = [") {
                Some(rest) if !found => {
                    found = true;
                    let rest = rest.trim_start();
                    if rest.starts_with(']') {
                        format!("allow = [{entry}{rest}")
                    } else {
                        format!("allow = [{entry}, {rest}")
                    }
                }
                _ => line.to_string(),
            })
            .collect();
        assert!(found, "the manifest has no `allow = [` line under [network]");
        self.manifest = lines.join("\n") + "\n";
        let (name, text) = self.schema.take().expect("the manifest names a settings schema");
        let mut schema: serde_json::Value = serde_json::from_str(&text).expect("the settings schema is JSON");
        let properties = schema
            .as_object_mut()
            .and_then(|o| {
                o.entry("properties")
                    .or_insert_with(|| serde_json::json!({}))
                    .as_object_mut()
            })
            .expect("the settings schema is an object");
        properties.insert(
            key.to_string(),
            serde_json::json!({ "type": "string", "format": "uri", "title": "Test Server" }),
        );
        self.schema = Some((name, schema.to_string()));
        self
    }

    /// The plugin id from the manifest.
    pub fn id(&self) -> String {
        jf_plugin_host::manifest::parse(&self.manifest)
            .expect("a valid manifest.toml")
            .id
    }

    /// A `.jfpkg` with `wasm`, signed with the test key when `signed`.
    pub fn package(&self, wasm: Vec<u8>, signed: bool) -> Vec<u8> {
        let mut builder = PackageBuilder::new().manifest(&self.manifest).wasm(wasm);
        if let Some((name, text)) = &self.schema {
            builder = builder.file(name, text.as_bytes().to_vec());
        }
        if let Some(icon) = &self.icon {
            builder = builder.icon(icon.clone());
        }
        for (name, text) in &self.translations {
            builder = builder.file(name, text.as_bytes().to_vec());
        }
        if signed {
            builder = builder.sign(test_key_seed());
        }
        builder.build().expect("building the package")
    }
}

/// A plugin host in a temporary folder that trusts the test key.
pub struct Env {
    /// The temporary folder (the host's files live in `plugins/`).
    pub dir: tempfile::TempDir,
    /// The host.
    pub host: PluginHost,
    /// The keystore stand-in.
    pub secrets: Arc<MemorySecretStore>,
    /// Names the test gave addresses ([`Env::with_names`]).
    resolver: Arc<Names>,
    /// The keystore's limit per entry ([`Env::with_keystore_limit`]).
    limit: Option<usize>,
}

/// The keystore stand-in as the host sees it: entries of at most `limit`
/// UTF-16 code units when there is one, refused as Windows' Credential
/// Manager refuses them through `keyring` (one entry per secret, 2,560 bytes
/// of UTF-16), so a test can show what a plugin does when its keystore
/// will not keep a secret.
#[derive(Debug)]
struct Keystore {
    store: Arc<MemorySecretStore>,
    limit: Option<usize>,
}

impl SecretStore for Keystore {
    fn get(&self, key: &str) -> Result<Option<String>, SecretError> {
        self.store.get(key)
    }

    fn set(&self, key: &str, value: &str) -> Result<(), SecretError> {
        if let Some(limit) = self.limit
            && value.encode_utf16().count() > limit
        {
            return Err(SecretError(format!(
                "Value of 'password encoded as UTF-16' is longer than the platform limit of {} chars",
                limit * 2
            )));
        }
        self.store.set(key, value)
    }

    fn delete(&self, key: &str) -> Result<(), SecretError> {
        self.store.delete(key)
    }
}

/// The names a test gave addresses; any other name goes to the system.
#[derive(Debug)]
struct Names(HashMap<String, std::net::IpAddr>);

impl Resolve for Names {
    fn lookup(&self, host: &str, port: u16) -> std::io::Result<Vec<std::net::IpAddr>> {
        match self.0.get(&host.trim_end_matches('.').to_ascii_lowercase()) {
            Some(ip) => Ok(vec![*ip]),
            None => jf_plugin_host::SystemResolver.lookup(host, port),
        }
    }
}

impl std::fmt::Debug for Env {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Env").field("dir", &self.dir.path()).finish()
    }
}

impl Default for Env {
    fn default() -> Env {
        Env::new()
    }
}

impl Env {
    /// A fresh host with production limits.
    pub fn new() -> Env {
        Env::with_names(&[])
    }

    /// A fresh host whose plugins find each of `names` (a host name) at its
    /// address, such as `("jellyfin.test", "127.0.0.1")`, so a test server
    /// can stand for a server known by name; other names resolve as usual.
    pub fn with_names(names: &[(&str, &str)]) -> Env {
        Env::open(names, None)
    }

    /// A fresh host whose keystore refuses a secret longer than `units`
    /// UTF-16 code units, with the words `keyring` uses on Windows (whose
    /// Credential Manager holds 1,280 in one entry).
    pub fn with_keystore_limit(units: usize) -> Env {
        Env::open(&[], Some(units))
    }

    fn open(names: &[(&str, &str)], limit: Option<usize>) -> Env {
        let dir = tempfile::tempdir().expect("temporary folder");
        let secrets = Arc::new(MemorySecretStore::new());
        let resolver = Arc::new(Names(
            names
                .iter()
                .map(|(name, ip)| (name.to_ascii_lowercase(), ip.parse().expect("an IP address")))
                .collect(),
        ));
        let host = Env::open_with(dir.path(), &secrets, limit, resolver.clone());
        Env {
            dir,
            host,
            secrets,
            resolver,
            limit,
        }
    }

    fn open_with(
        dir: &Path,
        secrets: &Arc<MemorySecretStore>,
        limit: Option<usize>,
        resolver: Arc<dyn Resolve>,
    ) -> PluginHost {
        let config = HostConfig {
            dir: dir.join("plugins"),
            cache_dir: dir.join("cache"),
            secrets: Arc::new(Keystore {
                store: secrets.clone(),
                limit,
            }),
            allow_community: false,
        };
        // No proxy, whatever the machine running the tests has.
        let proxies = Arc::new(Proxies::with_resolver(resolver.clone()));
        proxies.set_choice(ProxyChoice::None);
        let options = HostOptions {
            trust: TrustList::builtin().with_test_key(),
            resolver,
            proxies,
            limits: Limits::default(),
            ..HostOptions::default()
        };
        PluginHost::with_options(config, options).expect("opening the plugin host")
    }

    /// Another host on the same folder and keystore (an app restart).
    pub fn reopen(&self) -> PluginHost {
        Env::open_with(self.dir.path(), &self.secrets, self.limit, self.resolver.clone())
    }

    /// Builds the plugin crate in `crate_dir` (cargo package `package`),
    /// packs and signs it with the test key, and installs it.
    pub fn install_crate(&self, crate_dir: &Path, package: &str) -> PluginInfo {
        let files = PluginFiles::read(crate_dir);
        let bytes = files.package(component_in(crate_dir, package), true);
        let path = self.dir.path().join(format!("{}.jfpkg", files.id()));
        std::fs::write(&path, bytes).expect("writing the package");
        self.host
            .install(&path)
            .unwrap_or_else(|e| panic!("installing {package}: {e}"))
    }

    /// Packs `files` (for example [`PluginFiles::with_test_server_setting`])
    /// with the component of the crate in `crate_dir` (cargo package
    /// `package`), signs it with the test key and installs it.
    pub fn install_files(&self, crate_dir: &Path, package: &str, files: &PluginFiles) -> PluginInfo {
        let bytes = files.package(component_in(crate_dir, package), true);
        let path = self.dir.path().join(format!("{}.jfpkg", files.id()));
        std::fs::write(&path, bytes).expect("writing the package");
        self.host
            .install(&path)
            .unwrap_or_else(|e| panic!("installing {package}: {e}"))
    }

    /// Sets the plugin's settings.
    pub fn settings(&self, id: &str, settings: serde_json::Value) {
        self.host
            .set_settings(id, &settings.to_string())
            .unwrap_or_else(|e| panic!("settings {settings}: {e}"));
    }

    /// Every file under the host's folder whose bytes contain `needle`.
    pub fn files_containing(&self, needle: &str) -> Vec<PathBuf> {
        let mut found = Vec::new();
        let mut stack = vec![self.dir.path().to_path_buf()];
        while let Some(path) = stack.pop() {
            if path.is_dir() {
                for entry in std::fs::read_dir(&path).into_iter().flatten().flatten() {
                    stack.push(entry.path());
                }
            } else if let Ok(bytes) = std::fs::read(&path)
                && bytes.windows(needle.len()).any(|w| w == needle.as_bytes())
            {
                found.push(path);
            }
        }
        found
    }
}

/// Waits for a call's answer (at most 30 s).
pub fn recv<T>(reply: Reply<T>) -> Result<T, CallError> {
    reply
        .recv_timeout(Duration::from_secs(30))
        .expect("no answer within 30 s")
}

/// The first page of `limit` items.
pub fn page(limit: u32) -> PageRequest {
    PageRequest { cursor: None, limit }
}

/// The page after `cursor`.
pub fn next_page(cursor: Option<String>, limit: u32) -> PageRequest {
    PageRequest { cursor, limit }
}

/// Search filters for these kinds (none: every kind).
pub fn kinds(kinds: &[ItemKind]) -> SearchFilters {
    SearchFilters {
        kinds: kinds.to_vec(),
    }
}

/// Starts a login of `kind` and returns the flow.
pub fn login(host: &PluginHost, id: &str, kind: AuthKind) -> AuthFlow {
    host.begin_auth(id, kind)
        .unwrap_or_else(|e| panic!("starting a {kind} login: {e}"))
}

/// The next step of a login flow (at most 30 s).
pub fn next_step(flow: &AuthFlow) -> AuthStep {
    flow.steps()
        .recv_timeout(Duration::from_secs(30))
        .expect("no login step within 30 s")
}

/// The last step of a login flow, skipping the ones before it.
pub fn final_step(flow: &AuthFlow) -> AuthStep {
    loop {
        let step = next_step(flow);
        if step.is_final() {
            return step;
        }
    }
}

/// Form values.
pub fn fields(pairs: &[(&str, &str)]) -> Vec<FieldValue> {
    pairs
        .iter()
        .map(|(name, value)| FieldValue {
            name: name.to_string(),
            value: value.to_string(),
        })
        .collect()
}

/// An item of `kind` with only an id and a title, as the host passes back
/// what it stored.
pub fn item(kind: ItemKind, id: &str, title: &str) -> Item {
    Item {
        id: id.into(),
        kind,
        title: title.into(),
        artist: None,
        album: None,
        album_id: None,
        artist_id: None,
        duration_ms: None,
        track_number: None,
        disc_number: None,
        year: None,
        child_count: None,
        isrc: None,
        artwork: None,
        explicit: false,
        playable: true,
        unplayable: None,
    }
}
