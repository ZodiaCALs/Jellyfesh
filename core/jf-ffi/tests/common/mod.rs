//! Shared test helpers: generated audio, and one value of every core type a UI sees, with every
//! optional field filled so conversions cannot skip one unnoticed.
//!
//! Maps hold at most one entry, so their JSON is the same on every run.

#![allow(dead_code)] // each test binary uses a different part

use std::collections::BTreeMap;
use std::f32::consts::TAU;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use jf_core as jf;
use jf_lyrics::{Agent, AgentKind, AuxLine, Direction, Format, SourceInfo, Timing};
use jf_session::SourceTrack;

/// Writes a stereo 16-bit sine tone.
pub fn sine_wav(path: &Path, rate: u32, freq: f32, seconds: f32) {
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(path, spec).unwrap();
    let frames = (rate as f32 * seconds) as u32;
    for i in 0..frames {
        let v = ((TAU * freq * i as f32 / rate as f32).sin() * 0.25 * f32::from(i16::MAX)) as i16;
        w.write_sample(v).unwrap();
        w.write_sample(v).unwrap();
    }
    w.finalize().unwrap();
}

/// `tests/contract/core-scenario.json`, the end-to-end scenario every binding replays.
pub fn scenario() -> serde_json::Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/contract/core-scenario.json");
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// Writes the scenario's tones into `dir/music` and returns that folder.
pub fn write_tones(dir: &Path, scenario: &serde_json::Value) -> PathBuf {
    let music = dir.join("music");
    std::fs::create_dir_all(&music).unwrap();
    let rate = scenario["sample_rate"].as_u64().unwrap() as u32;
    for tone in scenario["tones"].as_array().unwrap() {
        sine_wav(
            &music.join(tone["file"].as_str().unwrap()),
            rate,
            tone["frequency_hz"].as_f64().unwrap() as f32,
            tone["seconds"].as_f64().unwrap() as f32,
        );
    }
    music
}

/// The scenario's strings at `pointer` (a JSON pointer such as `/expect/now_playing_titles`).
pub fn strings(scenario: &serde_json::Value, pointer: &str) -> Vec<String> {
    scenario
        .pointer(pointer)
        .and_then(|v| v.as_array())
        .unwrap_or_else(|| panic!("{pointer} is not a list"))
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect()
}

pub fn source_track() -> SourceTrack {
    SourceTrack {
        plugin: "org.jellyfesh.subsonic".into(),
        id: "tr-7".into(),
        title: "Tidal Hymn".into(),
        artist: Some("Sample Artist".into()),
        album: Some("Sample Album".into()),
        duration_ms: Some(201_000),
        artwork_url: Some("https://music.example/art/7.jpg".into()),
        isrc: Some("XX0000000007".into()),
        artist_id: Some("ar-3".into()),
        album_id: Some("al-9".into()),
    }
}

pub fn track_refs() -> Vec<jf::TrackRef> {
    vec![
        jf::TrackRef::Library(42),
        jf::TrackRef::File(PathBuf::from("/music/Night Swim/01 Lantern.flac")),
        jf::TrackRef::Source(source_track()),
    ]
}

pub fn collections() -> Vec<jf::Collection> {
    vec![
        jf::Collection::Album { id: 3 },
        jf::Collection::Artist { id: 4 },
        jf::Collection::Playlist { id: 5 },
        jf::Collection::Favorites,
        jf::Collection::Songs {
            sort: jf::TrackSort::Title,
            descending: true,
        },
        jf::Collection::Tracks { tracks: track_refs() },
        jf::Collection::Source {
            plugin: "org.jellyfesh.jellyfin".into(),
            id: "album-9".into(),
            item_kind: jf::ItemKind::Album,
        },
        jf::Collection::Source {
            plugin: "org.jellyfesh.spotify".into(),
            id: "playlist-3".into(),
            item_kind: jf::ItemKind::Playlist,
        },
        jf::Collection::LikedSongs {
            plugin: "org.jellyfesh.jellyfin".into(),
        },
    ]
}

/// Every page kind a Refresh takes (ADR-0044).
pub fn refresh_pages() -> Vec<jf::RefreshPage> {
    use jf::RefreshPage::*;
    vec![
        Home { for_you: true },
        Home { for_you: false },
        ForYou,
        Songs,
        Albums,
        Artists,
        Playlists,
        Favourites,
        Playlist { id: 5 },
        Album { id: 3 },
        Artist { id: 4 },
        Search {
            query: "lantern".into(),
            scope: jf::SearchScope::All,
        },
        Search {
            query: "lantern".into(),
            scope: jf::SearchScope::Plugin {
                id: "org.jellyfesh.jellyfin".into(),
            },
        },
        Discover {
            source: "library".into(),
        },
        Source {
            plugin: "org.jellyfesh.jellyfin".into(),
            node: Some("playlist-3".into()),
            item_kind: Some(jf::ItemKind::Playlist),
        },
        Source {
            plugin: "org.jellyfesh.jellyfin".into(),
            node: None,
            item_kind: None,
        },
    ]
}

pub fn eq() -> jf::EqSettings {
    jf::EqSettings {
        enabled: true,
        preamp_db: -1.5,
        bands: vec![
            jf::EqBand::low_shelf(80.0, 3.0, 0.7),
            jf::EqBand::peaking(1_000.0, -2.5, 1.41),
            jf::EqBand {
                enabled: false,
                ..jf::EqBand::high_shelf(8_000.0, 1.0, 0.7)
            },
        ],
    }
}

pub fn settings() -> jf::Settings {
    jf::Settings {
        appearance: jf::AppearancePref::Dark,
        style: jf::BackdropStyle::Misty,
        app_icon: "steel".into(),
        hue_source: jf::HueSource::Fixed { hue: 212.5 },
        reduce_effects: true,
        transparency: 0.25,
        lyrics_scale: 1.25,
        lyrics_align: jf::LyricsAlign::Center,
        show_translation: false,
        show_romanization: true,
        crossfade: jf::CrossfadeSettings {
            enabled: true,
            duration_ms: 4_000,
            album_continuity: false,
        },
        replaygain_mode: jf::ReplayGainMode::Album,
        preamp_db: 2.5,
        eq: eq(),
        output_device: Some("USB DAC".into()),
        resume_on_launch: true,
        watch_folders: false,
        allow_community_plugins: true,
        check_for_updates: false,
        show_lyrics_bar: false,
        desktop_lyrics: true,
        streaming_quality: jf::StreamingQuality::High,
        downloads: jf::DownloadSettings {
            folder: Some("/home/listener/Music/Jellyfesh".into()),
            quality: jf::DownloadQuality::Normal,
            name_template: "{artist}/{album}/{disc}-{track} {title}".into(),
            add_missing_tags: true,
            tags: jf::DownloadTags {
                genre: false,
                lyrics: false,
                ..jf::DownloadTags::default()
            },
            save_lrc_files: true,
            save_cover_image: true,
            wifi_only: false,
            at_once: 3,
            ask_each_time: false,
        },
        mini_player: jf::MiniPlayerSettings {
            keep_on_top: false,
            open_when_window_closed: true,
            show_lyrics_line: false,
            android_pip: true,
            layout: jf::MiniPlayerLayout::Cover,
            shape: jf::MiniPlayerShape::Capsule,
            size: jf::MiniPlayerSize::Custom,
            width: 260,
            height: 260,
            hide_at_edge: false,
        },
        now_playing_background: jf::NowPlayingBackground::BlurredCover,
        panel_material: jf::PanelMaterial::Frosted,
        radio_explore: jf::RadioExplore::Adventurous,
        glass_style: jf::GlassStyle::Smoked,
        fluid_motion: jf::FluidMotion::Lively,
        vinyl: true,
        welcome_seen: true,
        plugin_guide_seen: true,
        opening_animation: false,
        navigation: jf::Navigation::TopBar,
        home_layout: jf::HomeLayout::Compact,
        lyrics_gradual: false,
        lyrics_font: Some("Noto Serif CJK SC".into()),
        lyrics_weight: Some(jf::LyricsWeight::Semibold),
        lyrics_colour: Some(jf::LyricsHighlight::Custom { rgb: 0x00ff_5a5f }),
        word_by_word: false,
        word_rise: false,
        word_grow: false,
        word_estimate: true,
        animations: jf::Animations::Calm,
        proxy: jf::ProxySettings {
            mode: jf::ProxyMode::Custom,
            address: "socks5://127.0.0.1:1080".into(),
            name: "listener".into(),
            has_password: true,
        },
    }
}

