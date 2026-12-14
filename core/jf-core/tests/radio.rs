//! Radio (ADR-0035) through the core facade: the station starts from the
//! library's favourites and the sources' liked songs, asks sources that
//! declare `similar` for songs like them, keeps a few songs queued and
//! refills as they play, never repeats one, leaves out sources whose terms
//! forbid mixing or that cannot play here, plays only local songs offline,
//! rests a source that fails, ends when something else plays, and comes back
//! after a restart. Its reach (ADR-0040): Explore is a setting kept with the
//! others; Adventurous asks for songs like the songs Radio found (a second
//! hop), Familiar never does and lists a liked song's album for its artist's
//! other songs. The "services" are test servers answering the catalog test
//! plugin (`tests/plugins/catalog`); all audio is generated here.

mod common;

use std::collections::HashSet;
use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::*;
use jf_core::{
    Command, Config, Event, OutputKind, RadioExplore, RadioSnapshot, RepeatMode, ScanStatus, Settings,
    SourceLibrarySnapshot, TrackRef, TrackRow,
};
use serde_json::json;

const RADIO_SOURCE: &str = "org.jellyfesh.test.radio";
const NO_MIX: &str = "org.jellyfesh.test.nomix";
const LINKS: &str = "org.jellyfesh.test.links";

/// A service with liked songs, similar songs and audio for every song.
struct Service {
    /// The liked songs' ids.
    likes: Vec<String>,
    /// What `/similar` answers with: 200 (songs like the seed), 500 or 501.
    similar_status: AtomicU16,
    /// Ids whose stream cannot be had.
    broken: Mutex<HashSet<String>>,
    audio: Vec<u8>,
}

fn base(request: &Request) -> String {
    format!("http://{}", request.header("host").unwrap_or("127.0.0.1"))
}

fn song(id: &str) -> serde_json::Value {
    json!({ "id": id, "kind": "track", "title": format!("Song {id}"), "artist": format!("Artist {id}"),
            "duration_ms": 250, "album_id": format!("album-{id}") })
}

fn service(likes: &[&str]) -> Arc<Service> {
    Arc::new(Service {
        likes: likes.iter().map(|s| (*s).to_owned()).collect(),
        similar_status: AtomicU16::new(200),
        broken: Mutex::new(HashSet::new()),
        audio: sine_flac(440.0, 0.25),
    })
}

fn server(service: Arc<Service>) -> TestServer {
    TestServer::start(move |request| {
        let id = request.query("id").unwrap_or_default();
        match request.path() {
            "/likes" if request.query("kind").as_deref() == Some("track") => {
                let items: Vec<_> = service.likes.iter().map(|id| song(id)).collect();
                Response::json(json!({ "items": items, "total": items.len() }))
            }
            "/likes" => Response::new(501, "not kept"),
            // A liked song's album: three more songs of it (ADR-0040).
            "/browse" if request.query("kind").as_deref() == Some("album") => {
                let album = request.query("node").unwrap_or_default();
                let items: Vec<_> = (0..3).map(|n| song(&format!("{album}-track-{n}"))).collect();
                Response::json(json!({ "items": items }))
            }
            "/similar" => match service.similar_status.load(Ordering::SeqCst) {
                200 => {
                    let count: usize = request.query("count").and_then(|c| c.parse().ok()).unwrap_or(10);
                    // The seed itself comes back too, as a careless service might send it.
                    let mut items = vec![song(&id)];
                    items.extend((0..count).map(|n| song(&format!("{id}-like-{n}"))));
                    Response::json(json!({ "items": items }))
                }
                status => Response::new(status, "no similar songs"),
            },
            "/resolve" if service.broken.lock().unwrap().contains(&id) => Response::new(500, "broken"),
            "/resolve" => Response::json(json!({ "url": format!("{}/stream/{id}.flac", base(request)) })),
            path if path.starts_with("/stream/") => Response::ranged(request, &service.audio, "audio/flac"),
            _ => Response::new(404, "not found"),
        }
    })
}

/// The catalog plugin as a source Radio may ask: API 1.5 with `library`
/// and `similar`, and `policy` as its content policy.
fn source_manifest(id: &str, capabilities: &[&str], policy: &str) -> String {
    let mut text = manifest(id, capabilities, &[]).replace("api_version = \"1.0\"", "api_version = \"1.5\"");
    if !policy.is_empty() {
        text += &format!("\n[content_policy]\n{policy}\n");
    }
    text
}

