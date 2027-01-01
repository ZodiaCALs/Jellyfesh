//! What a large library costs the core, through the API the apps call: starting, opening each
//! place, searching as one types, scanning, Next with a long queue, saving, resting, memory. The
//! library is invented (`measure/library.rs`): 50 000 songs, made once in memory (about 600 MB
//! at `/dev/shm/jf-perf`, or where `JF_PERF_DIR` says) and kept for the next run. It measures and checks nothing,
//! so it is not part of the normal run:
//!
//! ```text
//! CARGO_PROFILE_DEV_OPT_LEVEL=2 cargo test -p jf-ffi --test scale -- --ignored --nocapture
//! ```
//!
//! Each line has the processor time (the least of a few runs, where a step can be run again), the
//! time on the clock, and what was allocated. The processor time is what to compare: the clock's
//! depends on what else the machine does.

// A counting global allocator and the processor clock.
#![allow(unsafe_code)]

mod common;
mod measure;

use std::path::Path;
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use jf_ffi::*;
use measure::{Cost, cost, least, library};

/// Keeps every event, with the kind the C ABI names, and passes it on.
struct Ear {
    heard: Mutex<Vec<Event>>,
    tell: Mutex<mpsc::Sender<Event>>,
}

impl CoreListener for Ear {
    fn on_event(&self, event: Event) {
        self.heard.lock().unwrap().push(event.clone());
        let _ = self.tell.lock().unwrap().send(event);
    }
}

/// A running core and what it says.
struct Listening {
    core: Arc<JellyfeshCore>,
    ear: Arc<Ear>,
    events: mpsc::Receiver<Event>,
}

const PATIENCE: Duration = Duration::from_secs(60);

impl Listening {
    fn start(made: &library::Made, watch: bool) -> Listening {
        let core = JellyfeshCore::new(config(made, watch)).unwrap();
        let (tell, events) = mpsc::channel();
        let ear = Arc::new(Ear {
            heard: Mutex::default(),
            tell: Mutex::new(tell),
        });
        core.set_listener(Some(ear.clone()));
        Listening { core, ear, events }
    }

    /// Waits for the first event `wanted` takes, passing over the others.
    fn wait<T>(&self, what: &str, mut wanted: impl FnMut(&Event) -> Option<T>) -> T {
        let end = Instant::now() + PATIENCE;
        loop {
            let left = end.saturating_duration_since(Instant::now());
            match self.events.recv_timeout(left) {
                Ok(event) => {
                    if let Some(found) = wanted(&event) {
                        return found;
                    }
                }
                Err(_) => panic!("timed out waiting for {what}"),
            }
        }
    }

    /// Forgets what was said.
    fn forget(&self) {
        while self.events.try_recv().is_ok() {}
        self.ear.heard.lock().unwrap().clear();
    }

    /// What was said since [`Listening::forget`], by kind: how many, and their size as JSON (what
    /// the C ABI hands the Windows app).
    fn said(&self) -> String {
        let mut kinds: Vec<(String, usize, usize)> = Vec::new();
        for event in self.ear.heard.lock().unwrap().iter() {
            let json = serde_json::to_string(event).unwrap();
            let value: serde_json::Value = serde_json::from_str(&json).unwrap();
            let kind = value["type"].as_str().unwrap_or("?").to_owned();
            match kinds.iter_mut().find(|(name, ..)| *name == kind) {
                Some((_, count, bytes)) => {
                    *count += 1;
                    *bytes += json.len();
                }
                None => kinds.push((kind, 1, json.len())),
            }
        }
        let parts: Vec<String> = kinds
            .iter()
            .map(|(kind, count, bytes)| format!("{kind} x{count} {bytes} B"))
            .collect();
        parts.join(", ")
    }
}

fn config(made: &library::Made, watch: bool) -> CoreConfig {
    CoreConfig {
        data_dir: made.data.to_string_lossy().into_owned(),
        cache_dir: made.cache.to_string_lossy().into_owned(),
        output: OutputKind::Null { realtime: true },
        buffer_ms: 200,
        restore_session: true,
        persist_session: true,
        watch_folders: watch,
        resume_on_start: false,
        bundled_plugins: Vec::new(),
        distribution: Distribution::Source,
        downloads_dir: Some(made.data.join("downloads").to_string_lossy().into_owned()),
        device: None,
    }
}

