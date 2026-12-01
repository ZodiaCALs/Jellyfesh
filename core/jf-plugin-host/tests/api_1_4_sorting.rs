//! Plugin API 1.4, grouping songs (ADR-0030): the `sorter` export and the
//! `text` import. Pro gating, the permission, `text.embed` only inside
//! `sorter.classify` (with its caps on texts), the call's own limits (CPU
//! without the time spent embedding), cancellation, and the checks on what
//! the plugin answers.

mod common;

use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use common::*;
use jf_plugin_host::{
    CallError, Limits, SortFacet, SortJob, SortNeed, SortSong, TextAccess, TextFailure, TextModel,
};

const SORTER: &str = "org.jellyfesh.test.sorter";
const SCHEMA: &str = r#"{ "type": "object", "properties": {} }"#;

fn manifest(permissions: &str) -> String {
    format!(
        "id = {SORTER:?}\nname = \"Test Sorter\"\nversion = \"1.0.0\"\napi_version = \"1.4\"\n\
         author = \"Jellyfesh tests\"\ncapabilities = [\"sort_songs\"]\nplayback_mode = \"stream\"\n\
         permissions = [{permissions}]\n\n[settings]\nschema = \"settings.schema.json\"\n"
    )
}

fn env_with(limits: Limits, permissions: &str) -> Env {
    let env = Env::with_limits(limits);
    env.install_with("sorter", &manifest(permissions), SORTER, SCHEMA, &[]);
    env.host.set_pro(true);
    env
}

/// The app's text model as the core would serve it: every vector is the
/// text's length, four times.
#[derive(Default)]
struct FakeText {
    delay: Duration,
    calls: Mutex<Vec<(String, Vec<String>)>>,
}

