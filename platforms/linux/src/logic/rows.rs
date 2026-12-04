//! What a list row and a grid card offer around their artwork (docs/ui.md,
//! "Rows and cards", v0.0.9): a song row shows a play button over its
//! artwork or number, and More at its end, while the pointer is over it or
//! it has keyboard focus; album and playlist cards show a play button on
//! the cover and More. The play button plays from the row, as activating
//! it does. Right-click opens the same menu as More.
//!
//! A source's song keeps its album, artist and link wherever it shows
//! (ADR-0027 §2): its row's menu works from the same source item as a
//! search row's, so it offers Go to Album, Go to Artist and Open in
//! {Service} whenever the source has them.

use jf_core::{Collection, ItemKind, QueueItem, SourceItem, SourceTrack, TrackRef, TrackRow};

use crate::logic::links::{self, MainAction};

/// Whether a row shows the play button: a song that plays here. A library
/// song (or a queue or playlist entry) plays when it is there; a source's
/// song when its main action is Play (not one that only opens its link).
pub fn row_plays(track: bool, playable: bool, source: Option<&SourceItem>) -> bool {
    match source {
        Some(item) => item.kind == ItemKind::Track && links::main_action(item) == MainAction::Play,
        None => track && playable,
    }
}

/// A source's song as the source item its menu works from, as a search
/// row's (Go to Album and Go to Artist in its source, Download where the
/// source allows it, Open in {Service} with `link`): the queue's and Now
/// Playing's songs, with the ids they were queued with.
pub fn source_song(song: &SourceTrack, link: Option<String>) -> SourceItem {
    SourceItem {
        source: song.plugin.clone(),
        kind: ItemKind::Track,
        id: song.id.clone(),
        title: song.title.clone(),
        subtitle: song.artist.clone(),
        album: song.album.clone(),
        duration_ms: song.duration_ms,
        artwork: None,
        artwork_hash: None,
        playable: true,
        unplayable_reason: None,
        track: Some(TrackRef::Source(song.clone())),
        also_in: Vec::new(),
        link,
        artist_id: song.artist_id.clone(),
        album_id: song.album_id.clone(),
        downloaded: false,
    }
}

/// A track row's source item (Home, Favourites, playlists, history): a
/// source's song with the row's ids, else those it was queued with, and
/// the row's link. `None` for library songs and files.
pub fn row_source(row: &TrackRow) -> Option<SourceItem> {
    let TrackRef::Source(song) = &row.track else {
        return None;
    };
    let item = source_song(song, row.link.clone());
    Some(SourceItem {
        title: row.title.clone(),
        subtitle: row.artist.clone().or(item.subtitle),
        album: row.album.clone().or(item.album),
        duration_ms: row.duration_ms.or(item.duration_ms),
        artwork: row.artwork.clone(),
        artwork_hash: row.artwork_hash.clone(),
        playable: !row.missing,
        artist_id: row.artist_id.clone().or(item.artist_id),
        album_id: row.album_id.clone().or(item.album_id),
        downloaded: row.downloaded,
        ..item
    })
}

/// A queue entry's source item: a source's song with the ids it was queued
/// with and the entry's link, so its menu offers Open in {Service} when the
/// plugin has a page for it (ADR-0028 §3). `None` for library songs and
/// files.
pub fn queue_source(entry: &QueueItem) -> Option<SourceItem> {
    match &entry.track {
        TrackRef::Source(song) => Some(source_song(song, entry.link.clone())),
        _ => None,
    }
}

/// Whether a card shows the play button on its cover: an album or a
/// playlist that plays here.
pub fn card_plays(kind: ItemKind, playable: bool) -> bool {
    playable && matches!(kind, ItemKind::Album | ItemKind::Playlist)
}

/// Whether an item's menu (right click or More, away from its own page)
/// starts with Play and Shuffle: albums, artists and playlists, the
/// library's and the sources'.
pub fn menu_plays(kind: ItemKind) -> bool {
    matches!(kind, ItemKind::Album | ItemKind::Artist | ItemKind::Playlist)
}

