//! A page's Refresh and Shuffle of a source's whole list (ADR-0044), through
//! the core facade. The source is the catalogue test plugin, paged by the
//! test server here (its playlist and liked songs come a page at a time, as
//! a service's do); For You's shelf comes from the spin test plugin. Every
//! song, page and answer is invented here.

mod busy;
mod common;

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::*;
use jf_core::{
    Collection, CollectionLoadingUpdate, Command, CommandId, Event, ItemKind, OutputKind, RefreshPage,
    SearchScope, TrackRef,
};
use serde_json::json;

/// The catalogue with the lists Favourites shows (plugin API 1.3); `max_rps`
/// is the manifest's request rate.
fn paged_manifest(max_rps: u32) -> String {
    format!(
        "id = {CATALOG:?}\nname = \"Paged Service\"\nversion = \"1.0.0\"\napi_version = \"1.3\"\n\
         author = \"Jellyfesh tests\"\ndescription = \"A plugin for tests\"\n\
         capabilities = [\"search\", \"browse\", \"resolve_stream\", \"lyrics\", \"artwork\", \"library\"]\nplayback_mode = \"stream\"\n\
         \n[network]\nallow = [\"${{settings.server_url}}\"]\nmax_rps = {max_rps}\n\
         \n[settings]\nschema = \"settings.schema.json\"\n"
    )
}

fn song(n: usize) -> serde_json::Value {
    json!({ "id": format!("s{n}"), "kind": "track", "title": format!("Song {n}"), "artist": "Invented Band", "duration_ms": 5000 })
}

/// The moment an address stops working, in ms since 1970.
fn in_an_hour() -> u64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    now.unwrap().as_millis() as u64 + 3_600_000
}

/// A page of `len` songs from the request's `cursor`, `limit` of them.
fn songs_page(request: &Request, len: usize) -> Response {
    let start: usize = request.query("cursor").and_then(|c| c.parse().ok()).unwrap_or(0);
    let limit: usize = request.query("limit").and_then(|l| l.parse().ok()).unwrap_or(50);
    let end = (start + limit).min(len);
    let items: Vec<_> = (start.min(end)..end).map(song).collect();
    let next = (end < len).then(|| end.to_string());
    Response::json(json!({ "items": items, "next": next, "total": len }))
}

/// An answer of the service that is none.
#[derive(Debug, Clone, Copy)]
enum Trouble {
    /// HTTP 429, with `Retry-After` in seconds.
    Busy(Option<u32>),
    /// Another status.
    Status(u16),
    /// The connection ends without an answer.
    HangUp,
}

impl Trouble {
    fn response(self) -> Response {
        match self {
            Trouble::Busy(None) => Response::new(429, "too many requests"),
            Trouble::Busy(Some(seconds)) => {
                Response::new(429, "too many requests").header("retry-after", &seconds.to_string())
            }
            Trouble::Status(status) => Response::new(status, "no"),
            Trouble::HangUp => Response::hang_up(),
        }
    }
}

/// The service's state the tests change.
#[derive(Default)]
struct Knobs {
    /// Songs in the playlist `pl` and in the liked songs.
    songs: AtomicU64,
    /// Requests wait while this is set.
    hold: AtomicBool,
    /// A page after the first waits while this is set.
    hold_later: AtomicBool,
    /// The songs' audio waits while this is set: nothing starts to play.
    hold_audio: AtomicBool,
    /// The liked songs fail (HTTP 500).
    likes_fail: AtomicBool,
    /// The next answers to `/browse`: to any page, and to pages after the first.
    trouble: Mutex<VecDeque<Trouble>>,
    later_trouble: Mutex<VecDeque<Trouble>>,
    /// The next answers to other requests, by path and, for a song's, its id.
    other_trouble: Mutex<Vec<(&'static str, &'static str, Trouble)>>,
    /// The number the search hit and the Picks album carry.
    n: AtomicU64,
}

impl Knobs {
    /// The next pages asked for get these answers instead.
    fn answer_all(&self, trouble: impl IntoIterator<Item = Trouble>) {
        self.trouble.lock().unwrap().extend(trouble);
    }

