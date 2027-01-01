//! Trying looks (ADR-0046): Settings › Appearance and Customize's page try a
//! change on the whole app for a moment, with Keep and Undo.
//!
//! A trial is an overlay over the saved settings: the looks of `Settings`
//! ([`LOOKS`]) and the appearance plugin's settings. While it is on, the
//! `Settings` slice shows the saved settings with the tried looks, and the
//! `Look` and `Theme` slices resolve from them: a tried Pro look shows without
//! Pro (a preview), the looks it leaves alone follow Pro as before. Nothing is
//! written until Keep, which needs Pro for a tried Pro look; Undo drops the
//! overlay. The trial lives in the actor's memory only, so quitting or a crash
//! leaves the saved look.

use jf_plugin_host::Look;
use serde_json::Value;

use crate::look::PluginChoices;
use crate::types::{GlassStyle, NowPlayingBackground, Settings, TrialChange, TrialSnapshot};

/// The looks of `Settings` a trial tries, in the pages' order. Everything
/// else (Reduce Motion and Transparency, Animations, the opening animation, the app icon,
/// the language, the mini player window, Desktop Lyrics, vinyl and every
/// setting not about looks) applies at once, as before.
pub(crate) const LOOKS: [TrialChange; 19] = [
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
pub(crate) fn copy_looks(to: &mut Settings, from: &Settings) {
    to.appearance = from.appearance;
    to.hue_source = from.hue_source;
    to.transparency = from.transparency;
    to.glass_style = from.glass_style;
    to.panel_material = from.panel_material;
    to.now_playing_background = from.now_playing_background;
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
pub(crate) fn differs(change: TrialChange, a: &Settings, b: &Settings) -> bool {
    match change {
        TrialChange::Theme => a.appearance != b.appearance,
        TrialChange::Accent => a.hue_source != b.hue_source,
        TrialChange::Transparency => a.transparency != b.transparency,
        TrialChange::GlassStyle => a.glass_style != b.glass_style,
        TrialChange::PanelMaterial => a.panel_material != b.panel_material,
        TrialChange::Backdrop => (a.now_playing_background, a.style) != (b.now_playing_background, b.style),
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
            let words = |s: &Settings| (s.word_by_word, s.word_rise, s.word_grow, s.word_estimate);
            words(a) != words(b)
        }
        TrialChange::Navigation => a.navigation != b.navigation,
        TrialChange::HomeLayout => a.home_layout != b.home_layout,
        TrialChange::Plugin => false,
    }
}

/// Whether any look differs between `a` and `b`.
pub(crate) fn looks_differ(a: &Settings, b: &Settings) -> bool {
    LOOKS.iter().any(|change| differs(*change, a, b))
}

/// What a trial shows without Pro because it tries it (ADR-0046: a preview);
/// the looks it leaves alone follow Pro.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Unlocks {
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
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TriedPlugin {
    pub id: String,
    /// As the host checked them (defaults filled in); never equal to the
    /// stored ones (a try that brings them back ends this part).
    pub settings: Value,
    /// The look the plugin gives with them, once it answered (checked by the
    /// host); the saved look shows until then.
    pub look: Option<Look>,
    /// What the host reads from them itself: the font and the shortcut keys.
    pub choices: PluginChoices,
}

/// A trial: the tried looks and plugin settings over the saved ones.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Trial {
    /// The settings whose looks are the tried ones; only the looks are read.
    looks: Settings,
    pub plugin: Option<TriedPlugin>,
    /// Keep was chosen while it needs Pro: kept once Pro is active.
    pub keeping: bool,
}

impl Trial {
    /// A trial that changes nothing yet.
    pub(crate) fn new(saved: &Settings) -> Trial {
        Trial {
            looks: saved.clone(),
            plugin: None,
            keeping: false,
        }
    }

    /// Takes the looks of `settings` (a modified copy of the slice), kept
    /// as the core keeps them: transparency within 0–1, the backdrop and its
    /// old `style` field in step (the one that changed wins).
    pub(crate) fn take_looks(&mut self, settings: &Settings) {
        let mut next = self.looks.clone();
        copy_looks(&mut next, settings);
        next.transparency = if next.transparency.is_finite() {
            next.transparency.clamp(0.0, 1.0)
        } else {
            0.5
        };
        next.backdrop_in_step(Some(&self.looks));
        next.lyrics_in_range();
        self.looks = next;
    }

