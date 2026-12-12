//! Compiled components kept on disk (ADR-0003 §3, ADR-0037).
//!
//! Compiling a plugin's component with Cranelift takes 0.1–0.6 s (a release
//! plugin of 400–750 KiB), and the host used to do it again on each plugin's
//! first call after every start: the first search or source page after a
//! launch waited for it. Loading a compiled component instead takes about a
//! millisecond.
//!
//! Loading compiled code ([`Component::deserialize`]) runs whatever native
//! code the file holds, so the host loads only files it wrote itself:
//!
//! * each file carries an HMAC-SHA256 tag over the plugin's id, the SHA-256
//!   of its component, the engine's compatibility hash and the compiled code,
//!   made with a key kept in the secret store (the system keystore in the
//!   apps), never on disk. A file anyone else wrote or changed, or one made
//!   from another component, does not verify and is compiled again;
//! * the file's name holds the component's hash and the engine's (wasmtime's
//!   version and configuration), so an update of either compiles afresh;
//! * without the key (a locked keystore), nothing is kept or loaded.
//!
//! Files live in `<cache_dir>/compiled/<plugin>-<hash>.cwasm`: one per plugin
//! (a new one replaces the plugin's others), gone when it is uninstalled.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use hmac::{Hmac, KeyInit, Mac};
use sha2::{Digest, Sha256};
use wasmtime::Engine;
use wasmtime::component::Component;

use crate::secrets::SecretStore;
use crate::storage::write_atomic;

/// What a file starts with: format and version.
const MAGIC: &[u8; 8] = b"JFCWASM1";
/// The keystore entry of the key; `~host` is no plugin id, so no plugin's
/// namespace can reach it.
pub(crate) const KEY_ENTRY: &str = "jellyfesh/~host/~compiled-code-key";

type Tag = Hmac<Sha256>;

/// Compiled components on disk, and how many were compiled or loaded.
pub(crate) struct CompiledCache {
    dir: PathBuf,
    secrets: Arc<dyn SecretStore>,
    /// The key, read (or made) on first use; `None` when the store failed.
    key: OnceLock<Option<[u8; 32]>>,
    /// The engine's compatibility hash, in hex.
    engine: String,
    pub(crate) compiled: AtomicU64,
    pub(crate) loaded: AtomicU64,
}

impl std::fmt::Debug for CompiledCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CompiledCache")
            .field("dir", &self.dir)
            .field("compiled", &self.compiled)
            .field("loaded", &self.loaded)
            .finish_non_exhaustive()
    }
}

impl CompiledCache {
    pub(crate) fn new(cache_dir: &Path, secrets: Arc<dyn SecretStore>, engine: &Engine) -> CompiledCache {
        let mut hasher = DefaultHasher::new();
        engine.precompile_compatibility_hash().hash(&mut hasher);
        CompiledCache {
            dir: cache_dir.join("compiled"),
            secrets,
            key: OnceLock::new(),
            engine: format!("{:016x}", hasher.finish()),
            compiled: AtomicU64::new(0),
            loaded: AtomicU64::new(0),
        }
    }

    /// The plugin's component: loaded when this host compiled it before,
    /// else compiled now (and kept for next time).
    pub(crate) fn component(
        &self,
        engine: &Engine,
        plugin: &str,
        wasm: &[u8],
    ) -> wasmtime::Result<Component> {
        let digest: [u8; 32] = Sha256::digest(wasm).into();
        let file = self.file(plugin, &digest);
        if let Some(component) = self.load(engine, plugin, &digest, &file) {
            self.loaded.fetch_add(1, Ordering::Relaxed);
            return Ok(component);
        }
        let component = Component::new(engine, wasm)?;
        self.compiled.fetch_add(1, Ordering::Relaxed);
        self.store(plugin, &digest, &file, &component);
        Ok(component)
    }

    /// Deletes a plugin's files (it was uninstalled).
    pub(crate) fn forget(&self, plugin: &str) {
        self.remove_others(plugin, None);
    }

    fn file(&self, plugin: &str, digest: &[u8; 32]) -> PathBuf {
        let mut name = String::with_capacity(plugin.len() + 56);
        name.push_str(plugin);
        name.push('-');
        for byte in &digest[..12] {
            name.push_str(&format!("{byte:02x}"));
        }
        name.push('-');
        name.push_str(&self.engine);
        name.push_str(".cwasm");
        self.dir.join(name)
    }

    fn key(&self) -> Option<[u8; 32]> {
        *self
            .key
            .get_or_init(|| match read_or_make_key(self.secrets.as_ref()) {
                Ok(key) => Some(key),
                Err(error) => {
                    tracing::info!(%error, "compiled plugins are not kept: no key in the secret store");
                    None
                }
            })
    }

    /// The tag of a file's contents.
    fn tag(&self, key: &[u8; 32], plugin: &str, digest: &[u8; 32], code: &[u8]) -> Tag {
        let mut mac = <Tag as KeyInit>::new_from_slice(key).expect("HMAC takes keys of any length");
        mac.update(MAGIC);
        mac.update(&(plugin.len() as u64).to_le_bytes());
        mac.update(plugin.as_bytes());
        mac.update(digest);
        mac.update(self.engine.as_bytes());
        mac.update(code);
        mac
    }

