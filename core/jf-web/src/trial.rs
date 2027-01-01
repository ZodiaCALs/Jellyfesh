//! Trying looks (ADR-0046), as the core tries them (`jf-core/src/trial.rs`, the reference; a test
//! runs both): Settings › Appearance and Customize's page try a change on the whole page before it
//! is kept. A trial is an overlay over the saved settings: the looks of [`WebSettings`] and the
//! appearance plugin's settings. The page shows the saved settings with the tried looks, resolves
//! the look from them (a tried Pro look shows without Pro, a preview) and keeps nothing until
//! Keep, which needs Pro for a tried Pro look. The trial lives in the page's memory only: closing
//! or reloading the page leaves the saved look.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::settings::{BackdropStyle, WebSettings};

/// What a trial changes, in the pages' order (the core's `TrialChange`, in its JSON shape).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TrialChange {
    Theme,
    Accent,
    Transparency,
    GlassStyle,
    PanelMaterial,
    Backdrop,
    FluidMotion,
    LyricsSize,
    LyricsAlign,
    Translation,
    Romanization,
    LyricsBar,
    LyricsGradual,
    LyricsFont,
    LyricsWeight,
    LyricsColour,
    WordByWord,
    Navigation,
    HomeLayout,
    Plugin,
}

/// The looks a trial tries, in the pages' order (the core's `trial::LOOKS`). Everything else
/// (Reduce Motion and Transparency, Animations, the opening animation, the language, the mini player, Desktop
/// Lyrics, vinyl and every setting not about looks) applies at once.
pub const LOOKS: [TrialChange; 19] = [
    TrialChange::Theme,
    TrialChange::Accent,
    TrialChange::Transparency,
    TrialChange::GlassStyle,
    TrialChange::PanelMaterial,
    TrialChange::Backdrop,
    TrialChange::FluidMotion,
    TrialChange::LyricsSize,
    TrialChange::LyricsAlign,
    TrialChange::Translation,
    TrialChange::Romanization,
    TrialChange::LyricsBar,
    TrialChange::LyricsGradual,
    TrialChange::LyricsFont,
    TrialChange::LyricsWeight,
    TrialChange::LyricsColour,
    TrialChange::WordByWord,
    TrialChange::Navigation,
    TrialChange::HomeLayout,
];

/// Copies the looks of `from` into `to`; the other settings stay.
pub fn copy_looks(to: &mut WebSettings, from: &WebSettings) {
    to.appearance = from.appearance;
    to.hue_source = from.hue_source;
    to.transparency = from.transparency;
    to.glass_style = from.glass_style;
    to.panel_material = from.panel_material;
    to.style = from.style;
    to.fluid_motion = from.fluid_motion;
    to.lyrics_scale = from.lyrics_scale;
    to.lyrics_align = from.lyrics_align;
    to.show_translation = from.show_translation;
    to.show_romanization = from.show_romanization;
    to.show_lyrics_bar = from.show_lyrics_bar;
    to.lyrics_gradual = from.lyrics_gradual;
    to.lyrics_font.clone_from(&from.lyrics_font);
    to.lyrics_weight = from.lyrics_weight;
    to.lyrics_colour = from.lyrics_colour;
    to.word_by_word = from.word_by_word;
    to.word_rise = from.word_rise;
    to.word_grow = from.word_grow;
    to.word_estimate = from.word_estimate;
    to.navigation = from.navigation;
    to.home_layout = from.home_layout;
}

/// Whether the look `change` differs between `a` and `b`.
fn differs(change: TrialChange, a: &WebSettings, b: &WebSettings) -> bool {
    match change {
        TrialChange::Theme => a.appearance != b.appearance,
        TrialChange::Accent => a.hue_source != b.hue_source,
        TrialChange::Transparency => a.transparency != b.transparency,
        TrialChange::GlassStyle => a.glass_style != b.glass_style,
        TrialChange::PanelMaterial => a.panel_material != b.panel_material,
        TrialChange::Backdrop => a.style != b.style,
        TrialChange::FluidMotion => a.fluid_motion != b.fluid_motion,
        TrialChange::LyricsSize => a.lyrics_scale != b.lyrics_scale,
        TrialChange::LyricsAlign => a.lyrics_align != b.lyrics_align,
        TrialChange::Translation => a.show_translation != b.show_translation,
        TrialChange::Romanization => a.show_romanization != b.show_romanization,
        TrialChange::LyricsBar => a.show_lyrics_bar != b.show_lyrics_bar,
        TrialChange::LyricsGradual => a.lyrics_gradual != b.lyrics_gradual,
        TrialChange::LyricsFont => a.lyrics_font != b.lyrics_font,
        TrialChange::LyricsWeight => a.lyrics_weight != b.lyrics_weight,
        TrialChange::LyricsColour => a.lyrics_colour != b.lyrics_colour,
        TrialChange::WordByWord => {
            let words = |s: &WebSettings| (s.word_by_word, s.word_rise, s.word_grow, s.word_estimate);
            words(a) != words(b)
        }
        TrialChange::Navigation => a.navigation != b.navigation,
        TrialChange::HomeLayout => a.home_layout != b.home_layout,
        TrialChange::Plugin => false,
    }
}