    /// The next requests to `path` (for the song `id`, or "") get this answer `times` times.
    fn answer_other(&self, path: &'static str, id: &'static str, trouble: Trouble, times: usize) {
        let mut troubles = self.other_trouble.lock().unwrap();
        troubles.extend(std::iter::repeat_n((path, id, trouble), times));
    }

    /// The next pages asked for after a first one do.
    fn answer_later(&self, trouble: impl IntoIterator<Item = Trouble>) {
        self.later_trouble.lock().unwrap().extend(trouble);
    }
}

/// A paged service: the playlist `pl` and the liked songs (`songs` of each),
/// a root with a folder "Picks" holding "Album {n}", one search hit "Hit
/// {n}", and one short song's audio for every id.
fn paged_server(knobs: Arc<Knobs>) -> TestServer {
    let audio = Arc::new(sine_flac(440.0, 5.0));
    TestServer::start(move |request| {
        while knobs.hold.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(5));
        }
        let later = request.query("cursor").is_some_and(|c| !c.is_empty());
        while later && knobs.hold_later.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(5));
        }
        if request.path() == "/browse" {
            let any = knobs.trouble.lock().unwrap().pop_front();
            let trouble = any.or_else(|| {
                let mut troubles = knobs.later_trouble.lock().unwrap();
                later.then(|| troubles.pop_front()).flatten()
            });
            if let Some(trouble) = trouble {
                return trouble.response();
            }
        }
        {
            let id = request.query("id").unwrap_or_default();
            let mut troubles = knobs.other_trouble.lock().unwrap();
            let this = |(path, song, _): &(&str, &str, Trouble)| *path == request.path() && *song == id;
            if let Some(at) = troubles.iter().position(this) {
                return troubles.remove(at).2.response();
            }
        }
        let len = knobs.songs.load(Ordering::SeqCst) as usize;
        let n = knobs.n.load(Ordering::SeqCst);
        match request.path() {
            "/browse" => match request.query("node").unwrap_or_default().as_str() {
                "" => Response::json(
                    json!({ "items": [{ "id": "picks", "kind": "folder", "title": "Picks" }] }),
                ),
                "picks" => Response::json(
                    json!({ "items": [{ "id": format!("al{n}"), "kind": "album", "title": format!("Album {n}") }] }),
                ),
                "pl" => songs_page(request, len),
                _ => Response::new(404, "no such node"),
            },
            "/likes" if knobs.likes_fail.load(Ordering::SeqCst) => Response::new(500, "the service is down"),
            "/likes" if request.query("kind").as_deref() == Some("track") => songs_page(request, len),
            "/likes" => Response::new(501, "not kept"),
            "/search" => Response::json(json!({
                "items": [{ "id": format!("hit{n}"), "kind": "track", "title": format!("Hit {n}") }],
            })),
            "/resolve" => Response::json(json!({
                "url": format!("http://{}/stream/song.flac", request.header("host").unwrap_or("127.0.0.1")),
                "headers": [],
                "expires_at_ms": in_an_hour(),
            })),
            "/stream/song.flac" => {
                while knobs.hold_audio.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(5));
                }
                Response::ranged(request, &audio, "audio/flac")
            }
            "/lyrics" if request.query("id").as_deref() == Some("s0") => {
                Response::json(json!({ "format": "lrc", "text": "[00:01.00]An invented line\n" }))
            }
            _ => Response::new(404, "not found"),
        }
    })
}

/// A core whose output keeps time like a device and discards the sound, with
/// the paged service installed.
fn paged_env(knobs: &Arc<Knobs>, max_rps: u32) -> (Env, TestServer) {
    let server = paged_server(knobs.clone());
    let env = Env::with(|c| c.output = OutputKind::Null { realtime: true });
    env.plugin("catalog", &paged_manifest(max_rps), CATALOG, &server.url());
    (env, server)
}

fn knobs(songs: u64) -> Arc<Knobs> {
    let knobs = Knobs::default();
    knobs.songs.store(songs, Ordering::SeqCst);
    knobs.n.store(1, Ordering::SeqCst);
    Arc::new(knobs)
}

