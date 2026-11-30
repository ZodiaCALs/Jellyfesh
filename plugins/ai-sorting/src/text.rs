//! Text helpers: cleaning lyrics, counting scripts, cutting chunks and
//! spotting instrumentals.

use unicode_normalization::UnicodeNormalization;

/// A chunk holds at most this many CJK characters…
const CHUNK_CJK: usize = 200;
/// …or this many words.
const CHUNK_WORDS: usize = 120;
/// Chunks embedded per song.
pub(crate) const MAX_CHUNKS: usize = 8;

/// Letters of each script in a text.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Scripts {
    pub han: usize,
    pub kana: usize,
    pub hangul: usize,
    pub latin: usize,
    pub other: usize,
}

impl Scripts {
    pub(crate) fn of(text: &str) -> Scripts {
        let mut s = Scripts::default();
        for c in text.chars() {
            if is_han(c) {
                s.han += 1;
            } else if is_kana(c) {
                s.kana += 1;
            } else if is_hangul(c) {
                s.hangul += 1;
            } else if c.is_alphabetic() {
                if is_latin(c) {
                    s.latin += 1;
                } else {
                    s.other += 1;
                }
            }
        }
        s
    }

    pub(crate) fn cjk(&self) -> usize {
        self.han + self.kana + self.hangul
    }

    /// Letters, with a CJK character counting three: one carries about a word.
    pub(crate) fn weighted(&self) -> usize {
        3 * self.cjk() + self.latin + self.other
    }

    /// The share of the weighted letters that are CJK.
    pub(crate) fn cjk_share(&self) -> f32 {
        let total = self.weighted();
        if total == 0 {
            0.0
        } else {
            (3 * self.cjk()) as f32 / total as f32
        }
    }
}

pub(crate) fn is_han(c: char) -> bool {
    matches!(c, '\u{4E00}'..='\u{9FFF}' | '\u{3400}'..='\u{4DBF}' | '\u{F900}'..='\u{FAFF}' | '\u{20000}'..='\u{2FFFF}')
}

pub(crate) fn is_kana(c: char) -> bool {
    matches!(c, '\u{3041}'..='\u{309F}' | '\u{30A0}'..='\u{30FF}' | '\u{31F0}'..='\u{31FF}' | '\u{FF66}'..='\u{FF9F}')
}

pub(crate) fn is_hangul(c: char) -> bool {
    matches!(c, '\u{AC00}'..='\u{D7AF}' | '\u{1100}'..='\u{11FF}' | '\u{3130}'..='\u{318F}')
}

fn is_latin(c: char) -> bool {
    c.is_ascii_alphabetic() || matches!(c, '\u{00C0}'..='\u{024F}' | '\u{1E00}'..='\u{1EFF}')
}

