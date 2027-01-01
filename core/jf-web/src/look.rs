//! The look (ADR-0020 §2), resolved as the core resolves it (`jf-core/src/look.rs`, the
//! reference): the active appearance plugin's look, checked by `jf_plugin_model::sanitize::look`,
//! with the Luminous defaults for everything it leaves out; the defaults alone without one, or
//! while Pro is off. From v0.1.1 (ADR-0039) also the font family the plugin's font setting
//! names, and the glass style and Now Playing backdrop the settings choose, which need Pro; and
//! the vinyl record (ADR-0038 §4), which needs Pro but no plugin; and the mini player's window
//! (ADR-0049); and the page's shortcut keys (ADR-0052), its own or the ones the plugin's settings
//! choose; and the lyrics' own font, weight and colour (the last two Pro), which the settings
//! choose (ADR-0059). Lyrics have no glow (ADR-0038 §1). While looks are tried (ADR-0046), the tried
//! glass style and backdrop show without Pro. The page applies the resolved values.

use jf_palette::{FluidMotion, FluidSpec, GlassRecipe, GlassStyle};
use jf_plugin_model::shortcuts::{self, ChosenShortcuts, Platform, Shortcut};
use jf_plugin_model::{
    Density, Highlight, HomeSection, Look, LyricsWeight, MiniPlayerStyle, NowPlayingLayout, Place, Typeface,
};
use serde::{Deserialize, Serialize};

use crate::settings::{self, BackdropStyle, MiniPlayerSettings};

/// What the look is made from besides the plugin's answer: the page's settings and Pro.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct LookInputs {
    /// The family the plugin's font setting names ([`font_family`]).
    pub font_family: Option<String>,
    /// The keys its shortcut settings choose ([`crate::shortcuts::chosen`]).
    pub shortcuts: ChosenShortcuts,
    /// The page runs on a Mac, whose keys are its own.
    pub mac: bool,
    /// Settings › Appearance › Transparency › Glass Style.
    pub glass_style: GlassStyle,
    /// Settings › Appearance › Now Playing Backdrop.
    pub backdrop: BackdropStyle,
    /// Fluid Motion.
    pub fluid_motion: FluidMotion,
    /// Vinyl (Now Playing's button, ADR-0038 §4): the turning record, shown while Pro is active.
    pub vinyl: bool,
    /// Settings › Appearance › Mini Player.
    pub mini_player: MiniPlayerSettings,
    /// The lyrics' font, as `WebSettings::lyrics_font` has it.
    pub lyrics_font: Option<String>,
    /// The lyrics' weight (Pro).
    pub lyrics_weight: Option<settings::LyricsWeight>,
    /// The colour of the words already sung (Pro).
    pub lyrics_colour: Option<settings::LyricsColour>,
    /// Jellyfesh Pro is active.
    pub pro: bool,
    /// What a trial shows without Pro because it tries it (ADR-0046).
    pub unlocks: crate::trial::Unlocks,
}

