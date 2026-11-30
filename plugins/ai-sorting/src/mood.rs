//! The mood of a song (ADR-0030 §4): Calm, Upbeat, Sad or Romantic.
//!
//! * Instrumental (lyrics or title say so): `zxx`.
//! * Lyrics: their chunks are embedded and averaged (weighted by length);
//!   the vector is scored against each mood's prototype, the mean of anchor
//!   phrases written for this plugin in English, Chinese, Japanese and
//!   Korean. The scores go through a softmax; the top mood wins when it
//!   leads an even share and the runner-up clearly, and it is one the person
//!   groups by; otherwise `unclear`. A tagged style shifts energy a little.
//! * No lyrics: the title alone, with a stricter lead; otherwise
//!   `no-lyrics`.
//!
//! The thresholds are first values: CI's evaluation passages set them
//! (ADR-0030, Tests).

use serde::Deserialize;

use crate::style::from_genres;
use crate::text::{chunks, clean_lyrics, lyrics_say_instrumental, title_says_instrumental};
use crate::{Basis, Embed, EmbedError, Settings, Song, Verdict, dot, embed_all};

/// A mood people group by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mood {
    Calm,
    Upbeat,
    Sad,
    Romantic,
}

impl Mood {
    pub const ALL: [Mood; 4] = [Mood::Calm, Mood::Upbeat, Mood::Sad, Mood::Romantic];

    /// The group key.
    pub fn key(self) -> &'static str {
        match self {
            Mood::Calm => "calm",
            Mood::Upbeat => "upbeat",
            Mood::Sad => "sad",
            Mood::Romantic => "romantic",
        }
    }
}

/// The softmax's temperature, in cosine units.
const TEMPERATURE: f32 = 0.05;
/// How far over an even share the top mood must be, from lyrics…
const LYRICS_LEAD: f32 = 0.10;
/// …and from a title alone.
const TITLE_LEAD: f32 = 0.25;
/// How far the top mood must lead the runner-up.
const MARGIN: f32 = 0.05;
/// What a tagged style adds to Upbeat or Calm, in cosine units.
const ENERGY: f32 = 0.02;

/// Anchor phrases, written for this plugin (not taken from any song).
const ANCHORS: [(Mood, &[&str]); 4] = [
    (
        Mood::Calm,
        &[
            "a calm and peaceful song",
            "gentle, quiet and relaxing",
            "slow and soothing, like a lullaby",
            "安静、平和、让人放松的歌",
            "温柔而宁静的旋律",
            "安靜、平和、讓人放鬆的歌",
            "穏やかで静かな、心が落ち着く歌",
            "ゆったりとした優しい歌",
            "잔잔하고 평화로운 노래",
            "조용하고 편안한 노래",
        ],
    ),
    (
        Mood::Upbeat,
        &[
            "a happy, upbeat song full of energy",
            "let's dance and party all night",
            "cheerful, bright and powerful, turn it up",
            "快乐、充满活力的歌",
            "一起跳舞，嗨起来",
            "快樂、充滿活力的歌",
            "明るくて元気が出る歌",
            "ノリノリで踊りたくなる曲",
            "신나고 밝은 노래",
            "에너지 넘치는 댄스곡",
        ],
    ),
    (
        Mood::Sad,
        &[
            "a sad song about loss and tears",
            "heartbroken, lonely and missing you",
            "a painful goodbye, crying alone",
            "悲伤、心碎、流泪的歌",
            "失恋以后一个人哭",
            "悲傷、心碎、流淚的歌",
            "悲しくて涙が止まらない歌",
            "失恋の痛みと寂しさ",
            "슬프고 눈물 나는 노래",
            "이별의 아픔과 외로움",
        ],
    ),
    (
        Mood::Romantic,
        &[
            "a romantic love song",
            "I love you, hold me close tonight",
            "sweet love and tender feelings",
            "浪漫的情歌",
            "我爱你，想永远和你在一起",
            "我愛你，想永遠和你在一起",
            "ロマンチックなラブソング",
            "君が好き、ずっとそばにいたい",
            "달콤하고 로맨틱한 사랑 노래",
            "사랑해, 영원히 함께하고 싶어",
        ],
    ),
];

