//! AI Sorting in the real plugin host (the testkit builds, packs and
//! installs it): languages, moods through the app's text model (a stand-in
//! here, as no model is downloaded in tests), the plan and Pro gating.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use jf_plugin_host::{
    CallError, PluginError, SortFacet, SortJob, SortNeed, SortSong, TextAccess, TextFailure, TextModel,
};
use jf_plugin_testkit::*;

fn env() -> (Env, String) {
    let env = Env::new();
    let info = env.install_crate(Path::new(env!("CARGO_MANIFEST_DIR")), "jf-ai-sorting");
    env.host.set_pro(true);
    (env, info.id)
}

fn granite(ready: bool) -> TextModel {
    TextModel {
        id: "granite-107m-multilingual".into(),
        name: "Granite Multilingual".into(),
        bytes: 70 << 20,
        ready,
        dimensions: 4,
        max_tokens: 256,
    }
}

/// Everything the plugin tells people is there in every language (plugin API 1.8).
#[test]
fn what_it_says_is_in_every_language() {
    check_words(Path::new(env!("CARGO_MANIFEST_DIR")), &[]);
}

/// A stand-in for the text model: one dimension per mood, counting the
/// mood's words in the text.
struct Keywords;

const MOODS: [&[&str]; 4] = [
    &["calm", "quiet", "peaceful", "安静", "静か"],
    &["dance", "party", "happy", "energy", "跳舞"],
    &["tears", "cry", "lonely", "sad", "泪", "涙"],
    &["love", "romantic", "爱", "好き", "사랑"],
];

impl TextAccess for Keywords {
    fn embed(
        &self,
        _model: &str,
        texts: &[String],
        _cancel: &AtomicBool,
    ) -> Result<Vec<Vec<f32>>, TextFailure> {
        Ok(texts
            .iter()
            .map(|t| {
                let lower = t.to_lowercase();
                let v: Vec<f32> = MOODS
                    .iter()
                    .map(|w| w.iter().filter(|w| lower.contains(*w)).count() as f32)
                    .collect();
                let n = v.iter().map(|x| x * x).sum::<f32>().sqrt();
                v.into_iter().map(|x| if n > 0.0 { x / n } else { 0.0 }).collect()
            })
            .collect())
    }
}

/// [`Keywords`], counting the texts it embeds, and the models asked for.
#[derive(Default)]
struct Counting(std::sync::Mutex<usize>, std::sync::Mutex<Vec<String>>);

impl TextAccess for Counting {
    fn embed(
        &self,
        model: &str,
        texts: &[String],
        cancel: &AtomicBool,
    ) -> Result<Vec<Vec<f32>>, TextFailure> {
        *self.0.lock().unwrap() += texts.len();
        self.1.lock().unwrap().push(model.to_owned());
        Keywords.embed(model, texts, cancel)
    }
}

struct Missing;

impl TextAccess for Missing {
    fn embed(
        &self,
        model: &str,
        _texts: &[String],
        _cancel: &AtomicBool,
    ) -> Result<Vec<Vec<f32>>, TextFailure> {
        Err(TextFailure::ModelMissing(model.to_owned()))
    }
}

fn song(key: u32, title: &str, lyrics: Option<&str>) -> SortSong {
    SortSong {
        key,
        title: title.into(),
        lyrics: lyrics.map(str::to_owned),
        ..SortSong::default()
    }
}

fn job(facet: SortFacet, songs: Vec<SortSong>, access: Arc<dyn TextAccess>) -> SortJob {
    SortJob {
        facet,
        songs,
        access,
        cancel: Arc::new(AtomicBool::new(false)),
    }
}

#[test]
fn languages_from_lyrics_and_titles() {
    let (env, id) = env();
    let songs = vec![
        song(1, "声", Some("君の声が聞こえる夜に僕は歩いていく")),
        song(2, "밤", Some("너를 기다리는 밤이 길어")),
        song(3, "晴天", None),
        song(4, "Night Drive (Instrumental)", None),
        song(5, "等", Some("我哋喺度等緊你，佢唔會嚟")),
    ];
    let verdicts = recv(
        env.host
            .sort_songs(&id, job(SortFacet::Language, songs, Arc::new(Missing))),
    )
    .unwrap();
    let groups: Vec<&str> = verdicts.iter().map(|v| v.group.as_str()).collect();
    assert_eq!(groups, ["ja", "ko", "zh", "zxx", "yue"]);
    // Cantonese off: Chinese.
    env.settings(&id, serde_json::json!({ "cantonese": false }));
    let verdicts = recv(env.host.sort_songs(
        &id,
        job(
            SortFacet::Language,
            vec![song(5, "等", Some("我哋喺度等緊你，佢唔會嚟"))],
            Arc::new(Missing),
        ),
    ))
    .unwrap();
    assert_eq!(verdicts[0].group, "zh");
}

