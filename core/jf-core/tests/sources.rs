//! Online sources end to end through the core facade: installing test
//! plugins, the `Sources` slice, unified search with the library, browsing,
//! playing source tracks streamed from a local server into a WAV file
//! (gapless, with URL refresh, lyrics and theme through the plugin),
//! collections, logins and logouts, Allow Unofficial Plugins (ADR-0033),
//! and plugins that hang or break their limits. The plugins are the test plugins
//! (`plugins/test-plugins/{echo,spin}` and `tests/plugins/catalog`); every
//! "service" is the test server here, and all audio and pictures are made up.

mod common;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::*;
use jf_core::{
    ArtworkRef, AuthFieldKind, AuthMethod, AuthStep, Collection, Command, Distribution, Event, ItemKind,
    ItemRef, LyricsSource, PluginBadge, SearchScope, SearchUpdate, SecretStorage, Settings, SourceItem,
    Status, StreamingQuality, TrackRef,
};
use serde_json::json;

const PASSWORD: &str = "correct horse battery staple";

/// The base URL a request reached (for answers that point back here).
fn base(request: &Request) -> String {
    format!("http://{}", request.header("host").unwrap_or("127.0.0.1"))
}

fn hit(id: &str, title: &str, artist: &str, duration_ms: u32) -> serde_json::Value {
    json!({ "id": id, "kind": "track", "title": title, "artist": artist, "duration_ms": duration_ms })
}

/// A catalogue service: search hits, tracks with audio, albums.
#[derive(Default)]
struct Service {
    hits: Vec<serde_json::Value>,
    /// Track id → FLAC bytes.
    audio: HashMap<String, Vec<u8>>,
    /// Node id → its children, served 2 per page.
    nodes: HashMap<String, Vec<serde_json::Value>>,
    /// Track ids whose first stream request is refused (403), as an expired
    /// signed URL would be.
    refuse_first: Mutex<Vec<String>>,
    lyrics: HashMap<String, String>,
}

fn catalog_server(service: Service) -> TestServer {
    let service = Arc::new(service);
    TestServer::start(move |request| {
        let id = request.query("id").unwrap_or_default();
        match request.path() {
            "/search" => {
                // One kind when asked, a page of `limit` from `cursor`; `{base}` in
                // a hit stands for this server.
                let kind = request.query("kind").unwrap_or_default();
                let hits: Vec<&serde_json::Value> = service
                    .hits
                    .iter()
                    .filter(|h| {
                        kind.is_empty() || h.get("kind").and_then(|k| k.as_str()).unwrap_or("track") == kind
                    })
                    .collect();
                let start: usize = request
                    .query("cursor")
                    .and_then(|c| c.parse().ok())
                    .unwrap_or(0)
                    .min(hits.len());
                let limit: usize = request.query("limit").and_then(|l| l.parse().ok()).unwrap_or(50);
                let end = (start + limit).min(hits.len());
                let next = (end < hits.len()).then(|| end.to_string());
                let body = json!({ "items": hits[start..end], "next": next, "total": hits.len() })
                    .to_string()
                    .replace("{base}", &base(request));
                Response::new(200, body).header("content-type", "application/json")
            }
            "/browse" => {
                let node = request.query("node").unwrap_or_default();
                if node.is_empty() {
                    return Response::json(json!({
                        "items": [{ "id": "albums", "kind": "folder", "title": "Albums" }]
                    }));
                }
                if node == "albums" {
                    // 250 albums in pages of `limit`.
                    let start: usize = request.query("cursor").and_then(|c| c.parse().ok()).unwrap_or(0);
                    let limit: usize = request.query("limit").and_then(|l| l.parse().ok()).unwrap_or(50);
                    let end = (start + limit).min(250);
                    let items: Vec<_> = (start..end)
                        .map(|i| json!({ "id": format!("al{i}"), "kind": "album", "title": format!("Album {i}") }))
                        .collect();
                    let next = (end < 250).then(|| end.to_string());
                    return Response::json(json!({ "items": items, "next": next }));
                }
                let Some(children) = service.nodes.get(&node) else {
                    return Response::new(404, "no such node");
                };
                let start: usize = request.query("cursor").and_then(|c| c.parse().ok()).unwrap_or(0);
                let end = (start + 2).min(children.len());
                let next = (end < children.len()).then(|| end.to_string());
                Response::json(json!({ "items": children[start..end], "next": next }))
            }
            "/resolve" if service.audio.contains_key(&id) => Response::json(json!({
                "url": format!("{}/stream/{id}.flac?sig={}", base(request), Instant::now().elapsed().as_nanos()),
                "headers": [["x-token", "abc"]],
            })),
            "/resolve" => Response::new(404, "no such track"),
            path if path.starts_with("/stream/") => {
                let id = path.trim_start_matches("/stream/").trim_end_matches(".flac");
                if request.header("x-token") != Some("abc") {
                    return Response::new(401, "no token");
                }
                {
                    let mut refuse = service.refuse_first.lock().unwrap();
                    if let Some(at) = refuse.iter().position(|r| r == id) {
                        refuse.remove(at);
                        return Response::new(403, "expired");
                    }
                }
                match service.audio.get(id) {
                    Some(bytes) => Response::ranged(request, bytes, "audio/flac"),
                    None => Response::new(404, "no audio"),
                }
            }
            "/lyrics" => match service.lyrics.get(&id) {
                Some(text) => Response::json(json!({ "format": "lrc", "text": text })),
                None => Response::new(404, "no lyrics"),
            },
            "/artwork" => Response::json(json!({
                "url": format!("{}/art/{id}.png", base(request)),
                "headers": [["x-art", "1"]],
            })),
            path if path.starts_with("/art/") => {
                if request.header("x-art") == Some("1") {
                    Response::new(200, png([200, 30, 40], 32)).header("content-type", "image/png")
                } else {
                    Response::new(401, "no art header")
                }
            }
            _ => Response::new(404, "not found"),
        }
    })
}

fn searched(env: &Env, query: &str, scope: SearchScope) -> Vec<Arc<SearchUpdate>> {
    let id = env.core.send(Command::Search {
        query: query.into(),
        scope,
    });
    let events = wait_for(
        &env.events,
        Duration::from_secs(30),
        |e| matches!(e, Event::SearchResults(u) if u.request == id && u.done),
    );
    events
        .into_iter()
        .filter_map(|e| match e {
            Event::SearchResults(u) if u.request == id => Some(u),
            _ => None,
        })
        .collect()
}

fn track_of(item: &SourceItem) -> TrackRef {
    item.track
        .clone()
        .unwrap_or_else(|| panic!("{} is not playable", item.title))
}

fn find<'a>(items: &'a [SourceItem], title: &str) -> &'a SourceItem {
    items
        .iter()
        .find(|i| i.title == title)
        .unwrap_or_else(|| panic!("no {title:?} in {items:#?}"))
}

/// Plays `tracks` to the end of the queue and returns the events.
fn play_to_end(env: &Env, tracks: Vec<TrackRef>) -> Vec<Event> {
    env.run(
        Command::PlayTracks { tracks, start: 0 },
        |e| matches!(e, Event::Playback(p) if p.status == Status::Ended),
    )
}

fn tag_wav(path: &Path, title: &str, artist: &str, isrc: Option<&str>) {
    use lofty::config::WriteOptions;
    use lofty::prelude::*;
    use lofty::tag::{Tag, TagType};
    let mut tag = Tag::new(TagType::Id3v2);
    tag.set_title(title.into());
    tag.set_artist(artist.into());
    tag.set_album("Test Album".into());
    if let Some(isrc) = isrc {
        tag.insert_text(ItemKey::Isrc, isrc.into());
    }
    tag.save_to_path(path, WriteOptions::default()).unwrap();
}

#[test]
fn installs_plugins_and_publishes_the_sources_slice() {
    let env = Env::new();
    let initial = env.sources();
    assert!(initial.plugins.is_empty());
    assert!(initial.unavailable.is_none());
    assert!(
        !initial.allow_community,
        "Allow Unofficial Plugins is off by default"
    );
    assert!(initial.community_warning, "its warning comes first");

    let icon = png([10, 120, 200], 16);
    let echo = env.install("echo", &echo_manifest(), ECHO, true, Some(icon.clone()));
    assert_eq!(echo.badge, PluginBadge::Official);
    assert!(echo.enabled, "official plugins start on whatever the switch");
    assert_eq!(echo.signing_key, None);
    assert_eq!(echo.description.as_deref(), Some("A plugin for tests"));
    assert!(echo.capabilities.iter().any(|c| c == "resolve_stream"));
    assert_eq!(
        echo.auth_methods,
        vec![
            AuthMethod::Qr,
            AuthMethod::Oauth,
            AuthMethod::PasswordExchange,
            AuthMethod::ApiKey
        ]
    );
    // As the package wrote it, so forms list the settings in the plugin's order.
    assert_eq!(echo.settings_schema_json, common::SCHEMA);
    assert!(!echo.vendor_playback);
    let icon_path = echo.icon.clone().expect("an icon file");
    assert_eq!(std::fs::read(&icon_path).unwrap(), icon, "the package's icon.png");

    // Settings are validated by the plugin's schema and shown.
    env.set_server(ECHO, "http://127.0.0.1:9");
    let error = env.fails(Command::SetPluginSettings {
        id: ECHO.into(),
        settings_json: r#"{"server_url": 5}"#.into(),
    });
    assert!(error.contains("invalid settings"), "{error}");

    // Off and on again.
    env.run(
        Command::SetPluginEnabled {
            id: ECHO.into(),
            enabled: false,
        },
        |e| plugin_in(e, ECHO).is_some_and(|p| !p.enabled),
    );
    env.run(
        Command::SetPluginEnabled {
            id: ECHO.into(),
            enabled: true,
        },
        |e| plugin_in(e, ECHO).is_some_and(|p| p.enabled),
    );

    // Installed plugins are there after a restart.
    let env = env.restart();
    let echo = env.summary(ECHO);
    assert!(echo.enabled);
    assert!(echo.settings_json.contains("127.0.0.1:9"));
    assert_eq!(env.sources().secret_storage, SecretStorage::Keystore);

    env.run(
        Command::UninstallPlugin { id: ECHO.into() },
        |e| matches!(e, Event::Sources(s) if s.plugins.is_empty()),
    );
    assert!(!icon_path.exists(), "the cached icon goes with the plugin");
    let error = env.fails(Command::UninstallPlugin { id: ECHO.into() });
    assert!(error.contains("no source plugin"), "{error}");
}

#[test]
fn unified_search_merges_the_library_with_the_sources() {
    let env = Env::new();
    let music = env.dir.path().join("music");
    std::fs::create_dir_all(&music).unwrap();
    sine_wav(&music.join("blue.wav"), 440.0, 1.0);
    tag_wav(&music.join("blue.wav"), "Blue Hour", "Test Artist", None);
    sine_wav(&music.join("isrc.wav"), 550.0, 1.0);
    tag_wav(
        &music.join("isrc.wav"),
        "Bluebird",
        "Test Artist",
        Some("USRC17607839"),
    );
    env.run(Command::AddRoot { path: music }, |e| {
        matches!(e, Event::Scan(jf_core::ScanStatus::Finished(_)))
    });

    let server = catalog_server(Service {
        hits: vec![
            // Same title (once normalised), primary artist and duration.
            hit("c1", "Blue Hour (Remastered)", "Test Artist feat. Guest", 1_400),
            // Same ISRC under another name.
            json!({ "id": "c2", "kind": "track", "title": "Bluebird - Live", "artist": "Someone Else",
                    "duration_ms": 200_000, "isrc": "us-rc1-76-07839" }),
            hit("c3", "Blue Only Online", "Test Artist", 3_000),
            json!({ "id": "c4", "kind": "track", "title": "Blue Locked", "artist": "Test Artist",
                    "playable": false, "reason": "region" }),
            json!({ "id": "al1", "kind": "album", "title": "Blue Album", "artist": "Test Artist" }),
        ],
        ..Service::default()
    });
    env.plugin("catalog", &catalog_manifest(), CATALOG, &server.url());

    let updates = searched(&env, "blue", SearchScope::All);
    let order: Vec<(&str, bool)> = updates.iter().map(|u| (u.source.as_str(), u.done)).collect();
    assert_eq!(
        order,
        vec![
            ("library", false),
            ("library", false),
            (CATALOG, false),
            (CATALOG, false),
            (CATALOG, true)
        ],
        "the library at once; when the plugin's songs answer, the library again (two of its \
         tracks are online too), then the plugin's own section with its songs; it grows when \
         its album comes, and its last update ends the search"
    );
    let songs_first: Vec<&str> = updates[2].items.iter().map(|i| i.title.as_str()).collect();
    assert_eq!(
        songs_first,
        vec!["Blue Only Online", "Blue Locked"],
        "the songs show before the other kinds have answered"
    );
    let first = &updates[0];
    assert!(
        first
            .items
            .iter()
            .all(|i| i.source == "library" && i.also_in.is_empty())
    );
    let library = &updates[1];
    assert!(library.items.iter().all(|i| i.source == "library"));
    assert_eq!(library.error, None);
    let catalog = &updates[4];
    assert_eq!(catalog.error, None);
    assert!(catalog.items.iter().all(|i| i.source == CATALOG));

    let blue = find(&library.items, "Blue Hour");
    assert!(matches!(blue.track, Some(TrackRef::Library(_))));
    assert_eq!(blue.also_in, vec![CATALOG.to_string()]);
    let bluebird = find(&library.items, "Bluebird");
    assert!(
        matches!(bluebird.track, Some(TrackRef::Library(_))),
        "matched by ISRC"
    );
    assert_eq!(bluebird.also_in, vec![CATALOG.to_string()]);
    assert_eq!(
        first.items.len(),
        library.items.len(),
        "the same rows, now with also_in"
    );

    // The plugin's section holds what the library does not have.
    let titles: Vec<&str> = catalog.items.iter().map(|i| i.title.as_str()).collect();
    assert_eq!(
        titles,
        vec!["Blue Only Online", "Blue Locked", "Blue Album"],
        "in the plugin's order"
    );
    let online = find(&catalog.items, "Blue Only Online");
    let TrackRef::Source(t) = track_of(online) else {
        panic!("a source track")
    };
    assert_eq!(
        (t.plugin.as_str(), t.id.as_str(), t.duration_ms),
        (CATALOG, "c3", Some(3_000))
    );
    let locked = find(&catalog.items, "Blue Locked");
    assert!(!locked.playable && locked.track.is_none());
    assert_eq!(
        locked.unplayable_reason.as_deref(),
        Some("Not available in your region")
    );
    assert_eq!(find(&catalog.items, "Blue Album").kind, ItemKind::Album);

    // One source alone. Its answers to "blue" a moment ago show at once, and
    // its fresh answers (the same) end the search.
    let asked = server.count("/search");
    let only = searched(&env, "blue", SearchScope::Plugin { id: CATALOG.into() });
    assert_eq!(only.len(), 2, "{only:#?}");
    assert!(
        !only[0].done && only[0].items.len() == 5,
        "the recent answers first"
    );
    let last = &only[1];
    assert!(last.done && last.items.iter().all(|i| i.source == CATALOG));
    assert_eq!(last.items, only[0].items);
    assert_eq!(server.count("/search"), asked + 4, "asked again all the same");

    // The library alone does not ask the plugin.
    let asked = server.count("/search");
    let library_only = searched(&env, "blue", SearchScope::Library);
    assert_eq!(library_only.len(), 1);
    assert!(library_only[0].done);
    assert_eq!(server.count("/search"), asked);

    // A newer search supersedes an older one that has not reached the
    // sources yet: the older gets its library answer only.
    let first = env.core.send(Command::Search {
        query: "blu".into(),
        scope: SearchScope::All,
    });
    let second = env.core.send(Command::Search {
        query: "blue".into(),
        scope: SearchScope::All,
    });
    let events = wait_for(
        &env.events,
        Duration::from_secs(30),
        |e| matches!(e, Event::SearchResults(u) if u.request == second && u.done),
    );
    let late: Vec<_> = events
        .iter()
        .filter(|e| matches!(e, Event::SearchResults(u) if u.request == first && u.source == CATALOG))
        .collect();
    assert!(late.is_empty(), "{late:?}");
    assert_eq!(
        server.count("/search"),
        asked + 4,
        "only the newer search reached the plugin (once per kind)"
    );

    let error = env.fails(Command::Search {
        query: "x".into(),
        scope: SearchScope::Plugin {
            id: "org.example.missing".into(),
        },
    });
    assert!(error.contains("no source plugin"), "{error}");
}