/// What a trial shows without Pro because it tries it; the looks it leaves alone follow Pro.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Unlocks {
    /// The tried glass style.
    pub glass_style: bool,
    /// The tried backdrop, Fluid and its motion.
    pub backdrop: bool,
    /// The lyrics' tried weight.
    pub lyrics_weight: bool,
    /// The lyrics' tried colour.
    pub lyrics_colour: bool,
}

/// The appearance plugin's tried settings.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TriedPlugin {
    pub id: String,
    /// As the page checked them against the schema (defaults filled in).
    pub settings: Value,
}

/// The `Trial` slice as the page shows it (the core's `TrialSnapshot`, without its version).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct TrialSnapshot {
    pub active: bool,
    pub changes: Vec<TrialChange>,
    pub plugin: Option<String>,
    pub plugin_settings_json: Option<String>,
    pub needs_pro: bool,
    pub keeping: bool,
}

/// What Keep does.
#[derive(Debug, Clone, PartialEq)]
pub enum Keep {
    /// Nothing is tried.
    Nothing,
    /// It tries a Pro look while Pro is off: nothing is saved; the page opens the Pro sheet and
    /// keeps the trial once Pro is active (`keeping`).
    NeedsPro,
    /// Save these settings, and these plugin settings; the trial is over.
    Save {
        settings: Box<WebSettings>,
        plugin: Option<TriedPlugin>,
    },
}

/// A trial: the tried looks and plugin settings over the saved ones.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Trial {
    /// The settings whose looks are the tried ones (only the looks are read), while looks are
    /// tried.
    looks: Option<WebSettings>,
    plugin: Option<TriedPlugin>,
    keeping: bool,
}

impl Trial {
    /// `TrySettings`: the looks of `settings` (a modified copy of the shown settings) over `saved`.
    pub fn try_settings(&mut self, saved: &WebSettings, settings: &WebSettings) {
        let mut next = self.looks.clone().unwrap_or_else(|| saved.clone());
        copy_looks(&mut next, settings);
        // Kept as the core keeps them (transparency within 0–1, the hue within a turn); only the
        // looks are read.
        self.set_looks(saved, next.normalized());
    }

    /// `SetSettings` while a trial is on: the copy's looks join the trial (it shows the tried
    /// ones); returns the settings to save, the saved looks in them.
    pub fn beside(&mut self, saved: &WebSettings, mut settings: WebSettings) -> WebSettings {
        if self.is_active() {
            self.try_settings(saved, &settings);
            copy_looks(&mut settings, saved);
        }
        settings
    }

    fn set_looks(&mut self, saved: &WebSettings, looks: WebSettings) {
        let changed = self
            .looks
            .as_ref()
            .is_none_or(|old| LOOKS.iter().any(|c| differs(*c, old, &looks)));
        self.looks = LOOKS.iter().any(|c| differs(*c, &looks, saved)).then_some(looks);
        if changed {
            self.keeping = false;
        }
    }

    /// `TryPluginSettings`: the appearance plugin's settings, checked against its schema, beside
    /// its stored ones.
    pub fn try_plugin(&mut self, id: &str, settings: Value, stored: &Value) {
        let next = (settings != *stored).then(|| TriedPlugin {
            id: id.to_owned(),
            settings,
        });
        if next != self.plugin {
            self.keeping = false;
        }
        self.plugin = next;
    }

    /// The plugin's settings were saved, or it went: the saved settings win.
    pub fn plugin_saved(&mut self, id: &str) {
        if self.plugin.as_ref().is_some_and(|p| p.id == id) {
            self.plugin = None;
        }
    }