/// The look, every value resolved (the core's `LookSnapshot`, without its version).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LookSnapshot {
    /// Radii × this (0–2).
    pub corner_scale: f32,
    /// Glass alpha and blur × this (0–1).
    pub glass: f32,
    /// The aurora field's strength (0–1).
    pub aurora: f32,
    pub typeface: Typeface,
    /// Every type size × this (0.85–1.30).
    pub text_scale: f32,
    pub density: Density,
    pub lyrics_weight: LyricsWeight,
    pub lyrics_highlight: Highlight,
    /// The places shown, in order (Settings is never listed, always shown).
    pub sidebar: Vec<Place>,
    /// Home's sections, in order.
    pub home: Vec<HomeSection>,
    pub now_playing: NowPlayingLayout,
    pub mini_player: MiniPlayerStyle,
    /// An appearance plugin sets the look (Pro active).
    pub customized: bool,
    /// That plugin.
    pub plugin: Option<String>,
    /// The font for the whole page: a family the plugin's font setting names, or `None` for
    /// `typeface`.
    pub font_family: Option<String>,
    /// The glass style to draw (Standard while Pro is off).
    pub glass_style: GlassStyle,
    /// How it draws the grades.
    pub glass_recipe: GlassRecipe,
    /// The Now Playing backdrop to draw (Fluid reads as Artwork while Pro is off).
    pub backdrop: BackdropStyle,
    /// While `backdrop` is Fluid: how its glows move.
    pub fluid: Option<FluidSpec>,
    /// Now Playing's artwork as a turning record: the Vinyl setting while Pro is active.
    pub vinyl: bool,
    /// The mini player's window (ADR-0049): the settings' layout, shape and size with this look's
    /// corners and text size.
    pub mini_window: jf_window::MiniWindow,
    /// The page's shortcut keys (ADR-0052): every command it has, in the order to list them, with
    /// the keys it has now.
    pub shortcuts: Vec<Shortcut>,
    /// The lyrics' typeface (ADR-0059): what the settings name, else the page's. For everyone.
    pub lyrics_typeface: Typeface,
    /// The lyrics' font family, the same way; `None` draws `lyrics_typeface`.
    pub lyrics_font_family: Option<String>,
}

impl LookSnapshot {
    /// The Luminous defaults (the core's `LookSnapshot::defaults`), with the keys of a page that
    /// is not on a Mac.
    pub fn defaults() -> LookSnapshot {
        LookSnapshot {
            corner_scale: 1.0,
            glass: 1.0,
            aurora: jf_tokens::field::AURORA_STRENGTH,
            typeface: Typeface::System,
            text_scale: 1.0,
            density: Density::Standard,
            lyrics_weight: LyricsWeight::Bold,
            lyrics_highlight: Highlight::Artwork,
            sidebar: Place::ALL.to_vec(),
            home: HomeSection::DEFAULT.to_vec(),
            now_playing: NowPlayingLayout::Stage,
            mini_player: MiniPlayerStyle::Bar,
            customized: false,
            plugin: None,
            font_family: None,
            glass_style: GlassStyle::Standard,
            glass_recipe: jf_palette::glass_recipe(GlassStyle::Standard),
            backdrop: BackdropStyle::Artwork,
            fluid: None,
            vinyl: false,
            mini_window: MiniPlayerSettings::default().window(1.0, 1.0, false),
            shortcuts: shortcuts::resolve(Platform::Web, &ChosenShortcuts::default()),
            lyrics_typeface: Typeface::System,
            lyrics_font_family: None,
        }
    }
}

/// The family an appearance plugin's font setting names (`format: font`, plugin API 1.6): its
/// schema as the package wrote it and its settings.
pub fn font_family(schema: &str, settings: &serde_json::Value) -> Option<String> {
    let schema =
        jf_plugin_model::schema::SettingsSchema::parse_with(schema, jf_plugin_model::schema::Profile::LATEST)
            .ok()?;
    schema.font_family(settings)
}

