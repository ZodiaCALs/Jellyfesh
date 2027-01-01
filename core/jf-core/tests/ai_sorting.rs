//! AI Sorting through the core (ADR-0030), with the real AI Sorting plugin
//! built from `plugins/ai-sorting`: a Jellyfesh playlist grouped by language
//! (no model needed), sorted by its groups and made into a playlist for each
//! group; Mood, which needs the text model (a few invented bytes downloaded
//! from a local server and verified by their SHA-256 like the real file, read
//! by a stand-in that counts each mood's words); cancelling; Clear Sorting
//! Results; the refusals without Pro; and a change in the plugin's settings
//! (Cantonese), after which its remembered verdicts no longer count; and a
//! source whose terms keep its songs out of AI, whose songs are never sorted
//! (Not Sorted, ADR-0035). The songs are short generated tones named after
//! their titles, with their lyrics beside them.

mod common;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use common::*;
use jf_core::{
    AiSortingNeed, Collection, Command, Config, Event, GroupBasis, GroupBy, GroupName, Grouping,
    GroupingState, ModelNote, ProConfig, SourceTrack, TextModelStatus, TrackRef,
};
use jf_models::ModelStore;
use jf_plugin_host::package::PackageBuilder;
use jf_plugin_host::trust::test_key_seed;
use jf_plugin_host::{TextAccess, TextFailure};
use jf_text::{DEFAULT_MODEL, TextModelInfo};

const PLUGIN: &str = "org.jellyfesh.ai-sorting";

/// The invented model's bytes and their SHA-256.
const MODEL_BYTES: &[u8] = b"an invented text model for the AI Sorting core tests\n";
const MODEL_SHA256: &str = "a13bdd747c92b75d88d3d0a6b7c7fd8e41f07450ab90ed47b192f1d2a44f317a";

/// The default text model, and another of the tests', both made of the invented bytes.
static MODELS: [TextModelInfo; 2] = [
    model(
        DEFAULT_MODEL,
        "Granite Multilingual",
        "test-text-model.safetensors",
    ),
    model("another", "Another", "test-another.safetensors"),
];

const fn model(id: &'static str, name: &'static str, file: &'static str) -> TextModelInfo {
    TextModelInfo {
        id,
        name,
        file,
        release: "text-models-1",
        approx_bytes: MODEL_BYTES.len() as u64,
        sha256: Some(MODEL_SHA256),
        dimensions: 4,
        max_tokens: 256,
        note: ModelNote::Texts,
        memory_bytes: 50_000_000,
        languages: 12,
    }
}

/// Each mood's words, in the plugin's order: calm, upbeat, sad, romantic.
const MOODS: [&[&str]; 4] = [
    &["calm", "quiet", "peaceful", "安静", "静か"],
    &["dance", "party", "happy", "energy", "跳舞"],
    &["tears", "cry", "lonely", "sad", "泪", "涙"],
    &["love", "romantic", "爱", "好き", "사랑"],
];

/// A stand-in for the text model, as in the plugin's own tests: one
/// dimension per mood, counting the mood's words in the text.
#[derive(Default)]
struct Keywords {
    calls: AtomicUsize,
    /// The model of the last call.
    model: Mutex<String>,
    /// Holds each call until the grouping is cancelled.
    stall: AtomicBool,
    stalled: AtomicBool,
    saw_cancel: AtomicBool,
}

