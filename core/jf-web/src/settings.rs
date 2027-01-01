//! Jellyfesh Web's settings: the part of the core's `Settings` a browser
//! player uses, with the same names, defaults and `serde` shapes (a test
//! compares them with `jf_core::Settings`), plus one of its own: the
//! interface language. Settings saved before v0.0.8 kept the streaming
//! quality as `quality` (`"Lossless"`…); they read as `streaming_quality`.
//! From v0.1.0 Settings › Downloads is here too (ADR-0034 §4), from v0.1.1
//! Radio's Explore (ADR-0040) and whether the welcome guide has been seen
//! (ADR-0042), and from v0.1.2 the opening animation, the plugin guide, the
//! mini player's layouts, the page layouts and Gradual Change (ADR-0047 to
//! 0051).

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::quality::StreamingQuality;
use crate::rules::{CrossfadeSettings, EqSettings, ReplayGainMode};

/// Light, dark, or following the system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppearancePref {
    #[default]
    System,
    Light,
    Dark,
}

/// The Now Playing backdrop: the baked artwork, the cover itself blurred (v0.0.10, ADR-0029 §6),
/// or Misty's own field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackdropStyle {
    #[default]
    Artwork,
    BlurredCover,
    Misty,
    /// The Fluid backdrop (ADR-0039, Jellyfesh Pro): Artwork while Pro is off.
    Fluid,
}

/// Settings › Appearance › Panel Material (Misty 1.2 MAT-05): menus and popovers on solid Cloud,
/// or on a frosted fill (`jf_tokens::panel::FROSTED_ALPHA`) over Veil's blur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PanelMaterial {
    #[default]
    Solid,
    Frosted,
}

/// Where the theme hue comes from.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum HueSource {
    /// The current track's artwork (the fallback hue without one).
    #[default]
    Artwork,
    /// One fixed hue in degrees.
    Fixed { hue: f32 },
}

/// How much the page moves (Settings › Appearance › Animations; ADR-0056).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Animations {
    #[default]
    Lively,
    Calm,
    Off,
}

/// The smallest and the largest lyrics, and the steps between them.
pub const LYRICS_SCALE_MIN: f32 = 0.6;
pub const LYRICS_SCALE_MAX: f32 = 2.0;
pub const LYRICS_SCALE_STEP: f32 = 0.05;

/// How heavy the lyrics are (ADR-0059), as the core's settings have it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LyricsWeight {
    Regular,
    Medium,
    Semibold,
    Bold,
    Heavy,
}

impl From<LyricsWeight> for jf_plugin_model::LyricsWeight {
    fn from(weight: LyricsWeight) -> Self {
        match weight {
            LyricsWeight::Regular => jf_plugin_model::LyricsWeight::Regular,
            LyricsWeight::Medium => jf_plugin_model::LyricsWeight::Medium,
            LyricsWeight::Semibold => jf_plugin_model::LyricsWeight::Semibold,
            LyricsWeight::Bold => jf_plugin_model::LyricsWeight::Bold,
            LyricsWeight::Heavy => jf_plugin_model::LyricsWeight::Heavy,
        }
    }
}

/// The colour of the words already sung (ADR-0059), as the core's settings
/// have it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LyricsColour {
    Artwork,
    Accent,
    /// `0xRRGGBB`.
    Custom {
        rgb: u32,
    },
}

impl From<LyricsColour> for jf_plugin_model::Highlight {
    fn from(colour: LyricsColour) -> Self {
        match colour {
            LyricsColour::Artwork => jf_plugin_model::Highlight::Artwork,
            LyricsColour::Accent => jf_plugin_model::Highlight::Accent,
            LyricsColour::Custom { rgb } => jf_plugin_model::Highlight::Custom(rgb),
        }
    }
}