#[test]
fn browses_a_catalogue_page_by_page() {
    let env = Env::new();
    let server = catalog_server(Service {
        nodes: HashMap::from([(
            "al3".to_string(),
            vec![hit("t1", "One", "A", 1_000), hit("t2", "Two", "A", 1_000)],
        )]),
        ..Service::default()
    });
    env.plugin("catalog", &catalog_manifest(), CATALOG, &server.url());

    let browse = |node: Option<&str>, page: u32| {
        let id = env.core.send(Command::Browse {
            plugin: CATALOG.into(),
            node: node.map(str::to_owned),
            page,
        });
        let events = wait_for(
            &env.events,
            Duration::from_secs(30),
            |e| matches!(e, Event::BrowsePage(p) if p.request == id),
        );
        match events.last() {
            Some(Event::BrowsePage(p)) => p.clone(),
            _ => unreachable!(),
        }
    };
    let root = browse(None, 0);
    assert_eq!(root.error, None);
    assert_eq!(root.items.len(), 1);
    assert_eq!(
        (root.items[0].id.as_str(), root.items[0].kind),
        ("albums", ItemKind::Folder)
    );
    assert_eq!(root.next_page, None);

    let first = browse(Some("albums"), 0);
    assert_eq!(first.items.len(), 100);
    assert_eq!(first.items[0].id, "al0");
    assert_eq!(first.next_page, Some(1));
    assert_eq!(first.node.as_deref(), Some("albums"));
    // The plugin got the node back whole: a folder, as it listed it.
    let asked = server.with_path("/browse");
    assert_eq!(asked.last().unwrap().query("kind").as_deref(), Some("folder"));

    // Page 2 straight away: the core fetches page 1 for its cursor first.
    let third = browse(Some("albums"), 2);
    assert_eq!(third.items.len(), 50);
    assert_eq!(third.items[0].id, "al200");
    assert_eq!(third.next_page, None);
    assert_eq!(server.count("/browse"), asked.len() + 2);

    // An album listed on page 0 opens as an album.
    let album = browse(Some("al3"), 0);
    assert_eq!(
        server
            .with_path("/browse")
            .last()
            .unwrap()
            .query("kind")
            .as_deref(),
        Some("album")
    );
    assert_eq!(album.items.len(), 2);
    assert!(album.items.iter().all(|i| i.track.is_some()));

    let missing = browse(Some("nothing"), 0);
    assert!(missing.error.is_some() && missing.items.is_empty());
}

#[test]
fn plays_a_source_track_with_lyrics_and_theme_from_its_plugin() {
    // Played in real time, so its lyrics, theme and picture come while it plays (once the
    // queue has ended, late answers no longer count).
    let env = Env::with(|c| {
        if let jf_core::OutputKind::WavFile { realtime, .. } = &mut c.output {
            *realtime = true;
        }
    });
    let server = catalog_server(Service {
        hits: vec![
            json!({ "id": "t1", "kind": "track", "title": "Tone One", "artist": "Test Artist, Guest",
                           "album": "Tones", "artist_id": "ar1", "album_id": "al1",
                           "duration_ms": 1_500, "artwork": "{base}/listed.png" }),
        ],
        audio: HashMap::from([("t1".to_string(), sine_flac(440.0, 1.5))]),
        lyrics: HashMap::from([("t1".to_string(), "[00:00.50]A test line\n".to_string())]),
        ..Service::default()
    });
    env.plugin("catalog", &catalog_manifest(), CATALOG, &server.url());
    let results = searched(&env, "tone", SearchScope::Plugin { id: CATALOG.into() });
    let track = track_of(find(&results[0].items, "Tone One"));

    let events = play_to_end(&env, vec![track.clone()]);
    let now: Vec<_> = events
        .iter()
        .filter_map(|e| match e {
            Event::NowPlaying(Some(n)) => Some(n.clone()),
            _ => None,
        })
        .collect();
    // One song: Now Playing comes again only with its picture from the cache.
    assert!(
        !now.is_empty() && now.iter().all(|n| n.uid == now[0].uid),
        "{:?}",
        events.iter().map(short).collect::<Vec<_>>()
    );
    let np = &now[0];
    let last = now.last().unwrap();
    assert!(
        matches!(&last.artwork, Some(ArtworkRef::File(path)) if path.is_file()),
        "the picture through the plugin, kept: {:?}",
        last.artwork
    );
    assert_eq!(np.track, track);
    assert_eq!(
        (np.title.as_str(), np.artist.as_deref(), np.album.as_deref()),
        ("Tone One", Some("Test Artist, Guest"), Some("Tones"))
    );
    // Its primary artist and its album open the source's pages (ADR-0038 §3); the plugin names
    // no other artist, so the guest is plain text.
    let artist_page = ItemRef::Source {
        plugin: CATALOG.into(),
        item_kind: ItemKind::Artist,
        id: "ar1".into(),
    };
    let names: Vec<(&str, Option<&ItemRef>)> = np
        .artists
        .iter()
        .map(|a| (a.text.as_str(), a.page.as_ref()))
        .collect();
    assert_eq!(names, [("Test Artist", Some(&artist_page)), (", Guest", None)]);
    assert_eq!(
        np.album_page,
        Some(ItemRef::Source {
            plugin: CATALOG.into(),
            item_kind: ItemKind::Album,
            id: "al1".into(),
        })
    );
    assert_eq!(np.duration_ms, Some(1_500));
    assert_eq!(np.path, None);
    assert_eq!(
        np.artwork,
        Some(ArtworkRef::Url(format!("{}/listed.png", server.url())))
    );
    let format = np.format.as_ref().expect("the stream's format");
    assert_eq!((format.codec.as_str(), format.sample_rate), ("flac", RATE));

    // Buffering while the URL was resolved, then playing.
    let buffering: Vec<bool> = events
        .iter()
        .filter_map(|e| match e {
            Event::Buffering { uid, buffering } if *uid == np.uid => Some(*buffering),
            _ => None,
        })
        .collect();
    assert_eq!(buffering.first(), Some(&true));
    assert_eq!(buffering.last(), Some(&false));

    // The audio came through the plugin's stream URL, with its headers.
    let (rate, left) = read_wav(&env.out);
    let seconds = left.len() as f64 / f64::from(rate);
    assert!((seconds - 1.5).abs() < 0.05, "rendered {seconds} s");
    let f = frequency(&left[2_000..left.len() - 2_000], rate);
    assert!((f - 440.0).abs() < 5.0, "{f} Hz");
    let streams = server.with_path("/stream/t1.flac");
    assert!(!streams.is_empty());
    assert!(streams.iter().all(|r| r.header("x-token") == Some("abc")));
    assert_eq!(server.count("/resolve"), 1);

    // Lyrics and theme colours came through the plugin too.
    let mut lyrics = None;
    let mut theme = None;
    for e in events.iter() {
        match e {
            Event::Lyrics(l) if l.uid == np.uid => lyrics = Some(l.clone()),
            Event::Theme(t) if t.uid == Some(np.uid) => theme = Some(t.clone()),
            _ => {}
        }
    }
    if lyrics.is_none() || theme.is_none() {
        wait_for(&env.events, Duration::from_secs(20), |e| {
            match e {
                Event::Lyrics(l) if l.uid == np.uid => lyrics = Some(l.clone()),
                Event::Theme(t) if t.uid == Some(np.uid) => theme = Some(t.clone()),
                _ => {}
            }
            lyrics.is_some() && theme.is_some()
        });
    }
    let lyrics = lyrics.unwrap();
    assert_eq!(lyrics.source, Some(LyricsSource::Plugin(CATALOG.into())));
    let doc = lyrics.doc.as_ref().expect("lyrics");
    assert_eq!(doc.lines.len(), 1);
    assert_eq!(
        doc.source.origin.as_deref(),
        Some("Test org.jellyfesh.test.catalog")
    );
    assert!(lyrics.timeline.is_some(), "synced lyrics have a timeline");
    let theme = theme.unwrap();
    assert!(theme.from_artwork, "the red artwork gives the hue");
    assert!(theme.hue < 45.0 || theme.hue > 330.0, "red, got {}", theme.hue);
    assert!(theme.backdrop_light.as_ref().is_some_and(|p| p.is_file()));
    let art = server.with_path("/art/t1.png");
    assert_eq!(art.len(), 1);
    assert_eq!(art[0].header("x-art"), Some("1"), "the plugin's artwork headers");
}

#[test]
fn source_tracks_join_gaplessly_and_refused_urls_are_resolved_again() {
    // Paced like a device, so the next track is prepared while one plays.
    let env = Env::with(|c| {
        if let jf_core::OutputKind::WavFile { realtime, .. } = &mut c.output {
            *realtime = true;
        }
    });
    let server = catalog_server(Service {
        hits: vec![hit("t1", "First", "A", 1_000), hit("t2", "Second", "A", 1_000)],
        audio: HashMap::from([
            ("t1".to_string(), sine_flac(440.0, 1.0)),
            ("t2".to_string(), sine_flac(660.0, 1.0)),
        ]),
        // The second track's first URL has expired by the time it is fetched.
        refuse_first: Mutex::new(vec!["t2".to_string()]),
        ..Service::default()
    });
    env.plugin("catalog", &catalog_manifest(), CATALOG, &server.url());
    let results = searched(&env, "x", SearchScope::Plugin { id: CATALOG.into() });
    let tracks = vec![
        track_of(find(&results[0].items, "First")),
        track_of(find(&results[0].items, "Second")),
    ];

    let events = play_to_end(&env, tracks);
    let mut titles: Vec<_> = events
        .iter()
        .filter_map(|e| match e {
            Event::NowPlaying(Some(n)) => Some(n.title.clone()),
            _ => None,
        })
        .collect();
    // Now Playing comes again when its picture is in the cache.
    titles.dedup();
    assert_eq!(titles, vec!["First", "Second"]);
    assert!(
        !events.iter().any(|e| matches!(e, Event::Error { .. })),
        "{:?}",
        events.iter().map(short).collect::<Vec<_>>()
    );

    // The refusal was answered by resolving the URL again through the
    // plugin (the engine's resolver), and the stream went on.
    let resolves: Vec<_> = server
        .with_path("/resolve")
        .iter()
        .filter_map(|r| r.query("id"))
        .collect();
    assert_eq!(
        resolves.iter().filter(|id| *id == "t2").count(),
        2,
        "{resolves:?}"
    );
    let t2: Vec<_> = server.with_path("/stream/t2.flac");
    assert!(t2.len() >= 2);
    // The second track was resolved and fetched while the first played, so
    // the engine joined them gaplessly.
    let t1_start = server.with_path("/stream/t1.flac")[0].at;
    let ahead = t2[0].at.duration_since(t1_start);
    assert!(
        ahead < Duration::from_millis(900),
        "the second stream opened {ahead:?} after the first"
    );

    // Both tracks back to back with no gap: 2 s of tone, the second at 660 Hz.
    let (rate, left) = read_wav(&env.out);
    let seconds = left.len() as f64 / f64::from(rate);
    assert!((seconds - 2.0).abs() < 0.05, "rendered {seconds} s");
    let quiet = left[1_000..left.len() - 1_000]
        .windows(64)
        .filter(|w| w.iter().all(|s| s.abs() < 1e-4))
        .count();
    assert_eq!(quiet, 0, "no silence between the tracks");
    let second = &left[left.len() / 2 + 2_000..left.len() - 2_000];
    let f = frequency(second, rate);
    assert!((f - 660.0).abs() < 8.0, "{f} Hz");
}