impl TextAccess for Keywords {
    fn embed(
        &self,
        model: &str,
        texts: &[String],
        cancel: &AtomicBool,
    ) -> Result<Vec<Vec<f32>>, TextFailure> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        *self.model.lock().unwrap() = model.to_owned();
        while self.stall.load(Ordering::SeqCst) {
            self.stalled.store(true, Ordering::SeqCst);
            if cancel.load(Ordering::SeqCst) {
                self.saw_cancel.store(true, Ordering::SeqCst);
                return Err(TextFailure::Cancelled);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        Ok(texts
            .iter()
            .map(|text| {
                let lower = text.to_lowercase();
                let v: Vec<f32> = MOODS
                    .iter()
                    .map(|words| words.iter().filter(|w| lower.contains(**w)).count() as f32)
                    .collect();
                let n = v.iter().map(|x| x * x).sum::<f32>().sqrt();
                v.into_iter().map(|x| if n > 0.0 { x / n } else { 0.0 }).collect()
            })
            .collect())
    }
}

/// The text model's server.
fn model_server() -> TestServer {
    TestServer::start(|req| {
        if req.path().starts_with("/models/") {
            Response::ranged(req, MODEL_BYTES, "application/octet-stream")
        } else {
            Response::new(404, "")
        }
    })
}

/// A core whose text models download from `server` and are read by `text`;
/// with Pro when `pro`.
fn sorting_env(server: &TestServer, text: Arc<Keywords>, pro: bool) -> Env {
    let base = format!("{}/models", server.url());
    Env::with(move |c: &mut Config| {
        c.pro = ProConfig {
            preview: pro,
            ..no_pro()
        };
        c.text_store = Some(ModelStore::with_base_url(
            c.data_dir.join("text-models"),
            &base,
            &MODELS,
        ));
        c.text_access = Some(text as Arc<dyn TextAccess>);
        c.update_url = "http://127.0.0.1:9/releases".into();
    })
}

/// The AI Sorting plugin as a component, built once per test binary.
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
                // As the plugin build and the other test plugins have it.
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

/// Packs the plugin with its manifest and settings, signs it with the test
/// key, installs it and waits for the AI Sorting slice to find it.
fn install(env: &Env) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/ai-sorting");
    let read = |name: &str| std::fs::read(dir.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
    let manifest = String::from_utf8(read("manifest.toml")).unwrap();
    let package = PackageBuilder::new()
        .manifest(&manifest)
        .wasm(component())
        .file("settings.schema.json", read("settings.schema.json"))
        .sign(test_key_seed())
        .build()
        .unwrap();
    let path = env.incoming().join("ai-sorting.jfpkg");
    std::fs::write(&path, package).unwrap();
    env.run(Command::InstallPlugin { path }, |e| has_plugin(e, PLUGIN));
    assert!(
        until(Duration::from_secs(10), || env
            .core
            .snapshot()
            .ai_sorting
            .available),
        "AI Sorting found the plugin"
    );
}

fn need(env: &Env, by: GroupBy) -> AiSortingNeed {
    let snapshot = env.core.snapshot().ai_sorting;
    let facet = snapshot
        .facets
        .iter()
        .find(|f| f.by == by)
        .expect("every facet is listed");
    facet.need.clone()
}

/// Downloads the text model and waits until it is ready.
fn download(env: &Env) {
    let state = |e: &Event| match e {
        Event::AiSorting(a) => a
            .models
            .iter()
            .find(|m| m.id == DEFAULT_MODEL)
            .map(|m| m.state.clone()),
        _ => None,
    };
    let events = env.run(
        Command::DownloadTextModel {
            id: DEFAULT_MODEL.into(),
        },
        |e| {
            matches!(
                state(e),
                Some(TextModelStatus::Ready | TextModelStatus::Failed { .. })
            )
        },
    );
    assert_eq!(events.last().and_then(state), Some(TextModelStatus::Ready));
}

/// A short tone titled `title` (its file name), with `lyrics` beside it as
/// an LRC file.
fn song(env: &Env, title: &str, lyrics: &[&str]) -> PathBuf {
    let dir = env.dir.path().join("songs");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("{title}.wav"));
    sine_wav(&path, 440.0, 0.2);
    if !lyrics.is_empty() {
        let lrc: String = lyrics
            .iter()
            .enumerate()
            .map(|(i, line)| format!("[00:{:02}.00]{line}\n", i + 1))
            .collect();
        std::fs::write(path.with_extension("lrc"), lrc).unwrap();
    }
    path
}

/// Songs the stand-in reads as sad, upbeat, romantic and none of the moods,
/// and one without lyrics.
fn mood_songs(env: &Env) -> Vec<PathBuf> {
    vec![
        song(env, "Rain", &["tears fall and I cry", "so lonely tonight"]),
        song(
            env,
            "Friday",
            &["we dance at the party", "happy and full of energy"],
        ),
        song(env, "你", &["我爱你", "爱你一万年"]),
        song(env, "Notes", &["the meeting starts at nine"]),
        song(env, "Untitled", &[]),
    ]
}

fn file(path: &Path) -> TrackRef {
    TrackRef::File(path.to_owned())
}

/// A Jellyfesh playlist of `songs`.
fn playlist(env: &Env, name: &str, songs: &[PathBuf]) -> i64 {
    playlist_of(env, name, songs.iter().map(|s| file(s)).collect())
}

