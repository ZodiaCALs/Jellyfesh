//! The rules `jf-web` mirrors from `jf-engine` and `jf-core` (which do not
//! build for the browser) must stay identical to the originals: same values,
//! same JSON. Runs on the host only.

#![cfg(not(target_arch = "wasm32"))]

use jf_web::rules::{self, CrossfadeSettings, EqSettings, ReplayGainInfo, ReplayGainMode};
use jf_web::settings::WebSettings;
use serde_json::Value;

fn as_json<T: serde::Serialize>(value: &T) -> Value {
    serde_json::to_value(value).unwrap()
}

#[test]
fn equaliser_presets_match_the_engine() {
    let pairs = [
        (EqSettings::flat(), jf_engine::EqSettings::flat()),
        (EqSettings::bass_boost(), jf_engine::EqSettings::bass_boost()),
        (EqSettings::vocal(), jf_engine::EqSettings::vocal()),
        (EqSettings::treble(), jf_engine::EqSettings::treble()),
        (EqSettings::default(), jf_engine::EqSettings::default()),
    ];
    for (ours, engine) in pairs {
        assert_eq!(as_json(&ours), as_json(&engine));
        assert_eq!(ours.max_boost_db(), engine.max_boost_db());
        assert_eq!(ours.is_active(), engine.is_active());
    }
    assert_eq!(rules::MAX_BANDS, jf_engine::dsp::MAX_BANDS);
    assert_eq!(
        as_json(&EqSettings::presets()),
        as_json(&jf_engine::EqSettings::presets())
    );
}

#[test]
fn crossfade_settings_match_the_engine() {
    assert_eq!(
        as_json(&CrossfadeSettings::default()),
        as_json(&jf_engine::CrossfadeSettings::default())
    );
    assert_eq!(
        CrossfadeSettings::DURATION_RANGE_MS,
        jf_engine::CrossfadeSettings::DURATION_RANGE_MS
    );
}

#[test]
fn replaygain_matches_the_engine() {
    let gains = [None, Some(-60.0), Some(-6.2), Some(0.0), Some(3.5), Some(40.0)];
    let peaks = [None, Some(0.1), Some(0.5), Some(0.99), Some(2.0)];
    let modes = [
        (ReplayGainMode::Off, jf_engine::ReplayGainMode::Off),
        (ReplayGainMode::Track, jf_engine::ReplayGainMode::Track),
        (ReplayGainMode::Album, jf_engine::ReplayGainMode::Album),
    ];
    for track_gain_db in gains {
        for album_gain_db in [None, Some(-3.0)] {
            for track_peak in peaks {
                for preamp in [0.0, 6.0, -15.0, f32::NAN] {
                    let ours = ReplayGainInfo {
                        track_gain_db,
                        track_peak,
                        album_gain_db,
                        album_peak: Some(0.9),
                    };
                    let engine = jf_engine::ReplayGainInfo {
                        track_gain_db,
                        track_peak,
                        album_gain_db,
                        album_peak: Some(0.9),
                    };
                    assert_eq!(as_json(&ours), as_json(&engine));
                    for (mode, engine_mode) in modes {
                        let a = rules::replaygain_scale(Some(&ours), mode, preamp);
                        let b = jf_engine::dsp::replaygain_scale(Some(&engine), engine_mode, preamp);
                        assert_eq!(a.to_bits(), b.to_bits(), "{ours:?} {mode:?} {preamp}");
                    }
                }
            }
        }
    }
    assert_eq!(rules::replaygain_scale(None, ReplayGainMode::Track, 6.0), 1.0);
    assert_eq!(
        as_json(&ReplayGainMode::Album),
        as_json(&jf_engine::ReplayGainMode::Album)
    );
    for db in [-60.0, -6.0, 0.0, 1.5, 24.0] {
        assert_eq!(rules::db_to_linear(db), jf_engine::dsp::db_to_linear(db));
    }
}