#[test]
fn plays_and_queues_whole_source_collections() {
    let env = Env::new();
    let locked = |id: &str| json!({ "id": id, "kind": "track", "title": format!("Locked {id}"), "playable": false, "reason": "paywall" });
    let server = catalog_server(Service {
        hits: vec![
            json!({ "id": "al1", "kind": "album", "title": "Album One", "artist": "A" }),
            json!({ "id": "al2", "kind": "album", "title": "All Locked", "artist": "A" }),
        ],
        audio: HashMap::from([
            ("t1".to_string(), sine_flac(440.0, 0.4)),
            ("t3".to_string(), sine_flac(550.0, 0.4)),
            ("t4".to_string(), sine_flac(660.0, 0.4)),
        ]),
        // Three pages of two: every page is fetched.
        nodes: HashMap::from([
            (
                "al1".to_string(),
                vec![
                    hit("t1", "One", "A", 400),
                    locked("t2"),
                    hit("t3", "Three", "A", 400),
                    json!({ "id": "sub", "kind": "folder", "title": "Extras" }),
                    hit("t4", "Four", "A", 400),
                ],
            ),
            ("al2".to_string(), vec![locked("t9")]),
        ]),
        ..Service::default()
    });
    env.plugin("catalog", &catalog_manifest(), CATALOG, &server.url());
    searched(&env, "album", SearchScope::Plugin { id: CATALOG.into() });

    // Start at the locked track: it is left out, and play starts at the next.
    // It starts once the page with that one is in; the last page joins after.
    let (mut playing, mut queued) = (false, false);
    let events = env.run(
        Command::PlayCollection {
            collection: Collection::Source {
                plugin: CATALOG.into(),
                id: "al1".into(),
                item_kind: ItemKind::Album,
            },
            start: 1,
            shuffle: false,
        },
        |e| {
            playing |= matches!(e, Event::NowPlaying(Some(n)) if n.title == "Three");
            queued |= matches!(e, Event::Queue(q) if q.len == 3);
            playing && queued
        },
    );
    let lengths: Vec<u32> = queue_lengths(&events);
    assert_eq!(
        lengths.first(),
        Some(&2),
        "played from the first two pages: {lengths:?}"
    );
    let queue = env.core.queue_window(0, 10);
    let ids: Vec<_> = queue
        .iter()
        .map(|i| match &i.track {
            TrackRef::Source(t) => t.id.clone(),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(ids, vec!["t1", "t3", "t4"]);
    assert!(
        server
            .with_path("/browse")
            .iter()
            .all(|r| r.query("kind").as_deref() == Some("album"))
    );
    assert_eq!(server.count("/browse"), 3, "three pages");

    env.run(
        Command::EnqueueCollection {
            collection: Collection::Source {
                plugin: CATALOG.into(),
                id: "al1".into(),
                item_kind: ItemKind::Album,
            },
            play_next: false,
        },
        |e| matches!(e, Event::Queue(q) if q.len == 6),
    );

    let error = env.fails(Command::PlayCollection {
        collection: Collection::Source {
            plugin: CATALOG.into(),
            id: "al2".into(),
            item_kind: ItemKind::Album,
        },
        start: 0,
        shuffle: false,
    });
    assert_eq!(error, "nothing to play: Needs a subscription or a purchase");
}

#[test]
fn adds_whole_source_collections_to_a_playlist() {
    let env = Env::new();
    let locked = |id: &str| json!({ "id": id, "kind": "track", "title": format!("Locked {id}"), "playable": false, "reason": "paywall" });
    let server = catalog_server(Service {
        // Three pages of two: every page is fetched; the locked song and the folder are left out.
        nodes: HashMap::from([
            (
                "al1".to_string(),
                vec![
                    hit("t1", "One", "A", 400),
                    locked("t2"),
                    hit("t3", "Three", "A", 400),
                    json!({ "id": "sub", "kind": "folder", "title": "Extras" }),
                    hit("t4", "Four", "A", 400),
                ],
            ),
            ("al2".to_string(), vec![locked("t9")]),
        ]),
        ..Service::default()
    });
    // With a link template for songs (API 1.1).
    let manifest = catalog_manifest().replacen("api_version = \"1.0\"", "api_version = \"1.1\"", 1)
        + "\n[links]\ntrack = \"https://music.example.com/song/{id}\"\n";
    let summary = env.plugin("catalog", &manifest, CATALOG, &server.url());
    assert!(summary.searchable, "on, with search and no sign-in to wait for");
    let events = env.run(
        Command::CreatePlaylist {
            name: "Mix".into(),
            tracks: Vec::new(),
        },
        |e| matches!(e, Event::PlaylistCreated { .. }),
    );
    let Some(Event::PlaylistCreated { id: playlist, .. }) = events.last() else {
        unreachable!()
    };
    let playlist = *playlist;
    let album = |id: &str| Collection::Source {
        plugin: CATALOG.into(),
        id: id.into(),
        item_kind: ItemKind::Album,
    };
    let rows = || -> Vec<(String, Option<String>)> {
        env.core
            .playlist_entries(playlist, 0, 10)
            .unwrap()
            .into_iter()
            .map(|e| (e.row.title, e.row.link))
            .collect()
    };
    let link = |id: &str| Some(format!("https://music.example.com/song/{id}"));

    let before = env.core.snapshot().library_revision;
    env.run(
        Command::AddCollectionToPlaylist {
            id: playlist,
            collection: album("al1"),
        },
        |e| matches!(e, Event::LibraryChanged { revision } if *revision > before),
    );
    let added = vec![
        ("One".to_string(), link("t1")),
        ("Three".to_string(), link("t3")),
        ("Four".to_string(), link("t4")),
    ];
    assert_eq!(rows(), added);
    assert_eq!(server.count("/browse"), 3, "three pages");
    assert!(
        server
            .with_path("/browse")
            .iter()
            .all(|r| r.query("kind").as_deref() == Some("album"))
    );

    // Failures are the command's error, in words, and add nothing.
    assert_eq!(
        env.fails(Command::AddCollectionToPlaylist {
            id: playlist,
            collection: album("al2"),
        }),
        "nothing to add: Needs a subscription or a purchase"
    );
    assert_eq!(
        env.fails(Command::AddCollectionToPlaylist {
            id: 999,
            collection: album("al1"),
        }),
        "library: no playlist with id 999"
    );
    assert_eq!(
        server.count("/browse"),
        4,
        "a playlist that isn't there asks nothing"
    );
    let error = env.fails(Command::AddCollectionToPlaylist {
        id: playlist,
        collection: album("gone"),
    });
    assert_eq!(error, "not found", "the service's reason");
    assert_eq!(rows(), added);

    // Queued, the songs keep their links (ADR-0028 §3).
    env.run(
        Command::EnqueueCollection {
            collection: album("al1"),
            play_next: false,
        },
        |e| matches!(e, Event::Queue(q) if q.len == 3),
    );
    let links: Vec<_> = env.core.queue_window(0, 10).into_iter().map(|i| i.link).collect();
    assert_eq!(links, [link("t1"), link("t3"), link("t4")]);
    let queue = env.core.snapshot().queue;
    let links: Vec<_> = queue.up_next.iter().map(|i| i.link.clone()).collect();
    assert_eq!(links, [link("t1"), link("t3"), link("t4")]);
}

/// The lengths the queue had, in order (each once, leaving out an empty queue).
fn queue_lengths(events: &[Event]) -> Vec<u32> {
    let mut lengths: Vec<u32> = events
        .iter()
        .filter_map(|e| match e {
            Event::Queue(q) if q.len > 0 => Some(q.len as u32),
            _ => None,
        })
        .collect();
    lengths.dedup();
    lengths
}

#[test]
fn a_long_playlist_plays_from_its_first_page_and_grows() {
    let env = Env::new();
    let ids: Vec<String> = (1..=7).map(|n| format!("p{n}")).collect();
    let server = catalog_server(Service {
        audio: ids.iter().map(|id| (id.clone(), sine_flac(440.0, 0.4))).collect(),
        // Four pages: 2, 2, 2 and 1.
        nodes: HashMap::from([(
            "pl1".to_string(),
            ids.iter()
                .map(|id| hit(id, &format!("Song {id}"), "A", 400))
                .collect(),
        )]),
        ..Service::default()
    });
    env.plugin("catalog", &catalog_manifest(), CATALOG, &server.url());
    let playlist = || Collection::Source {
        plugin: CATALOG.into(),
        id: "pl1".into(),
        // Never listed in this run: the kind says what it is.
        item_kind: ItemKind::Playlist,
    };

    let events = env.run(
        Command::PlayCollection {
            collection: playlist(),
            start: 0,
            shuffle: false,
        },
        |e| matches!(e, Event::Queue(q) if q.len == 7),
    );
    assert_eq!(
        queue_lengths(&events),
        vec![2, 4, 6, 7],
        "each page joins as it arrives"
    );
    let queued: Vec<String> = env
        .core
        .queue_window(0, 10)
        .iter()
        .map(|i| match &i.track {
            TrackRef::Source(t) => t.id.clone(),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(queued, ids, "in the playlist's order");
    let browsed = server.with_path("/browse");
    assert_eq!(browsed.len(), 4);
    assert!(
        browsed
            .iter()
            .all(|r| r.query("kind").as_deref() == Some("playlist")),
        "fetched as a playlist, not an album"
    );

    // Shuffle: every page first, then the whole list shuffled (ADR-0044).
    let events = env.run(
        Command::PlayCollection {
            collection: playlist(),
            start: 0,
            shuffle: true,
        },
        |e| matches!(e, Event::Queue(q) if q.len == 7 && q.shuffle),
    );
    let first_shuffled = events.iter().find_map(|e| match e {
        Event::Queue(q) if q.shuffle && q.len > 0 => Some(q.len),
        _ => None,
    });
    assert_eq!(first_shuffled, Some(7), "the whole list at once");
    let mut shuffled: Vec<String> = env
        .core
        .queue_window(0, 10)
        .iter()
        .map(|i| match &i.track {
            TrackRef::Source(t) => t.id.clone(),
            other => panic!("{other:?}"),
        })
        .collect();
    shuffled.sort();
    assert_eq!(shuffled, ids, "each song once");
}

#[test]
fn streams_are_asked_for_at_the_streaming_level_and_reopen_when_it_changes() {
    // In real time, so the level can change while the first song plays.
    let env = Env::with(|c| {
        if let jf_core::OutputKind::WavFile { realtime, .. } = &mut c.output {
            *realtime = true;
        }
    });
    let server = catalog_server(Service {
        hits: vec![
            hit("q1", "Long One", "A", 3_000),
            hit("q2", "Short Two", "A", 1_000),
        ],
        audio: HashMap::from([
            ("q1".to_string(), sine_flac(440.0, 3.0)),
            ("q2".to_string(), sine_flac(550.0, 1.0)),
        ]),
        ..Service::default()
    });
    // A catalogue that offers three levels.
    let manifest = catalog_manifest().replacen("api_version = \"1.0\"", "api_version = \"1.3\"", 1)
        + "\n[content_policy]\nqualities = [\"lossless\", \"high\", \"low\"]\n";
    env.plugin("catalog", &manifest, CATALOG, &server.url());
    let results = searched(&env, "one", SearchScope::Plugin { id: CATALOG.into() });
    let tracks = vec![
        track_of(find(&results[0].items, "Long One")),
        track_of(find(&results[0].items, "Short Two")),
    ];
    let asked = |id: &str| -> Vec<String> {
        server
            .with_path("/resolve")
            .iter()
            .filter(|r| r.query("id").as_deref() == Some(id))
            .filter_map(|r| r.query("quality"))
            .collect()
    };

    // Auto on a metered network asks for High.
    env.core.send(Command::SetNetworkState {
        online: true,
        metered: true,
    });
    let events = env.run(
        Command::PlayTracks { tracks, start: 0 },
        |e| matches!(e, Event::NowPlaying(Some(n)) if n.title == "Long One"),
    );
    let first = events
        .iter()
        .find_map(|e| match e {
            Event::NowPlaying(Some(n)) => Some(n.clone()),
            _ => None,
        })
        .unwrap();
    assert_eq!(first.quality_level, Some(StreamingQuality::High));
    assert_eq!(
        first.qualities,
        [
            StreamingQuality::Auto,
            StreamingQuality::Lossless,
            StreamingQuality::High,
            StreamingQuality::Low
        ]
    );
    assert_eq!(asked("q1"), ["high"]);

    // Normal, which the catalogue lacks, asks for Low; the song reopens where it is.
    std::thread::sleep(Duration::from_millis(1_000));
    let settings = Settings {
        streaming_quality: StreamingQuality::Normal,
        ..(*env.core.snapshot().settings).clone()
    };
    env.run(Command::SetSettings { settings }, |e| {
        matches!(e, Event::NowPlaying(Some(n))
            if n.uid == first.uid && n.quality_level == Some(StreamingQuality::Low))
    });
    assert_eq!(asked("q1"), ["high", "low"]);
    wait_for(
        &env.events,
        Duration::from_secs(30),
        |e| matches!(e, Event::Playback(p) if p.status == Status::Ended),
    );
    assert_eq!(
        asked("q2").last().map(String::as_str),
        Some("low"),
        "the next song too"
    );

    // Not started again from the top: about 3 s and 1 s of audio, not 4 s and 1 s.
    let (rate, left) = read_wav(&env.out);
    let seconds = left.len() as f64 / f64::from(rate);
    assert!(seconds < 4.5, "rendered {seconds} s");
}

#[test]
fn the_plugins_own_quality_carries_over_once() {
    let env = Env::with(|c| {
        c.persist_session = true;
        c.restore_session = true;
        // A Jellyfin set to High and a NetEase that followed the app, from v0.0.7.
        for (id, quality) in [
            ("org.jellyfesh.jellyfin", "high"),
            ("org.jellyfesh.netease", "app"),
        ] {
            let dir = c.data_dir.join("plugins").join("data").join(id);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(
                dir.join("settings.json"),
                format!(r#"{{"quality": "{quality}"}}"#),
            )
            .unwrap();
        }
    });
    assert_eq!(
        env.core.snapshot().settings.streaming_quality,
        StreamingQuality::High
    );
}

#[test]
fn each_kind_is_searched_on_its_own_with_show_more() {
    let env = Env::new();
    let mut hits: Vec<serde_json::Value> = (1..=25)
        .map(|n| hit(&format!("s{n}"), &format!("Song {n}"), "A", 1_000))
        .collect();
    hits.push(json!({ "id": "a1", "kind": "album", "title": "Album One", "artist": "A" }));
    let server = catalog_server(Service {
        hits,
        ..Service::default()
    });
    env.plugin("catalog", &catalog_manifest(), CATALOG, &server.url());
    let results = searched(&env, "song", SearchScope::Plugin { id: CATALOG.into() });
    let section = results.iter().rev().find(|u| u.source == CATALOG).unwrap();
    let group = |kind: ItemKind| section.groups.iter().find(|g| g.kind == kind).unwrap();
    let songs = group(ItemKind::Track);
    assert_eq!(
        (songs.items.len(), songs.next.as_deref(), songs.total),
        (20, Some("20"), Some(25)),
        "20 songs first, with Show More"
    );
    let albums = group(ItemKind::Album);
    assert_eq!((albums.items.len(), albums.next.as_deref()), (1, None));
    let kinds: Vec<String> = server
        .with_path("/search")
        .iter()
        .filter_map(|r| r.query("kind"))
        .collect();
    for kind in ["track", "album", "artist", "playlist"] {
        assert!(
            kinds.iter().any(|k| k == kind),
            "{kind} asked on its own: {kinds:?}"
        );
    }

    let events = env.run(
        Command::SearchMore {
            plugin: CATALOG.into(),
            kind: ItemKind::Track,
            cursor: "20".into(),
        },
        |e| matches!(e, Event::SearchPage(_)),
    );
    let Some(Event::SearchPage(page)) = events.last() else {
        unreachable!()
    };
    assert_eq!((page.items.len(), page.next.as_deref()), (5, None));
    assert!(page.items.iter().all(|i| i.kind == ItemKind::Track));
}

const LIBRARY: &str = "org.jellyfesh.test.library";

/// The test plugin with API 1.3's `library` and `download`.
fn library_manifest() -> String {
    format!(
        "id = {LIBRARY:?}\nname = \"Test Library\"\nversion = \"1.0.0\"\napi_version = \"1.3\"\n\
         author = \"Jellyfesh tests\"\ndescription = \"A plugin for tests\"\n\
         capabilities = [\"browse\", \"library\", \"download\"]\nplayback_mode = \"stream\"\n\
         \n[network]\nallow = [\"${{settings.server_url}}\"]\nmax_rps = 20\n\
         \n[settings]\nschema = \"settings.schema.json\"\n"
    )
}

#[test]
fn a_sources_likes_and_playlists_are_listed_paged_kept_and_saved_as_a_playlist() {
    use jf_core::{SourceLibraryPart, SourceLibrarySnapshot};
    let env = Env::new();
    let server = TestServer::start(|_| Response::new(404, "nothing here"));
    let summary = env.plugin("library", &library_manifest(), LIBRARY, &server.url());
    assert!(!summary.searchable, "it has no search");

    // Refreshed: the lists load; liked artists are left out (the source keeps none).
    let loaded = |s: &SourceLibrarySnapshot| {
        s.sources.iter().any(|source| {
            source.plugin == LIBRARY
                && source
                    .lists
                    .iter()
                    .all(|l| !l.loading && l.refreshed_at_ms.is_some())
        })
    };
    let events = env.run(
        Command::RefreshSourceLibrary { plugin: None },
        |e| matches!(e, Event::SourceLibrary(s) if loaded(s)),
    );
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::SourceLibrary(s) if s.sources.iter().any(|x| x.lists.iter().any(|l| l.loading)))),
        "loading first"
    );
    let snapshot = env.core.snapshot().source_library;
    let source = snapshot.sources.iter().find(|s| s.plugin == LIBRARY).unwrap();
    assert_eq!(source.name, "Test Library");
    let parts: Vec<SourceLibraryPart> = source.lists.iter().map(|l| l.part).collect();
    assert_eq!(
        parts,
        [
            SourceLibraryPart::LikedSongs,
            SourceLibraryPart::LikedAlbums,
            SourceLibraryPart::Playlists
        ]
    );
    let songs = &source.lists[0];
    assert_eq!(songs.entries.len(), 5);
    assert_eq!(songs.entries[0].item.title, "Invented Song 1");
    assert_eq!((songs.total, songs.next.as_deref()), (Some(5), None));
    let playlists = &source.lists[2];
    let flags: Vec<(&str, bool, bool)> = playlists
        .entries
        .iter()
        .map(|e| (e.item.id.as_str(), e.owned, e.songs_listed))
        .collect();
    assert_eq!(
        flags,
        [
            ("pl:mine", true, true),
            ("pl:followed", false, true),
            ("pl:followed-unlisted", false, false)
        ]
    );
    let kept = env
        .dir
        .path()
        .join("data")
        .join("source-library")
        .join(format!("{LIBRARY}.json"));
    assert!(kept.is_file(), "kept on disk");

    // More of a list goes to the app.
    let events = env.run(
        Command::SourceLibraryMore {
            plugin: LIBRARY.into(),
            part: SourceLibraryPart::LikedSongs,
            cursor: "2".into(),
        },
        |e| matches!(e, Event::SourceLibraryPage(_)),
    );
    let Some(Event::SourceLibraryPage(page)) = events.last() else {
        unreachable!()
    };
    let titles: Vec<&str> = page.entries.iter().map(|e| e.item.title.as_str()).collect();
    assert_eq!(titles, ["Invented Song 3", "Invented Song 4", "Invented Song 5"]);
    assert_eq!((page.next.as_deref(), page.error.as_deref()), (None, None));

    // Save as Playlist: the songs as the source's items; a playlist whose songs
    // the source does not list cannot be saved.
    let events = env.run(
        Command::SavePlaylistCopy {
            plugin: LIBRARY.into(),
            id: "pl:mine".into(),
            name: "Invented Mix (Copy)".into(),
        },
        |e| matches!(e, Event::PlaylistCreated { .. }),
    );
    let Some(Event::PlaylistCreated { id: playlist, .. }) = events.last() else {
        unreachable!()
    };
    let entries = env.core.playlist_entries(*playlist, 0, 10).unwrap();
    let rows: Vec<(&str, bool)> = entries
        .iter()
        .map(|e| {
            (
                e.row.title.as_str(),
                matches!(&e.row.track, TrackRef::Source(t) if t.plugin == LIBRARY),
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            ("Invented Song 1", true),
            ("Invented Song 2", true),
            ("Invented Song 3", true)
        ]
    );
    assert!(
        !env.fails(Command::SavePlaylistCopy {
            plugin: LIBRARY.into(),
            id: "pl:followed-unlisted".into(),
            name: "Their Mix".into(),
        })
        .is_empty()
    );

    // Uninstalled: it leaves the slice, and its kept lists are deleted.
    env.run(
        Command::UninstallPlugin { id: LIBRARY.into() },
        |e| matches!(e, Event::SourceLibrary(s) if s.sources.is_empty()),
    );
    assert!(!kept.exists());
}

#[test]
fn songs_download_from_a_source_that_offers_it_and_play_offline() {
    use jf_core::{
        DownloadError, DownloadState, DownloadTarget, DownloadsSnapshot, QualityNote, SourceTrack,
    };
    let folder = tempfile::tempdir().unwrap();
    let downloads = folder.path().to_path_buf();
    let env = Env::with(|c| c.downloads_dir = Some(downloads.clone()));
    let flac = sine_flac(440.0, 0.5);
    let served = flac.clone();
    let server = TestServer::start(move |request| match request.path() {
        "/files/tr-1.flac" | "/files/tr-3.flac" if request.header("x-token") == Some("test-token") => {
            Response::ranged(request, &served, "audio/flac")
        }
        // Subsonic's refusal when the server decides: 200 with its JSON error 50.
        "/files/tr-2.flac" => Response::new(
            200,
            r#"{"subsonic-response":{"status":"failed","error":{"code":50,"message":"not authorized"}}}"#,
        )
        .header("content-type", "application/json"),
        _ => Response::new(404, "no such file"),
    });
    env.plugin("library", &library_manifest(), LIBRARY, &server.url());
    let song = |n: usize| {
        TrackRef::Source(SourceTrack {
            plugin: LIBRARY.into(),
            id: format!("tr:{n}"),
            title: format!("Invented Song {n}"),
            artist: Some("Invented Artist".into()),
            album: Some("Invented Album".into()),
            duration_ms: Some(1_500),
            artwork_url: None,
            isrc: None,
            artist_id: None,
            album_id: None,
        })
    };
    let state =
        |s: &DownloadsSnapshot, id: &str| s.items.iter().find(|i| i.track.id == id).map(|i| i.state.clone());

    env.run(
        Command::Download {
            target: DownloadTarget::Track { track: song(1) },
            choices: None,
        },
        |e| matches!(e, Event::Downloads(s) if state(s, "tr:1") == Some(DownloadState::Done)),
    );
    let item = env
        .core
        .snapshot()
        .downloads
        .items
        .iter()
        .find(|i| i.track.id == "tr:1")
        .cloned()
        .unwrap();
    let path = item.path.clone().expect("the file");
    assert_eq!(
        path.strip_prefix(&downloads).unwrap(),
        Path::new("Invented Artist/Invented Album/Invented Song 1.flac"),
        "named by the template"
    );
    assert_eq!(std::fs::read(&path).unwrap(), flac, "the original, byte for byte");
    assert!(item.original);
    wait_for(&env.events, Duration::from_secs(30), |e| {
        matches!(e, Event::Downloads(s)
            if s.items.iter().any(|i| i.track.id == "tr:1" && i.library_id.is_some()))
    });
    // Each core has its own downloads: one starting meanwhile, as other tests' cores do in this
    // process, does not make this one stream the song instead of playing its file.
    let _other = Env::new();

    // The song plays its file. The note is read from the event, not from a
    // snapshot afterwards: the test song lasts less than a second and may
    // already have ended by then (it did on macOS).
    let events = env.run(
        Command::PlayTracks {
            tracks: vec![song(1)],
            start: 0,
        },
        |e| matches!(e, Event::NowPlaying(Some(n)) if n.path.as_deref() == Some(path.as_path())),
    );
    let Some(Event::NowPlaying(Some(now))) = events.last() else {
        panic!("the last event is the one that matched");
    };
    assert_eq!(now.quality_note, Some(QualityNote::FilesPlayAsTheyAre));

    // A refusal in the body (Subsonic's error 50) is no file; the playlist's
    // other new song downloads.
    env.run(
        Command::Download {
            target: DownloadTarget::Collection {
                plugin: LIBRARY.into(),
                id: "pl:mine".into(),
                item_kind: ItemKind::Playlist,
            },
            choices: None,
        },
        |e| {
            matches!(e, Event::Downloads(s)
                if state(s, "tr:3") == Some(DownloadState::Done)
                    && matches!(state(s, "tr:2"), Some(DownloadState::Failed { .. })))
        },
    );
    assert_eq!(
        state(&env.core.snapshot().downloads, "tr:2"),
        Some(DownloadState::Failed {
            error: DownloadError::NotAllowed {
                service: "Test Library".into()
            }
        })
    );
    assert!(server.with_path("/files/tr-1.flac").len() == 1, "once");

    // Remove Download deletes the file.
    env.run(
        Command::RemoveDownload { id: item.id },
        |e| matches!(e, Event::Downloads(s) if !s.items.iter().any(|i| i.id == item.id)),
    );
    assert!(!path.exists());
}

#[test]
fn downloads_save_each_albums_cover_once_and_keep_originals_byte_for_byte() {
    use jf_core::{DownloadState, DownloadTarget, DownloadsSnapshot, SourceTrack};
    let folder = tempfile::tempdir().unwrap();
    let downloads = folder.path().to_path_buf();
    let env = Env::with(|c| c.downloads_dir = Some(downloads.clone()));
    let flac = sine_flac(440.0, 0.5);
    let cover = png([40, 120, 200], 8);
    let (served, art) = (flac.clone(), cover.clone());
    let server = TestServer::start(move |request| match request.path() {
        "/files/tr-1.flac" | "/files/tr-2.flac" | "/files/tr-3.flac" | "/files/tr-4.flac" => {
            Response::ranged(request, &served, "audio/flac")
        }
        "/art/al-1.png" => Response::new(200, art.clone()).header("content-type", "image/png"),
        _ => Response::new(404, "no such file"),
    });
    env.plugin("library", &library_manifest(), LIBRARY, &server.url());
    // Save Cover Image and Save .lrc Files on, every tag checked, Add Missing Tags off.
    let mut settings = (*env.core.snapshot().settings).clone();
    settings.downloads.save_cover_image = true;
    settings.downloads.save_lrc_files = true;
    env.run(
        Command::SetSettings {
            settings: settings.clone(),
        },
        |e| matches!(e, Event::Settings(s) if s.downloads.save_cover_image),
    );
    let art_url = format!("{}/art/al-1.png", server.url());
    let song = |n: usize| {
        TrackRef::Source(SourceTrack {
            plugin: LIBRARY.into(),
            id: format!("tr:{n}"),
            title: format!("Invented Song {n}"),
            artist: Some("Invented Artist".into()),
            album: Some("Invented Album".into()),
            duration_ms: Some(1_500),
            artwork_url: Some(art_url.clone()),
            isrc: None,
            artist_id: None,
            album_id: None,
        })
    };
    let done = |s: &DownloadsSnapshot, id: &str| {
        s.items
            .iter()
            .any(|i| i.track.id == id && i.state == DownloadState::Done)
    };
    let download = |n: usize| {
        env.run(
            Command::Download {
                target: DownloadTarget::Track { track: song(n) },
                choices: None,
            },
            |e| matches!(e, Event::Downloads(s) if done(s, &format!("tr:{n}"))),
        );
    };
    download(1);
    download(2);
    let album = downloads.join("Invented Artist").join("Invented Album");
    assert_eq!(
        std::fs::read(album.join("cover.png")).unwrap(),
        cover,
        "in the album's folder"
    );
    assert_eq!(
        server.count("/art/al-1.png"),
        1,
        "the second song finds the album's cover and fetches nothing"
    );
    for n in [1, 2] {
        let path = album.join(format!("Invented Song {n}.flac"));
        assert_eq!(std::fs::read(path).unwrap(), flac, "an original, byte for byte");
    }
    let mut names: Vec<String> = std::fs::read_dir(&album)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(
        names,
        ["Invented Song 1.flac", "Invented Song 2.flac", "cover.png"],
        "the source has no lyrics: no .lrc"
    );

    // A template without album folders: each song's cover is named after it.
    settings.downloads.name_template = "{artist}/{title}".into();
    env.run(
        Command::SetSettings {
            settings: settings.clone(),
        },
        |e| matches!(e, Event::Settings(s) if s.downloads.name_template == "{artist}/{title}"),
    );
    download(3);
    let artist = downloads.join("Invented Artist");
    assert_eq!(std::fs::read(artist.join("Invented Song 3.png")).unwrap(), cover);
    assert_eq!(
        std::fs::read(artist.join("Invented Song 3.flac")).unwrap(),
        flac,
        "byte for byte"
    );

    // Remove Download… takes the song's own cover with it; the album's stays with its songs.
    let item = |id: &str| {
        env.core
            .snapshot()
            .downloads
            .items
            .iter()
            .find(|i| i.track.id == id)
            .cloned()
            .unwrap()
    };
    let third = item("tr:3");
    env.run(
        Command::RemoveDownload { id: third.id },
        |e| matches!(e, Event::Downloads(s) if !s.items.iter().any(|i| i.id == third.id)),
    );
    assert!(!artist.join("Invented Song 3.flac").exists() && !artist.join("Invented Song 3.png").exists());
    let first = item("tr:1");
    env.run(
        Command::RemoveDownload { id: first.id },
        |e| matches!(e, Event::Downloads(s) if !s.items.iter().any(|i| i.id == first.id)),
    );
    assert!(
        album.join("cover.png").exists(),
        "the album's second song keeps it"
    );
    let second = item("tr:2");
    env.run(
        Command::RemoveDownload { id: second.id },
        |e| matches!(e, Event::Downloads(s) if !s.items.iter().any(|i| i.id == second.id)),
    );
    assert!(
        !album.join("cover.png").exists(),
        "it goes with the album's last download"
    );

    // Add Missing Tags on: the original gains the checked tags it lacks (the cover among them).
    settings.downloads.add_missing_tags = true;
    env.run(
        Command::SetSettings { settings },
        |e| matches!(e, Event::Settings(s) if s.downloads.add_missing_tags),
    );
    download(4);
    let tagged = std::fs::read(artist.join("Invented Song 4.flac")).unwrap();
    assert_ne!(tagged, flac, "asked for tags: no longer byte for byte");
    let file = lofty::read_from_path(artist.join("Invented Song 4.flac")).unwrap();
    use lofty::file::TaggedFileExt;
    let tag = file.primary_tag().expect("tags");
    assert_eq!(
        tag.get_string(lofty::tag::ItemKey::TrackTitle),
        Some("Invented Song 4")
    );
    assert_eq!(tag.pictures().len(), 1);
}

/// The Download sheet's choices (ADR-0041): another folder, quality and files for one download,
/// the settings untouched, unless the person keeps the choices.
#[test]
fn the_download_sheets_choices_apply_to_that_download_only() {
    use jf_core::{
        DownloadChoices, DownloadQuality, DownloadState, DownloadTarget, DownloadsSnapshot, SourceTrack,
    };
    let folder = tempfile::tempdir().unwrap();
    let downloads = folder.path().join("Jellyfesh");
    let elsewhere = folder.path().join("Elsewhere");
    let env = Env::with(|c| c.downloads_dir = Some(downloads.clone()));
    let flac = sine_flac(440.0, 0.5);
    let cover = png([40, 120, 200], 8);
    let (served, art) = (flac.clone(), cover.clone());
    let server = TestServer::start(move |request| {
        let path = request.path().to_owned();
        if path.starts_with("/files/") && path.ends_with(".flac") {
            Response::ranged(request, &served, "audio/flac")
        } else if path.starts_with("/files/") && path.ends_with(".opus") {
            // The server's conversion (the test serves the same bytes).
            Response::ranged(request, &served, "audio/ogg")
        } else if path == "/art/al-1.png" {
            Response::new(200, art.clone()).header("content-type", "image/png")
        } else {
            Response::new(404, "no such file")
        }
    });
    env.plugin("library", &library_manifest(), LIBRARY, &server.url());
    let before = env.core.snapshot().settings.downloads.clone();
    assert!(before.ask_each_time, "asks by default");
    assert!(!before.save_cover_image && before.quality == DownloadQuality::Original);
    let art_url = format!("{}/art/al-1.png", server.url());
    let song = |n: usize| {
        TrackRef::Source(SourceTrack {
            plugin: LIBRARY.into(),
            id: format!("tr:{n}"),
            title: format!("Invented Song {n}"),
            artist: Some("Invented Artist".into()),
            album: Some("Invented Album".into()),
            duration_ms: Some(1_500),
            artwork_url: Some(art_url.clone()),
            isrc: None,
            artist_id: None,
            album_id: None,
        })
    };
    let done = |s: &DownloadsSnapshot, n: usize| {
        s.items
            .iter()
            .any(|i| i.track.id == format!("tr:{n}") && i.state == DownloadState::Done)
    };
    let download = |n: usize, choices: Option<DownloadChoices>| {
        env.run(
            Command::Download {
                target: DownloadTarget::Track { track: song(n) },
                choices: choices.map(Box::new),
            },
            |e| matches!(e, Event::Downloads(s) if done(s, n)),
        );
        env.core
            .snapshot()
            .downloads
            .items
            .iter()
            .find(|i| i.track.id == format!("tr:{n}"))
            .cloned()
            .unwrap()
    };

    // Another folder, High quality and a cover file, for this download only.
    let chosen = DownloadChoices {
        folder: Some(elsewhere.clone()),
        quality: DownloadQuality::High,
        save_cover_image: true,
        ..DownloadChoices::from_settings(&before)
    };
    let first = download(1, Some(chosen.clone()));
    let album = elsewhere.join("Invented Artist").join("Invented Album");
    assert_eq!(
        first.path.as_deref(),
        Some(album.join("Invented Song 1.opus").as_path())
    );
    assert!(!first.original, "the server's conversion");
    assert_eq!(server.count("/files/tr-1.opus"), 1);
    assert_eq!(std::fs::read(album.join("cover.png")).unwrap(), cover);
    assert_eq!(
        env.core.snapshot().settings.downloads,
        before,
        "the settings stay as they were"
    );
    assert_eq!(
        env.core.snapshot().downloads.folder,
        downloads,
        "the downloads folder is the same"
    );
    // The chosen folder joins the library as the downloads folder does.
    wait_for(&env.events, Duration::from_secs(30), |e| {
        matches!(e, Event::Downloads(s)
            if s.items.iter().any(|i| i.track.id == "tr:1" && i.library_id.is_some()))
    });
    assert!(env.core.roots().unwrap().contains(&elsewhere));

    // Without choices (Ask Each Time off): the settings, as before.
    let second = download(2, None);
    let path = second.path.expect("the file");
    assert_eq!(
        path,
        downloads.join("Invented Artist/Invented Album/Invented Song 2.flac")
    );
    assert_eq!(std::fs::read(&path).unwrap(), flac, "the original, byte for byte");
    assert!(!path.with_file_name("cover.png").exists(), "no cover file");

    // Use These Settings Next Time: the choices become the settings; it still asks.
    download(
        3,
        Some(DownloadChoices {
            use_next_time: true,
            ..chosen.clone()
        }),
    );
    let after = env.core.snapshot().settings.downloads.clone();
    assert_eq!(after.folder.as_deref(), Some(elsewhere.as_path()));
    assert_eq!(after.quality, DownloadQuality::High);
    assert!(after.save_cover_image && after.ask_each_time);
    assert_eq!(
        after.name_template, before.name_template,
        "what the sheet does not show stays"
    );
    assert_eq!(env.core.snapshot().downloads.folder, elsewhere);

    // Don't Ask Again: Ask Each Time goes off, and the choices are kept too.
    let fourth = download(
        4,
        Some(DownloadChoices {
            quality: DownloadQuality::Original,
            dont_ask_again: true,
            ..DownloadChoices::from_settings(&after)
        }),
    );
    let last = env.core.snapshot().settings.downloads.clone();
    assert!(!last.ask_each_time);
    assert_eq!(last.quality, DownloadQuality::Original);
    assert_eq!(
        fourth.path.as_deref(),
        Some(album.join("Invented Song 4.flac").as_path())
    );
}

/// A library plugin with sign-in: each account's liked songs carry its name.
const ACCOUNTS: &str = "org.jellyfesh.test.library-accounts";

fn accounts_manifest() -> String {
    library_manifest()
        .replace(LIBRARY, ACCOUNTS)
        .replace("[\"browse\", ", "[\"auth\", \"browse\", ")
        .replace(
            "playback_mode = \"stream\"\n",
            "playback_mode = \"stream\"\nauth = [\"api-key\"]\n",
        )
}

/// Signs in to `ACCOUNTS` as `name`, adding an account when `adding`.
fn sign_in_as(env: &Env, name: &str, adding: bool) {
    let method = AuthMethod::ApiKey;
    let started = env.core.send(if adding {
        Command::AddAccount {
            plugin: ACCOUNTS.into(),
            method,
        }
    } else {
        Command::BeginLogin {
            plugin: ACCOUNTS.into(),
            method,
        }
    });
    let steps = auth_steps(env, ACCOUNTS, |s| matches!(s, AuthStep::AskFields { .. }));
    // Numbered by the command that started it, AddAccount's too.
    assert_eq!(steps.last().unwrap().0, started.0, "{steps:?}");
    env.core.send(Command::SubmitLogin {
        plugin: ACCOUNTS.into(),
        flow: started.0,
        fields: vec![("api-key".into(), name.into())],
    });
    wait_for(&env.events, Duration::from_secs(10), |e| {
        plugin_in(e, ACCOUNTS).is_some_and(|p| p.account.as_deref() == Some(name))
    });
}

/// The first liked song's title in the slice, once it has loaded.
fn first_liked(snapshot: &jf_core::SourceLibrarySnapshot) -> Option<String> {
    let source = snapshot.sources.iter().find(|s| s.plugin == ACCOUNTS)?;
    let songs = source.lists.first()?;
    (!songs.loading).then(|| songs.entries.first().map(|e| e.item.title.clone()))?
}

#[test]
fn each_account_has_its_own_likes_and_switching_refreshes_them() {
    let env = Env::new();
    let server = TestServer::start(|_| Response::new(404, "nothing here"));
    env.plugin("library", &accounts_manifest(), ACCOUNTS, &server.url());
    sign_in_as(&env, "ann", false);
    env.run(
        Command::RefreshSourceLibrary { plugin: None },
        |e| matches!(e, Event::SourceLibrary(s) if first_liked(s).as_deref() == Some("ann Song 1")),
    );

    // A second account becomes active; its lists load by themselves.
    sign_in_as(&env, "bob", true);
    wait_for(
        &env.events,
        Duration::from_secs(10),
        |e| matches!(e, Event::SourceLibrary(s) if first_liked(s).as_deref() == Some("bob Song 1")),
    );
    let summary = env.summary(ACCOUNTS);
    let accounts: Vec<(&str, &str, bool)> = summary
        .accounts
        .iter()
        .map(|a| (a.id.as_str(), a.name.as_str(), a.active))
        .collect();
    assert_eq!(accounts, [("a1", "ann", false), ("a2", "bob", true)]);
    assert_eq!(summary.account.as_deref(), Some("bob"));

    // Switching back shows Ann's kept lists at once, and refreshes them.
    let events = env.run(
        Command::SwitchAccount {
            plugin: ACCOUNTS.into(),
            account: "a1".into(),
        },
        |e| matches!(e, Event::SourceLibrary(s) if first_liked(s).as_deref() == Some("ann Song 1")),
    );
    assert!(
        events.iter().any(|e| matches!(e, Event::SourceLibrary(s)
            if s.sources.iter().any(|x| x.plugin == ACCOUNTS && x.lists[0].loading
                && x.lists[0].entries.first().is_some_and(|e| e.item.title == "ann Song 1")))),
        "Ann's kept lists, loading"
    );
    assert!(
        !env.fails(Command::SwitchAccount {
            plugin: ACCOUNTS.into(),
            account: "a7".into(),
        })
        .is_empty()
    );

    // Signing out of Bob deletes his kept lists, not Ann's.
    let kept = env.dir.path().join("data/source-library").join(ACCOUNTS);
    assert!(kept.join("a2.json").is_file() && kept.join("a1.json").is_file());
    env.run(
        Command::SignOutAccount {
            plugin: ACCOUNTS.into(),
            account: "a2".into(),
        },
        |e| plugin_in(e, ACCOUNTS).is_some_and(|p| p.accounts.len() == 1),
    );
    // The slice goes out just before the lists are tidied.
    let until = std::time::Instant::now() + Duration::from_secs(5);
    while kept.join("a2.json").exists() && std::time::Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!kept.join("a2.json").exists() && kept.join("a1.json").is_file());
}

#[test]
fn community_downloads_need_only_the_switch_and_keep_only_whole_plain_songs() {
    use jf_core::{
        DownloadError, DownloadState, DownloadTarget, DownloadsSnapshot, SourceOffer, SourceTrack,
    };
    let folder = tempfile::tempdir().unwrap();
    let downloads = folder.path().to_path_buf();
    let env = Env::with(|c| c.downloads_dir = Some(downloads.clone()));
    let flac = sine_flac(440.0, 0.5);
    let server = TestServer::start(move |request| match request.path() {
        "/files/tr-1.flac" => Response::ranged(request, &flac, "audio/flac"),
        // NetEase's encrypted files start like this: never kept.
        "/files/tr-2.flac" => {
            Response::new(200, &b"CTENFDAM\x01\x70 locked"[..]).header("content-type", "audio/flac")
        }
        _ => Response::new(404, "no such file"),
    });
    // Allow Unofficial Plugins, its one warning accepted (ADR-0033).
    env.run(
        Command::AllowCommunityPlugins,
        |e| matches!(e, Event::Sources(s) if s.allow_community),
    );
    // The library test plugin, unsigned: a community plugin with downloads,
    // on as it installs, with no question of its own.
    let summary = env.install("library", &library_manifest(), LIBRARY, false, None);
    assert_eq!(summary.badge, PluginBadge::Community);
    assert!(summary.enabled);
    env.set_server(LIBRARY, &server.url());
    let summary = env.summary(LIBRARY);
    // What it gives Jellyfesh, from its manifest (no update: not a shipped plugin).
    assert_eq!(
        summary.offers,
        [
            SourceOffer::LikedSongs,
            SourceOffer::LikedAlbums,
            SourceOffer::LikedArtists,
            SourceOffer::Playlists,
            SourceOffer::Downloads
        ]
    );
    assert_eq!(summary.update, None);

    let song = |n: usize| {
        TrackRef::Source(SourceTrack {
            plugin: LIBRARY.into(),
            id: format!("tr:{n}"),
            title: format!("Invented Song {n}"),
            artist: Some("Invented Artist".into()),
            album: Some("Invented Album".into()),
            duration_ms: Some(1_500),
            artwork_url: None,
            isrc: None,
            artist_id: None,
            album_id: None,
        })
    };
    let download = |n| Command::Download {
        target: DownloadTarget::Track { track: song(n) },
        choices: None,
    };
    // No warning of its own before the first download: the switch's covered it.
    let state =
        |s: &DownloadsSnapshot, id: &str| s.items.iter().find(|i| i.track.id == id).map(|i| i.state.clone());
    env.run(
        download(1),
        |e| matches!(e, Event::Downloads(s) if state(s, "tr:1") == Some(DownloadState::Done)),
    );
    let items = env.core.snapshot().downloads.items.clone();
    assert_eq!(items[0].source, "Test Library", "the slice names the source");

    // A protected file is deleted, with its error.
    env.run(download(2), |e| {
        matches!(e, Event::Downloads(s) if matches!(state(s, "tr:2"), Some(DownloadState::Failed { .. })))
    });
    assert_eq!(
        state(&env.core.snapshot().downloads, "tr:2"),
        Some(DownloadState::Failed {
            error: DownloadError::Protected {
                service: "Test Library".into()
            }
        })
    );
    let kept: Vec<_> = walk(&downloads);
    assert_eq!(kept.len(), 1, "only the plain song: {kept:?}");

    // The likes the source does not keep leave its offers once it says so.
    env.run(Command::RefreshSourceLibrary { plugin: None }, |e| {
        matches!(e, Event::SourceLibrary(s) if s.sources.iter().any(|x| x.lists.iter().all(|l| !l.loading)))
    });
    env.run(
        Command::SetPluginEnabled {
            id: LIBRARY.into(),
            enabled: true,
        },
        |e| plugin_in(e, LIBRARY).is_some_and(|p| !p.offers.contains(&SourceOffer::LikedArtists)),
    );

    // With the switch off, the source stops: no more downloads from it.
    let mut settings = (*env.core.snapshot().settings).clone();
    settings.allow_community_plugins = false;
    env.run(
        Command::SetSettings { settings },
        |e| matches!(e, Event::Sources(s) if !s.allow_community),
    );
    let error = env.fails(download(3));
    assert!(error.contains("unofficial plugins are turned off"), "{error}");
}

/// Every file under `dir`.
fn walk(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(path) = stack.pop() {
        if path.is_dir() {
            stack.extend(std::fs::read_dir(&path).unwrap().map(|e| e.unwrap().path()));
        } else {
            found.push(path);
        }
    }
    found
}

fn echo_server() -> TestServer {
    TestServer::start(|request| match request.path() {
        "/login"
            if request.form("username").as_deref() == Some("alice")
                && request.form("password").as_deref() == Some(PASSWORD) =>
        {
            Response::json(json!({ "token": "tok-alice" }))
        }
        "/login" => Response::new(401, "no"),
        "/logout" => Response::new(200, "bye"),
        "/search" => Response::json(json!([{ "id": "e1", "title": "Echo hit" }])),
        _ => Response::new(404, "not found"),
    })
}

/// Signs `plugin` in with the test plugin's QR flow, which confirms by itself.
fn qr_sign_in(env: &Env, plugin: &str) {
    env.core.send(Command::BeginLogin {
        plugin: plugin.into(),
        method: AuthMethod::Qr,
    });
    let steps = auth_steps(env, plugin, |s| {
        matches!(s, AuthStep::Done { .. } | AuthStep::Failed { .. })
    });
    assert!(
        matches!(steps.last(), Some((_, AuthStep::Done { .. }))),
        "{steps:?}"
    );
    wait_for(&env.events, Duration::from_secs(10), |e| {
        plugin_in(e, plugin).is_some_and(|p| p.account.is_some())
    });
}

fn auth_steps(env: &Env, plugin: &str, until: impl Fn(&AuthStep) -> bool) -> Vec<(u64, AuthStep)> {
    let events = wait_for(
        &env.events,
        Duration::from_secs(30),
        |e| matches!(e, Event::Auth(a) if a.plugin == plugin && until(&a.step)),
    );
    events
        .into_iter()
        .filter_map(|e| match e {
            Event::Auth(a) if a.plugin == plugin => Some((a.flow, a.step)),
            _ => None,
        })
        .collect()
}

#[test]
fn signs_in_and_out_with_auth_events_and_never_keeps_a_password() {
    let env = Env::new();
    let server = echo_server();
    env.plugin("echo", &echo_manifest(), ECHO, &server.url());

    // A QR login: show the code, wait for the phone, done.
    env.core.send(Command::BeginLogin {
        plugin: ECHO.into(),
        method: AuthMethod::Qr,
    });
    let steps = auth_steps(&env, ECHO, |s| {
        matches!(s, AuthStep::Done { .. } | AuthStep::Failed { .. })
    });
    let flow = steps[0].0;
    assert!(steps.iter().all(|(f, _)| *f == flow));
    match &steps[0].1 {
        AuthStep::ShowQr {
            data,
            hint,
            expires_at_ms,
        } => {
            assert!(data.starts_with("jf-test://login/"), "{data}");
            assert_eq!(hint.as_deref(), Some("Scan with the test app"));
            assert!(expires_at_ms.is_some());
        }
        other => panic!("{other:?}"),
    }
    assert!(
        steps
            .iter()
            .any(|(_, s)| matches!(s, AuthStep::Waiting { message } if message == "Confirm on your phone"))
    );
    assert_eq!(
        steps.last().unwrap().1,
        AuthStep::Done {
            account: "QR User".into()
        }
    );
    wait_for(&env.events, Duration::from_secs(10), |e| {
        plugin_in(e, ECHO).is_some_and(|p| p.account.as_deref() == Some("QR User"))
    });
    // The login made the source's first account (ADR-0029 §1).
    let token_key = format!("jellyfesh/{ECHO}/a1/token");
    assert!(
        env.secrets.keys().contains(&token_key),
        "{:?}",
        env.secrets.keys()
    );

    // Logout deletes the secrets and the account; the plugin may revoke.
    env.run(Command::Logout { plugin: ECHO.into() }, |e| {
        plugin_in(e, ECHO).is_some_and(|p| p.account.is_none())
    });
    assert!(
        !env.secrets
            .keys()
            .iter()
            .any(|k| k.starts_with(&format!("jellyfesh/{ECHO}/"))),
        "{:?}",
        env.secrets.keys()
    );
    assert_eq!(server.count("/logout"), 1);

    // A password login: the form, the answer, a token, never the password.
    env.core.send(Command::BeginLogin {
        plugin: ECHO.into(),
        method: AuthMethod::PasswordExchange,
    });
    let steps = auth_steps(&env, ECHO, |s| matches!(s, AuthStep::AskFields { .. }));
    let (flow, AuthStep::AskFields { fields }) = steps.last().unwrap().clone() else {
        unreachable!()
    };
    assert_eq!(fields.len(), 2);
    assert_eq!(
        (fields[0].name.as_str(), fields[0].kind, fields[0].secret),
        ("username", AuthFieldKind::Text, false)
    );
    assert_eq!((fields[1].name.as_str(), fields[1].secret), ("password", true));
    assert!(fields.iter().all(|f| f.required));
    env.core.send(Command::SubmitLogin {
        plugin: ECHO.into(),
        flow,
        fields: vec![
            ("username".into(), "alice".into()),
            ("password".into(), PASSWORD.into()),
        ],
    });
    let steps = auth_steps(&env, ECHO, |s| {
        matches!(s, AuthStep::Done { .. } | AuthStep::Failed { .. })
    });
    assert_eq!(
        steps.last().unwrap().1,
        AuthStep::Done {
            account: "alice".into()
        }
    );
    assert!(
        !env.secrets.any_value_contains(PASSWORD),
        "the password is never stored"
    );
    assert!(
        !files_contain(env.dir.path(), PASSWORD),
        "nor written anywhere in the app's folders"
    );

    // A login can be cancelled; unknown flows are refused.
    env.core.send(Command::BeginLogin {
        plugin: ECHO.into(),
        method: AuthMethod::ApiKey,
    });
    let steps = auth_steps(&env, ECHO, |s| matches!(s, AuthStep::AskFields { .. }));
    let flow = steps.last().unwrap().0;
    env.core.send(Command::CancelLogin {
        plugin: ECHO.into(),
        flow,
    });
    let steps = auth_steps(&env, ECHO, |s| matches!(s, AuthStep::Failed { .. }));
    assert_eq!(
        steps.last().unwrap().1,
        AuthStep::Failed {
            message: "cancelled".into()
        }
    );
    let error = env.fails(Command::SubmitLogin {
        plugin: ECHO.into(),
        flow: 999,
        fields: Vec::new(),
    });
    assert!(error.contains("no login 999"), "{error}");
    let error = env.fails(Command::BeginLogin {
        plugin: ECHO.into(),
        method: AuthMethod::CookieImport,
    });
    assert!(error.contains("cookie-import"), "{error}");
}

/// A sign-in is numbered by the command that started it, so a sign-in sheet knows its flow as
/// soon as it sends the command. Before, the number was the core's own and came with the first
/// step, and the apps took the first step they saw for the source as their own: a sheet closed
/// before its first step could not cancel its flow, which went on unseen, and the next sheet for
/// the source took that flow's last step, the `cancelled` that ends a login a newer one replaces,
/// and showed it ("cancelled", Done) while its own QR code never came.
#[test]
fn a_sign_in_is_numbered_by_the_command_that_started_it() {
    let env = Env::new();
    let server = echo_server();
    env.plugin("echo", &echo_manifest(), ECHO, &server.url());

    // Cancelled at once, before any step came: the command's id is enough.
    let closed = env.core.send(Command::BeginLogin {
        plugin: ECHO.into(),
        method: AuthMethod::ApiKey,
    });
    env.core.send(Command::CancelLogin {
        plugin: ECHO.into(),
        flow: closed.0,
    });
    let steps = auth_steps(&env, ECHO, |s| matches!(s, AuthStep::Failed { .. }));
    assert!(steps.iter().all(|(flow, _)| *flow == closed.0), "{steps:?}");
    assert_eq!(
        steps.last().unwrap().1,
        AuthStep::Failed {
            message: "cancelled".into()
        }
    );

    // A sign-in replaced by a newer one to the same source (a sheet opened again): the older one
    // ends with `cancelled` under its own number, and every step of the newer one carries the
    // newer command's id, its QR code first.
    let older = env.core.send(Command::BeginLogin {
        plugin: ECHO.into(),
        method: AuthMethod::ApiKey,
    });
    let steps = auth_steps(&env, ECHO, |s| matches!(s, AuthStep::AskFields { .. }));
    assert_eq!(steps.last().unwrap().0, older.0, "{steps:?}");
    let newer = env.core.send(Command::BeginLogin {
        plugin: ECHO.into(),
        method: AuthMethod::Qr,
    });
    // Both flows' last steps, in whichever order they come.
    let mut ended = (false, false);
    let steps: Vec<(u64, AuthStep)> = wait_for(&env.events, Duration::from_secs(30), |e| {
        if let Event::Auth(a) = e
            && a.plugin == ECHO
            && matches!(a.step, AuthStep::Done { .. } | AuthStep::Failed { .. })
        {
            ended.0 |= a.flow == older.0;
            ended.1 |= a.flow == newer.0;
        }
        ended == (true, true)
    })
    .into_iter()
    .filter_map(|e| match e {
        Event::Auth(a) if a.plugin == ECHO => Some((a.flow, a.step)),
        _ => None,
    })
    .collect();
    let of = |flow: u64| -> Vec<AuthStep> {
        steps
            .iter()
            .filter(|(f, _)| *f == flow)
            .map(|(_, s)| s.clone())
            .collect()
    };
    assert_eq!(
        of(older.0),
        [AuthStep::Failed {
            message: "cancelled".into()
        }],
        "{steps:?}"
    );
    let mine = of(newer.0);
    assert!(matches!(mine.first(), Some(AuthStep::ShowQr { .. })), "{steps:?}");
    assert_eq!(
        mine.last(),
        Some(&AuthStep::Done {
            account: "QR User".into()
        })
    );
    assert_eq!(mine.len() + 1, steps.len(), "no step of a third flow: {steps:?}");
}

fn files_contain(dir: &Path, needle: &str) -> bool {
    let mut stack = vec![dir.to_path_buf()];
    while let Some(path) = stack.pop() {
        if path.is_dir() {
            for entry in std::fs::read_dir(&path).unwrap() {
                stack.push(entry.unwrap().path());
            }
        } else if let Ok(bytes) = std::fs::read(&path)
            && bytes.windows(needle.len()).any(|w| w == needle.as_bytes())
        {
            return true;
        }
    }
    false
}

#[test]
fn presets_offer_ready_services_and_connecting_signs_in() {
    const SUBSONIC: &str = "org.jellyfesh.subsonic";
    let env = Env::new();
    assert!(env.sources().presets.is_empty(), "no plugins, no services");

    // Unsigned, our Subsonic plugin is not offered: only plugins Jellyfesh signed are.
    env.run(
        Command::AllowCommunityPlugins,
        |e| matches!(e, Event::Sources(s) if s.allow_community),
    );
    // The test plugin, under our Subsonic plugin's id.
    let subsonic = echo_manifest().replace(ECHO, SUBSONIC);
    env.install("echo", &subsonic, SUBSONIC, false, None);
    assert!(env.sources().presets.is_empty());
    env.run(
        Command::UninstallPlugin { id: SUBSONIC.into() },
        |e| matches!(e, Event::Sources(s) if s.plugins.is_empty()),
    );

    // Signed: Navidrome and Subsonic appear, Jellyfin (not installed) does not.
    env.install("echo", &subsonic, SUBSONIC, true, None);
    let presets = env.sources().presets.clone();
    let ids: Vec<&str> = presets.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["navidrome", "subsonic"]);
    let navidrome = &presets[0];
    assert_eq!(
        (navidrome.name.as_str(), navidrome.plugin.as_str()),
        ("Navidrome", SUBSONIC)
    );
    assert_eq!(
        navidrome.auth_methods,
        [
            AuthMethod::Qr,
            AuthMethod::Oauth,
            AuthMethod::PasswordExchange,
            AuthMethod::ApiKey
        ]
    );
    assert!(navidrome.needs_address && navidrome.address.is_none() && navidrome.account.is_none());
    assert_eq!(
        navidrome.address_example.as_deref(),
        Some("http://192.168.1.20:4533")
    );

    let connect = |preset: &str, address: Option<&str>| Command::ConnectSource {
        preset: preset.into(),
        address: address.map(Into::into),
        method: AuthMethod::PasswordExchange,
    };
    let error = env.fails(connect("navidrome", Some("  ")));
    assert!(
        error.contains("Enter the address of your Navidrome server"),
        "{error}"
    );
    let error = env.fails(connect("nothing", None));
    assert!(error.contains("no service \"nothing\""), "{error}");
    let error = env.fails(connect("jellyfin", Some("http://127.0.0.1:9")));
    assert!(error.contains("Jellyfin needs its plugin"), "{error}");

    // Connecting sets the address, turns the plugin on and starts the sign-in.
    env.run(
        Command::SetPluginEnabled {
            id: SUBSONIC.into(),
            enabled: false,
        },
        |e| plugin_in(e, SUBSONIC).is_some_and(|p| !p.enabled),
    );
    let server = echo_server();
    let connecting = env.core.send(connect("navidrome", Some(&server.url())));
    let steps = auth_steps(&env, SUBSONIC, |s| matches!(s, AuthStep::AskFields { .. }));
    assert!(matches!(steps.last().unwrap().1, AuthStep::AskFields { .. }));
    // The flow is numbered by ConnectSource, which started it.
    assert!(steps.iter().all(|(flow, _)| *flow == connecting.0), "{steps:?}");
    // The sign-in runs on its own thread, so its first step can come before the Sources slice
    // that has the plugin on and the address set.
    assert!(until(Duration::from_secs(10), || env.summary(SUBSONIC).enabled));
    let summary = env.summary(SUBSONIC);
    assert!(
        summary.settings_json.contains(&server.url()),
        "{}",
        summary.settings_json
    );
    let presets = env.sources().presets.clone();
    assert!(
        presets
            .iter()
            .all(|p| p.address.as_deref() == Some(server.url().as_str()))
    );
}

/// Keeps the session (settings, uninstalled bundled plugins) across restarts, as the apps do.
fn kept(c: &mut jf_core::Config) {
    c.persist_session = true;
    c.restore_session = true;
}

#[test]
fn allow_unofficial_plugins_turns_every_community_plugin_on_after_one_warning() {
    let env = Env::with(kept);
    let server = echo_server();
    let path = package(&env.incoming(), "echo", &echo_manifest(), false, None);

    // Off by default, with its one warning to show first (ADR-0033).
    let sources = env.sources();
    assert!(!sources.allow_community && sources.community_warning);
    assert!(!env.core.snapshot().settings.allow_community_plugins);
    // A community package from a file is refused while it is off, naming it.
    let error = env.fails(Command::InstallPlugin { path: path.clone() });
    assert!(error.contains("unofficial plugins are turned off"), "{error}");
    assert!(error.contains(ECHO), "{error}");
    assert!(error.contains("Allow Unofficial Plugins"), "{error}");

    // Settings cannot turn it on before the warning: it stays off.
    let settings = Settings {
        allow_community_plugins: true,
        ..(*env.core.snapshot().settings).clone()
    };
    env.run(Command::SetSettings { settings }, |e| {
        matches!(e, Event::Settings(_))
    });
    assert!(!env.core.snapshot().settings.allow_community_plugins);
    assert!(!env.sources().allow_community && env.sources().community_warning);

    // The warning accepted: the switch is on, and the warning is not due again.
    env.run(
        Command::AllowCommunityPlugins,
        |e| matches!(e, Event::Sources(s) if s.allow_community && !s.community_warning),
    );
    assert!(env.core.snapshot().settings.allow_community_plugins);

    // A community plugin installed from a file now is on at once, with no
    // question of its own.
    let echo = {
        let events = env.run(Command::InstallPlugin { path: path.clone() }, |e| {
            has_plugin(e, ECHO)
        });
        plugin_in(events.last().unwrap(), ECHO).unwrap()
    };
    assert_eq!(echo.badge, PluginBadge::Community);
    assert!(echo.enabled && echo.disabled_reason.is_none());
    // It needs a sign-in, so a search of everything leaves it out until it
    // has one (ADR-0027 §3), instead of showing its error.
    env.set_server(ECHO, &server.url());
    assert!(!env.summary(ECHO).searchable, "not signed in");
    let asked = server.count("/search");
    assert_eq!(
        searched(&env, "x", SearchScope::All).len(),
        1,
        "a source that needs a sign-in and has none is not searched"
    );
    assert_eq!(server.count("/search"), asked, "nor asked");
    qr_sign_in(&env, ECHO);
    assert!(env.summary(ECHO).searchable, "signed in");
    let updates = searched(&env, "x", SearchScope::All);
    assert_eq!(updates.last().unwrap().source, ECHO);
    let account = env.summary(ECHO).account.expect("signed in");

    // Off and on again by hand, without a question.
    env.run(
        Command::SetPluginEnabled {
            id: ECHO.into(),
            enabled: false,
        },
        |e| plugin_in(e, ECHO).is_some_and(|p| !p.enabled),
    );
    env.run(
        Command::SetPluginEnabled {
            id: ECHO.into(),
            enabled: true,
        },
        |e| plugin_in(e, ECHO).is_some_and(|p| p.enabled),
    );
    // Off by hand once more, before the switch goes off.
    env.run(
        Command::SetPluginEnabled {
            id: ECHO.into(),
            enabled: false,
        },
        |e| plugin_in(e, ECHO).is_some_and(|p| !p.enabled),
    );

    // The switch off: every community plugin stops, installed, with its
    // account and settings kept.
    let settings = Settings {
        allow_community_plugins: false,
        ..(*env.core.snapshot().settings).clone()
    };
    env.run(
        Command::SetSettings { settings },
        |e| matches!(e, Event::Sources(s) if !s.allow_community),
    );
    let echo = env.summary(ECHO);
    assert!(!echo.enabled && !echo.searchable);
    assert_eq!(
        echo.disabled_reason.as_deref(),
        Some("Unofficial plugins are turned off")
    );
    assert_eq!(
        echo.account.as_deref(),
        Some(account.as_str()),
        "the account stays"
    );
    assert!(echo.settings_json.contains(&server.url()), "the settings stay");
    assert_eq!(searched(&env, "x", SearchScope::All).len(), 1);
    let error = env.fails(Command::Search {
        query: "x".into(),
        scope: SearchScope::Plugin { id: ECHO.into() },
    });
    assert!(error.contains("unofficial plugins are turned off"), "{error}");
    let error = env.fails(Command::SetPluginEnabled {
        id: ECHO.into(),
        enabled: true,
    });
    assert!(error.contains("turn on Allow Unofficial Plugins"), "{error}");
    assert!(!env.sources().community_warning, "the warning was accepted once");

    // On again, with no second warning: settings may turn it on now, and
    // every community plugin is on with it, the one turned off by hand too.
    let settings = Settings {
        allow_community_plugins: true,
        ..(*env.core.snapshot().settings).clone()
    };
    env.run(Command::SetSettings { settings }, |e| {
        plugin_in(e, ECHO).is_some_and(|p| p.enabled)
    });
    assert_eq!(env.summary(ECHO).account.as_deref(), Some(account.as_str()));

    // All of it outlives a restart.
    let env = env.restart_with(kept);
    let sources = env.sources();
    assert!(sources.allow_community && !sources.community_warning);
    assert!(env.summary(ECHO).enabled);
}

#[test]
fn a_switch_left_on_by_an_earlier_version_waits_for_the_one_warning() {
    let env = Env::with(kept);
    env.run(
        Command::AllowCommunityPlugins,
        |e| matches!(e, Event::Sources(s) if s.allow_community),
    );
    // An earlier version's consent file holds per-plugin disclosures and
    // downloads warnings, not this one warning.
    let consent = env.dir.path().join("data/plugins/consent.json");
    std::fs::write(
        &consent,
        r#"{"acknowledged": ["community.unofficial.qqmusic"], "downloads": ["community.unofficial.qqmusic"]}"#,
    )
    .unwrap();
    // Its switch, saved on, comes back off, and is saved so.
    let env = env.restart_with(kept);
    assert!(!env.core.snapshot().settings.allow_community_plugins);
    let sources = env.sources();
    assert!(!sources.allow_community && sources.community_warning);
    let env = env.restart_with(kept);
    assert!(!env.core.snapshot().settings.allow_community_plugins);
    // The one warning accepted: on again.
    env.run(
        Command::AllowCommunityPlugins,
        |e| matches!(e, Event::Sources(s) if s.allow_community && !s.community_warning),
    );
}

#[test]
fn store_builds_run_only_official_plugins() {
    // The packages a store build would carry if they were not left out.
    let bundle = tempfile::tempdir().unwrap();
    let spin = package_as(bundle.path(), "spin.jfpkg", "spin", &spin_manifest(), false);
    let catalog = package_as(
        bundle.path(),
        "catalog.jfpkg",
        "catalog",
        &catalog_manifest(),
        true,
    );
    let env = Env::with(|c| {
        c.distribution = Distribution::AppStore;
        // The community one first: once the official one is there, both were seen to.
        c.bundled_plugins = vec![spin, catalog];
    });
    if !env.sources().plugins.iter().any(|p| p.id == CATALOG) {
        wait_for(&env.events, Duration::from_secs(60), |e| has_plugin(e, CATALOG));
    }
    let sources = env.sources();
    assert!(
        !sources.plugins.iter().any(|p| p.id == SPIN),
        "a bundled community plugin is not even installed"
    );
    assert!(!sources.can_install_plugins && !sources.allow_community);
    assert!(!sources.community_warning, "there is no switch to warn about");

    // The switch cannot turn on, with the warning or through settings.
    let error = env.fails(Command::AllowCommunityPlugins);
    assert!(error.contains("not available in this edition"), "{error}");
    let settings = Settings {
        allow_community_plugins: true,
        ..(*env.core.snapshot().settings).clone()
    };
    env.run(Command::SetSettings { settings }, |e| {
        matches!(e, Event::Settings(_))
    });
    assert!(!env.core.snapshot().settings.allow_community_plugins);
    let path = package(&env.incoming(), "echo", &echo_manifest(), false, None);
    let error = env.fails(Command::InstallPlugin { path });
    assert!(error.contains("cannot be installed from files"), "{error}");
}

#[test]
fn a_plugin_that_hangs_never_blocks_the_actor() {
    // The spinning plugin may burn 5 s of CPU per call; searches wait 600 ms
    // for each source.
    let env = Env::with(|c| {
        c.sources.host.limits.cpu = Duration::from_secs(5);
        c.sources.host.limits.wall = Duration::from_secs(6);
        c.sources.search_timeout = Duration::from_millis(600);
    });
    let server = catalog_server(Service {
        hits: vec![hit("c1", "Quick", "A", 1_000)],
        ..Service::default()
    });
    env.plugin("catalog", &catalog_manifest(), CATALOG, &server.url());
    env.plugin("spin", &spin_manifest(), SPIN, &server.url());

    let started = Instant::now();
    let search = env.core.send(Command::Search {
        query: "q".into(),
        scope: SearchScope::All,
    });
    // While the spinning plugin hogs a worker, the actor answers at once.
    std::thread::sleep(Duration::from_millis(150));
    let asked = Instant::now();
    let mut events = env.run(
        Command::SetVolume { volume: 0.5 },
        |e| matches!(e, Event::Playback(p) if (p.volume - 0.5).abs() < 1e-6),
    );
    assert!(
        asked.elapsed() < Duration::from_millis(500),
        "{:?}",
        asked.elapsed()
    );
    let snapshot_at = Instant::now();
    let _ = env.core.snapshot();
    assert!(snapshot_at.elapsed() < Duration::from_millis(100));

    if !events
        .iter()
        .any(|e| matches!(e, Event::SearchResults(u) if u.request == search && u.done))
    {
        events.extend(wait_for(
            &env.events,
            Duration::from_secs(30),
            |e| matches!(e, Event::SearchResults(u) if u.request == search && u.done),
        ));
    }
    let updates: Vec<_> = events
        .iter()
        .filter_map(|e| match e {
            Event::SearchResults(u) if u.request == search => Some(u.clone()),
            _ => None,
        })
        .collect();
    let sources: Vec<_> = updates.iter().map(|u| u.source.as_str()).collect();
    assert_eq!(sources, vec!["library", CATALOG, SPIN], "the quick source first");
    assert!(updates[1].items.iter().any(|i| i.title == "Quick"));
    let late = updates.last().unwrap();
    assert!(
        late.error
            .as_deref()
            .is_some_and(|e| e.contains("did not answer in time")),
        "{late:?}"
    );
    assert!(late.items.is_empty() && late.done);
    assert!(
        started.elapsed() < Duration::from_secs(4),
        "the search ended at its deadline, not the plugin's: {:?}",
        started.elapsed()
    );
}

#[test]
fn a_plugin_the_host_turns_off_shows_in_the_sources_slice() {
    let env = Env::new();
    let server = catalog_server(Service::default());
    env.plugin("spin", &spin_manifest(), SPIN, &server.url());
    // Every call breaks the CPU limit, and a search asks for each kind on its
    // own: the third call in a row, in the first search, turns it off.
    let updates = searched(&env, "q", SearchScope::Plugin { id: SPIN.into() });
    let error = updates.last().unwrap().error.clone().unwrap_or_default();
    assert!(error.contains("CPU"), "{error}");
    // The slice may have gone out while the search was waited for: the
    // snapshot has it then, an event otherwise.
    if env.summary(SPIN).enabled {
        wait_for(&env.events, Duration::from_secs(10), |e| {
            plugin_in(e, SPIN).is_some_and(|p| !p.enabled)
        });
    }
    let spin = env.summary(SPIN);
    assert!(!spin.enabled);
    let reason = spin.disabled_reason.expect("a reason");
    assert!(reason.contains("3 times"), "{reason}");
    let error = env.fails(Command::Search {
        query: "q".into(),
        scope: SearchScope::Plugin { id: SPIN.into() },
    });
    assert!(error.contains("turned off"), "{error}");
}

#[test]
fn bundled_plugins_are_installed_updated_and_stay_uninstalled() {
    // The packages an app ships in its bundle. The session is kept, as in
    // the apps, so the settings store remembers what the person uninstalled.
    let bundle = tempfile::tempdir().unwrap();
    let dir = bundle.path();
    let catalog_v1 = package_as(dir, "catalog-1.0.0.jfpkg", "catalog", &catalog_manifest(), true);
    let catalog_v2 = package_as(
        dir,
        "catalog-1.1.0.jfpkg",
        "catalog",
        &with_version(&catalog_manifest(), "1.1.0"),
        true,
    );
    let echo = package_as(dir, "echo-1.0.0.jfpkg", "echo", &echo_manifest(), true);
    let unsigned = package_as(dir, "spin-unsigned.jfpkg", "spin", &spin_manifest(), false);
    // A fresh plugin last in the list shows that the core has gone through
    // the ones before it.
    let marker = |n: u32| {
        let id = format!("org.jellyfesh.test.marker{n}");
        let manifest = manifest(
            &id,
            &["search", "browse", "resolve_stream", "lyrics", "artwork"],
            &[],
        );
        (
            id,
            package_as(dir, &format!("marker{n}.jfpkg"), "catalog", &manifest, true),
        )
    };
    let bundled = |paths: Vec<std::path::PathBuf>| {
        move |c: &mut jf_core::Config| {
            c.persist_session = true;
            c.restore_session = true;
            c.bundled_plugins = paths;
        }
    };
    let started = |env: &Env, id: &str| {
        // Subscribed before this check: an install after it is an event.
        if !env.sources().plugins.iter().any(|p| p.id == id) {
            wait_for(&env.events, Duration::from_secs(60), |e| has_plugin(e, id));
        }
    };
    let package_file = |env: &Env| {
        env.dir
            .path()
            .join("data/plugins/packages")
            .join(format!("{CATALOG}.jfpkg"))
    };
    let modified = |path: &Path| std::fs::metadata(path).unwrap().modified().unwrap();

    // First start: the missing packages are installed, checked like any
    // package. An unsigned one is a community plugin: it is installed too,
    // without an error, and stays off until the person allows unofficial
    // plugins (ADR-0033).
    let env = Env::with(bundled(vec![catalog_v1.clone(), unsigned, echo.clone()]));
    let events = wait_for(
        &env.events,
        Duration::from_secs(60),
        |e| matches!(e, Event::Sources(s) if s.plugins.len() == 3),
    );
    let errors: Vec<_> = events
        .iter()
        .filter_map(|e| match e {
            Event::Error { message } => Some(message.as_str()),
            _ => None,
        })
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    let spin = env.summary(SPIN);
    assert_eq!(spin.badge, PluginBadge::Community);
    assert!(!spin.enabled, "installed but off");
    assert_eq!(
        spin.disabled_reason.as_deref(),
        Some("Unofficial plugins are turned off")
    );
    let catalog = env.summary(CATALOG);
    assert_eq!(
        (catalog.version.as_str(), catalog.badge, catalog.enabled),
        ("1.0.0", PluginBadge::Official, true)
    );
    assert!(env.summary(ECHO).enabled);
    let installed_at = modified(&package_file(&env));

    // Allowing unofficial plugins turns it on, with no question of its own.
    env.run(Command::AllowCommunityPlugins, |e| {
        plugin_in(e, SPIN).is_some_and(|p| p.enabled)
    });
    let mut settings = (*env.core.snapshot().settings).clone();
    settings.allow_community_plugins = false;
    env.run(
        Command::SetSettings { settings },
        |e| matches!(e, Event::Sources(s) if !s.allow_community),
    );

    // The same packages again: nothing is reinstalled.
    let (first, path) = marker(1);
    let env = env.restart_with(bundled(vec![catalog_v1.clone(), echo.clone(), path]));
    started(&env, &first);
    assert_eq!(modified(&package_file(&env)), installed_at);

    // A newer bundled version updates the plugin; an older one does not.
    env.set_server(CATALOG, "http://127.0.0.1:9");
    let (second, path) = marker(2);
    let env = env.restart_with(bundled(vec![catalog_v2.clone(), path]));
    started(&env, &second);
    let catalog = env.summary(CATALOG);
    assert_eq!(catalog.version, "1.1.0");
    assert!(
        catalog.settings_json.contains("127.0.0.1:9"),
        "an update keeps the settings"
    );
    let (third, path) = marker(3);
    let env = env.restart_with(bundled(vec![catalog_v1.clone(), path]));
    started(&env, &third);
    assert_eq!(env.summary(CATALOG).version, "1.1.0");

    // A bundled plugin the person uninstalls stays uninstalled.
    env.run(
        Command::UninstallPlugin { id: CATALOG.into() },
        |e| matches!(e, Event::Sources(s) if !s.plugins.iter().any(|p| p.id == CATALOG)),
    );
    let (fourth, path) = marker(4);
    let env = env.restart_with(bundled(vec![catalog_v2.clone(), path]));
    started(&env, &fourth);
    assert!(!env.sources().plugins.iter().any(|p| p.id == CATALOG));

    // Until they install it themselves: then bundled updates apply again.
    env.run(Command::InstallPlugin { path: catalog_v1 }, |e| {
        has_plugin(e, CATALOG)
    });
    assert_eq!(env.summary(CATALOG).version, "1.0.0");
    let (fifth, path) = marker(5);
    let env = env.restart_with(bundled(vec![catalog_v2, path]));
    started(&env, &fifth);
    assert_eq!(env.summary(CATALOG).version, "1.1.0");
}

#[test]
fn a_logout_sent_just_before_quitting_still_deletes_the_secrets() {
    let env = Env::new();
    // The service takes its time to revoke the token.
    let server = TestServer::start(|request| match request.path() {
        "/logout" => Response {
            delay: Duration::from_millis(800),
            ..Response::new(200, "bye")
        },
        _ => Response::new(404, "not found"),
    });
    env.plugin("echo", &echo_manifest(), ECHO, &server.url());
    env.core.send(Command::BeginLogin {
        plugin: ECHO.into(),
        method: AuthMethod::Qr,
    });
    auth_steps(&env, ECHO, |s| matches!(s, AuthStep::Done { .. }));
    let ours = |keys: Vec<String>| {
        keys.into_iter()
            .filter(|k| k.starts_with(&format!("jellyfesh/{ECHO}/")))
            .count()
    };
    assert!(ours(env.secrets.keys()) > 0);

    let Env {
        core,
        events,
        secrets,
        ..
    } = env;
    let logout = core.send(Command::Logout { plugin: ECHO.into() });
    core.shutdown();
    assert_eq!(ours(secrets.keys()), 0, "{:?}", secrets.keys());
    assert_eq!(server.count("/logout"), 1);
    // Its result was still reported.
    let reported: Vec<Event> = events.try_iter().collect();
    assert!(
        !reported
            .iter()
            .any(|e| matches!(e, Event::CommandFailed { id, .. } if *id == logout))
    );
    assert!(
        reported
            .iter()
            .any(|e| plugin_in(e, ECHO).is_some_and(|p| p.account.is_none()))
    );
}

#[test]
fn pictures_of_items_listed_without_one_come_from_the_plugins_artwork() {
    // The catalog lists its songs without pictures and answers `artwork` with a URL that needs
    // a header, as Subsonic's covers do.
    let server = catalog_server(Service {
        hits: vec![hit("t1", "Tone", "A", 1_000)],
        ..Service::default()
    });
    let env = Env::new();
    env.plugin("catalog", &catalog_manifest(), CATALOG, &server.url());
    let results = searched(&env, "x", SearchScope::Plugin { id: CATALOG.into() });
    let row = find(&results[0].items, "Tone");
    let Some(ArtworkRef::Url(reference)) = row.artwork.clone() else {
        panic!("a picture reference: {row:?}");
    };
    assert!(reference.starts_with("jellyfesh-artwork://"), "{reference}");
    assert_eq!(env.core.source_artwork(&reference, 64), None);
    let events = wait_for(
        &env.events,
        Duration::from_secs(30),
        |e| matches!(e, Event::Artwork(a) if a.url == reference),
    );
    let path = events
        .iter()
        .find_map(|e| match e {
            Event::Artwork(a) if a.url == reference => a.path.clone(),
            _ => None,
        })
        .expect("the plugin's picture");
    assert!(path.is_file());
    let asked = server.with_path("/artwork");
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].query("id").as_deref(), Some("t1"));
    assert_eq!(server.with_path("/art/t1.png")[0].header("x-art"), Some("1"));
    // From the cache from now on.
    assert_eq!(
        env.core.source_artwork(&reference, 64).as_deref(),
        Some(path.as_path())
    );
    assert_eq!(server.count("/artwork"), 1);
}

