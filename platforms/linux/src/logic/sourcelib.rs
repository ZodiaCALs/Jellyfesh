//! The sources' likes and playlists (ADR-0024 §2–3; docs/ui.md,
//! "Favourites" and "Playlists"), from the core's `SourceLibrary` slice.
//! After the library's own, each signed-in source has a section with its
//! name and credit: Favourites shows its liked songs, albums and artists,
//! Playlists its playlists. The pages ask for fresh lists when they open,
//! and again when returned to after ten minutes; the core never polls.
//!
//! On Favourites a source whose likes came back empty still shows its
//! name, with "Nothing liked in {Service} yet."; one whose likes failed
//! shows the reason (v0.0.9).

use jf_core::{SourceLibrary, SourceLibraryList, SourceLibraryPart, SourceLibrarySnapshot};

/// How long a page's lists count as fresh before it asks again (ms).
pub const REFRESH_AFTER_MS: i64 = 10 * 60 * 1000;

/// Whether a page shown at `now_ms` asks for fresh lists, given when it
/// last asked.
pub fn should_refresh(last_ms: Option<i64>, now_ms: i64) -> bool {
    last_ms.is_none_or(|last| now_ms - last >= REFRESH_AFTER_MS)
}

/// Whether a source's list offers Play and Shuffle for all of it (ADR-0044):
/// its liked songs, once some are listed, from a source that plays in
/// Jellyfesh (a remote source's songs never join the queue). The core
/// fetches every page (`Collection::LikedSongs`); a Shuffle gathers them all
/// first.
pub fn plays_whole(list: &SourceLibraryList, remote: bool) -> bool {
    list.part == SourceLibraryPart::LikedSongs && !list.entries.is_empty() && !remote
}

/// A list worth showing: it has entries, or something to say (it is
/// loading, or why it failed).
fn shows(list: &SourceLibraryList) -> bool {
    !list.entries.is_empty() || list.loading || list.error.is_some()
}

/// What a page shows of one source under its name.
#[derive(Debug, PartialEq)]
pub enum Shown<'a> {
    /// Its lists that have entries, are loading or say why they failed, in
    /// the core's order.
    Lists(Vec<&'a SourceLibraryList>),
    /// Every liked list came back empty: "Nothing liked in {Service} yet."
    /// With the list loaded last, for "Updated {time} ago".
    NothingLiked(&'a SourceLibraryList),
}

/// One source's section: the source and what shows under its name.
#[derive(Debug, PartialEq)]
pub struct Section<'a> {
    pub source: &'a SourceLibrary,
    pub shown: Shown<'a>,
}

/// Favourites: each source with its liked songs, albums and artists that
/// have entries, are loading or failed. A source whose liked lists all came
/// back empty is still listed (`Shown::NothingLiked`); one whose lists have
/// not come back yet, or that keeps no likes at all, is left out: nothing
/// is known of its likes.
pub fn likes(s: &SourceLibrarySnapshot) -> Vec<Section<'_>> {
    s.sources
        .iter()
        .filter_map(|source| {
            let liked: Vec<&SourceLibraryList> = source
                .lists
                .iter()
                .filter(|l| l.part != SourceLibraryPart::Playlists)
                .collect();
            let lists: Vec<&SourceLibraryList> = liked.iter().copied().filter(|l| shows(l)).collect();
            let shown = if !lists.is_empty() {
                Shown::Lists(lists)
            } else {
                // Empty only once every liked list has come back at least once.
                let newest = liked.iter().copied().max_by_key(|l| l.refreshed_at_ms)?;
                if liked.iter().any(|l| l.refreshed_at_ms.is_none()) {
                    return None;
                }
                Shown::NothingLiked(newest)
            };
            Some(Section { source, shown })
        })
        .collect()
}