impl TextAccess for FakeText {
    fn embed(
        &self,
        model: &str,
        texts: &[String],
        cancel: &AtomicBool,
    ) -> Result<Vec<Vec<f32>>, TextFailure> {
        self.calls
            .lock()
            .unwrap()
            .push((model.to_owned(), texts.to_vec()));
        let until = std::time::Instant::now() + self.delay;
        while std::time::Instant::now() < until {
            if cancel.load(Ordering::Relaxed) {
                return Err(TextFailure::Cancelled);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        if cancel.load(Ordering::Relaxed) {
            return Err(TextFailure::Cancelled);
        }
        Ok(texts.iter().map(|t| vec![t.len() as f32; 4]).collect())
    }
}

fn ready_model() -> TextModel {
    TextModel {
        id: "m".into(),
        name: "Test Model".into(),
        bytes: 1,
        ready: true,
        dimensions: 4,
        max_tokens: 256,
    }
}

fn song(key: u32, title: &str) -> SortSong {
    SortSong {
        key,
        title: title.into(),
        artist: Some("Invented Artist".into()),
        ..SortSong::default()
    }
}

fn job(songs: Vec<SortSong>, access: &Arc<FakeText>) -> SortJob {
    SortJob {
        facet: SortFacet::Mood,
        songs,
        access: access.clone(),
        cancel: Arc::new(AtomicBool::new(false)),
    }
}

#[test]
fn sorting_is_a_pro_capability() {
    let env = env_with(Limits::default(), "\"text\"");
    env.host.set_pro(false);
    let access = Arc::new(FakeText::default());
    assert!(matches!(
        recv(env.host.sorter_plan(SORTER)),
        Err(CallError::ProRequired)
    ));
    assert!(matches!(
        recv(env.host.sort_songs(SORTER, job(vec![song(1, "Pop")], &access))),
        Err(CallError::ProRequired)
    ));
    assert!(access.calls.lock().unwrap().is_empty());
}

#[test]
fn the_text_model_works_only_inside_classify_and_with_the_permission() {
    let env = env_with(Limits::default(), "\"text\"");
    let plan = recv(env.host.sorter_plan(SORTER)).unwrap();
    assert_eq!(plan.engine, "Test Sorter (unavailable)");
    assert_eq!(plan.facets[1].need, SortNeed::Model("m".into()));
    env.host.set_text_models(vec![ready_model()]);
    assert_eq!(
        recv(env.host.sorter_plan(SORTER)).unwrap().facets[1].need,
        SortNeed::Nothing
    );

    let undeclared = env_with(Limits::default(), "");
    undeclared.host.set_text_models(vec![ready_model()]);
    let plan = recv(undeclared.host.sorter_plan(SORTER)).unwrap();
    assert_eq!(plan.engine, "Test Sorter (not-declared)");
    // Without the permission, text.models lists nothing.
    assert_eq!(plan.facets[1].need, SortNeed::Model("m".into()));
    let access = Arc::new(FakeText::default());
    let verdicts = recv(
        undeclared
            .host
            .sort_songs(SORTER, job(vec![song(1, "do:embed")], &access)),
    )
    .unwrap();
    assert_eq!(verdicts[0].group, "not-declared");
    assert!(access.calls.lock().unwrap().is_empty());
}

#[test]
fn classify_embeds_through_the_access_and_its_answers_are_checked() {
    let env = env_with(Limits::default(), "\"text\"");
    let access = Arc::new(FakeText::default());
    let songs = vec![
        song(7, "do:embed"),
        song(3, "Pop"),
        song(9, "do:nan"),
        song(4, "do:embed-many"),
        song(5, "do:embed-long"),
    ];
    let verdicts = recv(env.host.sort_songs(SORTER, job(songs, &access))).unwrap();
    let got: Vec<(u32, &str)> = verdicts.iter().map(|v| (v.key, v.group.as_str())).collect();
    assert_eq!(
        got,
        [
            (7, "dims:4"),
            (3, "pop"),
            (9, "nan"),
            (4, "too-large"),
            (5, "too-large")
        ]
    );
    // The second text was the artist: its length came back in the vector, clamped to 0–1.
    assert_eq!(verdicts[0].confidence, 1.0);
    assert_eq!(verdicts[2].confidence, 0.0, "NaN becomes 0");
    let calls = access.calls.lock().unwrap().clone();
    assert_eq!(
        calls,
        [(
            "m".to_owned(),
            vec!["do:embed".to_owned(), "Invented Artist".to_owned()]
        )]
    );

    let refused = recv(
        env.host
            .sort_songs(SORTER, job(vec![song(1, "do:wrong-count")], &access)),
    );
    assert!(
        matches!(refused, Err(CallError::InvalidResponse(_))),
        "{refused:?}"
    );
    let too_many: Vec<SortSong> = (0..65).map(|i| song(i, "Pop")).collect();
    assert!(matches!(
        recv(env.host.sort_songs(SORTER, job(too_many, &access))),
        Err(CallError::InvalidResponse(_))
    ));
    // Lyrics are cut at 8 KiB.
    let mut long = song(1, "do:lyrics");
    long.lyrics = Some("我".repeat(4000));
    let verdicts = recv(env.host.sort_songs(SORTER, job(vec![long], &access))).unwrap();
    assert_eq!(verdicts[0].group, "lyrics:8190");
}

#[test]
fn time_spent_embedding_does_not_count_but_spinning_does() {
    let limits = Limits {
        sort_cpu: Duration::from_millis(150),
        ..Limits::default()
    };
    let env = env_with(limits, "\"text\"");
    let slow = Arc::new(FakeText {
        delay: Duration::from_millis(300),
        ..FakeText::default()
    });
    let songs = vec![song(1, "do:embed"), song(2, "do:embed"), song(3, "do:embed")];
    let verdicts = recv(env.host.sort_songs(SORTER, job(songs, &slow))).unwrap();
    assert!(verdicts.iter().all(|v| v.group == "dims:4"));
    let spin = recv(env.host.sort_songs(SORTER, job(vec![song(1, "do:spin")], &slow)));
    assert!(matches!(spin, Err(CallError::CpuLimit)), "{spin:?}");
}

#[test]
fn cancelling_stops_a_classify() {
    let env = env_with(Limits::default(), "\"text\"");
    let access = Arc::new(FakeText {
        delay: Duration::from_millis(50),
        ..FakeText::default()
    });
    let job = job(vec![song(1, "do:wait")], &access);
    let cancel = job.cancel.clone();
    let reply = env.host.sort_songs(SORTER, job);
    std::thread::sleep(Duration::from_millis(400));
    cancel.store(true, Ordering::Relaxed);
    assert!(matches!(recv(reply), Err(CallError::Cancelled)));
}