// ---- CSV playlists and For You (ADR-0031) ---------------------------------------------------------

fn import_events(env: &Env, path: PathBuf) -> (jf_core::CommandId, Vec<Event>) {
    let request = env.core.send(Command::ImportPlaylist { path });
    let events = wait_for(&env.events, Duration::from_secs(60), |e| {
        if let Event::CommandFailed { id, error } = e
            && *id == request
        {
            panic!("the import failed: {error}");
        }
        matches!(e, Event::PlaylistImport(u) if u.request == request && u.finished)
    });
    (request, events)
}

fn imports(events: &[Event]) -> Vec<Arc<jf_core::PlaylistImportUpdate>> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::PlaylistImport(update) => Some(update.clone()),
            _ => None,
        })
        .collect()
}

/// CSV playlists (ADR-0031 §1): rows found by ISRC, by title and artist in
/// the library and by searching a source; the playlist of what was found,
/// in the file's order; the rows not found; and the playlist exported back.
#[test]
fn csv_playlists_find_their_songs_and_export_them_back() {
    let env = Env::new();
    let music = env.dir.path().join("music");
    std::fs::create_dir_all(&music).unwrap();
    sine_wav(&music.join("blue.wav"), 440.0, 1.0);
    tag_wav(&music.join("blue.wav"), "Blue Hour", "Test Artist", None);
    sine_wav(&music.join("isrc.wav"), 550.0, 1.0);
    tag_wav(
        &music.join("isrc.wav"),
        "Bluebird",
        "Test Artist",
        Some("USRC17607839"),
    );
    env.run(Command::AddRoot { path: music }, |e| {
        matches!(e, Event::Scan(jf_core::ScanStatus::Finished(_)))
    });
    let server = catalog_server(Service {
        hits: vec![
            hit("c1", "Harbor Lights", "Night Swim", 200_000),
            hit("c2", "Harbor Lights", "Someone Else", 200_000),
        ],
        ..Service::default()
    });
    env.plugin("catalog", &catalog_manifest(), CATALOG, &server.url());

    let csv = env.dir.path().join("Road Songs.csv");
    std::fs::write(
        &csv,
        "\u{FEFF}Title,Artist,Album,Duration,ISRC\r\n\
         blue hour,TEST ARTIST,,0:01,\r\n\
         Renamed,Nobody,,,US-RC1-76-07839\r\n\
         Harbor Lights (Live),Night Swim feat. Guest,,3:21,\r\n\
         Nowhere,Nobody,,,\r\n\
         Untitled,,,,\r\n",
    )
    .unwrap();
    let (request, events) = import_events(&env, csv);
    let updates = imports(&events);
    assert!(updates.iter().all(|u| u.name == "Road Songs" && u.total == 5));
    assert!(updates.iter().any(|u| u.searching), "the sources were searched");
    let last = updates.last().unwrap();
    assert_eq!((last.found, last.done), (3, 5));
    let missing: Vec<(&str, Option<&str>)> = last
        .missing
        .iter()
        .map(|m| (m.title.as_str(), m.artist.as_deref()))
        .collect();
    assert_eq!(missing, vec![("Nowhere", Some("Nobody")), ("Untitled", None)]);
    let playlist = last.playlist.expect("a playlist of the songs found");
    assert!(
        events.iter().any(
            |e| matches!(e, Event::PlaylistCreated { request: r, id } if *r == request && *id == playlist)
        )
    );
    let entries = env.core.playlist_entries(playlist, 0, 100).unwrap();
    let titles: Vec<&str> = entries.iter().map(|e| e.row.title.as_str()).collect();
    assert_eq!(titles, ["Blue Hour", "Bluebird", "Harbor Lights"]);
    assert!(matches!(&entries[2].row.track, TrackRef::Source(t) if t.plugin == CATALOG && t.id == "c1"));

    // Exported back: library songs without Source or Link, the source's song with its name.
    let out = env.dir.path().join("out.csv");
    env.core.export_playlist(playlist, &out).unwrap();
    let text = String::from_utf8(std::fs::read(&out).unwrap()).unwrap();
    let lines: Vec<&str> = text.trim_start_matches('\u{FEFF}').split("\r\n").collect();
    assert_eq!(lines[0], "Title,Artist,Album,Duration,ISRC,Source,Link");
    assert!(
        lines[1].starts_with("Blue Hour,Test Artist,") && lines[1].ends_with(",,"),
        "{}",
        lines[1]
    );
    assert!(lines[2].contains(",USRC17607839,,"), "{}", lines[2]);
    assert!(
        lines[3].starts_with("Harbor Lights,Night Swim,")
            && lines[3].ends_with(",Test org.jellyfesh.test.catalog,"),
        "{}",
        lines[3]
    );
    // And read in again: every song found, by title and artist or by searching.
    let (_, events) = import_events(&env, out);
    assert_eq!(imports(&events).last().unwrap().found, 3);

    // A file with no Title column fails at once.
    let bad = env.dir.path().join("bad.csv");
    std::fs::write(&bad, "Artist\nSomeone\n").unwrap();
    let error = env.fails(Command::ImportPlaylist { path: bad });
    assert!(error.contains("Title column"), "{error}");
}

