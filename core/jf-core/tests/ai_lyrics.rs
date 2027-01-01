//! AI Lyrics through the core, with the maker test plugin: on this device (a recogniser made up
//! here hears the same invented words in any audio; the speech model is a few invented bytes
//! downloaded from a local server and verified by their SHA-1 like a real one) and online (a
//! local server answers with invented words), consent, the job queue, cancelling, made lyrics
//! shown and deleted, automatic lyrics, and the songs of a source whose terms keep them out of
//! AI, refused (ADR-0035). The list of models is the choice: one that is not here is downloaded
//! first, over a restart too, and the one in use goes on meanwhile. The songs are generated tones.

mod common;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use common::*;
use jf_core::{
    AiLyricsMode, AiLyricsNeed, Command, Config, Device, Event, LyricsJobStage, LyricsSource, ModelNote,
    ProConfig, SecretStore, SongRef, SourceTrack, SpeechModelState, SpeechModelStatus, TrackRef,
};
use jf_speech::{ModelInfo, ModelStore, Options, Recognizer, Segment, SpeechError, Transcript, Word};
use serde_json::json;

const MAKER: &str = "org.jellyfesh.test.maker";

const MAKER_SCHEMA: &str = r#"{
    "type": "object",
    "properties": {
        "mode": { "type": "string", "enum": ["on-device", "online"], "default": "on-device" },
        "model": { "type": "string", "default": "base" },
        "server_url": { "type": "string", "format": "uri" },
        "other_url": { "type": "string", "format": "uri" }
    }
}"#;

fn maker_manifest() -> String {
    format!(
        "id = {MAKER:?}\nname = \"Test Maker\"\nversion = \"1.0.0\"\napi_version = \"1.2\"\n\
         author = \"Jellyfesh tests\"\ncapabilities = [\"make_lyrics\"]\nplayback_mode = \"stream\"\n\
         permissions = [\"audio\", \"speech\"]\n\
         \n[network]\nallow = [\"${{settings.server_url}}\", \"${{settings.other_url}}\"]\nmax_rps = 20\n\
         \n[settings]\nschema = \"settings.schema.json\"\n"
    )
}

/// The invented model's bytes and their SHA-1.
const MODEL_BYTES: &[u8] = b"an invented speech model for the core tests\n";
const MODEL_SHA1: &str = "0f3a798d131ba61d18c20334e466337ce5e984f2";

/// Two models made of the invented bytes: `tiny` (which the test plugin makes lyrics with by
/// itself) and `base`.
fn models() -> &'static [ModelInfo] {
    let model = |id: &'static str, name: &'static str, file: &'static str| ModelInfo {
        id,
        name,
        file,
        url: "http://test.invalid/model.bin",
        approx_bytes: MODEL_BYTES.len() as u64,
        sha1: Some(MODEL_SHA1),
        sha256: None,
        multilingual: true,
        note: ModelNote::Quick,
        memory_bytes: 400_000_000,
        work_seconds: 60,
    };
    Box::leak(Box::new([
        model("tiny", "Tiny", "test-tiny.bin"),
        model("base", "Base", "test-base.bin"),
        ModelInfo {
            note: ModelNote::MostExact,
            memory_bytes: 4_000_000_000,
            ..model("large", "Large", "test-large.bin")
        },
    ]))
}

/// A recogniser that hears "invented words here" in any audio, after it saw some.
#[derive(Default)]
struct Hears {
    calls: AtomicUsize,
    /// Waits until the job is cancelled.
    stall: AtomicBool,
}

