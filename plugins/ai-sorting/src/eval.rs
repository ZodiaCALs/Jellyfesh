//! The mood evaluation (`tests/eval/moods.json`): passages written for it,
//! labelled with the mood their writer meant. With the real text model
//! (`JF_TEXT_MODEL`, the converted file), `mood_evaluation` prints each
//! mood's accuracy as configured ([`crate::tuning`]) and with the top score
//! alone, per language too; CI's text-model workflow runs it.
//!
//! ```sh
//! JF_TEXT_MODEL=dist/granite-embedding-107m-multilingual-jf1.safetensors \
//!   cargo test --release -p jf-ai-sorting --lib -- --ignored --nocapture mood_evaluation
//! ```

use std::collections::BTreeMap;
use std::sync::atomic::AtomicBool;

use serde::Deserialize;

use crate::mood::{Mood, Prototypes, song_vectors};
use crate::{Embed, EmbedError, Settings, Song, dot};

#[derive(Debug, Deserialize)]
struct File {
    passages: Vec<Passage>,
}

#[derive(Debug, Deserialize)]
struct Passage {
    mood: String,
    lang: String,
    text: String,
}

fn passages() -> Vec<Passage> {
    let file: File = serde_json::from_str(include_str!("../tests/eval/moods.json")).unwrap();
    file.passages
}

#[test]
fn the_passages_cover_every_mood_and_language() {
    let mut counts: BTreeMap<(String, String), usize> = BTreeMap::new();
    for p in passages() {
        assert!(Mood::ALL.iter().any(|m| m.key() == p.mood), "{}", p.mood);
        assert!(!p.text.trim().is_empty());
        *counts.entry((p.mood, p.lang)).or_default() += 1;
    }
    assert_eq!(counts.len(), 4 * 3);
    assert!(counts.values().all(|&n| n == 10), "{counts:?}");
}

/// The converted model, through `jf-text`.
struct Real(jf_text::TextModel);

impl Embed for Real {
    fn model(&self) -> &str {
        "granite-107m-multilingual"
    }

    fn embed(&mut self, texts: &[String]) -> Result<Vec<Vec<f32>>, EmbedError> {
        let refs: Vec<&str> = texts.iter().map(String::as_str).collect();
        self.0
            .embed(&refs, None, &AtomicBool::new(false))
            .map_err(|e| EmbedError::Failed(e.to_string()))
    }
}

#[derive(Default)]
struct Tally {
    total: usize,
    right: usize,
    unclear: usize,
    top_right: usize,
}

#[test]
#[ignore = "needs the real text model: JF_TEXT_MODEL"]
fn mood_evaluation() {
    let Some(path) = std::env::var_os("JF_TEXT_MODEL") else {
        println!("JF_TEXT_MODEL is not set: nothing to evaluate");
        return;
    };
    let mut model = Real(jf_text::TextModel::open(std::path::Path::new(&path)).expect("the model opens"));
    let settings = Settings::default();
    let passages = passages();
    let songs: Vec<Song> = passages
        .iter()
        .enumerate()
        .map(|(i, p)| Song {
            key: i as u32,
            lyrics: Some(p.text.clone()),
            ..Song::default()
        })
        .collect();
    let mut prototypes = Prototypes::new();
    let verdicts = crate::mood::classify(&songs, &settings, &mut model, &mut prototypes).expect("classified");
    let moods = prototypes.moods(&mut model).expect("prototypes");
    let refs: Vec<&Song> = songs.iter().collect();
    let vectors = song_vectors(&refs, &settings, &mut model).expect("vectors");

    let mut by_mood: BTreeMap<String, Tally> = BTreeMap::new();
    let mut by_lang: BTreeMap<String, Tally> = BTreeMap::new();
    for ((p, v), vector) in passages.iter().zip(&verdicts).zip(&vectors) {
        let top = vector.as_ref().and_then(|(vector, _)| {
            moods
                .iter()
                .max_by(|a, b| dot(vector, &a.1).total_cmp(&dot(vector, &b.1)))
                .map(|(key, _)| key.clone())
        });
        for tally in [
            by_mood.entry(p.mood.clone()).or_default(),
            by_lang.entry(p.lang.clone()).or_default(),
        ] {
            tally.total += 1;
            tally.right += usize::from(v.group == p.mood);
            tally.unclear += usize::from(v.group == "unclear");
            tally.top_right += usize::from(top.as_deref() == Some(p.mood.as_str()));
        }
    }
    let row = |name: &str, t: &Tally| {
        let pct = |n: usize| 100.0 * n as f32 / t.total.max(1) as f32;
        println!(
            "{name:>9}  {:>3} passages  as configured {:>5.1} %  unclear {:>5.1} %  top score alone {:>5.1} %",
            t.total,
            pct(t.right),
            pct(t.unclear),
            pct(t.top_right)
        );
    };
    println!("Mood evaluation on the invented passages (thresholds in src/tuning.rs):");
    for (mood, tally) in &by_mood {
        row(mood, tally);
    }
    for (lang, tally) in &by_lang {
        row(lang, tally);
    }
    let all = by_mood.values().fold(Tally::default(), |a, t| Tally {
        total: a.total + t.total,
        right: a.right + t.right,
        unclear: a.unclear + t.unclear,
        top_right: a.top_right + t.top_right,
    });
    row("all", &all);
}