    #[allow(
        unsafe_code,
        reason = "Component::deserialize runs the file's native code: only files this host tagged are loaded"
    )]
    fn load(&self, engine: &Engine, plugin: &str, digest: &[u8; 32], file: &Path) -> Option<Component> {
        let bytes = std::fs::read(file).ok()?;
        let key = self.key()?;
        let verified = bytes.len() > MAGIC.len() + 32 && bytes.starts_with(MAGIC) && {
            let (tag, code) = bytes[MAGIC.len()..].split_at(32);
            self.tag(&key, plugin, digest, code).verify_slice(tag).is_ok()
        };
        if !verified {
            tracing::warn!(file = %file.display(), "a compiled plugin did not verify; compiling it again");
            let _ = std::fs::remove_file(file);
            return None;
        }
        let code = &bytes[MAGIC.len() + 32..];
        // SAFETY: wasmtime requires that the bytes come from
        // `Component::serialize` of a compatible engine and were not changed
        // since. This host made them (`store`): the tag verified above is an
        // HMAC under a key only the secret store holds, over this plugin's id,
        // the hash of this very component, this engine's compatibility hash
        // and the code, so a file written or changed by anyone else, or made
        // from another component or engine, never gets here. wasmtime also
        // checks the engine's version and settings itself and fails (instead
        // of loading) on a mismatch.
        match unsafe { Component::deserialize(engine, code) } {
            Ok(component) => Some(component),
            Err(error) => {
                tracing::info!(%error, file = %file.display(), "a compiled plugin could not be loaded; compiling it again");
                let _ = std::fs::remove_file(file);
                None
            }
        }
    }

    /// Keeps a compiled component (best effort: a failure costs a compile at
    /// the next start) and deletes the plugin's other files.
    fn store(&self, plugin: &str, digest: &[u8; 32], file: &Path, component: &Component) {
        let Some(key) = self.key() else {
            return;
        };
        let code = match component.serialize() {
            Ok(code) => code,
            Err(error) => {
                tracing::info!(%error, "a compiled plugin could not be kept");
                return;
            }
        };
        let tag = self.tag(&key, plugin, digest, &code).finalize().into_bytes();
        let mut bytes = Vec::with_capacity(MAGIC.len() + tag.len() + code.len());
        bytes.extend_from_slice(MAGIC);
        bytes.extend_from_slice(&tag);
        bytes.extend_from_slice(&code);
        match write_atomic(file, &bytes) {
            Ok(()) => self.remove_others(plugin, Some(file)),
            Err(error) => tracing::info!(%error, "a compiled plugin could not be kept"),
        }
    }

    /// Deletes the plugin's files but `keep`.
    fn remove_others(&self, plugin: &str, keep: Option<&Path>) {
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let ours = path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| is_file_of(name, plugin));
            if ours && keep != Some(path.as_path()) {
                let _ = std::fs::remove_file(&path);
            }
        }
    }
}

/// Whether `name` is one of `plugin`'s files: `<plugin>-<24 hex>-<16 hex>.cwasm`
/// (another plugin's id may continue this one's, as `a.b-c` does `a.b`).
fn is_file_of(name: &str, plugin: &str) -> bool {
    let hex = |text: &str, len: usize| text.len() == len && text.bytes().all(|b| b.is_ascii_hexdigit());
    name.strip_prefix(plugin)
        .and_then(|rest| rest.strip_prefix('-'))
        .and_then(|rest| rest.strip_suffix(".cwasm"))
        .and_then(|rest| rest.split_once('-'))
        .is_some_and(|(component, engine)| hex(component, 24) && hex(engine, 16))
}

/// The key from the secret store, made (and stored) on first use.
fn read_or_make_key(secrets: &dyn SecretStore) -> Result<[u8; 32], String> {
    if let Some(text) = secrets.get(KEY_ENTRY).map_err(|e| e.to_string())? {
        let bytes = BASE64.decode(text.as_bytes()).map_err(|e| e.to_string())?;
        return bytes
            .try_into()
            .map_err(|_| "the compiled-code key has the wrong length".to_owned());
    }
    let mut key = [0u8; 32];
    getrandom::fill(&mut key).map_err(|e| e.to_string())?;
    secrets
        .set(KEY_ENTRY, &BASE64.encode(key))
        .map_err(|e| e.to_string())?;
    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plugins_files_are_told_from_those_of_a_plugin_whose_id_continues_its_own() {
        let file = format!("org.a.b-{}-{}.cwasm", "0".repeat(24), "f".repeat(16));
        assert!(is_file_of(&file, "org.a.b"));
        assert!(!is_file_of(&file, "org.a"));
        let longer = format!("org.a.b-c-{}-{}.cwasm", "0".repeat(24), "f".repeat(16));
        assert!(!is_file_of(&longer, "org.a.b"));
        assert!(is_file_of(&longer, "org.a.b-c"));
        assert!(!is_file_of("org.a.b-0-1.cwasm", "org.a.b"));
        assert!(!is_file_of(&format!("{file}.tmp"), "org.a.b"));
    }
}