impl Recognizer for Hears {
    fn transcribe(
        &self,
        model: &ModelInfo,
        model_path: &Path,
        pcm: &[f32],
        _options: &Options,
        progress: &mut dyn FnMut(f32),
        cancel: &AtomicBool,
    ) -> Result<Transcript, SpeechError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        assert!(model_path.ends_with(model.file), "the verified model");
        assert!(pcm.len() > 16_000, "the song, decoded to 16 kHz");
        progress(0.5);
        while self.stall.load(Ordering::SeqCst) {
            if cancel.load(Ordering::SeqCst) {
                return Err(SpeechError::Cancelled);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let word = |text: &str, start_ms, end_ms| Word {
            text: text.into(),
            start_ms,
            end_ms,
            confidence: 0.9,
        };
        Ok(Transcript {
            language: Some("en".into()),
            segments: vec![Segment {
                text: "invented words here".into(),
                start_ms: 1_000,
                end_ms: 2_500,
                words: vec![
                    word("invented", 1_000, 1_400),
                    word("words", 1_500, 1_900),
                    word("here", 2_000, 2_500),
                ],
            }],
        })
    }
}

/// The models' server.
fn model_server() -> TestServer {
    TestServer::start(|req| {
        if req.path().starts_with("/models/") {
            Response::ranged(req, MODEL_BYTES, "application/octet-stream")
        } else {
            Response::new(404, "")
        }
    })
}

/// A core with Pro, the recogniser and the models of `server`.
fn ai_env(server: &TestServer, hears: Arc<Hears>) -> Env {
    let base = format!("{}/models", server.url());
    Env::with(move |c: &mut Config| {
        c.pro = ProConfig {
            preview: true,
            ..no_pro()
        };
        c.speech = Some(hears as Arc<dyn Recognizer>);
        c.speech_store = Some(ModelStore::with_models(
            c.data_dir.join("speech-models"),
            &base,
            models(),
        ));
        c.update_url = "http://127.0.0.1:9/releases".into();
        if let jf_core::OutputKind::WavFile { realtime, .. } = &mut c.output {
            *realtime = true;
        }
    })
}

/// A generated tone, long enough to stay the song playing.
fn tone(env: &Env, name: &str) -> PathBuf {
    let path = env.dir.path().join(name);
    sine_wav(&path, 440.0, 20.0);
    path
}

fn play(env: &Env, path: &Path) {
    env.run(
        Command::PlayTracks {
            tracks: vec![TrackRef::File(path.to_owned())],
            start: 0,
        },
        |e| matches!(e, Event::Lyrics(_)),
    );
}

fn need(env: &Env) -> AiLyricsNeed {
    env.core.snapshot().ai_lyrics.need.clone()
}

#[test]
fn lyrics_made_on_this_device_show_until_deleted() {
    let server = model_server();
    let hears = Arc::new(Hears::default());
    let env = ai_env(&server, hears.clone());
    assert!(!env.core.snapshot().ai_lyrics.available);
    env.install_with_schema("maker", &maker_manifest(), MAKER, MAKER_SCHEMA);
    env.settings(MAKER, json!({ "mode": "on-device", "model": "base" }));
    assert!(until(Duration::from_secs(20), || matches!(
        need(&env),
        AiLyricsNeed::Model { .. }
    )));
    let ai = env.core.snapshot().ai_lyrics.clone();
    assert!(ai.available);
    assert_eq!(ai.plugin.as_deref(), Some(MAKER));
    assert_eq!(ai.plan.as_ref().map(|p| p.mode), Some(AiLyricsMode::OnDevice));
    assert_eq!(
        need(&env),
        AiLyricsNeed::Model {
            id: "base".into(),
            name: "Base".into(),
            bytes: MODEL_BYTES.len() as u64
        }
    );
    let song = tone(&env, "invented-tone.wav");
    play(&env, &song);
    assert!(
        env.fails(Command::MakeLyrics {
            song: SongRef::Current
        })
        .contains("download")
    );

    // The model, downloaded and verified.
    env.run(Command::DownloadSpeechModel { id: "base".into() }, |e| {
        matches!(e, Event::AiLyrics(a) if a.models.iter().any(|m| m.id == "base" && m.state == SpeechModelStatus::Ready))
    });
    assert!(until(Duration::from_secs(20), || need(&env) == AiLyricsNeed::Nothing));
    assert_eq!(server.count("/models/test-base.bin"), 1);

    env.run(
        Command::MakeLyrics {
            song: SongRef::Current,
        },
        |e| matches!(e, Event::Lyrics(l) if matches!(l.source, Some(LyricsSource::Made { .. }))),
    );
    let lyrics = env.core.snapshot().lyrics.clone().unwrap();
    assert_eq!(
        lyrics.source,
        Some(LyricsSource::Made {
            plugin: MAKER.into(),
            engine: "test-whisper on this device".into()
        })
    );
    let doc = lyrics.doc.as_ref().unwrap();
    assert_eq!(doc.lines.len(), 1);
    assert!(lyrics.timeline.as_ref().is_some_and(|t| t.word_starts.len() == 3));
    let jobs = env.core.snapshot().ai_lyrics.jobs.clone();
    assert_eq!(jobs.last().map(|j| &j.stage), Some(&LyricsJobStage::Done));
    assert_eq!(jobs.last().map(|j| j.title.as_str()), Some("invented-tone"));
    assert_eq!(hears.calls.load(Ordering::SeqCst), 1);
    let kept = env.dir.path().join("data/made-lyrics");
    assert_eq!(
        std::fs::read_dir(&kept).unwrap().count(),
        2,
        "the lyrics and who made them"
    );

    // Shown again when the song plays again.
    env.run(Command::Stop, |e| matches!(e, Event::NowPlaying(None)));
    play(&env, &song);
    assert!(matches!(
        env.core.snapshot().lyrics.as_ref().and_then(|l| l.source.clone()),
        Some(LyricsSource::Made { .. })
    ));

    // Deleted: the song has no lyrics again.
    env.run(
        Command::DeleteMadeLyrics {
            song: SongRef::Current,
        },
        |e| matches!(e, Event::Lyrics(l) if l.source.is_none()),
    );
    assert_eq!(std::fs::read_dir(&kept).unwrap().count(), 0);
    assert!(
        env.fails(Command::DeleteMadeLyrics {
            song: SongRef::Current
        })
        .contains("no lyrics made")
    );

    // The model, deleted.
    env.run(Command::DeleteSpeechModel { id: "base".into() }, |e| {
        matches!(e, Event::AiLyrics(a) if a.models.iter().any(|m| m.id == "base" && m.state == SpeechModelStatus::NotDownloaded))
    });
    assert!(until(Duration::from_secs(20), || matches!(
        need(&env),
        AiLyricsNeed::Model { .. }
    )));
}

#[test]
fn jobs_wait_their_turn_and_can_be_cancelled() {
    let server = model_server();
    let hears = Arc::new(Hears::default());
    let env = ai_env(&server, hears.clone());
    env.install_with_schema("maker", &maker_manifest(), MAKER, MAKER_SCHEMA);
    env.settings(MAKER, json!({ "mode": "on-device", "model": "base" }));
    env.run(Command::DownloadSpeechModel { id: "base".into() }, |e| {
        matches!(e, Event::AiLyrics(a) if a.models.iter().any(|m| m.id == "base" && m.state == SpeechModelStatus::Ready))
    });
    assert!(until(Duration::from_secs(20), || need(&env) == AiLyricsNeed::Nothing));
    // Two library songs.
    let music = env.dir.path().join("music");
    std::fs::create_dir_all(&music).unwrap();
    sine_wav(&music.join("one.wav"), 440.0, 3.0);
    sine_wav(&music.join("two.wav"), 550.0, 3.0);
    env.run(Command::AddRoot { path: music }, |e| {
        matches!(e, Event::Scan(jf_core::ScanStatus::Finished(_)))
    });
    let ids: Vec<i64> = env
        .core
        .tracks(&jf_core::TrackQuery::default())
        .unwrap()
        .iter()
        .map(|t| t.id)
        .collect();
    assert_eq!(ids.len(), 2);

    hears.stall.store(true, Ordering::SeqCst);
    env.run(Command::MakeLyrics {
        song: SongRef::Library { id: ids[0] },
    }, |e| matches!(e, Event::AiLyrics(a) if a.jobs.iter().any(|j| matches!(j.stage, LyricsJobStage::Recognising { .. }))));
    env.run(
        Command::MakeLyrics {
            song: SongRef::Library { id: ids[1] },
        },
        |e| matches!(e, Event::AiLyrics(a) if a.jobs.len() == 2),
    );
    let jobs = env.core.snapshot().ai_lyrics.jobs.clone();
    assert_eq!(jobs[1].stage, LyricsJobStage::Waiting, "one at a time");
    assert_eq!(jobs[0].library_id, Some(ids[0]));
    // The same song again keeps its job.
    env.core.send(Command::MakeLyrics {
        song: SongRef::Library { id: ids[1] },
    });
    // Cancelling the waiting one, then the running one.
    let (first, second) = (jobs[0].id, jobs[1].id);
    env.run(Command::CancelLyrics { job: second }, |e| {
        matches!(e, Event::AiLyrics(a) if a.jobs.iter().any(|j| j.id == second && j.stage == LyricsJobStage::Cancelled))
    });
    env.run(Command::CancelLyrics { job: first }, |e| {
        matches!(e, Event::AiLyrics(a) if a.jobs.iter().any(|j| j.id == first && j.stage == LyricsJobStage::Cancelled))
    });
    let jobs = env.core.snapshot().ai_lyrics.jobs.clone();
    assert_eq!(jobs.len(), 2, "no third job for the same song");
    assert!(
        env.fails(Command::CancelLyrics { job: 999 })
            .contains("no lyrics job")
    );
    assert_eq!(
        std::fs::read_dir(env.dir.path().join("data/made-lyrics"))
            .map(|d| d.count())
            .unwrap_or(0),
        0
    );
}

#[test]
fn online_lyrics_need_a_key_and_consent() {
    // The provider: answers with invented words for the WAV it is sent.
    let server = TestServer::start(|req| match req.path() {
        "/v1/audio/transcriptions" if req.body.starts_with(b"RIFF") => Response::json(json!({
            "words": [ { "word": "invented", "start": 1.0 }, { "word": "online", "start": 1.5 } ]
        })),
        _ => Response::new(404, ""),
    });
    let env = ai_env(&server, Arc::new(Hears::default()));
    env.install_with_schema("maker", &maker_manifest(), MAKER, MAKER_SCHEMA);
    env.settings(
        MAKER,
        json!({ "mode": "online", "server_url": server.url(), "other_url": "https://elsewhere.invalid" }),
    );
    assert!(until(Duration::from_secs(20), || need(&env) == AiLyricsNeed::SignIn));

    // The person's API key (as AI Lyrics settings would keep it), then the plan again.
    env.secrets
        .set(&format!("jellyfesh/{MAKER}/api-key"), "invented-key")
        .unwrap();
    env.settings(
        MAKER,
        json!({ "mode": "online", "server_url": server.url(), "other_url": "https://elsewhere.invalid", "model": "tiny" }),
    );
    let origin = server.url().trim_end_matches('/').to_owned();
    assert!(until(Duration::from_secs(20), || need(&env)
        == AiLyricsNeed::Consent {
            origin: origin.clone()
        }));
    let song = tone(&env, "invented-online.wav");
    play(&env, &song);
    assert!(
        env.fails(Command::MakeLyrics {
            song: SongRef::Current
        })
        .contains("allow sending")
    );
    assert_eq!(
        server.count("/v1/audio/transcriptions"),
        0,
        "nothing sent before consent"
    );

    env.run(
        Command::AllowAudioUpload {
            plugin: MAKER.into(),
            origin: origin.clone(),
        },
        |e| matches!(e, Event::AiLyrics(a) if a.need == AiLyricsNeed::Nothing),
    );
    let events = env.run(
        Command::MakeLyrics {
            song: SongRef::Current,
        },
        |e| matches!(e, Event::Lyrics(l) if matches!(l.source, Some(LyricsSource::Made { .. }))),
    );
    let stages: Vec<LyricsJobStage> = events
        .iter()
        .filter_map(|e| match e {
            Event::AiLyrics(a) => a.jobs.last().map(|j| j.stage.clone()),
            _ => None,
        })
        .collect();
    assert!(
        stages.contains(&LyricsJobStage::Sending {
            origin: origin.clone()
        }),
        "{stages:?}"
    );
    assert_eq!(server.count("/v1/audio/transcriptions"), 1);
    let consents = env.core.snapshot().ai_lyrics.consents.clone();
    assert_eq!(consents.len(), 1);
    assert_eq!(consents[0].origin, origin);

    // Stop Allowing: kept across restarts until then.
    env.run(
        Command::RevokeAudioUpload {
            plugin: MAKER.into(),
            origin: origin.clone(),
        },
        |e| matches!(e, Event::AiLyrics(a) if a.consents.is_empty()),
    );
    assert!(until(Duration::from_secs(20), || matches!(
        need(&env),
        AiLyricsNeed::Consent { .. }
    )));
    assert!(
        env.fails(Command::AllowAudioUpload {
            plugin: MAKER.into(),
            origin: "not an origin at all".into()
        })
        .contains("not an origin")
    );
}

#[test]
fn songs_without_synced_lyrics_get_them_by_themselves() {
    let server = model_server();
    let hears = Arc::new(Hears::default());
    let env = ai_env(&server, hears.clone());
    env.install_with_schema("maker", &maker_manifest(), MAKER, MAKER_SCHEMA);
    // With `tiny` the test plugin asks to make lyrics by itself.
    env.settings(MAKER, json!({ "mode": "on-device", "model": "tiny" }));
    env.run(Command::DownloadSpeechModel { id: "tiny".into() }, |e| {
        matches!(e, Event::AiLyrics(a) if a.models.iter().any(|m| m.id == "tiny" && m.state == SpeechModelStatus::Ready))
    });
    assert!(until(Duration::from_secs(20), || {
        let ai = env.core.snapshot().ai_lyrics.clone();
        ai.need == AiLyricsNeed::Nothing && ai.plan.as_ref().is_some_and(|p| p.automatic)
    }));
    let song = tone(&env, "invented-automatic.wav");
    env.core.send(Command::PlayTracks {
        tracks: vec![TrackRef::File(song)],
        start: 0,
    });
    wait_for(
        &env.events,
        Duration::from_secs(60),
        |e| matches!(e, Event::Lyrics(l) if matches!(l.source, Some(LyricsSource::Made { .. }))),
    );
    assert_eq!(hears.calls.load(Ordering::SeqCst), 1);

    // Without Pro nothing is made, and the need says so.
    let env = env.restart_with(|c| {
        c.pro = ProConfig {
            preview: false,
            ..no_pro()
        };
        c.update_url = "http://127.0.0.1:9/releases".into();
    });
    assert!(until(Duration::from_secs(10), || need(&env) == AiLyricsNeed::Pro));
    assert!(env.core.snapshot().ai_lyrics.plan.is_none());
}

#[test]
fn turning_pro_off_stops_the_jobs() {
    let server = model_server();
    let hears = Arc::new(Hears::default());
    let code = jf_licence::codes::Code::generate();
    let list = CodeList::start(&[&code], true);
    let direct = list.direct(1_796_688_000_000);
    let base = format!("{}/models", server.url());
    let recogniser = hears.clone();
    let env = Env::with(move |c: &mut Config| {
        direct(c);
        c.speech = Some(recogniser as Arc<dyn Recognizer>);
        c.speech_store = Some(ModelStore::with_models(
            c.data_dir.join("speech-models"),
            &base,
            models(),
        ));
        c.update_url = "http://127.0.0.1:9/releases".into();
    });
    env.run(
        Command::EnterCode { code: code.display() },
        |e| matches!(e, Event::Pro(p) if p.active),
    );
    env.install_with_schema("maker", &maker_manifest(), MAKER, MAKER_SCHEMA);
    env.settings(MAKER, json!({ "mode": "on-device", "model": "base" }));
    env.run(Command::DownloadSpeechModel { id: "base".into() }, |e| {
        matches!(e, Event::AiLyrics(a) if a.models.iter().any(|m| m.id == "base" && m.state == SpeechModelStatus::Ready))
    });
    assert!(until(Duration::from_secs(20), || need(&env) == AiLyricsNeed::Nothing));
    let music = env.dir.path().join("music");
    std::fs::create_dir_all(&music).unwrap();
    sine_wav(&music.join("one.wav"), 440.0, 3.0);
    env.run(Command::AddRoot { path: music }, |e| {
        matches!(e, Event::Scan(jf_core::ScanStatus::Finished(_)))
    });
    let id = env.core.tracks(&jf_core::TrackQuery::default()).unwrap()[0].id;
    hears.stall.store(true, Ordering::SeqCst);
    env.run(
        Command::MakeLyrics {
            song: SongRef::Library { id },
        },
        |e| matches!(e, Event::AiLyrics(a) if a.jobs.iter().any(|j| matches!(j.stage, LyricsJobStage::Recognising { .. }))),
    );
    env.run(
        Command::RemoveCode,
        |e| matches!(e, Event::AiLyrics(a) if a.jobs.iter().all(|j| j.stage == LyricsJobStage::Cancelled)),
    );
    assert_eq!(need(&env), AiLyricsNeed::Pro);
}

/// A source whose terms keep its songs out of AI (`ai_processing = false`): the catalog test
/// plugin.
const KEPT_OUT: &str = "org.jellyfesh.test.keptout";

#[test]
fn songs_whose_source_forbids_ai_are_refused() {
    let server = model_server();
    let hears = Arc::new(Hears::default());
    let env = ai_env(&server, hears.clone());
    let audio = sine_flac(440.0, 20.0);
    let service = TestServer::start(move |request| match request.path() {
        "/resolve" => {
            let host = request.header("host").unwrap_or("127.0.0.1").to_owned();
            Response::json(json!({ "url": format!("http://{host}/stream/kept-1.flac") }))
        }
        "/stream/kept-1.flac" => Response::ranged(request, &audio, "audio/flac"),
        _ => Response::new(404, "not found"),
    });
    let manifest = manifest(
        KEPT_OUT,
        &["search", "browse", "resolve_stream", "lyrics", "artwork"],
        &[],
    )
    .replace("api_version = \"1.0\"", "api_version = \"1.5\"")
        + "\n[content_policy]\nai_processing = false\n";
    env.plugin("catalog", &manifest, KEPT_OUT, &service.url());
    let song = TrackRef::Source(SourceTrack {
        plugin: KEPT_OUT.into(),
        id: "kept-1".into(),
        title: "Kept Out".into(),
        artist: Some("Someone".into()),
        album: None,
        duration_ms: Some(20_000),
        artwork_url: None,
        isrc: None,
        artist_id: None,
        album_id: None,
    });
    env.run(
        Command::PlayTracks {
            tracks: vec![song],
            start: 0,
        },
        |e| matches!(e, Event::NowPlaying(Some(np)) if matches!(&np.track, TrackRef::Source(t) if t.id == "kept-1")),
    );
    let error = env.fails(Command::MakeLyrics {
        song: SongRef::Current,
    });
    assert_eq!(
        error,
        format!("Test {KEPT_OUT} doesn't allow AI features to use its songs")
    );
    assert!(env.core.snapshot().ai_lyrics.jobs.is_empty(), "nothing was made");
    assert_eq!(hears.calls.load(Ordering::SeqCst), 0);
}

/// The maker with a setting the app's list of models chooses (plugin API 1.8).
fn install_choosing_maker(env: &Env) {
    let manifest = maker_manifest().replace("api_version = \"1.2\"", "api_version = \"1.8\"");
    let schema = MAKER_SCHEMA.replace(
        r#""model": { "type": "string", "default": "base" }"#,
        r#""model": { "type": "string", "format": "speech-model", "default": "base" }"#,
    );
    assert!(schema.contains("speech-model"));
    env.install_with_schema("maker", &manifest, MAKER, &schema);
}

fn row(env: &Env, id: &str) -> SpeechModelState {
    let models = env.core.snapshot().ai_lyrics.models.clone();
    models
        .into_iter()
        .find(|m| m.id == id)
        .unwrap_or_else(|| panic!("{id} is not listed"))
}

/// The ids with the round mark, and those used once they are here.
fn marks(env: &Env) -> (Vec<String>, Vec<String>) {
    let models = env.core.snapshot().ai_lyrics.models.clone();
    let ids = |mark: fn(&SpeechModelState) -> bool| {
        models
            .iter()
            .filter(|m| mark(m))
            .map(|m| m.id.clone())
            .collect::<Vec<_>>()
    };
    (ids(|m| m.in_use), ids(|m| m.next))
}

/// The model the plugin's settings name, as the apps get them.
fn setting(env: &Env) -> String {
    let settings: serde_json::Value = serde_json::from_str(&env.summary(MAKER).settings_json).unwrap();
    settings["model"].as_str().unwrap().to_owned()
}

fn ready(env: &Env, id: &str) -> bool {
    row(env, id).state == SpeechModelStatus::Ready
}

/// The models' server, which holds its answers for the large one while the switch is on.
fn holding_server(hold: Arc<AtomicBool>) -> TestServer {
    TestServer::start(move |req| {
        if !req.path().starts_with("/models/") {
            return Response::new(404, "");
        }
        while req.path().contains("large") && hold.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(10));
        }
        Response::ranged(req, MODEL_BYTES, "application/octet-stream")
    })
}

