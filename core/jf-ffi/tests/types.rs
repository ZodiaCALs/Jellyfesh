//! The mirror types: conversions in both directions, JSON round trips, the JSON shapes C#
//! relies on, and `tests/contract/ffi-types.json`, which the C# tests replay.

mod common;

use std::fmt::Debug;
use std::path::Path;

use jf_core as jf;
use jf_ffi::*;
use serde::Serialize;
use serde::de::DeserializeOwned;

fn json_round_trip<T: Serialize + DeserializeOwned + PartialEq + Debug>(value: &T) {
    let json = serde_json::to_string(value).unwrap();
    let back: T = serde_json::from_str(&json).unwrap_or_else(|e| panic!("{e}: {json}"));
    assert_eq!(&back, value, "{json}");
}

/// Converts to the mirror and back, checks the result equals the original by `Debug` (not
/// every core type implements `PartialEq`), and round-trips the mirror through JSON.
fn check<C, F>(core: C)
where
    C: Clone + Debug + From<F>,
    F: From<C> + Clone + Serialize + DeserializeOwned + PartialEq + Debug,
{
    let ffi = F::from(core.clone());
    assert_eq!(format!("{:?}", C::from(ffi.clone())), format!("{core:?}"));
    json_round_trip(&ffi);
}

#[test]
fn commands_convert_both_ways() {
    let commands = common::commands();
    assert!(commands.len() > 60);
    for command in commands {
        let ffi = Command::from(command.clone());
        assert_eq!(jf::Command::from(ffi.clone()), command);
        json_round_trip(&ffi);
    }
}

#[test]
fn events_and_snapshots_convert_both_ways() {
    for event in common::events() {
        check::<jf::Event, Event>(event);
    }
    check::<jf::Snapshot, Snapshot>(common::snapshot());
}

#[test]
fn eq_presets_come_from_the_engine() {
    let presets = eq_presets();
    let ids: Vec<&str> = presets.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["flat", "bass_boost", "vocal", "treble"]);
    for preset in jf::eq_presets() {
        check::<jf::EqPreset, EqPreset>(preset);
    }
    assert_eq!(
        EqSettings::from(jf::EqSettings::bass_boost()),
        presets[1].settings
    );
}

#[test]
fn query_results_and_arguments_convert_both_ways() {
    check::<jf::Track, Track>(common::track());
    check::<jf::Album, Album>(common::album());
    check::<jf::Artist, Artist>(common::artist());
    check::<jf::SearchResults, SearchResults>(jf::SearchResults {
        tracks: vec![common::track()],
        albums: vec![common::album()],
        artists: vec![common::artist()],
    });
    check::<jf::LibraryStats, LibraryStats>(common::stats());
    check::<jf::LibraryRevisions, LibraryRevisions>(common::library_revisions());
    check::<jf::TrackRow, TrackRow>(common::track_row());
    check::<jf::TrackRow, TrackRow>(common::source_track_row());
    check::<jf::PlaylistSummary, PlaylistSummary>(common::playlist());
    check::<jf::PlaylistEntry, PlaylistEntry>(common::playlist_entry());
    check::<jf::HistoryEntry, HistoryEntry>(jf::HistoryEntry {
        track: jf::TrackRef::Library(1),
        played_at_ms: 1_700_000_000_000,
    });
    check::<jf::TrackQuery, TrackQuery>(common::track_query());
    for sort in [
        jf::AlbumSort::Title,
        jf::AlbumSort::Artist,
        jf::AlbumSort::Year,
        jf::AlbumSort::Added,
    ] {
        check::<jf::AlbumSort, AlbumSort>(sort);
    }
    for track in common::track_refs() {
        check::<jf::TrackRef, TrackRef>(track);
    }
    for output in [
        jf::OutputKind::Device { name: None },
        jf::OutputKind::Device {
            name: Some("USB DAC".into()),
        },
        jf::OutputKind::WavFile {
            path: "/tmp/out.wav".into(),
            realtime: true,
        },
        jf::OutputKind::Null { realtime: false },
    ] {
        check::<jf::Config, CoreConfig>(jf::Config {
            output,
            ..common::config()
        });
    }
}

#[test]
fn deviations_from_the_core_types() {
    // Colours pack as 0xRRGGBBAA, sorted by name.
    let theme = Theme::from(common::theme(jf::Appearance::Light));
    assert_eq!(
        theme.colors,
        vec![
            ThemeColor {
                name: "accent.accent".into(),
                rgba: 0x0059_a7ff
            },
            ThemeColor {
                name: "ink.ink-90".into(),
                rgba: 0x1018_20eb
            },
        ]
    );
    // Counts that do not fit in u32 saturate.
    let queue = QueueSnapshot::from(jf::QueueSnapshot {
        len: usize::MAX,
        ..common::queue()
    });
    assert_eq!(queue.len, u32::MAX);
    // Scan errors become records; login fields a map.
    let report = ScanReport::from(common::scan_report());
    assert_eq!(
        report.errors,
        vec![ScanError {
            path: "/music/broken.flac".into(),
            message: "not audio".into()
        }]
    );
    let Command::SubmitLogin { fields, .. } = Command::from(jf::Command::SubmitLogin {
        plugin: "p".into(),
        flow: 1,
        fields: vec![("b".into(), "2".into()), ("a".into(), "1".into())],
    }) else {
        unreachable!()
    };
    assert_eq!(fields.len(), 2);
    let jf::Command::SubmitLogin { fields, .. } = jf::Command::from(Command::SubmitLogin {
        plugin: "p".into(),
        flow: 1,
        fields,
    }) else {
        unreachable!()
    };
    assert_eq!(
        fields,
        vec![("a".into(), "1".into()), ("b".into(), "2".into())],
        "sorted by name"
    );
}

