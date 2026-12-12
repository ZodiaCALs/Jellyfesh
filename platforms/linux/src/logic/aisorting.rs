//! AI Sorting (docs/ui.md, "AI Sorting"; ADR-0030): how the Sort sheet
//! shows the core's `AiSorting` slice. The core groups the songs, keeps
//! what it learned and makes the playlists; this says which playlists offer
//! Sort…, which step the sheet is at for the facet chosen, and what each
//! group is called.

use jf_core::{
    AiSortingNeed, AiSortingSnapshot, Collection, GroupBasis, GroupBy, Grouping, GroupingState, ItemKind,
    SongGroup, TextModelStatus,
};

/// The group of songs whose source keeps them out of AI, for any grouping.
pub const NOT_SORTED: &str = "not-sorted";

/// Group By's choices, in order.
pub const FACETS: [GroupBy; 4] = [GroupBy::Language, GroupBy::Singer, GroupBy::Style, GroupBy::Mood];

/// Sort… is in the More menu of a Jellyfesh playlist and of a source's
/// playlist while the AI Sorting plugin is on (Pro is asked for after).
pub fn offers_sort(s: &AiSortingSnapshot, collection: &Collection) -> bool {
    s.available
        && matches!(
            collection,
            Collection::Playlist { .. }
                | Collection::Source {
                    item_kind: ItemKind::Playlist,
                    ..
                }
        )
}

/// What grouping by `by` needs first.
pub fn need(s: &AiSortingSnapshot, by: GroupBy) -> &AiSortingNeed {
    static NOTHING: AiSortingNeed = AiSortingNeed::Nothing;
    s.facets.iter().find(|f| f.by == by).map_or(&NOTHING, |f| &f.need)
}

/// The slice's grouping when it is the sheet's: its collection, by `by`.
pub fn grouping_for<'a>(
    s: &'a AiSortingSnapshot,
    collection: &Collection,
    by: GroupBy,
) -> Option<&'a Grouping> {
    s.grouping
        .as_deref()
        .filter(|g| &g.collection == collection && g.by == by)
}

/// Where the sheet is, for the facet chosen.
#[derive(Debug, PartialEq)]
pub enum Step<'a> {
    /// No facet chosen yet.
    Choose,
    /// Jellyfesh Pro is inactive: the Pro sheet.
    Pro,
    /// The plugin cannot group by it here: its reason.
    Unavailable(&'a str),
    /// "Download the {Model} text model ({size}) to sort on this device."
    /// and Download; a failed download's message in its place.
    Download {
        id: &'a str,
        name: &'a str,
        bytes: u64,
        failed: Option<&'a str>,
    },
    /// "Downloading {Model}… 35%" and Cancel.
    Downloading {
        id: &'a str,
        name: &'a str,
        percent: u32,
    },
    /// Asked to group; the core has not reported it yet.
    Starting,
    /// "Sorting… 42%" and Cancel, with the groups so far.
    Running { percent: u32, grouping: &'a Grouping },
    /// "Couldn't sort: {message}" and Try Again.
    Failed(&'a str),
    /// Cancelled: choosing a facet again starts again.
    Cancelled,
    /// The groups, then Sort Playlist and Make a Playlist for Each Group.
    Done(&'a Grouping),
}

/// The sheet's step for `by` on `collection`.
pub fn step<'a>(s: &'a AiSortingSnapshot, collection: &Collection, by: Option<GroupBy>) -> Step<'a> {
    let Some(by) = by else {
        return Step::Choose;
    };
    match need(s, by) {
        AiSortingNeed::Pro => return Step::Pro,
        AiSortingNeed::Unavailable { reason } => return Step::Unavailable(reason),
        AiSortingNeed::Model { id, name, bytes } => {
            let state = s.models.iter().find(|m| &m.id == id).map(|m| &m.state);
            return match state {
                Some(TextModelStatus::Downloading { fraction }) => Step::Downloading {
                    id,
                    name,
                    percent: percent(*fraction),
                },
                Some(TextModelStatus::Failed { message }) => Step::Download {
                    id,
                    name,
                    bytes: *bytes,
                    failed: Some(message),
                },
                _ => Step::Download {
                    id,
                    name,
                    bytes: *bytes,
                    failed: None,
                },
            };
        }
        AiSortingNeed::Nothing => {}
    }
    let Some(grouping) = grouping_for(s, collection, by) else {
        return Step::Starting;
    };
    match &grouping.state {
        GroupingState::Running { progress } => Step::Running {
            percent: percent(*progress),
            grouping,
        },
        GroupingState::Done => Step::Done(grouping),
        GroupingState::Failed { message } => Step::Failed(message),
        GroupingState::Cancelled => Step::Cancelled,
    }
}

/// A fraction as a whole percent, 0 to 100.
pub fn percent(fraction: f32) -> u32 {
    if fraction.is_nan() {
        return 0;
    }
    (fraction.clamp(0.0, 1.0) * 100.0).round() as u32
}

/// A style the app words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Pop,
    Rock,
    Metal,
    HipHop,
    RnB,
    Electronic,
    Jazz,
    Blues,
    Classical,
    Folk,
    Country,
    Latin,
    Reggae,
    Soundtrack,
    World,
    EasyListening,
}