/// Whether Add to Playlist… is offered for what an item's menu would add
/// (where Play Next and Play Last are): songs, the library's albums,
/// artists and playlists, and a source's albums and playlists (ADR-0028
/// §1; docs/ui.md, "Rows and cards").
pub fn offers_add_to_playlist(collection: &Collection) -> bool {
    match collection {
        Collection::Source { item_kind, .. } => matches!(item_kind, ItemKind::Album | ItemKind::Playlist),
        _ => true,
    }
}

/// Whether the core adds a collection to a playlist whole
/// (`AddCollectionToPlaylist`): a source's, whose songs the app cannot
/// gather; the core fetches them through the plugin.
pub fn added_whole(collection: &Collection) -> bool {
    matches!(collection, Collection::Source { .. })
}

/// From this row width (px) a song row gives the album a column of its own
/// (docs/ui.md, v0.0.10); narrower, the line under the title reads "Artist ·
/// Album".
pub const ALBUM_COLUMN_FROM: i32 = 720;

/// A song row's trailing columns keep these widths, `TRAILING_GAP` apart,
/// so they line up down a list: the heart, the length (tabular figures,
/// end-aligned) and More.
pub const HEART_WIDTH: i32 = 32;
pub const LENGTH_WIDTH: i32 = 48;
pub const TRAILING_GAP: i32 = 4;

/// Whether a row `row_width` px wide shows the album in its own column.
pub fn album_column(row_width: i32) -> bool {
    row_width >= ALBUM_COLUMN_FROM
}

/// The title's and the album's columns in `width` px with `gap` between
/// them: the title 1.4 parts, the album 1.
pub fn song_columns(width: i32, gap: i32) -> (i32, i32) {
    let room = (width - gap).max(0);
    let title = room * 7 / 12;
    (title, room - title)
}

/// A name under a song's title: its words, and the key of the page it opens
/// (`None`: plain text).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Name<'a> {
    pub text: &'a str,
    pub link: Option<&'static str>,
}