/// Cancel stops the search and keeps what was found; nothing found, no playlist.
#[test]
fn a_csv_import_can_be_cancelled() {
    let env = Env::new();
    let slow = TestServer::start(|request| {
        if request.path() == "/search" {
            std::thread::sleep(Duration::from_millis(400));
        }
        Response::json(json!({ "items": [], "next": null }))
    });
    env.plugin("catalog", &catalog_manifest(), CATALOG, &slow.url());
    let csv = env.dir.path().join("Long.csv");
    let mut text = String::from("Title,Artist\n");
    for n in 0..40 {
        text += &format!("Song {n},Somebody\n");
    }
    std::fs::write(&csv, text).unwrap();
    let request = env.core.send(Command::ImportPlaylist { path: csv });
    wait_for(
        &env.events,
        Duration::from_secs(30),
        |e| matches!(e, Event::PlaylistImport(u) if u.request == request && u.searching),
    );
    let cancelled = std::time::Instant::now();
    env.core.send(Command::CancelPlaylistImport { request });
    let events = wait_for(
        &env.events,
        Duration::from_secs(30),
        |e| matches!(e, Event::PlaylistImport(u) if u.request == request && u.finished),
    );
    assert!(
        cancelled.elapsed() < Duration::from_secs(2),
        "the search of 40 rows would take 4 s: {:?}",
        cancelled.elapsed()
    );
    let last = imports(&events).pop().unwrap();
    assert_eq!((last.found, last.playlist), (0, None));
    assert_eq!(last.missing.len(), 40);
    assert!(!events.iter().any(|e| matches!(e, Event::PlaylistCreated { .. })));
    let error = env.fails(Command::CancelPlaylistImport { request });
    assert!(error.contains("not running"), "{error}");
}