/// A mood the app words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mood {
    Calm,
    Upbeat,
    Sad,
    Romantic,
    Unclear,
    NoLyrics,
}

/// What a group is called.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupWord<'a> {
    Cantonese,
    Instrumental,
    UnknownLanguage,
    /// A language by its BCP 47 tag, named as the system names it.
    Language(&'a str),
    UnknownSinger,
    UnknownStyle,
    Style(Style),
    Mood(Mood),
    /// A singer, a plugin's own tag or a key the app does not know, as
    /// written.
    Name(&'a str),
    /// Songs whose sources (their names) keep them out of AI (ADR-0035):
    /// "Not Sorted", and "{name} doesn't allow its songs to be used with
    /// AI."
    NotSorted(&'a str),
}

/// A group's name as written: the plugin's, or its key without `prefix`.
fn written<'a>(group: &'a SongGroup, prefix: &str) -> &'a str {
    group
        .name
        .as_deref()
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| {
            let key = group.key.trim();
            key.strip_prefix(prefix).unwrap_or(key)
        })
}

/// The word for a group of songs grouped by `by`.
pub fn group_word(by: GroupBy, group: &SongGroup) -> GroupWord<'_> {
    let key = group.key.trim();
    if key == NOT_SORTED {
        return GroupWord::NotSorted(written(group, ""));
    }
    match by {
        GroupBy::Language => match key {
            "yue" => GroupWord::Cantonese,
            "zxx" => GroupWord::Instrumental,
            "und" | "" => GroupWord::UnknownLanguage,
            _ => GroupWord::Language(key),
        },
        GroupBy::Singer if key.is_empty() => GroupWord::UnknownSinger,
        GroupBy::Singer => GroupWord::Name(written(group, "")),
        GroupBy::Style => match key {
            "pop" => GroupWord::Style(Style::Pop),
            "rock" => GroupWord::Style(Style::Rock),
            "metal" => GroupWord::Style(Style::Metal),
            "hip-hop" => GroupWord::Style(Style::HipHop),
            "rnb" => GroupWord::Style(Style::RnB),
            "electronic" => GroupWord::Style(Style::Electronic),
            "jazz" => GroupWord::Style(Style::Jazz),
            "blues" => GroupWord::Style(Style::Blues),
            "classical" => GroupWord::Style(Style::Classical),
            "folk" => GroupWord::Style(Style::Folk),
            "country" => GroupWord::Style(Style::Country),
            "latin" => GroupWord::Style(Style::Latin),
            "reggae" => GroupWord::Style(Style::Reggae),
            "soundtrack" => GroupWord::Style(Style::Soundtrack),
            "world" => GroupWord::Style(Style::World),
            "easy-listening" => GroupWord::Style(Style::EasyListening),
            "und" | "" => GroupWord::UnknownStyle,
            _ => GroupWord::Name(written(group, "tag:")),
        },
        GroupBy::Mood => match key {
            "calm" => GroupWord::Mood(Mood::Calm),
            "upbeat" => GroupWord::Mood(Mood::Upbeat),
            "sad" => GroupWord::Mood(Mood::Sad),
            "romantic" => GroupWord::Mood(Mood::Romantic),
            "unclear" => GroupWord::Mood(Mood::Unclear),
            "zxx" => GroupWord::Instrumental,
            "no-lyrics" => GroupWord::Mood(Mood::NoLyrics),
            _ => GroupWord::Name(written(group, "")),
        },
    }
}

/// A BCP 47 tag's language subtag (lower case) and the rest as written
/// ("zh-Hant" → "zh", "Hant").
pub fn language_parts(tag: &str) -> (String, Option<&str>) {
    let mut parts = tag.trim().splitn(2, ['-', '_']);
    let primary = parts.next().unwrap_or("").to_ascii_lowercase();
    (primary, parts.next().filter(|rest| !rest.is_empty()))
}