/// A Jellyfesh playlist of `songs`, any kind.
fn playlist_of(env: &Env, name: &str, songs: Vec<TrackRef>) -> i64 {
    let request = env.core.send(Command::CreatePlaylist {
        name: name.into(),
        tracks: songs.clone(),
    });
    let events = wait_for(
        &env.events,
        Duration::from_secs(20),
        |e| matches!(e, Event::PlaylistCreated { request: r, .. } if *r == request),
    );
    let Some(Event::PlaylistCreated { id, .. }) = events.last() else {
        unreachable!()
    };
    assert!(until(Duration::from_secs(10), || tracks(env, *id).len() == songs.len()));
    *id
}

fn tracks(env: &Env, playlist: i64) -> Vec<TrackRef> {
    env.core
        .playlist_entries(playlist, 0, 100)
        .unwrap()
        .into_iter()
        .map(|e| e.row.track)
        .collect()
}

/// Groups `collection` by `by`; returns the finished grouping, after
/// checking it was running first.
fn group(env: &Env, collection: Collection, by: GroupBy) -> Arc<Grouping> {
    let before = env
        .core
        .snapshot()
        .ai_sorting
        .grouping
        .as_ref()
        .map_or(0, |g| g.id);
    let this = |e: &Event| match e {
        Event::AiSorting(a) => a.grouping.clone().filter(|g| g.id > before),
        _ => None,
    };
    let events = env.run(
        Command::GroupSongs {
            collection: collection.clone(),
            by,
        },
        |e| this(e).is_some_and(|g| !matches!(g.state, GroupingState::Running { .. })),
    );
    assert!(
        events
            .iter()
            .filter_map(this)
            .any(|g| matches!(g.state, GroupingState::Running { .. })),
        "the grouping was running first"
    );
    let grouping = events.last().and_then(this).unwrap();
    assert_eq!(grouping.state, GroupingState::Done);
    assert_eq!((&grouping.collection, grouping.by), (&collection, by));
    grouping
}

/// The groups' keys and songs.
fn groups(grouping: &Grouping) -> Vec<(&str, Vec<TrackRef>)> {
    grouping
        .groups
        .iter()
        .map(|g| (g.key.as_str(), g.songs.iter().map(|s| s.track.clone()).collect()))
        .collect()
}

#[test]
fn a_playlist_grouped_by_language_is_sorted_and_made_into_playlists() {
    let server = model_server();
    let env = sorting_env(&server, Arc::new(Keywords::default()), true);
    install(&env);
    assert_eq!(need(&env, GroupBy::Language), AiSortingNeed::Nothing);

    let voice = song(&env, "声", &["君の声が聞こえる夜に僕は歩いていく"]);
    let night = song(&env, "밤", &["너를 기다리는 밤이 길어"]);
    let sunny = song(&env, "晴天", &[]);
    let drive = song(&env, "Night Drive (Instrumental)", &[]);
    let wait = song(&env, "等", &["我哋喺度等緊你，佢唔會嚟"]);
    let evening = song(&env, "夜", &["静かな夜に君を思い出す"]);
    let mix = [&voice, &night, &sunny, &drive, &wait, &evening].map(PathBuf::clone);
    let id = playlist(&env, "Mix", &mix);

    // Largest group first, ties by key, Instrumental last; each group's
    // songs in the playlist's order.
    let grouping = group(&env, Collection::Playlist { id }, GroupBy::Language);
    assert_eq!(
        groups(&grouping),
        [
            ("ja", vec![file(&voice), file(&evening)]),
            ("ko", vec![file(&night)]),
            ("yue", vec![file(&wait)]),
            ("zh", vec![file(&sunny)]),
            ("zxx", vec![file(&drive)]),
        ]
    );
    let songs: Vec<_> = grouping.groups.iter().flat_map(|g| &g.songs).collect();
    assert!(songs.iter().all(|s| s.entry.is_some()), "playlist entries");
    assert!(
        songs.iter().all(|s| s.basis != GroupBasis::Model),
        "no model needed"
    );
    assert!(grouping.can_sort_playlist && grouping.can_make_playlists);

    // Sort Playlist: the entries in the groups' order.
    env.core.send(Command::SortPlaylistByGroups { id });
    let sorted = [&voice, &evening, &night, &wait, &sunny, &drive].map(|p| file(p));
    assert!(
        until(Duration::from_secs(10), || tracks(&env, id) == sorted),
        "{:?}",
        tracks(&env, id)
    );

    // Make a Playlist for Each Group: one PlaylistCreated each, with the
    // names given and the group's songs.
    let names = grouping
        .groups
        .iter()
        .map(|g| GroupName {
            group: g.key.clone(),
            name: format!("Mix – {}", g.key),
        })
        .collect();
    let request = env.core.send(Command::MakeGroupPlaylists { names });
    let mut made = Vec::new();
    wait_for(&env.events, Duration::from_secs(20), |e| {
        match e {
            Event::CommandFailed { id, error } if *id == request => panic!("command failed: {error}"),
            Event::PlaylistCreated { request: r, id } if *r == request => made.push(*id),
            _ => {}
        }
        made.len() == grouping.groups.len()
    });
    for (g, playlist) in grouping.groups.iter().zip(&made) {
        let summary = env.core.playlist(*playlist).unwrap().expect("the new playlist");
        assert_eq!(summary.name, format!("Mix – {}", g.key));
        let songs: Vec<TrackRef> = g.songs.iter().map(|s| s.track.clone()).collect();
        assert_eq!(tracks(&env, *playlist), songs);
    }
    assert_eq!(tracks(&env, id).len(), mix.len(), "the playlist keeps its songs");

    // Clear Sorting Results deletes the remembered verdicts.
    let verdicts = env.dir.path().join("data/ai-sorting/verdicts.json");
    assert!(verdicts.is_file(), "the verdicts are kept");
    env.core.send(Command::ClearSortingResults);
    assert!(until(Duration::from_secs(10), || !verdicts.exists()));
}