/// NFKC, lower case, white space collapsed.
pub(crate) fn fold(text: &str) -> String {
    text.nfkc()
        .collect::<String>()
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Words that start credit lines ("作词 : …", "Lyrics by: …"). One-character
/// words must be the whole label; longer ones may be part of it.
const CREDITS: &[&str] = &[
    "作词", "作詞", "作曲", "编曲", "編曲", "制作", "製作", "监制", "監製", "混音", "母带", "母帶", "和声",
    "和聲", "录音", "錄音", "出品", "发行", "發行", "吉他", "贝斯", "貝斯", "弦乐", "弦樂", "企划", "企劃",
    "统筹", "統籌", "lyric", "compos", "written", "arrang", "produc", "music", "mix", "master", "vocal",
    "guitar", "bass", "drum", "record", "publish", "歌手", "演唱", "原唱", "翻唱", "人声", "人聲", "歌",
    "词", "詞", "曲", "鼓", "op", "sp",
];

/// Lyrics without credit lines, section labels, times, metadata tags and
/// repeated lines.
pub(crate) fn clean_lyrics(text: &str) -> String {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for line in text.lines() {
        let line = strip_times(line.trim());
        if line.is_empty() || is_label(line) || is_credit(line) {
            continue;
        }
        if seen.insert(line.to_owned()) {
            out.push(line.to_owned());
        }
    }
    out.join("\n")
}

/// Removes leading `[mm:ss.xx]` time tags.
fn strip_times(mut line: &str) -> &str {
    while let Some(rest) = line.strip_prefix('[') {
        let Some(end) = rest.find(']') else { break };
        let tag = &rest[..end];
        if tag.chars().next().is_some_and(|c| c.is_ascii_digit()) && tag.contains(':') {
            line = rest[end + 1..].trim_start();
        } else {
            break;
        }
    }
    line
}

/// A line that is only a label: "[Chorus]", "(Verse 1)", "【副歌】", "[ar:…]".
fn is_label(line: &str) -> bool {
    let pairs = [
        ('[', ']'),
        ('(', ')'),
        ('【', '】'),
        ('<', '>'),
        ('（', '）'),
        ('「', '」'),
    ];
    pairs.iter().any(|&(open, close)| {
        line.starts_with(open) && line.ends_with(close) && line.chars().filter(|&c| c == close).count() == 1
    })
}

fn is_credit(line: &str) -> bool {
    let Some(at) = line.find([':', '：']) else {
        return false;
    };
    let label = fold(&line[..at]);
    if label.is_empty() || label.chars().count() > 20 {
        return false;
    }
    CREDITS.iter().any(|w| {
        if w.chars().count() == 1 || w.len() <= 2 {
            label == *w
        } else {
            label.contains(w)
        }
    })
}

/// Whether cleaned lyrics only say that the song has no singing.
pub(crate) fn lyrics_say_instrumental(cleaned: &str) -> bool {
    let folded = fold(cleaned);
    let letters = folded.chars().filter(|c| !c.is_whitespace()).count();
    letters <= 40
        && [
            "纯音乐",
            "純音樂",
            "请欣赏",
            "請欣賞",
            "instrumental",
            "インスト",
            "无歌词",
            "無歌詞",
            "伴奏",
        ]
        .iter()
        .any(|m| folded.contains(m))
}

/// Whether a title marks an instrumental or karaoke version.
pub(crate) fn title_says_instrumental(title: &str) -> bool {
    let folded = fold(title);
    [
        "instrumental",
        "(inst",
        "[inst",
        " inst.",
        "-inst",
        "off vocal",
        "off-vocal",
        "offvocal",
        "karaoke",
        "カラオケ",
        "オフボーカル",
        "伴奏",
        "纯音乐",
        "純音樂",
        "backing track",
    ]
    .iter()
    .any(|m| folded.contains(m))
}

/// Cleaned lyrics in chunks of whole lines, each within the chunk limits (a
/// line over them is cut), at most [`MAX_CHUNKS`].
pub(crate) fn chunks(cleaned: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current: Vec<String> = Vec::new();
    let (mut cjk, mut words) = (0, 0);
    for line in cleaned.lines().flat_map(split_long) {
        let s = Scripts::of(&line);
        let w = line.split_whitespace().count();
        if !current.is_empty() && (cjk + s.cjk() > CHUNK_CJK || words + w > CHUNK_WORDS) {
            out.push(current.join("\n"));
            current.clear();
            (cjk, words) = (0, 0);
        }
        cjk += s.cjk();
        words += w;
        current.push(line);
        if out.len() == MAX_CHUNKS {
            return out;
        }
    }
    if !current.is_empty() && out.len() < MAX_CHUNKS {
        out.push(current.join("\n"));
    }
    out
}

/// A line within the chunk limits, cut into pieces if it is not.
fn split_long(line: &str) -> Vec<String> {
    let s = Scripts::of(line);
    if s.cjk() <= CHUNK_CJK && line.split_whitespace().count() <= CHUNK_WORDS {
        return vec![line.to_owned()];
    }
    let mut pieces = Vec::new();
    let mut piece = String::new();
    let (mut cjk, mut words) = (0, 0);
    for token in line.split_inclusive(char::is_whitespace) {
        for part in if Scripts::of(token).cjk() > CHUNK_CJK {
            token.chars().map(String::from).collect::<Vec<_>>()
        } else {
            vec![token.to_owned()]
        } {
            let c = Scripts::of(&part).cjk();
            if !piece.is_empty() && (cjk + c > CHUNK_CJK || words + 1 > CHUNK_WORDS) {
                pieces.push(std::mem::take(&mut piece).trim().to_owned());
                (cjk, words) = (0, 0);
            }
            cjk += c;
            words += usize::from(c == 0 && !part.trim().is_empty());
            piece.push_str(&part);
        }
    }
    if !piece.trim().is_empty() {
        pieces.push(piece.trim().to_owned());
    }
    pieces
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_scripts() {
        let s = Scripts::of("君の声 love 사랑 我");
        assert_eq!((s.han, s.kana, s.hangul, s.latin), (3, 1, 2, 4));
        assert_eq!(s.weighted(), 3 * 6 + 4);
        assert_eq!(Scripts::of("").cjk_share(), 0.0);
    }

    #[test]
    fn cleans_lyrics() {
        let raw = "[ti:Song]\n[00:01.00]作词 : 某人\n[00:02.00]作曲：某人\nLyrics by: Someone\n[Chorus]\n\
                   [00:10.00][00:30.00]我想你\n我想你\n\n  Stop: don't go  \n【副歌】\n曲: x\nOP: Label";
        assert_eq!(clean_lyrics(raw), "我想你\nStop: don't go");
    }

    #[test]
    fn spots_instrumentals() {
        assert!(lyrics_say_instrumental(&clean_lyrics("纯音乐，请欣赏")));
        assert!(lyrics_say_instrumental("此歌曲为没有填词的纯音乐，请您欣赏"));
        assert!(lyrics_say_instrumental("Instrumental"));
        assert!(!lyrics_say_instrumental(
            "我在纯音乐里听见你的声音 一遍又一遍 不停地唱着 那首我们的歌 直到天亮 直到最后一刻也不放弃"
        ));
        for title in [
            "Night Drive (Instrumental)",
            "夜に駆ける (off vocal ver.)",
            "晴天 (伴奏)",
            "Song - Inst.",
            "歌 (オリジナル・カラオケ)",
        ] {
            assert!(title_says_instrumental(title), "{title}");
        }
        for title in ["Instinct", "Installation Love", "Vocal Lesson"] {
            assert!(!title_says_instrumental(title), "{title}");
        }
    }

    #[test]
    fn chunks_whole_lines_within_limits() {
        let line = "one two three four five six seven eight nine ten";
        let text = vec![line; 30].join("\n");
        let chunks = chunks(&text);
        assert_eq!(chunks.len(), 3);
        assert!(chunks.iter().all(|c| c.split_whitespace().count() <= CHUNK_WORDS));
        let cjk = "我".repeat(450);
        let cut = super::chunks(&cjk);
        assert_eq!(cut.len(), 3);
        assert!(cut.iter().all(|c| Scripts::of(c).cjk() <= CHUNK_CJK));
        let many = vec!["我想你"; 2000].join("\n") + &(0..2000).map(|i| format!("\n{i}")).collect::<String>();
        assert!(super::chunks(&many).len() <= MAX_CHUNKS);
        assert!(super::chunks("").is_empty());
    }
}