/// Every command, once.
pub fn commands() -> Vec<jf::Command> {
    use jf::Command::*;
    let mut out = vec![
        PlayTracks {
            tracks: track_refs(),
            start: 1,
        },
        Enqueue {
            tracks: track_refs(),
            play_next: true,
        },
        RemoveFromQueue { uid: 7 },
        MoveInQueue { uid: 7, to: 2 },
        JumpTo { uid: 9 },
        ClearQueue,
        SetShuffle { on: true },
        SetRepeat {
            mode: jf::RepeatMode::One,
        },
        Play,
        Pause,
        TogglePlayPause,
        Stop,
        Next,
        Previous,
        Seek { position_ms: 61_500 },
        SetVolume { volume: 0.75 },
        SetEq { eq: eq() },
        SetReplayGain {
            mode: jf::ReplayGainMode::Track,
            preamp_db: -3.0,
        },
        AddRoot {
            path: "/music".into(),
        },
        RemoveRoot {
            path: "/old music".into(),
        },
        Rescan,
    ];
    out.extend(collections().into_iter().map(|collection| PlayCollection {
        collection,
        start: 2,
        shuffle: true,
    }));
    out.extend([
        EnqueueCollection {
            collection: jf::Collection::Album { id: 3 },
            play_next: false,
        },
        SetSettings { settings: settings() },
        SetMuted { muted: true },
        SetCrossfade {
            crossfade: jf::CrossfadeSettings::default(),
        },
        SetOutputDevice { name: None },
        SetOutputDevice {
            name: Some("Speakers".into()),
        },
        RefreshDevices,
        CreatePlaylist {
            name: "Evening".into(),
            tracks: track_refs(),
        },
        RenamePlaylist {
            id: 5,
            name: "Late evening".into(),
        },
        DeletePlaylist { id: 5 },
        AddToPlaylist {
            id: 5,
            tracks: vec![jf::TrackRef::Library(1)],
        },
        AddCollectionToPlaylist {
            id: 5,
            collection: jf::Collection::Album { id: 3 },
        },
        AddCollectionToPlaylist {
            id: 5,
            collection: jf::Collection::Source {
                plugin: "org.jellyfesh.jellyfin".into(),
                id: "playlist-9".into(),
                item_kind: jf::ItemKind::Playlist,
            },
        },
        RemoveFromPlaylist {
            id: 5,
            entries: vec![11, 12],
        },
        MovePlaylistEntry {
            id: 5,
            entry: 11,
            to: 0,
        },
        ImportPlaylist {
            path: "/lists/mix.m3u8".into(),
        },
        SetFavorite {
            track: jf::TrackRef::Library(42),
            favorite: true,
        },
        InstallPlugin {
            path: "/downloads/subsonic.jfpkg".into(),
        },
        UninstallPlugin { id: "org.x".into() },
        SetPluginEnabled {
            id: "org.x".into(),
            enabled: false,
        },
        SetPluginSettings {
            id: "org.x".into(),
            settings_json: r#"{"server":"https://music.example"}"#.into(),
        },
        AllowCommunityPlugins,
        BeginLogin {
            plugin: "org.x".into(),
            method: jf::AuthMethod::PasswordExchange,
        },
        ConnectSource {
            preset: "navidrome".into(),
            address: Some("http://192.168.1.20:4533".into()),
            method: jf::AuthMethod::PasswordExchange,
        },
        ConnectSource {
            preset: "jellyfin".into(),
            address: None,
            method: jf::AuthMethod::Qr,
        },
        SubmitLogin {
            plugin: "org.x".into(),
            flow: 3,
            fields: vec![("username".into(), "listener".into())],
        },
        CancelLogin {
            plugin: "org.x".into(),
            flow: 3,
        },
        Logout {
            plugin: "org.x".into(),
        },
        AddAccount {
            plugin: "org.x".into(),
            method: jf::AuthMethod::Qr,
        },
        SwitchAccount {
            plugin: "org.x".into(),
            account: "a2".into(),
        },
        SignOutAccount {
            plugin: "org.x".into(),
            account: "a1".into(),
        },
        Search {
            query: "harbor".into(),
            scope: jf::SearchScope::All,
        },
        Search {
            query: "harbor".into(),
            scope: jf::SearchScope::Library,
        },
        Search {
            query: "harbor".into(),
            scope: jf::SearchScope::Plugin { id: "org.x".into() },
        },
        Browse {
            plugin: "org.x".into(),
            node: Some("artists".into()),
            page: 2,
        },
        Browse {
            plugin: "org.x".into(),
            node: None,
            page: 0,
        },
    ]);
    for method in [
        jf::AuthMethod::Qr,
        jf::AuthMethod::Oauth,
        jf::AuthMethod::CookieImport,
        jf::AuthMethod::ApiKey,
    ] {
        out.push(BeginLogin {
            plugin: "org.y".into(),
            method,
        });
    }
    out.push(SetSettings {
        settings: jf::Settings {
            hue_source: jf::HueSource::Artwork,
            appearance: jf::AppearancePref::Light,
            style: jf::BackdropStyle::Artwork,
            replaygain_mode: jf::ReplayGainMode::Off,
            ..jf::Settings::default()
        },
    });
    out.push(SetRepeat {
        mode: jf::RepeatMode::All,
    });
    out.push(SetRepeat {
        mode: jf::RepeatMode::Off,
    });
    for action in [
        jf::RemoteAction::Refresh,
        jf::RemoteAction::Transfer {
            device: "phone".into(),
        },
        jf::RemoteAction::SetVolume { percent: 40 },
        jf::RemoteAction::End,
    ] {
        out.push(Remote { action });
    }
    out.extend([
        MakeLyrics {
            song: jf::SongRef::Current,
        },
        MakeLyrics {
            song: jf::SongRef::Library { id: 42 },
        },
        CancelLyrics { job: 3 },
        DeleteMadeLyrics {
            song: jf::SongRef::Library { id: 42 },
        },
        AllowAudioUpload {
            plugin: "org.jellyfesh.ai-lyrics".into(),
            origin: "https://api.example.com".into(),
        },
        RevokeAudioUpload {
            plugin: "org.jellyfesh.ai-lyrics".into(),
            origin: "https://api.example.com".into(),
        },
        ChooseSpeechModel {
            id: "small-q5_1".into(),
        },
        DownloadSpeechModel { id: "base".into() },
        CancelSpeechModelDownload { id: "base".into() },
        DeleteSpeechModel { id: "tiny".into() },
        ResetPluginSettings {
            plugin: "org.jellyfesh.customize".into(),
        },
        EnterCode {
            code: "INVNT-EDTST-C0DE0-00000".into(),
        },
        RemoveCode,
        CheckCode,
        SignInDevice,
        PutOffSignIn,
        LookForAccounts,
        SignInAccount {
            name: "Taro".into(),
            password: "an invented password".into(),
            instead_of: None,
        },
        SignInAccount {
            name: "Taro".into(),
            password: "an invented password".into(),
            instead_of: Some("fedcba9876543210fedcba9876543210".into()),
        },
        MakeAccount {
            name: "山田太郎".into(),
            password: "an invented password".into(),
            code: Some("INVNT-EDTST-C0DE0-00000".into()),
        },
        MakeAccount {
            name: "Taro".into(),
            password: "an invented password".into(),
            code: None,
        },
        LeaveAccount,
        ChangeAccountPassword {
            current: "an invented password".into(),
            new: "another invented one".into(),
        },
        LoadAccountDevices,
        SignOutAccountDevices {
            device: Some("fedcba9876543210fedcba9876543210".into()),
        },
        SignOutAccountDevices { device: None },
        DeleteAccount {
            password: "an invented password".into(),
        },
        ForgetAccountError,
        CheckForUpdates,
        Discover {
            source: "library".into(),
        },
        Discover {
            source: "org.x".into(),
        },
    ]);
    for item in item_refs() {
        out.push(Details { item: item.clone() });
        out.push(Comments {
            item,
            page: Some("2".into()),
        });
    }
    out.push(Comments {
        item: jf::ItemRef::Track { id: 42 },
        page: None,
    });
    out.extend([
        SetNetworkState {
            online: true,
            metered: true,
        },
        SetProxyPassword {
            password: "invented-word".into(),
        },
        SearchMore {
            plugin: "org.x".into(),
            kind: jf::ItemKind::Album,
            cursor: "20".into(),
        },
        RefreshSourceLibrary { plugin: None },
        RefreshForYou { plugin: None },
        RefreshForYou {
            plugin: Some("org.x".into()),
        },
        CancelPlaylistImport {
            request: jf::CommandId(31),
        },
        RefreshSourceLibrary {
            plugin: Some("org.x".into()),
        },
        SourceLibraryMore {
            plugin: "org.x".into(),
            part: jf::SourceLibraryPart::LikedSongs,
            cursor: "100".into(),
        },
        SavePlaylistCopy {
            plugin: "org.x".into(),
            id: "pl:1".into(),
            name: "Evening (copy)".into(),
        },
        Download {
            target: jf::DownloadTarget::Track {
                track: jf::TrackRef::Source(source_track()),
            },
            choices: None,
        },
        Download {
            target: jf::DownloadTarget::Collection {
                plugin: "org.jellyfesh.jellyfin".into(),
                id: "album-9".into(),
                item_kind: jf::ItemKind::Album,
            },
            choices: None,
        },
        // With the Download sheet's choices (ADR-0041): another folder, High quality, the
        // cover file, every tag but the genre, kept for next time.
        Download {
            target: jf::DownloadTarget::Collection {
                plugin: "org.jellyfesh.jellyfin".into(),
                id: "album-9".into(),
                item_kind: jf::ItemKind::Album,
            },
            choices: Some(Box::new(jf::DownloadChoices {
                folder: Some("/home/listener/Music/Gifts".into()),
                quality: jf::DownloadQuality::High,
                add_missing_tags: true,
                tags: jf::DownloadTags {
                    genre: false,
                    ..jf::DownloadTags::default()
                },
                save_lrc_files: false,
                save_cover_image: true,
                use_next_time: true,
                dont_ask_again: false,
            })),
        },
        CancelDownload { id: 4 },
        RetryDownload { id: 5 },
        RemoveDownload { id: 6 },
        RemoveAllDownloads,
    ]);
    for by in [
        jf::GroupBy::Language,
        jf::GroupBy::Singer,
        jf::GroupBy::Style,
        jf::GroupBy::Mood,
    ] {
        out.push(GroupSongs {
            collection: jf::Collection::Playlist { id: 5 },
            by,
        });
    }
    out.extend([
        GroupSongs {
            collection: jf::Collection::Source {
                plugin: "org.jellyfesh.subsonic".into(),
                id: "pl:7".into(),
                item_kind: jf::ItemKind::Playlist,
            },
            by: jf::GroupBy::Mood,
        },
        CancelGrouping,
        SortPlaylistByGroups { id: 5 },
        MakeGroupPlaylists {
            names: vec![
                jf::GroupName {
                    group: "ja".into(),
                    name: "Drive – Japanese".into(),
                },
                jf::GroupName {
                    group: "zxx".into(),
                    name: "Drive – Instrumental".into(),
                },
            ],
        },
        ChooseTextModel {
            id: "granite-107m-multilingual".into(),
        },
        DownloadTextModel {
            id: "granite-107m-multilingual".into(),
        },
        CancelTextModelDownload {
            id: "granite-107m-multilingual".into(),
        },
        DeleteTextModel {
            id: "granite-107m-multilingual".into(),
        },
        ClearSortingResults,
        StartRadio,
        StopRadio,
        CancelCollectionLoading {
            request: jf::CommandId(31),
        },
        TrySettings { settings: settings() },
        TryPluginSettings {
            id: "org.jellyfesh.customize".into(),
            settings_json: r#"{"corners":1.5,"typeface":"Avenir Next"}"#.into(),
        },
        KeepTrial,
        UndoTrial,
    ]);
    out.extend(refresh_pages().into_iter().map(|page| Refresh { page }));
    out
}

