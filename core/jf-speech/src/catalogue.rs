//! The Whisper models the app offers.
//!
//! The files are OpenAI's Whisper weights (MIT) converted to `ggml` by
//! whisper.cpp and published on Hugging Face. What each number is and where
//! it comes from: `core/jf-speech/README.md`, "Models".

use jf_models::{Device, Note, Offer};

/// A downloadable speech model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelInfo {
    /// Stable id: whisper.cpp's model name ("base").
    pub id: &'static str,
    /// The name shown to people ("Base").
    pub name: &'static str,
    /// The file name, in the store and at the URL ("ggml-base.bin").
    pub file: &'static str,
    /// Where the file is downloaded from.
    pub url: &'static str,
    /// The size of the file to about a thousandth; the exact size comes from
    /// the server.
    pub approx_bytes: u64,
    /// The SHA-1 whisper.cpp publishes, lowercase hex, for the models its own
    /// list has.
    pub sha1: Option<&'static str>,
    /// The SHA-256 of the published file, lowercase hex.
    pub sha256: Option<&'static str>,
    /// Recognises languages other than English.
    pub multilingual: bool,
    /// What it is good at.
    pub note: Note,
    /// The memory a recognition takes with it, at its most (measured).
    pub memory_bytes: u64,
    /// How long one core of an ordinary computer works on a song of four
    /// minutes with it, in seconds: to recommend one, not to be shown.
    pub work_seconds: u32,
}

/// The model used unless the person picks another.
pub const DEFAULT_MODEL: &str = "base";

const MB: u64 = 1_000_000;

static CATALOGUE: [ModelInfo; 10] = [
    ModelInfo {
        id: "tiny",
        name: "Tiny",
        file: "ggml-tiny.bin",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-tiny.bin",
        approx_bytes: 77_691_713,
        sha1: Some("bd577a113a864445d4c299885e0cb97d4ba92b5f"),
        sha256: Some("be07e048e1e599ad46341c8d2a135645097a538221678b7acdd1b1919c6e1b21"),
        multilingual: true,
        note: Note::Quickest,
        memory_bytes: 280 * MB,
        work_seconds: 20,
    },
    ModelInfo {
        id: "base",
        name: "Base",
        file: "ggml-base.bin",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.bin",
        approx_bytes: 147_951_465,
        sha1: Some("465707469ff3a37a2b9b8d8f89f2f99de7299dac"),
        sha256: Some("60ed5bc3dd14eea856493d334349b405782ddcaf0028d4b5df4088345fba2efe"),
        multilingual: true,
        note: Note::Quick,
        memory_bytes: 410 * MB,
        work_seconds: 45,
    },
    ModelInfo {
        id: "base.en",
        name: "Base English",
        file: "ggml-base.en.bin",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.en.bin",
        approx_bytes: 147_960_000,
        sha1: Some("137c40403d78fd54d454da0f9bd998f78703390c"),
        sha256: Some("a03779c86df3323075f5e796cb2ce5029f00ec8869eee3fdfb897afe36c6d002"),
        multilingual: false,
        note: Note::QuickEnglish,
        memory_bytes: 410 * MB,
        work_seconds: 45,
    },
    ModelInfo {
        id: "small-q5_1",
        name: "Small Compact",
        file: "ggml-small-q5_1.bin",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small-q5_1.bin",
        approx_bytes: 190_085_487,
        // whisper.cpp's list on GitHub leaves its 5-bit Small and Medium out.
        sha1: None,
        sha256: Some("ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb"),
        multilingual: true,
        note: Note::Light,
        memory_bytes: 650 * MB,
        work_seconds: 170,
    },
    ModelInfo {
        id: "small",
        name: "Small",
        file: "ggml-small.bin",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.bin",
        approx_bytes: 487_601_967,
        sha1: Some("55356645c2b361a969dfd0ef2c5a50d530afd8d5"),
        sha256: Some("1be3a9b2063867b937e64e2ec7483364a79917e157fa98c5d94b5c1fffea987b"),
        multilingual: true,
        note: Note::Balanced,
        memory_bytes: 950 * MB,
        work_seconds: 170,
    },
    ModelInfo {
        id: "medium-q5_0",
        name: "Medium Compact",
        file: "ggml-medium-q5_0.bin",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-medium-q5_0.bin",
        approx_bytes: 539_212_467,
        sha1: None,
        sha256: Some("19fea4b380c3a618ec4723c3eef2eb785ffba0d0538cf43f8f235e7b3b34220f"),
        multilingual: true,
        note: Note::Exact,
        memory_bytes: 1400 * MB,
        work_seconds: 550,
    },
    ModelInfo {
        id: "large-v3-turbo-q5_0",
        name: "Large Turbo Compact",
        file: "ggml-large-v3-turbo-q5_0.bin",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo-q5_0.bin",
        approx_bytes: 574_041_195,
        sha1: Some("e050f7970618a659205450ad97eb95a18d69c9ee"),
        sha256: Some("394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2"),
        multilingual: true,
        note: Note::ExactQuick,
        memory_bytes: 1100 * MB,
        work_seconds: 840,
    },
    ModelInfo {
        id: "large-v3-turbo",
        name: "Large Turbo",
        file: "ggml-large-v3-turbo.bin",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo.bin",
        approx_bytes: 1_624_555_275,
        sha1: Some("4af2b29d7ec73d781377bfd1758ca957a807e941"),
        sha256: Some("1fc70f774d38eb169993ac391eea357ef47c88757ef72ee5943879b7e8e2bc69"),
        multilingual: true,
        note: Note::ExactFull,
        memory_bytes: 2200 * MB,
        work_seconds: 870,
    },
    ModelInfo {
        id: "large-v3-q5_0",
        name: "Large Compact",
        file: "ggml-large-v3-q5_0.bin",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-q5_0.bin",
        approx_bytes: 1_081_140_203,
        sha1: Some("e6e2ed78495d403bef4b7cff42ef4aaadcfea8de"),
        sha256: Some("d75795ecff3f83b5faa89d1900604ad8c780abd5739fae406de19f23ecd98ad1"),
        multilingual: true,
        note: Note::MostExactLight,
        memory_bytes: 2400 * MB,
        work_seconds: 1130,
    },
    ModelInfo {
        id: "large-v3",
        name: "Large",
        file: "ggml-large-v3.bin",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3.bin",
        approx_bytes: 3_095_033_483,
        sha1: Some("ad82bf6a9043ceed055076d0fd39f5f186ff8062"),
        sha256: Some("64d182b440b98d5203c4f9bd541544d84c605196c4f7b845dfa11fb23594d1e2"),
        multilingual: true,
        note: Note::MostExact,
        memory_bytes: 4400 * MB,
        work_seconds: 1130,
    },
];

