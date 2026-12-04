//! The mood evaluation (`tests/eval/moods.json`): passages written for it,
//! labelled with the mood their writer meant. With the real text model
//! (`JF_TEXT_MODEL`, the converted file), `mood_evaluation` prints each
//! mood's accuracy as configured ([`crate::tuning`]) and with the top score
//! alone, per language too, and how many of the passages that say nothing
//! about a mood (`tests/eval/neutral.json`) are left unclear; CI's
//! text-model workflow runs it.
//!
//! ```sh
//! JF_TEXT_MODEL=dist/granite-embedding-107m-multilingual-jf1.safetensors \
//!   cargo test --release -p jf-ai-sorting --lib -- --ignored --nocapture mood_evaluation
//! ```
//!
//! With `JF_MOOD_MATRIX=1` it also prints the mood matrix ([`matrix`]): how
//! similar every passage is to every candidate prototype sentence
//! (`tests/eval/mood-candidates.json`, and today's anchors), to choose the
//! prototypes and thresholds offline.

use std::collections::BTreeMap;
use std::sync::atomic::AtomicBool;

use serde::Deserialize;
use serde_json::json;

use crate::mood::{Mood, Prototypes, SongVector, song_vectors};
use crate::tuning::{LYRICS_LEAD, MARGIN, TEMPERATURE};
use crate::{Embed, EmbedError, Settings, Song, dot, embed_all};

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
    assert_eq!(counts.len(), 4 * 4);
    assert!(counts.values().all(|&n| n == 10), "{counts:?}");
}

/// Passages that say nothing about a mood (`tests/eval/neutral.json`), each
/// to be left `unclear`: what the thresholds are for.
fn neutral() -> Vec<Passage> {
    let file: File = serde_json::from_str(include_str!("../tests/eval/neutral.json")).unwrap();
    file.passages
}

#[test]
fn the_neutral_passages_cover_four_languages() {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for p in neutral() {
        assert_eq!(p.mood, "unclear");
        assert!(!p.text.trim().is_empty());
        *counts.entry(p.lang).or_default() += 1;
    }
    let counts: Vec<(String, usize)> = counts.into_iter().collect();
    assert_eq!(
        counts,
        [
            ("en".into(), 10),
            ("ja".into(), 10),
            ("zh".into(), 10),
            ("zh-Hant".into(), 10)
        ]
    );
}

/// `tests/eval/mood-candidates.json`: ideas for a mood's prototype, each
/// written in English, Simplified and Traditional Chinese, Japanese and
/// Korean.
#[derive(Debug, Deserialize)]
struct CandidateFile {
    candidates: Vec<Idea>,
}

#[derive(Debug, Deserialize)]
struct Idea {
    mood: String,
    en: String,
    zh: String,
    #[serde(rename = "zh-Hant")]
    zh_hant: String,
    ja: String,
    ko: String,
}

/// One candidate prototype sentence.
#[derive(Debug, Clone)]
struct Candidate {
    mood: String,
    /// The idea it writes: `calm-01`, or `current-calm-01` for one of today's
    /// anchors that is not among the ideas.
    idea: String,
    lang: &'static str,
    text: String,
    /// One of today's anchors ([`crate::mood::ANCHORS`]).
    current: bool,
}

/// Every idea in its five languages, then today's anchors.
fn candidates() -> Vec<Candidate> {
    let file: CandidateFile =
        serde_json::from_str(include_str!("../tests/eval/mood-candidates.json")).unwrap();
    let today = |mood: &str, text: &str| {
        crate::mood::ANCHORS
            .iter()
            .any(|(m, anchors)| m.key() == mood && anchors.contains(&text))
    };
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut out: Vec<Candidate> = Vec::new();
    for idea in file.candidates {
        let n = counts.entry(idea.mood.clone()).or_default();
        *n += 1;
        let id = format!("{}-{n:02}", idea.mood);
        let languages = [
            ("en", idea.en),
            ("zh", idea.zh),
            ("zh-Hant", idea.zh_hant),
            ("ja", idea.ja),
            ("ko", idea.ko),
        ];
        for (lang, text) in languages {
            out.push(Candidate {
                current: today(&idea.mood, &text),
                mood: idea.mood.clone(),
                idea: id.clone(),
                lang,
                text,
            });
        }
    }
    // Today's anchors that are not among the ideas.
    for (mood, anchors) in crate::mood::ANCHORS {
        for (n, text) in anchors.iter().enumerate() {
            if out.iter().any(|c| c.mood == mood.key() && c.text == *text) {
                continue;
            }
            out.push(Candidate {
                mood: mood.key().to_owned(),
                idea: format!("current-{}-{:02}", mood.key(), n + 1),
                lang: script(text),
                text: (*text).to_owned(),
                current: true,
            });
        }
    }
    out
}