/// For You (ADR-0031 §2): a shelf for each ready source that recommends,
/// titled with its name, kept on disk; Because You Played only from plays.
#[test]
fn for_you_shows_each_sources_recommendations_without_padding() {
    let env = Env::new();
    let server = echo_server();
    env.plugin("echo", &echo_manifest(), ECHO, &server.url());
    let page = |events: &[Event]| -> Arc<jf_core::ForYouSnapshot> {
        events
            .iter()
            .rev()
            .find_map(|e| match e {
                Event::ForYou(page) => Some(page.clone()),
                _ => None,
            })
            .unwrap()
    };
    // Signed out, the source is not ready: an empty page, and Try Again refused.
    let events = env.run(Command::RefreshForYou { plugin: None }, |e| {
        matches!(e, Event::ForYou(_))
    });
    assert!(page(&events).sources.is_empty());
    let error = env.fails(Command::RefreshForYou {
        plugin: Some(ECHO.into()),
    });
    assert!(error.contains("no recommendations"), "{error}");

    qr_sign_in(&env, ECHO);
    let events = env.run(Command::RefreshForYou { plugin: None }, |e| {
        matches!(e, Event::ForYou(p)
            if p.sources.first().is_some_and(|s| !s.loading && !s.items.is_empty()) && !p.because_loading)
    });
    let shown = page(&events);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::ForYou(p) if p.sources.first().is_some_and(|s| s.loading && s.items.is_empty()))),
        "loading first, with no items: the apps' placeholder shelf"
    );
    let echo = &shown.sources[0];
    assert_eq!(
        (echo.plugin.as_str(), echo.name.as_str()),
        (ECHO, "Test org.jellyfesh.test.echo")
    );
    let titles: Vec<&str> = echo.items.iter().map(|i| i.title.as_str()).collect();
    assert_eq!(titles, ["Daily mix"]);
    assert!(echo.refreshed_at_ms.is_some() && echo.error.is_none());
    assert!(
        shown.because.is_empty(),
        "nothing played: no Because You Played shelf"
    );

    // Kept on disk: after a restart the shelf shows at once, and is fresh.
    let env = env.restart();
    let events = env.run(Command::RefreshForYou { plugin: None }, |e| {
        matches!(e, Event::ForYou(_))
    });
    let kept = page(&events);
    assert_eq!(kept.sources[0].items.len(), 1);
    assert!(!kept.sources[0].loading, "fresh: not asked again");
    // Try Again asks at once.
    let events = env.run(
        Command::RefreshForYou {
            plugin: Some(ECHO.into()),
        },
        |e| matches!(e, Event::ForYou(p) if p.sources[0].loading),
    );
    assert!(page(&events).sources[0].loading);
}