/// What gathering said for `request`, in order.
fn loading(events: &[Event], request: CommandId) -> Vec<Arc<CollectionLoadingUpdate>> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::CollectionLoading(l) if l.request == request => Some(l.clone()),
            _ => None,
        })
        .collect()
}

/// The events from gathering's first word on `request` (earlier queue events may still be the
/// queue before, played on).
fn from_gathering(events: &[Event], request: CommandId) -> Vec<Event> {
    let at = events
        .iter()
        .position(|e| matches!(e, Event::CollectionLoading(l) if l.request == request))
        .unwrap_or(events.len());
    events[at..].to_vec()
}

/// The queue's lengths as they changed (empty queues left out).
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

/// The ids of the songs queued, sorted.
fn queued_ids(env: &Env) -> Vec<String> {
    let mut ids: Vec<String> = env
        .core
        .queue_window(0, 10_000)
        .iter()
        .map(|entry| match &entry.track {
            TrackRef::Source(t) => t.id.clone(),
            other => panic!("{other:?}"),
        })
        .collect();
    ids.sort();
    ids
}

fn sorted_ids(len: usize) -> Vec<String> {
    let mut ids: Vec<String> = (0..len).map(|n| format!("s{n}")).collect();
    ids.sort();
    ids
}

fn playlist() -> Collection {
    Collection::Source {
        plugin: CATALOG.into(),
        id: "pl".into(),
        item_kind: ItemKind::Playlist,
    }
}

fn shuffle(collection: Collection) -> Command {
    Command::PlayCollection {
        collection,
        start: 0,
        shuffle: true,
    }
}

/// Shuffle asks for every page first, then shuffles the whole list: the
/// queue changes once, with every song, and the apps hear how far it got.
#[test]
fn shuffle_gathers_every_page_of_a_playlist_first() {
    let knobs = knobs(450);
    let (env, server) = paged_env(&knobs, 20);
    let id = env.core.send(shuffle(playlist()));
    let events = wait_for(
        &env.events,
        Duration::from_secs(60),
        |e| matches!(e, Event::Queue(q) if q.len == 450 && q.shuffle),
    );
    assert_eq!(
        queue_lengths(&events),
        [450],
        "the queue changed once, with the whole list"
    );
    let said = loading(&events, id);
    let loaded: Vec<usize> = said.iter().map(|l| l.loaded).collect();
    assert_eq!(
        loaded,
        [200, 400, 450],
        "while more pages were to come, then done"
    );
    let last = said.last().unwrap();
    assert!(last.done && !last.capped, "{last:?}");
    assert_eq!((last.total, last.limit), (Some(450), 5_000));
    assert!(said[..said.len() - 1].iter().all(|l| !l.done));
    assert_eq!(queued_ids(&env), sorted_ids(450), "each song once");
    let pages = server.with_path("/browse");
    assert_eq!(pages.len(), 3);
    assert!(
        pages
            .iter()
            .all(|r| r.query("limit").as_deref() == Some("200")
                && r.query("kind").as_deref() == Some("playlist")),
        "the most a plugin may answer per page, asked as a playlist"
    );
    // Play (not shuffled) still starts with the first page while the rest comes.
    std::thread::sleep(Duration::from_millis(200));
    let _ = env.events.try_iter().count();
    let events = env.run(
        Command::PlayCollection {
            collection: playlist(),
            start: 0,
            shuffle: false,
        },
        |e| matches!(e, Event::Queue(q) if q.len == 450 && !q.shuffle),
    );
    let unshuffled: Vec<Event> = events
        .into_iter()
        .filter(|e| matches!(e, Event::Queue(q) if !q.shuffle))
        .collect();
    assert_eq!(queue_lengths(&unshuffled)[0], 200, "played from its first page");
}

