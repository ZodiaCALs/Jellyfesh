//! AI Sorting in the page (`jf_web::ai_sorting`) mirrors the core's (`jf-core`, which does not
//! build for the browser). With the real AI Sorting plugin built from `plugins/ai-sorting`, the
//! core groups a playlist of tagged library songs with lyrics files by Language, Style and
//! Singer. The page's side then groups the same songs, read as the page reads them (their tags
//! with `jf-web-media`, their lyrics files with `jf_web::lyrics`), from the verdicts the core
//! remembered: it must find every one (the same fingerprints: the same title, artist, album,
//! genre, language and lyrics, and the same plugin build and settings) and make the same groups,
//! sort the playlist the same way and make the same playlists; with Cantonese turned off as
//! well, when both sort the Cantonese song as Chinese. What each facet needs and the refusals
//! must read the same too. Runs on the host only.

#![cfg(not(target_arch = "wasm32"))]

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use jf_core::{
    Collection, Command, Config, Core, Event, GroupBy, GroupName, Grouping, GroupingState, HostOptions,
    Limits, MemorySecretStore, OutputKind, ProConfig, SecretStore, TrackQuery, TrackRef, TrustList,
};
use jf_plugin_host::package::PackageBuilder;
use jf_plugin_host::trust::test_key_seed;
use jf_plugin_model::schema::SettingsSchema;
use jf_plugin_model::{Item, ItemKind, SortFacet, SortFacetPlan, SortNeed, SorterPlan};
use jf_web::ai_sorting::{self, AiSorting, LyricsText, PlanState, Sorter, Step};
use jf_web::collections::{Collections, LIBRARY, Saved};
use jf_web::library::{LibTrack, Library};
use serde_json::{Value, json};

const PLUGIN: &str = "org.jellyfesh.ai-sorting";

/// A song of the library: its file, tags and lyrics file.
struct Song {
    file: &'static str,
    title: Option<&'static str>,
    artist: Option<&'static str>,
    album: Option<&'static str>,
    genres: &'static [&'static str],
    language: Option<&'static str>,
    lyrics: &'static [&'static str],
}

const SONGS: [Song; 8] = [
    // A language tag and a genre.
    Song {
        file: "Rain.wav",
        title: Some("Rain"),
        artist: Some("Lin Yue"),
        album: Some("Sky"),
        genres: &["J-Pop"],
        language: Some("jpn"),
        lyrics: &[],
    },
    Song {
        file: "Voice.wav",
        title: Some("声"),
        artist: Some("Lin Yue"),
        album: Some("Sky"),
        genres: &[],
        language: None,
        lyrics: &["君の声が聞こえる夜に僕は歩いていく", "静かな夜に君を思い出す"],
    },
    // Cantonese, on its own by default; the same singer with a guest.
    Song {
        file: "Wait.wav",
        title: Some("等"),
        artist: Some("LIN YUE feat. Bo"),
        album: None,
        genres: &["Cantopop"],
        language: None,
        lyrics: &["我哋喺度等緊你，佢唔會嚟"],
    },
    // Two genres; a line repeated.
    Song {
        file: "Night.wav",
        title: Some("밤"),
        artist: Some("Bo"),
        album: None,
        genres: &["K-Pop", "Ballad"],
        language: None,
        lyrics: &["너를 기다리는 밤이 길어", "너를 기다리는 밤이 길어"],
    },
    // A genre as written.
    Song {
        file: "Ferry.wav",
        title: Some("Night Ferry"),
        artist: Some("Tidal Choir"),
        album: Some("Harbour"),
        genres: &["City Pop"],
        language: None,
        lyrics: &[
            "I ride the night ferry home",
            "the harbour lights are calling me",
            "and the water sings along",
        ],
    },
    // No vocals, by its title.
    Song {
        file: "Theme.wav",
        title: Some("Main Theme (Instrumental)"),
        artist: None,
        album: None,
        genres: &["Soundtrack"],
        language: None,
        lyrics: &[],
    },
    // Only a title: the singer's other songs decide.
    Song {
        file: "Live.wav",
        title: Some("Lin Yue Live"),
        artist: Some("Lin Yue"),
        album: None,
        genres: &[],
        language: None,
        lyrics: &[],
    },
    // No tags: its file name.
    Song {
        file: "untitled track.wav",
        title: None,
        artist: None,
        album: None,
        genres: &[],
        language: None,
        lyrics: &[],
    },
];

