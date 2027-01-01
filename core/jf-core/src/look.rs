//! The `Look` slice (ADR-0020 §2): the active appearance plugin's look,
//! checked by the plugin host, with the Luminous defaults filled in for
//! everything it leaves out; and from v0.1.1 (ADR-0039) the font family its
//! font setting names, and the glass style and Now Playing backdrop the
//! settings choose, which need Jellyfesh Pro; and the vinyl record (ADR-0038
//! §4), which needs Pro but no plugin; and the mini player's window (ADR-0049),
//! with the look's corners and text size; and the lyrics' own font (for
//! everyone), weight and colour (Pro), which the settings choose and the
//! plugin's look gives where they don't (ADR-0059). Lyrics have no glow (ADR-0038 §1).
//! While looks are tried (ADR-0046), the tried glass style and backdrop show
//! without Pro, and the plugin's look is the one for the tried settings.
//!
//! The slice also has the app's shortcut keys (ADR-0052): the platform's own,
//! and with a plugin's look the ones its settings choose.

use jf_plugin_host as host;
use jf_plugin_host::schema::{Profile, SettingsSchema};
use jf_plugin_host::shortcuts::{self, ChosenShortcuts, Platform};

use crate::types::{
    Density, GlassStyle, HomeSection, LookSnapshot, LyricsHighlight, LyricsWeight, MiniPlayerStyle,
    NowPlayingBackground, NowPlayingLayout, Place, Settings, Shortcut, Typeface,
};

/// What the host reads from the appearance plugin's settings itself, beside
/// the look the plugin gives with them.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct PluginChoices {
    /// The family its font setting names (plugin API 1.6, ADR-0039).
    pub font_family: Option<String>,
    /// The keys its shortcut settings choose (plugin API 1.7, ADR-0052).
    pub shortcuts: ChosenShortcuts,
}

impl PluginChoices {
    /// Those of `settings`, whose schema is `schema` (as the package has it).
    pub(crate) fn read(schema: &str, settings: &serde_json::Value) -> PluginChoices {
        SettingsSchema::parse_with(schema, Profile::LATEST)
            .map(|schema| PluginChoices {
                font_family: schema.font_family(settings),
                shortcuts: schema.shortcuts(settings),
            })
            .unwrap_or_default()
    }
}

/// The keys this platform's app has with `chosen`; none on phones.
pub(crate) fn app_shortcuts(chosen: &ChosenShortcuts) -> Vec<Shortcut> {
    Platform::current()
        .map(|platform| shortcuts::resolve(platform, chosen))
        .unwrap_or_default()
}

/// What the slice is made from besides the plugin's look.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Extras<'a> {
    /// What the host read from the plugin's settings itself; it counts with
    /// the plugin's look only.
    pub choices: Option<&'a PluginChoices>,
    pub settings: &'a Settings,
    /// Jellyfesh Pro is active.
    pub pro: bool,
    /// What a trial shows without Pro because it tries it (ADR-0046).
    pub unlocks: crate::trial::Unlocks,
}

