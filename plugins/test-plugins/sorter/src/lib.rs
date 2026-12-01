//! A test plugin that groups songs (API 1.4) through the `text` import.
//!
//! `sorter_plan` tries `text.embed` (outside `classify`, where the host must
//! refuse it) and reports the answer in its engine; Mood needs the model `m`
//! until `text.models` lists it ready. A song whose title is `do:<command>`
//! exercises one rule of the host; any other title is its own group.

use jf_plugin_sdk::prelude::*;
use jf_plugin_sdk::text::TextError;

struct Sorter;

const MODEL: &str = "m";

fn outcome(error: &TextError) -> &'static str {
    match error {
        TextError::NotDeclared => "not-declared",
        TextError::ModelMissing(_) => "model-missing",
        TextError::Unavailable(_) => "unavailable",
        TextError::TooLarge => "too-large",
        TextError::Cancelled => "cancelled",
        TextError::Failed(_) => "failed",
    }
}

fn verdict(song: &SortSong, group: impl Into<String>, confidence: f32) -> Verdict {
    Verdict {
        key: song.key,
        group: group.into(),
        basis: SortBasis::Stated,
        confidence,
    }
}

impl Plugin for Sorter {
    fn capabilities() -> Vec<Capability> {
        Vec::new()
    }

    fn sorter_plan() -> Result<SorterPlan> {
        let tried = match text::embed(MODEL, &["x".to_owned()]) {
            Ok(_) => "embedded",
            Err(e) => outcome(&e),
        };
        let mood = if text::ready(MODEL) {
            SortNeed::Nothing
        } else {
            SortNeed::Model(MODEL.into())
        };
        Ok(SorterPlan {
            engine: format!("Test Sorter ({tried})"),
            facets: vec![
                FacetPlan {
                    facet: SortFacet::Language,
                    need: SortNeed::Nothing,
                },
                FacetPlan {
                    facet: SortFacet::Mood,
                    need: mood,
                },
            ],
            lyrics: true,
        })
    }

    fn sort_songs(_facet: SortFacet, songs: Vec<SortSong>) -> Result<Vec<Verdict>> {
        let mut out = Vec::new();
        for song in &songs {
            let v = match song.title.as_str() {
                "do:embed" => {
                    let texts = vec![song.title.clone(), song.artist.clone().unwrap_or_default()];
                    match text::embed(MODEL, &texts) {
                        Ok(vectors) => verdict(song, format!("dims:{}", vectors[0].len()), vectors[1][0]),
                        Err(e) => verdict(song, outcome(&e), 0.0),
                    }
                }
                "do:embed-many" => {
                    let texts = vec!["x".to_owned(); 65];
                    verdict(
                        song,
                        text::embed(MODEL, &texts).map_or_else(|e| outcome(&e), |_| "embedded"),
                        0.0,
                    )
                }
                "do:embed-long" => {
                    let texts = vec!["x".repeat(5000)];
                    verdict(
                        song,
                        text::embed(MODEL, &texts).map_or_else(|e| outcome(&e), |_| "embedded"),
                        0.0,
                    )
                }
                "do:wait" => loop {
                    if let Err(e) = text::embed(MODEL, &["x".to_owned()]) {
                        break verdict(song, outcome(&e), 0.0);
                    }
                },
                "do:spin" => {
                    let mut x = 1u64;
                    loop {
                        x = x.wrapping_mul(6364136223846793005).wrapping_add(1);
                        if x == 0 {
                            break verdict(song, "never", 0.0);
                        }
                    }
                }
                "do:wrong-count" => return Ok(Vec::new()),
                "do:nan" => verdict(song, "nan", f32::NAN),
                "do:lyrics" => verdict(
                    song,
                    format!("lyrics:{}", song.lyrics.as_deref().map_or(0, str::len)),
                    1.0,
                ),
                title => verdict(song, title.to_lowercase(), 0.5),
            };
            out.push(v);
        }
        Ok(out)
    }
}

jf_plugin_sdk::export_plugin!(Sorter);
