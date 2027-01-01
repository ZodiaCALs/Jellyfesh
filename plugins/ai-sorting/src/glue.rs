//! The plugin over the SDK (ADR-0030): settings, the plan and the calls.

use std::cell::RefCell;

use jf_plugin_sdk::text::{self, TextError};
use jf_plugin_sdk::{
    Capability, FacetPlan, Plugin, PluginError, SortBasis, SortFacet, SortNeed, SortSong, SorterPlan, Verdict,
};

use crate::mood::{Prototypes, Store};
use crate::{Basis, Embed, EmbedError, Facet, Settings, Song};

/// The text model this plugin uses unless its settings name another
/// (`jf_text::DEFAULT_MODEL` in the app).
pub const MODEL: &str = "granite-107m-multilingual";

thread_local! {
    static SETTINGS: RefCell<Settings> = RefCell::new(Settings::default());
    static PROTOTYPES: RefCell<Prototypes> = RefCell::new(Prototypes::with_store(Box::new(Kv)));
}

/// The plugin's `kv`, where the prototypes are kept between calls
/// (ADR-0030): each `sorter.classify` call runs in an instance of its own.
#[derive(Debug)]
struct Kv;

impl Store for Kv {
    fn load(&self, key: &str) -> Option<Vec<u8>> {
        jf_plugin_sdk::kv::get(key).ok().flatten()
    }

    fn save(&self, key: &str, value: &[u8]) {
        // Not kept, the next call builds them again.
        let _ = jf_plugin_sdk::kv::set(key, value);
    }
}

/// The plugin.
#[derive(Debug)]
pub struct AiSorting;

/// The app's text model of this id, through the `text` import.
struct HostText(String);

impl Embed for HostText {
    fn model(&self) -> &str {
        &self.0
    }

    fn embed(&mut self, texts: &[String]) -> Result<Vec<Vec<f32>>, EmbedError> {
        let texts: Vec<String> = texts.iter().map(|t| cut(t, text::MAX_TEXT_BYTES)).collect();
        text::embed(&self.0, &texts).map_err(|e| match e {
            TextError::ModelMissing(id) => EmbedError::ModelMissing(id),
            TextError::Cancelled => EmbedError::Cancelled,
            TextError::NotDeclared => {
                EmbedError::Unavailable("the manifest lacks the text permission".into())
            }
            TextError::Unavailable(why) | TextError::Failed(why) => EmbedError::Failed(why),
            TextError::TooLarge => EmbedError::Failed("too many or too long texts for the text model".into()),
        })
    }
}

/// The name people know the model `id` by.
fn name(id: &str) -> String {
    text::models()
        .into_iter()
        .find(|m| m.id == id)
        .map_or_else(|| id.to_owned(), |m| m.name)
}

/// The longest prefix of `text` within `max` bytes, on a character boundary.
fn cut(text: &str, max: usize) -> String {
    let mut end = text.len().min(max);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].to_owned()
}

impl Plugin for AiSorting {
    fn capabilities() -> Vec<Capability> {
        Vec::new()
    }

    fn settings_changed(settings: &serde_json::Value) -> jf_plugin_sdk::Result<()> {
        SETTINGS.with_borrow_mut(|s| *s = Settings::from_json(&settings.to_string()));
        Ok(())
    }

    fn sorter_plan() -> jf_plugin_sdk::Result<SorterPlan> {
        let id = SETTINGS.with_borrow(|s| s.model.clone());
        let model = text::models().into_iter().find(|m| m.id == id);
        let mood = match &model {
            None => SortNeed::Unavailable("there is no text model on this device".into()),
            Some(m) if !m.ready => SortNeed::Model(id),
            Some(_) => SortNeed::Nothing,
        };
        let engine = model.as_ref().map_or_else(
            || "AI Sorting".to_owned(),
            |m| format!("{} on this device", m.name),
        );
        let plan = |facet| FacetPlan {
            facet,
            need: SortNeed::Nothing,
        };
        Ok(SorterPlan {
            engine,
            facets: vec![
                plan(SortFacet::Language),
                plan(SortFacet::Style),
                FacetPlan {
                    facet: SortFacet::Mood,
                    need: mood,
                },
            ],
            lyrics: SETTINGS.with_borrow(|s| s.use_lyrics),
        })
    }

    fn sort_songs(facet: SortFacet, songs: Vec<SortSong>) -> jf_plugin_sdk::Result<Vec<Verdict>> {
        let settings = SETTINGS.with_borrow(Clone::clone);
        let facet = match facet {
            SortFacet::Language => Facet::Language,
            SortFacet::Style => Facet::Style,
            SortFacet::Mood => Facet::Mood,
        };
        let songs: Vec<Song> = songs
            .into_iter()
            .map(|s| Song {
                key: s.key,
                title: s.title,
                artist: s.artist,
                album: s.album,
                genres: s.genres,
                language: s.language,
                lyrics: s.lyrics,
            })
            .collect();
        let uses_model = match facet {
            Facet::Language => false,
            Facet::Style => settings.guess_styles && text::ready(&settings.model),
            Facet::Mood => true,
        };
        let mut host = HostText(settings.model.clone());
        let model: Option<&mut dyn Embed> = if uses_model { Some(&mut host) } else { None };
        let verdicts = PROTOTYPES
            .with_borrow_mut(|p| crate::classify(facet, &songs, &settings, model, p))
            .map_err(|e| match e {
                EmbedError::ModelMissing(id) => PluginError::Service(format!(
                    "The {} model is not downloaded. Download it in AI Sorting's settings.",
                    name(&id)
                )),
                EmbedError::Cancelled => PluginError::Service("cancelled".into()),
                EmbedError::Unavailable(why) | EmbedError::Failed(why) => PluginError::Service(why),
            })?;
        Ok(verdicts
            .into_iter()
            .map(|v| Verdict {
                key: v.key,
                group: v.group,
                basis: match v.basis {
                    Basis::Stated => SortBasis::Stated,
                    Basis::Lyrics => SortBasis::Lyrics,
                    Basis::Title => SortBasis::Title,
                    Basis::Model => SortBasis::Model,
                },
                confidence: v.confidence,
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn cuts_on_character_boundaries() {
        assert_eq!(super::cut("我爱你", 4), "我");
        assert_eq!(super::cut("abc", 10), "abc");
        assert_eq!(super::cut("", 0), "");
    }
}