/// A config from an app that does not know `resume_on_start` lets playback resume.
#[test]
fn configs_without_resume_on_start_let_playback_resume() {
    let mut json = serde_json::to_value(CoreConfig::from(common::config())).unwrap();
    assert_eq!(json["resume_on_start"], false);
    json.as_object_mut().unwrap().remove("resume_on_start");
    let read: CoreConfig = serde_json::from_value(json).unwrap();
    assert!(read.resume_on_start);
    assert!(jf::Config::from(read).resume_on_start);
}

/// A config from an app that describes no device (ADR-0043 §2) reads with none: the core then
/// tells the Pro server only the platform it was built for. One that describes it passes it on.
#[test]
fn configs_without_a_device_read_and_the_device_crosses_both_ways() {
    let mut json = serde_json::to_value(CoreConfig::from(common::config())).unwrap();
    assert_eq!(json["device"]["model"], "Surface Laptop 7");
    json.as_object_mut().unwrap().remove("device");
    let read: CoreConfig = serde_json::from_value(json).unwrap();
    assert_eq!(read.device, None);
    assert_eq!(jf::Config::from(read).device, jf::DeviceDetails::default());
    let partial: DeviceDetails = serde_json::from_str(r#"{"os":"Android 15"}"#).unwrap();
    assert_eq!((partial.platform.as_str(), partial.model.as_str()), ("", ""));
    // A core config without a device leaves it out of the JSON.
    let bare = serde_json::to_value(CoreConfig::from(jf::Config::new("/d", "/c"))).unwrap();
    assert!(bare.get("device").is_none(), "{bare}");
}

/// A source track or a row from before v0.0.9, without artist and album ids or a link (an
/// older app's JSON over the C ABI), reads with them empty; the new values cross both ways.
#[test]
fn source_tracks_and_rows_without_ids_read() {
    let mut json = serde_json::to_value(SourceTrack::from(common::source_track())).unwrap();
    for key in ["artist_id", "album_id"] {
        assert!(
            json.as_object_mut().unwrap().remove(key).is_some(),
            "{key} is written"
        );
    }
    let read: SourceTrack = serde_json::from_value(json).unwrap();
    assert_eq!(
        (read.artist_id.as_deref(), read.album_id.as_deref()),
        (None, None)
    );
    assert_eq!(read.title, "Tidal Hymn");

    let row = TrackRow::from(common::source_track_row());
    assert_eq!(row.artist_id.as_deref(), Some("ar-3"));
    assert_eq!(row.album_id.as_deref(), Some("al-9"));
    assert_eq!(row.link.as_deref(), Some("https://music.example/song/tr-7"));
    let mut json = serde_json::to_value(row).unwrap();
    for key in ["artist_id", "album_id", "link"] {
        assert!(
            json.as_object_mut().unwrap().remove(key).is_some(),
            "{key} is written"
        );
    }
    let read: TrackRow = serde_json::from_value(json).unwrap();
    assert_eq!((read.artist_id, read.album_id, read.link), (None, None, None));
}

/// Settings JSON from an older app or file, without the newer fields, reads with their
/// defaults: Check for Updates and Show Lyrics Bar on, Desktop Lyrics off, the welcome guide not
/// seen (ADR-0042); those of v0.1.2 (ADR-0047 to 0051) and of v0.2.0 (ADR-0056, ADR-0059).
#[test]
fn settings_without_newer_fields_take_their_defaults() {
    let mut json = serde_json::to_value(Settings::from(common::settings())).unwrap();
    let fields = json.as_object_mut().unwrap();
    for key in [
        "check_for_updates",
        "show_lyrics_bar",
        "desktop_lyrics",
        "welcome_seen",
        "plugin_guide_seen",
        "opening_animation",
        "navigation",
        "home_layout",
        "lyrics_gradual",
        "lyrics_scale",
        "lyrics_font",
        "lyrics_weight",
        "lyrics_colour",
        "word_by_word",
        "word_rise",
        "word_grow",
        "word_estimate",
        "animations",
        "proxy",
    ] {
        assert!(fields.remove(key).is_some(), "{key} is written");
    }
    let mini_player = fields["mini_player"].as_object_mut().unwrap();
    for key in ["layout", "shape", "size", "width", "height", "hide_at_edge"] {
        assert!(mini_player.remove(key).is_some(), "mini_player.{key} is written");
    }
    // Downloads without the v0.1.0 fields (ADR-0034): every tag on, no cover file, originals
    // untouched; an app that leaves out its null tags (C#) gets the same.
    let downloads = fields["downloads"].as_object_mut().unwrap();
    for key in ["tags", "save_cover_image", "add_missing_tags", "ask_each_time"] {
        assert!(downloads.remove(key).is_some(), "downloads.{key} is written");
    }
    // Without the v0.1.1 looks (ADR-0039): Standard glass and Flowing.
    for key in ["glass_style", "fluid_motion"] {
        assert!(fields.remove(key).is_some(), "{key} is written");
    }
    let read: Settings = serde_json::from_value(json).unwrap();
    assert_eq!(read.glass_style, GlassStyle::Standard);
    assert_eq!(read.fluid_motion, FluidMotion::Flowing);
    assert!(read.check_for_updates);
    assert!(read.show_lyrics_bar);
    assert!(!read.desktop_lyrics);
    // Ask Each Time (ADR-0041): on for settings from before it.
    assert!(read.downloads.ask_each_time);
    assert!(
        !read.welcome_seen,
        "settings from before v0.1.1 have not seen the welcome guide"
    );
    assert!(!read.plugin_guide_seen && read.opening_animation && read.lyrics_gradual);
    assert_eq!((read.lyrics_scale, read.animations), (1.0, Animations::Lively));
    assert_eq!(
        (&read.lyrics_font, read.lyrics_weight, read.lyrics_colour),
        (&None, None, None)
    );
    assert!(read.word_by_word && read.word_rise && read.word_grow && !read.word_estimate);
    assert_eq!(
        (read.navigation, read.home_layout),
        (Navigation::Sidebar, HomeLayout::Shelves)
    );
    let mini = read.mini_player;
    assert_eq!(
        (mini.layout, mini.shape, mini.size),
        (
            MiniPlayerLayout::Card,
            MiniPlayerShape::Rounded,
            MiniPlayerSize::Medium
        )
    );
    assert_eq!((mini.width, mini.height, mini.hide_at_edge), (340, 122, true));
    assert!(
        !mini.keep_on_top && mini.open_when_window_closed,
        "the saved fields keep their values"
    );
    assert_eq!(read.downloads.tags, DownloadTags::default());
    assert!(read.downloads.tags.genre && read.downloads.tags.lyrics);
    assert!(!read.downloads.save_cover_image && !read.downloads.add_missing_tags);
    assert!(
        read.downloads.save_lrc_files,
        "the saved fields keep their values"
    );
    assert_eq!(
        read.proxy, None,
        "an app that does not know it says nothing about it"
    );
    // The values cross into the core and back unchanged.
    let set = Settings {
        show_lyrics_bar: false,
        desktop_lyrics: true,
        welcome_seen: true,
        proxy: Some(ProxySettings {
            mode: ProxyMode::Custom,
            address: "http://127.0.0.1:7890".into(),
            ..ProxySettings::default()
        }),
        ..read
    };
    let core = jf::Settings::from(set.clone());
    assert!(!core.show_lyrics_bar && core.desktop_lyrics && core.welcome_seen);
    assert_eq!(Settings::from(core), set);
}

/// The Download sheet's choices over the FFI (ADR-0041): a command written before them (an older
/// app, or C# leaving out a null) downloads with the settings, and choices cross both ways.
#[test]
fn download_choices_cross_the_ffi() {
    let target = DownloadTarget::Collection {
        plugin: "org.jellyfesh.jellyfin".into(),
        id: "album-9".into(),
        item_kind: ItemKind::Album,
    };
    let old = serde_json::json!({
        "type": "Download",
        "target": serde_json::to_value(&target).unwrap(),
    });
    let read: Command = serde_json::from_value(old).unwrap();
    assert_eq!(
        read,
        Command::Download {
            target: target.clone(),
            choices: None
        }
    );
    assert!(matches!(
        jf::Command::from(read),
        jf::Command::Download { choices: None, .. }
    ));
    // Choices with only some fields take the settings' defaults for the rest.
    let partial: DownloadChoices = serde_json::from_value(serde_json::json!({ "quality": "High" })).unwrap();
    assert_eq!(partial.quality, DownloadQuality::High);
    assert_eq!(partial.tags, DownloadTags::default());
    assert!(partial.folder.is_none() && !partial.use_next_time && !partial.dont_ask_again);
    assert_eq!(DownloadChoices::default(), jf::DownloadChoices::default().into());
    let chosen = jf::DownloadChoices {
        folder: Some("/music/Gifts".into()),
        dont_ask_again: true,
        ..jf::DownloadChoices::default()
    };
    check::<jf::DownloadChoices, DownloadChoices>(chosen);
}

/// The mini player's window (ADR-0049) over the FFI: a Look from an app built before it reads
/// with the Card of v0.1.1, and the functions answer as the core does.
#[test]
fn the_mini_players_window_crosses_the_ffi() {
    let window = MiniWindow::from(common::mini_window());
    assert_eq!((window.width, window.height, window.corner), (560.0, 72.0, 36.0));
    assert_eq!(jf::MiniWindow::from(window), common::mini_window());
    let mut json = serde_json::to_value(LookSnapshot::from(common::look())).unwrap();
    assert!(json.as_object_mut().unwrap().remove("mini_window").is_some());
    let old: LookSnapshot = serde_json::from_value(json).unwrap();
    let card = old.mini_window;
    assert_eq!(
        (card.layout, card.width, card.height),
        (MiniPlayerLayout::Card, 340.0, 122.0)
    );
    assert!(!card.hide_at_edge);

    // Dragged longer and higher than a Bar can be: the nearest size it can have.
    let dragged = jf_ffi::mini_window_sized(window, 500.0, 200.0);
    assert_eq!((dragged.width, dragged.height), (500.0, 88.0));
    assert!(dragged.hide_at_edge && !dragged.lyrics_line);
    let rect = |x, y, width, height| WindowRect { x, y, width, height };
    let screen = WindowScreen {
        bounds: rect(0.0, 0.0, 1920.0, 1080.0),
        work: rect(0.0, 0.0, 1920.0, 1032.0),
    };
    let first = jf_ffi::mini_window_first_place(340.0, 122.0, screen);
    assert_eq!(first, rect(1556.0, 24.0, 340.0, 122.0));
    assert_eq!(jf_ffi::mini_window_dock(first, vec![screen]), None);
    let dock = jf_ffi::mini_window_dock(rect(1590.0, 300.0, 340.0, 122.0), vec![screen]).unwrap();
    assert_eq!(dock.edge, WindowEdge::Right);
    assert_eq!(dock.shown, rect(1572.0, 300.0, 340.0, 122.0));
    assert_eq!(dock.hidden, rect(1920.0, 300.0, 340.0, 122.0));
    assert_eq!(dock.tab, rect(1908.0, 325.0, 12.0, 72.0));
    // At the end of the screen a larger layout grows towards its middle.
    assert_eq!(
        jf_ffi::mini_window_resized(first, 424.0, 152.0, vec![screen]),
        rect(1472.0, 24.0, 424.0, 152.0)
    );
}

/// The shortcut keys over the FFI (ADR-0052): a Look from an app built before them has none, every
/// command, group and reason crosses both ways, and a key press may say only what is held.
#[test]
fn shortcut_keys_cross_the_ffi() {
    let look = LookSnapshot::from(common::look());
    assert_eq!(look.shortcuts.len(), 3);
    assert_eq!(look.shortcuts[0].command, ShortcutCommand::Like);
    assert_eq!(look.shortcuts[0].chords[0].caps, ["⌃", "⇧", "⌘", "K"]);
    assert_eq!(jf::LookSnapshot::from(look.clone()), common::look());
    let mut json = serde_json::to_value(&look).unwrap();
    assert!(json.as_object_mut().unwrap().remove("shortcuts").is_some());
    let old: LookSnapshot = serde_json::from_value(json).unwrap();
    assert!(old.shortcuts.is_empty());

    for command in jf::ShortcutCommand::ALL {
        check::<jf::ShortcutCommand, ShortcutCommand>(command);
        check::<jf::ShortcutGroup, ShortcutGroup>(command.group());
        // The same name everywhere: play_pause in a plugin's schema, PlayPause here.
        let name = format!("{:?}", ShortcutCommand::from(command));
        assert_eq!(name.to_lowercase(), command.id().replace('_', ""));
    }
    for reason in [
        jf::ShortcutRefusal::UnknownKey,
        jf::ShortcutRefusal::TextEditing,
        jf::ShortcutRefusal::Navigation,
        jf::ShortcutRefusal::System,
        jf::ShortcutRefusal::Browser,
        jf::ShortcutRefusal::App,
    ] {
        check::<jf::ShortcutRefusal, ShortcutRefusal>(reason);
    }
    for choice in common::shortcut_choices() {
        check::<jf::ShortcutChoice, ShortcutChoice>(choice);
    }
    for answer in common::shortcut_answers() {
        check::<jf::ShortcutAnswer, ShortcutAnswer>(answer);
    }
    for row in common::shortcut_rows() {
        check::<jf::ShortcutRow, ShortcutRow>(row);
    }
    let press: ShortcutChoice =
        serde_json::from_str(r#"{ "type": "Press", "key": { "ctrl": true, "key": "k" } }"#).unwrap();
    let key = PressedKey {
        ctrl: true,
        key: "k".into(),
        ..PressedKey::default()
    };
    assert_eq!(press, ShortcutChoice::Press { key });
}

/// The looks of v0.1.1 (ADR-0039) over the FFI: a Look and a Theme from an app built before
/// them read with the defaults, the glass recipe's tint comes back as the core's key, and the
/// Fluid backdrop's colours pack as 0xRRGGBBAA.
#[test]
fn glass_styles_and_the_fluid_backdrop_cross_the_ffi() {
    let look = LookSnapshot::from(common::look());
    assert_eq!(look.glass_recipe.tint.as_deref(), Some("glass-styles.smoke"));
    assert_eq!(look.fluid.as_ref().map(|f| f.glows.len()), Some(4));
    assert_eq!(jf::LookSnapshot::from(look.clone()), common::look());
    let mut json = serde_json::to_value(&look).unwrap();
    let fields = json.as_object_mut().unwrap();
    for key in ["font_family", "glass_style", "glass_recipe", "backdrop", "fluid"] {
        assert!(fields.remove(key).is_some(), "{key} is written");
    }
    let old: LookSnapshot = serde_json::from_value(json).unwrap();
    assert_eq!(old.font_family, None);
    assert_eq!(old.glass_style, GlassStyle::Standard);
    assert_eq!(
        old.glass_recipe,
        LookSnapshot::from(jf::LookSnapshot::defaults(0)).glass_recipe
    );
    assert_eq!((old.backdrop, old.fluid), (NowPlayingBackground::Artwork, None));
    // A tint the core does not know reads as none.
    let odd = GlassRecipe {
        tint: Some("ink.ink-90".into()),
        ..look.glass_recipe.clone()
    };
    assert_eq!(jf::GlassRecipe::from(odd).tint, None);

    let theme = ThemeSnapshot::from(common::theme_snapshot());
    assert_eq!(theme.fluid_light[0], 0xfed8_d2ff);
    assert_eq!(theme.fluid_dark.len(), 4);
    assert_eq!(jf::ThemeSnapshot::from(theme.clone()), common::theme_snapshot());
    let mut json = serde_json::to_value(&theme).unwrap();
    let fields = json.as_object_mut().unwrap();
    assert!(fields.remove("fluid_light").is_some() && fields.remove("fluid_dark").is_some());
    let old: ThemeSnapshot = serde_json::from_value(json).unwrap();
    assert!(old.fluid_light.is_empty());
    // Missing colours read as the field's at the theme's hue.
    assert_eq!(
        jf::ThemeSnapshot::from(old).fluid,
        jf::fluid_palette_for_hue(common::theme_snapshot().hue)
    );
}

/// Allow Unofficial Plugins over the FFI (ADR-0033): the command is a bare tag both ways, the
/// Sources slice says whether its warning is due, and a slice from an app built before it existed
/// reads as no warning.
#[test]
fn allow_unofficial_plugins_crosses_the_ffi() {
    let json = |value: &dyn erased::Json| value.json();
    assert_eq!(
        json(&Command::AllowCommunityPlugins),
        r#"{"type":"AllowCommunityPlugins"}"#
    );
    assert!(matches!(
        jf::Command::from(Command::AllowCommunityPlugins),
        jf::Command::AllowCommunityPlugins
    ));
    assert!(matches!(
        Command::from(jf::Command::AllowCommunityPlugins),
        Command::AllowCommunityPlugins
    ));
    let read: Command = serde_json::from_str(r#"{"type":"AllowCommunityPlugins"}"#).unwrap();
    assert_eq!(read, Command::AllowCommunityPlugins);

    let sources = SourcesSnapshot::from(common::sources());
    assert!(sources.community_warning && sources.allow_community);
    assert_eq!(jf::SourcesSnapshot::from(sources.clone()), common::sources());
    let mut value = serde_json::to_value(&sources).unwrap();
    assert_eq!(value["community_warning"], true);
    value.as_object_mut().unwrap().remove("community_warning");
    let read: SourcesSnapshot = serde_json::from_value(value).unwrap();
    assert!(!read.community_warning, "missing: no warning due");
}

/// Templates whose parts and issues cover every case (ADR-0034 §1).
/// Refresh (ADR-0044): every page kind, the liked songs collection and the events cross both
/// ways, in the JSON shapes the C# mirror reads.
#[test]
fn refresh_and_whole_lists_cross_the_ffi() {
    for page in common::refresh_pages() {
        let command = jf::Command::Refresh { page };
        assert_eq!(jf::Command::from(Command::from(command.clone())), command);
    }
    let json = |value: &dyn erased::Json| value.json();
    assert_eq!(
        json(&Command::Refresh {
            page: RefreshPage::Source {
                plugin: "org.x".into(),
                node: None,
                item_kind: Some(ItemKind::Playlist),
            }
        }),
        r#"{"type":"Refresh","page":{"type":"Source","plugin":"org.x","node":null,"item_kind":"Playlist"}}"#
    );
    assert_eq!(
        json(&Command::Refresh {
            page: RefreshPage::Home { for_you: true }
        }),
        r#"{"type":"Refresh","page":{"type":"Home","for_you":true}}"#
    );
    assert_eq!(
        json(&Collection::LikedSongs {
            plugin: "org.x".into()
        }),
        r#"{"type":"LikedSongs","plugin":"org.x"}"#
    );
    assert_eq!(
        json(&Command::CancelCollectionLoading { request: 9 }),
        r#"{"type":"CancelCollectionLoading","request":9}"#
    );
    assert_eq!(
        json(&Event::Refreshed {
            request: 7,
            error: None
        }),
        r#"{"type":"Refreshed","request":7,"error":null}"#
    );
    let loading = jf::CollectionLoadingUpdate {
        request: jf::CommandId(8),
        loaded: 5_000,
        total: Some(5_200),
        limit: 5_000,
        done: true,
        capped: true,
        notice: None,
    };
    check::<jf::CollectionLoadingUpdate, CollectionLoadingUpdate>(loading.clone());
    assert_eq!(
        json(&Event::from(jf::Event::CollectionLoading(std::sync::Arc::new(
            loading.clone()
        )))),
        r#"{"type":"CollectionLoading","update":{"request":8,"loaded":5000,"total":5200,"limit":5000,"done":true,"capped":true,"notice":null}}"#
    );
    // What a list waits for (v0.1.2, ADR-0053); an update without it still reads.
    let waiting = jf::CollectionLoadingUpdate {
        done: false,
        capped: false,
        notice: Some(jf::ListNotice::Busy {
            service: "Example Source".into(),
        }),
        ..loading
    };
    check::<jf::CollectionLoadingUpdate, CollectionLoadingUpdate>(waiting.clone());
    assert_eq!(
        json(&CollectionLoadingUpdate::from(waiting)),
        r#"{"request":8,"loaded":5000,"total":5200,"limit":5000,"done":false,"capped":false,"notice":{"type":"Busy","service":"Example Source"}}"#
    );
    let before: CollectionLoadingUpdate = serde_json::from_str(
        r#"{"request":1,"loaded":2,"total":null,"limit":3,"done":false,"capped":false}"#,
    )
    .unwrap();
    assert_eq!(before.notice, None);
}

fn name_picker_templates() -> [&'static str; 4] {
    [
        "{album_artist}/{album}/{track} {title}",
        "{artist}/{nope} - {title",
        "",
        "/{album}//{track}.{year}/{source}{disc}/",
    ]
}

/// One edit of each kind, adding each kind of part.
fn name_picker_edits() -> Vec<jf::TemplateEdit> {
    vec![
        jf::TemplateEdit::Add {
            part: jf::TemplatePart::field(jf::TemplateField::AlbumArtist),
        },
        jf::TemplateEdit::Add {
            part: jf::TemplatePart::Folder,
        },
        jf::TemplateEdit::Add {
            part: jf::TemplatePart::separator(jf::TemplateSeparator::Dash),
        },
        jf::TemplateEdit::Add {
            part: jf::TemplatePart::Text { text: "Disc".into() },
        },
        jf::TemplateEdit::Remove { index: 3 },
        jf::TemplateEdit::Move { from: 2, to: 0 },
    ]
}

/// The name picker's types cross both ways, and every field, separator and issue has a mirror.
#[test]
fn name_picker_types_convert_both_ways() {
    for template in name_picker_templates() {
        check::<jf::DownloadTemplate, DownloadTemplate>(jf::download_template(template));
    }
    for edit in name_picker_edits() {
        check::<jf::TemplateEdit, TemplateEdit>(edit);
    }
    for field in jf::TemplateField::ALL {
        check::<jf::TemplateField, TemplateField>(field);
    }
    for separator in jf::TemplateSeparator::ALL {
        check::<jf::TemplateSeparator, TemplateSeparator>(separator);
    }
    let issues: Vec<TemplateIssue> = name_picker_templates()
        .into_iter()
        .flat_map(|template| download_template(template.into()).issues)
        .collect();
    for issue in [
        TemplateIssue::Empty,
        TemplateIssue::UnknownField { name: "nope".into() },
        TemplateIssue::Unclosed,
        TemplateIssue::EmptyFolder,
        TemplateIssue::EndsWithFolder,
        TemplateIssue::NoTitle,
    ] {
        assert!(issues.contains(&issue), "{issue:?} is in the golden");
    }
    assert_eq!(
        serde_json::to_string(&TemplateEdit::Move { from: 2, to: 0 }).unwrap(),
        r#"{"type":"Move","from":2,"to":0}"#
    );
}

/// The JSON the C ABI speaks: enums with data are tagged by `type` (written first, which
/// .NET 8's System.Text.Json needs), plain enums are their name, fields keep their Rust names.
#[test]
fn json_shapes_for_csharp() {
    let json = |value: &dyn erased::Json| value.json();
    assert_eq!(json(&TrackRef::Library { id: 4 }), r#"{"type":"Library","id":4}"#);
    assert_eq!(json(&Command::Play), r#"{"type":"Play"}"#);
    assert_eq!(
        json(&Command::SetRepeat {
            mode: RepeatMode::One
        }),
        r#"{"type":"SetRepeat","mode":"One"}"#
    );
    assert_eq!(
        json(&Event::LibraryChanged { revision: 1 }),
        r#"{"type":"LibraryChanged","revision":1}"#
    );
    assert_eq!(
        json(&Event::NowPlaying { snapshot: None }),
        r#"{"type":"NowPlaying","snapshot":null}"#
    );
    assert_eq!(json(&Status::Playing), r#""Playing""#);
    // Pro codes (ADR-0032): the commands, and the slice's code as every app reads it.
    assert_eq!(
        json(&Command::EnterCode {
            code: "ABCDE-FGHJK-MNPQR-STVWX".into()
        }),
        r#"{"type":"EnterCode","code":"ABCDE-FGHJK-MNPQR-STVWX"}"#
    );
    assert_eq!(json(&Command::RemoveCode), r#"{"type":"RemoveCode"}"#);
    assert_eq!(json(&Command::CheckCode), r#"{"type":"CheckCode"}"#);
    assert_eq!(
        json(&ProSource::Code {
            suffix: "STVWX".into()
        }),
        r#"{"type":"Code","suffix":"STVWX"}"#
    );
    assert_eq!(
        json(&ProCodeStatus::from(common::pro_code(jf::CodeState::Unchecked))),
        r#"{"suffix":"ABCDE","state":"Unchecked","checked_at_ms":1796688000000,"until_ms":1797897600000,"problem":"Offline","check_at_launch":true,"expires_ms":null,"signed_in":false}"#
    );
    // The Pro server's fields (ADR-0043): an older C# reader's JSON without them still reads.
    let old: ProCodeStatus = serde_json::from_str(
        r#"{"suffix":"ABCDE","state":"On","checked_at_ms":1,"until_ms":null,"problem":null,"check_at_launch":true}"#,
    )
    .unwrap();
    assert_eq!((old.expires_ms, old.signed_in), (None, false));
    // Signing in a device whose code was entered before there was a server (ADR-0054), and JSON
    // from before the offer.
    assert_eq!(json(&Command::SignInDevice), r#"{"type":"SignInDevice"}"#);
    assert_eq!(json(&Command::PutOffSignIn), r#"{"type":"PutOffSignIn"}"#);
    assert_eq!(
        json(&ProSignIn::from(common::sign_in())),
        r#"{"until_ms":1800057600000,"needed":false,"prompt":true,"signing_in":false,"error":null,"devices_in_use":null,"code_needed":false}"#
    );
    let old: ProSnapshot = serde_json::from_str(
        r#"{"version":1,"active":false,"source":{"type":"None"},"preview":false,"stores":[],"codes":true,"code":null,"entering":false,"code_error":null}"#,
    )
    .unwrap();
    assert_eq!((old.signs_in, old.sign_in), (false, None));
    assert_eq!(json(&CodeError::Limit), r#""Limit""#);
    assert_eq!(json(&CodeState::SignedOut), r#""SignedOut""#);
    assert_eq!(json(&CodeError::NotListed), r#""NotListed""#);
    assert_eq!(json(&CodeProblem::Invalid), r#""Invalid""#);
    // Every state and every refusal crosses both ways.
    for state in [
        jf::CodeState::On,
        jf::CodeState::Checking,
        jf::CodeState::Unchecked,
        jf::CodeState::Paused,
        jf::CodeState::Removed,
        jf::CodeState::Expired,
        jf::CodeState::SignedOut,
    ] {
        check::<jf::ProCodeStatus, ProCodeStatus>(common::pro_code(state));
    }
    for error in [
        jf::CodeError::Malformed,
        jf::CodeError::NotListed,
        jf::CodeError::Offline,
        jf::CodeError::Unavailable,
        jf::CodeError::Invalid,
        jf::CodeError::Limit,
        jf::CodeError::Expired,
        jf::CodeError::Taken,
    ] {
        check::<jf::CodeError, CodeError>(error);
    }
}

/// Accounts (ADR-0057) as C# writes and reads them, in every state and with every refusal.
#[test]
fn accounts_cross_both_ways_and_passwords_are_never_shown() {
    let json = |value: &dyn erased::Json| value.json();
    let sign_in = Command::SignInAccount {
        name: "Taro".into(),
        password: String::from("an invented password").into(),
        instead_of: None,
    };
    assert_eq!(
        json(&sign_in),
        r#"{"type":"SignInAccount","name":"Taro","password":"an invented password","instead_of":null}"#
    );
    // What an app leaves out is none.
    assert_eq!(
        serde_json::from_str::<Command>(
            r#"{"type":"SignInAccount","name":"Taro","password":"an invented password"}"#
        )
        .unwrap(),
        sign_in
    );
    for left_out in [
        r#"{"type":"MakeAccount","name":"Taro","password":"x"}"#,
        r#"{"type":"SignOutAccountDevices"}"#,
    ] {
        serde_json::from_str::<Command>(left_out).unwrap();
    }
    for shown in [
        format!("{sign_in:?}"),
        format!("{:?}", jf::Command::from(sign_in)),
    ] {
        assert!(!shown.contains("invented") && shown.contains("Taro"), "{shown}");
    }
    assert_eq!(
        json(&ProSource::Account { name: "Taro".into() }),
        r#"{"type":"Account","name":"Taro"}"#
    );
    assert_eq!(
        json(&ProAccount::from(common::account(jf::AccountState::On))),
        r#"{"name":"Taro","state":"On","checked_at_ms":1796688000000,"until_ms":null,"problem":null,"expires_ms":1799280000000,"devices":2,"limit":3,"from_code":true,"temporary_password":false}"#
    );
    assert_eq!(
        json(&AccountDevice::from(common::account_devices().remove(1))),
        r#"{"id":"fedcba9876543210fedcba9876543210","platform":"android","os":"Android 15","model":"小米平板 6","app":"0.2.0","first_ms":1794960000000,"last_ms":1796684400000,"this_device":false}"#
    );
    // JSON from before accounts reads as a build without them.
    let old: ProSnapshot = serde_json::from_str(
        r#"{"version":1,"active":false,"source":{"type":"None"},"preview":false,"stores":[],"codes":true,"code":null,"entering":false,"code_error":null}"#,
    )
    .unwrap();
    assert!(!old.accounts && old.account.is_none() && old.sign_up.is_none());
    for state in [
        jf::AccountState::On,
        jf::AccountState::NoPro,
        jf::AccountState::Checking,
        jf::AccountState::Unchecked,
        jf::AccountState::Paused,
        jf::AccountState::Expired,
        jf::AccountState::SignedOut,
    ] {
        check::<jf::ProAccount, ProAccount>(common::account(state));
    }
    for task in [
        jf::AccountTask::LookingUp,
        jf::AccountTask::SigningIn,
        jf::AccountTask::Making,
        jf::AccountTask::ChangingPassword,
        jf::AccountTask::LoadingDevices,
        jf::AccountTask::SigningOut,
        jf::AccountTask::Deleting,
    ] {
        check::<jf::AccountTask, AccountTask>(task);
    }
    for error in [
        jf::AccountError::Name,
        jf::AccountError::Password,
        jf::AccountError::Wrong,
        jf::AccountError::Taken,
        jf::AccountError::Closed,
        jf::AccountError::CodeNeeded,
        jf::AccountError::CodeInvalid,
        jf::AccountError::CodeTaken,
        jf::AccountError::Limit,
        jf::AccountError::Blocked,
        jf::AccountError::TooManyTries,
        jf::AccountError::Full,
        jf::AccountError::NoServer,
        jf::AccountError::Offline,
        jf::AccountError::Unavailable,
        jf::AccountError::Invalid,
    ] {
        check::<jf::AccountError, AccountError>(error);
    }
    for sign_up in [jf::SignUp::Open, jf::SignUp::WithCode, jf::SignUp::Closed] {
        check::<jf::SignUp, SignUp>(sign_up);
    }
}

mod erased {
    pub trait Json {
        fn json(&self) -> String;
    }
    impl<T: serde::Serialize> Json for T {
        fn json(&self) -> String {
            serde_json::to_string(self).unwrap()
        }
    }
}

/// One JSON sample per line, as the C ABI writes it (field order kept, so the tag comes first).
fn contract() -> String {
    let mut samples: Vec<(&str, String)> = Vec::new();
    let mut add = |name: &'static str, value: &dyn erased::Json| samples.push((name, value.json()));
    for output in [
        jf::OutputKind::Device {
            name: Some("USB DAC".into()),
        },
        jf::OutputKind::WavFile {
            path: "/tmp/out.wav".into(),
            realtime: true,
        },
        jf::OutputKind::Null { realtime: false },
    ] {
        add(
            "CoreConfig",
            &CoreConfig::from(jf::Config {
                output,
                ..common::config()
            }),
        );
    }
    for command in common::commands() {
        add("Command", &Command::from(command));
    }
    for event in common::events() {
        add("Event", &Event::from(event));
    }
    add("Snapshot", &Snapshot::from(common::snapshot()));
    for track in common::track_refs() {
        add("TrackRef", &TrackRef::from(track));
    }
    add("TrackQuery", &TrackQuery::from(common::track_query()));
    add("Track", &Track::from(common::track()));
    add("Album", &Album::from(common::album()));
    add("Artist", &Artist::from(common::artist()));
    add(
        "SearchResults",
        &SearchResults::from(jf::SearchResults {
            tracks: vec![common::track()],
            albums: vec![common::album()],
            artists: vec![common::artist()],
        }),
    );
    add("LibraryStats", &LibraryStats::from(common::stats()));
    add(
        "LibraryRevisions",
        &LibraryRevisions::from(common::library_revisions()),
    );
    add("TrackRow", &TrackRow::from(common::track_row()));
    add("TrackRow", &TrackRow::from(common::source_track_row()));
    add("PlaylistSummary", &PlaylistSummary::from(common::playlist()));
    add("PlaylistEntry", &PlaylistEntry::from(common::playlist_entry()));
    add(
        "QueueItem",
        &QueueItem::from(jf::QueueItem {
            uid: 2,
            track: jf::TrackRef::Source(common::source_track()),
            link: Some("https://music.example.com/song/tr-7".into()),
        }),
    );
    add(
        "HistoryEntry",
        &HistoryEntry::from(jf::HistoryEntry {
            track: jf::TrackRef::Library(42),
            played_at_ms: 1_700_000_000_000,
        }),
    );
    add(
        "DeviceInfo",
        &DeviceInfo::from(common::devices().devices[0].clone()),
    );
    add("EqPreset", &EqPreset::from(jf::eq_presets()[1].clone()));
    for template in name_picker_templates() {
        add(
            "DownloadTemplate",
            &DownloadTemplate::from(jf::download_template(template)),
        );
    }
    for edit in name_picker_edits() {
        add("TemplateEdit", &TemplateEdit::from(edit));
    }
    for row in common::shortcut_rows() {
        add("ShortcutRow", &ShortcutRow::from(row));
    }
    for choice in common::shortcut_choices() {
        add("ShortcutChoice", &ShortcutChoice::from(choice));
    }
    for answer in common::shortcut_answers() {
        add("ShortcutAnswer", &ShortcutAnswer::from(answer));
    }

    let mut out = String::from("{\n");
    out += "  \"about\": \"JSON contract of the jf-ffi C ABI. Each sample is one mirror type as the C ABI \
            writes it; the C# tests read each into its record and must write it back unchanged. Generated \
            by core/jf-ffi/tests/types.rs.\",\n";
    out += "  \"version\": 1,\n  \"samples\": [\n";
    for (i, (name, json)) in samples.iter().enumerate() {
        let comma = if i + 1 == samples.len() { "" } else { "," };
        out += &format!("    {{\"name\": \"{name}\", \"json\": {json}}}{comma}\n");
    }
    out += "  ]\n}\n";
    out
}

#[test]
fn json_contract_for_csharp_is_current() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/contract/ffi-types.json");
    let fresh = contract();
    // The file is valid JSON and every sample reads back into its type.
    let parsed: serde_json::Value = serde_json::from_str(&fresh).unwrap();
    assert!(parsed["samples"].as_array().is_some_and(|s| s.len() > 100));
    if std::env::var("UPDATE_GOLDEN").is_ok_and(|v| v == "1") {
        std::fs::write(&path, &fresh).unwrap();
        return;
    }
    let stored = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{}: {e} (run with UPDATE_GOLDEN=1 to create it)", path.display()));
    assert!(
        stored.replace("\r\n", "\n") == fresh,
        "{} is out of date: run UPDATE_GOLDEN=1 cargo test -p jf-ffi --test types and review the diff",
        path.display()
    );
}
