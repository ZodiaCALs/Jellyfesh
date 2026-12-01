//! Verdicts per song and facet, kept on the device
//! (`<data>/ai-sorting/verdicts.json`).
//!
//! A verdict is reused while its fingerprint matches: the song's text, the
//! plugin's id, version and settings, and the model. Songs from sources
//! whose content policy keeps nothing (`library_storage = "none"`) are kept
//! in memory only; `metadata_ttl` expires entries. Lyrics are never stored,
//! only within the fingerprint's hash. At most [`MAX_ENTRIES`] are kept, the
//! oldest dropped first.

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{Basis, Facet};

/// Verdicts kept at most.
pub const MAX_ENTRIES: usize = 100_000;

/// Where a verdict may be kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keep {
    /// In the file.
    Disk,
    /// In memory, for this run only.
    Memory,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Entry {
    fingerprint: String,
    group: String,
    basis: Basis,
    confidence: f32,
    /// When it was made, in seconds since the Unix epoch.
    at: u64,
    /// When it stops counting, in seconds since the Unix epoch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    expires: Option<u64>,
    #[serde(skip)]
    memory: bool,
}

/// The verdict cache.
#[derive(Debug, Default)]
pub struct VerdictCache {
    path: Option<PathBuf>,
    entries: HashMap<String, Entry>,
}

/// A fingerprint of `parts`: their blake3 hash, in hex.
pub fn fingerprint(parts: &[&str]) -> String {
    let mut hasher = blake3::Hasher::new();
    for part in parts {
        hasher.update(&(part.len() as u64).to_le_bytes());
        hasher.update(part.as_bytes());
    }
    hasher.finalize().to_hex().to_string()
}

fn key(identity: &str, facet: Facet) -> String {
    format!("{}\u{0}{identity}", facet.key())
}

impl VerdictCache {
    /// The cache in the file at `path`; an unreadable or missing file is an
    /// empty cache.
    pub fn open(path: &Path) -> VerdictCache {
        let entries = std::fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<HashMap<String, Entry>>(&bytes).ok())
            .unwrap_or_default();
        VerdictCache {
            path: Some(path.to_owned()),
            entries,
        }
    }

    /// A cache that keeps nothing on disk.
    pub fn in_memory() -> VerdictCache {
        VerdictCache::default()
    }

    /// The group, basis and confidence kept for this song and facet, if its
    /// fingerprint still matches and it has not expired.
    pub fn get(
        &self,
        identity: &str,
        facet: Facet,
        fingerprint: &str,
        now: u64,
    ) -> Option<(String, Basis, f32)> {
        let entry = self.entries.get(&key(identity, facet))?;
        (entry.fingerprint == fingerprint && entry.expires.is_none_or(|e| now < e))
            .then(|| (entry.group.clone(), entry.basis, entry.confidence))
    }

    /// Keeps a verdict (replacing an older one).
    #[allow(clippy::too_many_arguments, reason = "one verdict's parts")]
    pub fn put(
        &mut self,
        identity: &str,
        facet: Facet,
        fingerprint: &str,
        verdict: (&str, Basis, f32),
        keep: Keep,
        ttl_secs: Option<u64>,
        now: u64,
    ) {
        if self.entries.len() >= MAX_ENTRIES {
            let mut oldest: Vec<(u64, String)> =
                self.entries.iter().map(|(k, e)| (e.at, k.clone())).collect();
            oldest.sort();
            for (_, k) in oldest.into_iter().take(MAX_ENTRIES / 10) {
                self.entries.remove(&k);
            }
        }
        self.entries.insert(
            key(identity, facet),
            Entry {
                fingerprint: fingerprint.to_owned(),
                group: verdict.0.to_owned(),
                basis: verdict.1,
                confidence: verdict.2,
                at: now,
                expires: ttl_secs.map(|t| now.saturating_add(t)),
                memory: keep == Keep::Memory,
            },
        );
    }

    /// Writes the verdicts that may be kept on disk (through a temporary
    /// file next to it).
    pub fn save(&self) -> io::Result<()> {
        let Some(path) = &self.path else { return Ok(()) };
        let disk: HashMap<&String, &Entry> = self.entries.iter().filter(|(_, e)| !e.memory).collect();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.partial");
        std::fs::write(&tmp, serde_json::to_vec(&disk)?)?;
        std::fs::rename(&tmp, path)
    }

    /// Clear Sorting Results: forgets every verdict and deletes the file.
    pub fn clear(&mut self) -> io::Result<()> {
        self.entries.clear();
        match &self.path {
            Some(path) => match std::fs::remove_file(path) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            },
            None => Ok(()),
        }
    }

    /// How many verdicts are kept.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fingerprints_separate_their_parts() {
        assert_eq!(fingerprint(&["a", "b"]), fingerprint(&["a", "b"]));
        assert_ne!(fingerprint(&["ab", ""]), fingerprint(&["a", "b"]));
        assert_eq!(fingerprint(&[]).len(), 64);
    }

    #[test]
    fn keeps_reuses_and_forgets() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ai-sorting").join("verdicts.json");
        let mut cache = VerdictCache::open(&path);
        assert!(cache.is_empty());
        cache.put(
            "song:1",
            Facet::Mood,
            "f1",
            ("sad", Basis::Lyrics, 0.7),
            Keep::Disk,
            None,
            100,
        );
        cache.put(
            "song:2",
            Facet::Mood,
            "f2",
            ("calm", Basis::Lyrics, 0.6),
            Keep::Memory,
            None,
            100,
        );
        cache.put(
            "song:3",
            Facet::Language,
            "f3",
            ("ja", Basis::Lyrics, 0.9),
            Keep::Disk,
            Some(60),
            100,
        );
        assert_eq!(
            cache.get("song:1", Facet::Mood, "f1", 200),
            Some(("sad".into(), Basis::Lyrics, 0.7))
        );
        assert_eq!(
            cache.get("song:1", Facet::Mood, "changed", 200),
            None,
            "the song changed"
        );
        assert_eq!(
            cache.get("song:1", Facet::Language, "f1", 200),
            None,
            "another facet"
        );
        assert!(cache.get("song:3", Facet::Language, "f3", 159).is_some());
        assert_eq!(cache.get("song:3", Facet::Language, "f3", 160), None, "expired");
        cache.save().unwrap();

        let reopened = VerdictCache::open(&path);
        assert_eq!(reopened.len(), 2, "memory-only verdicts are not written");
        assert!(reopened.get("song:2", Facet::Mood, "f2", 200).is_none());
        assert!(reopened.get("song:1", Facet::Mood, "f1", 200).is_some());

        let mut reopened = reopened;
        reopened.clear().unwrap();
        assert!(reopened.is_empty() && !path.exists());
        reopened.clear().unwrap();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, b"not json").unwrap();
        assert!(VerdictCache::open(&path).is_empty());
    }
}