/// The slice for `look` from `plugin` (already checked by the host), or the
/// defaults when there is none, with the settings' glass style, backdrop and
/// vinyl record (Pro) and the plugin's font family and shortcut keys.
pub(crate) fn resolve(
    look: Option<&host::Look>,
    plugin: Option<&str>,
    extras: Extras<'_>,
    version: u64,
) -> LookSnapshot {
    let settings = extras.settings;
    let glass_style = if extras.pro || extras.unlocks.glass_style {
        settings.glass_style
    } else {
        GlassStyle::Standard
    };
    let backdrop = match settings.now_playing_background {
        NowPlayingBackground::Fluid if !(extras.pro || extras.unlocks.backdrop) => {
            NowPlayingBackground::Artwork
        }
        chosen => chosen,
    };
    let defaults = LookSnapshot {
        glass_style,
        glass_recipe: jf_palette::glass_recipe(glass_style),
        backdrop,
        fluid: (backdrop == NowPlayingBackground::Fluid)
            .then(|| jf_palette::fluid_spec(settings.fluid_motion)),
        vinyl: settings.vinyl && extras.pro,
        mini_window: settings.mini_player.window(1.0, 1.0, extras.pro),
        ..LookSnapshot::defaults(version)
    };
    let (Some(look), Some(plugin)) = (look, plugin) else {
        return with_lyrics(defaults, extras);
    };
    let corner_scale = look.corner_scale.unwrap_or(defaults.corner_scale);
    let text_scale = look.text_scale.unwrap_or(defaults.text_scale);
    let resolved = LookSnapshot {
        version,
        corner_scale,
        glass: look.glass.unwrap_or(defaults.glass),
        aurora: look.aurora.unwrap_or(defaults.aurora),
        typeface: look.typeface.map_or(defaults.typeface, typeface),
        text_scale,
        density: look.density.map_or(defaults.density, density),
        lyrics_weight: look.lyrics_weight.map_or(defaults.lyrics_weight, weight),
        lyrics_highlight: look.lyrics_highlight.map_or(defaults.lyrics_highlight, highlight),
        sidebar: look.sidebar.as_ref().map_or(defaults.sidebar, |places| {
            places.iter().map(|p| place(*p)).collect()
        }),
        home: look.home.as_ref().map_or(defaults.home, |sections| {
            sections.iter().map(|s| section(*s)).collect()
        }),
        now_playing: look.now_playing.map_or(defaults.now_playing, layout),
        mini_player: look.mini_player.map_or(defaults.mini_player, mini_player),
        customized: true,
        plugin: Some(plugin.to_owned()),
        font_family: extras
            .choices
            .and_then(|choices| choices.font_family.as_deref())
            .and_then(jf_plugin_host::schema::font_name)
            .map(str::to_owned),
        mini_window: settings.mini_player.window(corner_scale, text_scale, extras.pro),
        shortcuts: extras
            .choices
            .map_or(defaults.shortcuts, |choices| app_shortcuts(&choices.shortcuts)),
        ..defaults
    };
    with_lyrics(resolved, extras)
}

/// `look` with what the settings say of the lyrics (ADR-0059): their font, and
/// while Pro is active or they are being tried their weight and colour.
fn with_lyrics(mut look: LookSnapshot, extras: Extras<'_>) -> LookSnapshot {
    let settings = extras.settings;
    (look.lyrics_typeface, look.lyrics_font_family) = match settings.lyrics_font.as_deref() {
        None => (look.typeface, look.font_family.clone()),
        Some("system") => (Typeface::System, None),
        Some("rounded") => (Typeface::Rounded, None),
        Some("serif") => (Typeface::Serif, None),
        Some("mono") => (Typeface::Mono, None),
        Some(family) => (Typeface::System, Some(family.to_owned())),
    };
    if let Some(weight) = settings.lyrics_weight
        && (extras.pro || extras.unlocks.lyrics_weight)
    {
        look.lyrics_weight = weight;
    }
    if let Some(colour) = settings.lyrics_colour
        && (extras.pro || extras.unlocks.lyrics_colour)
    {
        look.lyrics_highlight = colour;
    }
    look
}

