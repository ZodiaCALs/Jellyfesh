//! Radio in the page (`jf_web::radio`) plays as the core's Radio plays (ADR-0035). Both use
//! `jf_radio`'s station; this checks what each feeds it. The core starts Radio over a library of
//! tagged files marked favourite, in an order, with its station's seed fixed; the page builds its
//! seeds from the same files read as it reads them and the same favourites, answers the library's
//! asks from its own library, and starts a station with the same seed. The first song and the
//! first refill must be the same songs in the same order. Runs on the host only.

#![cfg(not(target_arch = "wasm32"))]

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use jf_core::{Command, Config, Core, Event, OutputKind, ScanStatus, TrackRef};
use jf_plugin_model::{Item, ItemKind};
use jf_web::collections::{Collections, LIBRARY, Saved};
use jf_web::library::{LibTrack, Library};
use jf_web::radio::{self, WebRadio};
use jf_web::source_library::SourceLibraries;
use serde_json::json;

const SEED: u64 = 0x5eed_1234_abcd_0001;

/// A song of the library: its file and tags.
struct Song {
    file: &'static str,
    title: &'static str,
    artist: &'static str,
    genre: Option<&'static str>,
}

const SONGS: [Song; 9] = [
    Song {
        file: "01.wav",
        title: "Harbour",
        artist: "Lin Yue",
        genre: Some("Dream Pop"),
    },
    Song {
        file: "02.wav",
        title: "Lantern",
        artist: "Lin Yue",
        genre: None,
    },
    Song {
        file: "03.wav",
        title: "Tide",
        artist: "Bo",
        genre: Some("Dream Pop"),
    },
    Song {
        file: "04.wav",
        title: "Ferry",
        artist: "Bo",
        genre: Some("Jazz"),
    },
    Song {
        file: "05.wav",
        title: "Signal",
        artist: "Cassette Lake",
        genre: Some("Shoegaze"),
    },
    Song {
        file: "06.wav",
        title: "Static",
        artist: "Cassette Lake",
        genre: Some("Shoegaze; Dream Pop"),
    },
    Song {
        file: "07.wav",
        title: "Rewind",
        artist: "Northern Lights",
        genre: Some("Jazz"),
    },
    Song {
        file: "08.wav",
        title: "Glacier",
        artist: "Northern Lights",
        genre: None,
    },
    Song {
        file: "09.wav",
        title: "Aurora",
        artist: "Lin Yue",
        genre: Some("Ambient"),
    },
];