    /// What it changes against `saved`, in the pages' order.
    pub(crate) fn changes(&self, saved: &Settings) -> Vec<TrialChange> {
        let mut changes: Vec<TrialChange> = LOOKS
            .iter()
            .copied()
            .filter(|change| differs(*change, &self.looks, saved))
            .collect();
        if self.plugin.is_some() {
            changes.push(TrialChange::Plugin);
        }
        changes
    }

    /// It changes nothing against `saved`: it ends.
    pub(crate) fn is_empty(&self, saved: &Settings) -> bool {
        self.plugin.is_none() && !looks_differ(&self.looks, saved)
    }

    /// The settings as the app shows them: `saved` with the tried looks.
    pub(crate) fn shown(&self, saved: &Settings) -> Settings {
        let mut shown = saved.clone();
        copy_looks(&mut shown, &self.looks);
        shown
    }

    /// `saved` with the tried looks, for Keep.
    pub(crate) fn kept(&self, saved: &Settings) -> Settings {
        self.shown(saved)
    }

    /// Whether it tries a Pro look: a glass style other than Standard, the
    /// Fluid backdrop or its motion with it, a weight or a colour for the lyrics,
    /// or the appearance plugin's settings (Customize is Pro). Going back to a
    /// free look needs nothing.
    pub(crate) fn tries_pro_look(&self, saved: &Settings) -> bool {
        let fluid = self.looks.now_playing_background == NowPlayingBackground::Fluid;
        self.changes(saved).iter().any(|change| match change {
            TrialChange::GlassStyle => self.looks.glass_style != GlassStyle::Standard,
            TrialChange::Backdrop | TrialChange::FluidMotion => fluid,
            TrialChange::LyricsWeight => self.looks.lyrics_weight.is_some(),
            TrialChange::LyricsColour => self.looks.lyrics_colour.is_some(),
            TrialChange::Plugin => true,
            _ => false,
        })
    }

    /// What it shows without Pro.
    pub(crate) fn unlocks(&self, saved: &Settings) -> Unlocks {
        Unlocks {
            glass_style: differs(TrialChange::GlassStyle, &self.looks, saved),
            backdrop: differs(TrialChange::Backdrop, &self.looks, saved)
                || differs(TrialChange::FluidMotion, &self.looks, saved),
            lyrics_weight: differs(TrialChange::LyricsWeight, &self.looks, saved),
            lyrics_colour: differs(TrialChange::LyricsColour, &self.looks, saved),
        }
    }