    /// A trial is on.
    pub fn is_active(&self) -> bool {
        self.looks.is_some() || self.plugin.is_some()
    }

    /// The tried plugin settings.
    pub fn plugin(&self) -> Option<&TriedPlugin> {
        self.plugin.as_ref()
    }

    /// The settings as the page shows them: `saved` with the tried looks.
    pub fn shown(&self, saved: &WebSettings) -> WebSettings {
        let mut shown = saved.clone();
        if let Some(looks) = &self.looks {
            copy_looks(&mut shown, looks);
        }
        shown
    }

    /// What it changes against `saved`, in the pages' order.
    pub fn changes(&self, saved: &WebSettings) -> Vec<TrialChange> {
        let mut changes: Vec<TrialChange> = match &self.looks {
            Some(looks) => LOOKS
                .iter()
                .copied()
                .filter(|c| differs(*c, looks, saved))
                .collect(),
            None => Vec::new(),
        };
        if self.plugin.is_some() {
            changes.push(TrialChange::Plugin);
        }
        changes
    }

    /// Whether it tries a Pro look (the core's rule).
    pub fn tries_pro_look(&self, saved: &WebSettings) -> bool {
        let shown = self.shown(saved);
        let fluid = shown.style == BackdropStyle::Fluid;
        self.changes(saved).iter().any(|change| match change {
            TrialChange::GlassStyle => shown.glass_style != jf_palette::GlassStyle::Standard,
            TrialChange::Backdrop | TrialChange::FluidMotion => fluid,
            TrialChange::LyricsWeight => shown.lyrics_weight.is_some(),
            TrialChange::LyricsColour => shown.lyrics_colour.is_some(),
            TrialChange::Plugin => true,
            _ => false,
        })
    }

    /// What it shows without Pro.
    pub fn unlocks(&self, saved: &WebSettings) -> Unlocks {
        let changes = self.changes(saved);
        Unlocks {
            glass_style: changes.contains(&TrialChange::GlassStyle),
            backdrop: changes.contains(&TrialChange::Backdrop) || changes.contains(&TrialChange::FluidMotion),
            lyrics_weight: changes.contains(&TrialChange::LyricsWeight),
            lyrics_colour: changes.contains(&TrialChange::LyricsColour),
        }
    }

    /// The `Trial` slice.
    pub fn snapshot(&self, saved: &WebSettings, pro: bool) -> TrialSnapshot {
        if !self.is_active() {
            return TrialSnapshot::default();
        }
        let needs_pro = !pro && self.tries_pro_look(saved);
        TrialSnapshot {
            active: true,
            changes: self.changes(saved),
            plugin: self.plugin.as_ref().map(|p| p.id.clone()),
            plugin_settings_json: self.plugin.as_ref().map(|p| p.settings.to_string()),
            needs_pro,
            keeping: self.keeping && needs_pro,
        }
    }

    /// Keep chosen while it needs Pro, waiting for it.
    pub fn keeping(&self) -> bool {
        self.keeping
    }

    /// `KeepTrial`.
    pub fn keep(&mut self, saved: &WebSettings, pro: bool) -> Keep {
        if !self.is_active() {
            return Keep::Nothing;
        }
        if !pro && self.tries_pro_look(saved) {
            self.keeping = true;
            return Keep::NeedsPro;
        }
        let settings = Box::new(self.shown(saved));
        let plugin = self.plugin.take();
        *self = Trial::default();
        Keep::Save { settings, plugin }
    }

