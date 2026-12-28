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

/// The size of lyrics on Now Playing (sizes multiply by the `lyrics.scale-*`
/// tokens).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LyricsSize {
    Small,
    #[default]
    Medium,
    Large,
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
    pub lyrics_size: LyricsSize,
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
            lyrics_size: LyricsSize::Medium,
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
        }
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