const PLAYS: &[&str] = &[
    "search",
    "browse",
    "resolve_stream",
    "lyrics",
    "artwork",
    "library",
    "similar",
];

/// Plays in real time into a WAV file, with Radio's seed fixed.
fn radio_config(c: &mut Config, persist: bool) {
    let out = c.data_dir.parent().unwrap().join("out.wav");
    c.output = OutputKind::WavFile {
        path: out,
        realtime: true,
    };
    c.radio_seed = Some(7);
    c.persist_session = persist;
    c.restore_session = persist;
}

fn radio_env(persist: bool) -> Env {
    Env::with(|c| radio_config(c, persist))
}

/// Library songs in a folder of their own, scanned and marked favourite.
fn favourite_library(env: &Env, names: &[&str]) -> Vec<TrackRow> {
    let music = env.dir.path().join("music");
    std::fs::create_dir_all(&music).unwrap();
    for (n, name) in names.iter().enumerate() {
        sine_wav(&music.join(format!("{name}.wav")), 300.0 + 50.0 * n as f32, 0.25);
    }
    env.run(Command::AddRoot { path: music }, |e| {
        matches!(e, Event::Scan(ScanStatus::Finished(_)))
    });
    let tracks = env.core.tracks(&jf_core::TrackQuery::default()).unwrap();
    assert_eq!(tracks.len(), names.len());
    for track in &tracks {
        env.core.send(Command::SetFavorite {
            track: TrackRef::Library(track.id),
            favorite: true,
        });
    }
    assert!(
        until(Duration::from_secs(10), || env
            .core
            .favorites(0, 100)
            .unwrap()
            .len()
            == names.len()),
        "the favourites are set"
    );
    env.core.favorites(0, 100).unwrap()
}

/// Installs the catalog plugin as `id` on `server` and loads its liked songs.
fn liked_source(env: &Env, id: &str, capabilities: &[&str], policy: &str, server: &TestServer) {
    installed_source(env, "catalog", id, capabilities, policy, server);
}

/// Installs the test plugin `plugin` as `id` on `server` and loads its liked songs.
fn installed_source(
    env: &Env,
    plugin: &str,
    id: &str,
    capabilities: &[&str],
    policy: &str,
    server: &TestServer,
) {
    env.plugin(
        plugin,
        &source_manifest(id, capabilities, policy),
        id,
        &server.url(),
    );
    if capabilities.contains(&"library") {
        let loaded = |s: &SourceLibrarySnapshot| {
            s.sources.iter().any(|source| {
                source.plugin == id
                    && source
                        .lists
                        .iter()
                        .all(|l| !l.loading && l.refreshed_at_ms.is_some())
            })
        };
        env.run(
            Command::RefreshSourceLibrary {
                plugin: Some(id.into()),
            },
            |e| matches!(e, Event::SourceLibrary(s) if loaded(s)),
        );
    }
}

fn radio(env: &Env) -> Arc<RadioSnapshot> {
    env.core.snapshot().radio
}

/// What a queue entry is, for checks: `library:<title>` or `<plugin>:<id>`.
fn name(env: &Env, track: &TrackRef) -> String {
    match track {
        TrackRef::Library(id) => format!("library:{}", env.core.track(*id).unwrap().unwrap().title),
        TrackRef::Source(t) => format!("{}:{}", t.plugin, t.id),
        TrackRef::File(path) => format!("file:{}", path.display()),
    }
}

/// The songs that start playing until `count` have, in order, with the
/// events seen meanwhile.
fn played_with_events(env: &Env, count: usize) -> (Vec<String>, Vec<Event>) {
    let mut songs: Vec<(u64, TrackRef)> = Vec::new();
    let events = wait_for(&env.events, Duration::from_secs(90), |e| {
        if let Event::NowPlaying(Some(now)) = e
            && now.format.is_some()
            && songs.last().map(|s| s.0) != Some(now.uid)
        {
            songs.push((now.uid, now.track.clone()));
        }
        songs.len() >= count
    });
    let names = songs.iter().map(|(_, track)| name(env, track)).collect();
    (names, events)
}

fn played(env: &Env, count: usize) -> Vec<String> {
    played_with_events(env, count).0
}

