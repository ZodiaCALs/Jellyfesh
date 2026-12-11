//! AI Sorting's grouping in the core (ADR-0030 §6), apart from the plugin
//! and from the core's state, so it is tested on its own:
//!
//! * [`singer`]: the group key of a song's primary artist, as the core
//!   merges artists elsewhere (`primary_artist`).
//! * [`consensus`]: a song whose language or style stays unknown or unsure
//!   takes what most of the same singer's sure songs share.
//! * [`group`]: the groups, largest first, the special groups last, songs in
//!   the collection's order.
//! * [`plain_lyrics`]: the lyrics a song is sorted by: plain lines, repeated
//!   lines once, at most 8 KiB of whole lines.
//! * [`VerdictCache`]: verdicts per song and facet in
//!   `<data>/ai-sorting/verdicts.json`, valid while their fingerprint
//!   matches (the song's text and [`plugin_key`]: the plugin's version and
//!   settings); memory only for sources that keep nothing.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

mod cache;

pub use cache::{Keep, SongText, VerdictCache, fingerprint, plugin_key, verdict_fingerprint};

/// What songs are grouped by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Facet {
    Language,
    Singer,
    Style,
    Mood,
}

impl Facet {
    pub fn key(self) -> &'static str {
        match self {
            Facet::Language => "language",
            Facet::Singer => "singer",
            Facet::Style => "style",
            Facet::Mood => "mood",
        }
    }
}

/// What decided a song's group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Basis {
    /// The file's tags say so.
    Tag,
    /// The song's source says so.
    Source,
    Lyrics,
    Title,
    /// A guess of the text model.
    Model,
    /// The same singer's other songs.
    Artist,
    /// The song's metadata (Singer).
    Metadata,
}

/// One song of a collection and its group.
#[derive(Debug, Clone, PartialEq)]
pub struct Sorted<T> {
    /// Its position in the collection.
    pub position: usize,
    /// What the caller identifies the song by.
    pub item: T,
    /// Its singer's key ([`singer`]); empty without an artist.
    pub singer: String,
    pub group: String,
    pub basis: Basis,
    /// 0–1.
    pub confidence: f32,
}

/// One group of songs.
#[derive(Debug, Clone, PartialEq)]
pub struct Group<T> {
    pub key: String,
    /// For singers and tags as written: the name people see.
    pub name: Option<String>,
    pub songs: Vec<Sorted<T>>,
}

/// The group of songs whose source keeps them out of AI
/// (`content_policy.ai_processing = false`, ADR-0035 §5): nothing of theirs
/// is sorted. No singer key can be it (singer keys have no hyphens).
pub const NOT_SORTED: &str = "not-sorted";

/// Groups that go last, in this order: Unclear, No Lyrics, Instrumental,
/// Unknown (language or style), Unknown Singer, Not Sorted.
const LAST: [&str; 6] = ["unclear", "no-lyrics", "zxx", "und", "", NOT_SORTED];

/// A verdict this unsure may follow the singer's other songs…
const UNSURE: f32 = 0.5;
/// …when at least two of them are this sure…
const SURE: f32 = 0.8;
/// …and this share of them agree.
const AGREE: f32 = 2.0 / 3.0;

/// The group key of an artist: its primary artist, folded as merging folds
/// it ("Jay Chou feat. X" and "JAY CHOU" are one singer); empty without one.
pub fn singer(artist: Option<&str>) -> String {
    artist
        .map(jf_plugin_model::merge::primary_artist)
        .unwrap_or_default()
}