/// Reads `lyrics_scale`: a number, or one of the three sizes of before v0.2.0.
fn lyrics_scale<'de, D: serde::Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Saved {
        Scale(f32),
        Size(String),
    }
    Ok(match Saved::deserialize(d)? {
        Saved::Scale(scale) => scale,
        Saved::Size(size) => match size.as_str() {
            "small" => jf_tokens::lyrics::SCALE_SMALL,
            "large" => jf_tokens::lyrics::SCALE_LARGE,
            _ => 1.0,
        },
    })
}

/// How lyrics lines line up on Now Playing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LyricsAlign {
    #[default]
    Start,
    Center,
}

/// Where the places are in a wide window (Settings › Appearance › Layout;
/// ADR-0050): the panel at the side, a bar at the top with the places and the
/// search field, or a narrow strip of icons at the side. Narrow windows keep
/// their tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Navigation {
    #[default]
    Sidebar,
    TopBar,
    Rail,
}

/// How Home is laid out (ADR-0050): shelves of covers, or every section as
/// columns of small rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HomeLayout {
    #[default]
    Shelves,
    Compact,
}

/// Settings › Appearance › Mini Player (ADR-0026 §4, ADR-0049), as the core
/// keeps them. The web shows Show Lyrics Line, Layout and Size: a
/// picture-in-picture window has the browser's own corners, always stays on
/// top, closes with the page and cannot be moved by it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MiniPlayerSettings {
    pub keep_on_top: bool,
    pub open_when_window_closed: bool,
    /// The lyrics bar's current line in the mini player. On by default.
    pub show_lyrics_line: bool,
    pub android_pip: bool,
    pub layout: jf_window::Layout,
    pub shape: jf_window::Shape,
    pub size: jf_window::Size,
    /// The dragged size, read with Custom.
    pub width: u32,
    pub height: u32,
    /// Hide at the Screen's Edge (Jellyfesh Pro).
    pub hide_at_edge: bool,
}

impl Default for MiniPlayerSettings {
    fn default() -> Self {
        MiniPlayerSettings {
            keep_on_top: true,
            open_when_window_closed: false,
            show_lyrics_line: true,
            android_pip: false,
            layout: jf_window::Layout::Card,
            shape: jf_window::Shape::Rounded,
            size: jf_window::Size::Medium,
            width: 340,
            height: 122,
            hide_at_edge: true,
        }
    }
}

impl MiniPlayerSettings {
    /// The dragged size within what the layout can have, as the core keeps it.
    fn normalized(mut self) -> Self {
        if self.size == jf_window::Size::Custom {
            let (width, height) = jf_window::fit(self.layout, self.width as f32, self.height as f32);
            (self.width, self.height) = (width as u32, height as u32);
        }
        self
    }

    /// The window they give, with the look's corners and text size (the core's
    /// `MiniPlayerSettings::window`).
    pub(crate) fn window(&self, corner_scale: f32, text_scale: f32, pro: bool) -> jf_window::MiniWindow {
        jf_window::mini_window(&jf_window::MiniWindowInputs {
            layout: self.layout,
            shape: self.shape,
            size: self.size,
            width: self.width as f32,
            height: self.height as f32,
            lyrics: self.show_lyrics_line,
            hide_at_edge: self.hide_at_edge && pro,
            corner_scale,
            text_scale,
        })
    }
}

/// The tags Jellyfesh writes into downloads (ADR-0034 §3), as the core keeps
/// them (`jf_core::DownloadTags`): all on by default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DownloadTags {
    pub title: bool,
    pub artist: bool,
    pub album: bool,
    pub album_artist: bool,
    pub track: bool,
    pub disc: bool,
    pub year: bool,
    pub genre: bool,
    pub cover: bool,
    pub lyrics: bool,
}

impl DownloadTags {
    /// No tag.
    pub const NONE: DownloadTags = DownloadTags {
        title: false,
        artist: false,
        album: false,
        album_artist: false,
        track: false,
        disc: false,
        year: false,
        genre: false,
        cover: false,
        lyrics: false,
    };