/// A list longer than the limit shuffles its first 5,000 songs, says so, and
/// asks for nothing past them.
#[test]
fn shuffle_stops_at_five_thousand_songs_and_says_so() {
    let knobs = knobs(5_200);
    let (env, server) = paged_env(&knobs, 50);
    let id = env.core.send(shuffle(playlist()));
    let events = wait_for(
        &env.events,
        Duration::from_secs(120),
        |e| matches!(e, Event::Queue(q) if q.len > 0 && q.shuffle),
    );
    assert_eq!(queue_lengths(&events), [5_000]);
    let last = loading(&events, id).pop().unwrap();
    assert!(last.done && last.capped, "{last:?}");
    assert_eq!((last.loaded, last.total), (5_000, Some(5_200)));
    assert_eq!(server.count("/browse"), 25, "nothing past the limit is asked for");
    assert_eq!(queued_ids(&env), sorted_ids(5_000), "the list's first 5,000");
}

/// Gathering asks one page after another at the pace the plugin's manifest
/// allows (`max_rps`), as browsing does: the host's limiter holds it back.
#[test]
fn gathering_keeps_to_the_plugins_request_rate() {
    let knobs = knobs(1_000);
    let (env, server) = paged_env(&knobs, 2);
    // Let the limiter's bucket fill after the settings were sent.
    std::thread::sleep(Duration::from_millis(1100));
    let started = server.count("/browse");
    let events = env.run(
        shuffle(playlist()),
        |e| matches!(e, Event::Queue(q) if q.len == 1_000),
    );
    assert_eq!(queue_lengths(&events), [1_000]);
    let pages: Vec<Instant> = server.with_path("/browse")[started..]
        .iter()
        .map(|r| r.at)
        .collect();
    assert_eq!(pages.len(), 5);
    // Two at once, then two a second: the fifth no sooner than 1.5 s after the first.
    let spread = pages[4].duration_since(pages[0]);
    assert!(spread >= Duration::from_millis(1300), "{spread:?}");
}

/// Cancel stops gathering: the queue stays as it was. So does anything else
/// that replaces the queue meanwhile.
#[test]
fn a_gathering_can_be_cancelled_or_replaced() {
    let knobs = knobs(600);
    let (env, _server) = paged_env(&knobs, 20);
    knobs.hold_later.store(true, Ordering::SeqCst);
    let id = env.core.send(shuffle(playlist()));
    wait_for(
        &env.events,
        Duration::from_secs(30),
        |e| matches!(e, Event::CollectionLoading(l) if l.request == id && l.loaded == 200),
    );
    env.core.send(Command::CancelCollectionLoading { request: id });
    let events = wait_for(
        &env.events,
        Duration::from_secs(30),
        |e| matches!(e, Event::CollectionLoading(l) if l.request == id && l.done),
    );
    assert!(!events.iter().any(|e| matches!(e, Event::CommandFailed { .. })));
    knobs.hold_later.store(false, Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(800));
    let later: Vec<Event> = env.events.try_iter().collect();
    assert!(queue_lengths(&later).is_empty(), "the queue stays as it was");
    assert!(loading(&later, id).is_empty(), "nothing more is said: {later:?}");
    assert_eq!(env.core.snapshot().queue.len, 0);

    // Replaced by Clear Queue while gathering.
    knobs.hold_later.store(true, Ordering::SeqCst);
    let id = env.core.send(shuffle(playlist()));
    wait_for(
        &env.events,
        Duration::from_secs(30),
        |e| matches!(e, Event::CollectionLoading(l) if l.request == id && l.loaded == 200),
    );
    env.core.send(Command::ClearQueue);
    wait_for(
        &env.events,
        Duration::from_secs(30),
        |e| matches!(e, Event::CollectionLoading(l) if l.request == id && l.done),
    );
    knobs.hold_later.store(false, Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(800));
    let later: Vec<Event> = env.events.try_iter().collect();
    assert!(queue_lengths(&later).is_empty(), "{later:?}");
    // Cancelling what is not gathering does nothing.
    let cancel = env.core.send(Command::CancelCollectionLoading { request: id });
    let check = env.core.send(Command::Refresh {
        page: RefreshPage::Songs,
    });
    let events = wait_for(
        &env.events,
        Duration::from_secs(10),
        |e| matches!(e, Event::Refreshed { request, .. } if *request == check),
    );
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::CommandFailed { id, .. } if *id == cancel))
    );
}