fn say(what: &str, cost: Cost) {
    println!(
        "{what:<56} {:>9.3} ms {:>9.1} ms {:>8} {:>9}",
        cost.processor.as_secs_f64() * 1_000.0,
        cost.wall.as_secs_f64() * 1_000.0,
        cost.allocations,
        cost.bytes / 1_024
    );
}

fn heading(what: &str) {
    println!(
        "\n{what:<56} {:>12} {:>12} {:>8} {:>9}",
        "processor", "clock", "allocs", "KiB"
    );
}

fn page(sort: TrackSort, offset: u32) -> TrackQuery {
    TrackQuery {
        offset,
        limit: 200,
        sort,
        descending: false,
        album_id: None,
        artist_id: None,
    }
}

/// What the apps' Home asks.
fn home(core: &JellyfeshCore) {
    core.stats().unwrap();
    core.recently_added(200).unwrap();
    core.most_played(10).unwrap();
    core.recently_played(10).unwrap();
    core.favorites(0, 10).unwrap();
}

#[test]
#[ignore = "a measurement: run it with --ignored --nocapture"]
fn what_a_large_library_costs() {
    let made = library::made();
    let run = tempfile::Builder::new()
        .prefix("run-")
        .tempdir_in(library::folder())
        .unwrap();
    let made = library::copy(&made, run.path());

    heading("start");
    let (first, up) = cost(|| Listening::start(&made, true));
    say("the core is up", up);
    let (_, settled) = cost(|| std::thread::sleep(Duration::from_secs(3)));
    say("the 3 s after (watching the folders)", settled);
    say("a snapshot", least(20, || first.core.snapshot()));
    let rest = measure::resident_kib();

    let core = &first.core;
    let playlists = core.playlists().unwrap();
    let long = playlists.iter().max_by_key(|p| p.entry_count).unwrap().id;
    places(core, long);
    flings(core, long);
    search(&first);
    let tour = measure::resident_kib();
    listening(&first, long);
    covers(&first, run.path());
    everything(&first);
    let queue = measure::resident_kib();

    heading("rest");
    first.core.send(Command::Pause);
    std::thread::sleep(Duration::from_secs(2));
    first.forget();
    let before = measure::threads();
    let (_, resting) = cost(|| std::thread::sleep(Duration::from_secs(5)));
    say("5 s paused", resting);
    println!("  said: {}", first.said());
    for (id, thread) in measure::threads() {
        let earlier = before.get(&id).map_or(0, |t| t.switches);
        if thread.switches > earlier {
            println!("  {} woke {} times", thread.name, thread.switches - earlier);
        }
    }
    println!(
        "\nmemory (all, of files): {} / {} KiB at rest, {} / {} after a tour, {} / {} after playing",
        rest.0, rest.1, tour.0, tour.1, queue.0, queue.1
    );
    core.shutdown();
    drop(first);

    heading("start, with a queue of 50 000 to restore");
    let (again, up) = cost(|| Listening::start(&made, false));
    say("the core is up", up);
    scans(&again, run.path());
    again.core.shutdown();
}

fn places(core: &JellyfeshCore, long: i64) {
    heading("places (their first page)");
    say("Home", least(5, || home(core)));
    say("  of it: stats", least(5, || core.stats().unwrap()));
    for (name, sort, descending) in [
        ("Albums by title", AlbumSort::Title, false),
        ("Albums by artist", AlbumSort::Artist, false),
        ("Albums by year", AlbumSort::Year, true),
        ("Albums by date added", AlbumSort::Added, true),
    ] {
        say(
            name,
            least(5, || core.albums_sorted(sort, descending, 0, 200).unwrap()),
        );
    }
    say("Artists", least(5, || core.artists(0, 200).unwrap()));
    for (name, sort) in [
        ("Songs by artist", TrackSort::Artist),
        ("Songs by title", TrackSort::Title),
        ("Songs by date added", TrackSort::Added),
    ] {
        say(name, least(5, || core.tracks(page(sort, 0)).unwrap()));
    }
    say(
        "Songs by artist, from 40 000",
        least(5, || core.tracks(page(TrackSort::Artist, 40_000)).unwrap()),
    );
    say("Playlists", least(5, || core.playlists().unwrap()));
    say(
        "a playlist of 5 000: it and its first page",
        least(5, || {
            core.playlist(long).unwrap();
            core.playlist_entries(long, 0, 200).unwrap()
        }),
    );
    say("Favourites", least(5, || core.favorites(0, 200).unwrap()));
    let album = core.albums(3_000, 1).unwrap()[0].id;
    say("an album", least(5, || core.album_tracks(album).unwrap()));
    let artist = core
        .artists(0, 2_000)
        .unwrap()
        .into_iter()
        .max_by_key(|artist| artist.track_count)
        .unwrap();
    say(
        &format!("the artist with the most songs ({})", artist.track_count),
        least(5, || {
            core.artist_albums(artist.id).unwrap();
            core.tracks(TrackQuery {
                artist_id: Some(artist.id),
                ..page(TrackSort::Artist, 0)
            })
            .unwrap()
        }),
    );
}