/// The songs marked favourite, in this order (the newest last).
const LIKED: [&str; 4] = ["03.wav", "06.wav", "01.wav", "08.wav"];

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Dir {
        let dir = std::env::temp_dir().join(format!("jf-web-radio-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Dir(dir)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A 0.2 s mono 8 kHz silent WAV.
fn silent_wav() -> Vec<u8> {
    let data_len = 3200u32;
    let mut wav = Vec::new();
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(4 + (8 + 16) + (8 + data_len)).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&8000u32.to_le_bytes());
    wav.extend_from_slice(&16000u32.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_len.to_le_bytes());
    wav.extend(std::iter::repeat_n(0u8, data_len as usize));
    wav
}

fn write_songs(music: &Path) {
    use lofty::config::WriteOptions;
    use lofty::file::TaggedFileExt;
    use lofty::tag::{Accessor, Tag, TagExt};

    std::fs::create_dir_all(music).unwrap();
    for song in &SONGS {
        let path = music.join(song.file);
        std::fs::write(&path, silent_wav()).unwrap();
        let mut file = lofty::read_from_path(&path).unwrap();
        let kind = file.primary_tag_type();
        if file.tag(kind).is_none() {
            file.insert_tag(Tag::new(kind));
        }
        let tag = file.tag_mut(kind).unwrap();
        tag.set_title(song.title.into());
        tag.set_artist(song.artist.into());
        tag.set_album("Radio Test".into());
        if let Some(genre) = song.genre {
            tag.set_genre(genre.into());
        }
        tag.save_to_path(&path, WriteOptions::default()).unwrap();
    }
}

/// The page's library of the songs (folder 1), as the page reads their tags.
fn web_library(music: &Path) -> Library {
    let tracks = SONGS
        .iter()
        .map(|song| {
            let bytes = std::fs::read(music.join(song.file)).unwrap();
            let tags = serde_json::to_value(jf_web_media::tags::read(&bytes, song.file).unwrap()).unwrap();
            serde_json::from_value::<LibTrack>(json!({
                "key": format!("1/{}", song.file),
                "folder": 1,
                "path": song.file,
                "title": tags["title"],
                "artist": tags["artist"],
                "artist_values": tags["artist_values"],
                "explicit_artists": tags["explicit_artists"],
                "album": tags["album"],
                "album_artist": tags["album_artist"],
                "year": tags["year"],
                "track_no": tags["track_no"],
                "disc_no": tags["disc_no"],
                "duration_ms": tags["duration_ms"],
                "replaygain": tags["replaygain"],
                "artwork": null,
                "lyrics_path": null,
                "size": bytes.len() as f64,
                "modified_ms": 0.0,
                "added_ms": 0.0,
                "genre": tags["genre"],
                "language": tags["language"],
            }))
            .unwrap()
        })
        .collect();
    let mut library = Library::new();
    library.load(tracks);
    library
}

/// The title of the song a queue entry plays, in the core.
fn core_title(core: &Core, track: &TrackRef) -> String {
    match track {
        TrackRef::Library(id) => core.track(*id).unwrap().unwrap().title,
        other => panic!("not a library song: {other:?}"),
    }
}

/// What the core queues when Radio starts: the first song and the first refill's.
fn core_radio(dir: &Path) -> Vec<String> {
    let mut c = Config::new(dir.join("data"), dir.join("cache"));
    c.output = OutputKind::Null { realtime: true };
    c.persist_session = false;
    c.restore_session = false;
    c.watch_folders = false;
    c.radio_seed = Some(SEED);
    c.update_url = "http://127.0.0.1:9/releases".into();
    let core = Core::start(c).unwrap();
    let events = core.subscribe();
    let wait = |done: &mut dyn FnMut(&Event) -> bool| {
        let end = Instant::now() + Duration::from_secs(60);
        while let Some(left) = end.checked_duration_since(Instant::now()) {
            match events.recv_timeout(left) {
                Ok(Event::CommandFailed { error, .. }) => panic!("command failed: {error}"),
                Ok(event) if done(&event) => return,
                Ok(_) => {}
                Err(_) => break,
            }
        }
        panic!("timed out");
    };
    core.send(Command::AddRoot {
        path: dir.join("music"),
    });
    wait(&mut |e| matches!(e, Event::Scan(ScanStatus::Finished(r)) if r.added == SONGS.len() as u64));
    let tracks = core.tracks(&jf_core::TrackQuery::default()).unwrap();
    for file in LIKED {
        let title = SONGS.iter().find(|s| s.file == file).unwrap().title;
        let id = tracks.iter().find(|t| t.title == title).unwrap().id;
        core.send(Command::SetFavorite {
            track: TrackRef::Library(id),
            favorite: true,
        });
        // Each a moment after the last, so the favourites keep their order.
        std::thread::sleep(Duration::from_millis(5));
    }
    let end = Instant::now() + Duration::from_secs(10);
    while core.favorites(0, 100).unwrap().len() < LIKED.len() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(10));
    }
    core.send(Command::StartRadio);
    wait(&mut |e| matches!(e, Event::Radio(r) if r.on));
    // The first refill comes with the start: the library answers at once.
    let queue = core.queue_window(0, 100);
    core.send(Command::Pause);
    let titles = queue.iter().map(|i| core_title(&core, &i.track)).collect();
    core.shutdown();
    titles
}