#[test]
fn mood_needs_the_text_model_then_sorts_with_it() {
    let server = model_server();
    let keywords = Arc::new(Keywords::default());
    let env = sorting_env(&server, keywords.clone(), true);
    install(&env);
    // The size the list of models states.
    assert_eq!(
        need(&env, GroupBy::Mood),
        AiSortingNeed::Model {
            id: DEFAULT_MODEL.into(),
            name: "Granite Multilingual".into(),
            bytes: MODELS[0].approx_bytes,
        }
    );
    let songs = mood_songs(&env);
    let id = playlist(&env, "Moods", &songs);
    let collection = Collection::Playlist { id };
    assert_eq!(
        env.fails(Command::GroupSongs {
            collection: collection.clone(),
            by: GroupBy::Mood,
        }),
        "download the Granite Multilingual text model first"
    );
    assert_eq!(keywords.calls.load(Ordering::SeqCst), 0);

    download(&env);
    assert!(until(Duration::from_secs(10), || need(&env, GroupBy::Mood)
        == AiSortingNeed::Nothing));
    let grouping = group(&env, collection, GroupBy::Mood);
    assert_eq!(
        groups(&grouping),
        [
            ("romantic", vec![file(&songs[2])]),
            ("sad", vec![file(&songs[0])]),
            ("upbeat", vec![file(&songs[1])]),
            ("unclear", vec![file(&songs[3])]),
            ("no-lyrics", vec![file(&songs[4])]),
        ]
    );
    assert!(
        grouping.groups[..3]
            .iter()
            .all(|g| g.songs[0].basis == GroupBasis::Lyrics),
        "read from the lyrics"
    );
    assert!(
        keywords.calls.load(Ordering::SeqCst) > 0,
        "through the text model"
    );
}