    /// `UndoTrial`.
    pub fn undo(&mut self) {
        *self = Trial::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{AppearancePref, HueSource, PanelMaterial};
    use jf_palette::{FluidMotion, GlassStyle};
    use serde_json::json;

    #[test]
    fn tries_show_keep_and_undo() {
        let saved = WebSettings::default();
        let mut trial = Trial::default();
        assert!(!trial.is_active());
        assert_eq!(trial.keep(&saved, true), Keep::Nothing);
        let dark = WebSettings {
            appearance: AppearancePref::Dark,
            transparency: 9.0,
            reduce_effects: true,
            language: Some("ja".into()),
            ..saved.clone()
        };
        trial.try_settings(&saved, &dark);
        let shown = trial.shown(&saved);
        assert_eq!(shown.appearance, AppearancePref::Dark);
        assert_eq!(shown.transparency, 1.0, "kept as the core keeps it");
        assert!(!shown.reduce_effects && shown.language.is_none(), "not looks");
        assert_eq!(
            trial.changes(&saved),
            vec![TrialChange::Theme, TrialChange::Transparency]
        );
        // SetSettings beside it: Reduce Motion and Transparency is saved, a look joins the trial.
        let copy = WebSettings {
            reduce_effects: true,
            lyrics_scale: 1.2,
            ..shown.clone()
        };
        let to_save = trial.beside(&saved, copy);
        assert!(to_save.reduce_effects);
        assert_eq!(to_save.appearance, AppearancePref::System);
        assert_eq!(to_save.lyrics_scale, 1.0);
        assert!(trial.changes(&to_save).contains(&TrialChange::LyricsSize));
        match trial.keep(&to_save, false) {
            Keep::Save { settings, plugin } => {
                assert_eq!(settings.appearance, AppearancePref::Dark);
                assert!(settings.reduce_effects);
                assert_eq!(plugin, None);
            }
            other => panic!("{other:?}"),
        }
        assert!(!trial.is_active());
        trial.try_settings(&saved, &dark);
        trial.undo();
        assert_eq!(trial.shown(&saved), saved);
    }

    #[test]
    fn a_trial_back_at_the_saved_looks_ends() {
        let saved = WebSettings::default();
        let mut trial = Trial::default();
        trial.try_settings(
            &saved,
            &WebSettings {
                panel_material: PanelMaterial::Frosted,
                ..saved.clone()
            },
        );
        assert!(trial.is_active());
        trial.try_settings(&saved, &saved);
        assert!(!trial.is_active());
        trial.try_plugin("org.x", json!({ "corners": 1 }), &json!({ "corners": 1 }));
        assert!(!trial.is_active(), "the stored settings are not a trial");
    }

    #[test]
    fn pro_looks_preview_and_keep_waits_for_pro() {
        let lapsed = WebSettings {
            glass_style: GlassStyle::Smoked,
            style: BackdropStyle::Fluid,
            ..WebSettings::default()
        };
        let mut trial = Trial::default();
        trial.try_settings(
            &lapsed,
            &WebSettings {
                hue_source: HueSource::Fixed { hue: 30.0 },
                ..lapsed.clone()
            },
        );
        assert!(!trial.tries_pro_look(&lapsed), "what it leaves alone follows Pro");
        assert_eq!(trial.unlocks(&lapsed), Unlocks::default());
        trial.try_settings(
            &lapsed,
            &WebSettings {
                fluid_motion: FluidMotion::Lively,
                ..trial.shown(&lapsed)
            },
        );
        assert!(trial.tries_pro_look(&lapsed));
        assert_eq!(
            trial.unlocks(&lapsed),
            Unlocks {
                backdrop: true,
                ..Unlocks::default()
            }
        );
        assert_eq!(trial.keep(&lapsed, false), Keep::NeedsPro);
        let waiting = trial.snapshot(&lapsed, false);
        assert!(waiting.needs_pro && waiting.keeping);
        assert!(!trial.snapshot(&lapsed, true).keeping);
        // Another try clears the wait.
        trial.try_settings(
            &lapsed,
            &WebSettings {
                show_translation: false,
                ..trial.shown(&lapsed)
            },
        );
        assert!(!trial.keeping());
        assert!(matches!(trial.keep(&lapsed, true), Keep::Save { .. }));
    }

    #[test]
    fn plugin_settings_are_tried_and_saved_settings_win() {
        let saved = WebSettings::default();
        let mut trial = Trial::default();
        trial.try_plugin("org.x", json!({ "corners": 1.5 }), &json!({ "corners": 1 }));
        let snapshot = trial.snapshot(&saved, false);
        assert_eq!(snapshot.changes, vec![TrialChange::Plugin]);
        assert_eq!(
            snapshot.plugin_settings_json.as_deref(),
            Some(r#"{"corners":1.5}"#)
        );
        assert!(snapshot.needs_pro);
        trial.plugin_saved("org.y");
        assert!(trial.is_active());
        trial.plugin_saved("org.x");
        assert!(!trial.is_active());
        trial.try_plugin("org.x", json!({ "corners": 1.5 }), &json!({ "corners": 1 }));
        match trial.keep(&saved, true) {
            Keep::Save { plugin, .. } => assert_eq!(plugin.unwrap().settings, json!({ "corners": 1.5 })),
            other => panic!("{other:?}"),
        }
    }
}