#[test]
fn settings_share_the_cores_names_and_defaults() {
    let ours = as_json(&WebSettings::default());
    let core = as_json(&jf_core::Settings::default());
    let shared = [
        "appearance",
        "style",
        "hue_source",
        "reduce_effects",
        "transparency",
        "lyrics_scale",
        "lyrics_align",
        "show_translation",
        "show_romanization",
        "crossfade",
        "replaygain_mode",
        "preamp_db",
        "eq",
        "resume_on_launch",
        "show_lyrics_bar",
        "desktop_lyrics",
        "streaming_quality",
        "mini_player",
        "radio_explore",
        "glass_style",
        "fluid_motion",
        "vinyl",
        "welcome_seen",
        "plugin_guide_seen",
        "opening_animation",
        "navigation",
        "home_layout",
        "lyrics_gradual",
        "lyrics_font",
        "lyrics_weight",
        "lyrics_colour",
        "word_by_word",
        "word_rise",
        "word_grow",
        "word_estimate",
        "animations",
    ];
    for key in shared {
        assert_eq!(ours[key], core[key], "{key}");
    }
    // Settings › Downloads (ADR-0034 §4): what the web keeps of the core's, with its names and
    // defaults; a change of either side's tags or names fails here.
    for key in [
        "name_template",
        "add_missing_tags",
        "tags",
        "save_lrc_files",
        "save_cover_image",
        "ask_each_time",
    ] {
        assert_eq!(ours["downloads"][key], core["downloads"][key], "downloads.{key}");
    }
    let chosen = jf_core::DownloadSettings {
        add_missing_tags: true,
        save_cover_image: true,
        tags: jf_core::DownloadTags {
            genre: false,
            ..jf_core::DownloadTags::default()
        },
        ..jf_core::DownloadSettings::default()
    };
    let read: jf_web::settings::WebDownloadSettings = serde_json::from_value(as_json(&chosen)).unwrap();
    assert!(read.add_missing_tags && read.save_cover_image && !read.tags.genre && read.tags.lyrics);
    // The core's settings load into ours (and keep their values).
    let core_settings = jf_core::Settings {
        style: jf_core::BackdropStyle::Misty,
        transparency: 0.2,
        lyrics_scale: 1.35,
        lyrics_font: Some("Inter".into()),
        lyrics_weight: Some(jf_core::LyricsWeight::Semibold),
        lyrics_colour: Some(jf_core::LyricsHighlight::Custom { rgb: 0x12_34_56 }),
        word_by_word: false,
        word_estimate: true,
        animations: jf_core::Animations::Calm,
        lyrics_align: jf_core::LyricsAlign::Center,
        crossfade: jf_core::CrossfadeSettings {
            enabled: true,
            ..Default::default()
        },
        radio_explore: jf_core::RadioExplore::Familiar,
        navigation: jf_core::Navigation::TopBar,
        home_layout: jf_core::HomeLayout::Compact,
        mini_player: jf_core::MiniPlayerSettings {
            layout: jf_core::MiniPlayerLayout::Cover,
            shape: jf_core::MiniPlayerShape::Capsule,
            size: jf_core::MiniPlayerSize::Custom,
            width: 260,
            height: 260,
            ..Default::default()
        },
        ..Default::default()
    };
    let loaded: WebSettings = serde_json::from_value(as_json(&core_settings)).unwrap();
    assert_eq!(loaded.radio_explore, jf_radio::Explore::Familiar);
    assert_eq!(
        (loaded.navigation, loaded.home_layout),
        (
            jf_web::settings::Navigation::TopBar,
            jf_web::settings::HomeLayout::Compact
        )
    );
    assert_eq!(as_json(&loaded.mini_player), as_json(&core_settings.mini_player));
    for navigation in [jf_core::Navigation::Rail, jf_core::Navigation::Sidebar] {
        let ours: jf_web::settings::Navigation = serde_json::from_value(as_json(&navigation)).unwrap();
        assert_eq!(as_json(&ours), as_json(&navigation));
    }
    // The streaming levels are the core's, with the same JSON.
    for (ours, core) in [
        (
            jf_web::quality::StreamingQuality::Auto,
            jf_core::StreamingQuality::Auto,
        ),
        (
            jf_web::quality::StreamingQuality::Lossless,
            jf_core::StreamingQuality::Lossless,
        ),
        (
            jf_web::quality::StreamingQuality::High,
            jf_core::StreamingQuality::High,
        ),
        (
            jf_web::quality::StreamingQuality::Normal,
            jf_core::StreamingQuality::Normal,
        ),
        (
            jf_web::quality::StreamingQuality::Low,
            jf_core::StreamingQuality::Low,
        ),
    ] {
        assert_eq!(as_json(&ours), as_json(&core));
    }
    assert_eq!(as_json(&loaded)["style"], "misty");
    for key in [
        "lyrics_scale",
        "lyrics_font",
        "lyrics_weight",
        "lyrics_colour",
        "word_by_word",
        "word_estimate",
        "animations",
    ] {
        assert_eq!(as_json(&loaded)[key], as_json(&core_settings)[key], "{key}");
    }
    // The three sizes of before v0.2.0 read the same on both sides.
    for size in ["small", "medium", "large"] {
        let old = serde_json::json!({ "lyrics_size": size });
        let ours: WebSettings = serde_json::from_value(old.clone()).unwrap();
        let core: jf_core::Settings = serde_json::from_value(old).unwrap();
        assert_eq!(ours.lyrics_scale, core.lyrics_scale, "{size}");
    }
    assert_eq!(as_json(&loaded)["lyrics_align"], "center");
    assert!((loaded.transparency - 0.2).abs() < 1e-6);
    assert!(loaded.crossfade.enabled);
}

