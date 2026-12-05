//! Verdicts per song and facet, kept on the device
//! (`<data>/ai-sorting/verdicts.json`; Jellyfesh Web keeps the same JSON in
//! the browser, through [`VerdictCache::from_json`] and
//! [`VerdictCache::to_json`]).
//!
//! A verdict is reused while its fingerprint matches ([`verdict_fingerprint`]):
//! the song's text, the plugin's id, version and settings, and, for Mood and
//! Style, the text model (none in Jellyfesh Web). Songs from sources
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

/// A song's text, as a verdict's fingerprint covers it.
#[derive(Debug, Clone, Copy, Default)]
pub struct SongText<'a> {
    pub title: &'a str,
    pub artist: &'a str,
    pub album: &'a str,
    pub genres: &'a [String],
    /// The file's language tag (Language only).
    pub language: &'a str,
    /// The lyrics the plugin is given.
    pub lyrics: &'a str,
}

/// The fingerprint a song's verdict for `facet` is remembered under, written alike by the core and
/// Jellyfesh Web: the facet; the plugin's id and [`plugin_key`]; for Mood and Style (whose missing
/// styles the plugin guesses), the text model the device has, by its id and checksum (`model`,
/// none in Jellyfesh Web), so that a verdict made without a model, or with another one, is made
/// again; and the song's text.
pub fn verdict_fingerprint(
    facet: Facet,
    plugin: &str,
    plugin_key: &str,
    model: Option<&str>,
    song: &SongText<'_>,
) -> String {
    let model = match facet {
        Facet::Mood | Facet::Style => model.unwrap_or(""),
        Facet::Language | Facet::Singer => "",
    };
    fingerprint(&[
        facet.key(),
        plugin,
        plugin_key,
        model,
        song.title,
        song.artist,
        song.album,
        &song.genres.join("\u{1}"),
        song.language,
        song.lyrics,
    ])
}

/// What identifies the plugin in a verdict's [`fingerprint`]: its version, its plugin API version
/// and its settings (defaults filled in), since a setting such as Cantonese changes its answers.
/// The settings are written in one form, whatever order their keys come in and however a number
/// is written (`1` or `1.0`), so the key stays put while they do: the core reads them from the
/// plugin host, and Jellyfesh Web from the page.
pub fn plugin_key(version: &str, api_version: &str, settings: &serde_json::Value) -> String {
    let mut key = format!("{version}\n{api_version}\n");
    canonical(settings, &mut key);
    key
}

/// `value` as JSON, its objects' keys sorted and its numbers as `f64` writes them.
fn canonical(value: &serde_json::Value, out: &mut String) {
    use serde_json::Value;
    match value {
        Value::Object(map) => {
            let mut entries: Vec<(&String, &Value)> = map.iter().collect();
            entries.sort_unstable_by(|a, b| a.0.cmp(b.0));
            out.push('{');
            for (i, (name, value)) in entries.into_iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&Value::String(name.clone()).to_string());
                out.push(':');
                canonical(value, out);
            }
            out.push('}');
        }
        Value::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                canonical(item, out);
            }
            out.push(']');
        }
        Value::Number(number) => match number.as_f64() {
            Some(n) => out.push_str(&n.to_string()),
            None => out.push_str(&number.to_string()),
        },
        other => out.push_str(&other.to_string()),
    }
}

fn key(identity: &str, facet: Facet) -> String {
    format!("{}\u{0}{identity}", facet.key())
}

impl VerdictCache {
    /// The cache in the file at `path`; an unreadable or missing file is an
    /// empty cache.
    pub fn open(path: &Path) -> VerdictCache {
        let mut cache = std::fs::read(path)
            .map(|bytes| VerdictCache::from_json(&bytes))
            .unwrap_or_default();
        cache.path = Some(path.to_owned());
        cache
    }

    /// The cache in `bytes`, as [`VerdictCache::to_json`] wrote them, kept in
    /// no file: for an app that stores it itself (Jellyfesh Web, in the
    /// browser). Unreadable bytes are an empty cache.
    pub fn from_json(bytes: &[u8]) -> VerdictCache {
        VerdictCache {
            path: None,
            entries: serde_json::from_slice(bytes).unwrap_or_default(),
        }
    }

