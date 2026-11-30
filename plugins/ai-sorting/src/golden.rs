//! The language golden cases (`tests/golden/language.json`).

use serde::Deserialize;

use crate::{Basis, Settings, Song, language};

#[derive(Debug, Deserialize)]
struct File {
    cases: Vec<Case>,
}

#[derive(Debug, Deserialize)]
struct Case {
    name: String,
    title: String,
    #[serde(default)]
    album: Option<String>,
    #[serde(default)]
    lyrics: Option<String>,
    #[serde(default)]
    language: Option<String>,
    #[serde(default = "yes")]
    cantonese: bool,
    want: String,
    basis: String,
    #[serde(default)]
    whatlang: Option<String>,
}

fn yes() -> bool {
    true
}

#[test]
fn language_golden_cases() {
    let file: File = serde_json::from_str(include_str!("../tests/golden/language.json")).unwrap();
    let mut failures = Vec::new();
    for case in &file.cases {
        let song = Song {
            title: case.title.clone(),
            album: case.album.clone(),
            lyrics: case.lyrics.clone(),
            language: case.language.clone(),
            ..Song::default()
        };
        let settings = Settings {
            cantonese: case.cantonese,
            ..Settings::default()
        };
        let verdict = language::classify(&song, &settings);
        let basis = match verdict.basis {
            Basis::Stated => "stated",
            Basis::Lyrics => "lyrics",
            Basis::Title => "title",
            Basis::Model => "model",
        };
        if verdict.group != case.want || basis != case.basis {
            failures.push(format!(
                "{}: {} by {basis}, want {} by {}",
                case.name, verdict.group, case.want, case.basis
            ));
        }
        if let Some(baseline) = &case.whatlang {
            let text = case.lyrics.as_deref().unwrap_or(&case.title);
            let raw = whatlang::detect(text).map(|i| i.lang().code());
            if raw != Some(baseline.as_str()) {
                failures.push(format!(
                    "{}: whatlang now says {raw:?}, the file says {baseline}",
                    case.name
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