#[test]
fn radio_mixes_liked_songs_and_similar_songs_from_every_source_and_refills() {
    let env = radio_env(false);
    let library = favourite_library(&env, &["Rain", "Snow", "Hail"]);
    assert_eq!(library.len(), 3);
    let likes = service(&["a1", "a2", "a3", "a4"]);
    let server = server(likes.clone());
    liked_source(&env, RADIO_SOURCE, PLAYS, "", &server);
    assert_eq!(radio(&env).seeds, 7, "three favourites and four liked songs");
    assert!(!radio(&env).on);

    env.run(Command::StartRadio, |e| matches!(e, Event::Radio(r) if r.on));
    let snapshot = env.core.snapshot();
    assert!(!snapshot.queue.shuffle && snapshot.queue.repeat == RepeatMode::Off);

    let songs = played(&env, 16);
    let first = &songs[0];
    assert!(
        first.starts_with("library:")
            || ["a1", "a2", "a3", "a4"]
                .iter()
                .any(|a| first.ends_with(&format!(":{a}"))),
        "Radio starts with a liked song: {first}"
    );
    let distinct: HashSet<&String> = songs.iter().collect();
    assert_eq!(distinct.len(), songs.len(), "no song twice: {songs:?}");
    assert!(
        songs.iter().any(|s| s.contains("-like-")),
        "songs like the liked ones: {songs:?}"
    );
    assert!(
        songs.iter().any(|s| s.starts_with("library:")),
        "the library's songs too: {songs:?}"
    );
    // Asked for twenty songs like one liked song at a time.
    let asked = server.with_path("/similar");
    assert!(!asked.is_empty());
    assert!(asked.iter().all(|r| r.query("count").as_deref() == Some("20")));

    // A few songs stay queued ahead while Radio plays: never more than a refill adds.
    let queue = env.core.snapshot().queue;
    let ahead = queue.len - queue.position.map_or(0, |p| p + 1);
    assert!(ahead <= jf_radio::AHEAD, "{ahead} songs ahead");

    env.run(Command::StopRadio, |e| matches!(e, Event::Radio(r) if !r.on));
}

/// Chooses how far Radio reaches (Settings › Playback › Radio › Explore).
fn set_explore(env: &Env, explore: RadioExplore) {
    let settings = Settings {
        radio_explore: explore,
        ..(*env.core.snapshot().settings).clone()
    };
    env.run(
        Command::SetSettings { settings },
        |e| matches!(e, Event::Settings(s) if s.radio_explore == explore),
    );
}

/// The `similar` calls for songs Radio found (a second hop): their seed is
/// itself a song like another.
fn second_hops(server: &TestServer) -> usize {
    server
        .with_path("/similar")
        .iter()
        .filter(|r| r.query("id").is_some_and(|id| id.contains("-like-")))
        .count()
}

#[test]
fn adventurous_radio_takes_a_second_hop_and_explore_is_kept_with_the_settings() {
    let env = radio_env(true);
    assert_eq!(env.core.snapshot().settings.radio_explore, RadioExplore::Balanced);
    let likes = service(&["e1", "e2", "e3", "e4"]);
    let server = server(likes);
    liked_source(&env, RADIO_SOURCE, PLAYS, "", &server);
    set_explore(&env, RadioExplore::Adventurous);

    env.run(Command::StartRadio, |e| matches!(e, Event::Radio(r) if r.on));
    let songs = played(&env, 16);
    let distinct: HashSet<&String> = songs.iter().collect();
    assert_eq!(distinct.len(), songs.len(), "no song twice: {songs:?}");
    assert!(second_hops(&server) > 0, "songs like a song Radio found");
    let queued: Vec<String> = env
        .core
        .queue_window(0, 1000)
        .iter()
        .map(|i| name(&env, &i.track))
        .collect();
    assert!(
        queued.iter().any(|s| s.matches("-like-").count() >= 2),
        "a second hop's song joins the queue: {queued:?}"
    );
    let albums = server
        .with_path("/browse")
        .iter()
        .filter(|r| r.query("kind").as_deref() == Some("album"))
        .count();
    assert_eq!(albums, 0, "Adventurous takes no artist's album songs");
    env.core.send(Command::Pause);
    assert!(until(Duration::from_secs(10), || !radio(&env).finding));

    // Kept with the settings: Adventurous after a restart.
    let env = env.restart_with(|c| radio_config(c, true));
    assert_eq!(
        env.core.snapshot().settings.radio_explore,
        RadioExplore::Adventurous
    );
}