    /// Whether any tag is checked.
    pub fn any(&self) -> bool {
        *self != DownloadTags::NONE
    }
}

impl Default for DownloadTags {
    fn default() -> Self {
        DownloadTags {
            title: true,
            artist: true,
            album: true,
            album_artist: true,
            track: true,
            disc: true,
            year: true,
            genre: true,
            cover: true,
            lyrics: true,
        }
    }
}

/// Settings › Downloads in Jellyfesh Web (ADR-0034 §4): the core's
/// `DownloadSettings` without what a browser has no use for. The folder is
/// kept apart (a handle in IndexedDB); there is no quality, queue or network
/// setting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WebDownloadSettings {
    /// File Names; a blank one is saved as the default.
    pub name_template: String,
    /// Add Missing Tags: Jellyfesh Web saves originals, which stay byte for
    /// byte unless this is on.
    pub add_missing_tags: bool,
    pub tags: DownloadTags,
    pub save_lrc_files: bool,
    pub save_cover_image: bool,
    /// Ask Each Time (ADR-0041): Download opens the Download sheet first. On
    /// by default, as in the core, and for settings kept before it.
    pub ask_each_time: bool,
}

impl Default for WebDownloadSettings {
    fn default() -> Self {
        WebDownloadSettings {
            name_template: jf_plugin_model::filenames::DEFAULT_TEMPLATE.to_owned(),
            add_missing_tags: false,
            tags: DownloadTags::default(),
            save_lrc_files: false,
            save_cover_image: false,
            ask_each_time: true,
        }
    }
}