/// The language a sentence is written in, by its script.
fn script(text: &str) -> &'static str {
    let any = |from: char, to: char| text.chars().any(|c| (from..=to).contains(&c));
    if any('\u{AC00}', '\u{D7A3}') {
        "ko"
    } else if any('\u{3040}', '\u{30FF}') {
        "ja"
    } else if any('\u{4E00}', '\u{9FFF}') {
        "zh"
    } else {
        "en"
    }
}

#[test]
fn the_candidates_cover_every_mood_in_five_languages() {
    let all = candidates();
    let passages = passages();
    let mut ideas: BTreeMap<String, usize> = BTreeMap::new();
    for c in all.iter().filter(|c| !c.idea.starts_with("current-")) {
        assert!(Mood::ALL.iter().any(|m| m.key() == c.mood), "{}", c.mood);
        // Simplified and Traditional Chinese share the script `script` sees.
        assert_eq!(script(&c.text), c.lang.trim_end_matches("-Hant"), "{}", c.text);
        assert!(
            !passages.iter().any(|p| p.text.contains(&c.text)),
            "from a passage: {}",
            c.text
        );
        *ideas.entry(c.mood.clone()).or_default() += 1;
    }
    assert_eq!(ideas.len(), 4);
    assert!(
        ideas.values().all(|&n| (15 * 5..=20 * 5).contains(&n)),
        "{ideas:?}"
    );
    let mut texts: Vec<&str> = all.iter().map(|c| c.text.as_str()).collect();
    texts.sort_unstable();
    texts.dedup();
    assert_eq!(texts.len(), all.len(), "every sentence once");
    // Every one of today's anchors is a candidate, so the matrix covers them.
    let anchors: usize = crate::mood::ANCHORS.iter().map(|(_, a)| a.len()).sum();
    assert_eq!(all.iter().filter(|c| c.current).count(), anchors);
}

/// Rounds to four decimals, as the matrix prints them.
fn r4(x: f32) -> f64 {
    (f64::from(x) * 1e4).round() / 1e4
}

/// The mood matrix, as JSON lines that start `mood-matrix `:
///
/// * `header`: the moods (in [`Mood::ALL`]'s order) and today's thresholds;
/// * `candidate` (one per candidate `i`): its mood, idea, language and text,
///   and `gram`, its similarity to candidates `i`, `i + 1`, … to the last;
/// * `passage` (one per passage, the neutral ones last as `unclear`): its
///   mood and language, `scores`, its similarity to every candidate, and
///   `current`, its score for each of today's prototypes (`null` without a
///   vector);
/// * `end`, with the number of lines.
///
/// A prototype is the normalised sum of its sentences, so its score for a
/// passage is `sum(scores[a]) / sqrt(sum(gram[a][b]))`, over its sentences
/// `a` and `b`; the verdict follows from the scores as [`crate::mood::choose`]
/// makes it.
fn matrix(
    passages: &[&Passage],
    vectors: &[Option<SongVector>],
    today: &[(String, Vec<f32>)],
    candidates: &[Candidate],
    model: &mut dyn Embed,
) -> Result<Vec<String>, EmbedError> {
    let texts: Vec<String> = candidates.iter().map(|c| c.text.clone()).collect();
    let embedded = embed_all(model, &texts)?;
    let mut lines = vec![json!({
        "kind": "header",
        "moods": Mood::ALL.map(Mood::key),
        "temperature": r4(TEMPERATURE),
        "lyrics_lead": r4(LYRICS_LEAD),
        "margin": r4(MARGIN),
        "passages": passages.len(),
        "candidates": candidates.len(),
    })];
    for (i, (c, v)) in candidates.iter().zip(&embedded).enumerate() {
        let gram: Vec<f64> = embedded[i..].iter().map(|w| r4(dot(v, w))).collect();
        lines.push(json!({
            "kind": "candidate",
            "i": i,
            "mood": c.mood,
            "idea": c.idea,
            "lang": c.lang,
            "current": c.current,
            "text": c.text,
            "gram": gram,
        }));
    }
    for (i, (p, vector)) in passages.iter().zip(vectors).enumerate() {
        let vector = vector.as_ref().map(|(v, _)| v);
        let scores: Option<Vec<f64>> = vector.map(|v| embedded.iter().map(|c| r4(dot(v, c))).collect());
        let current: Option<Vec<f64>> = vector.map(|v| today.iter().map(|(_, m)| r4(dot(v, m))).collect());
        lines.push(json!({
            "kind": "passage",
            "i": i,
            "mood": p.mood,
            "lang": p.lang,
            "scores": scores,
            "current": current,
        }));
    }
    lines.push(json!({ "kind": "end", "lines": lines.len() + 1 }));
    Ok(lines.into_iter().map(|l| format!("mood-matrix {l}")).collect())
}