/// A source's liked songs (Favourites) play, shuffle and queue as a whole
/// list, every page of them.
#[test]
fn a_sources_liked_songs_play_shuffle_and_queue_whole() {
    let knobs = knobs(450);
    let (env, server) = paged_env(&knobs, 20);
    // A list of one page says only that it is done.
    knobs.songs.store(150, Ordering::SeqCst);
    let id = env.core.send(shuffle(playlist()));
    let events = wait_for(
        &env.events,
        Duration::from_secs(60),
        |e| matches!(e, Event::Queue(q) if q.len == 150),
    );
    let said = loading(&events, id);
    assert_eq!(said.len(), 1);
    assert!(said[0].done && said[0].loaded == 150);
    knobs.songs.store(450, Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(200));
    let _ = env.events.try_iter().count();
    let liked = || Collection::LikedSongs {
        plugin: CATALOG.into(),
    };
    let id = env.core.send(shuffle(liked()));
    let events = wait_for(
        &env.events,
        Duration::from_secs(60),
        |e| matches!(e, Event::Queue(q) if q.len == 450 && q.shuffle),
    );
    // The queue before (the playlist's 150 songs) may still be sent while it plays on; the
    // liked songs come at once, all of them.
    let lengths: Vec<u32> = queue_lengths(&from_gathering(&events, id))
        .into_iter()
        .filter(|&len| len != 150)
        .collect();
    assert_eq!(lengths, [450], "every liked song, shuffled at once");
    assert!(
        loading(&events, id)
            .last()
            .is_some_and(|l| l.done && l.loaded == 450)
    );
    assert_eq!(queued_ids(&env), sorted_ids(450));
    assert!(
        server
            .with_path("/likes")
            .iter()
            .all(|r| r.query("kind").as_deref() == Some("track")),
        "the liked songs"
    );
    // Play from a song: from its page at once, the rest following.
    std::thread::sleep(Duration::from_millis(200));
    let _ = env.events.try_iter().count();
    let events = env.run(
        Command::PlayCollection {
            collection: liked(),
            start: 3,
            shuffle: false,
        },
        |e| matches!(e, Event::Queue(q) if q.len == 450 && !q.shuffle),
    );
    let unshuffled: Vec<Event> = events
        .into_iter()
        .filter(|e| matches!(e, Event::Queue(q) if !q.shuffle))
        .collect();
    assert_eq!(queue_lengths(&unshuffled)[0], 200);
    let current = env.core.snapshot().queue.current.clone().unwrap();
    assert!(
        matches!(&current.track, TrackRef::Source(t) if t.id == "s3"),
        "{current:?}"
    );
    // Play Last: all of them.
    env.run(
        Command::EnqueueCollection {
            collection: liked(),
            play_next: false,
        },
        |e| matches!(e, Event::Queue(q) if q.len == 900),
    );
}

/// Library pages: the apps read the library again, and the core says the
/// Refresh ended at once; a page whose item is gone fails.
#[test]
fn library_pages_refresh_at_once() {
    let env = Env::new();
    for page in [RefreshPage::Songs, RefreshPage::Home { for_you: false }] {
        let id = env.core.send(Command::Refresh { page });
        wait_for(
            &env.events,
            Duration::from_secs(10),
            |e| matches!(e, Event::Refreshed { request, error: None } if *request == id),
        );
    }
    for page in [
        RefreshPage::Playlist { id: 999 },
        RefreshPage::Album { id: 999 },
        RefreshPage::Artist { id: 999 },
    ] {
        assert!(!env.fails(Command::Refresh { page }).is_empty());
    }
    // No source with lists: Favourites ends at once too.
    let id = env.core.send(Command::Refresh {
        page: RefreshPage::Favourites,
    });
    wait_for(
        &env.events,
        Duration::from_secs(10),
        |e| matches!(e, Event::Refreshed { request, error: None } if *request == id),
    );
}