/// The look from `plugin` (checked here as the host checks it), or the defaults without one,
/// with the settings' glass style, backdrop and vinyl record (Pro) and the plugin's font family and
/// shortcut keys.
pub fn resolve(look: Option<Look>, plugin: Option<&str>, inputs: &LookInputs) -> LookSnapshot {
    let glass_style = if inputs.pro || inputs.unlocks.glass_style {
        inputs.glass_style
    } else {
        GlassStyle::Standard
    };
    let backdrop = match inputs.backdrop {
        BackdropStyle::Fluid if !(inputs.pro || inputs.unlocks.backdrop) => BackdropStyle::Artwork,
        chosen => chosen,
    };
    let defaults = LookSnapshot {
        glass_style,
        glass_recipe: jf_palette::glass_recipe(glass_style),
        backdrop,
        fluid: (backdrop == BackdropStyle::Fluid).then(|| jf_palette::fluid_spec(inputs.fluid_motion)),
        vinyl: inputs.vinyl && inputs.pro,
        mini_window: inputs.mini_player.window(1.0, 1.0, inputs.pro),
        shortcuts: shortcuts::resolve(Platform::web(inputs.mac), &ChosenShortcuts::default()),
        ..LookSnapshot::defaults()
    };
    let (Some(look), Some(plugin)) = (look, plugin) else {
        return with_lyrics(defaults, inputs);
    };
    let look = jf_plugin_model::sanitize::look(look);
    let corner_scale = look.corner_scale.unwrap_or(defaults.corner_scale);
    let text_scale = look.text_scale.unwrap_or(defaults.text_scale);
    let resolved = LookSnapshot {
        corner_scale,
        glass: look.glass.unwrap_or(defaults.glass),
        aurora: look.aurora.unwrap_or(defaults.aurora),
        typeface: look.typeface.unwrap_or(defaults.typeface),
        text_scale,
        density: look.density.unwrap_or(defaults.density),
        lyrics_weight: look.lyrics_weight.unwrap_or(defaults.lyrics_weight),
        lyrics_highlight: look.lyrics_highlight.unwrap_or(defaults.lyrics_highlight),
        sidebar: look.sidebar.unwrap_or(defaults.sidebar),
        home: look.home.unwrap_or(defaults.home),
        now_playing: look.now_playing.unwrap_or(defaults.now_playing),
        mini_player: look.mini_player.unwrap_or(defaults.mini_player),
        customized: true,
        plugin: Some(plugin.to_owned()),
        font_family: inputs
            .font_family
            .as_deref()
            .and_then(jf_plugin_model::schema::font_name)
            .map(str::to_owned),
        mini_window: inputs.mini_player.window(corner_scale, text_scale, inputs.pro),
        shortcuts: shortcuts::resolve(Platform::web(inputs.mac), &inputs.shortcuts),
        ..defaults
    };
    with_lyrics(resolved, inputs)
}

/// `look` with what the settings say of the lyrics (ADR-0059): their font, and while Pro is active
/// or they are being tried their weight and colour.
fn with_lyrics(mut look: LookSnapshot, inputs: &LookInputs) -> LookSnapshot {
    (look.lyrics_typeface, look.lyrics_font_family) = match inputs.lyrics_font.as_deref() {
        None => (look.typeface, look.font_family.clone()),
        Some("system") => (Typeface::System, None),
        Some("rounded") => (Typeface::Rounded, None),
        Some("serif") => (Typeface::Serif, None),
        Some("mono") => (Typeface::Mono, None),
        Some(family) => (Typeface::System, Some(family.to_owned())),
    };
    if let Some(weight) = inputs.lyrics_weight
        && (inputs.pro || inputs.unlocks.lyrics_weight)
    {
        look.lyrics_weight = weight.into();
    }
    if let Some(colour) = inputs.lyrics_colour
        && (inputs.pro || inputs.unlocks.lyrics_colour)
    {
        look.lyrics_highlight = colour.into();
    }
    look
}