/// Language and Style only: a song whose group is unknown or unsure takes
/// the group that at least two thirds of the same singer's sure songs share,
/// when there are at least two of them.
pub fn consensus<T>(facet: Facet, songs: &mut [Sorted<T>]) {
    if !matches!(facet, Facet::Language | Facet::Style) {
        return;
    }
    let mut sure: HashMap<&str, HashMap<String, usize>> = HashMap::new();
    for s in songs.iter() {
        if !s.singer.is_empty() && s.confidence >= SURE && !LAST.contains(&s.group.as_str()) {
            *sure
                .entry(s.singer.as_str())
                .or_default()
                .entry(s.group.clone())
                .or_default() += 1;
        }
    }
    let winners: HashMap<String, String> = sure
        .into_iter()
        .filter_map(|(singer, groups)| {
            let total: usize = groups.values().sum();
            let (group, count) = groups
                .into_iter()
                .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0)))?;
            (total >= 2 && count as f32 >= AGREE * total as f32).then(|| (singer.to_owned(), group))
        })
        .collect();
    for s in songs.iter_mut() {
        let unsure = s.group == "und" || s.confidence < UNSURE;
        if unsure
            && s.group != "zxx"
            && let Some(group) = winners.get(&s.singer)
        {
            s.group = group.clone();
            s.basis = Basis::Artist;
            s.confidence = 0.6;
        }
    }
}

/// The groups of `songs`: largest first (ties by key), the special groups
/// last, each group's songs in the collection's order. `names` gives the
/// name people see for a key (singers, tags as written).
pub fn group<T>(mut songs: Vec<Sorted<T>>, names: &HashMap<String, String>) -> Vec<Group<T>> {
    songs.sort_by_key(|s| s.position);
    let mut groups: Vec<Group<T>> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    for s in songs {
        let i = *index.entry(s.group.clone()).or_insert_with(|| {
            groups.push(Group {
                key: s.group.clone(),
                name: names.get(&s.group).cloned(),
                songs: Vec::new(),
            });
            groups.len() - 1
        });
        groups[i].songs.push(s);
    }
    groups.sort_by(|a, b| {
        let last = |g: &Group<T>| LAST.iter().position(|l| *l == g.key);
        match (last(a), last(b)) {
            (None, None) => b.songs.len().cmp(&a.songs.len()).then_with(|| a.key.cmp(&b.key)),
            (None, Some(_)) => std::cmp::Ordering::Less,
            (Some(_), None) => std::cmp::Ordering::Greater,
            (Some(x), Some(y)) => x.cmp(&y),
        }
    });
    groups
}

/// The display name of each singer key: the spelling most of its songs use.
pub fn singer_names<'a>(artists: impl IntoIterator<Item = &'a str>) -> HashMap<String, String> {
    let mut counts: HashMap<String, HashMap<String, usize>> = HashMap::new();
    for artist in artists {
        let key = singer(Some(artist));
        if !key.is_empty() {
            *counts
                .entry(key)
                .or_default()
                .entry(artist.trim().to_owned())
                .or_default() += 1;
        }
    }
    counts
        .into_iter()
        .filter_map(|(key, spellings)| {
            let (name, _) = spellings
                .into_iter()
                .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0)))?;
            Some((key, name))
        })
        .collect()
}

/// The most bytes of lyrics a song is sorted by.
pub const MAX_LYRICS: usize = 8 * 1024;