pub fn ai_sorting() -> jf::AiSortingSnapshot {
    let song = |position, track: jf::TrackRef, entry, basis, confidence| jf::GroupedSong {
        position,
        track,
        entry,
        basis,
        confidence,
    };
    let facet = |by, need| jf::AiSortingFacet { by, need };
    let model = |id: &str, name: &str, bytes, state| jf::TextModelState {
        note: Some(jf::ModelNote::Texts),
        memory_bytes: 50_000_000,
        languages: 12,
        ..jf::TextModelState::new(id, name, bytes, state)
    };
    jf::AiSortingSnapshot {
        version: 4,
        available: true,
        plugin: Some("org.jellyfesh.ai-sorting".into()),
        engine: Some("Granite Multilingual on this device".into()),
        facets: vec![
            facet(jf::GroupBy::Language, jf::AiSortingNeed::Nothing),
            facet(jf::GroupBy::Singer, jf::AiSortingNeed::Pro),
            facet(
                jf::GroupBy::Style,
                jf::AiSortingNeed::Unavailable {
                    reason: "AI Sorting is not installed or is turned off".into(),
                },
            ),
            facet(
                jf::GroupBy::Mood,
                jf::AiSortingNeed::Model {
                    id: "granite-107m-multilingual".into(),
                    name: "Granite Multilingual".into(),
                    bytes: 73_400_320,
                },
            ),
        ],
        models: vec![
            jf::TextModelState {
                recommended: true,
                next: true,
                ..model(
                    "granite-107m-multilingual",
                    "Granite Multilingual",
                    73_400_320,
                    jf::TextModelStatus::Downloading { fraction: 0.35 },
                )
            },
            jf::TextModelState {
                kept_bytes: 1,
                ..model("a", "A", 1, jf::TextModelStatus::NotDownloaded)
            },
            jf::TextModelState {
                in_use: true,
                language: Some("ja".into()),
                languages: 1,
                ..model("b", "B", 2, jf::TextModelStatus::Ready)
            },
            jf::TextModelState {
                note: None,
                ..model(
                    "c",
                    "C",
                    3,
                    jf::TextModelStatus::Failed {
                        message: "the download was cut off".into(),
                    },
                )
            },
        ],
        grouping: Some(Arc::new(jf::Grouping {
            id: 2,
            collection: jf::Collection::Playlist { id: 5 },
            by: jf::GroupBy::Language,
            state: jf::GroupingState::Done,
            can_sort_playlist: true,
            can_make_playlists: true,
            groups: vec![
                jf::SongGroup {
                    key: "ja".into(),
                    name: None,
                    songs: vec![
                        song(
                            0,
                            jf::TrackRef::Library(42),
                            Some(11),
                            jf::GroupBasis::Lyrics,
                            0.9,
                        ),
                        song(
                            2,
                            jf::TrackRef::Library(43),
                            Some(13),
                            jf::GroupBasis::Artist,
                            0.6,
                        ),
                    ],
                },
                jf::SongGroup {
                    key: "tag:City Pop".into(),
                    name: Some("City Pop".into()),
                    songs: vec![song(
                        1,
                        jf::TrackRef::Library(44),
                        Some(12),
                        jf::GroupBasis::Tag,
                        1.0,
                    )],
                },
                jf::SongGroup {
                    key: "und".into(),
                    name: None,
                    songs: vec![song(
                        3,
                        jf::TrackRef::Library(45),
                        Some(14),
                        jf::GroupBasis::Title,
                        0.0,
                    )],
                },
            ],
        })),
    }
}

/// The grouping states, for the event samples.
pub fn grouping_states() -> Vec<jf::GroupingState> {
    vec![
        jf::GroupingState::Running { progress: 0.42 },
        jf::GroupingState::Failed {
            message: "cancelled".into(),
        },
        jf::GroupingState::Cancelled,
    ]
}