/// A folder of its own, removed afterwards.
struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Dir {
        let dir = std::env::temp_dir().join(format!("jf-web-ai-sorting-{}-{name}", std::process::id()));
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

/// The cargo target directory this test binary was built in.
fn target_dir() -> PathBuf {
    let exe = std::env::current_exe().expect("test executable path");
    // <target>/<profile>/deps/<test binary>
    exe.ancestors().nth(3).expect("target directory").to_path_buf()
}

fn plugin_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/ai-sorting")
}

/// The AI Sorting plugin as a component, built once per test binary (as the core's tests build
/// it).
fn component() -> Vec<u8> {
    static BUILT: OnceLock<Vec<u8>> = OnceLock::new();
    BUILT
        .get_or_init(|| {
            let target = target_dir();
            let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
            let status = std::process::Command::new(cargo)
                .current_dir(env!("CARGO_MANIFEST_DIR"))
                .args([
                    "build",
                    "--quiet",
                    "--target",
                    "wasm32-unknown-unknown",
                    "--package",
                    "jf-ai-sorting",
                    "--target-dir",
                ])
                .arg(&target)
                .env(
                    "CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS",
                    "--cfg getrandom_backend=\"custom\"",
                )
                .status()
                .expect("running cargo");
            assert!(
                status.success(),
                "building the AI Sorting plugin failed (it needs the wasm32-unknown-unknown target)"
            );
            let module = std::fs::read(target.join("wasm32-unknown-unknown/debug/jf_ai_sorting.wasm"))
                .expect("the plugin's module");
            wit_component::ComponentEncoder::default()
                .module(&module)
                .expect("the plugin's module")
                .validate(true)
                .encode()
                .expect("making a component of the plugin")
        })
        .clone()
}

/// A core in `dir` whose plugin host trusts the test key, with Pro Preview when `pro`.
struct Native {
    core: Core,
    next: Box<dyn Fn(Duration) -> Option<Event>>,
    dir: PathBuf,
}

impl Native {
    fn start(dir: &Path, pro: bool) -> Native {
        let mut c = Config::new(dir.join("data"), dir.join("cache"));
        c.output = OutputKind::WavFile {
            path: dir.join("out.wav"),
            realtime: false,
        };
        c.persist_session = false;
        c.restore_session = false;
        c.watch_folders = false;
        c.sources.secrets = Some(Arc::new(MemorySecretStore::new()) as Arc<dyn SecretStore>);
        c.sources.host = HostOptions {
            trust: TrustList::builtin().with_test_key(),
            limits: Limits {
                wall: Duration::from_secs(20),
                ..Limits::default()
            },
            ..HostOptions::default()
        };
        c.pro = ProConfig {
            preview: pro,
            keys: Vec::new(),
            codes_url: "http://127.0.0.1:9/pro-codes.json".into(),
            server_url: None,
            server_keys: Vec::new(),
            clock: jf_core::ProClock::system(),
        };
        c.update_url = "http://127.0.0.1:9/releases".into();
        let core = Core::start(c).unwrap();
        let events = core.subscribe();
        Native {
            core,
            next: Box::new(move |left| events.recv_timeout(left).ok()),
            dir: dir.to_owned(),
        }
    }

    /// Waits until `done` sees an event; fails on the command's failure.
    fn wait(&self, command: Option<jf_core::CommandId>, mut done: impl FnMut(&Event) -> bool) {
        let end = Instant::now() + Duration::from_secs(120);
        while let Some(left) = end.checked_duration_since(Instant::now()) {
            match (self.next)(left) {
                Some(Event::CommandFailed { id, error }) if Some(id) == command => {
                    panic!("command failed: {error}")
                }
                Some(event) if done(&event) => return,
                Some(_) => {}
                None => break,
            }
        }
        panic!("timed out");
    }

    fn run(&self, command: Command, done: impl FnMut(&Event) -> bool) {
        let id = self.core.send(command);
        self.wait(Some(id), done);
    }