/// Whether Favourites shows some source's likes (or their refresh, or why
/// they failed), not only sources that like nothing yet. Without favourites
/// of its own the page says "No Favourites Yet" above those.
pub fn any_liked(sections: &[Section<'_>]) -> bool {
    sections.iter().any(|s| matches!(s.shown, Shown::Lists(_)))
}

/// Playlists: each source with its playlists that have entries, are
/// loading or failed.
pub fn playlists(s: &SourceLibrarySnapshot) -> Vec<Section<'_>> {
    of_part(s, SourceLibraryPart::Playlists)
}

/// Albums and Artists (docs/ui.md, v0.0.10): each source with its liked
/// albums, or its followed artists, that have entries, are loading or
/// failed, after the library's own.
pub fn liked(s: &SourceLibrarySnapshot, artists: bool) -> Vec<Section<'_>> {
    of_part(
        s,
        if artists {
            SourceLibraryPart::LikedArtists
        } else {
            SourceLibraryPart::LikedAlbums
        },
    )
}

/// Each source with its `part` list, where it shows.
fn of_part(s: &SourceLibrarySnapshot, part: SourceLibraryPart) -> Vec<Section<'_>> {
    s.sources
        .iter()
        .filter_map(|source| {
            let lists: Vec<&SourceLibraryList> = source
                .lists
                .iter()
                .filter(|l| l.part == part && shows(l))
                .collect();
            (!lists.is_empty()).then_some(Section {
                source,
                shown: Shown::Lists(lists),
            })
        })
        .collect()
}

/// What the person's lists say of a source's playlist: whether it is
/// their own, and whether its service lists its songs (when false, its page
/// says "{Service} lists this playlist's songs only in {Service}." and offers
/// no Save as Playlist…). `None` for a playlist not in their lists.
pub fn playlist_facts(s: &SourceLibrarySnapshot, plugin: &str, id: &str) -> Option<(bool, bool)> {
    s.sources
        .iter()
        .filter(|source| source.plugin == plugin)
        .flat_map(|source| source.lists.iter())
        .filter(|list| list.part == SourceLibraryPart::Playlists)
        .flat_map(|list| list.entries.iter())
        .find(|entry| entry.item.id == id)
        .map(|entry| (entry.owned, entry.songs_listed))
}

/// How long ago a cached list was loaded, for "Updated {time} ago".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Age {
    Minutes(u64),
    Hours(u64),
    Days(u64),
}

/// The age of a list loaded at `refreshed_at_ms`, at least a minute; `None`
/// while it loads or before it ever has.
pub fn age(list: &SourceLibraryList, now_ms: i64) -> Option<Age> {
    if list.loading {
        return None;
    }
    Some(age_since(list.refreshed_at_ms?, now_ms))
}