/// Favourites, Playlists, Albums and Artists reload the sources' lists; the
/// Refresh ends once none is loading, with the first failure.
#[test]
fn list_pages_reload_the_sources_lists() {
    let knobs = knobs(5);
    let (env, server) = paged_env(&knobs, 20);
    let loaded = |e: &Event| {
        matches!(e, Event::SourceLibrary(s) if s.sources.iter().any(|x| x.plugin == CATALOG
            && x.lists.iter().all(|l| !l.loading && l.refreshed_at_ms.is_some())))
    };
    env.run(Command::RefreshSourceLibrary { plugin: None }, loaded);
    let asked = server.count("/likes");
    for page in [
        RefreshPage::Favourites,
        RefreshPage::Playlists,
        RefreshPage::Albums,
        RefreshPage::Artists,
    ] {
        let id = env.core.send(Command::Refresh { page: page.clone() });
        let events = wait_for(
            &env.events,
            Duration::from_secs(30),
            |e| matches!(e, Event::Refreshed { request, .. } if *request == id),
        );
        assert!(
            events.iter().any(|e| matches!(e, Event::SourceLibrary(s)
                if s.sources.iter().any(|x| x.lists.iter().any(|l| l.loading)))),
            "{page:?}: loading first"
        );
        assert!(
            matches!(events.last(), Some(Event::Refreshed { error: None, .. })),
            "{page:?}"
        );
        let shown = env.core.snapshot().source_library;
        assert!(shown.sources[0].lists.iter().all(|l| !l.loading), "{page:?}");
    }
    assert!(server.count("/likes") >= asked + 4, "asked again each time");
    // A list that fails: the Refresh ends with its error, and the kept songs stay.
    knobs.likes_fail.store(true, Ordering::SeqCst);
    let id = env.core.send(Command::Refresh {
        page: RefreshPage::Favourites,
    });
    let events = wait_for(
        &env.events,
        Duration::from_secs(30),
        |e| matches!(e, Event::Refreshed { request, .. } if *request == id),
    );
    let Some(Event::Refreshed {
        error: Some(error), ..
    }) = events.last()
    else {
        panic!("{:?}", events.last())
    };
    assert!(!error.is_empty());
    let songs = &env.core.snapshot().source_library.sources[0].lists[0];
    assert_eq!(songs.entries.len(), 5, "the kept songs stay");
}

/// A source's page: its first page afresh (as Browse page 0, answered with
/// the Refresh's id), then Refreshed; its later pages browse on from there.
#[test]
fn a_source_page_refreshes_its_first_page() {
    let knobs = knobs(250);
    let (env, server) = paged_env(&knobs, 20);
    let browse = |page: u32| Command::Browse {
        plugin: CATALOG.into(),
        node: Some("pl".into()),
        page,
    };
    env.run(browse(0), |e| matches!(e, Event::BrowsePage(_)));
    env.run(browse(1), |e| matches!(e, Event::BrowsePage(_)));
    let asked = server.count("/browse");
    let id = env.core.send(Command::Refresh {
        page: RefreshPage::Source {
            plugin: CATALOG.into(),
            node: Some("pl".into()),
            item_kind: Some(ItemKind::Playlist),
        },
    });
    let events = wait_for(
        &env.events,
        Duration::from_secs(30),
        |e| matches!(e, Event::Refreshed { request, .. } if *request == id),
    );
    let page = events
        .iter()
        .find_map(|e| match e {
            Event::BrowsePage(p) if p.request == id => Some(p.clone()),
            _ => None,
        })
        .expect("the first page, with the Refresh's id");
    assert_eq!((page.items.len(), page.next_page), (100, Some(1)));
    assert_eq!(page.items[0].title, "Song 0");
    assert!(matches!(
        events.last(),
        Some(Event::Refreshed { error: None, .. })
    ));
    let requests = server.with_path("/browse");
    assert_eq!(requests.len(), asked + 1);
    let last = requests.last().unwrap();
    assert_eq!(
        (last.query("cursor").as_deref(), last.query("kind").as_deref()),
        (Some(""), Some("playlist"))
    );
    // Page 1 again, without catching up from the start.
    env.run(
        browse(1),
        |e| matches!(e, Event::BrowsePage(p) if p.items.len() == 100),
    );
    assert_eq!(server.count("/browse"), asked + 2);
    // The source's top level.
    let id = env.core.send(Command::Refresh {
        page: RefreshPage::Source {
            plugin: CATALOG.into(),
            node: None,
            item_kind: None,
        },
    });
    let events = wait_for(
        &env.events,
        Duration::from_secs(30),
        |e| matches!(e, Event::Refreshed { request, .. } if *request == id),
    );
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::BrowsePage(p) if p.request == id && p.items[0].title == "Picks"))
    );
}