#[test]
fn a_model_is_chosen_in_the_list_and_the_old_one_works_until_it_is_here() {
    let hold = Arc::new(AtomicBool::new(true));
    let server = holding_server(hold.clone());
    let hears = Arc::new(Hears::default());
    let env = ai_env(&server, hears.clone());
    install_choosing_maker(&env);
    // No settings form shows it: the list is the choice.
    let schema: serde_json::Value = serde_json::from_str(&env.summary(MAKER).settings_schema_json).unwrap();
    assert!(schema["properties"].get("model").is_none() && schema["properties"].get("mode").is_some());
    assert_eq!(setting(&env), "base");
    assert!(until(
        Duration::from_secs(20),
        || matches!(need(&env), AiLyricsNeed::Model { id, .. } if id == "base")
    ));
    assert_eq!(marks(&env), (vec!["base".to_owned()], vec![]));

    // Nothing is here: the one chosen is the one needed, and its download begins.
    env.run(
        Command::ChooseSpeechModel { id: "tiny".into() },
        |e| matches!(e, Event::AiLyrics(a) if a.need == AiLyricsNeed::Nothing),
    );
    assert_eq!(
        (setting(&env), marks(&env)),
        ("tiny".into(), (vec!["tiny".into()], vec![]))
    );
    assert!(ready(&env, "tiny"));

    // Another, larger: Tiny goes on making lyrics while it downloads.
    env.run(
        Command::ChooseSpeechModel { id: "large".into() },
        |e| matches!(e, Event::AiLyrics(a) if a.models.iter().any(|m| m.next)),
    );
    assert!(matches!(
        row(&env, "large").state,
        SpeechModelStatus::Downloading { .. }
    ));
    assert_eq!(
        (setting(&env), marks(&env)),
        ("tiny".into(), (vec!["tiny".into()], vec!["large".into()]))
    );
    // (With `tiny` the test plugin makes them by itself.)
    env.core.send(Command::PlayTracks {
        tracks: vec![TrackRef::File(tone(&env, "invented-tone.wav"))],
        start: 0,
    });
    wait_for(
        &env.events,
        Duration::from_secs(60),
        |e| matches!(e, Event::Lyrics(l) if matches!(l.source, Some(LyricsSource::Made { .. }))),
    );
    assert_eq!(hears.calls.load(Ordering::SeqCst), 1);

    // Here at last: it is used from now on.
    hold.store(false, Ordering::SeqCst);
    assert!(until(Duration::from_secs(20), || marks(&env)
        == (vec!["large".into()], vec![])));
    assert!(until(Duration::from_secs(20), || setting(&env) == "large"));
    assert!(until(Duration::from_secs(20), || need(&env) == AiLyricsNeed::Nothing));

    // Settings sent by a form, which does not know the model, leave it as it is.
    env.settings(
        MAKER,
        json!({ "mode": "on-device", "other_url": "https://elsewhere.invalid" }),
    );
    assert_eq!(setting(&env), "large");

    // Kept over a restart.
    let env = env.restart_with(|c| {
        c.pro = ProConfig {
            preview: true,
            ..no_pro()
        };
        c.speech = Some(Arc::new(Hears::default()) as Arc<dyn Recognizer>);
        c.speech_store = Some(ModelStore::with_models(
            c.data_dir.join("speech-models"),
            "http://127.0.0.1:9/models",
            models(),
        ));
        c.update_url = "http://127.0.0.1:9/releases".into();
    });
    assert!(until(Duration::from_secs(20), || need(&env) == AiLyricsNeed::Nothing));
    assert_eq!(
        (setting(&env), marks(&env)),
        ("large".into(), (vec!["large".into()], vec![]))
    );

    // Deleted while in use: the one that is left works on.
    env.run(
        Command::DeleteSpeechModel { id: "large".into() },
        |e| matches!(e, Event::AiLyrics(a) if a.models.iter().any(|m| m.id == "tiny" && m.in_use)),
    );
    assert!(until(Duration::from_secs(20), || setting(&env) == "tiny"));
    assert!(until(Duration::from_secs(20), || need(&env) == AiLyricsNeed::Nothing));
    // The last one deleted: it is what is needed again.
    env.run(Command::DeleteSpeechModel { id: "tiny".into() }, |e| {
        matches!(e, Event::AiLyrics(a) if matches!(&a.need, AiLyricsNeed::Model { id, .. } if id == "tiny"))
    });
    assert_eq!(
        env.fails(Command::ChooseSpeechModel { id: "huge".into() }),
        "there is no model \"huge\""
    );
}

