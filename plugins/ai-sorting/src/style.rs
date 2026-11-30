//! The style of a song (ADR-0030 §4).
//!
//! 1. **Tags and the source's genres:** split into values (`;`, `/`, `,`,
//!    `、`, `|`; "R&B" and "Rock & Roll" stay whole), ID3v1 numbers turned
//!    into their names, and the first value that maps to a style wins. A
//!    value that maps to none stays a group of its own, as written.
//! 2. **No genre:** with the model and Guess Missing Styles on, the song's
//!    vector against the styles whose lyrics say something, accepted only
//!    when one leads clearly; otherwise `und`.

use crate::mood::{Prototypes, choose, song_vectors};
use crate::text::fold;
use crate::{Basis, Embed, EmbedError, Settings, Song, Verdict};

/// The styles, as keys the apps word.
pub const STYLES: [&str; 16] = [
    "pop",
    "rock",
    "metal",
    "hip-hop",
    "rnb",
    "electronic",
    "jazz",
    "blues",
    "classical",
    "folk",
    "country",
    "latin",
    "reggae",
    "soundtrack",
    "world",
    "easy-listening",
];

/// Words that make a style, tried in this order. ASCII words of four letters
/// or fewer must be whole words ("ost" is not in "ghost").
const RULES: &[(&str, &[&str])] = &[
    ("metal", &["metal", "金属", "金屬", "メタル", "메탈"]),
    (
        "hip-hop",
        &[
            "hip hop",
            "hip-hop",
            "hiphop",
            "rap",
            "trap",
            "说唱",
            "說唱",
            "嘻哈",
            "饶舌",
            "饒舌",
            "ヒップホップ",
            "ラップ",
            "힙합",
            "랩",
        ],
    ),
    (
        "rnb",
        &[
            "r&b",
            "rnb",
            "r & b",
            "rhythm and blues",
            "soul",
            "funk",
            "节奏布鲁斯",
            "節奏藍調",
            "ソウル",
            "ファンク",
            "알앤비",
        ],
    ),
    ("jazz", &["jazz", "swing", "bossa", "爵士", "ジャズ", "재즈"]),
    ("blues", &["blues", "蓝调", "藍調", "ブルース", "블루스"]),
    (
        "classical",
        &[
            "classical",
            "baroque",
            "opera",
            "symphon",
            "orchestra",
            "concerto",
            "sonata",
            "古典",
            "交响",
            "交響",
            "クラシック",
            "클래식",
        ],
    ),
    (
        "country",
        &["country", "bluegrass", "乡村", "鄉村", "カントリー", "컨트리"],
    ),
    (
        "folk",
        &[
            "folk",
            "acoustic",
            "singer-songwriter",
            "民谣",
            "民謠",
            "フォーク",
            "포크",
        ],
    ),
    (
        "electronic",
        &[
            "electronic",
            "electronica",
            "electro",
            "edm",
            "techno",
            "house",
            "trance",
            "dubstep",
            "drum and bass",
            "drum & bass",
            "dnb",
            "synthwave",
            "电子",
            "電子",
            "电音",
            "電音",
            "テクノ",
            "エレクトロ",
            "일렉",
        ],
    ),
    ("reggae", &["reggae", "ska", "dub", "雷鬼", "レゲエ", "레게"]),
    (
        "latin",
        &[
            "latin",
            "salsa",
            "bachata",
            "reggaeton",
            "cumbia",
            "tango",
            "flamenco",
            "samba",
            "拉丁",
            "ラテン",
            "라틴",
        ],
    ),
    (
        "soundtrack",
        &[
            "soundtrack",
            "ost",
            "score",
            "film",
            "movie",
            "musical",
            "showtune",
            "anime",
            "game",
            "原声",
            "原聲",
            "影视",
            "影視",
            "电影",
            "電影",
            "动漫",
            "動漫",
            "动画",
            "動畫",
            "游戏",
            "遊戲",
            "アニメ",
            "アニソン",
            "サウンドトラック",
            "サントラ",
            "映画",
            "ゲーム",
            "사운드트랙",
        ],
    ),
    (
        "world",
        &[
            "world",
            "ethnic",
            "traditional",
            "celtic",
            "世界音乐",
            "世界音樂",
            "ワールド",
        ],
    ),
    (
        "easy-listening",
        &[
            "easy listening",
            "new age",
            "ambient",
            "lounge",
            "chill",
            "lo-fi",
            "lofi",
            "relax",
            "meditat",
            "bgm",
            "轻音乐",
            "輕音樂",
            "新世纪",
            "新世紀",
            "ニューエイジ",
            "アンビエント",
            "뉴에이지",
        ],
    ),
    (
        "rock",
        &[
            "rock",
            "punk",
            "grunge",
            "alternative",
            "emo",
            "摇滚",
            "搖滾",
            "朋克",
            "ロック",
            "パンク",
            "록",
        ],
    ),
    (
        "pop",
        &["pop", "流行", "ポップ", "팝", "idol", "アイドル", "歌谣", "歌謠"],
    ),
    (
        "electronic",
        &["dance", "club", "disco", "ダンス", "댄스", "舞曲"],
    ),
];