/// For You with a loaded shelf, one loading after a failure, and a Because You Played shelf.
/// Radio on, with liked songs to start from, finding more.
/// A trial of Customize's settings and two looks, one of them Pro, kept once Pro is active.
pub fn trial() -> jf::TrialSnapshot {
    jf::TrialSnapshot {
        version: 5,
        active: true,
        changes: vec![
            jf::TrialChange::Theme,
            jf::TrialChange::GlassStyle,
            jf::TrialChange::Plugin,
        ],
        plugin: Some("org.jellyfesh.customize".into()),
        plugin_settings_json: Some(r#"{"corners":1.5,"glass":1}"#.into()),
        needs_pro: true,
        keeping: true,
    }
}

pub fn radio() -> jf::RadioSnapshot {
    jf::RadioSnapshot {
        version: 3,
        on: true,
        seeds: 12,
        finding: true,
    }
}

pub fn for_you() -> jf::ForYouSnapshot {
    jf::ForYouSnapshot {
        version: 4,
        sources: vec![
            jf::ForYouSource {
                plugin: "org.x".into(),
                name: "Example Source".into(),
                attribution: Some("Example".into()),
                items: vec![source_item()],
                refreshed_at_ms: Some(1_700_000_000_000),
                loading: false,
                error: None,
            },
            jf::ForYouSource {
                plugin: "org.y".into(),
                name: "Other Source".into(),
                attribution: None,
                items: Vec::new(),
                refreshed_at_ms: None,
                loading: true,
                error: Some("the service did not answer".into()),
            },
        ],
        because: vec![jf::BecauseYouPlayed {
            artist: "Night Swim".into(),
            items: vec![source_item()],
        }],
        because_loading: false,
        because_refreshed_at_ms: Some(1_700_000_000_000),
    }
}

/// Every kind of source library list, with a playlist the source lists only in its own app.
pub fn source_library() -> jf::SourceLibrarySnapshot {
    let entry = |item: jf::SourceItem, owned, songs_listed| jf::SourceLibraryEntry {
        item,
        owned,
        songs_listed,
    };
    let playlist = jf::SourceItem {
        source: "org.x".into(),
        kind: jf::ItemKind::Playlist,
        id: "pl:1".into(),
        track: None,
        ..source_item()
    };
    jf::SourceLibrarySnapshot {
        version: 3,
        sources: vec![jf::SourceLibrary {
            plugin: "org.x".into(),
            name: "Example Source".into(),
            attribution: Some("Example".into()),
            lists: vec![
                jf::SourceLibraryList {
                    part: jf::SourceLibraryPart::LikedSongs,
                    entries: vec![entry(source_item(), false, true)],
                    total: Some(250),
                    next: Some("100".into()),
                    refreshed_at_ms: Some(1_700_000_000_000),
                    loading: true,
                    error: Some("the service did not answer".into()),
                },
                jf::SourceLibraryList {
                    part: jf::SourceLibraryPart::Playlists,
                    entries: vec![entry(playlist.clone(), true, true), entry(playlist, false, false)],
                    total: None,
                    next: None,
                    refreshed_at_ms: None,
                    loading: false,
                    error: None,
                },
            ],
        }],
    }
}

/// Downloads in every state.
pub fn downloads() -> jf::DownloadsSnapshot {
    let item = |id, state| jf::DownloadItem {
        id,
        track: source_track(),
        source: "Example Source".into(),
        state,
        bytes_done: 1_024,
        bytes_total: Some(4_096),
        path: Some("/home/listener/Music/Jellyfesh/Sample Artist/Night Swim/01 Lantern.flac".into()),
        library_id: Some(42),
        original: true,
    };
    jf::DownloadsSnapshot {
        version: 7,
        folder: "/home/listener/Music/Jellyfesh".into(),
        items: vec![
            item(1, jf::DownloadState::Queued),
            item(2, jf::DownloadState::Downloading),
            item(3, jf::DownloadState::Done),
            item(
                4,
                jf::DownloadState::Failed {
                    error: jf::DownloadError::NotAllowed {
                        service: "Jellyfin".into(),
                    },
                },
            ),
            item(
                5,
                jf::DownloadState::Failed {
                    error: jf::DownloadError::NotOffered {
                        service: "Spotify".into(),
                    },
                },
            ),
            item(
                6,
                jf::DownloadState::Failed {
                    error: jf::DownloadError::Network {
                        message: "connection reset".into(),
                    },
                },
            ),
            item(
                7,
                jf::DownloadState::Failed {
                    error: jf::DownloadError::Storage {
                        message: "the disk is full".into(),
                    },
                },
            ),
            item(
                8,
                jf::DownloadState::Failed {
                    error: jf::DownloadError::Preview {
                        service: "Example Source".into(),
                    },
                },
            ),
            item(
                9,
                jf::DownloadState::Failed {
                    error: jf::DownloadError::Protected {
                        service: "Example Source".into(),
                    },
                },
            ),
            item(
                8,
                jf::DownloadState::Failed {
                    error: jf::DownloadError::Other {
                        message: "the file was empty".into(),
                    },
                },
            ),
        ],
        bytes_used: 52_428_800,
        paused: Some(jf::DownloadsPaused::Metered),
    }
}

/// Every kind of item reference.
pub fn item_refs() -> Vec<jf::ItemRef> {
    vec![
        jf::ItemRef::Track { id: 42 },
        jf::ItemRef::Album { id: 3 },
        jf::ItemRef::Artist { id: 4 },
        jf::ItemRef::File {
            path: "/music/loose/Harbor.mp3".into(),
        },
        jf::ItemRef::Source {
            plugin: "org.x".into(),
            item_kind: jf::ItemKind::Album,
            id: "al:1".into(),
        },
    ]
}

/// The format of a sample FLAC file.
pub fn audio_format() -> jf::AudioFormat {
    jf::AudioFormat {
        codec: Some("flac".into()),
        sample_rate_hz: Some(96_000),
        bit_depth: Some(24),
        channels: Some(2),
        bitrate_kbps: Some(3_100),
        lossless: Some(true),
        quality: Some(jf::QualityLabel::HiResLossless),
    }
}

/// An AI Lyrics slice with a job in every stage and a model in every state.
pub fn ai_lyrics() -> jf::AiLyricsSnapshot {
    let job = |id, stage| jf::LyricsJob {
        id,
        title: "Lantern".into(),
        artist: Some("Sample Artist".into()),
        uid: Some(2),
        library_id: Some(42),
        stage,
    };
    let model = |id: &str, name: &str, bytes, state| jf::SpeechModelState {
        memory_bytes: 2 * bytes,
        languages: 99,
        ..jf::SpeechModelState::new(id, name, bytes, state)
    };
    /// Every line a model can have.
    const NOTES: [jf::ModelNote; 11] = [
        jf::ModelNote::Quickest,
        jf::ModelNote::Quick,
        jf::ModelNote::QuickEnglish,
        jf::ModelNote::Light,
        jf::ModelNote::Balanced,
        jf::ModelNote::Exact,
        jf::ModelNote::ExactQuick,
        jf::ModelNote::ExactFull,
        jf::ModelNote::MostExactLight,
        jf::ModelNote::MostExact,
        jf::ModelNote::Texts,
    ];
    let mut models = vec![
        model("tiny", "Tiny", 77_691_713, jf::SpeechModelStatus::NotDownloaded),
        jf::SpeechModelState {
            next: true,
            ..model(
                "base",
                "Base",
                147_951_465,
                jf::SpeechModelStatus::Downloading { fraction: 0.35 },
            )
        },
        jf::SpeechModelState {
            languages: 1,
            language: Some("en".into()),
            ..model(
                "base.en",
                "Base English",
                147_960_000,
                jf::SpeechModelStatus::NotDownloaded,
            )
        },
        jf::SpeechModelState {
            in_use: true,
            ..model(
                "small-q5_1",
                "Small Compact",
                190_085_487,
                jf::SpeechModelStatus::Ready,
            )
        },
        jf::SpeechModelState {
            kept_bytes: 123_456_789,
            recommended: true,
            ..model(
                "large-v3-turbo-q5_0",
                "Large Turbo Compact",
                574_041_195,
                jf::SpeechModelStatus::Failed {
                    message: "the download was cut off".into(),
                },
            )
        },
    ];
    for i in models.len()..NOTES.len() {
        let id = format!("invented-{i}");
        models.push(model(&id, &id, 1, jf::SpeechModelStatus::NotDownloaded));
    }
    for (model, note) in models.iter_mut().zip(NOTES) {
        model.note = Some(note);
    }
    jf::AiLyricsSnapshot {
        version: 3,
        available: true,
        plugin: Some("org.jellyfesh.ai-lyrics".into()),
        plan: Some(jf::AiLyricsPlan {
            mode: jf::AiLyricsMode::Online,
            engine: "whisper-1 at api.example.com".into(),
            upload_to: Some("https://api.example.com".into()),
            automatic: true,
        }),
        need: jf::AiLyricsNeed::Consent {
            origin: "https://api.example.com".into(),
        },
        jobs: vec![
            job(1, jf::LyricsJobStage::Waiting),
            job(2, jf::LyricsJobStage::ReadingAudio),
            job(
                3,
                jf::LyricsJobStage::Sending {
                    origin: "https://api.example.com".into(),
                },
            ),
            job(4, jf::LyricsJobStage::Recognising { fraction: 0.42 }),
            job(5, jf::LyricsJobStage::TimingWords),
            job(6, jf::LyricsJobStage::Done),
            job(
                7,
                jf::LyricsJobStage::Failed {
                    message: "the provider refused the key".into(),
                },
            ),
            jf::LyricsJob {
                uid: None,
                library_id: None,
                artist: None,
                ..job(8, jf::LyricsJobStage::Cancelled)
            },
        ],
        models,
        consents: vec![jf::AudioConsent {
            plugin: "org.jellyfesh.ai-lyrics".into(),
            origin: "https://api.example.com".into(),
        }],
    }
}

/// Every other need, for events.
pub fn ai_lyrics_needs() -> Vec<jf::AiLyricsNeed> {
    vec![
        jf::AiLyricsNeed::Nothing,
        jf::AiLyricsNeed::Pro,
        jf::AiLyricsNeed::SignIn,
        jf::AiLyricsNeed::Model {
            id: "base".into(),
            name: "Base".into(),
            bytes: 147_951_465,
        },
        jf::AiLyricsNeed::Unavailable {
            reason: "on-device recognition is not in this build".into(),
        },
    ]
}

/// A customised look with values off every default.
pub fn look() -> jf::LookSnapshot {
    jf::LookSnapshot {
        version: 2,
        corner_scale: 1.5,
        glass: 0.25,
        aurora: 0.5,
        typeface: jf::Typeface::Rounded,
        text_scale: 1.15,
        density: jf::Density::Roomy,
        lyrics_weight: jf::LyricsWeight::Heavy,
        lyrics_highlight: jf::LyricsHighlight::Custom { rgb: 0x00ff_8800 },
        sidebar: vec![jf::Place::Songs, jf::Place::Home, jf::Place::Search],
        home: vec![jf::HomeSection::Favourites, jf::HomeSection::Summary],
        now_playing: jf::NowPlayingLayout::Lyrics,
        mini_player: jf::MiniPlayerStyle::Floating,
        customized: true,
        plugin: Some("org.jellyfesh.customize".into()),
        font_family: Some("Avenir Next".into()),
        glass_style: jf::GlassStyle::Smoked,
        glass_recipe: jf::glass_recipe(jf::GlassStyle::Smoked),
        backdrop: jf::NowPlayingBackground::Fluid,
        fluid: Some(jf::fluid_spec(jf::FluidMotion::Lively)),
        vinyl: true,
        mini_window: mini_window(),
        shortcuts: shortcuts(),
        lyrics_typeface: jf::Typeface::Serif,
        lyrics_font_family: Some("Noto Serif CJK SC".into()),
    }
}

/// A command with a recorded key, one with its platform's two, and one with none. The same on
/// every system, where `LookSnapshot::defaults` has the system's own.
pub fn shortcuts() -> Vec<jf::Shortcut> {
    let back = |text: &str, caps: &[&str], alt: bool, key: &str| jf::ShortcutChord {
        text: text.into(),
        caps: caps.iter().map(|cap| (*cap).to_owned()).collect(),
        ctrl: false,
        cmd: false,
        alt,
        shift: false,
        key: key.into(),
        while_typing: false,
    };
    vec![
        jf::Shortcut {
            command: jf::ShortcutCommand::Like,
            group: jf::ShortcutGroup::Playback,
            chords: vec![shortcut_chord()],
            changed: true,
        },
        jf::Shortcut {
            command: jf::ShortcutCommand::Back,
            group: jf::ShortcutGroup::Go,
            chords: vec![
                back("Esc", &["Esc"], false, "Esc"),
                back("Alt+Left", &["Alt", "←"], true, "Left"),
            ],
            changed: false,
        },
        jf::Shortcut {
            command: jf::ShortcutCommand::Queue,
            group: jf::ShortcutGroup::View,
            chords: vec![],
            changed: false,
        },
    ]
}

/// Their rows in Customize's settings form.
pub fn shortcut_rows() -> Vec<jf::ShortcutRow> {
    shortcuts()
        .into_iter()
        .map(|shortcut| jf::ShortcutRow {
            setting: format!("shortcut_{}", shortcut.command.id()),
            shortcut,
        })
        .collect()
}

/// ⌃⇧⌘K, which works while a text field has the focus.
pub fn shortcut_chord() -> jf::ShortcutChord {
    jf::ShortcutChord {
        text: "Ctrl+Cmd+Shift+K".into(),
        caps: ["⌃", "⇧", "⌘", "K"].map(str::to_owned).to_vec(),
        ctrl: true,
        cmd: true,
        alt: false,
        shift: true,
        key: "K".into(),
        while_typing: true,
    }
}

/// Ctrl+Alt+Л on a Russian keyboard.
pub fn pressed_key() -> jf::PressedKey {
    jf::PressedKey {
        ctrl: true,
        cmd: false,
        alt: true,
        shift: false,
        key: "л".into(),
        shifted: "Л".into(),
        latin: "k".into(),
    }
}

pub fn shortcut_choices() -> Vec<jf::ShortcutChoice> {
    vec![
        jf::ShortcutChoice::Press { key: pressed_key() },
        jf::ShortcutChoice::NoKey,
        jf::ShortcutChoice::Reset,
    ]
}

pub fn shortcut_answers() -> Vec<jf::ShortcutAnswer> {
    let changes = vec![jf::ShortcutChange {
        setting: "shortcut_like".into(),
        value: "Ctrl+Cmd+Shift+K".into(),
    }];
    vec![
        jf::ShortcutAnswer::Waiting,
        jf::ShortcutAnswer::Cancelled,
        jf::ShortcutAnswer::Done {
            changes: changes.clone(),
        },
        jf::ShortcutAnswer::InUse {
            chord: shortcut_chord(),
            by: jf::ShortcutCommand::Repeat,
            changes,
        },
        jf::ShortcutAnswer::Refused {
            chord: Some(shortcut_chord()),
            reason: jf::ShortcutRefusal::System,
        },
        jf::ShortcutAnswer::Refused {
            chord: None,
            reason: jf::ShortcutRefusal::UnknownKey,
        },
    ]
}

/// A thin capsule dragged long, in a look with rounder corners and larger text.
pub fn mini_window() -> jf::MiniWindow {
    jf::MiniWindow {
        layout: jf::MiniPlayerLayout::Bar,
        shape: jf::MiniPlayerShape::Capsule,
        lyrics_line: false,
        hide_at_edge: true,
        corner_scale: 1.5,
        text_scale: 1.15,
        ..jf::LookSnapshot::defaults(0).mini_window
    }
    .sized(560.0, 72.0)
}

/// A code checked on 2026-12-08 whose last check failed: Pro stays on until 2026-12-22.
pub fn pro_code(state: jf::CodeState) -> jf::ProCodeStatus {
    jf::ProCodeStatus {
        suffix: "ABCDE".into(),
        state,
        checked_at_ms: 1_796_688_000_000,
        until_ms: Some(1_797_897_600_000),
        problem: Some(jf::CodeProblem::Offline),
        check_at_launch: true,
        expires_ms: None,
        signed_in: false,
    }
}

pub fn pro() -> jf::ProSnapshot {
    jf::ProSnapshot {
        version: 4,
        active: true,
        source: jf::ProSource::Code {
            suffix: "ABCDE".into(),
        },
        preview: false,
        stores: vec![jf::Store::MicrosoftStore],
        codes: true,
        code: Some(pro_code(jf::CodeState::Unchecked)),
        entering: false,
        code_error: Some(jf::CodeError::NotListed),
        devices_in_use: None,
        signs_in: false,
        sign_in: None,
        accounts: true,
        account: None,
        account_task: None,
        account_error: None,
        account_wait_ms: None,
        account_devices: None,
        sign_up: None,
    }
}

/// An account whose Pro comes from a code, until 2027-01-07 (ADR-0057).
pub fn account(state: jf::AccountState) -> jf::ProAccount {
    jf::ProAccount {
        name: "Taro".into(),
        state,
        checked_at_ms: 1_796_688_000_000,
        until_ms: None,
        problem: None,
        expires_ms: Some(1_799_280_000_000),
        devices: 2,
        limit: Some(3),
        from_code: true,
        temporary_password: false,
    }
}

/// The devices of [`account`], this one first.
pub fn account_devices() -> Vec<jf::AccountDevice> {
    vec![
        jf::AccountDevice {
            id: "0123456789abcdef0123456789abcdef".into(),
            platform: "windows".into(),
            os: "Windows 11 (10.0.26100)".into(),
            model: "Surface Laptop 7".into(),
            app: "0.2.0".into(),
            first_ms: 1_796_601_600_000,
            last_ms: 1_796_688_000_000,
            this_device: true,
        },
        jf::AccountDevice {
            id: "fedcba9876543210fedcba9876543210".into(),
            platform: "android".into(),
            os: "Android 15".into(),
            model: "小米平板 6".into(),
            app: "0.2.0".into(),
            first_ms: 1_794_960_000_000,
            last_ms: 1_796_684_400_000,
            this_device: false,
        },
    ]
}

/// The offer to sign this device in, seen for the first time (ADR-0054).
pub fn sign_in() -> jf::ProSignIn {
    jf::ProSignIn {
        until_ms: 1_800_057_600_000,
        needed: false,
        prompt: true,
        signing_in: false,
        error: None,
        devices_in_use: None,
        code_needed: false,
    }
}

pub fn update() -> jf::UpdateSnapshot {
    jf::UpdateSnapshot {
        version: 2,
        supported: true,
        checking: false,
        available: Some(jf::UpdateInfo {
            version: "0.0.8-beta.1".into(),
            url: "https://github.com/ZodiaCALs/Jellyfesh/releases/tag/v0.0.8-beta.1".into(),
        }),
        last_checked_ms: Some(1_763_400_000_000),
        auto: true,
        error: Some("the release list could not be read".into()),
    }
}

pub fn discover() -> jf::DiscoverPage {
    jf::DiscoverPage {
        request: jf::CommandId(30),
        source: "org.x".into(),
        shelves: vec![
            jf::Shelf {
                id: "new".into(),
                title: "New Releases".into(),
                style: jf::ShelfStyle::Row,
                items: vec![source_item()],
                more: Some("chart:new".into()),
            },
            jf::Shelf {
                id: "for_you".into(),
                title: "For You".into(),
                style: jf::ShelfStyle::Grid,
                items: vec![source_item()],
                more: None,
            },
            jf::Shelf {
                id: "top".into(),
                title: "Top Songs".into(),
                style: jf::ShelfStyle::Chart,
                items: Vec::new(),
                more: None,
            },
        ],
        error: Some("one shelf could not be loaded".into()),
    }
}

/// Details of a library track with every fact key.
pub fn details() -> jf::DetailsPage {
    let keys = [
        jf::FactKey::Version,
        jf::FactKey::Genre,
        jf::FactKey::Language,
        jf::FactKey::Released,
        jf::FactKey::Label,
        jf::FactKey::Composer,
        jf::FactKey::Lyricist,
        jf::FactKey::Arranger,
        jf::FactKey::Producer,
        jf::FactKey::Popularity,
        jf::FactKey::Quality,
        jf::FactKey::Isrc,
        jf::FactKey::Disc,
        jf::FactKey::Track,
        jf::FactKey::Other { label: "Mood".into() },
    ];
    jf::DetailsPage {
        request: jf::CommandId(31),
        item: jf::ItemRef::Track { id: 42 },
        title: "Lantern".into(),
        subtitle: Some("Sample Artist".into()),
        description: Some("Invented notes for the test.".into()),
        image: Some(jf::ArtworkRef::Url(
            "https://music.example/art/7-large.jpg".into(),
        )),
        facts: keys
            .into_iter()
            .map(|key| jf::Fact {
                key,
                value: "Sample".into(),
            })
            .collect(),
        technical: Some(jf::TechnicalInfo {
            format: audio_format(),
            container: Some("flac".into()),
            file_size_bytes: Some(71_234_567),
            duration_ms: Some(184_000),
            replaygain: Some(jf::ReplayGainValues {
                track_gain_db: Some(-6.5),
                track_peak: Some(0.98),
                album_gain_db: Some(-7.0),
                album_peak: Some(1.0),
            }),
            path: Some("/music/Night Swim/01 Lantern.flac".into()),
        }),
        comment_count: Some(3),
        attribution: Some("Example Service".into()),
        error: None,
    }
}

pub fn comments() -> jf::CommentsPage {
    let comment = |id: &str| jf::CommentEntry {
        id: id.into(),
        author: "Invented Listener".into(),
        avatar: Some(jf::ArtworkRef::Url("https://music.example/face.png".into())),
        text: "An invented comment for the test.".into(),
        likes: Some(7),
        time_ms: Some(1_700_000_000_000),
        replies: Some(1),
    };
    jf::CommentsPage {
        request: jf::CommandId(32),
        item: item_refs()[4].clone(),
        hot: vec![comment("h1")],
        comments: vec![
            comment("c1"),
            jf::CommentEntry {
                avatar: None,
                likes: None,
                time_ms: None,
                replies: None,
                ..comment("c2")
            },
        ],
        total: Some(3),
        next: Some("2".into()),
        attribution: Some("Example Service".into()),
        error: None,
    }
}

pub fn track() -> jf::Track {
    jf::Track {
        id: 42,
        path: "/music/Night Swim/01 Lantern.flac".into(),
        title: "Lantern".into(),
        artist: Some("Sample Artist".into()),
        album: Some("Night Swim".into()),
        album_artist: Some("Sample Artist".into()),
        album_id: Some(3),
        track_no: Some(1),
        disc_no: Some(1),
        year: Some(2024),
        genre: Some("Ambient".into()),
        duration_ms: Some(184_000),
        sample_rate: Some(44_100),
        channels: Some(2),
        bit_depth: Some(16),
        codec: Some("flac".into()),
        replaygain: jf_library::ReplayGain {
            track_gain_db: Some(-6.5),
            track_peak: Some(0.9),
            album_gain_db: Some(-7.0),
            album_peak: Some(0.95),
        },
        isrc: Some("XX0000000042".into()),
        has_embedded_lyrics: true,
        artwork_hash: Some("ab12cd".into()),
        file_size: 12_345_678,
        mtime_ns: 1_700_000_000_000_000_000,
    }
}

pub fn album() -> jf::Album {
    jf::Album {
        id: 3,
        title: "Night Swim".into(),
        album_artist: Some("Sample Artist".into()),
        year: Some(2024),
        track_count: 9,
        artwork_hash: Some("ab12cd".into()),
    }
}

pub fn artist() -> jf::Artist {
    jf::Artist {
        id: 4,
        name: "Sample Artist".into(),
        track_count: 9,
    }
}

pub fn artwork() -> Vec<jf::ArtworkRef> {
    vec![
        jf::ArtworkRef::File("/cache/artwork/ab12cd.jpg".into()),
        jf::ArtworkRef::Url("https://music.example/art/7.jpg".into()),
    ]
}

pub fn track_row() -> jf::TrackRow {
    jf::TrackRow {
        track: jf::TrackRef::Library(42),
        title: "Lantern".into(),
        artist: Some("Sample Artist feat. Guest".into()),
        album: Some("Night Swim".into()),
        duration_ms: Some(184_000),
        // Library rows carry a hash; the URL, ids and link are for source rows (all set to
        // cover all; `source_track_row` is a source row as the core makes it).
        artwork: Some(artwork()[1].clone()),
        artwork_hash: Some("ab12cd".into()),
        favorite: true,
        missing: false,
        downloaded: true,
        artist_id: Some("ar-3".into()),
        album_id: Some("al-9".into()),
        link: Some("https://music.example/song/tr-7".into()),
    }
}

/// A source song's row (history, favourites, playlists): its artist, album and link (ADR-0027).
pub fn source_track_row() -> jf::TrackRow {
    let track = source_track();
    jf::TrackRow {
        title: track.title.clone(),
        artist: track.artist.clone(),
        album: track.album.clone(),
        duration_ms: track.duration_ms,
        artwork: track.artwork_url.clone().map(jf::ArtworkRef::Url),
        artwork_hash: None,
        favorite: false,
        missing: false,
        downloaded: false,
        artist_id: track.artist_id.clone(),
        album_id: track.album_id.clone(),
        link: Some(format!("https://music.example/song/{}", track.id)),
        track: jf::TrackRef::Source(track),
    }
}

pub fn source_item() -> jf::SourceItem {
    jf::SourceItem {
        source: "library".into(),
        kind: jf::ItemKind::Track,
        id: "42".into(),
        title: "Lantern".into(),
        subtitle: Some("Sample Artist".into()),
        album: Some("Night Swim".into()),
        duration_ms: Some(184_000),
        artwork: Some(artwork()[1].clone()),
        playable: false,
        unplayable_reason: Some("not in this region".into()),
        track: Some(jf::TrackRef::Library(42)),
        also_in: vec!["org.x".into()],
        link: Some("https://music.example.com/song/42".into()),
        artist_id: Some("ar:1".into()),
        album_id: Some("al:1".into()),
        downloaded: true,
        artwork_hash: Some("ab12cd".into()),
    }
}

pub fn lyric_doc() -> jf::LyricDoc {
    let word = |start_ms, end_ms, text: &str| jf::Word {
        start_ms,
        end_ms,
        text: text.into(),
        joins_next: false,
    };
    jf::LyricDoc {
        language: Some("en".into()),
        timing: Timing::Word,
        offset_ms: -120,
        agents: vec![Agent {
            id: "v1".into(),
            name: Some("Lead".into()),
            kind: AgentKind::Person,
        }],
        lines: vec![
            jf::Line {
                id: 0,
                start_ms: Some(1_000),
                end_ms: Some(2_000),
                agent: Some("v1".into()),
                text: "First test line".into(),
                words: vec![word(1_000, 1_400, "First"), word(1_500, 2_000, "line")],
                background: vec![word(1_200, 1_300, "(oh)")],
                direction: Direction::Ltr,
            },
            jf::Line {
                id: 1,
                start_ms: Some(3_000),
                end_ms: None,
                agent: None,
                text: String::new(),
                words: vec![],
                background: vec![],
                direction: Direction::Auto,
            },
        ],
        tracks: vec![jf::AuxTrack {
            kind: jf::AuxKind::Translation,
            language: Some("de".into()),
            lines: BTreeMap::from([(
                0,
                AuxLine {
                    text: "Erste Testzeile".into(),
                    words: vec![],
                },
            )]),
        }],
        source: SourceInfo {
            format: Format::EnhancedLrc,
            origin: Some("/music/Night Swim/01 Lantern.lrc".into()),
        },
        metadata: BTreeMap::from([("ti".to_owned(), "Lantern".to_owned())]),
    }
}

pub fn theme(appearance: jf::Appearance) -> jf::Theme {
    jf::Theme {
        hue: 212.5,
        appearance,
        colors: BTreeMap::from([
            ("accent.accent".to_owned(), [0x00, 0x59, 0xa7, 0xff]),
            ("ink.ink-90".to_owned(), [0x10, 0x18, 0x20, 0xeb]),
        ]),
    }
}

pub fn anchor() -> jf::PlaybackAnchor {
    jf::PlaybackAnchor {
        track_generation: 3,
        position_us: 12_345_678,
        anchor_mono_ns: 987_654_321_012,
        rate: 1.0,
        duration_us: Some(184_000_000),
    }
}

pub fn playback() -> jf::PlaybackSnapshot {
    jf::PlaybackSnapshot {
        version: 12,
        status: jf::Status::Playing,
        anchor: anchor(),
        volume: 0.5,
        eq: eq(),
        replaygain_mode: jf::ReplayGainMode::Track,
        preamp_db: 1.5,
    }
}

pub fn queue() -> jf::QueueSnapshot {
    jf::QueueSnapshot {
        version: 5,
        len: 3,
        position: Some(1),
        current: Some(jf::QueueItem {
            uid: 2,
            track: jf::TrackRef::Library(42),
            link: None,
        }),
        shuffle: true,
        repeat: jf::RepeatMode::All,
        up_next: vec![jf::QueueItem {
            uid: 3,
            track: jf::TrackRef::Source(source_track()),
            link: Some("https://music.example.com/song/tr-7".into()),
        }],
    }
}

pub fn now_playing() -> jf::NowPlaying {
    jf::NowPlaying {
        uid: 2,
        track: jf::TrackRef::Library(42),
        path: Some("/music/Night Swim/01 Lantern.flac".into()),
        title: "Lantern".into(),
        artist: Some("Sample Artist".into()),
        album: Some("Night Swim".into()),
        duration_ms: Some(184_000),
        artwork: Some(artwork()[0].clone()),
        format: Some(jf::TrackInfo {
            codec: "flac".into(),
            sample_rate: 44_100,
            channels: 2,
            duration_us: Some(184_000_000),
            gapless: true,
            bitrate: Some(912_000),
            bits_per_sample: Some(16),
        }),
        link: None,
        artists: vec![
            jf::ArtistLink {
                text: "Sample Artist".into(),
                page: Some(jf::ItemRef::Artist { id: 7 }),
            },
            jf::ArtistLink {
                text: " feat. ".into(),
                page: None,
            },
            jf::ArtistLink {
                text: "Guest".into(),
                page: Some(jf::ItemRef::Artist { id: 8 }),
            },
        ],
        album_page: Some(jf::ItemRef::Album { id: 3 }),
        quality: Some(audio_format()),
        qualities: vec![
            jf::StreamingQuality::Auto,
            jf::StreamingQuality::Lossless,
            jf::StreamingQuality::High,
            jf::StreamingQuality::Normal,
            jf::StreamingQuality::Low,
        ],
        quality_note: Some(jf::QualityNote::FilesPlayAsTheyAre),
        quality_level: Some(jf::StreamingQuality::High),
    }
}

/// A remote session playing on the second of two invented devices.
pub fn remote() -> jf::RemoteSnapshot {
    let desk = jf::RemoteDevice {
        id: "desk".into(),
        name: "Desk Speaker".into(),
        kind: jf::RemoteDeviceKind::Speaker,
        active: false,
        volume_percent: None,
    };
    let phone = jf::RemoteDevice {
        id: "phone".into(),
        name: "Phone".into(),
        kind: jf::RemoteDeviceKind::Smartphone,
        active: true,
        volume_percent: Some(70),
    };
    jf::RemoteSnapshot {
        version: 4,
        source: Some("org.x".into()),
        source_name: Some("Example Source".into()),
        status: jf::Status::Playing,
        item: Some(jf::SourceItem {
            source: "org.x".into(),
            id: "t9".into(),
            ..source_item()
        }),
        artists: vec![
            jf::ArtistLink {
                text: "Sample Artist".into(),
                page: Some(jf::ItemRef::Source {
                    plugin: "org.x".into(),
                    item_kind: jf::ItemKind::Artist,
                    id: "ar1".into(),
                }),
            },
            jf::ArtistLink {
                text: ", Guest".into(),
                page: None,
            },
        ],
        album_page: Some(jf::ItemRef::Source {
            plugin: "org.x".into(),
            item_kind: jf::ItemKind::Album,
            id: "al3".into(),
        }),
        context: Some(jf::SourceItem {
            source: "org.x".into(),
            kind: jf::ItemKind::Album,
            id: "al3".into(),
            track: None,
            ..source_item()
        }),
        anchor: anchor(),
        shuffle: true,
        repeat: jf::RepeatMode::One,
        device: Some(phone.clone()),
        devices: vec![desk, phone],
        error: Some("the service asked to slow down".into()),
        quality_note: Some(jf::QualityNote::SetInService {
            service: "Example Source".into(),
        }),
    }
}

pub fn lyrics() -> jf::LyricsSnapshot {
    let doc = lyric_doc();
    jf::LyricsSnapshot {
        uid: 2,
        timeline: Some(doc.timeline()),
        doc: Some(doc),
        source: Some(jf::LyricsSource::Sidecar(
            "/music/Night Swim/01 Lantern.lrc".into(),
        )),
        estimated: false,
    }
}

pub fn theme_snapshot() -> jf::ThemeSnapshot {
    jf::ThemeSnapshot {
        uid: Some(2),
        hue: 212.5,
        from_artwork: true,
        light: theme(jf::Appearance::Light),
        dark: theme(jf::Appearance::Dark),
        backdrop_light: Some("/cache/backdrop/ab12cd-light.png".into()),
        backdrop_dark: Some("/cache/backdrop/ab12cd-dark.png".into()),
        blurred_cover_light: Some("/cache/backdrop/ab12cd-blur-v1-light.png".into()),
        blurred_cover_dark: Some("/cache/backdrop/ab12cd-blur-v1-dark.png".into()),
        fluid: jf::FluidPalette {
            light: [
                [0xfe, 0xd8, 0xd2, 0xff],
                [0xd0, 0xe1, 0xfe, 0xff],
                [0xfe, 0xe9, 0xa4, 0xff],
                [0xae, 0xf5, 0xcc, 0xff],
            ],
            dark: [
                [0x4d, 0x00, 0x03, 0xff],
                [0x00, 0x1b, 0x55, 0xff],
                [0x3c, 0x30, 0x00, 0xff],
                [0x01, 0x2d, 0x19, 0xff],
            ],
        },
    }
}

pub fn devices() -> jf::DevicesSnapshot {
    jf::DevicesSnapshot {
        version: 2,
        devices: vec![jf::DeviceInfo {
            id: "alsa:hw:CARD=DAC".into(),
            name: "USB DAC".into(),
            is_default: false,
            sample_rates: vec![44_100, 48_000, 96_000],
        }],
        selected: Some("USB DAC".into()),
    }
}

pub fn sources() -> jf::SourcesSnapshot {
    jf::SourcesSnapshot {
        version: 1,
        plugins: vec![jf::PluginSummary {
            id: "org.x".into(),
            name: "Example Source".into(),
            version: "1.2.0".into(),
            author: "Example".into(),
            description: Some("Music from an example service".into()),
            badge: jf::PluginBadge::Community,
            signing_key: Some("0123456789abcdef".into()),
            vendor_playback: false,
            remote_playback: false,
            capabilities: vec!["search".into(), "resolve_stream".into()],
            auth_methods: vec![jf::AuthMethod::Oauth, jf::AuthMethod::ApiKey],
            enabled: false,
            disabled_reason: Some("Unofficial plugins are turned off".into()),
            account: Some("listener".into()),
            attribution: Some("example".into()),
            settings_schema_json: r#"{"type":"object"}"#.into(),
            settings_json: "{}".into(),
            icon: Some("/cache/plugin-icons/0123456789abcdef.png".into()),
            kind: jf::PluginKind::Extension,
            requires_pro: true,
            permissions: vec!["audio".into(), "speech".into()],
            discover: true,
            details: true,
            comments: true,
            library: true,
            download: true,
            qualities: vec![
                jf::StreamingQuality::Master,
                jf::StreamingQuality::HiRes,
                jf::StreamingQuality::Lossless,
                jf::StreamingQuality::Low,
            ],
            local_network: true,
            searchable: true,
            accounts: vec![
                jf::SourceAccount {
                    id: "a1".into(),
                    name: "listener".into(),
                    active: true,
                },
                jf::SourceAccount {
                    id: "a2".into(),
                    name: "guest".into(),
                    active: false,
                },
            ],
            offers: vec![
                jf::SourceOffer::Search,
                jf::SourceOffer::LikedSongs,
                jf::SourceOffer::Downloads,
                jf::SourceOffer::QualityLevels,
            ],
            update: Some("1.3.0".into()),
        }],
        presets: vec![jf::SourcePreset {
            id: "navidrome".into(),
            name: "Navidrome".into(),
            plugin: "org.jellyfesh.subsonic".into(),
            auth_methods: vec![jf::AuthMethod::PasswordExchange, jf::AuthMethod::ApiKey],
            needs_address: true,
            address: Some("https://music.example.com".into()),
            address_example: Some("http://192.168.1.20:4533".into()),
            account: None,
        }],
        allow_community: true,
        secret_storage: jf::SecretStorage::SessionOnly,
        unavailable: None,
        can_install_plugins: false,
        community_plugins_url: Some(
            "https://github.com/example/jellyfesh/releases/download/v0.0.10/Jellyfesh-0.0.10-Community-Plugins.zip".into(),
        ),
        community_warning: true,
    }
}

pub fn snapshot() -> jf::Snapshot {
    jf::Snapshot {
        playback: playback(),
        queue: queue(),
        now_playing: Some(Arc::new(now_playing())),
        lyrics: Some(Arc::new(lyrics())),
        theme: Some(Arc::new(theme_snapshot())),
        library_revision: 17,
        scanning: true,
        settings: Arc::new(settings()),
        devices: Arc::new(devices()),
        sources: Arc::new(sources()),
        remote: Arc::new(remote()),
        muted: true,
        ai_lyrics: Arc::new(ai_lyrics()),
        ai_sorting: Arc::new(ai_sorting()),
        look: Arc::new(look()),
        pro: Arc::new(pro()),
        update: Arc::new(update()),
        source_library: Arc::new(source_library()),
        downloads: Arc::new(downloads()),
        radio: Arc::new(radio()),
        trial: Arc::new(trial()),
    }
}

pub fn scan_report() -> jf::ScanReport {
    jf::ScanReport {
        added: 9,
        updated: 1,
        removed: 2,
        unchanged: 30,
        errors: vec![("/music/broken.flac".into(), "not audio".into())],
    }
}

/// Every event variant, with every auth step and scan status.
pub fn events() -> Vec<jf::Event> {
    use jf::Event::*;
    let auth = |step| {
        Auth(jf::AuthUpdate {
            plugin: "org.x".into(),
            flow: 3,
            step,
        })
    };
    vec![
        Playback(playback()),
        Queue(queue()),
        NowPlaying(Some(Arc::new(now_playing()))),
        NowPlaying(None),
        Lyrics(Arc::new(lyrics())),
        Lyrics(Arc::new(jf::LyricsSnapshot {
            source: Some(jf::LyricsSource::Plugin("org.x".into())),
            estimated: true,
            ..lyrics()
        })),
        Theme(Arc::new(theme_snapshot())),
        Scan(jf::ScanStatus::Progress(jf::ScanProgress {
            files_seen: 10,
            files_changed: 4,
            current: "/music/Night Swim/02 Harbor.flac".into(),
        })),
        Scan(jf::ScanStatus::Finished(scan_report())),
        Scan(jf::ScanStatus::Failed("the folder is gone".into())),
        LibraryChanged { revision: 18 },
        PlaylistCreated {
            request: jf::CommandId(20),
            id: 5,
        },
        Settings(Arc::new(settings())),
        Devices(Arc::new(devices())),
        Sources(Arc::new(sources())),
        auth(jf::AuthStep::ShowQr {
            data: "otpauth://x".into(),
            hint: Some("Scan with the Example app".into()),
            expires_at_ms: Some(1_700_000_000_000),
        }),
        auth(jf::AuthStep::ShowCode {
            code: "482 913".into(),
            hint: "In Example, open Quick Connect".into(),
            expires_at_ms: None,
            qr: Some("http://192.168.1.20:8096/web/#/quickconnect?code=482913".into()),
        }),
        auth(jf::AuthStep::OpenUrl {
            url: "https://music.example/login".into(),
        }),
        auth(jf::AuthStep::AskFields {
            fields: vec![
                jf::AuthField {
                    name: "username".into(),
                    label: "User name".into(),
                    kind: jf::AuthFieldKind::Email,
                    secret: false,
                    required: true,
                    placeholder: None,
                    help: Some("The e-mail address you signed up with".into()),
                },
                jf::AuthField {
                    name: "password".into(),
                    label: "Password".into(),
                    kind: jf::AuthFieldKind::Text,
                    secret: true,
                    required: true,
                    placeholder: Some("••••".into()),
                    help: None,
                },
            ],
        }),
        auth(jf::AuthStep::Waiting {
            message: "Waiting for the browser".into(),
        }),
        auth(jf::AuthStep::Done {
            account: "listener".into(),
        }),
        auth(jf::AuthStep::Failed {
            message: "wrong password".into(),
        }),
        SearchResults(Arc::new(jf::SearchUpdate {
            request: jf::CommandId(21),
            query: "harbor".into(),
            source: "library".into(),
            items: vec![source_item()],
            merged: true,
            groups: vec![jf::SearchGroup {
                kind: jf::ItemKind::Track,
                items: vec![source_item()],
                next: Some("20".into()),
                total: Some(41),
            }],
            error: Some("one source timed out".into()),
            done: true,
        })),
        SearchPage(Arc::new(jf::SearchPage {
            request: jf::CommandId(24),
            query: "harbor".into(),
            source: "org.x".into(),
            kind: jf::ItemKind::Track,
            items: vec![source_item()],
            next: None,
            error: Some("the service did not answer".into()),
        })),
        SourceLibrary(Arc::new(source_library())),
        PlaylistImport(Arc::new(jf::PlaylistImportUpdate {
            request: jf::CommandId(31),
            name: "Road Songs".into(),
            total: 120,
            done: 42,
            found: 40,
            searching: true,
            finished: false,
            playlist: None,
            missing: Vec::new(),
        })),
        PlaylistImport(Arc::new(jf::PlaylistImportUpdate {
            request: jf::CommandId(31),
            name: "Road Songs".into(),
            total: 120,
            done: 120,
            found: 118,
            searching: false,
            finished: true,
            playlist: Some(9),
            missing: vec![
                jf::MissingSong {
                    title: "Harbor Lights".into(),
                    artist: Some("Night Swim".into()),
                },
                jf::MissingSong {
                    title: "Untitled".into(),
                    artist: None,
                },
            ],
        })),
        ForYou(Arc::new(for_you())),
        Radio(Arc::new(radio())),
        Radio(Arc::new(jf::RadioSnapshot::default())),
        Trial(Arc::new(trial())),
        Trial(Arc::new(jf::TrialSnapshot {
            version: 6,
            changes: [
                jf::TrialChange::Accent,
                jf::TrialChange::Transparency,
                jf::TrialChange::PanelMaterial,
                jf::TrialChange::Backdrop,
                jf::TrialChange::FluidMotion,
                jf::TrialChange::LyricsSize,
                jf::TrialChange::LyricsAlign,
                jf::TrialChange::Translation,
                jf::TrialChange::Romanization,
                jf::TrialChange::LyricsBar,
                jf::TrialChange::LyricsGradual,
                jf::TrialChange::LyricsFont,
                jf::TrialChange::LyricsWeight,
                jf::TrialChange::LyricsColour,
                jf::TrialChange::WordByWord,
                jf::TrialChange::Navigation,
                jf::TrialChange::HomeLayout,
            ]
            .to_vec(),
            active: true,
            ..jf::TrialSnapshot::default()
        })),
        Trial(Arc::new(jf::TrialSnapshot::default())),
        Refreshed {
            request: jf::CommandId(32),
            error: None,
        },
        Refreshed {
            request: jf::CommandId(33),
            error: Some("Invented Service did not answer in time".into()),
        },
        CollectionLoading(Arc::new(jf::CollectionLoadingUpdate {
            request: jf::CommandId(34),
            loaded: 1_200,
            total: Some(3_000),
            limit: 5_000,
            done: false,
            capped: false,
            notice: None,
        })),
        CollectionLoading(Arc::new(jf::CollectionLoadingUpdate {
            request: jf::CommandId(35),
            loaded: 5_000,
            total: None,
            limit: 5_000,
            done: true,
            capped: true,
            notice: None,
        })),
        CollectionLoading(Arc::new(jf::CollectionLoadingUpdate {
            request: jf::CommandId(36),
            loaded: 340,
            total: Some(1_200),
            limit: 10_000,
            done: false,
            capped: false,
            notice: Some(jf::ListNotice::Busy {
                service: "Example Source".into(),
            }),
        })),
        CollectionLoading(Arc::new(jf::CollectionLoadingUpdate {
            request: jf::CommandId(37),
            loaded: 0,
            total: None,
            limit: 5_000,
            done: false,
            capped: false,
            notice: Some(jf::ListNotice::Unreachable {
                service: "Example Source".into(),
            }),
        })),
        CollectionLoading(Arc::new(jf::CollectionLoadingUpdate {
            request: jf::CommandId(38),
            loaded: 340,
            total: Some(1_200),
            limit: 10_000,
            done: true,
            capped: false,
            notice: Some(jf::ListNotice::Failed {
                service: "Example Source".into(),
                error: "you need to log in".into(),
            }),
        })),
        SourceLibraryPage(Arc::new(jf::SourceLibraryPage {
            request: jf::CommandId(25),
            plugin: "org.x".into(),
            part: jf::SourceLibraryPart::LikedAlbums,
            entries: source_library().sources[0].lists[0].entries.clone(),
            next: Some("200".into()),
            error: None,
        })),
        Downloads(Arc::new(downloads())),
        Downloads(Arc::new(jf::DownloadsSnapshot {
            items: Vec::new(),
            paused: Some(jf::DownloadsPaused::Offline),
            ..downloads()
        })),
        BrowsePage(Arc::new(jf::BrowseUpdate {
            request: jf::CommandId(22),
            plugin: "org.x".into(),
            node: Some("artists".into()),
            items: vec![jf::SourceItem {
                kind: jf::ItemKind::Folder,
                ..source_item()
            }],
            next_page: Some(3),
            error: None,
        })),
        Remote(Arc::new(remote())),
        Remote(Arc::new(jf::RemoteSnapshot {
            source: None,
            source_name: None,
            status: jf::Status::Stopped,
            item: None,
            artists: Vec::new(),
            album_page: None,
            context: None,
            device: None,
            devices: Vec::new(),
            error: None,
            ..remote()
        })),
        Buffering {
            uid: 2,
            buffering: true,
        },
        CommandFailed {
            id: jf::CommandId(23),
            error: "nothing to play".into(),
        },
        Error {
            message: "cannot read /music/broken.flac".into(),
        },
        Lyrics(Arc::new(jf::LyricsSnapshot {
            source: Some(jf::LyricsSource::Made {
                plugin: "org.jellyfesh.ai-lyrics".into(),
                engine: "Whisper Base on this device".into(),
            }),
            ..lyrics()
        })),
        AiLyrics(Arc::new(ai_lyrics())),
        AiSorting(Arc::new(ai_sorting())),
        AiSorting(Arc::new(jf::AiSortingSnapshot {
            grouping: ai_sorting().grouping.map(|g| {
                Arc::new(jf::Grouping {
                    state: grouping_states()[0].clone(),
                    can_sort_playlist: false,
                    can_make_playlists: false,
                    groups: Vec::new(),
                    ..(*g).clone()
                })
            }),
            ..ai_sorting()
        })),
        AiSorting(Arc::new(jf::AiSortingSnapshot {
            grouping: ai_sorting().grouping.map(|g| {
                Arc::new(jf::Grouping {
                    state: grouping_states()[1].clone(),
                    can_sort_playlist: false,
                    can_make_playlists: false,
                    groups: Vec::new(),
                    ..(*g).clone()
                })
            }),
            ..ai_sorting()
        })),
        AiSorting(Arc::new(jf::AiSortingSnapshot {
            grouping: ai_sorting().grouping.map(|g| {
                Arc::new(jf::Grouping {
                    state: grouping_states()[2].clone(),
                    can_sort_playlist: false,
                    can_make_playlists: false,
                    groups: Vec::new(),
                    ..(*g).clone()
                })
            }),
            ..ai_sorting()
        })),
        Look(Arc::new(look())),
        Look(Arc::new(jf::LookSnapshot {
            shortcuts: vec![],
            ..jf::LookSnapshot::defaults(1)
        })),
        Pro(Arc::new(pro())),
        Pro(Arc::new(jf::ProSnapshot {
            source: jf::ProSource::Store {
                store: jf::Store::AppStore,
            },
            stores: vec![jf::Store::AppStore, jf::Store::GooglePlay],
            codes: false,
            code: None,
            code_error: None,
            ..pro()
        })),
        Pro(Arc::new(jf::ProSnapshot {
            active: true,
            source: jf::ProSource::Preview,
            preview: true,
            code: Some(jf::ProCodeStatus {
                until_ms: None,
                problem: None,
                ..pro_code(jf::CodeState::On)
            }),
            entering: true,
            code_error: Some(jf::CodeError::Malformed),
            ..pro()
        })),
        Pro(Arc::new(jf::ProSnapshot {
            active: false,
            source: jf::ProSource::None,
            code: Some(jf::ProCodeStatus {
                until_ms: None,
                problem: Some(jf::CodeProblem::Invalid),
                ..pro_code(jf::CodeState::Paused)
            }),
            code_error: Some(jf::CodeError::Offline),
            ..pro()
        })),
        Pro(Arc::new(jf::ProSnapshot {
            active: false,
            source: jf::ProSource::None,
            code: Some(jf::ProCodeStatus {
                until_ms: None,
                problem: None,
                check_at_launch: false,
                ..pro_code(jf::CodeState::Removed)
            }),
            code_error: Some(jf::CodeError::Unavailable),
            ..pro()
        })),
        Pro(Arc::new(jf::ProSnapshot {
            source: jf::ProSource::Code {
                suffix: "ABCDE".into(),
            },
            code: Some(jf::ProCodeStatus {
                problem: Some(jf::CodeProblem::Unavailable),
                ..pro_code(jf::CodeState::Checking)
            }),
            code_error: Some(jf::CodeError::Invalid),
            ..pro()
        })),
        // A build with a Pro server (ADR-0043): signed in, with an expiry; signed out; expired;
        // a code refused at its device limit.
        Pro(Arc::new(jf::ProSnapshot {
            code: Some(jf::ProCodeStatus {
                until_ms: None,
                problem: None,
                expires_ms: Some(1_799_280_000_000),
                signed_in: true,
                ..pro_code(jf::CodeState::On)
            }),
            code_error: None,
            signs_in: true,
            ..pro()
        })),
        Pro(Arc::new(jf::ProSnapshot {
            active: false,
            source: jf::ProSource::None,
            code: Some(jf::ProCodeStatus {
                until_ms: None,
                problem: None,
                ..pro_code(jf::CodeState::SignedOut)
            }),
            code_error: Some(jf::CodeError::Limit),
            devices_in_use: Some(3),
            signs_in: true,
            ..pro()
        })),
        Pro(Arc::new(jf::ProSnapshot {
            active: false,
            source: jf::ProSource::None,
            code: Some(jf::ProCodeStatus {
                until_ms: None,
                problem: None,
                expires_ms: Some(1_796_601_600_000),
                signed_in: true,
                ..pro_code(jf::CodeState::Expired)
            }),
            code_error: Some(jf::CodeError::Expired),
            signs_in: true,
            ..pro()
        })),
        // A device whose code was entered before the owner's list named a Pro server (ADR-0054):
        // offered to sign in; paused until it does, and refused at the code's limit; signing in with
        // a code that has to be entered again.
        Pro(Arc::new(jf::ProSnapshot {
            code: Some(jf::ProCodeStatus {
                until_ms: None,
                problem: None,
                ..pro_code(jf::CodeState::On)
            }),
            code_error: None,
            signs_in: true,
            sign_in: Some(sign_in()),
            ..pro()
        })),
        Pro(Arc::new(jf::ProSnapshot {
            active: false,
            source: jf::ProSource::None,
            code: Some(jf::ProCodeStatus {
                until_ms: None,
                problem: None,
                ..pro_code(jf::CodeState::Paused)
            }),
            code_error: None,
            signs_in: true,
            sign_in: Some(jf::ProSignIn {
                needed: true,
                prompt: false,
                error: Some(jf::CodeError::Limit),
                devices_in_use: Some(3),
                ..sign_in()
            }),
            ..pro()
        })),
        Pro(Arc::new(jf::ProSnapshot {
            code_error: None,
            signs_in: true,
            sign_in: Some(jf::ProSignIn {
                signing_in: true,
                code_needed: true,
                ..sign_in()
            }),
            ..pro()
        })),
        // Accounts (ADR-0057): signed in, with the devices loaded and one being signed out; at the
        // account's limit, where one of its devices has to go; with a code kept beside an account
        // without Pro; unchecked; and signed out after too many tries.
        Pro(Arc::new(jf::ProSnapshot {
            source: jf::ProSource::Account { name: "Taro".into() },
            code: None,
            code_error: None,
            signs_in: true,
            account: Some(account(jf::AccountState::On)),
            account_task: Some(jf::AccountTask::SigningOut),
            account_devices: Some(account_devices()),
            sign_up: Some(jf::SignUp::WithCode),
            ..pro()
        })),
        Pro(Arc::new(jf::ProSnapshot {
            active: false,
            source: jf::ProSource::None,
            code: None,
            code_error: None,
            signs_in: true,
            account_error: Some(jf::AccountError::Limit),
            account_devices: Some(account_devices()[1..].to_vec()),
            sign_up: Some(jf::SignUp::Open),
            ..pro()
        })),
        Pro(Arc::new(jf::ProSnapshot {
            code_error: Some(jf::CodeError::Taken),
            signs_in: true,
            account: Some(jf::ProAccount {
                expires_ms: None,
                limit: None,
                from_code: false,
                temporary_password: true,
                problem: Some(jf::CodeProblem::Offline),
                ..account(jf::AccountState::NoPro)
            }),
            ..pro()
        })),
        Pro(Arc::new(jf::ProSnapshot {
            source: jf::ProSource::Account { name: "Taro".into() },
            code: None,
            code_error: None,
            signs_in: true,
            account: Some(jf::ProAccount {
                until_ms: Some(1_797_897_600_000),
                problem: Some(jf::CodeProblem::Unavailable),
                ..account(jf::AccountState::Unchecked)
            }),
            ..pro()
        })),
        Pro(Arc::new(jf::ProSnapshot {
            active: false,
            source: jf::ProSource::None,
            code: None,
            code_error: None,
            signs_in: true,
            account: Some(account(jf::AccountState::SignedOut)),
            account_error: Some(jf::AccountError::TooManyTries),
            account_wait_ms: Some(540_000),
            sign_up: Some(jf::SignUp::Closed),
            ..pro()
        })),
        Update(Arc::new(update())),
        Update(Arc::new(jf::UpdateSnapshot {
            checking: true,
            available: None,
            last_checked_ms: None,
            error: None,
            ..update()
        })),
        Discover(Arc::new(discover())),
        Details(Arc::new(details())),
        Details(Arc::new(jf::DetailsPage {
            item: item_refs()[4].clone(),
            image: Some(jf::ArtworkRef::File("/cache/artwork/ab12cd.jpg".into())),
            technical: None,
            error: Some("the source gave no details".into()),
            ..details()
        })),
        Comments(Arc::new(comments())),
        Artwork(Arc::new(jf::ArtworkReady {
            url: "https://music.example/art/7.jpg".into(),
            size_px: 256,
            path: Some("/cache/source-artwork/ab12cd-256.jpg".into()),
        })),
        Artwork(Arc::new(jf::ArtworkReady {
            url: "https://music.example/art/8.jpg".into(),
            size_px: 512,
            path: None,
        })),
    ]
}

pub fn playlist() -> jf::PlaylistSummary {
    jf::PlaylistSummary {
        id: 5,
        name: "Evening".into(),
        entry_count: 12,
        duration_ms: 2_400_000,
        updated_at_ms: 1_700_000_000_000,
        artwork_hash: Some("ab12cd".into()),
    }
}

pub fn playlist_entry() -> jf::PlaylistEntry {
    jf::PlaylistEntry {
        entry_id: 11,
        position: 0,
        row: track_row(),
    }
}

pub fn library_revisions() -> jf::LibraryRevisions {
    jf::LibraryRevisions {
        all: 31,
        songs: 12,
        playlists: 27,
        favorites: 30,
        plays: 31,
    }
}

pub fn stats() -> jf::LibraryStats {
    jf::LibraryStats {
        roots: 1,
        tracks: 42,
        albums: 3,
        artists: 2,
        artwork: 3,
        total_duration_ms: 7_200_000,
        total_bytes: 512_000_000,
    }
}

pub fn track_query() -> jf::TrackQuery {
    jf::TrackQuery {
        offset: 10,
        limit: 20,
        sort: jf::TrackSort::Album,
        descending: true,
        album_id: Some(3),
        artist_id: Some(4),
    }
}

pub fn config() -> jf::Config {
    jf::Config {
        output: jf::OutputKind::Null { realtime: false },
        buffer_ms: 150,
        restore_session: false,
        persist_session: true,
        watch_folders: false,
        resume_on_start: false,
        bundled_plugins: vec!["/app/plugins/subsonic.jfpkg".into()],
        distribution: jf::Distribution::Direct,
        downloads_dir: Some("/home/listener/Music/Jellyfesh".into()),
        device: jf::DeviceDetails {
            platform: "windows".into(),
            os: "Windows 11 (10.0.26100)".into(),
            model: "Surface Laptop 7".into(),
        },
        ..jf::Config::new("/data/jellyfesh", "/cache/jellyfesh")
    }
}