/// The page lists the shortcut commands the core lists (ADR-0052), in its order, but for Downloads,
/// which is no place of the page.
#[test]
fn shortcut_keys_are_the_cores_commands() {
    use jf_core::{Shortcut, ShortcutCommand};
    use jf_web::look::{LookInputs, resolve};
    let commands = |list: &[Shortcut]| list.iter().map(|s| (s.command, s.group)).collect::<Vec<_>>();
    let mut core = commands(&jf_core::LookSnapshot::defaults(0).shortcuts);
    core.retain(|(command, _)| *command != ShortcutCommand::Downloads);
    let page = |mac| {
        let inputs = LookInputs {
            mac,
            ..LookInputs::default()
        };
        resolve(None, None, &inputs).shortcuts
    };
    assert_eq!(commands(&page(false)), core);
    assert_eq!(commands(&page(true)), core);
    // Its JSON has the names a plugin's schema uses.
    let play = as_json(&page(true)[0]);
    assert_eq!(play["command"], ShortcutCommand::PlayPause.id());
    assert_eq!(play["group"], "playback");
    assert_eq!(play["chords"][0]["caps"], serde_json::json!(["Space"]));
}

/// The lyrics' own font, weight and colour (ADR-0059) come out of the look as the core's do, with and without
/// Pro and while they are tried.
#[test]
fn the_lyrics_look_is_the_cores() {
    use jf_web::look::{LookInputs, resolve};
    use jf_web::settings::{LyricsColour, LyricsWeight};
    for (font, weight, colour) in [
        (None, None, None),
        (
            Some("serif"),
            Some(LyricsWeight::Heavy),
            Some(LyricsColour::Accent),
        ),
        (
            Some("Noto Sans"),
            None,
            Some(LyricsColour::Custom { rgb: 0x12_34_56 }),
        ),
    ] {
        for (pro, tried) in [(false, false), (true, false), (false, true)] {
            let inputs = LookInputs {
                lyrics_font: font.map(str::to_owned),
                lyrics_weight: weight,
                lyrics_colour: colour,
                pro,
                unlocks: jf_web::trial::Unlocks {
                    lyrics_weight: tried,
                    lyrics_colour: tried,
                    ..Default::default()
                },
                ..LookInputs::default()
            };
            let ours = resolve(None, None, &inputs);
            let shown = pro || tried;
            assert_eq!(
                ours.lyrics_weight,
                weight
                    .filter(|_| shown)
                    .map_or(jf_plugin_model::LyricsWeight::Bold, Into::into)
            );
            assert_eq!(
                ours.lyrics_highlight,
                colour
                    .filter(|_| shown)
                    .map_or(jf_plugin_model::Highlight::Artwork, Into::into)
            );
            assert_eq!(
                ours.lyrics_font_family.as_deref(),
                font.filter(|f| f.contains(' '))
            );
        }
    }
}