    /// The verdicts that may be kept on the device (not the memory-only
    /// ones), as the file holds them.
    pub fn to_json(&self) -> Vec<u8> {
        let disk: HashMap<&String, &Entry> = self.entries.iter().filter(|(_, e)| !e.memory).collect();
        serde_json::to_vec(&disk).unwrap_or_else(|_| b"{}".to_vec())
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
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.partial");
        std::fs::write(&tmp, self.to_json())?;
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
    fn the_text_model_counts_where_the_plugin_may_use_it() {
        let genres = vec!["Ballad".to_owned()];
        let song = SongText {
            title: "Rain",
            artist: "Lin Yue",
            genres: &genres,
            lyrics: "tears fall and I cry",
            ..SongText::default()
        };
        let print = |facet, model| {
            verdict_fingerprint(facet, "org.jellyfesh.ai-sorting", "0.0.10\n1.4\n{}", model, &song)
        };
        let granite = Some("granite-107m-multilingual\n0f3a");
        let other = Some("granite-107m-multilingual\n9c1d");
        for facet in [Facet::Mood, Facet::Style] {
            assert_eq!(
                print(facet, granite),
                print(facet, granite),
                "{facet:?}: the same model"
            );
            assert_ne!(
                print(facet, granite),
                print(facet, other),
                "{facet:?}: another model"
            );
            assert_ne!(
                print(facet, granite),
                print(facet, None),
                "{facet:?}: made without one"
            );
        }
        // Language never uses it.
        assert_eq!(print(Facet::Language, granite), print(Facet::Language, None));
        // The song's text counts too.
        let changed = SongText {
            lyrics: "other words",
            ..song
        };
        assert_ne!(
            verdict_fingerprint(Facet::Mood, "p", "k", granite, &changed),
            verdict_fingerprint(Facet::Mood, "p", "k", granite, &song)
        );
    }

    #[test]
    fn the_plugin_key_changes_with_the_settings_only() {
        let settings = serde_json::json!({
            "cantonese": true,
            "guess_styles": true,
            "moods": ["calm", "upbeat", "sad", "romantic"],
            "use_lyrics": true,
        });
        let key = plugin_key("0.0.10", "1.4", &settings);
        assert_eq!(plugin_key("0.0.10", "1.4", &settings), key, "nothing changed");
        // The same settings as the page sends them: another key order, the same key.
        let page: serde_json::Value = serde_json::from_str(
            r#"{"use_lyrics":true,"moods":["calm","upbeat","sad","romantic"],"guess_styles":true,"cantonese":true}"#,
        )
        .unwrap();
        assert_eq!(plugin_key("0.0.10", "1.4", &page), key);
        // A number is one number however it is written (JavaScript writes 1.0 as 1).
        assert_eq!(
            plugin_key("1", "1.4", &serde_json::json!({ "scale": 1.0, "n": [2.5] })),
            plugin_key("1", "1.4", &serde_json::json!({ "n": [2.5], "scale": 1 }))
        );

        // Cantonese off, the moods in another order, another version or plugin API: another key.
        let mut changed = settings.clone();
        changed["cantonese"] = false.into();
        assert_ne!(plugin_key("0.0.10", "1.4", &changed), key);
        let mut reordered = settings.clone();
        reordered["moods"] = serde_json::json!(["sad", "calm", "upbeat", "romantic"]);
        assert_ne!(plugin_key("0.0.10", "1.4", &reordered), key);
        assert_ne!(plugin_key("0.0.11", "1.4", &settings), key);
        assert_ne!(plugin_key("0.0.10", "1.5", &settings), key);
        assert_ne!(plugin_key("0.0.10", "1.4", &serde_json::json!({})), key);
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

    #[test]
    fn json_round_trips_without_a_file() {
        let mut cache = VerdictCache::from_json(b"");
        assert!(cache.is_empty(), "nothing kept yet");
        cache.put(
            "song:1",
            Facet::Language,
            "f1",
            ("ja", Basis::Title, 0.6),
            Keep::Disk,
            Some(60),
            100,
        );
        cache.put(
            "song:2",
            Facet::Language,
            "f2",
            ("en", Basis::Lyrics, 0.9),
            Keep::Memory,
            None,
            100,
        );
        let kept = VerdictCache::from_json(&cache.to_json());
        assert_eq!(kept.len(), 1, "memory-only verdicts are not kept");
        assert_eq!(
            kept.get("song:1", Facet::Language, "f1", 150),
            Some(("ja".into(), Basis::Title, 0.6))
        );
        assert_eq!(
            kept.get("song:1", Facet::Language, "f1", 160),
            None,
            "it still expires"
        );

        // The same bytes as the file.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("verdicts.json");
        let mut file = VerdictCache::open(&path);
        file.put(
            "song:1",
            Facet::Language,
            "f1",
            ("ja", Basis::Title, 0.6),
            Keep::Disk,
            Some(60),
            100,
        );
        file.save().unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), kept.to_json());
        assert!(VerdictCache::from_json(b"not json").is_empty());
        // No file: saving and clearing do nothing on disk.
        let mut kept = kept;
        kept.save().unwrap();
        kept.clear().unwrap();
        assert!(kept.is_empty());
    }
}