/// The settings. Missing fields load as their defaults.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WebSettings {
    pub appearance: AppearancePref,
    pub style: BackdropStyle,
    /// Settings › Appearance › Transparency › Panel Material.
    pub panel_material: PanelMaterial,
    /// Settings › Appearance › Transparency › Glass Style (ADR-0039, Jellyfesh Pro), as the
    /// core's `Settings::glass_style`.
    pub glass_style: jf_palette::GlassStyle,
    /// Settings › Appearance › Now Playing Backdrop › Fluid Motion (ADR-0039).
    pub fluid_motion: jf_palette::FluidMotion,
    pub hue_source: HueSource,
    /// Fewer translucent layers and shorter motion, beyond the system setting.
    pub reduce_effects: bool,
    /// How see-through glass is, from 0 (solid) to 1 (clearest); 0.5 keeps
    /// the tokens' own alphas (`jf_palette::glass_alpha`).
    pub transparency: f32,
    /// Lyrics Size (ADR-0059): Now Playing's line, translation and romanization
    /// sizes multiply by it. 0.6 to 2.0 in steps of 0.05; 1 by default.
    #[serde(alias = "lyrics_size", deserialize_with = "lyrics_scale")]
    pub lyrics_scale: f32,
    pub lyrics_align: LyricsAlign,
    pub show_translation: bool,
    pub show_romanization: bool,
    pub crossfade: CrossfadeSettings,
    pub replaygain_mode: ReplayGainMode,
    pub preamp_db: f32,
    pub eq: EqSettings,
    /// Start playing the restored queue when the page opens.
    pub resume_on_launch: bool,
    /// Streaming Quality (ADR-0026 §1): `Auto` by default.
    pub streaming_quality: StreamingQuality,
    /// The interface language (`en`, `zh-Hans`, `zh-Hant`, `ja`); `None`
    /// follows the browser (web only).
    pub language: Option<String>,
    /// Show Lyrics Bar (Settings › Appearance › Lyrics): the one-line lyrics
    /// bar under the player. On by default, as in the core.
    pub show_lyrics_bar: bool,
    /// Desktop Lyrics (Settings › Appearance › Lyrics): the current line in a
    /// window of its own above other apps. On the web that window is a
    /// Document Picture-in-Picture window, where the browser offers one. Off
    /// by default, as in the core.
    pub desktop_lyrics: bool,
    /// Settings › Appearance › Mini Player.
    pub mini_player: MiniPlayerSettings,
    /// Settings › Downloads (ADR-0034 §4).
    pub downloads: WebDownloadSettings,
    /// Settings › Playback › Radio › Explore (ADR-0040): how far Radio
    /// reaches from the liked songs; Balanced by default, as in the core.
    pub radio_explore: jf_radio::Explore,
    /// Vinyl (Now Playing's vinyl button; ADR-0038 §4): the artwork as a turning record. Part
    /// of Customize: the look shows it only while Pro is active (`look::resolve`). Off by
    /// default, as in the core.
    pub vinyl: bool,
    /// The welcome guide has been seen (ADR-0042), as in the core: shown
    /// when the page opens while this is off, on once the person closes it.
    /// Off by default, also for settings saved before v0.1.1.
    pub welcome_seen: bool,
    /// The plugin guide has been seen (ADR-0048), as in the core: shown once
    /// after the welcome guide. Off by default, also for settings saved
    /// before v0.1.2.
    pub plugin_guide_seen: bool,
    /// Opening Animation (ADR-0047): the icon draws itself over the page while
    /// it loads. On by default, as in the core.
    pub opening_animation: bool,
    /// Settings › Appearance › Layout › Navigation.
    pub navigation: Navigation,
    /// Settings › Appearance › Layout › Home.
    pub home_layout: HomeLayout,
    /// Settings › Appearance › Lyrics › Gradual Change (ADR-0051). On by
    /// default, as in the core.
    pub lyrics_gradual: bool,
    /// The lyrics' font (ADR-0059): `system`, `rounded`, `serif`, `mono` or a
    /// family's name; `None` is the page's own.
    pub lyrics_font: Option<String>,
    /// How heavy the lyrics are (Jellyfesh Pro); `None` leaves it to the look.
    pub lyrics_weight: Option<LyricsWeight>,
    /// The colour of the words already sung (Jellyfesh Pro); `None` leaves it
    /// to the look.
    pub lyrics_colour: Option<LyricsColour>,
    /// Word by Word: a word lights as it is sung. On by default.
    pub word_by_word: bool,
    /// Words Rise: a word goes up a little as it is sung. On by default.
    pub word_rise: bool,
    /// Long Notes Grow: a word that is held swells letter by letter. On by
    /// default.
    pub word_grow: bool,
    /// Estimate the Words of lyrics with times for lines only
    /// ([`crate::lyrics::estimated`]). Off by default.
    pub word_estimate: bool,
    /// Animations (ADR-0056). Lively by default.
    pub animations: Animations,
}

impl Default for WebSettings {
    fn default() -> Self {
        WebSettings {
            appearance: AppearancePref::System,
            style: BackdropStyle::Artwork,
            panel_material: PanelMaterial::Solid,
            glass_style: jf_palette::GlassStyle::Standard,
            fluid_motion: jf_palette::FluidMotion::Flowing,
            hue_source: HueSource::Artwork,
            reduce_effects: false,
            transparency: 0.5,
            lyrics_scale: 1.0,
            lyrics_align: LyricsAlign::Start,
            show_translation: true,
            show_romanization: true,
            crossfade: CrossfadeSettings::default(),
            replaygain_mode: ReplayGainMode::Off,
            preamp_db: 0.0,
            eq: EqSettings::flat(),
            resume_on_launch: false,
            streaming_quality: StreamingQuality::Auto,
            language: None,
            show_lyrics_bar: true,
            desktop_lyrics: false,
            mini_player: MiniPlayerSettings::default(),
            downloads: WebDownloadSettings::default(),
            radio_explore: jf_radio::Explore::Balanced,
            vinyl: false,
            welcome_seen: false,
            plugin_guide_seen: false,
            opening_animation: true,
            navigation: Navigation::Sidebar,
            home_layout: HomeLayout::Shelves,
            lyrics_gradual: true,
            lyrics_font: None,
            lyrics_weight: None,
            lyrics_colour: None,
            word_by_word: true,
            word_rise: true,
            word_grow: true,
            word_estimate: false,
            animations: Animations::Lively,
        }
    }
}