    /// Sends a command that must fail; its error.
    fn fails(&self, command: Command) -> String {
        let id = self.core.send(command);
        let mut error = None;
        self.wait(None, |e| match e {
            Event::CommandFailed { id: failed, error: e } if *failed == id => {
                error = Some(e.clone());
                true
            }
            _ => false,
        });
        error.unwrap()
    }

    /// Packs the plugin with its manifest and settings, signs it with the test key and installs
    /// it.
    fn install(&self) {
        let read =
            |name: &str| std::fs::read(plugin_dir().join(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
        let package = PackageBuilder::new()
            .manifest(&String::from_utf8(read("manifest.toml")).unwrap())
            .wasm(component())
            .file("settings.schema.json", read("settings.schema.json"))
            .sign(test_key_seed())
            .build()
            .unwrap();
        let path = self.dir.join("ai-sorting.jfpkg");
        std::fs::write(&path, package).unwrap();
        self.run(
            Command::InstallPlugin { path },
            |e| matches!(e, Event::Sources(s) if s.plugins.iter().any(|p| p.id == PLUGIN)),
        );
        let end = Instant::now() + Duration::from_secs(20);
        while !self.core.snapshot().ai_sorting.available {
            assert!(Instant::now() < end, "AI Sorting found the plugin");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn facets(&self) -> Value {
        serde_json::to_value(&self.core.snapshot().ai_sorting.facets).unwrap()
    }

    /// Groups the playlist by `by`: the finished grouping.
    fn group(&self, playlist: i64, by: GroupBy) -> Arc<Grouping> {
        let before = self
            .core
            .snapshot()
            .ai_sorting
            .grouping
            .as_ref()
            .map_or(0, |g| g.id);
        let mut finished = None;
        self.run(
            Command::GroupSongs {
                collection: Collection::Playlist { id: playlist },
                by,
            },
            |e| match e {
                Event::AiSorting(a) => match a.grouping.clone().filter(|g| g.id > before) {
                    Some(g) if !matches!(g.state, GroupingState::Running { .. }) => {
                        finished = Some(g);
                        true
                    }
                    _ => false,
                },
                _ => false,
            },
        );
        let grouping = finished.unwrap();
        assert_eq!(grouping.state, GroupingState::Done, "{by:?}");
        grouping
    }

    /// The playlist's songs, by file name.
    fn entries(&self, playlist: i64, names: &HashMap<i64, String>) -> Vec<String> {
        self.core
            .playlist_entries(playlist, 0, 100)
            .unwrap()
            .into_iter()
            .map(|e| file_of(&e.row.track, names))
            .collect()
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

/// The songs' files in `music`, tagged, with their lyrics files beside them.
fn write_songs(music: &Path) {
    use lofty::config::WriteOptions;
    use lofty::file::TaggedFileExt;
    use lofty::tag::{Accessor, ItemKey, ItemValue, Tag, TagExt, TagItem};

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
        if let Some(title) = song.title {
            tag.set_title(title.into());
        }
        if let Some(artist) = song.artist {
            tag.set_artist(artist.into());
        }
        if let Some(album) = song.album {
            tag.set_album(album.into());
        }
        for genre in song.genres {
            tag.push(TagItem::new(ItemKey::Genre, ItemValue::Text((*genre).into())));
        }
        if let Some(language) = song.language {
            tag.insert_text(ItemKey::Language, language.into());
        }
        tag.save_to_path(&path, WriteOptions::default()).unwrap();
        if !song.lyrics.is_empty() {
            let lrc: String = song
                .lyrics
                .iter()
                .enumerate()
                .map(|(i, line)| format!("[00:{:02}.00]{line}\n", i + 1))
                .collect();
            std::fs::write(path.with_extension("lrc"), lrc).unwrap();
        }
    }
}

/// A song's file name, from the core's reference to it.
fn file_of(track: &TrackRef, names: &HashMap<i64, String>) -> String {
    match track {
        TrackRef::Library(id) => names[id].clone(),
        other => panic!("not a library song: {other:?}"),
    }
}

/// The page's library of the songs in `music` (folder 1), as the page reads their tags, and
/// their lyrics files.
fn web_library(music: &Path) -> (Library, HashMap<String, PathBuf>) {
    let mut tracks = Vec::new();
    let mut lyrics = HashMap::new();
    for song in &SONGS {
        let bytes = std::fs::read(music.join(song.file)).unwrap();
        let tags = serde_json::to_value(jf_web_media::tags::read(&bytes, song.file).unwrap()).unwrap();
        let key = format!("1/{}", song.file);
        let lrc = Path::new(song.file).with_extension("lrc");
        let lyrics_path = music
            .join(&lrc)
            .is_file()
            .then(|| lrc.to_string_lossy().into_owned());
        if let Some(path) = &lyrics_path {
            lyrics.insert(key.clone(), music.join(path));
        }
        // As `library.svelte.ts` keeps a file it read.
        let track: LibTrack = serde_json::from_value(json!({
            "key": key,
            "folder": 1,
            "path": song.file,
            "title": tags["title"].as_str().map(str::trim).filter(|t| !t.is_empty()),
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
            "lyrics_path": lyrics_path,
            "size": bytes.len() as f64,
            "modified_ms": 0.0,
            "added_ms": 0.0,
            "genre": tags["genre"],
            "language": tags["language"],
        }))
        .unwrap();
        tracks.push(track);
    }
    let mut library = Library::new();
    library.load(tracks);
    (library, lyrics)
}

/// A library song as the page saves it in a playlist.
fn saved(library: &Library, song: &Song) -> Saved {
    let track = library.track(&format!("1/{}", song.file)).unwrap();
    Saved {
        plugin: LIBRARY.into(),
        item: Item {
            id: track.key.clone(),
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
        },
    }
}

/// The plugin as the page has it in the browser: its version, its settings with the defaults
/// filled in, and its plan with no text model (Mood unavailable).
fn sorter() -> Sorter {
    sorter_with(None)
}

/// The same with `stored` settings, fitted to the schema as the page fits them. The page gets the
/// schema from the package's reader (`core/jf-web/sandbox`) without the setting that names the text
/// model, as no model runs in the browser; the core leaves it out of what it remembers a verdict
/// under, so the two are the same.
fn sorter_with(stored: Option<Value>) -> Sorter {
    let manifest = jf_plugin_model::manifest::parse(
        &std::fs::read_to_string(plugin_dir().join("manifest.toml")).unwrap(),
    )
    .unwrap();
    let api_version = manifest.api_version.to_string();
    let profile = jf_web::sources::profile(Some(&api_version));
    let text = std::fs::read_to_string(plugin_dir().join("settings.schema.json")).unwrap();
    let schema = SettingsSchema::parse_with(&text, profile).unwrap();
    let schema: Value = serde_json::from_str(schema.form_text()).unwrap();
    let settings = jf_web::sources::effective_settings(&schema, stored.as_ref(), profile).unwrap();
    let facet = |facet, need| SortFacetPlan { facet, need };
    Sorter {
        plugin: PLUGIN.into(),
        version: manifest.version.to_string(),
        api_version,
        settings,
        plan: PlanState::Ready(SorterPlan {
            engine: "AI Sorting".into(),
            facets: vec![
                facet(SortFacet::Language, SortNeed::Nothing),
                facet(SortFacet::Style, SortNeed::Nothing),
                facet(
                    SortFacet::Mood,
                    SortNeed::Unavailable("there is no text model on this device".into()),
                ),
            ],
            lyrics: true,
        }),
    }
}

/// The core's remembered verdicts, a song's file standing for its key in the page's library.
fn remembered(native: &Path) -> Vec<u8> {
    let text =
        std::fs::read_to_string(native.join("data/ai-sorting/verdicts.json")).expect("the core's verdicts");
    let verdicts: serde_json::Map<String, Value> = serde_json::from_str(&text).unwrap();
    let rekeyed: serde_json::Map<String, Value> = verdicts
        .into_iter()
        .map(|(key, verdict)| {
            let (facet, identity) = key.split_once('\0').unwrap();
            let path = identity.strip_prefix("file\n").expect("a library song");
            let file = Path::new(path).file_name().unwrap().to_string_lossy();
            (format!("{facet}\0file\n1/{file}"), verdict)
        })
        .collect();
    serde_json::to_vec(&rekeyed).unwrap()
}

/// A group as both sides list it: its key, name, and songs (file, basis, confidence).
type Compared = (String, Option<String>, Vec<(String, Value, String)>);

fn native_groups(grouping: &Grouping, names: &HashMap<i64, String>) -> Vec<Compared> {
    grouping
        .groups
        .iter()
        .map(|g| {
            let songs = g
                .songs
                .iter()
                .map(|s| {
                    (
                        file_of(&s.track, names),
                        serde_json::to_value(s.basis).unwrap(),
                        format!("{:.3}", s.confidence),
                    )
                })
                .collect();
            (g.key.clone(), g.name.clone(), songs)
        })
        .collect()
}

fn web_groups(grouping: &ai_sorting::Grouping) -> Vec<Compared> {
    grouping
        .groups
        .iter()
        .map(|g| {
            let songs = g
                .songs
                .iter()
                .map(|s| {
                    (
                        s.song.item.id.trim_start_matches("1/").to_owned(),
                        serde_json::to_value(s.basis).unwrap(),
                        format!("{:.3}", s.confidence),
                    )
                })
                .collect();
            (g.key.clone(), g.name.clone(), songs)
        })
        .collect()
}

/// Runs the page's grouping with the plugin as `sorter` has it, reading lyrics as the page reads
/// lyrics files; every verdict must be one the core remembered.
fn web_group(
    sorting: &mut AiSorting,
    collections: &Collections,
    library: &Library,
    lyrics: &HashMap<String, PathBuf>,
    playlist: i64,
    by: ai_sorting::GroupBy,
    sorter: &Sorter,
) -> ai_sorting::Grouping {
    let songs = ai_sorting::playlist_songs(collections, library, playlist).unwrap();
    sorting
        .start(
            ai_sorting::Collection::Playlist { id: playlist },
            by,
            songs,
            Some(sorter),
            true,
            HashMap::new(),
            0,
        )
        .unwrap();
    loop {
        match sorting.step() {
            Step::Idle => break,
            Step::Lyrics { job, index, song } => {
                let own = lyrics.get(&song.item.id).map(|path| {
                    let bytes = std::fs::read(path).unwrap();
                    let name = path.file_name().unwrap().to_string_lossy();
                    let read = jf_web::lyrics::from_file(&bytes, &name).unwrap();
                    // Handed over as the page has it, in JSON.
                    serde_json::from_str::<LyricsText>(&serde_json::to_string(&read).unwrap()).unwrap()
                });
                sorting.lyrics(job, index, own, None);
            }
            Step::Classify { songs, .. } => {
                panic!("asked about songs the core remembered ({by:?}): {songs:#?}")
            }
        }
    }
    sorting.grouping().cloned().unwrap()
}

#[test]
fn the_page_groups_as_the_core_groups() {
    let dir = Dir::new("same");
    let music = dir.0.join("music");
    write_songs(&music);
    let native = Native::start(&dir.0.join("core"), true);

    // Nothing to group with before the plugin is installed.
    assert_eq!(
        native.facets(),
        serde_json::to_value(ai_sorting::facets(None, true)).unwrap()
    );
    native.install();
    // Language, Singer and Style need nothing more (Mood needs the text model the core offers to
    // download, and the page has none to offer).
    let without_mood = |facets: Value| -> Value {
        facets
            .as_array()
            .unwrap()
            .iter()
            .filter(|f| f["by"] != "Mood")
            .cloned()
            .collect()
    };
    assert_eq!(
        without_mood(native.facets()),
        without_mood(serde_json::to_value(ai_sorting::facets(Some(&sorter()), true)).unwrap())
    );

    native.run(Command::AddRoot { path: music.clone() }, |e| {
        matches!(e, Event::Scan(jf_core::ScanStatus::Finished(_)))
    });
    let tracks = native
        .core
        .tracks(&TrackQuery {
            limit: 100,
            ..TrackQuery::default()
        })
        .unwrap();
    assert_eq!(tracks.len(), SONGS.len());
    let names: HashMap<i64, String> = tracks
        .iter()
        .map(|t| (t.id, t.path.file_name().unwrap().to_string_lossy().into_owned()))
        .collect();
    let by_file: HashMap<&str, i64> = names.iter().map(|(id, name)| (name.as_str(), *id)).collect();
    let request = native.core.send(Command::CreatePlaylist {
        name: "Mix".into(),
        tracks: SONGS.iter().map(|s| TrackRef::Library(by_file[s.file])).collect(),
    });
    let mut playlist = None;
    native.wait(Some(request), |e| match e {
        Event::PlaylistCreated { request: r, id } if *r == request => {
            playlist = Some(*id);
            true
        }
        _ => false,
    });
    let playlist = playlist.unwrap();

    // The page's side: the same songs in a playlist of its own.
    let (library, lyrics) = web_library(&music);
    let mut collections = Collections::new();
    let mine = collections.create_playlist("Mix", 1).unwrap();
    collections
        .add_to_playlist(mine, SONGS.iter().map(|s| saved(&library, s)).collect(), None, 1)
        .unwrap();

    // Nothing finished yet.
    let sorting = AiSorting::new();
    assert_eq!(
        native.fails(Command::SortPlaylistByGroups { id: playlist }),
        sorting
            .sort_playlist(&mut collections, mine, true, 2)
            .unwrap_err()
    );
    assert_eq!(
        native.fails(Command::MakeGroupPlaylists { names: Vec::new() }),
        sorting
            .make_playlists(&mut collections, &[], true, 2)
            .unwrap_err()
    );

    let language = native.group(playlist, GroupBy::Language);
    let style = native.group(playlist, GroupBy::Style);
    let singer = native.group(playlist, GroupBy::Singer);

    let mut sorting = AiSorting::with_cache(&remembered(&native.dir));
    for (grouping, by) in [
        (&language, ai_sorting::GroupBy::Language),
        (&style, ai_sorting::GroupBy::Style),
        (&singer, ai_sorting::GroupBy::Singer),
    ] {
        let ours = web_group(&mut sorting, &collections, &library, &lyrics, mine, by, &sorter());
        assert_eq!(web_groups(&ours), native_groups(grouping, &names), "{by:?}");
        assert_eq!(
            (ours.can_sort_playlist, ours.can_make_playlists),
            (grouping.can_sort_playlist, grouping.can_make_playlists)
        );
    }
    // What the songs were grouped into, so the comparison covers each way a song is placed.
    let keys = |g: &Grouping| g.groups.iter().map(|g| g.key.clone()).collect::<Vec<_>>();
    for key in ["ja", "yue", "ko", "en", "zxx", "und"] {
        assert!(
            keys(&language).iter().any(|k| k == key),
            "{key}: {:?}",
            keys(&language)
        );
    }
    assert!(
        language
            .groups
            .iter()
            .flat_map(|g| &g.songs)
            .any(|s| s.basis == jf_core::GroupBasis::Artist),
        "a song follows its singer"
    );
    assert!(keys(&style).iter().any(|k| k == "und"), "{:?}", keys(&style));
    assert!(keys(&style).len() > 2, "{:?}", keys(&style));
    assert_eq!(keys(&singer).last().map(String::as_str), Some(""));

    // Sort Playlist and Make a Playlist for Each Group, by the last grouping (Singer).
    native.core.send(Command::SortPlaylistByGroups { id: playlist });
    sorting.sort_playlist(&mut collections, mine, true, 3).unwrap();
    let ours: Vec<String> = collections
        .entries(mine, 0, 100)
        .into_iter()
        .map(|e| e.item.id.trim_start_matches("1/").to_owned())
        .collect();
    let end = Instant::now() + Duration::from_secs(10);
    while native.entries(playlist, &names) != ours {
        assert!(
            Instant::now() < end,
            "{:?} != {ours:?}",
            native.entries(playlist, &names)
        );
        std::thread::sleep(Duration::from_millis(20));
    }

    let group_names: Vec<GroupName> = singer
        .groups
        .iter()
        .map(|g| GroupName {
            group: g.key.clone(),
            name: format!("Mix – {}", g.name.as_deref().unwrap_or("Unknown Singer")),
        })
        .collect();
    let request = native.core.send(Command::MakeGroupPlaylists {
        names: group_names.clone(),
    });
    let mut made = Vec::new();
    native.wait(Some(request), |e| {
        if let Event::PlaylistCreated { request: r, id } = e
            && *r == request
        {
            made.push(*id);
        }
        made.len() == singer.groups.len()
    });
    let web_names: Vec<ai_sorting::GroupName> =
        serde_json::from_value(serde_json::to_value(&group_names).unwrap()).unwrap();
    let ours = sorting
        .make_playlists(&mut collections, &web_names, true, 4)
        .unwrap();
    let native_made: Vec<(String, Vec<String>)> = made
        .iter()
        .map(|id| {
            (
                native.core.playlist(*id).unwrap().unwrap().name,
                native.entries(*id, &names),
            )
        })
        .collect();
    let web_made: Vec<(String, Vec<String>)> = ours
        .iter()
        .map(|id| {
            (
                collections.playlist(*id).unwrap().name,
                collections
                    .entries(*id, 0, 100)
                    .into_iter()
                    .map(|e| e.item.id.trim_start_matches("1/").to_owned())
                    .collect(),
            )
        })
        .collect();
    assert_eq!(web_made, native_made);

    // Cantonese off: the setting is part of what verdicts are remembered under, so the core sorts
    // the Cantonese song again, now as Chinese, and the page, with the same settings, finds that
    // verdict and makes the same groups.
    native.run(
        Command::SetPluginSettings {
            id: PLUGIN.into(),
            settings_json: json!({ "cantonese": false }).to_string(),
        },
        |e| {
            matches!(e, Event::Sources(s) if s.plugins.iter().any(|p| p.id == PLUGIN
                && p.settings_json.contains(r#""cantonese":false"#)))
        },
    );
    let chinese = native.group(playlist, GroupBy::Language);
    assert!(!keys(&chinese).iter().any(|k| k == "yue"), "{:?}", keys(&chinese));
    let wait = |g: &Grouping| {
        g.groups
            .iter()
            .find(|g| g.songs.iter().any(|s| file_of(&s.track, &names) == "Wait.wav"))
            .map(|g| g.key.clone())
    };
    assert_eq!(wait(&chinese).as_deref(), Some("zh"));
    let mut sorting = AiSorting::with_cache(&remembered(&native.dir));
    let off = sorter_with(Some(json!({ "cantonese": false })));
    let ours = web_group(
        &mut sorting,
        &collections,
        &library,
        &lyrics,
        mine,
        ai_sorting::GroupBy::Language,
        &off,
    );
    assert_eq!(web_groups(&ours), native_groups(&chinese, &names));
    native.core.shutdown();
}

#[test]
fn without_pro_both_refuse_alike() {
    let dir = Dir::new("pro");
    let native = Native::start(&dir.0, false);
    native.install();
    let sorter = sorter();
    // Every facet shows the Pro sheet.
    assert_eq!(
        native.facets(),
        serde_json::to_value(ai_sorting::facets(Some(&sorter), false)).unwrap()
    );
    let mut sorting = AiSorting::new();
    let mut collections = Collections::new();
    let mine = collections.create_playlist("Mix", 1).unwrap();
    for by in [GroupBy::Language, GroupBy::Mood] {
        let web_by: ai_sorting::GroupBy = serde_json::from_value(serde_json::to_value(by).unwrap()).unwrap();
        assert_eq!(
            native.fails(Command::GroupSongs {
                collection: Collection::Playlist { id: 1 },
                by,
            }),
            sorting
                .start(
                    ai_sorting::Collection::Playlist { id: mine },
                    web_by,
                    Vec::new(),
                    Some(&sorter),
                    false,
                    HashMap::new(),
                    0,
                )
                .unwrap_err()
        );
    }
    assert_eq!(
        native.fails(Command::SortPlaylistByGroups { id: 1 }),
        sorting
            .sort_playlist(&mut collections, mine, false, 2)
            .unwrap_err()
    );
    assert_eq!(
        native.fails(Command::MakeGroupPlaylists { names: Vec::new() }),
        sorting
            .make_playlists(&mut collections, &[], false, 2)
            .unwrap_err()
    );
    native.core.shutdown();
}
