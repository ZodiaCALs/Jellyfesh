//! AI Sorting (ADR-0030): groups songs by language, style and mood from
//! their tags, titles and lyrics, on the device. The core decides Singer.
//!
//! This crate holds the plugin's decisions, which plain unit tests check on
//! the host:
//!
//! * [`language`]: a stated language, instrumental marks, then the scripts of
//!   the lyrics (Japanese, Korean, Chinese, Cantonese by our own rules; Latin
//!   scripts by `whatlang`), then the title, album and artist name.
//! * [`style`]: genre tags mapped to sixteen styles, else a guess with the
//!   text model.
//! * [`mood`]: the lyrics' vector against mood prototypes built from anchor
//!   phrases (Calm, Upbeat, Sad, Romantic), else Unclear, No Lyrics or
//!   Instrumental.
//!
//! The text model is reached through [`Embed`]: in the plugin, the host's
//! `text` import; in tests, a stand-in.

mod glue;
pub mod language;
pub mod mood;
pub mod style;
mod text;
pub mod tuning;

#[cfg(test)]
mod eval;
#[cfg(test)]
mod golden;

use serde::Deserialize;

/// What songs are grouped by (Singer is the core's).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Facet {
    Language,
    Style,
    Mood,
}

/// One song, as text only.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Song {
    /// The core's number for the song in one call.
    pub key: u32,
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    /// As tagged, or as the source states them.
    pub genres: Vec<String>,
    /// As tagged, or as the source states it.
    pub language: Option<String>,
    /// Plain lyrics without times.
    pub lyrics: Option<String>,
}

/// What decided a verdict.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Basis {
    /// The song's tags or its source say so.
    Stated,
    Lyrics,
    Title,
    Model,
}

/// The group one song goes to.
#[derive(Debug, Clone, PartialEq)]
pub struct Verdict {
    pub key: u32,
    /// Language: a BCP 47 primary tag, `zxx` for no vocals, `und` unknown.
    /// Style: a style key, `tag:` and a tag as written, or `und`. Mood:
    /// `calm`, `upbeat`, `sad`, `romantic`, `unclear`, `zxx` or `no-lyrics`.
    pub group: String,
    pub basis: Basis,
    /// 0–1.
    pub confidence: f32,
}

impl Verdict {
    pub(crate) fn new(key: u32, group: impl Into<String>, basis: Basis, confidence: f32) -> Verdict {
        Verdict {
            key,
            group: group.into(),
            basis,
            confidence: confidence.clamp(0.0, 1.0),
        }
    }
}

/// The person's settings (`settings.schema.json`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The app's text model to read with, by its id.
    pub model: String,
    /// The moods to group by, in order.
    pub moods: Vec<mood::Mood>,
    /// Read the songs' lyrics where they have them.
    pub use_lyrics: bool,
    /// Guess a style with the model for songs without one.
    pub guess_styles: bool,
    /// Group Cantonese apart from Mandarin when the lyrics show it.
    pub cantonese: bool,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            model: MODEL.to_owned(),
            moods: mood::Mood::ALL.to_vec(),
            use_lyrics: true,
            guess_styles: true,
            cantonese: true,
        }
    }
}

impl Settings {
    /// The settings in `json`; what is missing or unreadable keeps its default.
    pub fn from_json(json: &str) -> Settings {
        let mut settings: Settings = serde_json::from_str(json).unwrap_or_default();
        settings.moods.dedup();
        if settings.model.is_empty() {
            settings.model = MODEL.to_owned();
        }
        if settings.moods.is_empty() {
            settings.moods = mood::Mood::ALL.to_vec();
        }
        settings
    }
}

/// Why there are no vectors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EmbedError {
    /// This model is not downloaded (its id).
    ModelMissing(String),
    /// No model runs here; the text says why.
    Unavailable(String),
    Cancelled,
    Failed(String),
}

/// The text model: one unit-length vector per text, in order.
pub trait Embed {
    /// The model's id, for keeping prototypes apart.
    fn model(&self) -> &str;
    fn embed(&mut self, texts: &[String]) -> Result<Vec<Vec<f32>>, EmbedError>;
}

/// The texts one `embed` call may carry.
pub const EMBED_BATCH: usize = 64;

/// Embeds `texts` in batches of [`EMBED_BATCH`].
pub(crate) fn embed_all(model: &mut dyn Embed, texts: &[String]) -> Result<Vec<Vec<f32>>, EmbedError> {
    let mut out = Vec::with_capacity(texts.len());
    for batch in texts.chunks(EMBED_BATCH) {
        let vectors = model.embed(batch)?;
        if vectors.len() != batch.len() {
            return Err(EmbedError::Failed(
                "the model answered the wrong number of vectors".into(),
            ));
        }
        out.extend(vectors);
    }
    Ok(out)
}

/// One verdict per song, in order. Language needs no model; Style uses it
/// only for songs without a genre (and only when `model` is given); Mood
/// needs it.
pub fn classify(
    facet: Facet,
    songs: &[Song],
    settings: &Settings,
    model: Option<&mut dyn Embed>,
    prototypes: &mut mood::Prototypes,
) -> Result<Vec<Verdict>, EmbedError> {
    match facet {
        Facet::Language => Ok(songs.iter().map(|s| language::classify(s, settings)).collect()),
        Facet::Style => style::classify(songs, settings, model, prototypes),
        Facet::Mood => {
            let model = model.ok_or_else(|| EmbedError::Unavailable("there is no text model here".into()))?;
            mood::classify(songs, settings, model, prototypes)
        }
    }
}

pub use glue::{AiSorting, MODEL};

jf_plugin_sdk::export_plugin!(AiSorting);

pub(crate) fn dot(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_from_json() {
        assert_eq!(Settings::from_json("{}"), Settings::default());
        assert_eq!(Settings::from_json("not json"), Settings::default());
        assert_eq!(Settings::from_json(r#"{"model":""}"#).model, MODEL);
        assert_eq!(Settings::from_json(r#"{"model":"another"}"#).model, "another");
        let s = Settings::from_json(r#"{"moods":["sad","calm"],"use_lyrics":false,"cantonese":false}"#);
        assert_eq!(s.moods, [mood::Mood::Sad, mood::Mood::Calm]);
        assert!(!s.use_lyrics && s.guess_styles && !s.cantonese);
        assert_eq!(Settings::from_json(r#"{"moods":[]}"#).moods, mood::Mood::ALL);
    }
}