/// Spacing × this for a density (docs/core-api.md "The look").
pub fn density_scale(density: Density) -> f32 {
    match density {
        Density::Compact => 0.8,
        Density::Standard => 1.0,
        Density::Roomy => 1.2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_fill_what_the_plugin_leaves_out() {
        // As jf-core's look test.
        let look = Look {
            corner_scale: Some(1.5),
            typeface: Some(Typeface::Serif),
            sidebar: Some(vec![Place::Songs, Place::Home]),
            lyrics_highlight: Some(Highlight::Custom(0x00ff_8800)),
            ..Look::default()
        };
        let resolved = resolve(Some(look), Some("org.x"), &LookInputs::default());
        assert!(resolved.customized);
        assert_eq!(resolved.corner_scale, 1.5);
        assert_eq!(resolved.glass, 1.0);
        assert_eq!(resolved.aurora, jf_tokens::field::AURORA_STRENGTH);
        assert_eq!(resolved.typeface, Typeface::Serif);
        assert_eq!(resolved.sidebar, vec![Place::Songs, Place::Home]);
        assert_eq!(resolved.home, LookSnapshot::defaults().home);
        assert_eq!(resolved.lyrics_highlight, Highlight::Custom(0x00ff_8800));
        assert_eq!(resolved.plugin.as_deref(), Some("org.x"));
        let none = resolve(None, None, &LookInputs::default());
        assert_eq!(none, LookSnapshot::defaults());
        assert!(!none.customized);
        assert_eq!(
            resolve(Some(Look::default()), None, &LookInputs::default()),
            LookSnapshot::defaults(),
            "no plugin, no look"
        );
    }

    #[test]
    fn the_vinyl_record_needs_pro_but_no_plugin() {
        let chosen = LookInputs {
            vinyl: true,
            pro: true,
            ..LookInputs::default()
        };
        let alone = resolve(None, None, &chosen);
        assert!(alone.vinyl && !alone.customized);
        let without_pro = LookInputs {
            pro: false,
            ..chosen.clone()
        };
        assert!(!resolve(None, None, &without_pro).vinyl, "without Pro");
        assert!(resolve(Some(Look::default()), Some("org.x"), &chosen).vinyl);
        let off = LookInputs {
            vinyl: false,
            ..chosen
        };
        assert!(!resolve(Some(Look::default()), Some("org.x"), &off).vinyl);
    }

    /// As jf-core's look test (ADR-0049).
    #[test]
    fn the_mini_players_window_follows_the_settings_and_the_look() {
        let inputs = LookInputs {
            mini_player: MiniPlayerSettings {
                layout: jf_window::Layout::Bar,
                size: jf_window::Size::Large,
                ..MiniPlayerSettings::default()
            },
            ..LookInputs::default()
        };
        let free = resolve(None, None, &inputs).mini_window;
        assert_eq!((free.width, free.height, free.hide_at_edge), (520.0, 64.0, false));
        let look = Look {
            corner_scale: Some(0.0),
            text_scale: Some(1.3),
            ..Look::default()
        };
        let looked = resolve(Some(look), Some("org.x"), &inputs).mini_window;
        assert_eq!((looked.corner, looked.text_scale), (0.0, 1.3));
    }

    /// As jf-core's look test (ADR-0052): the page's own keys, for a Mac or not, and with the
    /// plugin's look the ones its settings choose.
    #[test]
    fn the_shortcut_keys_follow_the_plugins_settings() {
        use jf_plugin_model::shortcuts::ShortcutCommand;
        let key = |look: &LookSnapshot, command| {
            let shortcut = look.shortcuts.iter().find(|s| s.command == command).unwrap();
            let chords: Vec<String> = shortcut.chords.iter().map(|c| c.caps.join("")).collect();
            (chords.join(" "), shortcut.changed)
        };
        let page = LookInputs::default();
        let on_a_mac = LookInputs {
            mac: true,
            ..page.clone()
        };
        let own = resolve(None, None, &page);
        assert_eq!(
            key(&own, ShortcutCommand::MiniPlayer),
            ("CtrlM".to_owned(), false)
        );
        let own = resolve(None, None, &on_a_mac);
        assert_eq!(
            key(&own, ShortcutCommand::MiniPlayer),
            ("⌥⌘M ⌃⌥M".to_owned(), false)
        );

        // The page passes them on as JSON, from the plugin's settings.
        const SCHEMA: &str = r#"{ "type": "object", "properties": { "like_key": {
            "type": "string", "format": "shortcut", "x-jf-command": "like", "default": "" } } }"#;
        let chosen = crate::shortcuts::chosen(SCHEMA, &serde_json::json!({ "like_key": "Shift+Cmd+K" }));
        let inputs = serde_json::json!({ "mac": true, "shortcuts": chosen }).to_string();
        let inputs: LookInputs = serde_json::from_str(&inputs).unwrap();
        let looked = resolve(Some(Look::default()), Some("org.x"), &inputs);
        assert_eq!(key(&looked, ShortcutCommand::Like), ("⇧⌘K".to_owned(), true));
        assert_eq!(
            key(&resolve(None, None, &inputs), ShortcutCommand::Like),
            (String::new(), false),
            "no plugin's look (Pro off), no keys of its own"
        );
    }

    #[test]
    fn the_plugins_values_are_checked() {
        let look = Look {
            corner_scale: Some(9.0),
            text_scale: Some(0.1),
            ..Look::default()
        };
        let resolved = resolve(Some(look), Some("org.x"), &LookInputs::default());
        assert!(resolved.corner_scale <= 2.0);
        assert!(resolved.text_scale >= 0.85);
        assert_eq!(density_scale(Density::Roomy), 1.2);
    }

    /// As jf-core's look tests (ADR-0039): the font comes with the plugin's look, the glass style
    /// and the Fluid backdrop need Pro.
    #[test]
    fn fonts_glass_styles_and_the_fluid_backdrop() {
        let inputs = LookInputs {
            font_family: Some(" Avenir Next ".into()),
            glass_style: GlassStyle::Deep,
            backdrop: BackdropStyle::Fluid,
            fluid_motion: FluidMotion::Calm,
            pro: true,
            ..LookInputs::default()
        };
        let on = resolve(Some(Look::default()), Some("org.x"), &inputs);
        assert_eq!(on.font_family.as_deref(), Some("Avenir Next"));
        assert_eq!(
            (on.glass_style, on.backdrop),
            (GlassStyle::Deep, BackdropStyle::Fluid)
        );
        assert_eq!(on.glass_recipe, jf_palette::glass_recipe(GlassStyle::Deep));
        assert_eq!(on.fluid, Some(jf_palette::fluid_spec(FluidMotion::Calm)));
        assert_eq!(
            resolve(None, None, &inputs).font_family,
            None,
            "no plugin, no font"
        );
        let off = resolve(
            None,
            None,
            &LookInputs {
                pro: false,
                ..inputs.clone()
            },
        );
        assert_eq!(
            (off.glass_style, off.backdrop, off.fluid),
            (GlassStyle::Standard, BackdropStyle::Artwork, None)
        );
        // Tried without Pro (ADR-0046): the tried ones show.
        let tried = resolve(
            None,
            None,
            &LookInputs {
                pro: false,
                unlocks: crate::trial::Unlocks {
                    glass_style: true,
                    backdrop: false,
                    ..Default::default()
                },
                ..inputs.clone()
            },
        );
        assert_eq!(
            (tried.glass_style, tried.backdrop),
            (GlassStyle::Deep, BackdropStyle::Artwork)
        );
        let schema = r#"{"type": "object", "properties": {"typeface": {"type": "string", "format": "font",
            "oneOf": [{"const": "system", "title": "System"}], "default": "system"}}}"#;
        assert_eq!(
            font_family(schema, &serde_json::json!({"typeface": "Inter"})).as_deref(),
            Some("Inter")
        );
        assert_eq!(
            font_family(schema, &serde_json::json!({"typeface": "system"})),
            None
        );
        assert_eq!(font_family("{}", &serde_json::json!({})), None);
        // Beside shortcut keys (plugin API 1.7), as Customize has it.
        let schema = r#"{"type": "object", "properties": {
            "typeface": {"type": "string", "format": "font",
                "oneOf": [{"const": "system", "title": "System"}], "default": "system"},
            "shortcut_mute": {"type": "string", "format": "shortcut", "x-jf-command": "mute", "default": ""}}}"#;
        assert_eq!(
            font_family(schema, &serde_json::json!({"typeface": "Inter"})).as_deref(),
            Some("Inter")
        );
    }
}