#[test]
fn another_text_model_is_chosen_and_sorts_again() {
    let server = model_server();
    let keywords = Arc::new(Keywords::default());
    let env = sorting_env(&server, keywords.clone(), true);
    install(&env);
    let models = || env.core.snapshot().ai_sorting.models.clone();
    let in_use = || -> Vec<String> { models().into_iter().filter(|m| m.in_use).map(|m| m.id).collect() };
    assert_eq!(in_use(), [DEFAULT_MODEL]);
    assert_eq!(
        (models()[0].note, models()[0].languages),
        (Some(ModelNote::Texts), 12)
    );
    // Its setting is in no form.
    let setting = || {
        let plugin = env.summary(PLUGIN);
        assert!(!plugin.settings_schema_json.contains("text-model"));
        let settings: serde_json::Value = serde_json::from_str(&plugin.settings_json).unwrap();
        settings["model"].as_str().unwrap().to_owned()
    };
    assert_eq!(setting(), DEFAULT_MODEL);

    download(&env);
    let songs = mood_songs(&env);
    let id = playlist(&env, "Moods", &songs);
    let collection = Collection::Playlist { id };
    group(&env, collection.clone(), GroupBy::Mood);
    assert_eq!(*keywords.model.lock().unwrap(), DEFAULT_MODEL);
    let calls = keywords.calls.load(Ordering::SeqCst);
    group(&env, collection.clone(), GroupBy::Mood);
    assert_eq!(keywords.calls.load(Ordering::SeqCst), calls, "remembered");

    // Chosen: downloaded, then used, and what it reads is not what the other one read.
    env.run(
        Command::ChooseTextModel { id: "another".into() },
        |e| matches!(e, Event::AiSorting(a) if a.models.iter().any(|m| m.id == "another" && m.in_use)),
    );
    assert!(until(Duration::from_secs(10), || setting() == "another"));
    assert!(until(Duration::from_secs(10), || env
        .core
        .snapshot()
        .ai_sorting
        .engine
        .as_deref()
        == Some("Another on this device")));
    group(&env, collection.clone(), GroupBy::Mood);
    assert_eq!(*keywords.model.lock().unwrap(), "another");
    assert!(keywords.calls.load(Ordering::SeqCst) > calls, "sorted again");

    // Deleted, the other one is used again: a song keeps the verdict of the model in use only, so
    // it is sorted once more, then remembered.
    env.run(
        Command::DeleteTextModel { id: "another".into() },
        |e| matches!(e, Event::AiSorting(a) if a.models.iter().any(|m| m.id == DEFAULT_MODEL && m.in_use)),
    );
    assert!(until(Duration::from_secs(10), || setting() == DEFAULT_MODEL));
    group(&env, collection.clone(), GroupBy::Mood);
    assert_eq!(*keywords.model.lock().unwrap(), DEFAULT_MODEL);
    let calls = keywords.calls.load(Ordering::SeqCst);
    group(&env, collection, GroupBy::Mood);
    assert_eq!(keywords.calls.load(Ordering::SeqCst), calls, "remembered since");
}

#[test]
fn a_grouping_can_be_cancelled() {
    let server = model_server();
    let keywords = Arc::new(Keywords::default());
    let env = sorting_env(&server, keywords.clone(), true);
    install(&env);
    download(&env);
    let id = playlist(&env, "Moods", &mood_songs(&env));
    let collection = Collection::Playlist { id };

    keywords.stall.store(true, Ordering::SeqCst);
    env.run(
        Command::GroupSongs {
            collection: collection.clone(),
            by: GroupBy::Mood,
        },
        |e| {
            matches!(e, Event::AiSorting(a) if a.grouping.as_ref()
                .is_some_and(|g| matches!(g.state, GroupingState::Running { .. })))
        },
    );
    assert!(
        until(Duration::from_secs(30), || keywords
            .stalled
            .load(Ordering::SeqCst)),
        "the plugin waits on the text model"
    );
    env.run(Command::CancelGrouping, |e| {
        matches!(e, Event::AiSorting(a) if a.grouping.as_ref()
            .is_some_and(|g| g.state == GroupingState::Cancelled))
    });
    assert!(
        until(Duration::from_secs(10), || keywords
            .saw_cancel
            .load(Ordering::SeqCst)),
        "the text model is told"
    );
    assert_eq!(
        env.fails(Command::SortPlaylistByGroups { id }),
        "there is no finished grouping"
    );

    // The next grouping runs to the end.
    keywords.stall.store(false, Ordering::SeqCst);
    let grouping = group(&env, collection, GroupBy::Mood);
    assert_eq!(grouping.groups.len(), 5);
}

/// Changes the plugin's settings and waits until the core shows them.
fn set_settings(env: &Env, settings: serde_json::Value) {
    let wanted = settings.as_object().unwrap().clone();
    env.run(
        Command::SetPluginSettings {
            id: PLUGIN.into(),
            settings_json: settings.to_string(),
        },
        |e| {
            plugin_in(e, PLUGIN).is_some_and(|p| {
                let now: serde_json::Value = serde_json::from_str(&p.settings_json).unwrap();
                wanted.iter().all(|(name, value)| now.get(name) == Some(value))
            })
        },
    );
}

#[test]
fn a_change_in_the_plugins_settings_sorts_again() {
    let server = model_server();
    let env = sorting_env(&server, Arc::new(Keywords::default()), true);
    install(&env);
    // Invented lyrics, written in Cantonese.
    let shore = song(&env, "海邊", &["佢哋喺海邊唱緊歌", "我哋唔使返屋企"]);
    let id = playlist(&env, "Shore", std::slice::from_ref(&shore));

    // Cantonese off: the song is Chinese.
    set_settings(&env, serde_json::json!({ "cantonese": false }));
    let grouping = group(&env, Collection::Playlist { id }, GroupBy::Language);
    assert_eq!(groups(&grouping), [("zh", vec![file(&shore)])]);

    // On: the verdict remembered with the setting off no longer counts, so the
    // song is sorted again and goes apart from Mandarin.
    set_settings(&env, serde_json::json!({ "cantonese": true }));
    let grouping = group(&env, Collection::Playlist { id }, GroupBy::Language);
    assert_eq!(groups(&grouping), [("yue", vec![file(&shore)])]);
}