/// The Discover page's Refresh shows no kept page: the fresh one comes, once,
/// even when it is the same; a refresh that fails keeps the shelves shown
/// last, with the error.
#[test]
fn discover_refresh_fetches_the_page_afresh() {
    let knobs = knobs(5);
    let (env, server) = paged_env(&knobs, 20);
    let titles = |page: &jf_core::DiscoverPage| -> Vec<String> {
        page.shelves
            .iter()
            .flat_map(|s| s.items.iter().map(|i| i.title.clone()))
            .collect()
    };
    let pages = |events: &[Event], id: CommandId| -> Vec<Arc<jf_core::DiscoverPage>> {
        events
            .iter()
            .filter_map(|e| match e {
                Event::Discover(p) if p.request == id => Some(p.clone()),
                _ => None,
            })
            .collect()
    };
    env.run(
        Command::Discover {
            source: CATALOG.into(),
        },
        |e| matches!(e, Event::Discover(_)),
    );
    // Held: a Discover would show the kept page at once; the Refresh waits.
    knobs.hold.store(true, Ordering::SeqCst);
    knobs.n.store(2, Ordering::SeqCst);
    let refresh = || Command::Refresh {
        page: RefreshPage::Discover {
            source: CATALOG.into(),
        },
    };
    let id = env.core.send(refresh());
    std::thread::sleep(Duration::from_millis(400));
    let early: Vec<Event> = env.events.try_iter().collect();
    assert!(pages(&early, id).is_empty(), "no kept page first: {early:?}");
    knobs.hold.store(false, Ordering::SeqCst);
    let events = wait_for(
        &env.events,
        Duration::from_secs(30),
        |e| matches!(e, Event::Refreshed { request, .. } if *request == id),
    );
    let shown = pages(&events, id);
    assert_eq!(shown.len(), 1);
    assert_eq!(titles(&shown[0]), ["Album 2"]);
    assert!(matches!(
        events.last(),
        Some(Event::Refreshed { error: None, .. })
    ));
    // The same page again: still sent, once.
    let id = env.core.send(refresh());
    let events = wait_for(
        &env.events,
        Duration::from_secs(30),
        |e| matches!(e, Event::Refreshed { request, .. } if *request == id),
    );
    assert_eq!(pages(&events, id).len(), 1);
    // The source gone: the shelves shown last, with the error.
    drop(server);
    let id = env.core.send(refresh());
    let events = wait_for(
        &env.events,
        Duration::from_secs(60),
        |e| matches!(e, Event::Refreshed { request, .. } if *request == id),
    );
    let shown = pages(&events, id);
    assert_eq!(shown.len(), 1);
    assert_eq!(titles(&shown[0]), ["Album 2"]);
    assert!(shown[0].error.is_some());
    assert!(matches!(
        events.last(),
        Some(Event::Refreshed { error: Some(_), .. })
    ));
    // The library's page: answered, then Refreshed.
    let id = env.core.send(Command::Refresh {
        page: RefreshPage::Discover {
            source: "library".into(),
        },
    });
    let events = wait_for(
        &env.events,
        Duration::from_secs(10),
        |e| matches!(e, Event::Refreshed { request, .. } if *request == id),
    );
    assert_eq!(pages(&events, id).len(), 1);
}