/// Anchors for the styles whose lyrics say something about them.
const STYLE_ANCHORS: [(&str, &[&str]); 8] = [
    (
        "hip-hop",
        &[
            "rap verses full of rhymes over a beat",
            "说唱，押韵的歌词",
            "ラップのリリック",
            "랩 가사와 라임",
        ],
    ),
    (
        "rock",
        &[
            "loud guitars and a rebel rock anthem",
            "摇滚乐队的呐喊",
            "ロックバンドの叫び",
            "록 밴드의 외침",
        ],
    ),
    (
        "metal",
        &[
            "dark, violent and screaming heavy metal",
            "重金属的嘶吼",
            "ヘヴィメタルの絶叫",
            "헤비메탈의 절규",
        ],
    ),
    (
        "electronic",
        &[
            "club beats and electronic dance music",
            "电子舞曲",
            "クラブで流れるエレクトロ",
            "클럽 일렉트로닉 음악",
        ],
    ),
    (
        "country",
        &[
            "a country song about trucks, whiskey and small towns",
            "美国乡村音乐",
            "カントリーソング",
            "컨트리 음악",
        ],
    ),
    (
        "folk",
        &[
            "a simple folk ballad with an acoustic guitar",
            "民谣吉他弹唱",
            "フォークソングの弾き語り",
            "통기타 포크송",
        ],
    ),
    (
        "rnb",
        &[
            "smooth soulful R&B about love",
            "节奏布鲁斯情歌",
            "R&Bのラブソング",
            "알앤비 사랑 노래",
        ],
    ),
    (
        "pop",
        &[
            "a catchy pop song with a sing-along chorus",
            "流行歌曲的副歌",
            "キャッチーなポップソング",
            "중독성 있는 팝송",
        ],
    ),
];

/// The prototypes, made with one model and kept while it stays the same.
#[derive(Debug, Default)]
pub struct Prototypes {
    model: String,
    moods: Vec<(String, Vec<f32>)>,
    styles: Vec<(String, Vec<f32>)>,
}

impl Prototypes {
    pub fn new() -> Prototypes {
        Prototypes::default()
    }

    fn reset_for(&mut self, model: &dyn Embed) {
        if self.model != model.model() {
            *self = Prototypes {
                model: model.model().to_owned(),
                ..Prototypes::default()
            };
        }
    }

    /// The four moods' prototypes, in [`Mood::ALL`]'s order.
    pub(crate) fn moods(&mut self, model: &mut dyn Embed) -> Result<Vec<(String, Vec<f32>)>, EmbedError> {
        self.reset_for(model);
        if self.moods.is_empty() {
            let groups: Vec<(String, &[&str])> =
                ANCHORS.iter().map(|(m, a)| (m.key().to_owned(), *a)).collect();
            self.moods = build(model, &groups)?;
        }
        Ok(self.moods.clone())
    }

    /// The guessable styles' prototypes.
    pub(crate) fn styles(&mut self, model: &mut dyn Embed) -> Result<Vec<(String, Vec<f32>)>, EmbedError> {
        self.reset_for(model);
        if self.styles.is_empty() {
            let groups: Vec<(String, &[&str])> =
                STYLE_ANCHORS.iter().map(|(s, a)| ((*s).to_owned(), *a)).collect();
            self.styles = build(model, &groups)?;
        }
        Ok(self.styles.clone())
    }
}

/// Each group's mean anchor vector, normalised.
fn build(model: &mut dyn Embed, groups: &[(String, &[&str])]) -> Result<Vec<(String, Vec<f32>)>, EmbedError> {
    let texts: Vec<String> = groups
        .iter()
        .flat_map(|(_, a)| a.iter().map(|t| (*t).to_owned()))
        .collect();
    let vectors = embed_all(model, &texts)?;
    let mut at = 0;
    Ok(groups
        .iter()
        .map(|(key, anchors)| {
            let mean = mean(&vectors[at..at + anchors.len()], None);
            at += anchors.len();
            (key.clone(), mean)
        })
        .collect())
}

/// The normalised mean of `vectors`, weighted when weights are given.
fn mean(vectors: &[Vec<f32>], weights: Option<&[f32]>) -> Vec<f32> {
    let mut sum = vec![0f32; vectors.first().map_or(0, Vec::len)];
    for (i, v) in vectors.iter().enumerate() {
        let w = weights.map_or(1.0, |w| w[i]);
        for (s, x) in sum.iter_mut().zip(v) {
            *s += w * x;
        }
    }
    let norm = sum.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm > 0.0 {
        sum.iter_mut().for_each(|x| *x /= norm);
    }
    sum
}

/// A song's vector, and whether it came from its lyrics (else its title).
pub(crate) type SongVector = (Vec<f32>, bool);