#[test]
fn familiar_radio_lists_a_liked_songs_album_and_takes_no_second_hop() {
    let env = radio_env(false);
    let likes = service(&["f1", "f2", "f3", "f4", "f5"]);
    let server = server(likes);
    liked_source(&env, RADIO_SOURCE, PLAYS, "", &server);
    set_explore(&env, RadioExplore::Familiar);

    env.run(Command::StartRadio, |e| matches!(e, Event::Radio(r) if r.on));
    let songs = played(&env, 16);
    let distinct: HashSet<&String> = songs.iter().collect();
    assert_eq!(distinct.len(), songs.len(), "no song twice: {songs:?}");
    assert_eq!(second_hops(&server), 0, "Familiar stays close to the liked songs");
    // A liked song's artist's other songs: its album's page, by the album's id.
    let albums = server.with_path("/browse");
    assert!(!albums.is_empty(), "an album was listed");
    assert!(albums.iter().all(|r| {
        r.query("kind").as_deref() == Some("album")
            && r.query("node").is_some_and(|n| n.starts_with("album-f"))
    }));
    let queued: Vec<String> = env
        .core
        .queue_window(0, 1000)
        .iter()
        .map(|i| name(&env, &i.track))
        .collect();
    assert!(
        queued.iter().any(|s| s.contains("-track-")),
        "an album's song joins the queue: {queued:?}"
    );
}

#[test]
fn sources_that_forbid_mixing_or_cannot_play_never_join_radio() {
    let env = radio_env(false);
    let allowed = service(&["ok1", "ok2"]);
    let allowed_server = server(allowed);
    let forbidding = service(&["no1", "no2", "no3"]);
    let forbidding_server = server(forbidding);
    let links = service(&["link1"]);
    let links_server = server(links);
    liked_source(&env, RADIO_SOURCE, PLAYS, "", &allowed_server);
    // Spotify's terms: no mixed queues (and AI processing is forbidden too).
    liked_source(
        &env,
        NO_MIX,
        PLAYS,
        "mixed_queue = false\nai_processing = false",
        &forbidding_server,
    );
    // QQ Music's official plugin: no streams (the library test plugin plays nothing).
    installed_source(
        &env,
        "library",
        LINKS,
        &["browse", "library", "similar"],
        "",
        &links_server,
    );
    assert_eq!(radio(&env).seeds, 2, "only the source that may mix and play");

    env.run(Command::StartRadio, |e| matches!(e, Event::Radio(r) if r.on));
    let songs = played(&env, 6);
    assert!(
        songs.iter().all(|s| s.starts_with(RADIO_SOURCE)),
        "nothing from the others: {songs:?}"
    );
    let queue = env.core.queue_window(0, 1000);
    assert!(
        queue
            .iter()
            .all(|i| matches!(&i.track, TrackRef::Source(t) if t.plugin == RADIO_SOURCE))
    );
    for other in [&forbidding_server, &links_server] {
        assert_eq!(other.count("/similar"), 0, "never asked for similar songs");
        assert_eq!(other.count("/resolve"), 0, "never played");
    }
}

#[test]
fn with_no_liked_songs_radio_asks_for_some() {
    let env = radio_env(false);
    let forbidding = service(&["no1"]);
    let server = server(forbidding);
    liked_source(&env, NO_MIX, PLAYS, "mixed_queue = false", &server);
    assert_eq!(radio(&env).seeds, 0);
    assert_eq!(
        env.fails(Command::StartRadio),
        "Like a few songs, then start Radio."
    );
    assert!(!radio(&env).on);
}

#[test]
fn stop_radio_and_playing_something_else_end_it() {
    let env = radio_env(false);
    favourite_library(&env, &["One", "Two", "Three", "Four"]);
    let likes = service(&["b1", "b2", "b3"]);
    let server = server(likes);
    liked_source(&env, RADIO_SOURCE, PLAYS, "", &server);

    env.run(Command::StartRadio, |e| matches!(e, Event::Radio(r) if r.on));
    played(&env, 2);
    // Stop Radio: the songs it queued after the one playing go.
    let events = env.run(Command::StopRadio, |e| matches!(e, Event::Radio(r) if !r.on));
    let queue = events
        .iter()
        .rev()
        .find_map(|e| match e {
            Event::Queue(q) => Some(q.clone()),
            _ => None,
        })
        .expect("the queue changed");
    assert_eq!(queue.up_next.len(), 0, "nothing Radio queued is left to play");
    assert_eq!(queue.len, queue.position.unwrap() + 1);

    // Playing anything else ends Radio, and its songs stay in the queue it left.
    env.run(Command::StartRadio, |e| matches!(e, Event::Radio(r) if r.on));
    let track = env.core.tracks(&jf_core::TrackQuery::default()).unwrap()[0].id;
    env.run(
        Command::PlayTracks {
            tracks: vec![TrackRef::Library(track)],
            start: 0,
        },
        |e| matches!(e, Event::Radio(r) if !r.on),
    );
    // Clear Queue ends it too.
    env.run(Command::StartRadio, |e| matches!(e, Event::Radio(r) if r.on));
    env.run(Command::ClearQueue, |e| matches!(e, Event::Radio(r) if !r.on));
}