#[test]
fn why_a_download_failed_is_said_in_the_persons_language() {
    let server = TestServer::start(|_| Response::new(404, ""));
    let env = ai_env(&server, Arc::new(Hears::default()));
    let why = |language: &str| {
        env.core.set_language(language);
        // The list may still come once more as it was after the last failure: only what comes after
        // this download began counts.
        let (mut began, mut why) = (false, None);
        let id = "tiny".into();
        env.run(Command::DownloadSpeechModel { id }, |e| {
            if let Event::AiLyrics(a) = e {
                match &a.models[0].state {
                    SpeechModelStatus::Downloading { .. } => began = true,
                    SpeechModelStatus::Failed { message } if began => why = Some(message.clone()),
                    _ => {}
                }
            }
            why.is_some()
        });
        why
    };
    assert_eq!(
        why("ja-JP").as_deref(),
        Some("モデルがサーバーにありません（HTTP 404）")
    );
    assert_eq!(why("zh-TW").as_deref(), Some("伺服器上沒有此模型（HTTP 404）"));
    assert_eq!(
        why("en").as_deref(),
        Some("the model is not on the server (HTTP 404)")
    );
}

#[test]
fn a_choice_waits_over_a_restart_and_goes_on_where_the_download_stopped() {
    let hold = Arc::new(AtomicBool::new(true));
    let server = holding_server(hold.clone());
    let env = ai_env(&server, Arc::new(Hears::default()));
    install_choosing_maker(&env);
    env.run(
        Command::ChooseSpeechModel { id: "base".into() },
        |e| matches!(e, Event::AiLyrics(a) if a.models.iter().any(|m| m.id == "base" && m.state == SpeechModelStatus::Ready)),
    );
    let chosen =
        |e: &Event| matches!(e, Event::AiLyrics(a) if a.models.iter().any(|m| m.id == "large" && m.next));
    env.run(Command::ChooseSpeechModel { id: "large".into() }, chosen);
    // Cancelled, the choice is taken back; the one in use stays.
    env.run(
        Command::CancelSpeechModelDownload { id: "large".into() },
        |e| matches!(e, Event::AiLyrics(a) if a.models.iter().all(|m| !m.next)),
    );
    hold.store(false, Ordering::SeqCst);
    assert!(until(Duration::from_secs(20), || row(&env, "large").state
        == SpeechModelStatus::NotDownloaded));
    assert_eq!(marks(&env), (vec!["base".into()], vec![]));
    hold.store(true, Ordering::SeqCst);
    env.run(Command::ChooseSpeechModel { id: "large".into() }, chosen);

    // The app is closed meanwhile, with a part of the file there.
    let half = MODEL_BYTES.len() / 2;
    let part = env.dir.path().join("data/speech-models/test-large.bin.part");
    let base = format!("{}/models", server.url());
    let again = move |c: &mut Config| {
        // The core that ended stopped its download, which had brought nothing yet.
        hold.store(false, Ordering::SeqCst);
        assert!(until(Duration::from_secs(20), || !part.exists()));
        std::fs::write(&part, &MODEL_BYTES[..half]).unwrap();
        c.pro = ProConfig {
            preview: true,
            ..no_pro()
        };
        c.speech = Some(Arc::new(Hears::default()) as Arc<dyn Recognizer>);
        c.speech_store = Some(ModelStore::with_models(
            c.data_dir.join("speech-models"),
            &base,
            models(),
        ));
        c.update_url = "http://127.0.0.1:9/releases".into();
    };
    let env = env.restart_with(again);
    assert!(until(Duration::from_secs(20), || ready(&env, "base")));
    // Nothing downloads by itself, and nothing is forgotten.
    let large = row(&env, "large");
    assert_eq!(
        (large.state, large.kept_bytes, large.next),
        (SpeechModelStatus::NotDownloaded, half as u64, true)
    );
    assert_eq!(setting(&env), "base");
    let asked = server.count("/models/test-large.bin");
    env.run(
        Command::DownloadSpeechModel { id: "large".into() },
        |e| matches!(e, Event::AiLyrics(a) if a.models.iter().any(|m| m.id == "large" && m.in_use)),
    );
    let requests = server.with_path("/models/test-large.bin");
    assert_eq!(requests.len(), asked + 1);
    assert_eq!(
        requests.last().unwrap().header("range"),
        Some(format!("bytes={half}-").as_str()),
        "the rest alone"
    );
    assert!(until(Duration::from_secs(20), || setting(&env) == "large"));
    assert_eq!(row(&env, "large").kept_bytes, 0);
}