/// Every model the app offers, the quickest first and the most exact last.
pub fn catalogue() -> &'static [ModelInfo] {
    &CATALOGUE
}

/// The model with this id.
pub fn model(id: &str) -> Option<&'static ModelInfo> {
    CATALOGUE.iter().find(|m| m.id == id)
}

/// Of `models` (in the catalogue's order), the one to recommend on `device`:
/// the most exact one for every language that leaves enough memory to
/// everything else and is done with a song in about the time the song takes;
/// the first where none is.
pub fn recommended(models: &[ModelInfo], device: &Device) -> Option<&'static str> {
    let suits = |m: &&ModelInfo| {
        m.multilingual && device.spares(m.memory_bytes) && device.takes(m.work_seconds).as_secs() <= 240
    };
    models.iter().rev().find(suits).or(models.first()).map(|m| m.id)
}

impl Offer for ModelInfo {
    fn name(&self) -> &'static str {
        self.name
    }
    fn note(&self) -> Note {
        self.note
    }
    fn memory_bytes(&self) -> u64 {
        self.memory_bytes
    }
    /// Whisper knows 99 languages, and Cantonese apart from large-v3 on.
    fn languages(&self) -> u32 {
        match self.multilingual {
            true if self.id.starts_with("large-v3") => 100,
            true => 99,
            false => 1,
        }
    }
    fn language(&self) -> Option<&'static str> {
        (!self.multilingual).then_some("en")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_hex(s: &str, len: usize) -> bool {
        s.len() == len && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    }

    #[test]
    fn the_models_from_the_quickest_to_the_most_exact() {
        let ids: Vec<_> = catalogue().iter().map(|m| m.id).collect();
        assert_eq!(
            ids,
            [
                "tiny",
                "base",
                "base.en",
                "small-q5_1",
                "small",
                "medium-q5_0",
                "large-v3-turbo-q5_0",
                "large-v3-turbo",
                "large-v3-q5_0",
                "large-v3"
            ]
        );
        assert!(
            catalogue()
                .windows(2)
                .all(|w| w[0].work_seconds <= w[1].work_seconds)
        );
        // Every name once, and a 5-bit copy is the Compact one of its model.
        for (i, m) in catalogue().iter().enumerate() {
            assert!(
                catalogue()[..i].iter().all(|other| other.name != m.name),
                "{}",
                m.id
            );
            assert_eq!(m.id.contains("-q5"), m.name.ends_with(" Compact"), "{}", m.id);
            // In memory it is its file and what recognition works with.
            assert!(m.memory_bytes > m.approx_bytes, "{}", m.id);
        }
    }

    #[test]
    fn files_urls_and_sums_follow_whisper_cpp() {
        for m in catalogue() {
            assert_eq!(m.file, format!("ggml-{}.bin", m.id));
            assert_eq!(
                m.url,
                format!(
                    "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/{}",
                    m.file
                )
            );
            assert!(m.sha1.is_none_or(|s| is_hex(s, 40)), "{}", m.id);
            // Each has the SHA-256 two public lists agree on.
            assert!(m.sha256.is_some_and(|s| is_hex(s, 64)), "{}", m.id);
            assert_eq!(m.multilingual, !m.id.contains(".en"), "{}", m.id);
        }
        // whisper.cpp's models/README.md.
        for (id, sha1) in [
            ("tiny", "bd577a113a864445d4c299885e0cb97d4ba92b5f"),
            ("base.en", "137c40403d78fd54d454da0f9bd998f78703390c"),
            ("large-v3-turbo", "4af2b29d7ec73d781377bfd1758ca957a807e941"),
            ("large-v3-q5_0", "e6e2ed78495d403bef4b7cff42ef4aaadcfea8de"),
            ("large-v3", "ad82bf6a9043ceed055076d0fd39f5f186ff8062"),
        ] {
            assert_eq!(model(id).and_then(|m| m.sha1), Some(sha1), "{id}");
        }
    }

    #[test]
    fn lookup() {
        assert_eq!(model(DEFAULT_MODEL).map(|m| m.name), Some("Base"));
        // The four of v0.1.2 keep their ids, so a choice made then still stands.
        for id in ["tiny", "base", "small", "large-v3-turbo-q5_0"] {
            assert!(model(id).is_some(), "{id}");
        }
        assert!(model("medium").is_none());
        assert!(model("").is_none());
        assert!(model("Base").is_none());
    }

    #[test]
    fn languages() {
        let of = |id| model(id).map(|m| (m.languages(), m.language())).unwrap();
        assert_eq!(of("base"), (99, None));
        assert_eq!(of("large-v3-turbo-q5_0"), (100, None));
        assert_eq!(of("base.en"), (1, Some("en")));
    }

    #[test]
    fn a_recommendation_follows_the_memory_and_the_processor() {
        let recommended = |memory_gb: u64, cores, phone| {
            let device = Device {
                memory_bytes: Some(memory_gb << 30),
                cores,
                phone,
            };
            let id = recommended(catalogue(), &device).unwrap();
            assert!(
                device.runs(model(id).unwrap().memory_bytes) || id == "tiny",
                "{id}"
            );
            id
        };
        // An ordinary laptop, a small one, an old one.
        assert_eq!(recommended(16, 8, false), "large-v3-turbo");
        assert_eq!(recommended(4, 8, false), "large-v3-turbo-q5_0");
        assert_eq!(recommended(8, 2, false), "small");
        assert_eq!(recommended(1, 1, false), "tiny");
        // A phone of today, and one with little memory.
        assert_eq!(recommended(8, 8, true), "small");
        assert_eq!(recommended(3, 8, true), "base");
        // A store may offer fewer.
        assert_eq!(super::recommended(&[], &Device::this()), None);
        let one = &catalogue()[9..];
        assert_eq!(
            super::recommended(
                one,
                &Device {
                    memory_bytes: Some(1 << 30),
                    cores: 1,
                    phone: false
                }
            ),
            Some("large-v3")
        );
    }
}