/// What a person chose for the lyrics in Customize before v0.2.0 (its stored
/// settings): the weight and the colour are the page's own now (ADR-0059 §2). The
/// page asks once, before Customize's new version drops them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct LyricsFromCustomize {
    pub lyrics_weight: Option<LyricsWeight>,
    pub lyrics_colour: Option<LyricsColour>,
}

/// Reads [`LyricsFromCustomize`] from Customize's stored settings.
pub fn lyrics_from_customize(stored: &Value) -> LyricsFromCustomize {
    let text = |key: &str| stored.get(key).and_then(Value::as_str);
    LyricsFromCustomize {
        lyrics_weight: match text("lyrics_weight") {
            Some("regular") => Some(LyricsWeight::Regular),
            Some("medium") => Some(LyricsWeight::Medium),
            Some("semibold") => Some(LyricsWeight::Semibold),
            Some("heavy") => Some(LyricsWeight::Heavy),
            // Bold is what the lyrics are without a choice.
            _ => None,
        },
        lyrics_colour: match text("highlight") {
            Some("accent") => Some(LyricsColour::Accent),
            Some("custom") => text("highlight_colour")
                .filter(|hex| jf_plugin_model::schema::is_color(hex))
                .and_then(|hex| u32::from_str_radix(&hex[1..], 16).ok())
                .map(|rgb| LyricsColour::Custom { rgb }),
            _ => None,
        },
    }
}

impl WebSettings {
    /// Settings as the page kept them, from any version: the `quality` of
    /// earlier versions becomes `streaming_quality`.
    pub fn from_json(text: &str) -> serde_json::Result<WebSettings> {
        let mut value: Value = serde_json::from_str(text)?;
        if let Value::Object(fields) = &mut value
            && !fields.contains_key("streaming_quality")
            && let Some(Value::String(old)) = fields.remove("quality")
        {
            let level = match old.as_str() {
                "Lossless" => Some("lossless"),
                "High" => Some("high"),
                "Normal" => Some("normal"),
                "Low" => Some("low"),
                _ => None,
            };
            if let Some(level) = level {
                fields.insert("streaming_quality".into(), Value::String(level.into()));
            }
        }
        serde_json::from_value(value)
    }

    /// The settings as the core stores them: the preamp within ±15 dB, the
    /// crossfade within 1–12 s, a known language or none.
    pub fn normalized(mut self) -> Self {
        self.preamp_db = if self.preamp_db.is_finite() {
            self.preamp_db.clamp(-15.0, 15.0)
        } else {
            0.0
        };
        self.crossfade = self.crossfade.clamped();
        self.transparency = if self.transparency.is_finite() {
            self.transparency.clamp(0.0, 1.0)
        } else {
            0.5
        };
        if let HueSource::Fixed { hue } = &mut self.hue_source {
            *hue = if hue.is_finite() {
                hue.rem_euclid(360.0)
            } else {
                0.0
            };
        }
        if !matches!(
            self.language.as_deref(),
            None | Some("en" | "zh-Hans" | "zh-Hant" | "ja")
        ) {
            self.language = None;
        }
        if self.downloads.name_template.trim().is_empty() {
            self.downloads.name_template = jf_plugin_model::filenames::DEFAULT_TEMPLATE.to_owned();
        }
        self.mini_player = self.mini_player.normalized();
        self.lyrics_in_range()
    }