#[test]
fn sorting_needs_pro() {
    let server = model_server();
    let env = sorting_env(&server, Arc::new(Keywords::default()), false);
    install(&env);
    let facets = env.core.snapshot().ai_sorting.facets.clone();
    assert_eq!(facets.len(), 4);
    assert!(facets.iter().all(|f| f.need == AiSortingNeed::Pro), "{facets:?}");

    let id = playlist(&env, "Mix", &[song(&env, "晴天", &[])]);
    let pro = "AI Sorting needs Jellyfesh Pro";
    let command = Command::GroupSongs {
        collection: Collection::Playlist { id },
        by: GroupBy::Language,
    };
    assert_eq!(env.fails(command), pro);
    assert_eq!(env.fails(Command::SortPlaylistByGroups { id }), pro);
    assert_eq!(env.fails(Command::MakeGroupPlaylists { names: Vec::new() }), pro);
    assert!(env.core.snapshot().ai_sorting.grouping.is_none());
}

/// A source whose terms keep its songs out of AI (ADR-0035): the catalog test
/// plugin with `ai_processing = false`.
const KEPT_OUT: &str = "org.jellyfesh.test.keptout";

#[test]
fn songs_whose_source_forbids_ai_are_not_sorted() {
    let server = model_server();
    let env = sorting_env(&server, Arc::new(Keywords::default()), true);
    install(&env);
    let manifest = manifest(
        KEPT_OUT,
        &["search", "browse", "resolve_stream", "lyrics", "artwork"],
        &[],
    )
    .replace("api_version = \"1.0\"", "api_version = \"1.5\"")
        + "\n[content_policy]\nai_processing = false\n";
    env.plugin("catalog", &manifest, KEPT_OUT, &server.url());
    let kept = TrackRef::Source(SourceTrack {
        plugin: KEPT_OUT.into(),
        id: "kept-1".into(),
        title: "夜".into(),
        artist: Some("Lin Yue".into()),
        album: None,
        duration_ms: Some(200),
        artwork_url: None,
        isrc: None,
        artist_id: None,
        album_id: None,
    });
    let voice = song(&env, "声", &["君の声が聞こえる夜に僕は歩いていく"]);
    let id = playlist_of(&env, "Mix", vec![kept.clone(), file(&voice)]);

    // Last, in Not Sorted, named after its source, for every grouping.
    for by in [GroupBy::Language, GroupBy::Singer] {
        let grouping = group(&env, Collection::Playlist { id }, by);
        let last = grouping.groups.last().unwrap();
        assert_eq!(last.key, "not-sorted", "{by:?}");
        assert_eq!(last.name.as_deref(), Some(format!("Test {KEPT_OUT}").as_str()));
        assert_eq!(last.songs.len(), 1);
        assert_eq!(
            (&last.songs[0].track, last.songs[0].basis),
            (&kept, GroupBasis::Source)
        );
        assert!(
            grouping.groups[..grouping.groups.len() - 1]
                .iter()
                .all(|g| g.songs.iter().all(|s| s.track != kept)),
            "nowhere else"
        );
    }
    let grouping = group(&env, Collection::Playlist { id }, GroupBy::Language);
    assert_eq!(groups(&grouping)[0], ("ja", vec![file(&voice)]));

    // Nothing of it was sorted or remembered; the file's verdict was.
    let verdicts = std::fs::read_to_string(env.dir.path().join("data/ai-sorting/verdicts.json")).unwrap();
    assert!(verdicts.contains("language"), "{verdicts}");
    assert!(
        !verdicts.contains("kept-1") && !verdicts.contains(KEPT_OUT),
        "{verdicts}"
    );

    // Sort Playlist puts it last.
    env.core.send(Command::SortPlaylistByGroups { id });
    assert!(
        until(Duration::from_secs(10), || tracks(&env, id)
            == [file(&voice), kept.clone()]),
        "{:?}",
        tracks(&env, id)
    );
}