/// The lyrics a song is sorted by: its plain lines, trimmed, empty and
/// repeated lines left out, at most [`MAX_LYRICS`] bytes of whole lines;
/// `None` when nothing is left.
pub fn plain_lyrics<'a>(lines: impl IntoIterator<Item = &'a str>) -> Option<String> {
    let mut seen = std::collections::HashSet::new();
    let mut out = String::new();
    for line in lines.into_iter().map(str::trim).filter(|l| !l.is_empty()) {
        if !seen.insert(line) {
            continue;
        }
        let extra = line.len() + usize::from(!out.is_empty());
        if out.len() + extra > MAX_LYRICS {
            break;
        }
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(line);
    }
    (!out.is_empty()).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(position: usize, singer_name: &str, group: &str, confidence: f32) -> Sorted<usize> {
        Sorted {
            position,
            item: position,
            singer: singer(Some(singer_name)),
            group: group.into(),
            basis: Basis::Lyrics,
            confidence,
        }
    }

    #[test]
    fn singers_merge_as_artists_do() {
        assert_eq!(singer(Some("Jay Chou feat. Someone")), singer(Some("JAY CHOU")));
        assert_ne!(singer(Some("Jay Chou")), singer(Some("周杰伦")));
        assert_eq!(singer(None), "");
        let names = singer_names(["Jay Chou", "JAY CHOU", "Jay Chou", "周杰伦"]);
        assert_eq!(names[&singer(Some("jay chou"))], "Jay Chou");
        assert_eq!(names.len(), 2);
    }

    #[test]
    fn unsure_songs_follow_their_singer() {
        let mut songs = vec![
            s(0, "A", "ja", 0.9),
            s(1, "A", "ja", 0.9),
            s(2, "A", "zh", 0.4),
            s(3, "A", "und", 0.0),
            s(4, "A", "zxx", 0.9),
            s(5, "B", "zh", 0.4),
            s(6, "C", "en", 0.9),
            s(7, "C", "fr", 0.9),
            s(8, "C", "und", 0.0),
        ];
        consensus(Facet::Language, &mut songs);
        let got: Vec<(&str, Basis)> = songs.iter().map(|s| (s.group.as_str(), s.basis)).collect();
        assert_eq!(got[2], ("ja", Basis::Artist));
        assert_eq!(got[3], ("ja", Basis::Artist));
        assert_eq!(got[4], ("zxx", Basis::Lyrics), "instrumentals stay");
        assert_eq!(got[5], ("zh", Basis::Lyrics), "one song is no consensus");
        assert_eq!(got[8], ("und", Basis::Lyrics), "a split singer decides nothing");
        let mut moods = vec![
            s(0, "A", "sad", 0.9),
            s(1, "A", "sad", 0.9),
            s(2, "A", "unclear", 0.0),
        ];
        consensus(Facet::Mood, &mut moods);
        assert_eq!(moods[2].group, "unclear", "never for moods");
    }

    #[test]
    fn groups_largest_first_specials_last_songs_in_order() {
        let songs = vec![
            s(5, "A", "en", 1.0),
            s(0, "A", "ja", 1.0),
            s(1, "A", "und", 0.0),
            s(2, "A", "ja", 1.0),
            s(3, "A", "zxx", 1.0),
            s(4, "A", "en", 1.0),
            s(6, "A", "ko", 1.0),
        ];
        let names = HashMap::from([("ja".to_owned(), "Japanese".to_owned())]);
        let groups = group(songs, &names);
        let keys: Vec<&str> = groups.iter().map(|g| g.key.as_str()).collect();
        assert_eq!(keys, ["en", "ja", "ko", "zxx", "und"]);
        let en: Vec<usize> = groups[0].songs.iter().map(|s| s.position).collect();
        assert_eq!(en, [4, 5]);
        assert_eq!(groups[1].name.as_deref(), Some("Japanese"));
        assert!(group(Vec::<Sorted<usize>>::new(), &names).is_empty());
    }

    #[test]
    fn songs_kept_out_of_ai_come_after_every_other_group() {
        let songs = vec![
            s(0, "A", NOT_SORTED, 1.0),
            s(1, "A", "", 1.0),
            s(2, "A", NOT_SORTED, 1.0),
            s(3, "B", "ja", 1.0),
            s(4, "A", "unclear", 0.0),
        ];
        let names = HashMap::from([(NOT_SORTED.to_owned(), "Spotify".to_owned())]);
        let groups = group(songs, &names);
        let keys: Vec<&str> = groups.iter().map(|g| g.key.as_str()).collect();
        assert_eq!(keys, ["ja", "unclear", "", NOT_SORTED]);
        assert_eq!(groups[3].name.as_deref(), Some("Spotify"));
        assert_eq!(groups[3].songs.len(), 2);
        assert_ne!(singer(Some("Not-Sorted")), NOT_SORTED, "no singer is the group");
    }

    #[test]
    fn plain_lyrics_once_and_within_the_limit() {
        assert_eq!(
            plain_lyrics(["  a ", "", "b", "a", "c"]).as_deref(),
            Some("a\nb\nc")
        );
        assert_eq!(plain_lyrics(["", "  "]), None);
        let line = "x".repeat(1000);
        let lines: Vec<String> = (0..20).map(|i| format!("{line}{i}")).collect();
        let text = plain_lyrics(lines.iter().map(String::as_str)).unwrap();
        assert!(text.len() <= MAX_LYRICS);
        assert_eq!(text.lines().count(), 8, "whole lines only");
    }
}