    /// The lyrics' settings as the core keeps them: the size on a step within
    /// its range, a font that can be one, a colour of 24 bits.
    pub(crate) fn lyrics_in_range(mut self) -> Self {
        self.lyrics_scale = if self.lyrics_scale.is_finite() {
            let steps = (self.lyrics_scale / LYRICS_SCALE_STEP).round();
            ((steps * LYRICS_SCALE_STEP * 100.0).round() / 100.0).clamp(LYRICS_SCALE_MIN, LYRICS_SCALE_MAX)
        } else {
            1.0
        };
        self.lyrics_font = self
            .lyrics_font
            .as_deref()
            .and_then(jf_plugin_model::schema::font_name)
            .map(str::to_owned);
        if let Some(LyricsColour::Custom { rgb }) = &mut self.lyrics_colour {
            *rgb &= 0x00FF_FFFF;
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_partial_settings_and_normalizes() {
        let s: WebSettings = serde_json::from_str(r#"{"style": "misty", "preamp_db": 40}"#).unwrap();
        assert_eq!(s.style, BackdropStyle::Misty);
        let s = s.normalized();
        assert_eq!(s.preamp_db, 15.0);
        assert_eq!(s.streaming_quality, StreamingQuality::Auto);
        let fixed = WebSettings {
            hue_source: HueSource::Fixed { hue: -30.0 },
            language: Some("xx".into()),
            ..WebSettings::default()
        }
        .normalized();
        assert_eq!(fixed.hue_source, HueSource::Fixed { hue: 330.0 });
        assert_eq!(fixed.language, None);
    }

    #[test]
    fn downloads_load_field_by_field_and_a_blank_name_is_the_default() {
        let s: WebSettings = serde_json::from_str(
            r#"{"downloads": {"save_cover_image": true, "tags": {"genre": false}, "name_template": " "}}"#,
        )
        .unwrap();
        assert!(s.downloads.save_cover_image && !s.downloads.save_lrc_files);
        assert!(!s.downloads.tags.genre && s.downloads.tags.lyrics && s.downloads.tags.any());
        assert!(
            !s.downloads.add_missing_tags,
            "originals stay as they are by default"
        );
        assert!(
            s.downloads.ask_each_time,
            "kept before v0.1.1: Ask Each Time on (ADR-0041)"
        );
        let quiet: WebSettings = serde_json::from_str(r#"{"downloads": {"ask_each_time": false}}"#).unwrap();
        assert!(!quiet.downloads.ask_each_time);
        let s = s.normalized();
        assert_eq!(
            s.downloads.name_template,
            "{album_artist}/{album}/{track} {title}"
        );
        let before: WebSettings = serde_json::from_str(r#"{"style": "misty"}"#).unwrap();
        assert_eq!(
            before.downloads,
            WebDownloadSettings::default(),
            "saved before v0.1.0"
        );
        assert!(!DownloadTags::NONE.any());
    }

    #[test]
    fn settings_saved_before_the_lyrics_bar_take_its_defaults() {
        let s: WebSettings = serde_json::from_str(r#"{"show_translation": false}"#).unwrap();
        assert!(!s.show_translation, "saved fields keep their values");
        assert!(s.show_lyrics_bar);
        assert!(!s.desktop_lyrics);
        let s: WebSettings =
            serde_json::from_str(r#"{"show_lyrics_bar": false, "desktop_lyrics": true}"#).unwrap();
        assert!(!s.show_lyrics_bar);
        assert!(s.desktop_lyrics);
    }

    #[test]
    fn the_old_quality_setting_becomes_streaming_quality() {
        let old = WebSettings::from_json(r#"{"quality": "High", "style": "misty"}"#).unwrap();
        assert_eq!(old.streaming_quality, StreamingQuality::High);
        assert_eq!(old.style, BackdropStyle::Misty);
        let both = WebSettings::from_json(r#"{"quality": "Low", "streaming_quality": "normal"}"#).unwrap();
        assert_eq!(
            both.streaming_quality,
            StreamingQuality::Normal,
            "the new one wins"
        );
        let none = WebSettings::from_json("{}").unwrap();
        assert_eq!(none.streaming_quality, StreamingQuality::Auto);
        assert_eq!(none.mini_player, MiniPlayerSettings::default());
        assert!(none.mini_player.show_lyrics_line);
        let saved = serde_json::to_value(&old).unwrap();
        assert!(saved.get("quality").is_none(), "only the new name is written");
    }

    #[test]
    fn settings_saved_before_the_welcome_guide_have_not_seen_it() {
        let before = WebSettings::from_json(r#"{"style": "misty"}"#).unwrap();
        assert!(!before.welcome_seen);
        let seen = WebSettings::from_json(r#"{"welcome_seen": true}"#)
            .unwrap()
            .normalized();
        assert!(seen.welcome_seen, "normalizing keeps it");
        assert_eq!(serde_json::to_value(&seen).unwrap()["welcome_seen"], true);
    }

    #[test]
    fn settings_saved_before_v0_1_2_take_its_defaults() {
        let before =
            WebSettings::from_json(r#"{"style": "misty", "mini_player": {"show_lyrics_line": false}}"#)
                .unwrap()
                .normalized();
        assert!(before.opening_animation && before.lyrics_gradual && !before.plugin_guide_seen);
        assert_eq!(
            (before.navigation, before.home_layout),
            (Navigation::Sidebar, HomeLayout::Shelves)
        );
        assert_eq!(
            before.mini_player,
            MiniPlayerSettings {
                show_lyrics_line: false,
                ..MiniPlayerSettings::default()
            }
        );
        let chosen = WebSettings::from_json(
            r#"{"navigation": "top_bar", "home_layout": "compact", "lyrics_gradual": false,
                "mini_player": {"layout": "bar", "size": "custom", "width": 100, "height": 300}}"#,
        )
        .unwrap()
        .normalized();
        assert_eq!(
            (chosen.navigation, chosen.home_layout),
            (Navigation::TopBar, HomeLayout::Compact)
        );
        assert_eq!(
            (chosen.mini_player.width, chosen.mini_player.height),
            (260, 52),
            "a dragged size is one the layout can have"
        );
    }

    #[test]
    fn blurred_cover_and_the_panel_material_are_settings_too() {
        let s: WebSettings =
            serde_json::from_str(r#"{"style": "blurred_cover", "panel_material": "frosted"}"#).unwrap();
        assert_eq!(s.style, BackdropStyle::BlurredCover);
        assert_eq!(s.panel_material, PanelMaterial::Frosted);
        let before: WebSettings = serde_json::from_str(r#"{"style": "artwork"}"#).unwrap();
        assert_eq!(
            before.panel_material,
            PanelMaterial::Solid,
            "settings saved before take the default"
        );
        let json = serde_json::to_value(WebSettings::default()).unwrap();
        assert_eq!(json["style"], "artwork");
        assert_eq!(json["panel_material"], "solid");
    }

    #[test]
    fn glass_styles_and_the_fluid_backdrop_are_settings() {
        let s: WebSettings =
            serde_json::from_str(r#"{"style": "fluid", "glass_style": "milky", "fluid_motion": "calm"}"#)
                .unwrap();
        assert_eq!(s.style, BackdropStyle::Fluid);
        assert_eq!(s.glass_style, jf_palette::GlassStyle::Milky);
        assert_eq!(s.fluid_motion, jf_palette::FluidMotion::Calm);
        let before: WebSettings = serde_json::from_str(r#"{"style": "misty"}"#).unwrap();
        assert_eq!(before.glass_style, jf_palette::GlassStyle::Standard);
        assert_eq!(before.fluid_motion, jf_palette::FluidMotion::Flowing);
        let json = serde_json::to_value(WebSettings::default()).unwrap();
        assert_eq!(
            (json["glass_style"].as_str(), json["fluid_motion"].as_str()),
            (Some("standard"), Some("flowing"))
        );
    }
}