/// The lyrics' weight and colour a person chose in Customize before v0.2.0, read
/// from its stored settings in `plugins_dir` (the plugin host's folder) before its
/// new version drops them: they are the app's now (ADR-0059 §2).
pub(crate) fn carried_over(plugins_dir: &std::path::Path) -> (Option<LyricsWeight>, Option<LyricsHighlight>) {
    let path = plugins_dir
        .join("data")
        .join("org.jellyfesh.customize")
        .join("settings.json");
    let Some(stored) = std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
    else {
        return (None, None);
    };
    let text = |key: &str| stored.get(key).and_then(serde_json::Value::as_str);
    let weight = match text("lyrics_weight") {
        Some("regular") => Some(LyricsWeight::Regular),
        Some("medium") => Some(LyricsWeight::Medium),
        Some("semibold") => Some(LyricsWeight::Semibold),
        Some("heavy") => Some(LyricsWeight::Heavy),
        // Bold is what the lyrics are without a choice.
        _ => None,
    };
    let colour = match text("highlight") {
        Some("accent") => Some(LyricsHighlight::Accent),
        Some("custom") => text("highlight_colour")
            .filter(|hex| jf_plugin_host::schema::is_color(hex))
            .and_then(|hex| u32::from_str_radix(&hex[1..], 16).ok())
            .map(|rgb| LyricsHighlight::Custom { rgb }),
        _ => None,
    };
    (weight, colour)
}

fn typeface(t: host::Typeface) -> Typeface {
    match t {
        host::Typeface::System => Typeface::System,
        host::Typeface::Rounded => Typeface::Rounded,
        host::Typeface::Serif => Typeface::Serif,
        host::Typeface::Mono => Typeface::Mono,
    }
}

fn density(d: host::Density) -> Density {
    match d {
        host::Density::Compact => Density::Compact,
        host::Density::Standard => Density::Standard,
        host::Density::Roomy => Density::Roomy,
    }
}

fn weight(w: host::LyricsWeight) -> LyricsWeight {
    match w {
        host::LyricsWeight::Regular => LyricsWeight::Regular,
        host::LyricsWeight::Medium => LyricsWeight::Medium,
        host::LyricsWeight::Semibold => LyricsWeight::Semibold,
        host::LyricsWeight::Bold => LyricsWeight::Bold,
        host::LyricsWeight::Heavy => LyricsWeight::Heavy,
    }
}

fn highlight(h: host::Highlight) -> LyricsHighlight {
    match h {
        host::Highlight::Artwork => LyricsHighlight::Artwork,
        host::Highlight::Accent => LyricsHighlight::Accent,
        host::Highlight::Custom(rgb) => LyricsHighlight::Custom { rgb },
    }
}

fn place(p: host::Place) -> Place {
    match p {
        host::Place::Home => Place::Home,
        host::Place::Albums => Place::Albums,
        host::Place::Artists => Place::Artists,
        host::Place::Songs => Place::Songs,
        host::Place::Playlists => Place::Playlists,
        host::Place::Favourites => Place::Favourites,
        host::Place::Search => Place::Search,
        host::Place::Sources => Place::Sources,
    }
}

fn section(s: host::HomeSection) -> HomeSection {
    match s {
        host::HomeSection::Summary => HomeSection::Summary,
        host::HomeSection::RecentlyAdded => HomeSection::RecentlyAdded,
        host::HomeSection::RecentlyPlayed => HomeSection::RecentlyPlayed,
        host::HomeSection::MostPlayed => HomeSection::MostPlayed,
        host::HomeSection::Favourites => HomeSection::Favourites,
    }
}

fn layout(l: host::NowPlayingLayout) -> NowPlayingLayout {
    match l {
        host::NowPlayingLayout::Stage => NowPlayingLayout::Stage,
        host::NowPlayingLayout::Artwork => NowPlayingLayout::Artwork,
        host::NowPlayingLayout::Lyrics => NowPlayingLayout::Lyrics,
    }
}