/// What the page queues when Radio starts, from the same files and favourites.
fn web_radio(music: &Path) -> Vec<String> {
    let library = web_library(music);
    let mut collections = Collections::new();
    for (n, file) in LIKED.iter().enumerate() {
        let key = format!("1/{file}");
        let track = library.track(&key).unwrap();
        let item = Item {
            id: key.clone(),
            kind: ItemKind::Track,
            title: track.shown_title(),
            artist: track.artist.clone(),
            album: track.album.clone(),
            album_id: None,
            artist_id: None,
            duration_ms: None,
            track_number: None,
            disc_number: None,
            year: None,
            child_count: None,
            isrc: None,
            artwork: None,
            explicit: false,
            playable: true,
            unplayable: None,
        };
        collections
            .set_favorite(
                Saved {
                    plugin: LIBRARY.into(),
                    item,
                },
                true,
                1_000 + n as i64,
            )
            .unwrap();
    }
    let seeds = radio::seeds(&collections, &library, &SourceLibraries::default(), &[]);
    let ctx = jf_radio::Context {
        now_ms: 1_000_000,
        online: true,
        suggest: Vec::new(),
        browse: Vec::new(),
        explore: jf_radio::Explore::default(),
    };
    let mut station = WebRadio::new(SEED);
    let first = station.start(&seeds, &ctx).unwrap();
    let asks = station.asks(seeds, jf_radio::refill(0, false, false), &ctx, &library);
    assert!(asks.is_empty(), "only the library is asked");
    let picks = station.pick(Vec::new(), &ctx);
    std::iter::once(first).chain(picks).map(|s| s.title).collect()
}

#[test]
fn radio_starts_with_the_same_songs_in_the_page_as_in_the_core() {
    let dir = Dir::new("same");
    write_songs(&dir.0.join("music"));
    let core = core_radio(&dir.0);
    let web = web_radio(&dir.0.join("music"));
    assert_eq!(
        core.len(),
        1 + jf_radio::AHEAD,
        "the first song and five more: {core:?}"
    );
    assert_eq!(web, core);
    let liked: Vec<&str> = LIKED
        .iter()
        .map(|f| SONGS.iter().find(|s| s.file == *f).unwrap().title)
        .collect();
    assert!(
        liked.contains(&core[0].as_str()),
        "Radio starts with a liked song"
    );
}

#[test]
fn the_page_leaves_out_what_the_core_leaves_out() {
    let dir = Dir::new("rules");
    write_songs(&dir.0.join("music"));
    let library = web_library(&dir.0.join("music"));
    // A library song like "Harbour" (Lin Yue, Dream Pop): Lin Yue's others and the Dream Pop
    // songs, never itself, each once, in key order.
    let titles: Vec<String> = radio::library_like(&library, "1/01.wav")
        .into_iter()
        .map(|s| s.title)
        .collect();
    assert_eq!(titles, ["Lantern", "Tide", "Static", "Aurora"]);
    // The genres split as the library splits them.
    for tag in ["Shoegaze; Dream Pop", "a/b|c,d", " Rock ;; rock ", ""] {
        assert_eq!(radio::genres(tag), jf_library::genres(tag), "{tag:?}");
    }
    // A source's liked songs never seed Radio when its terms forbid mixing.
    let mut lists = SourceLibraries::default();
    lists.cover(vec![
        serde_json::from_value(
            json!({ "plugin": "org.x.spotify", "name": "Spotify", "attribution": "spotify" }),
        )
        .unwrap(),
    ]);
    let rules: Vec<radio::SourceRules> = serde_json::from_value(json!([{
        "plugin": "org.x.spotify",
        "policy": { "unified_search": false, "mixed_queue": false, "library_storage": "None",
                    "metadata_ttl_secs": 3600, "lyrics_sync": false, "attribution": "spotify" },
        "mode": "Remote",
        "capabilities": ["Library"],
        "ready": true
    }]))
    .unwrap();
    assert!(radio::seeds(&Collections::new(), &library, &lists, &rules).is_empty());
}