#[test]
fn offline_radio_plays_only_songs_on_this_device() {
    let env = radio_env(false);
    favourite_library(&env, &["Near", "Here", "Home", "Local"]);
    let likes = service(&["c1", "c2", "c3"]);
    let server = server(likes);
    liked_source(&env, RADIO_SOURCE, PLAYS, "", &server);
    let (similar, resolve) = (server.count("/similar"), server.count("/resolve"));
    env.core.send(Command::SetNetworkState {
        online: false,
        metered: false,
    });
    env.run(Command::StartRadio, |e| matches!(e, Event::Radio(r) if r.on));
    let songs = played(&env, 5);
    assert!(
        songs.iter().all(|s| s.starts_with("library:")),
        "only the library's songs offline: {songs:?}"
    );
    assert_eq!(server.count("/similar"), similar, "no source asked offline");
    assert_eq!(server.count("/resolve"), resolve);

    // Back online, the source's songs may come again.
    env.core.send(Command::SetNetworkState {
        online: true,
        metered: false,
    });
    let later = played(&env, 8);
    assert!(later.iter().any(|s| s.starts_with(RADIO_SOURCE)), "{later:?}");
}

#[test]
fn a_failing_source_rests_and_radio_goes_on_without_a_storm() {
    let env = radio_env(false);
    favourite_library(&env, &["Calm", "Steady", "Quiet", "Still", "Soft"]);
    let likes = service(&["d1", "d2", "d3"]);
    likes.similar_status.store(500, Ordering::SeqCst);
    // One liked song's stream cannot be had.
    likes.broken.lock().unwrap().insert("d2".into());
    let server = server(likes);
    liked_source(&env, RADIO_SOURCE, PLAYS, "", &server);

    let id = env.core.send(Command::StartRadio);
    let (songs, events) = played_with_events(&env, 12);
    let errors: Vec<&String> = events
        .iter()
        .filter_map(|e| match e {
            Event::Error { message } => Some(message),
            Event::CommandFailed { id: failed, error } if *failed == id => panic!("{error}"),
            _ => None,
        })
        .collect();
    assert!(radio(&env).on, "Radio goes on with the library's songs");
    // A refill makes at most three calls; after the first failure the source
    // rests, so no refill asks it again for two minutes.
    assert!(
        server.count("/similar") <= jf_radio::CALLS,
        "{} calls",
        server.count("/similar")
    );
    assert!(errors.len() <= 1, "one error at most, never a storm: {errors:?}");
    assert!(!songs.iter().any(|s| s.ends_with(":d2")), "{songs:?}");
}

#[test]
fn radio_comes_back_with_the_queue_after_a_restart() {
    let env = radio_env(true);
    favourite_library(&env, &["Morning", "Noon", "Evening"]);
    env.run(Command::StartRadio, |e| matches!(e, Event::Radio(r) if r.on));
    played(&env, 2);
    env.core.send(Command::Pause);
    // The refill the last song began is in the queue before it is read.
    assert!(until(Duration::from_secs(10), || !radio(&env).finding));
    let queue: Vec<u64> = env.core.queue_window(0, 100).iter().map(|i| i.uid).collect();
    let env = env.restart_with(|c| radio_config(c, true));
    assert!(radio(&env).on, "Radio is on again with its queue");
    let again: Vec<u64> = env.core.queue_window(0, 100).iter().map(|i| i.uid).collect();
    // The same entries, and a refill may follow at once (fewer than three left).
    assert!(again.starts_with(&queue), "{again:?} after {queue:?}");
    // And goes on refilling as songs play.
    env.core.send(Command::Play);
    played(&env, 4);
    assert!(radio(&env).on);
}