    /// The `Trial` slice for it.
    pub(crate) fn snapshot(&self, saved: &Settings, pro: bool, version: u64) -> TrialSnapshot {
        let needs_pro = !pro && self.tries_pro_look(saved);
        TrialSnapshot {
            version,
            active: true,
            changes: self.changes(saved),
            plugin: self.plugin.as_ref().map(|p| p.id.clone()),
            plugin_settings_json: self.plugin.as_ref().map(|p| p.settings.to_string()),
            needs_pro,
            keeping: self.keeping && needs_pro,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{
        AppearancePref, BackdropStyle, FluidMotion, HomeLayout, HueSource, LyricsAlign, LyricsHighlight,
        LyricsWeight, Navigation, PanelMaterial,
    };

    /// Every look changed at once, from the defaults.
    fn every_look() -> Settings {
        Settings {
            appearance: AppearancePref::Dark,
            hue_source: HueSource::Fixed { hue: 200.0 },
            transparency: 0.8,
            glass_style: GlassStyle::Smoked,
            panel_material: PanelMaterial::Frosted,
            now_playing_background: NowPlayingBackground::Fluid,
            fluid_motion: FluidMotion::Lively,
            lyrics_scale: 1.5,
            lyrics_align: LyricsAlign::Center,
            show_translation: false,
            show_romanization: false,
            show_lyrics_bar: false,
            lyrics_gradual: false,
            lyrics_font: Some("serif".into()),
            lyrics_weight: Some(LyricsWeight::Heavy),
            lyrics_colour: Some(LyricsHighlight::Accent),
            word_by_word: false,
            word_rise: false,
            word_grow: false,
            word_estimate: true,
            navigation: Navigation::TopBar,
            home_layout: HomeLayout::Compact,
            ..Settings::default()
        }
    }

    #[test]
    fn every_look_is_tried_and_named() {
        let saved = Settings::default();
        let mut trial = Trial::new(&saved);
        assert!(trial.is_empty(&saved));
        assert!(trial.changes(&saved).is_empty());
        trial.take_looks(&every_look());
        assert_eq!(trial.changes(&saved), LOOKS.to_vec());
        let shown = trial.shown(&saved);
        assert_eq!(shown.appearance, AppearancePref::Dark);
        assert_eq!(shown.style, BackdropStyle::Artwork, "Fluid keeps style in step");
        assert!(!looks_differ(&shown, &every_look()));
    }

    /// The settings that are not looks are never tried: a try's copy of them
    /// is ignored, and what is shown keeps the saved ones.
    #[test]
    fn settings_that_are_not_looks_are_never_tried() {
        let saved = Settings {
            reduce_effects: true,
            app_icon: "steel".into(),
            vinyl: true,
            desktop_lyrics: true,
            ..Settings::default()
        };
        let mut trial = Trial::new(&saved);
        let copy = Settings {
            reduce_effects: false,
            app_icon: "ice".into(),
            vinyl: false,
            desktop_lyrics: false,
            resume_on_launch: true,
            preamp_db: 4.0,
            appearance: AppearancePref::Light,
            ..saved.clone()
        };
        trial.take_looks(&copy);
        assert_eq!(trial.changes(&saved), vec![TrialChange::Theme]);
        let shown = trial.shown(&saved);
        assert_eq!(
            Settings {
                appearance: saved.appearance,
                ..shown.clone()
            },
            saved,
            "everything but the look is the saved settings"
        );
    }

    /// Settings gains fields from time to time: each must be named a look
    /// or not, so a new look is never forgotten by the trial.
    #[test]
    fn every_setting_is_a_look_or_not() {
        const LOOK_FIELDS: [&str; 23] = [
            "appearance",
            "hue_source",
            "transparency",
            "glass_style",
            "panel_material",
            "now_playing_background",
            "style",
            "fluid_motion",
            "lyrics_scale",
            "lyrics_align",
            "show_translation",
            "show_romanization",
            "show_lyrics_bar",
            "lyrics_gradual",
            "lyrics_font",
            "lyrics_weight",
            "lyrics_colour",
            "word_by_word",
            "word_rise",
            "word_grow",
            "word_estimate",
            "navigation",
            "home_layout",
        ];
        const OTHER_FIELDS: [&str; 22] = [
            "app_icon",
            "reduce_effects",
            "crossfade",
            "replaygain_mode",
            "preamp_db",
            "eq",
            "output_device",
            "resume_on_launch",
            "watch_folders",
            "allow_community_plugins",
            "check_for_updates",
            "desktop_lyrics",
            "streaming_quality",
            "downloads",
            "mini_player",
            "radio_explore",
            "vinyl",
            "welcome_seen",
            "plugin_guide_seen",
            "opening_animation",
            "animations",
            "proxy",
        ];
        let fields = serde_json::to_value(Settings::default()).unwrap();
        for (field, _) in fields.as_object().unwrap() {
            assert!(
                LOOK_FIELDS.contains(&field.as_str()) || OTHER_FIELDS.contains(&field.as_str()),
                "{field} is neither a look nor another setting in trial.rs"
            );
        }
        // Each look field moves with copy_looks.
        let mut copied = Settings::default();
        copy_looks(&mut copied, &every_look());
        let copied = serde_json::to_value(copied).unwrap();
        let every = serde_json::to_value(every_look()).unwrap();
        for field in LOOK_FIELDS {
            assert_eq!(copied[field], every[field], "{field}");
        }
    }

    #[test]
    fn a_trial_back_at_the_saved_looks_is_empty() {
        let saved = Settings::default();
        let mut trial = Trial::new(&saved);
        trial.take_looks(&Settings {
            transparency: 0.7,
            ..saved.clone()
        });
        assert!(!trial.is_empty(&saved));
        trial.take_looks(&saved);
        assert!(trial.is_empty(&saved));
    }

    #[test]
    fn tried_values_are_kept_as_the_core_keeps_them() {
        let saved = Settings::default();
        let mut trial = Trial::new(&saved);
        trial.take_looks(&Settings {
            transparency: 7.0,
            ..saved.clone()
        });
        assert_eq!(trial.shown(&saved).transparency, 1.0);
        trial.take_looks(&Settings {
            transparency: f32::NAN,
            ..saved.clone()
        });
        assert_eq!(trial.shown(&saved).transparency, 0.5);
        // The old backdrop field still works, and wins when it is what changed.
        trial.take_looks(&Settings {
            style: BackdropStyle::Misty,
            ..trial.shown(&saved)
        });
        assert_eq!(
            trial.shown(&saved).now_playing_background,
            NowPlayingBackground::Misty
        );
    }

    /// Keep needs Pro for a tried Pro look, and only for one the trial
    /// changes: a saved glass style kept from a lapsed code needs nothing.
    #[test]
    fn which_trials_need_pro() {
        let free = Settings::default();
        let tried = |change: Settings, saved: &Settings| {
            let mut trial = Trial::new(saved);
            trial.take_looks(&change);
            (trial.tries_pro_look(saved), trial.unlocks(saved))
        };
        assert_eq!(
            tried(
                Settings {
                    appearance: AppearancePref::Dark,
                    ..free.clone()
                },
                &free
            ),
            (false, Unlocks::default())
        );
        assert_eq!(
            tried(
                Settings {
                    glass_style: GlassStyle::Deep,
                    ..free.clone()
                },
                &free
            ),
            (
                true,
                Unlocks {
                    glass_style: true,
                    ..Unlocks::default()
                }
            )
        );
        let fluid = Settings {
            now_playing_background: NowPlayingBackground::Fluid,
            ..free.clone()
        };
        assert_eq!(
            tried(fluid.clone(), &free),
            (
                true,
                Unlocks {
                    backdrop: true,
                    ..Unlocks::default()
                }
            )
        );
        // Kept from a lapsed code: Fluid and Smoked saved, a free change tried.
        let lapsed = Settings {
            glass_style: GlassStyle::Smoked,
            ..fluid.clone()
        };
        assert_eq!(
            tried(
                Settings {
                    appearance: AppearancePref::Light,
                    ..lapsed.clone()
                },
                &lapsed
            ),
            (false, Unlocks::default()),
            "what it leaves alone follows Pro"
        );
        // Back to free looks needs nothing, though it shows them.
        assert!(
            !tried(
                Settings {
                    glass_style: GlassStyle::Standard,
                    now_playing_background: NowPlayingBackground::Misty,
                    ..lapsed.clone()
                },
                &lapsed
            )
            .0
        );
        // Fluid's motion is Pro with Fluid, and shows it.
        assert_eq!(
            tried(
                Settings {
                    fluid_motion: FluidMotion::Calm,
                    ..lapsed.clone()
                },
                &lapsed
            ),
            (
                true,
                Unlocks {
                    backdrop: true,
                    ..Unlocks::default()
                }
            )
        );
        // The lyrics' size, font and words are free, their weight and colour are not.
        let lyrics = Settings {
            lyrics_scale: 1.4,
            lyrics_font: Some("Inter".into()),
            word_grow: false,
            ..free.clone()
        };
        assert_eq!(tried(lyrics.clone(), &free), (false, Unlocks::default()));
        let heavy = Settings {
            lyrics_weight: Some(LyricsWeight::Heavy),
            ..lyrics
        };
        let unlocked = Unlocks {
            lyrics_weight: true,
            ..Unlocks::default()
        };
        assert_eq!(tried(heavy.clone(), &free), (true, unlocked));
        assert_eq!(
            tried(free.clone(), &heavy),
            (false, unlocked),
            "back to the look's weight needs nothing"
        );
        // The plugin's settings are Customize's: Pro.
        let mut trial = Trial::new(&free);
        trial.plugin = Some(TriedPlugin {
            id: "org.x".into(),
            settings: serde_json::json!({ "corners": 1.5 }),
            look: None,
            choices: PluginChoices::default(),
        });
        assert!(trial.tries_pro_look(&free));
        assert_eq!(trial.changes(&free), vec![TrialChange::Plugin]);
        let snapshot = trial.snapshot(&free, false, 3);
        assert!(snapshot.active && snapshot.needs_pro && !snapshot.keeping);
        assert_eq!(snapshot.plugin.as_deref(), Some("org.x"));
        assert_eq!(
            snapshot.plugin_settings_json.as_deref(),
            Some(r#"{"corners":1.5}"#)
        );
        trial.keeping = true;
        assert!(trial.snapshot(&free, false, 4).keeping);
        let with_pro = trial.snapshot(&free, true, 5);
        assert!(!with_pro.needs_pro && !with_pro.keeping, "Pro needs nothing more");
    }
}