/// ID3v1's genres 0–79, by number.
const ID3V1: [&str; 80] = [
    "Blues",
    "Classic Rock",
    "Country",
    "Dance",
    "Disco",
    "Funk",
    "Grunge",
    "Hip-Hop",
    "Jazz",
    "Metal",
    "New Age",
    "Oldies",
    "Other",
    "Pop",
    "R&B",
    "Rap",
    "Reggae",
    "Rock",
    "Techno",
    "Industrial",
    "Alternative",
    "Ska",
    "Death Metal",
    "Pranks",
    "Soundtrack",
    "Euro-Techno",
    "Ambient",
    "Trip-Hop",
    "Vocal",
    "Jazz+Funk",
    "Fusion",
    "Trance",
    "Classical",
    "Instrumental",
    "Acid",
    "House",
    "Game",
    "Sound Clip",
    "Gospel",
    "Noise",
    "Alternative Rock",
    "Bass",
    "Soul",
    "Punk",
    "Space",
    "Meditative",
    "Instrumental Pop",
    "Instrumental Rock",
    "Ethnic",
    "Gothic",
    "Darkwave",
    "Techno-Industrial",
    "Electronic",
    "Pop-Folk",
    "Eurodance",
    "Dream",
    "Southern Rock",
    "Comedy",
    "Cult",
    "Gangsta",
    "Top 40",
    "Christian Rap",
    "Pop/Funk",
    "Jungle",
    "Native American",
    "Cabaret",
    "New Wave",
    "Psychedelic",
    "Rave",
    "Showtunes",
    "Trailer",
    "Lo-Fi",
    "Tribal",
    "Acid Punk",
    "Acid Jazz",
    "Polka",
    "Retro",
    "Musical",
    "Rock & Roll",
    "Hard Rock",
];

/// The style genre values name: a style key, or `tag:` and the first value
/// as written; `None` without any value.
pub fn from_genres(genres: &[String]) -> Option<String> {
    let values: Vec<String> = genres
        .iter()
        .flat_map(|g| g.split([';', '/', ',', '、', '|', '\0']))
        .map(|v| id3v1(v.trim()).unwrap_or(v.trim()).to_owned())
        .filter(|v| !v.is_empty())
        .collect();
    values
        .iter()
        .find_map(|v| style_of(v))
        .map(str::to_owned)
        .or_else(|| values.first().map(|v| format!("tag:{v}")))
}

/// "(17)", "17" or "(17)Rock" as ID3v1's name for 17.
fn id3v1(value: &str) -> Option<&'static str> {
    let inner = value
        .strip_prefix('(')
        .and_then(|v| v.split(')').next())
        .unwrap_or(value);
    let n: usize = inner.parse().ok()?;
    ID3V1.get(n).copied()
}