#[test]
fn the_matrix_rebuilds_todays_prototypes() {
    use crate::mood::tests::Keywords;
    use serde_json::Value;

    let mut model = Keywords {
        calls: 0,
        missing: false,
    };
    let (moody, neutral) = (passages(), neutral());
    let passages: Vec<&Passage> = moody.iter().chain(&neutral).collect();
    let songs: Vec<Song> = passages
        .iter()
        .map(|p| Song {
            lyrics: Some(p.text.clone()),
            ..Song::default()
        })
        .collect();
    let refs: Vec<&Song> = songs.iter().collect();
    let vectors = song_vectors(&refs, &Settings::default(), &mut model).unwrap();
    let today = Prototypes::new().moods(&mut model).unwrap();
    let candidates = candidates();
    let lines = matrix(&passages, &vectors, &today, &candidates, &mut model).unwrap();
    assert_eq!(lines.len(), 1 + candidates.len() + passages.len() + 1);
    let rows: Vec<Value> = lines
        .iter()
        .map(|l| serde_json::from_str(l.strip_prefix("mood-matrix ").unwrap()).unwrap())
        .collect();
    assert_eq!(rows.last().unwrap()["lines"], lines.len());

    // The full similarity of candidates from the upper triangle printed.
    let n = candidates.len();
    let mut gram = vec![vec![0.0; n]; n];
    for (i, row) in rows[1..=n].iter().enumerate() {
        for (k, g) in row["gram"].as_array().unwrap().iter().enumerate() {
            gram[i][i + k] = g.as_f64().unwrap();
            gram[i + k][i] = g.as_f64().unwrap();
        }
    }
    // Today's prototypes, rebuilt from their anchors' rows, score each
    // passage as printed.
    for row in &rows[n + 1..n + 1 + passages.len()] {
        let scores: Vec<f64> = row["scores"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s.as_f64().unwrap())
            .collect();
        let printed = row["current"].as_array().unwrap();
        for (m, mood) in Mood::ALL.iter().enumerate() {
            let anchors: Vec<usize> = (0..n)
                .filter(|&a| candidates[a].current && candidates[a].mood == mood.key())
                .collect();
            let norm: f64 = anchors
                .iter()
                .flat_map(|&a| anchors.iter().map(move |&b| (a, b)))
                .map(|(a, b)| gram[a][b])
                .sum::<f64>()
                .sqrt();
            let sum: f64 = anchors.iter().map(|&a| scores[a]).sum();
            let rebuilt = if norm > 0.0 { sum / norm } else { 0.0 };
            let printed = printed[m].as_f64().unwrap();
            assert!((rebuilt - printed).abs() < 2e-3, "{rebuilt} against {printed}");
        }
    }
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
    let (passages, neutral) = (passages(), neutral());
    let every: Vec<&Passage> = passages.iter().chain(&neutral).collect();
    let songs: Vec<Song> = every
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
    // The neutral passages left unclear, in all and by language.
    let mut left: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for (p, v) in neutral.iter().zip(&verdicts[passages.len()..]) {
        let unclear = usize::from(v.group == "unclear");
        for key in ["", p.lang.as_str()] {
            let (n, u) = left.entry(key).or_default();
            *n += 1;
            *u += unclear;
        }
    }
    let pct = |(n, u): (usize, usize)| 100.0 * u as f32 / n.max(1) as f32;
    let by_language: Vec<String> = left
        .iter()
        .filter(|(lang, _)| !lang.is_empty())
        .map(|(lang, &counts)| format!("{lang} {:.1}", pct(counts)))
        .collect();
    println!(
        "{:>9}  {:>3} passages  left unclear  {:>5.1} %  ({})",
        "neutral",
        neutral.len(),
        pct(left[""]),
        by_language.join(", ")
    );
    if std::env::var("JF_MOOD_MATRIX").as_deref() == Ok("1") {
        let lines = matrix(&every, &vectors, &moods, &candidates(), &mut model).expect("the mood matrix");
        for line in lines {
            println!("{line}");
        }
    }
}