/// Lyrics with times for lines only get the same words as in the apps (ADR-0059 §4).
#[test]
fn estimated_words_are_the_cores() {
    let lyrics = jf_web::lyrics::from_file(
        "[00:01.00]First test line\n[00:03.00]走在纸灯笼下\n".as_bytes(),
        "a.lrc",
    )
    .unwrap();
    let ours = jf_web::lyrics::estimated(&lyrics.doc, Some(60_000)).unwrap();
    let core = lyrics.doc.with_estimated_words().unwrap();
    assert_eq!(ours.doc, core);
    assert_eq!(
        ours.timeline.word_starts,
        core.timeline_until(Some(60_000)).word_starts
    );
    assert_eq!(ours.timeline.word_starts.len(), 9);
    assert!(ours.timeline.word_held.iter().all(|held| !held));
    assert_eq!(
        jf_web::lyrics::estimated(&ours.doc, None),
        None,
        "they have words now"
    );
}

#[test]
fn what_customize_kept_of_the_lyrics_is_read_as_the_core_reads_it() {
    use jf_web::settings::{LyricsColour, LyricsFromCustomize, LyricsWeight, lyrics_from_customize};
    let read = |stored: serde_json::Value| lyrics_from_customize(&stored);
    assert_eq!(
        read(serde_json::json!({ "lyrics_weight": "bold", "highlight": "artwork" })),
        LyricsFromCustomize::default()
    );
    assert_eq!(
        read(serde_json::json!({
            "lyrics_weight": "semibold", "highlight": "custom", "highlight_colour": "#00A0ff"
        })),
        LyricsFromCustomize {
            lyrics_weight: Some(LyricsWeight::Semibold),
            lyrics_colour: Some(LyricsColour::Custom { rgb: 0x00A0FF }),
        }
    );
    assert_eq!(
        read(serde_json::json!({ "highlight": "custom", "highlight_colour": "red" })),
        LyricsFromCustomize::default()
    );
}

#[test]
fn library_text_rules_match_the_library() {
    for text in [
        "Beyoncé",
        "ＭＯＯＮ　Ｌｉｇｈｔ",
        "Sigur Rós",
        "ﬁre",
        "  a \t b  ",
        "が",
        "Ágætis byrjun",
        "Мусоргский",
        " The  Moon\tAgain ",
        "夜曲 さくら ガ",
        "か\u{3099}",
        "한국어 노래",
        "\u{1100}\u{1161}",
    ] {
        assert_eq!(
            jf_web::library::normalize(text),
            jf_library::rules::normalize(text),
            "{text:?}"
        );
    }
    for text in [
        "A; B",
        "A；B",
        "A / B",
        "AC/DC",
        "A feat. B",
        "A Feat B",
        "A ft. B; C",
        "A (feat. B)",
        "A [featuring B / C]",
        "Simon & Garfunkel",
        "Earth, Wind & Fire",
        "Defeated",
        "feat. B",
        "",
    ] {
        assert_eq!(
            jf_web::library::split_artists(text),
            jf_library::rules::split_artists(text),
            "{text:?}"
        );
    }
    // Now Playing's artist line (ADR-0038 §3): the same spans, and the same pieces for the same
    // artists (ids stand for the library's).
    for text in [
        "A feat. B",
        "A [featuring B / C]",
        " A ; b ",
        "Simon & Garfunkel",
        "AC/DC",
        "",
    ] {
        assert_eq!(
            jf_web::library::split_artist_spans(text),
            jf_library::rules::split_artist_spans(text),
            "{text:?}"
        );
    }
    let names = ["A", "b", "C"];
    for (text, credited) in [
        (Some("A feat. B"), &names[..2]),
        (Some("A (feat. b) / C"), &names[..]),
        (Some("The A"), &names[..1]),
        (Some("Various"), &names[..2]),
        (Some("A; X"), &names[..1]),
        (None, &names[1..2]),
        (Some("Solo"), &names[..0]),
    ] {
        let ours: Vec<(String, Option<String>)> = jf_web::library::artist_pieces(
            text,
            &credited
                .iter()
                .map(|n| (n.to_lowercase(), (*n).to_owned()))
                .collect::<Vec<_>>(),
        )
        .into_iter()
        .map(|p| (p.text, p.artist))
        .collect();
        let core: Vec<(String, Option<String>)> = jf_library::rules::artist_pieces(
            text,
            &credited
                .iter()
                .enumerate()
                .map(|(i, n)| (i as i64, (*n).to_owned()))
                .collect::<Vec<_>>(),
        )
        .into_iter()
        .map(|p| (p.text, p.artist.map(|i| credited[i as usize].to_lowercase())))
        .collect();
        assert_eq!(ours, core, "{text:?}");
    }
}