fn style_of(value: &str) -> Option<&'static str> {
    let folded = fold(value);
    let words: Vec<&str> = folded
        .split(|c: char| !(c.is_alphanumeric() || c == '&'))
        .filter(|w| !w.is_empty())
        .collect();
    RULES
        .iter()
        .find(|(_, keys)| {
            keys.iter().any(|k| {
                if k.is_ascii() && k.len() <= 4 && !k.contains(' ') {
                    words.contains(k)
                } else {
                    folded.contains(k)
                }
            })
        })
        .map(|(style, _)| *style)
}

/// The verdicts for a batch of songs.
pub(crate) fn classify(
    songs: &[Song],
    settings: &Settings,
    model: Option<&mut dyn Embed>,
    prototypes: &mut Prototypes,
) -> Result<Vec<Verdict>, EmbedError> {
    let mut verdicts: Vec<Option<Verdict>> = songs
        .iter()
        .map(|s| from_genres(&s.genres).map(|g| Verdict::new(s.key, g, Basis::Stated, 1.0)))
        .collect();
    let missing: Vec<usize> = (0..songs.len()).filter(|&i| verdicts[i].is_none()).collect();
    if let Some(model) = model.filter(|_| settings.guess_styles && !missing.is_empty()) {
        let styles = prototypes.styles(model)?;
        let guess: Vec<&Song> = missing.iter().map(|&i| &songs[i]).collect();
        let vectors = song_vectors(&guess, settings, model)?;
        for (&i, vector) in missing.iter().zip(vectors) {
            let Some((vector, from_lyrics)) = vector else {
                continue;
            };
            let lead = if from_lyrics { STYLE_LEAD } else { STYLE_LEAD + 0.1 };
            if let Some((style, confidence)) = choose(&vector, &styles, None, lead) {
                verdicts[i] = Some(Verdict::new(songs[i].key, style, Basis::Model, confidence));
            }
        }
    }
    Ok(songs
        .iter()
        .zip(verdicts)
        .map(|(s, v)| v.unwrap_or_else(|| Verdict::new(s.key, "und", Basis::Stated, 0.0)))
        .collect())
}

/// How far over an even share a guessed style must lead.
const STYLE_LEAD: f32 = 0.2;

#[cfg(test)]
mod tests {
    use super::*;

    fn g(values: &[&str]) -> Option<String> {
        from_genres(&values.iter().map(|v| (*v).to_owned()).collect::<Vec<_>>())
    }

    #[test]
    fn maps_genres_in_three_languages() {
        for (genres, want) in [
            (&["J-Pop"][..], "pop"),
            (&["K-POP"], "pop"),
            (&["流行"], "pop"),
            (&["搖滾"], "rock"),
            (&["ロック"], "rock"),
            (&["Heavy Metal"], "metal"),
            (&["Hip-Hop/Rap"], "hip-hop"),
            (&["说唱"], "hip-hop"),
            (&["R&B/Soul"], "rnb"),
            (&["Rock & Roll"], "rock"),
            (&["轻音乐"], "easy-listening"),
            (&["Anime"], "soundtrack"),
            (&["アニソン"], "soundtrack"),
            (&["民谣"], "folk"),
            (&["Classical"], "classical"),
            (&["Dubstep"], "electronic"),
            (&["Dance"], "electronic"),
            (&["(17)"], "rock"),
            (&["13"], "pop"),
            (&["(24)Soundtrack"], "soundtrack"),
            (&["", "Jazz; Blues"], "jazz"),
        ] {
            assert_eq!(g(genres).as_deref(), Some(want), "{genres:?}");
        }
    }

    #[test]
    fn short_words_must_be_whole() {
        // "ost" is not in "Ghost", "rap" not in "Grape", "ska" not in "Alaska".
        assert_eq!(
            g(&["Ghost Grape Alaska"]).as_deref(),
            Some("tag:Ghost Grape Alaska")
        );
        assert_eq!(g(&["OST"]).as_deref(), Some("soundtrack"));
    }

    #[test]
    fn unknown_tags_stay_as_written() {
        assert_eq!(g(&["Vocaloid"]).as_deref(), Some("tag:Vocaloid"));
        assert_eq!(g(&["Vocaloid", "Pop"]).as_deref(), Some("pop"));
        assert_eq!(g(&[]), None);
        assert_eq!(g(&["  "]), None);
    }
}