/// Whether the text model placed some of a group's songs ("Guessed").
pub fn guessed(group: &SongGroup) -> bool {
    group.songs.iter().any(|s| s.basis == GroupBasis::Model)
}

/// A group's own playlist: "{name} – {group}".
pub fn group_playlist_name(playlist: &str, group: &str) -> String {
    format!("{playlist} – {group}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use jf_core::{AiSortingFacet, GroupedSong, TextModelState, TrackRef};
    use std::sync::Arc;

    fn group(key: &str, name: Option<&str>, bases: &[GroupBasis]) -> SongGroup {
        SongGroup {
            key: key.into(),
            name: name.map(str::to_owned),
            songs: bases
                .iter()
                .enumerate()
                .map(|(i, basis)| GroupedSong {
                    position: i as u32,
                    track: TrackRef::Library(i as i64 + 1),
                    entry: None,
                    basis: *basis,
                    confidence: 0.9,
                })
                .collect(),
        }
    }

    fn snapshot(
        need: AiSortingNeed,
        models: Vec<TextModelState>,
        grouping: Option<Grouping>,
    ) -> AiSortingSnapshot {
        AiSortingSnapshot {
            version: 1,
            available: true,
            plugin: Some("org.jellyfesh.ai-sorting".into()),
            engine: None,
            facets: FACETS
                .iter()
                .map(|by| AiSortingFacet {
                    by: *by,
                    need: if *by == GroupBy::Mood {
                        need.clone()
                    } else {
                        AiSortingNeed::Nothing
                    },
                })
                .collect(),
            models,
            grouping: grouping.map(Arc::new),
        }
    }

    fn grouping(collection: Collection, by: GroupBy, state: GroupingState) -> Grouping {
        Grouping {
            id: 1,
            collection,
            by,
            state,
            can_sort_playlist: true,
            can_make_playlists: true,
            groups: vec![group("calm", None, &[GroupBasis::Lyrics])],
        }
    }

    const PLAYLIST: Collection = Collection::Playlist { id: 7 };

    #[test]
    fn sort_is_offered_for_jellyfesh_and_source_playlists() {
        let s = snapshot(AiSortingNeed::Nothing, Vec::new(), None);
        assert!(offers_sort(&s, &PLAYLIST));
        let source = |item_kind| Collection::Source {
            plugin: "p".into(),
            id: "x".into(),
            item_kind,
        };
        assert!(offers_sort(&s, &source(ItemKind::Playlist)));
        assert!(!offers_sort(&s, &source(ItemKind::Album)));
        assert!(!offers_sort(&s, &Collection::Album { id: 1 }));
        let off = AiSortingSnapshot {
            available: false,
            ..s.clone()
        };
        assert!(!offers_sort(&off, &PLAYLIST));
    }

    #[test]
    fn the_step_follows_what_the_facet_needs() {
        let model = AiSortingNeed::Model {
            id: "granite".into(),
            name: "Granite Multilingual".into(),
            bytes: 70_000_000,
        };
        let state = |state| TextModelState {
            id: "granite".into(),
            name: "Granite Multilingual".into(),
            bytes: 70_000_000,
            state,
        };
        let s = snapshot(model.clone(), vec![state(TextModelStatus::NotDownloaded)], None);
        assert_eq!(step(&s, &PLAYLIST, None), Step::Choose);
        assert_eq!(
            step(&s, &PLAYLIST, Some(GroupBy::Mood)),
            Step::Download {
                id: "granite",
                name: "Granite Multilingual",
                bytes: 70_000_000,
                failed: None
            }
        );
        let s = snapshot(
            model.clone(),
            vec![state(TextModelStatus::Downloading { fraction: 0.354 })],
            None,
        );
        assert_eq!(
            step(&s, &PLAYLIST, Some(GroupBy::Mood)),
            Step::Downloading {
                id: "granite",
                name: "Granite Multilingual",
                percent: 35
            }
        );
        let s = snapshot(
            model,
            vec![state(TextModelStatus::Failed {
                message: "No network".into(),
            })],
            None,
        );
        assert!(matches!(
            step(&s, &PLAYLIST, Some(GroupBy::Mood)),
            Step::Download {
                failed: Some("No network"),
                ..
            }
        ));
        let s = snapshot(AiSortingNeed::Pro, Vec::new(), None);
        assert_eq!(step(&s, &PLAYLIST, Some(GroupBy::Mood)), Step::Pro);
        // Another facet needs nothing: it starts.
        assert_eq!(step(&s, &PLAYLIST, Some(GroupBy::Singer)), Step::Starting);
        let s = snapshot(
            AiSortingNeed::Unavailable {
                reason: "Not on this device".into(),
            },
            Vec::new(),
            None,
        );
        assert_eq!(
            step(&s, &PLAYLIST, Some(GroupBy::Mood)),
            Step::Unavailable("Not on this device")
        );
    }

    #[test]
    fn only_the_sheets_own_grouping_shows() {
        let running = grouping(
            PLAYLIST,
            GroupBy::Language,
            GroupingState::Running { progress: 0.42 },
        );
        let s = snapshot(AiSortingNeed::Nothing, Vec::new(), Some(running));
        assert!(matches!(
            step(&s, &PLAYLIST, Some(GroupBy::Language)),
            Step::Running { percent: 42, .. }
        ));
        // Another facet, or another playlist: not this sheet's.
        assert_eq!(step(&s, &PLAYLIST, Some(GroupBy::Style)), Step::Starting);
        assert_eq!(
            step(&s, &Collection::Playlist { id: 8 }, Some(GroupBy::Language)),
            Step::Starting
        );
        for (state, expected) in [
            (GroupingState::Done, "done"),
            (GroupingState::Cancelled, "cancelled"),
            (
                GroupingState::Failed {
                    message: "No answer".into(),
                },
                "failed",
            ),
        ] {
            let s = snapshot(
                AiSortingNeed::Nothing,
                Vec::new(),
                Some(grouping(PLAYLIST, GroupBy::Language, state)),
            );
            let shown = match step(&s, &PLAYLIST, Some(GroupBy::Language)) {
                Step::Done(_) => "done",
                Step::Cancelled => "cancelled",
                Step::Failed("No answer") => "failed",
                other => panic!("{other:?}"),
            };
            assert_eq!(shown, expected);
        }
    }

    fn worded(by: GroupBy, key: &str, name: Option<&str>, expected: GroupWord<'_>) {
        let g = group(key, name, &[]);
        assert_eq!(group_word(by, &g), expected, "{key}");
    }

    #[test]
    fn groups_are_worded_by_their_keys() {
        use GroupWord as W;
        worded(GroupBy::Language, "yue", None, W::Cantonese);
        worded(GroupBy::Language, "zxx", None, W::Instrumental);
        worded(GroupBy::Language, "und", None, W::UnknownLanguage);
        worded(GroupBy::Language, "ja", None, W::Language("ja"));
        worded(GroupBy::Singer, "", None, W::UnknownSinger);
        worded(GroupBy::Singer, "lin yue", Some("Lin Yue"), W::Name("Lin Yue"));
        worded(GroupBy::Style, "rnb", None, W::Style(Style::RnB));
        worded(GroupBy::Style, "und", None, W::UnknownStyle);
        worded(GroupBy::Style, "tag:city pop", None, W::Name("city pop"));
        worded(
            GroupBy::Style,
            "tag:city pop",
            Some("City Pop"),
            W::Name("City Pop"),
        );
        worded(GroupBy::Mood, "zxx", None, W::Instrumental);
        worded(GroupBy::Mood, "no-lyrics", None, W::Mood(Mood::NoLyrics));
        worded(GroupBy::Mood, "dreamy", None, W::Name("dreamy"));
        for by in FACETS {
            worded(by, "not-sorted", Some("Spotify"), W::NotSorted("Spotify"));
        }
    }

    #[test]
    fn language_tags_split_at_the_first_subtag() {
        assert_eq!(language_parts("ja"), ("ja".to_owned(), None));
        assert_eq!(language_parts("zh-Hant"), ("zh".to_owned(), Some("Hant")));
        assert_eq!(language_parts("PT_br"), ("pt".to_owned(), Some("br")));
        assert_eq!(language_parts("en-"), ("en".to_owned(), None));
    }

    #[test]
    fn guesses_and_playlist_names() {
        assert!(guessed(&group(
            "sad",
            None,
            &[GroupBasis::Lyrics, GroupBasis::Model]
        )));
        assert!(!guessed(&group("sad", None, &[GroupBasis::Tag])));
        assert_eq!(group_playlist_name("Road Trip", "Calm"), "Road Trip – Calm");
        assert_eq!(percent(0.354), 35);
        assert_eq!(percent(1.7), 100);
        assert_eq!(percent(-1.0), 0);
        assert_eq!(percent(f32::NAN), 0);
    }
}