#[test]
fn moods_through_the_text_model_and_the_plan() {
    let (env, id) = env();
    let plan = recv(env.host.sorter_plan(&id)).unwrap();
    assert!(
        matches!(plan.facets[2].need, SortNeed::Unavailable(_)),
        "{plan:?}"
    );
    env.host.set_text_models(vec![granite(false)]);
    let plan = recv(env.host.sorter_plan(&id)).unwrap();
    assert_eq!(
        plan.facets[2].need,
        SortNeed::Model("granite-107m-multilingual".into())
    );
    env.host.set_text_models(vec![granite(true)]);
    let plan = recv(env.host.sorter_plan(&id)).unwrap();
    assert_eq!(plan.facets[2].need, SortNeed::Nothing);
    assert_eq!(plan.engine, "Granite Multilingual on this device");
    assert!(plan.lyrics);

    let songs = vec![
        song(1, "Rain", Some("tears fall and I cry\nso lonely tonight")),
        song(
            2,
            "Friday",
            Some("we dance at the party\nhappy and full of energy"),
        ),
        song(3, "你", Some("我爱你\n爱你一万年")),
        song(4, "Notes", Some("the meeting starts at nine")),
        song(5, "Untitled", None),
    ];
    let verdicts = recv(
        env.host
            .sort_songs(&id, job(SortFacet::Mood, songs, Arc::new(Keywords))),
    )
    .unwrap();
    let groups: Vec<&str> = verdicts.iter().map(|v| v.group.as_str()).collect();
    assert_eq!(groups, ["sad", "upbeat", "romantic", "unclear", "no-lyrics"]);

    let missing = recv(env.host.sort_songs(
        &id,
        job(
            SortFacet::Mood,
            vec![song(1, "Rain", Some("tears"))],
            Arc::new(Missing),
        ),
    ));
    let Err(CallError::Plugin(PluginError::Service(why))) = missing else {
        panic!("{missing:?}");
    };
    assert_eq!(
        why,
        "The Granite Multilingual model is not downloaded. Download it in AI Sorting's settings."
    );
    env.host.set_language("ja-JP");
    assert_eq!(
        env.host.say(&id, &why),
        "Granite Multilingual モデルはダウンロードされていません。AI 分類の設定でダウンロードしてください。"
    );
}

#[test]
fn a_second_batch_does_not_embed_the_anchors_again() {
    let (env, id) = env();
    env.host.set_text_models(vec![granite(true)]);
    let counting = Arc::new(Counting::default());
    let embedded = || *counting.0.lock().unwrap();
    let batch = |key| {
        let songs = vec![song(key, "Rain", Some("tears fall and I cry\nso lonely tonight"))];
        recv(
            env.host
                .sort_songs(&id, job(SortFacet::Mood, songs, counting.clone())),
        )
        .unwrap()
    };
    // The first batch embeds the anchors and its song.
    assert_eq!(batch(1)[0].group, "sad");
    let first = embedded();
    assert!(first > 100, "{first}");
    // The next runs in an instance of its own and finds the prototypes in
    // kv: it embeds its song alone.
    assert_eq!(batch(2)[0].group, "sad");
    assert_eq!(embedded() - first, 1);
}

#[test]
fn the_model_its_settings_name_reads() {
    let (env, id) = env();
    let info = env.host.plugin(&id).unwrap();
    assert_eq!(info.text_model_setting.as_deref(), Some("model"));
    assert_eq!(info.settings["model"], "granite-107m-multilingual");
    let other = |ready| TextModel {
        id: "another".into(),
        name: "Another".into(),
        ..granite(ready)
    };
    let plan = || recv(env.host.sorter_plan(&id)).unwrap();
    let asked = Arc::new(Counting::default());
    let sort = |facet| {
        let songs = vec![song(1, "Rain", Some("tears fall and I cry\nso lonely tonight"))];
        recv(env.host.sort_songs(&id, job(facet, songs, asked.clone()))).unwrap()
    };

    // The other model is the one it needs, whatever else is there.
    env.settings(&id, serde_json::json!({ "model": "another" }));
    env.host.set_text_models(vec![granite(true), other(false)]);
    assert_eq!(plan().facets[2].need, SortNeed::Model("another".into()));
    assert_eq!(plan().engine, "Another on this device");
    env.host.set_text_models(vec![granite(true), other(true)]);
    assert_eq!(plan().facets[2].need, SortNeed::Nothing);
    assert_eq!(sort(SortFacet::Mood)[0].group, "sad");
    assert!(asked.1.lock().unwrap().iter().all(|model| model == "another"));

    // And back: each model has prototypes of its own, so the anchors are read again once.
    let (texts, calls) = (*asked.0.lock().unwrap(), asked.1.lock().unwrap().len());
    env.settings(&id, serde_json::json!({ "model": "granite-107m-multilingual" }));
    assert_eq!(sort(SortFacet::Mood)[0].group, "sad");
    assert!(*asked.0.lock().unwrap() - texts > 100);
    assert!(
        asked.1.lock().unwrap()[calls..]
            .iter()
            .all(|model| model == "granite-107m-multilingual")
    );
}

#[test]
fn sorting_needs_pro() {
    let (env, id) = env();
    env.host.set_pro(false);
    assert!(matches!(
        recv(env.host.sorter_plan(&id)),
        Err(CallError::ProRequired)
    ));
    let refused = recv(env.host.sort_songs(
        &id,
        job(
            SortFacet::Language,
            vec![song(1, "晴天", None)],
            Arc::new(Missing),
        ),
    ));
    assert!(matches!(refused, Err(CallError::ProRequired)));
}