/// Each song's vector; `None` for a song with neither lyrics nor a title.
pub(crate) fn song_vectors(
    songs: &[&Song],
    settings: &Settings,
    model: &mut dyn Embed,
) -> Result<Vec<Option<SongVector>>, EmbedError> {
    let mut texts = Vec::new();
    let mut spans = Vec::new();
    for song in songs {
        let lyric_chunks = song
            .lyrics
            .as_deref()
            .filter(|_| settings.use_lyrics)
            .map(clean_lyrics)
            .filter(|l| !l.is_empty() && !lyrics_say_instrumental(l))
            .map(|l| chunks(&l))
            .unwrap_or_default();
        let start = texts.len();
        let from_lyrics = !lyric_chunks.is_empty();
        if from_lyrics {
            texts.extend(lyric_chunks);
        } else if !song.title.trim().is_empty() {
            texts.push(song.title.trim().to_owned());
        }
        spans.push((start, texts.len(), from_lyrics));
    }
    let vectors = embed_all(model, &texts)?;
    Ok(spans
        .into_iter()
        .map(|(start, end, from_lyrics)| {
            (start < end).then(|| {
                let weights: Vec<f32> = texts[start..end]
                    .iter()
                    .map(|t| t.chars().count() as f32)
                    .collect();
                (mean(&vectors[start..end], Some(&weights)), from_lyrics)
            })
        })
        .collect())
}

/// The prototype `vector` is closest to, when it leads an even share by
/// `lead` and the runner-up by [`MARGIN`]; with its probability.
pub(crate) fn choose(
    vector: &[f32],
    prototypes: &[(String, Vec<f32>)],
    bias: Option<&[f32]>,
    lead: f32,
) -> Option<(String, f32)> {
    if prototypes.len() < 2 {
        return None;
    }
    let scores: Vec<f32> = prototypes
        .iter()
        .enumerate()
        .map(|(i, (_, p))| (dot(vector, p) + bias.map_or(0.0, |b| b[i])) / TEMPERATURE)
        .collect();
    let max = scores.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let exp: Vec<f32> = scores.iter().map(|s| (s - max).exp()).collect();
    let total: f32 = exp.iter().sum();
    let mut order: Vec<(usize, f32)> = exp.iter().map(|e| e / total).enumerate().collect();
    order.sort_by(|a, b| b.1.total_cmp(&a.1));
    let (top, p) = order[0];
    let even = 1.0 / prototypes.len() as f32;
    (p >= even + lead && p - order[1].1 >= MARGIN).then(|| (prototypes[top].0.clone(), p))
}

/// What a tagged style adds to each mood (in [`Mood::ALL`]'s order).
fn energy(song: &Song) -> [f32; 4] {
    match from_genres(&song.genres).as_deref() {
        Some("metal" | "electronic" | "hip-hop" | "rock") => [0.0, ENERGY, 0.0, 0.0],
        Some("classical" | "easy-listening") => [ENERGY, 0.0, 0.0, 0.0],
        _ => [0.0; 4],
    }
}

