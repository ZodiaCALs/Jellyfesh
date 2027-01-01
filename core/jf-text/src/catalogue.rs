//! The text models the app offers (ADR-0030 §5).
//!
//! The file is our conversion of IBM's Granite Embedding 107M multilingual,
//! made by CI (`.github/workflows/text-model.yml`) and attached to the
//! release named here; the app downloads `{release download folder}/{file}`
//! through the shared model store (`jf-models`). Its SHA-256 and size come
//! from `tools/jf-text-model/models/granite-107m-multilingual.toml` once CI
//! has made the file; until then the store refuses to download it.

use jf_models::{Device, Note, Offer};

/// A downloadable text model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextModelInfo {
    /// Stable id.
    pub id: &'static str,
    /// The name shown to people.
    pub name: &'static str,
    /// The file name, in the store and in the release.
    pub file: &'static str,
    /// The release (a fixed tag, not a version) the file is attached to.
    pub release: &'static str,
    /// The size the pin file states, in bytes (an estimate until it does).
    pub approx_bytes: u64,
    /// The SHA-256 of the file, lowercase hex, from the pin file.
    pub sha256: Option<&'static str>,
    /// The length of its vectors.
    pub dimensions: u32,
    /// The most tokens of one text it reads.
    pub max_tokens: u32,
    /// What it is good at.
    pub note: Note,
    /// The memory it takes while it reads, at its most: measured with the file itself on 610 texts
    /// (60 MB, 36 of them the model), and rounded up.
    pub memory_bytes: u64,
    /// How many languages its makers trained it for.
    pub languages: u32,
}

/// The model used unless the person picks another.
pub const DEFAULT_MODEL: &str = "granite-107m-multilingual";

static CATALOGUE: [TextModelInfo; 1] = [TextModelInfo {
    id: "granite-107m-multilingual",
    name: "Granite Multilingual",
    file: "granite-embedding-107m-multilingual-jf1.safetensors",
    release: "text-models-1",
    approx_bytes: 70_208_641,
    // [result] in the pin file, from CI's first conversion (run 47222621803).
    sha256: Some("2e309a4b8de80c5ab2a5ae710447665293066fe5f10362bac9feb365c32b051c"),
    dimensions: 384,
    max_tokens: 256,
    note: Note::Texts,
    memory_bytes: 70_000_000,
    languages: 12,
}];

/// Every text model the app offers, the quickest first and the most exact last.
pub fn catalogue() -> &'static [TextModelInfo] {
    &CATALOGUE
}

/// The model with this id.
pub fn model(id: &str) -> Option<&'static TextModelInfo> {
    CATALOGUE.iter().find(|m| m.id == id)
}

/// Of `models` (in the catalogue's order), the one to recommend on `device`: the most exact that
/// leaves enough memory to everything else; the first where none does.
pub fn recommended(models: &[TextModelInfo], device: &Device) -> Option<&'static str> {
    models
        .iter()
        .rev()
        .find(|m| device.spares(m.memory_bytes))
        .or(models.first())
        .map(|m| m.id)
}

impl Offer for TextModelInfo {
    fn name(&self) -> &'static str {
        self.name
    }
    fn note(&self) -> Note {
        self.note
    }
    fn memory_bytes(&self) -> u64 {
        self.memory_bytes
    }
    fn languages(&self) -> u32 {
        self.languages
    }
}

impl jf_models::Model for TextModelInfo {
    fn id(&self) -> &'static str {
        self.id
    }
    fn file(&self) -> &'static str {
        self.file
    }
    /// Empty: the core downloads from the release's folder (a store with a
    /// base URL), which it knows from the repository it checks updates in.
    fn url(&self) -> &'static str {
        ""
    }
    fn approx_bytes(&self) -> u64 {
        self.approx_bytes
    }
    fn sha1(&self) -> Option<&'static str> {
        None
    }
    fn sha256(&self) -> Option<&'static str> {
        self.sha256
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The value of `key` in `[section]` of the pin file (a tiny reader for
    /// its plain `key = value` lines).
    fn pin_value(section: &str, key: &str) -> Option<String> {
        let pin = include_str!("../../../tools/jf-text-model/models/granite-107m-multilingual.toml");
        let mut current = String::new();
        for line in pin.lines().map(str::trim) {
            if line.starts_with('[') {
                current = line.trim_matches(['[', ']']).to_owned();
            } else if current == section
                && let Some((k, v)) = line.split_once('=')
                && k.trim() == key
            {
                return Some(v.trim().trim_matches('"').to_owned());
            }
        }
        None
    }

    #[test]
    fn the_catalogue_follows_the_pin_file() {
        let m = model(DEFAULT_MODEL).unwrap();
        assert_eq!(pin_value("", "id").as_deref(), Some(m.id));
        assert_eq!(pin_value("", "output").as_deref(), Some(m.file));
        assert_eq!(pin_value("", "release").as_deref(), Some(m.release));
        assert_eq!(pin_value("", "max_tokens"), Some(m.max_tokens.to_string()));
        match pin_value("result", "sha256") {
            Some(sum) => {
                assert_eq!(
                    m.sha256,
                    Some(sum.as_str()),
                    "copy the pin's sha256 into the catalogue"
                );
                assert_eq!(pin_value("result", "bytes"), Some(m.approx_bytes.to_string()));
            }
            None => assert_eq!(m.sha256, None, "the pin has no checksum yet"),
        }
        assert!(
            m.sha256
                .is_none_or(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        );
    }

    #[test]
    fn lookup() {
        assert!(model("granite-107m-multilingual").is_some());
        assert!(model("Granite").is_none());
        assert_eq!(catalogue().len(), 1);
        assert_eq!(recommended(catalogue(), &Device::this()), Some(DEFAULT_MODEL));
        assert_eq!(recommended(&[], &Device::this()), None);
    }
}