#[test]
fn settings_from_before_and_what_a_device_is_offered() {
    let server = model_server();
    let env = ai_env(&server, Arc::new(Hears::default()));
    install_choosing_maker(&env);
    env.run(
        Command::ChooseSpeechModel { id: "base".into() },
        |e| matches!(e, Event::AiLyrics(a) if a.models.iter().any(|m| m.id == "base" && m.state == SpeechModelStatus::Ready)),
    );
    let base = row(&env, "base");
    assert_eq!(
        (base.note, base.memory_bytes, base.languages, base.language),
        (Some(ModelNote::Quick), 400_000_000, 99, None)
    );
    // The earlier version's form could name a model without downloading it: the one that is here
    // works, and the one named is wished for.
    env.run(
        Command::SetPluginSettings {
            id: MAKER.into(),
            settings_json: json!({ "mode": "on-device", "model": "large" }).to_string(),
        },
        |e| matches!(e, Event::AiLyrics(a) if a.models.iter().any(|m| m.id == "large" && m.next)),
    );
    assert!(until(Duration::from_secs(20), || setting(&env) == "base"));
    assert!(until(Duration::from_secs(20), || need(&env) == AiLyricsNeed::Nothing));
    assert_eq!(
        server.count("/models/test-large.bin"),
        0,
        "nobody asked for a download"
    );

    // On a phone with little memory the largest is not offered, unless it is chosen.
    let phone = |c: &mut Config| {
        c.pro = ProConfig {
            preview: true,
            ..no_pro()
        };
        c.speech = Some(Arc::new(Hears::default()) as Arc<dyn Recognizer>);
        c.speech_store = Some(ModelStore::with_models(
            c.data_dir.join("speech-models"),
            "http://127.0.0.1:9/models",
            models(),
        ));
        c.update_url = "http://127.0.0.1:9/releases".into();
        c.computer = Some(Device {
            memory_bytes: Some(6_000_000_000),
            cores: 8,
            phone: true,
        });
    };
    let listed = |env: &Env| {
        let models = env.core.snapshot().ai_lyrics.models.clone();
        models.into_iter().map(|m| m.id).collect::<Vec<_>>()
    };
    let env = env.restart_with(phone);
    assert!(until(Duration::from_secs(20), || ready(&env, "base")));
    assert_eq!(listed(&env), ["tiny", "base", "large"], "it is wished for");
    env.run(
        Command::DeleteSpeechModel { id: "large".into() },
        |e| matches!(e, Event::AiLyrics(a) if a.models.len() == 2),
    );
    assert_eq!(listed(&env), ["tiny", "base"]);
    let recommended: Vec<String> = env
        .core
        .snapshot()
        .ai_lyrics
        .models
        .iter()
        .filter(|m| m.recommended)
        .map(|m| m.id.clone())
        .collect();
    assert_eq!(recommended, ["base"]);

    // A build that cannot recognise offers none, and the plugin says so instead of asking for one.
    let env = env.restart_with(|c| {
        phone(c);
        c.speech = None;
    });
    assert!(until(Duration::from_secs(20), || matches!(
        need(&env),
        AiLyricsNeed::Unavailable { .. }
    )));
    assert!(listed(&env).is_empty());
}