/// `text` for Pango markup.
pub fn escape_markup(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

/// The line under a song's title as Pango markup (docs/ui.md, v0.0.10):
/// the names, each a link to its page where it has one (the link's `href`
/// is the page's key), then `after` as plain words, " · " between. Empty
/// names are left out.
pub fn names_markup(names: &[Name<'_>], after: Option<&str>) -> String {
    let mut parts: Vec<String> = names
        .iter()
        .filter(|n| !n.text.trim().is_empty())
        .map(|n| match n.link {
            Some(key) => format!("<a href=\"{key}\">{}</a>", escape_markup(n.text)),
            None => escape_markup(n.text),
        })
        .collect();
    parts.extend(after.filter(|a| !a.trim().is_empty()).map(escape_markup));
    parts.join(" · ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::browse;

    fn item(kind: ItemKind, playable: bool, link: bool) -> SourceItem {
        let track = (kind == ItemKind::Track && playable).then(|| {
            let song: SourceTrack =
                serde_json::from_str(r#"{"plugin":"org.example.music","id":"7","title":"Sample"}"#)
                    .expect("a source track");
            TrackRef::Source(song)
        });
        SourceItem {
            source: "org.example.music".into(),
            kind,
            id: "7".into(),
            title: "Sample".into(),
            subtitle: None,
            album: None,
            duration_ms: None,
            artwork: None,
            artwork_hash: None,
            playable,
            unplayable_reason: None,
            track,
            also_in: Vec::new(),
            link: link.then(|| "https://music.example.com/7".into()),
            artist_id: None,
            album_id: None,
            downloaded: false,
        }
    }

    #[test]
    fn songs_that_play_here_show_the_play_button() {
        // Library songs, queue and playlist entries.
        assert!(row_plays(true, true, None));
        // A missing file does not play.
        assert!(!row_plays(true, false, None));
        // Albums, artists and playlists in a list open their pages.
        assert!(!row_plays(false, true, None));
        // A source's song that plays here.
        assert!(row_plays(true, true, Some(&item(ItemKind::Track, true, true))));
        // One that only opens in its service, or cannot play at all.
        assert!(!row_plays(
            false,
            false,
            Some(&item(ItemKind::Track, false, true))
        ));
        assert!(!row_plays(
            false,
            false,
            Some(&item(ItemKind::Track, false, false))
        ));
        // A source's album row opens its page.
        assert!(!row_plays(false, true, Some(&item(ItemKind::Album, true, true))));
    }

    #[test]
    fn album_and_playlist_cards_play_from_the_cover() {
        assert!(card_plays(ItemKind::Album, true));
        assert!(card_plays(ItemKind::Playlist, true));
        assert!(!card_plays(ItemKind::Album, false));
        assert!(!card_plays(ItemKind::Artist, true));
        assert!(!card_plays(ItemKind::Track, true));
        assert!(!card_plays(ItemKind::Folder, true));
    }

    #[test]
    fn a_sources_albums_and_playlists_go_to_a_playlist_whole() {
        let source = |item_kind| Collection::Source {
            plugin: "org.example.music".into(),
            id: "al1".into(),
            item_kind,
        };
        for kind in [ItemKind::Album, ItemKind::Playlist] {
            assert!(offers_add_to_playlist(&source(kind)), "{kind:?}");
            assert!(added_whole(&source(kind)), "the core fetches its songs");
        }
        assert!(!offers_add_to_playlist(&source(ItemKind::Artist)));
        assert!(!offers_add_to_playlist(&source(ItemKind::Folder)));
        // The library's collections and songs: the app gathers the songs.
        for library in [
            Collection::Album { id: 3 },
            Collection::Artist { id: 4 },
            Collection::Playlist { id: 5 },
            Collection::Tracks { tracks: Vec::new() },
        ] {
            assert!(offers_add_to_playlist(&library));
            assert!(!added_whole(&library));
        }
    }

    #[test]
    fn container_menus_start_with_play_and_shuffle() {
        assert!(menu_plays(ItemKind::Album));
        assert!(menu_plays(ItemKind::Artist));
        assert!(menu_plays(ItemKind::Playlist));
        assert!(!menu_plays(ItemKind::Track));
        assert!(!menu_plays(ItemKind::Folder));
    }

    fn queued(artist_id: Option<&str>, album_id: Option<&str>) -> SourceTrack {
        SourceTrack {
            plugin: "org.example.music".into(),
            id: "7".into(),
            title: "Sample".into(),
            artist: Some("Example Artist".into()),
            album: Some("Example Album".into()),
            duration_ms: Some(200_000),
            artwork_url: None,
            isrc: None,
            artist_id: artist_id.map(String::from),
            album_id: album_id.map(String::from),
        }
    }

    fn row(track: TrackRef) -> TrackRow {
        TrackRow {
            track,
            title: "Sample".into(),
            artist: Some("Example Artist".into()),
            album: Some("Example Album".into()),
            duration_ms: Some(200_000),
            artwork: None,
            artwork_hash: None,
            favorite: false,
            missing: false,
            downloaded: false,
            artist_id: None,
            album_id: None,
            link: None,
        }
    }

    #[test]
    fn a_source_songs_row_keeps_its_album_artist_and_link() {
        let mut r = row(TrackRef::Source(queued(None, None)));
        r.artist_id = Some("ar1".into());
        r.album_id = Some("al1".into());
        r.link = Some("https://music.example.com/song/7".into());
        let item = row_source(&r).expect("a source song");
        assert_eq!(item.source, "org.example.music");
        assert_eq!(item.kind, ItemKind::Track);
        assert_eq!(item.link.as_deref(), Some("https://music.example.com/song/7"));
        // Go to Album and Go to Artist lead to them in the same source.
        let album = browse::album_of(&item).expect("its album");
        assert_eq!(
            (album.plugin.as_str(), album.id.as_str()),
            ("org.example.music", "al1")
        );
        let artist = browse::artist_of(&item).expect("its artist");
        assert_eq!(
            (artist.plugin.as_str(), artist.id.as_str()),
            ("org.example.music", "ar1")
        );
        // It plays from its row.
        assert!(row_plays(true, true, Some(&item)));
    }

    #[test]
    fn a_rows_cover_goes_with_its_source_item() {
        let mut r = row(TrackRef::Source(queued(None, None)));
        assert_eq!(row_source(&r).expect("a source song").artwork_hash, None);
        r.artwork_hash = Some("c0ffee".into());
        assert_eq!(
            row_source(&r).expect("a source song").artwork_hash.as_deref(),
            Some("c0ffee")
        );
    }

    #[test]
    fn a_queued_source_song_keeps_its_link() {
        let mut entry = QueueItem {
            uid: 9,
            track: TrackRef::Source(queued(Some("ar1"), Some("al1"))),
            link: Some("https://music.example.com/song/7".into()),
        };
        let item = queue_source(&entry).expect("a source song");
        assert_eq!(item.link.as_deref(), Some("https://music.example.com/song/7"));
        assert!(links::openable(item.link.as_deref().unwrap_or_default()));
        assert_eq!(browse::album_of(&item).map(|c| c.id), Some("al1".into()));
        assert_eq!(browse::artist_of(&item).map(|c| c.id), Some("ar1".into()));
        // A plugin without a song template: no Open in {Service}.
        entry.link = None;
        assert_eq!(queue_source(&entry).and_then(|i| i.link), None);
        // Library songs and files have no source item.
        entry.track = TrackRef::Library(3);
        assert!(queue_source(&entry).is_none());
    }

    #[test]
    fn a_row_without_ids_uses_those_its_song_was_queued_with() {
        let item =
            row_source(&row(TrackRef::Source(queued(Some("ar2"), Some("al2"))))).expect("a source song");
        assert_eq!(item.artist_id.as_deref(), Some("ar2"));
        assert_eq!(item.album_id.as_deref(), Some("al2"));
        // Stored before v0.0.9: no ids, no Go to Album or Go to Artist.
        let old = row_source(&row(TrackRef::Source(queued(None, None)))).expect("a source song");
        assert!(browse::album_of(&old).is_none());
        assert!(browse::artist_of(&old).is_none());
    }

    #[test]
    fn library_songs_and_files_have_no_source_item() {
        assert!(row_source(&row(TrackRef::Library(3))).is_none());
        assert!(row_source(&row(TrackRef::File("/music/a.flac".into()))).is_none());
    }

    #[test]
    fn a_queued_source_song_keeps_its_ids() {
        let item = source_song(&queued(Some("ar3"), Some("al3")), None);
        assert_eq!(item.link, None);
        assert_eq!(browse::album_of(&item).map(|c| c.id), Some("al3".into()));
        assert_eq!(browse::artist_of(&item).map(|c| c.id), Some("ar3".into()));
    }

    #[test]
    fn the_album_has_its_own_column_from_720_px() {
        assert!(!album_column(719));
        assert!(album_column(720));
        // The title 1.4 parts, the album 1, 12 px apart.
        assert_eq!(song_columns(492, 12), (280, 200));
        assert_eq!(song_columns(10, 12), (0, 0));
        // The trailing columns: the heart, the length and More, 4 px apart.
        assert_eq!(HEART_WIDTH + TRAILING_GAP + LENGTH_WIDTH, 84);
    }

    #[test]
    fn names_link_to_their_pages_and_the_rest_is_text() {
        let artist = Name {
            text: "Tom & Jerry",
            link: Some("artist"),
        };
        let album = Name {
            text: "<Live>",
            link: None,
        };
        assert_eq!(
            names_markup(&[artist, album], Some("Also in Example")),
            "<a href=\"artist\">Tom &amp; Jerry</a> · &lt;Live&gt; · Also in Example"
        );
        // A name without words, or nothing after, is left out.
        let empty = Name {
            text: " ",
            link: Some("album"),
        };
        assert_eq!(
            names_markup(&[artist, empty], None),
            "<a href=\"artist\">Tom &amp; Jerry</a>"
        );
        assert_eq!(escape_markup("\"It's\""), "&quot;It&#39;s&quot;");
    }
}