/// How long ago `then_ms` was (ms since the epoch), at least a minute.
pub fn age_since(then_ms: i64, now_ms: i64) -> Age {
    let minutes = (now_ms - then_ms).max(0) as u64 / 60_000;
    match minutes {
        0..60 => Age::Minutes(minutes.max(1)),
        60..1440 => Age::Hours(minutes / 60),
        _ => Age::Days(minutes / 1440),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jf_core::{ItemKind, SourceItem, SourceLibraryEntry};

    fn entry(title: &str) -> SourceLibraryEntry {
        SourceLibraryEntry {
            item: SourceItem {
                source: "s".into(),
                kind: ItemKind::Track,
                id: title.into(),
                title: title.into(),
                subtitle: None,
                album: None,
                duration_ms: None,
                artwork: None,
                artwork_hash: None,
                playable: true,
                unplayable_reason: None,
                track: None,
                also_in: Vec::new(),
                link: None,
                artist_id: None,
                album_id: None,
                downloaded: false,
            },
            owned: false,
            songs_listed: true,
        }
    }

    fn list(part: SourceLibraryPart, entries: Vec<SourceLibraryEntry>) -> SourceLibraryList {
        SourceLibraryList {
            part,
            entries,
            total: None,
            next: None,
            refreshed_at_ms: Some(0),
            loading: false,
            error: None,
        }
    }

    fn source(plugin: &str, lists: Vec<SourceLibraryList>) -> SourceLibrary {
        SourceLibrary {
            plugin: plugin.into(),
            name: plugin.into(),
            attribution: None,
            lists,
        }
    }

    #[test]
    fn liked_songs_play_whole_unless_remote() {
        let songs = list(SourceLibraryPart::LikedSongs, vec![entry("x")]);
        assert!(plays_whole(&songs, false));
        assert!(
            !plays_whole(&songs, true),
            "a remote source's songs never join the queue"
        );
        assert!(!plays_whole(&list(SourceLibraryPart::LikedSongs, vec![]), false));
        assert!(!plays_whole(
            &list(SourceLibraryPart::Playlists, vec![entry("p")]),
            false
        ));
    }

    #[test]
    fn asks_again_after_ten_minutes() {
        assert!(should_refresh(None, 5));
        assert!(!should_refresh(Some(0), REFRESH_AFTER_MS - 1));
        assert!(should_refresh(Some(0), REFRESH_AFTER_MS));
    }

    #[test]
    fn favourites_and_playlists_show_what_the_sources_keep() {
        let mut failed = list(SourceLibraryPart::LikedArtists, vec![]);
        failed.error = Some("Sign in again.".into());
        let s = SourceLibrarySnapshot {
            version: 1,
            sources: vec![
                source(
                    "a",
                    vec![
                        list(SourceLibraryPart::LikedSongs, vec![entry("x")]),
                        list(SourceLibraryPart::LikedAlbums, vec![]),
                        failed,
                        list(SourceLibraryPart::Playlists, vec![entry("p")]),
                    ],
                ),
                source("b", vec![list(SourceLibraryPart::Playlists, vec![])]),
            ],
        };
        let likes = likes(&s);
        // "b" keeps no likes, only playlists: it is not on Favourites.
        assert_eq!(likes.len(), 1);
        let Shown::Lists(lists) = &likes[0].shown else {
            panic!("a's lists: {:?}", likes[0].shown);
        };
        let parts: Vec<SourceLibraryPart> = lists.iter().map(|l| l.part).collect();
        assert_eq!(
            parts,
            [SourceLibraryPart::LikedSongs, SourceLibraryPart::LikedArtists]
        );
        let playlists = playlists(&s);
        let plugins: Vec<&str> = playlists.iter().map(|s| s.source.plugin.as_str()).collect();
        assert_eq!(plugins, ["a"]);
        // Albums: "a"'s liked albums came back empty, so no section; Artists:
        // its followed artists failed, so its section says why.
        assert!(liked(&s, false).is_empty());
        let artists = liked(&s, true);
        assert_eq!(artists.len(), 1);
        let Shown::Lists(lists) = &artists[0].shown else {
            panic!("a's artists: {:?}", artists[0].shown);
        };
        assert_eq!(lists[0].part, SourceLibraryPart::LikedArtists);
    }

    #[test]
    fn a_source_whose_likes_came_back_empty_still_shows_its_name() {
        let mut songs = list(SourceLibraryPart::LikedSongs, vec![]);
        songs.refreshed_at_ms = Some(5);
        let albums = list(SourceLibraryPart::LikedAlbums, vec![]);
        let s = SourceLibrarySnapshot {
            version: 1,
            sources: vec![source(
                "jelly",
                vec![
                    songs,
                    albums,
                    list(SourceLibraryPart::Playlists, vec![entry("p")]),
                ],
            )],
        };
        let likes = likes(&s);
        assert_eq!(likes.len(), 1);
        assert_eq!(likes[0].source.plugin, "jelly");
        // "Nothing liked in Jelly yet.", updated when the newest list came back.
        let Shown::NothingLiked(newest) = likes[0].shown else {
            panic!("jelly: {:?}", likes[0].shown);
        };
        assert_eq!(newest.part, SourceLibraryPart::LikedSongs);
        assert_eq!(newest.refreshed_at_ms, Some(5));
        // Nothing liked anywhere: "No Favourites Yet" shows above it.
        assert!(!any_liked(&likes));
    }

    #[test]
    fn a_source_whose_likes_failed_shows_why_and_one_loading_says_so() {
        let mut failed = list(SourceLibraryPart::LikedSongs, vec![]);
        failed.error = Some("Sign in to Jelly again.".into());
        let mut loading = list(SourceLibraryPart::LikedSongs, vec![]);
        loading.refreshed_at_ms = None;
        loading.loading = true;
        // Never asked yet: nothing is known of its likes.
        let mut unasked = list(SourceLibraryPart::LikedSongs, vec![]);
        unasked.refreshed_at_ms = None;
        let s = SourceLibrarySnapshot {
            version: 1,
            sources: vec![
                source(
                    "failed",
                    vec![failed, list(SourceLibraryPart::LikedAlbums, vec![])],
                ),
                source(
                    "loading",
                    vec![loading, list(SourceLibraryPart::LikedAlbums, vec![])],
                ),
                source(
                    "unasked",
                    vec![unasked, list(SourceLibraryPart::LikedAlbums, vec![])],
                ),
            ],
        };
        let likes = likes(&s);
        let plugins: Vec<&str> = likes.iter().map(|s| s.source.plugin.as_str()).collect();
        assert_eq!(plugins, ["failed", "loading"]);
        let parts = |shown: &Shown<'_>| match shown {
            Shown::Lists(lists) => lists.iter().map(|l| l.part).collect::<Vec<_>>(),
            Shown::NothingLiked(_) => panic!("not empty: {shown:?}"),
        };
        // The failed list says why; the empty one beside it is left out.
        assert_eq!(parts(&likes[0].shown), [SourceLibraryPart::LikedSongs]);
        let Shown::Lists(lists) = &likes[0].shown else {
            unreachable!()
        };
        assert_eq!(lists[0].error.as_deref(), Some("Sign in to Jelly again."));
        // The loading list shows (with a spinner) until it comes back.
        assert_eq!(parts(&likes[1].shown), [SourceLibraryPart::LikedSongs]);
        assert!(any_liked(&likes));
    }

    #[test]
    fn knows_whether_a_playlists_songs_are_listed() {
        let mut followed = entry("p");
        followed.item.kind = ItemKind::Playlist;
        followed.songs_listed = false;
        let mut own = entry("q");
        own.item.kind = ItemKind::Playlist;
        own.owned = true;
        let s = SourceLibrarySnapshot {
            version: 1,
            sources: vec![source(
                "a",
                vec![list(SourceLibraryPart::Playlists, vec![followed, own])],
            )],
        };
        assert_eq!(playlist_facts(&s, "a", "p"), Some((false, false)));
        assert_eq!(playlist_facts(&s, "a", "q"), Some((true, true)));
        assert_eq!(playlist_facts(&s, "a", "x"), None);
        assert_eq!(playlist_facts(&s, "b", "p"), None);
    }

    #[test]
    fn cached_lists_say_how_old_they_are() {
        let mut l = list(SourceLibraryPart::LikedSongs, vec![]);
        l.refreshed_at_ms = Some(0);
        assert_eq!(age(&l, 10_000), Some(Age::Minutes(1)));
        assert_eq!(age(&l, 5 * 60_000), Some(Age::Minutes(5)));
        assert_eq!(age(&l, 3 * 3_600_000), Some(Age::Hours(3)));
        assert_eq!(age(&l, 50 * 3_600_000), Some(Age::Days(2)));
        l.loading = true;
        assert_eq!(age(&l, 5 * 60_000), None);
        l.loading = false;
        l.refreshed_at_ms = None;
        assert_eq!(age(&l, 5 * 60_000), None);
    }
}