/// Search results' Refresh shows none of the answers kept for a minute: every
/// source is asked afresh, then Refreshed.
#[test]
fn search_refresh_asks_every_source_afresh() {
    let knobs = knobs(5);
    let (env, server) = paged_env(&knobs, 20);
    let scope = || SearchScope::Plugin { id: CATALOG.into() };
    let id = env.core.send(Command::Search {
        query: "hit".into(),
        scope: scope(),
    });
    wait_for(
        &env.events,
        Duration::from_secs(30),
        |e| matches!(e, Event::SearchResults(u) if u.request == id && u.done),
    );
    let asked = server.count("/search");
    knobs.hold.store(true, Ordering::SeqCst);
    knobs.n.store(2, Ordering::SeqCst);
    let id = env.core.send(Command::Refresh {
        page: RefreshPage::Search {
            query: "hit".into(),
            scope: scope(),
        },
    });
    std::thread::sleep(Duration::from_millis(500));
    let early: Vec<Event> = env.events.try_iter().collect();
    assert!(
        !early
            .iter()
            .any(|e| matches!(e, Event::SearchResults(u) if u.request == id && !u.items.is_empty())),
        "the kept answers are not shown: {early:?}"
    );
    knobs.hold.store(false, Ordering::SeqCst);
    let events = wait_for(
        &env.events,
        Duration::from_secs(30),
        |e| matches!(e, Event::Refreshed { request, .. } if *request == id),
    );
    let done = events
        .iter()
        .find_map(|e| match e {
            Event::SearchResults(u) if u.request == id && u.done => Some(u.clone()),
            _ => None,
        })
        .expect("the search's last update, before Refreshed");
    assert_eq!(done.items[0].title, "Hit 2");
    assert!(server.count("/search") >= asked + 4, "every kind asked again");
    // A search of nothing from the sources ends at once.
    let id = env.core.send(Command::Refresh {
        page: RefreshPage::Search {
            query: "hit".into(),
            scope: SearchScope::Library,
        },
    });
    wait_for(
        &env.events,
        Duration::from_secs(10),
        |e| matches!(e, Event::Refreshed { request, error: None } if *request == id),
    );
}

/// For You's Refresh asks every source again, however new its shelf, and
/// remakes Because You Played; it ends once nothing is loading.
#[test]
fn for_you_refresh_reloads_every_shelf() {
    let env = Env::new();
    env.install("spin", &spin_manifest(), SPIN, true, None);
    let ready = |e: &Event| {
        matches!(e, Event::ForYou(p) if p.sources.first().is_some_and(|s| !s.loading && !s.items.is_empty())
            && !p.because_loading)
    };
    let events = env.run(Command::RefreshForYou { plugin: None }, ready);
    let first = events
        .iter()
        .rev()
        .find_map(|e| match e {
            Event::ForYou(p) => p.sources[0].refreshed_at_ms,
            _ => None,
        })
        .unwrap();
    // New: the page asks nothing again.
    let events = env.run(Command::RefreshForYou { plugin: None }, |e| {
        matches!(e, Event::ForYou(_))
    });
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::ForYou(p) if p.sources[0].loading))
    );
    std::thread::sleep(Duration::from_millis(20));
    // The Refresh asks all the same, and ends after the shelf came.
    let id = env.core.send(Command::Refresh {
        page: RefreshPage::ForYou,
    });
    let events = wait_for(
        &env.events,
        Duration::from_secs(30),
        |e| matches!(e, Event::Refreshed { request, .. } if *request == id),
    );
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::ForYou(p) if p.sources[0].loading && p.because_loading)),
        "every part loading"
    );
    let last = events
        .iter()
        .rev()
        .find_map(|e| match e {
            Event::ForYou(p) => Some(p.clone()),
            _ => None,
        })
        .unwrap();
    assert!(!last.sources[0].loading && !last.because_loading);
    assert!(last.sources[0].refreshed_at_ms.unwrap() > first);
    assert!(matches!(
        events.last(),
        Some(Event::Refreshed { error: None, .. })
    ));
    // Home on a phone shows For You: the same.
    let id = env.core.send(Command::Refresh {
        page: RefreshPage::Home { for_you: true },
    });
    let events = wait_for(
        &env.events,
        Duration::from_secs(30),
        |e| matches!(e, Event::Refreshed { request, .. } if *request == id),
    );
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::ForYou(p) if p.sources[0].loading))
    );
}