/// The verdicts for a batch of songs.
pub(crate) fn classify(
    songs: &[Song],
    settings: &Settings,
    model: &mut dyn Embed,
    prototypes: &mut Prototypes,
) -> Result<Vec<Verdict>, EmbedError> {
    let moods = prototypes.moods(model)?;
    let instrumental = |s: &Song| {
        title_says_instrumental(&s.title)
            || s.lyrics
                .as_deref()
                .is_some_and(|l| lyrics_say_instrumental(&clean_lyrics(l)))
    };
    let rest: Vec<&Song> = songs.iter().filter(|s| !instrumental(s)).collect();
    let mut vectors = song_vectors(&rest, settings, model)?.into_iter();
    Ok(songs
        .iter()
        .map(|song| {
            if instrumental(song) {
                return Verdict::new(song.key, "zxx", Basis::Lyrics, 0.9);
            }
            let wanted = |key: &str| settings.moods.iter().any(|m| m.key() == key);
            match vectors.next().flatten() {
                Some((vector, true)) => match choose(&vector, &moods, Some(&energy(song)), LYRICS_LEAD) {
                    Some((mood, p)) if wanted(&mood) => Verdict::new(song.key, mood, Basis::Lyrics, p),
                    _ => Verdict::new(song.key, "unclear", Basis::Lyrics, 0.0),
                },
                Some((vector, false)) => match choose(&vector, &moods, Some(&energy(song)), TITLE_LEAD) {
                    Some((mood, p)) if wanted(&mood) => Verdict::new(song.key, mood, Basis::Title, p),
                    _ => Verdict::new(song.key, "no-lyrics", Basis::Title, 0.0),
                },
                None => Verdict::new(song.key, "no-lyrics", Basis::Title, 0.0),
            }
        })
        .collect())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A stand-in for the model: one dimension per concept, counting the
    /// concept's words in the text (a text with none is the zero vector).
    pub(crate) struct Keywords {
        pub calls: usize,
        pub missing: bool,
    }

    const CONCEPTS: &[&[&str]] = &[
        &[
            "calm",
            "peaceful",
            "quiet",
            "gentle",
            "soothing",
            "安静",
            "安靜",
            "平和",
            "宁静",
            "穏やか",
            "静か",
            "잔잔",
            "조용",
        ],
        &[
            "happy",
            "dance",
            "party",
            "energy",
            "cheerful",
            "快乐",
            "快樂",
            "跳舞",
            "活力",
            "元気",
            "踊",
            "신나",
            "댄스",
            "에너지",
        ],
        &[
            "sad",
            "tears",
            "cry",
            "lonely",
            "heartbroken",
            "悲伤",
            "悲傷",
            "哭",
            "泪",
            "淚",
            "悲しい",
            "涙",
            "寂しさ",
            "슬프",
            "눈물",
            "외로",
        ],
        &[
            "love",
            "romantic",
            "kiss",
            "爱",
            "愛",
            "浪漫",
            "ロマンチック",
            "好き",
            "사랑",
            "로맨틱",
        ],
        &["rap", "rhyme", "说唱", "ラップ", "랩"],
        &["guitar", "rock", "摇滚", "ロック", "록"],
    ];

    impl Embed for Keywords {
        fn model(&self) -> &str {
            "keywords"
        }

        fn embed(&mut self, texts: &[String]) -> Result<Vec<Vec<f32>>, EmbedError> {
            if self.missing {
                return Err(EmbedError::ModelMissing("granite-107m-multilingual".into()));
            }
            assert!(texts.len() <= crate::EMBED_BATCH);
            self.calls += 1;
            Ok(texts
                .iter()
                .map(|t| {
                    let lower = t.to_lowercase();
                    let mut v: Vec<f32> = CONCEPTS
                        .iter()
                        .map(|words| words.iter().filter(|w| lower.contains(*w)).count() as f32)
                        .collect();
                    let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt();
                    if norm > 0.0 {
                        v.iter_mut().for_each(|x| *x /= norm);
                    }
                    v
                })
                .collect())
        }
    }

    fn song(key: u32, title: &str, lyrics: Option<&str>, genres: &[&str]) -> Song {
        Song {
            key,
            title: title.into(),
            lyrics: lyrics.map(str::to_owned),
            genres: genres.iter().map(|g| (*g).to_owned()).collect(),
            ..Song::default()
        }
    }

    fn groups(songs: &[Song], settings: &Settings) -> Vec<String> {
        let mut model = Keywords {
            calls: 0,
            missing: false,
        };
        classify(songs, settings, &mut model, &mut Prototypes::new())
            .unwrap()
            .into_iter()
            .map(|v| v.group)
            .collect()
    }

    #[test]
    fn moods_from_lyrics_in_three_languages() {
        let songs = [
            song(
                1,
                "Rain",
                Some("tears fall and I cry\nso lonely tonight\nheartbroken again"),
                &[],
            ),
            song(
                2,
                "Friday",
                Some("we dance at the party\nhappy and full of energy"),
                &[],
            ),
            song(3, "你", Some("我爱你\n想和你在一起\n爱你一万年"), &[]),
            song(4, "夜", Some("静かな夜に\n穏やかな風が吹く"), &[]),
            song(
                5,
                "Notes",
                Some("the meeting starts at nine\nbring the documents"),
                &[],
            ),
        ];
        assert_eq!(
            groups(&songs, &Settings::default()),
            ["sad", "upbeat", "romantic", "calm", "unclear"]
        );
    }

    #[test]
    fn instrumentals_titles_and_nothing() {
        let songs = [
            song(1, "Night Drive (Instrumental)", Some("love love love"), &[]),
            song(2, "Interlude", Some("纯音乐，请欣赏"), &[]),
            song(3, "Love Love Kiss", None, &[]),
            song(4, "Untitled 3", None, &[]),
            song(5, "", None, &[]),
        ];
        assert_eq!(
            groups(&songs, &Settings::default()),
            ["zxx", "zxx", "romantic", "no-lyrics", "no-lyrics"]
        );
        let off = Settings {
            use_lyrics: false,
            ..Settings::default()
        };
        let lyrics_only = [song(1, "Track 1", Some("tears and cry, so lonely"), &[])];
        assert_eq!(groups(&lyrics_only, &off), ["no-lyrics"]);
    }

    #[test]
    fn only_the_moods_people_group_by() {
        let settings = Settings {
            moods: vec![Mood::Sad, Mood::Calm],
            ..Settings::default()
        };
        let songs = [
            song(1, "a", Some("we dance at the party, happy"), &[]),
            song(2, "b", Some("tears, cry, lonely"), &[]),
        ];
        assert_eq!(groups(&songs, &settings), ["unclear", "sad"]);
    }

    #[test]
    fn a_tagged_style_shifts_energy() {
        let tie = Some("quiet dance");
        let plain = [song(1, "x", tie, &[])];
        let metal = [song(1, "x", tie, &["Heavy Metal"])];
        let classical = [song(1, "x", tie, &["Classical"])];
        assert_eq!(groups(&plain, &Settings::default()), ["unclear"]);
        assert_eq!(groups(&metal, &Settings::default()), ["upbeat"]);
        assert_eq!(groups(&classical, &Settings::default()), ["calm"]);
    }

    #[test]
    fn batches_and_errors() {
        let many: Vec<Song> = (0..150)
            .map(|i| song(i, "t", Some("tears and cry"), &[]))
            .collect();
        let mut model = Keywords {
            calls: 0,
            missing: false,
        };
        let mut prototypes = Prototypes::new();
        let verdicts = classify(&many, &Settings::default(), &mut model, &mut prototypes).unwrap();
        assert!(
            verdicts
                .iter()
                .all(|v| v.group == "sad" && v.basis == Basis::Lyrics)
        );
        assert_eq!(
            verdicts.iter().map(|v| v.key).collect::<Vec<_>>(),
            (0..150).collect::<Vec<_>>()
        );
        // 40 anchors in one call, then 150 chunks in three.
        assert_eq!(model.calls, 1 + 3);
        // The prototypes are kept for the same model.
        classify(&many[..1], &Settings::default(), &mut model, &mut prototypes).unwrap();
        assert_eq!(model.calls, 5);
        let mut missing = Keywords {
            calls: 0,
            missing: true,
        };
        let err = classify(
            &many[..1],
            &Settings::default(),
            &mut missing,
            &mut Prototypes::new(),
        )
        .unwrap_err();
        assert_eq!(err, EmbedError::ModelMissing("granite-107m-multilingual".into()));
    }

    #[test]
    fn style_guesses_need_a_clear_lead() {
        let songs = [
            song(1, "Bars", Some("rap and rhyme all day, rap rhyme"), &[]),
            song(2, "Plain", Some("the meeting starts at nine"), &[]),
            song(3, "Tagged", Some("rap and rhyme"), &["Jazz"]),
        ];
        let mut model = Keywords {
            calls: 0,
            missing: false,
        };
        let verdicts = crate::classify(
            crate::Facet::Style,
            &songs,
            &Settings::default(),
            Some(&mut model),
            &mut Prototypes::new(),
        )
        .unwrap();
        let got: Vec<(&str, Basis)> = verdicts.iter().map(|v| (v.group.as_str(), v.basis)).collect();
        assert_eq!(
            got,
            [
                ("hip-hop", Basis::Model),
                ("und", Basis::Stated),
                ("jazz", Basis::Stated)
            ]
        );
        // Without a model, or with guesses off, untagged songs stay unknown.
        let none = crate::classify(
            crate::Facet::Style,
            &songs,
            &Settings::default(),
            None,
            &mut Prototypes::new(),
        )
        .unwrap();
        assert_eq!(none[0].group, "und");
        let off = Settings {
            guess_styles: false,
            ..Settings::default()
        };
        let mut model = Keywords {
            calls: 0,
            missing: false,
        };
        let off = crate::classify(
            crate::Facet::Style,
            &songs,
            &off,
            Some(&mut model),
            &mut Prototypes::new(),
        )
        .unwrap();
        assert_eq!((off[0].group.as_str(), model.calls), ("und", 0));
    }
}