/// A long list moving under a finger, as the apps ask for it: its pages as they come by, and each
/// row's heart. The pages are turned into JSON, which is how they cross to the Windows app.
fn flings(core: &JellyfeshCore, long: i64) {
    const PAGE: u32 = 100;
    heading("a list moves past, 100 rows a page, with what crosses");
    let mut crossed = 0;
    let mut pages = |what: &str, rows: u32, page: &dyn Fn(u32) -> String| {
        let cost = least(3, || {
            crossed = (0..rows).step_by(PAGE as usize).map(|at| page(at).len()).sum();
        });
        say(&format!("{what} ({} KB)", crossed / 1_000), cost);
    };
    let songs = |sort: TrackSort, offset: u32| {
        core.tracks(TrackQuery {
            limit: PAGE,
            ..page(sort, offset)
        })
        .unwrap()
    };
    let json = |value: &dyn erased::Json| value.json();
    pages("the first 10 000 Songs", 10_000, &|at| {
        json(&songs(TrackSort::Artist, at))
    });
    pages("the last 10 000", 10_000, &|at| {
        json(&songs(TrackSort::Artist, 40_000 + at))
    });
    pages("all 6 000 Albums by artist", 6_000, &|at| {
        json(&core.albums_sorted(AlbumSort::Artist, false, at, PAGE).unwrap())
    });
    pages("a playlist of 5 000", 5_000, &|at| {
        json(&core.playlist_entries(long, at, PAGE).unwrap())
    });
    let tracks: Vec<TrackRef> = (0..10_000)
        .step_by(PAGE as usize)
        .flat_map(|at| songs(TrackSort::Artist, at))
        .map(|track| TrackRef::Library { id: track.id })
        .collect();
    say(
        "the hearts of 10 000 Songs, one by one",
        least(3, || {
            for track in &tracks {
                core.is_favorite(track.clone()).unwrap();
            }
        }),
    );
}

/// Anything as the JSON the C ABI hands out.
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

fn search(heard: &Listening) {
    heading("search as one types");
    for text in [
        "m",
        "mo",
        "moo",
        "moon",
        "moon r",
        "moon river",
        "晴",
        "晴天",
        "zzz",
    ] {
        let step = least(3, || {
            let id = heard.core.send(Command::Search {
                query: text.into(),
                scope: SearchScope::Library,
            });
            heard.wait("the answer", |event| match event {
                Event::SearchResults { update } if update.request == id && update.done => Some(()),
                _ => None,
            });
        });
        say(&format!("“{text}”"), step);
    }
}

fn started(event: &Event) -> Option<u64> {
    match event {
        Event::NowPlaying { snapshot: Some(now) } => Some(now.uid),
        _ => None,
    }
}

fn listening(heard: &Listening, long: i64) {
    heading("listening, with a queue of 5 000");
    heard.forget();
    let (_, play) = cost(|| {
        heard.core.send(Command::PlayCollection {
            collection: Collection::Playlist { id: long },
            start: 0,
            shuffle: false,
        });
        heard.wait("the first song", started);
    });
    say("the playlist plays", play);
    std::thread::sleep(Duration::from_secs(3));
    heard.forget();
    let next = |wait: Duration| {
        cost(|| {
            heard.core.send(Command::Next);
            heard.wait("the next song", started);
            std::thread::sleep(wait);
        })
        .1
    };
    // The queue is saved a second after a change: these six come sooner than that.
    let six = |steps: Vec<Cost>| Cost {
        processor: steps.iter().map(|c| c.processor).sum::<Duration>() / 6,
        wall: steps.iter().map(|c| c.wall).sum::<Duration>() / 6,
        allocations: steps.iter().map(|c| c.allocations).sum::<u64>() / 6,
        bytes: steps.iter().map(|c| c.bytes).sum::<u64>() / 6,
    };
    say(
        "Next, six in a row (each)",
        six((0..6).map(|_| next(Duration::ZERO)).collect()),
    );
    println!("  said: {}", heard.said());
    std::thread::sleep(Duration::from_secs(3));
    heard.forget();
    say("Next, and the 2.5 s after it", next(Duration::from_millis(2_500)));
    println!("  said: {}", heard.said());
    let quiet = cost(|| std::thread::sleep(Duration::from_millis(2_500))).1;
    say("2.5 s of the song playing", quiet);
    let window = least(5, || heard.core.queue_window(0, 200).unwrap());
    say("the queue's first page", window);
}