fn mini_player(m: host::MiniPlayerStyle) -> MiniPlayerStyle {
    match m {
        host::MiniPlayerStyle::Bar => MiniPlayerStyle::Bar,
        host::MiniPlayerStyle::Compact => MiniPlayerStyle::Compact,
        host::MiniPlayerStyle::Floating => MiniPlayerStyle::Floating,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trial::Unlocks;
    use crate::types::FluidMotion;

    fn extras(settings: &Settings, pro: bool) -> Extras<'_> {
        Extras {
            choices: None,
            settings,
            pro,
            unlocks: crate::trial::Unlocks::default(),
        }
    }

    #[test]
    fn defaults_fill_what_the_plugin_leaves_out() {
        let look = host::Look {
            corner_scale: Some(1.5),
            typeface: Some(host::Typeface::Serif),
            sidebar: Some(vec![host::Place::Songs, host::Place::Home]),
            lyrics_highlight: Some(host::Highlight::Custom(0x00ff_8800)),
            ..host::Look::default()
        };
        let settings = Settings::default();
        let resolved = resolve(Some(&look), Some("org.x"), extras(&settings, true), 3);
        assert!(resolved.customized);
        assert_eq!(resolved.corner_scale, 1.5);
        assert_eq!(resolved.glass, 1.0);
        assert_eq!(resolved.aurora, jf_tokens::field::AURORA_STRENGTH);
        assert_eq!(resolved.typeface, Typeface::Serif);
        assert_eq!(resolved.sidebar, vec![Place::Songs, Place::Home]);
        assert_eq!(resolved.home, LookSnapshot::defaults(0).home);
        assert_eq!(
            resolved.lyrics_highlight,
            LyricsHighlight::Custom { rgb: 0x00ff_8800 }
        );
        assert_eq!(resolved.plugin.as_deref(), Some("org.x"));
        assert_eq!(resolved.font_family, None);
        let none = resolve(None, None, extras(&settings, false), 4);
        assert_eq!(none, LookSnapshot::defaults(4));
        assert!(!none.customized);
    }

    /// The mini player's window follows the settings and the look's corners and
    /// text; hiding at the screen's edge needs Pro (ADR-0049).
    #[test]
    fn the_mini_players_window_follows_the_settings_and_the_look() {
        use crate::types::{MiniPlayerLayout, MiniPlayerSettings, MiniPlayerShape, MiniPlayerSize};
        let settings = Settings {
            mini_player: MiniPlayerSettings {
                layout: MiniPlayerLayout::Bar,
                size: MiniPlayerSize::Large,
                ..MiniPlayerSettings::default()
            },
            ..Settings::default()
        };
        let free = resolve(None, None, extras(&settings, false), 1).mini_window;
        assert_eq!((free.width, free.height), (520.0, 64.0));
        assert!(
            !free.hide_at_edge,
            "the switch is on, and does nothing without Pro"
        );
        let pro = resolve(None, None, extras(&settings, true), 1).mini_window;
        assert!(pro.hide_at_edge);
        let look = host::Look {
            corner_scale: Some(0.0),
            text_scale: Some(1.3),
            ..host::Look::default()
        };
        let looked = resolve(Some(&look), Some("org.x"), extras(&settings, true), 1).mini_window;
        assert_eq!((looked.corner, looked.text_scale), (0.0, 1.3));
        let capsule = Settings {
            mini_player: MiniPlayerSettings {
                shape: MiniPlayerShape::Capsule,
                ..settings.mini_player
            },
            ..settings
        };
        let round = resolve(Some(&look), Some("org.x"), extras(&capsule, true), 1).mini_window;
        assert_eq!(round.corner, 32.0, "a capsule stays one");
    }

    /// The font family comes with the plugin's look: without one (Pro off, or
    /// no appearance plugin) the app's own font stays (ADR-0039).
    #[test]
    fn the_font_family_needs_the_plugins_look() {
        let settings = Settings::default();
        let look = host::Look::default();
        let with = |look: Option<&host::Look>, font: &str| {
            let choices = PluginChoices {
                font_family: Some(font.to_owned()),
                ..PluginChoices::default()
            };
            let extras = Extras {
                choices: Some(&choices),
                ..extras(&settings, true)
            };
            resolve(look, look.map(|_| "org.x"), extras, 1)
        };
        let resolved = with(Some(&look), "  Avenir Next ");
        assert_eq!(resolved.font_family.as_deref(), Some("Avenir Next"));
        assert_eq!(resolved.typeface, Typeface::System);
        assert_eq!(with(Some(&look), "   ").font_family, None);
        assert_eq!(with(Some(&look), &"x".repeat(200)).font_family, None);
        assert_eq!(with(None, "Avenir Next").font_family, None);
    }

    /// The shortcut keys are always there: the platform's own, and with the
    /// plugin's look the ones its settings choose (ADR-0052).
    #[test]
    fn the_shortcut_keys_follow_the_plugins_settings() {
        use crate::types::ShortcutCommand;
        const SCHEMA: &str = r#"{ "type": "object", "properties": {
            "like_key": { "type": "string", "format": "shortcut", "x-jf-command": "like", "default": "" },
            "stop_key": { "type": "string", "format": "shortcut", "x-jf-command": "stop", "default": "F4" }
        } }"#;
        let settings = Settings::default();
        let look = host::Look::default();
        let key = |look: &LookSnapshot, command| {
            let shortcut = look.shortcuts.iter().find(|s| s.command == command).unwrap();
            let chords: Vec<String> = shortcut.chords.iter().map(|c| c.text.clone()).collect();
            (chords.join(" "), shortcut.changed)
        };
        let choices = PluginChoices::read(SCHEMA, &serde_json::json!({ "like_key": "k" }));
        let chosen = Extras {
            choices: Some(&choices),
            ..extras(&settings, true)
        };
        let with = resolve(Some(&look), Some("org.x"), chosen, 1);
        assert_eq!(key(&with, ShortcutCommand::Like), ("K".to_owned(), true));
        assert_eq!(
            key(&with, ShortcutCommand::Stop),
            ("F4".to_owned(), true),
            "the schema's default counts too"
        );
        // The others keep the platform's own (Play or Pause has two on Windows).
        let own = LookSnapshot::defaults(1);
        assert_eq!(
            key(&with, ShortcutCommand::PlayPause),
            key(&own, ShortcutCommand::PlayPause)
        );
        assert!(!key(&with, ShortcutCommand::PlayPause).1);
        // Without the plugin's look (Pro off, or none) they are the platform's own.
        let without = resolve(None, None, chosen, 1);
        assert_eq!(without.shortcuts, own.shortcuts);
        assert_eq!(key(&without, ShortcutCommand::Like), (String::new(), false));
        let none = resolve(Some(&look), Some("org.x"), extras(&settings, true), 1);
        assert_eq!(none.shortcuts, without.shortcuts);
        // A schema that cannot be read chooses nothing.
        assert_eq!(
            PluginChoices::read("{", &serde_json::json!({})),
            PluginChoices::default()
        );
    }

    /// The glass style and the Fluid backdrop are Pro: with Pro off they read
    /// as Standard and Artwork, and the choices are kept (ADR-0039).
    #[test]
    fn glass_styles_and_the_fluid_backdrop_need_pro() {
        let settings = Settings {
            glass_style: GlassStyle::Smoked,
            now_playing_background: NowPlayingBackground::Fluid,
            fluid_motion: FluidMotion::Lively,
            ..Settings::default()
        };
        let on = resolve(None, None, extras(&settings, true), 1);
        assert_eq!(
            (on.glass_style, on.backdrop),
            (GlassStyle::Smoked, NowPlayingBackground::Fluid)
        );
        assert_eq!(on.glass_recipe, jf_palette::glass_recipe(GlassStyle::Smoked));
        assert_eq!(on.fluid, Some(jf_palette::fluid_spec(FluidMotion::Lively)));
        assert!(!on.customized, "no appearance plugin is needed");
        let off = resolve(None, None, extras(&settings, false), 1);
        assert_eq!(
            (off.glass_style, off.backdrop, off.fluid.is_none()),
            (GlassStyle::Standard, NowPlayingBackground::Artwork, true)
        );
        assert_eq!(off.glass_recipe, jf_palette::glass_recipe(GlassStyle::Standard));
        // The free backdrops stay as chosen without Pro.
        for free in [
            NowPlayingBackground::Artwork,
            NowPlayingBackground::BlurredCover,
            NowPlayingBackground::Misty,
        ] {
            let settings = Settings {
                now_playing_background: free,
                ..Settings::default()
            };
            let look = resolve(None, None, extras(&settings, false), 1);
            assert_eq!((look.backdrop, look.fluid), (free, None));
        }
        // A plugin's look keeps them too.
        let look = host::Look::default();
        let with_plugin = resolve(Some(&look), Some("org.x"), extras(&settings, true), 1);
        assert_eq!(with_plugin.glass_style, GlassStyle::Smoked);
        assert_eq!(with_plugin.backdrop, NowPlayingBackground::Fluid);
    }

    /// A trial shows the glass style and the backdrop it tries without Pro
    /// (ADR-0046); the ones it leaves alone follow Pro.
    #[test]
    fn tried_glass_styles_and_backdrops_show_without_pro() {
        let settings = Settings {
            glass_style: GlassStyle::Deep,
            now_playing_background: NowPlayingBackground::Fluid,
            ..Settings::default()
        };
        let with = |glass_style, backdrop| Extras {
            unlocks: Unlocks {
                glass_style,
                backdrop,
                ..Unlocks::default()
            },
            ..extras(&settings, false)
        };
        let glass = resolve(None, None, with(true, false), 1);
        assert_eq!(
            (glass.glass_style, glass.backdrop),
            (GlassStyle::Deep, NowPlayingBackground::Artwork)
        );
        let backdrop = resolve(None, None, with(false, true), 2);
        assert_eq!(
            (backdrop.glass_style, backdrop.backdrop),
            (GlassStyle::Standard, NowPlayingBackground::Fluid)
        );
        assert!(backdrop.fluid.is_some());
    }

    #[test]
    fn fluid_keeps_the_artwork_style_in_step() {
        let before = Settings::default();
        let mut after = Settings {
            now_playing_background: NowPlayingBackground::Fluid,
            ..before.clone()
        };
        after.backdrop_in_step(Some(&before));
        assert_eq!(after.style, crate::types::BackdropStyle::Artwork);
    }

    /// The vinyl record is the setting while Pro is active, with or without an
    /// appearance plugin (ADR-0038 §4).
    #[test]
    fn vinyl_needs_pro_but_no_appearance_plugin() {
        let settings = Settings {
            vinyl: true,
            ..Settings::default()
        };
        let without = resolve(None, None, extras(&settings, true), 5);
        assert!(without.vinyl);
        assert!(!without.customized);
        assert_eq!(
            without,
            LookSnapshot {
                vinyl: true,
                // Pro's too: Hide at the Screen's Edge (on by default).
                mini_window: settings.mini_player.window(1.0, 1.0, true),
                ..LookSnapshot::defaults(5)
            },
            "everything else stays Luminous"
        );
        let with = resolve(
            Some(&host::Look::default()),
            Some("org.x"),
            extras(&settings, true),
            6,
        );
        assert!(with.vinyl && with.customized);
        assert!(
            !resolve(None, None, extras(&settings, false), 7).vinyl,
            "Pro is needed"
        );
        let off = Settings::default();
        assert!(!resolve(Some(&host::Look::default()), Some("org.x"), extras(&off, true), 8).vinyl);
    }

    /// The lyrics' own font is for everyone; their weight and colour need Pro, or a
    /// trial of them, and win over the plugin's look.
    #[test]
    fn the_lyrics_have_their_own_font_weight_and_colour() {
        let settings = Settings {
            lyrics_font: Some("Noto Serif".into()),
            lyrics_weight: Some(LyricsWeight::Medium),
            lyrics_colour: Some(LyricsHighlight::Custom { rgb: 0x12_34_56 }),
            ..Settings::default()
        };
        let extras = |pro, unlocks| Extras {
            choices: None,
            settings: &settings,
            pro,
            unlocks,
        };
        let free = resolve(None, None, extras(false, Unlocks::default()), 1);
        assert_eq!(
            (free.lyrics_typeface, free.lyrics_font_family.as_deref()),
            (Typeface::System, Some("Noto Serif"))
        );
        assert_eq!(free.font_family, None, "the interface keeps its font");
        assert_eq!(
            (free.lyrics_weight, free.lyrics_highlight),
            (LyricsWeight::Bold, LyricsHighlight::Artwork)
        );
        let tried = resolve(
            None,
            None,
            extras(
                false,
                Unlocks {
                    lyrics_colour: true,
                    ..Unlocks::default()
                },
            ),
            1,
        );
        assert_eq!(tried.lyrics_weight, LyricsWeight::Bold);
        assert_eq!(
            tried.lyrics_highlight,
            LyricsHighlight::Custom { rgb: 0x12_34_56 }
        );
        let look = host::Look {
            typeface: Some(host::Typeface::Rounded),
            lyrics_weight: Some(host::LyricsWeight::Heavy),
            lyrics_highlight: Some(host::Highlight::Accent),
            ..host::Look::default()
        };
        let pro = resolve(Some(&look), Some("org.x"), extras(true, Unlocks::default()), 1);
        assert_eq!(pro.lyrics_weight, LyricsWeight::Medium);
        assert_eq!(pro.lyrics_highlight, LyricsHighlight::Custom { rgb: 0x12_34_56 });
        // Without a choice the lyrics follow the look and the interface's font.
        let plain = Settings::default();
        let follows = resolve(
            Some(&look),
            Some("org.x"),
            Extras {
                settings: &plain,
                ..extras(true, Unlocks::default())
            },
            1,
        );
        assert_eq!(follows.lyrics_typeface, Typeface::Rounded);
        assert_eq!(
            (follows.lyrics_weight, follows.lyrics_highlight),
            (LyricsWeight::Heavy, LyricsHighlight::Accent)
        );
        for (font, typeface) in [
            ("system", Typeface::System),
            ("rounded", Typeface::Rounded),
            ("serif", Typeface::Serif),
            ("mono", Typeface::Mono),
        ] {
            let settings = Settings {
                lyrics_font: Some(font.into()),
                ..Settings::default()
            };
            let own = resolve(
                Some(&look),
                Some("org.x"),
                Extras {
                    settings: &settings,
                    ..extras(true, Unlocks::default())
                },
                1,
            );
            assert_eq!((own.lyrics_typeface, own.lyrics_font_family), (typeface, None));
        }
    }

    #[test]
    fn what_customize_had_of_the_lyrics_carries_over() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(carried_over(dir.path()), (None, None), "nothing stored");
        let folder = dir.path().join("data/org.jellyfesh.customize");
        std::fs::create_dir_all(&folder).unwrap();
        let stored = |json: &str| {
            std::fs::write(folder.join("settings.json"), json).unwrap();
            carried_over(dir.path())
        };
        assert_eq!(
            stored(r##"{"lyrics_weight": "bold", "highlight": "artwork", "highlight_colour": "#FF8A3D"}"##),
            (None, None),
            "what they are without a choice"
        );
        assert_eq!(
            stored(r##"{"lyrics_weight": "heavy", "highlight": "custom", "highlight_colour": "#00A0ff"}"##),
            (
                Some(LyricsWeight::Heavy),
                Some(LyricsHighlight::Custom { rgb: 0x00A0FF })
            )
        );
        assert_eq!(
            stored(r#"{"highlight": "accent"}"#),
            (None, Some(LyricsHighlight::Accent))
        );
        assert_eq!(
            stored(r#"{"highlight": "custom", "highlight_colour": "red"}"#),
            (None, None)
        );
        assert_eq!(stored("not json"), (None, None));
    }
}