/// A catalogue that holds its answers to some searches until the test lets
/// them go: `hold(query, kind)` decides which.
fn held_catalog(hold: impl Fn(&str, &str) -> bool + Send + Sync + 'static) -> (TestServer, Arc<Mutex<bool>>) {
    let open = Arc::new(Mutex::new(false));
    let gate = open.clone();
    let server = TestServer::start(move |request| {
        if request.path() != "/search" {
            return Response::new(404, "not found");
        }
        let query = request.query("q").unwrap_or_default();
        let kind = request.query("kind").unwrap_or_default();
        if hold(&query, &kind) {
            let started = Instant::now();
            while !*gate.lock().unwrap() && started.elapsed() < Duration::from_secs(20) {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        let items = match kind.as_str() {
            "track" => vec![hit(
                &format!("{query}-s"),
                &format!("{query} song"),
                "Held",
                1_000,
            )],
            other => vec![
                json!({ "id": format!("{query}-{other}"), "kind": other, "title": format!("{query} {other}") }),
            ],
        };
        Response::json(json!({ "items": items, "next": null }))
    });
    (server, open)
}

#[test]
fn a_sources_songs_show_before_its_other_kinds_answer() {
    let env = Env::new();
    let (server, open) = held_catalog(|_, kind| kind != "track");
    env.plugin("catalog", &catalog_manifest(), CATALOG, &server.url());
    let request = env.core.send(Command::Search {
        query: "held".into(),
        scope: SearchScope::Plugin { id: CATALOG.into() },
    });
    let first = wait_for(
        &env.events,
        Duration::from_secs(30),
        |e| matches!(e, Event::SearchResults(u) if u.request == request && u.source == CATALOG),
    );
    let Some(Event::SearchResults(songs)) = first.last() else {
        unreachable!()
    };
    let titles: Vec<&str> = songs.items.iter().map(|i| i.title.as_str()).collect();
    assert_eq!(
        titles,
        ["held song"],
        "the songs, while the albums are still held"
    );
    assert!(!songs.done);
    *open.lock().unwrap() = true;
    let rest = wait_for(
        &env.events,
        Duration::from_secs(30),
        |e| matches!(e, Event::SearchResults(u) if u.request == request && u.done),
    );
    let Some(Event::SearchResults(last)) = rest.last() else {
        unreachable!()
    };
    let kinds: Vec<ItemKind> = last.groups.iter().map(|g| g.kind).collect();
    assert_eq!(
        kinds,
        [
            ItemKind::Track,
            ItemKind::Album,
            ItemKind::Artist,
            ItemKind::Playlist
        ]
    );
}

#[test]
fn a_newer_search_drops_the_calls_of_the_one_before_that_have_not_started() {
    let env = Env::new();
    let (server, open) = held_catalog(|query, kind| query == "old" && kind == "track");
    env.plugin("catalog", &catalog_manifest(), CATALOG, &server.url());
    let asked = |query: &str| {
        server
            .with_path("/search")
            .iter()
            .filter(|r| r.query("q").as_deref() == Some(query))
            .count()
    };
    env.core.send(Command::Search {
        query: "old".into(),
        scope: SearchScope::Plugin { id: CATALOG.into() },
    });
    assert!(
        until(Duration::from_secs(30), || asked("old") == 1),
        "the older search's songs reach the service"
    );
    let newer = env.core.send(Command::Search {
        query: "new".into(),
        scope: SearchScope::Plugin { id: CATALOG.into() },
    });
    // The newer search reaches the plugin while the older one's songs are held.
    std::thread::sleep(Duration::from_millis(300));
    *open.lock().unwrap() = true;
    wait_for(
        &env.events,
        Duration::from_secs(30),
        |e| matches!(e, Event::SearchResults(u) if u.request == newer && u.done),
    );
    assert_eq!(
        (asked("old"), asked("new")),
        (1, 4),
        "only the older search's call that was running reached the service"
    );
}

/// A catalogue whose every search answer takes `delay` (a service across the
/// internet): four songs, an album, an artist and a playlist for any query.
fn slow_catalog(delay: Duration) -> TestServer {
    TestServer::start(move |request| {
        if request.path() != "/search" {
            return Response::new(404, "not found");
        }
        std::thread::sleep(delay);
        let query = request.query("q").unwrap_or_default();
        let kind = request.query("kind").unwrap_or_default();
        let items: Vec<serde_json::Value> = match kind.as_str() {
            "track" | "" => (1..=4)
                .map(|n| {
                    hit(
                        &format!("{query}-s{n}"),
                        &format!("{query} song {n}"),
                        "Slow Artist",
                        1_000 * n,
                    )
                })
                .collect(),
            other => vec![
                json!({ "id": format!("{query}-{other}"), "kind": other, "title": format!("{query} {other}") }),
            ],
        };
        Response::json(json!({ "items": items, "next": null }))
    })
}

/// Installs `count` copies of the catalogue plugin, each with its own slow server.
fn slow_sources(env: &Env, count: usize, delay: Duration) -> (Vec<String>, Vec<TestServer>) {
    let mut ids = Vec::new();
    let mut servers = Vec::new();
    for n in 1..=count {
        let id = format!("org.jellyfesh.test.slow{n}");
        let server = slow_catalog(delay);
        env.plugin(
            "catalog",
            &catalog_manifest().replace(CATALOG, &id),
            &id,
            &server.url(),
        );
        ids.push(id);
        servers.push(server);
    }
    (ids, servers)
}

/// When each source's first rows and its last answer came, after a search was
/// sent, and when the search was done.
fn search_timeline(env: &Env, query: &str, ids: &[String]) -> (Vec<Duration>, Vec<Duration>, Duration) {
    let started = Instant::now();
    let request = env.core.send(Command::Search {
        query: query.into(),
        scope: SearchScope::All,
    });
    let mut first = vec![None; ids.len()];
    let mut last = vec![Duration::ZERO; ids.len()];
    let done = loop {
        let event = env
            .events
            .recv_timeout(Duration::from_secs(30))
            .expect("search events");
        let Event::SearchResults(update) = event else {
            continue;
        };
        if update.request != request {
            continue;
        }
        if let Some(i) = ids.iter().position(|id| *id == update.source) {
            if !update.items.is_empty() || !update.groups.is_empty() {
                first[i].get_or_insert(started.elapsed());
            }
            last[i] = started.elapsed();
        }
        if update.done {
            break started.elapsed();
        }
    };
    (first.into_iter().map(|f| f.unwrap_or(done)).collect(), last, done)
}

/// Search timings with three sources whose every answer takes 150 ms (a local
/// server that waits; the test plugins, debug builds): when each source's first
/// rows show, and when a search typed after a pause shows, while the one before
/// it is still being answered.
#[test]
#[ignore = "timings; run with --ignored --nocapture"]
fn search_timings_with_slow_sources() {
    const DELAY: Duration = Duration::from_millis(150);
    let env = Env::new();
    let (ids, _servers) = slow_sources(&env, 3, DELAY);
    // Compiled and started before anything is timed.
    let (_, _, warm) = search_timeline(&env, "warm", &ids);
    eprintln!("first search after installing (starts the plugins): done in {warm:?}");
    let mut firsts = Vec::new();
    let mut dones = Vec::new();
    for n in 0..5 {
        let (first, _, done) = search_timeline(&env, &format!("blue{n}"), &ids);
        firsts.push(*first.iter().max().unwrap());
        dones.push(done);
    }
    firsts.sort();
    dones.sort();
    eprintln!(
        "three sources at {DELAY:?} an answer: every source's first rows by {:?}, done in {:?} (medians of 5)",
        firsts[2], dones[2]
    );
    // Typing: "bea", a pause long enough for it to go out, then "beatles".
    let mut typed = Vec::new();
    for n in 0..5 {
        env.core.send(Command::Search {
            query: format!("bea{n}"),
            scope: SearchScope::All,
        });
        std::thread::sleep(Duration::from_millis(250));
        let (first, _, done) = search_timeline(&env, &format!("beatles{n}"), &ids);
        typed.push((*first.iter().max().unwrap(), done));
    }
    typed.sort();
    eprintln!(
        "a search typed 250 ms after the one before: first rows from every source by {:?}, done in {:?} (median of 5)",
        typed[2].0, typed[2].1
    );
}

/// Sources that keep nothing (`library_storage = "none"`, as Spotify and the
/// official QQ Music plugin declare) have their For You shelf and their likes
/// and playlists in memory only (ADR-0037): shown, never written, and asked
/// for again after a restart.
#[test]
fn sources_that_keep_nothing_leave_nothing_on_disk() {
    let env = Env::new();
    let keeps_nothing = "\n[content_policy]\nlibrary_storage = \"none\"\n";
    let server = echo_server();
    env.plugin("echo", &(echo_manifest() + keeps_nothing), ECHO, &server.url());
    qr_sign_in(&env, ECHO);
    let library_server = TestServer::start(|_| Response::new(404, "nothing here"));
    let library = library_manifest().replace(", \"download\"", "") + keeps_nothing;
    env.plugin("library", &library, LIBRARY, &library_server.url());

    let for_you = env.run(Command::RefreshForYou { plugin: None }, |e| {
        matches!(e, Event::ForYou(p)
            if p.sources.first().is_some_and(|s| !s.loading && !s.items.is_empty()) && !p.because_loading)
    });
    assert!(!for_you.is_empty());
    let lists_loaded = |e: &Event| {
        matches!(e, Event::SourceLibrary(s) if s.sources.iter().any(|x| x.plugin == LIBRARY
            && x.lists.iter().all(|l| !l.loading && l.refreshed_at_ms.is_some())
            && x.lists.iter().any(|l| !l.entries.is_empty())))
    };
    env.run(Command::RefreshSourceLibrary { plugin: None }, lists_loaded);

    let data = env.dir.path().join("data");
    let kept = std::fs::read_to_string(data.join("for-you.json")).expect("For You is kept");
    assert!(!kept.contains(ECHO), "{kept}");
    let lists = data.join("source-library");
    assert!(
        !lists.join(LIBRARY).exists() && !lists.join(format!("{LIBRARY}.json")).exists(),
        "no likes or playlists on disk"
    );

    // After a restart there is nothing kept to show: both are asked again.
    let env = env.restart();
    let events = env.run(Command::RefreshForYou { plugin: None }, |e| {
        matches!(e, Event::ForYou(_))
    });
    let Some(Event::ForYou(page)) = events.last() else {
        unreachable!()
    };
    let echo = page.sources.iter().find(|s| s.plugin == ECHO).expect("its shelf");
    assert!(echo.items.is_empty() && echo.loading, "{echo:?}");
    let snapshot = env.core.snapshot().source_library;
    let source = snapshot.sources.iter().find(|s| s.plugin == LIBRARY).unwrap();
    assert!(
        source.lists.iter().all(|l| l.entries.is_empty()),
        "{:?}",
        source.lists
    );
}

/// A plugin's `artwork` answers for a size (Subsonic's covers come at the size
/// asked): a row's small picture asked for first no longer makes every
/// larger size blurry. A larger size is fetched again at that size, and kept
/// for the smaller ones.
#[test]
fn a_covers_larger_size_is_fetched_again_after_a_small_one() {
    let server = TestServer::start(|request| match request.path() {
        "/search" => Response::json(json!({ "items": [hit("t1", "Tone", "A", 1_000)], "next": null })),
        "/artwork" => {
            let size = request.query("size").unwrap_or_default();
            Response::json(json!({
                "url": format!("{}/art/t1.png?size={size}", base(request)),
                "headers": [["x-art", "1"]],
            }))
        }
        "/art/t1.png" => {
            let size: u32 = request.query("size").and_then(|s| s.parse().ok()).unwrap_or(16);
            Response::new(200, png([200, 30, 40], size)).header("content-type", "image/png")
        }
        _ => Response::new(404, "not found"),
    });
    let env = Env::new();
    env.plugin("catalog", &catalog_manifest(), CATALOG, &server.url());
    let results = searched(&env, "x", SearchScope::Plugin { id: CATALOG.into() });
    let Some(ArtworkRef::Url(reference)) = find(&results[0].items, "Tone").artwork.clone() else {
        panic!("a picture reference");
    };
    let picture = |size: u32| -> (u32, u32) {
        let path = env.core.source_artwork(&reference, size).unwrap_or_else(|| {
            let events = wait_for(
                &env.events,
                Duration::from_secs(30),
                |e| matches!(e, Event::Artwork(a) if a.url == reference && a.size_px == size),
            );
            events
                .iter()
                .find_map(|e| match e {
                    Event::Artwork(a) if a.url == reference && a.size_px == size => a.path.clone(),
                    _ => None,
                })
                .expect("the picture")
        });
        let image = image::open(&path).unwrap();
        (image.width(), image.height())
    };
    let asked = || -> Vec<String> {
        server
            .with_path("/artwork")
            .iter()
            .filter_map(|r| r.query("size"))
            .collect()
    };
    assert_eq!(picture(64), (64, 64), "a row's picture first");
    assert_eq!(
        picture(512),
        (512, 512),
        "the album header is not the row's picture enlarged"
    );
    assert_eq!(asked(), ["64", "512"]);
    assert_eq!(picture(128), (128, 128), "made from the kept 512 px picture");
    assert_eq!(asked(), ["64", "512"], "without asking again");
}