/// Songs with a large cover, as people have them: the first song of an album, then its next.
fn covers(heard: &Listening, run: &Path) {
    heading("songs with a cover of 3 000 px");
    let mut tracks = Vec::new();
    for (n, album) in [(1, "One"), (2, "Two")] {
        let folder = run.join("covers").join(album);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("cover.jpg"), library::cover(3_000, n)).unwrap();
        for track in 1..=2 {
            let song = folder.join(format!("{track}.wav"));
            let tags = library::Tags {
                title: "A Song",
                artist: "Someone",
                album,
                album_artist: "Someone",
                track,
                year: 2020,
                genre: "Pop",
            };
            library::write_song(&song, &tags, 200);
            tracks.push(TrackRef::File {
                path: song.to_string_lossy().into_owned(),
            });
        }
    }
    let mut command = Command::PlayTracks { tracks, start: 0 };
    for what in [
        "the first song of an album, with its colours",
        "the next, of the same album",
        "the first of another",
        "the next, of the same",
    ] {
        // What is still said of the songs before.
        std::thread::sleep(Duration::from_secs(1));
        heard.forget();
        let (_, step) = cost(|| {
            heard.core.send(command);
            heard.wait("the song's colours", |event| {
                matches!(event, Event::Theme { .. }).then_some(())
            });
        });
        say(what, step);
        command = Command::Next;
    }
}

/// Shuffle on Songs: the whole library is the queue.
fn everything(heard: &Listening) {
    heading("listening to all songs, shuffled");
    let (_, play) = cost(|| {
        heard.core.send(Command::PlayCollection {
            collection: Collection::Songs {
                sort: TrackSort::Artist,
                descending: false,
            },
            start: 0,
            shuffle: true,
        });
        heard.wait("a song", started);
    });
    say("they play", play);
    let quiet = || std::thread::sleep(Duration::from_millis(2_500));
    say("the 2.5 s after it", cost(quiet).1);
    let next = least(3, || {
        heard.core.send(Command::Next);
        heard.wait("the next song", started);
        quiet();
    });
    say("Next, and the 2.5 s after it", next);
    let track = TrackRef::Library {
        id: heard.core.tracks(page(TrackSort::Title, 77)).unwrap()[0].id,
    };
    let mut favorite = true;
    let heart = least(5, || {
        heard.core.send(Command::SetFavorite {
            track: track.clone(),
            favorite,
        });
        favorite = !favorite;
        heard.wait("the heart", |event| {
            matches!(event, Event::Radio { .. }).then_some(())
        });
    });
    say("a heart", heart);
}

fn scans(heard: &Listening, run: &Path) {
    heading("scans");
    let scan = || {
        heard.core.send(Command::Rescan);
        heard.wait("the scan", |event| match event {
            Event::Scan {
                status: ScanStatus::Finished { report },
            } => Some(report.clone()),
            _ => None,
        })
    };
    let mut seen = 0;
    let unchanged = least(2, || seen = scan().unchanged);
    say(&format!("nothing new ({seen} songs)"), unchanged);
    let more = run.join("more");
    std::fs::create_dir_all(&more).unwrap();
    heard.core.send(Command::AddRoot {
        path: more.to_string_lossy().into_owned(),
    });
    heard.wait("the new folder", |event| {
        matches!(
            event,
            Event::Scan {
                status: ScanStatus::Finished { .. }
            }
        )
        .then_some(())
    });
    library::write_albums(&more, 100_001, 1_000, 120, 40);
    let mut added = 0;
    let (_, new) = cost(|| added = scan().added);
    say(&format!("{added} new songs"), new);
}
