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

use std::ops::Range;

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

/// Between the parts of a row, and between the title's column and the album's.
pub const ROW_GAP: i32 = 12;
/// Between the title and the line under it.
const LINE_GAP: i32 = 2;

/// Whether a row `row_width` px wide shows the album in its own column.
pub fn album_column(row_width: i32) -> bool {
    row_width >= ALBUM_COLUMN_FROM
}

/// The title's and the album's columns in `width` px: the title 1.4 parts, the
/// album 1.
pub fn song_columns(width: i32) -> (i32, i32) {
    let room = (width - ROW_GAP).max(0);
    let title = room * 7 / 12;
    (title, room - title)
}

/// How wide each thing beside a row's words is, in px; `None` for what the row does
/// not have or show.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Beside {
    /// What a row is dragged by.
    pub handle: Option<i32>,
    /// The artwork, the number or the avatar.
    pub lead: Option<i32>,
    pub downloaded: Option<i32>,
    /// A year, a count: as wide as its words.
    pub detail: Option<i32>,
    pub link: Option<i32>,
    pub heart: Option<i32>,
    pub length: Option<i32>,
    pub more: Option<i32>,
    pub remove: Option<i32>,
}

/// Where something begins, from the row's start, and how wide it is.
pub type Span = (i32, i32);

/// Where everything in a row stands.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RowPlaces {
    pub handle: Option<Span>,
    pub lead: Option<Span>,
    pub words: Span,
    pub downloaded: Option<Span>,
    pub detail: Option<Span>,
    pub link: Option<Span>,
    pub heart: Option<Span>,
    pub length: Option<Span>,
    pub more: Option<Span>,
    pub remove: Option<Span>,
}

/// What a row needs for everything but its words.
pub fn least_width(beside: &Beside) -> i32 {
    let others = Beside {
        detail: None,
        ..*beside
    };
    -place_row(0, &others).words.1
}

/// Shares a row's `width` out: everything beside the words keeps its width, the heart,
/// the length and More close together, and the words have the rest. A detail takes no
/// more than half of what it shares with them.
pub fn place_row(width: i32, beside: &Beside) -> RowPlaces {
    let mut start = 0;
    let mut from_start = |wide: Option<i32>| {
        let span = (start, wide?);
        start += span.1 + ROW_GAP;
        Some(span)
    };
    let handle = from_start(beside.handle);
    let lead = from_start(beside.lead);
    let mut end = width;
    let from_end = |end: &mut i32, wide: Option<i32>, gap: i32| {
        let wide = wide?;
        let span = (*end - wide, wide);
        *end = span.0 - gap;
        Some(span)
    };
    let remove = from_end(&mut end, beside.remove, ROW_GAP);
    let after = |others: &[Option<i32>]| match others.iter().any(Option::is_some) {
        true => TRAILING_GAP,
        false => ROW_GAP,
    };
    let more = from_end(&mut end, beside.more, after(&[beside.length, beside.heart]));
    let length = from_end(&mut end, beside.length, after(&[beside.heart]));
    let heart = from_end(&mut end, beside.heart, ROW_GAP);
    let link = from_end(&mut end, beside.link, ROW_GAP);
    let taken = beside.downloaded.map_or(0, |wide| wide + ROW_GAP);
    let detail = beside
        .detail
        .map(|wide| wide.min((end - start - taken).max(0) / 2));
    let detail = from_end(&mut end, detail, ROW_GAP);
    let downloaded = from_end(&mut end, beside.downloaded, ROW_GAP);
    RowPlaces {
        handle,
        lead,
        words: (start, end - start),
        downloaded,
        detail,
        link,
        heart,
        length,
        more,
        remove,
    }
}

/// How high a title `title` px high is with the line under it, if it has one.
pub fn lines_height(title: i32, line: Option<i32>) -> i32 {
    title + line.map_or(0, |line| LINE_GAP + line)
}

/// Where the title and the line under it begin, in the middle of `height` px.
pub fn place_lines(height: i32, title: i32, line: Option<i32>) -> (i32, i32) {
    let top = ((height - lines_height(title, line)) / 2).max(0);
    (top, top + title + LINE_GAP)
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

/// Words on one line, and the names in them that open a page.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Words {
    pub text: String,
    /// Where each is in the text, in bytes, and the key of its page.
    pub names: Vec<(Range<usize>, &'static str)>,
}

impl Words {
    pub fn plain(text: &str) -> Words {
        Words {
            text: text.to_owned(),
            names: Vec::new(),
        }
    }

    /// The line under a song's title, or its album's column (docs/ui.md, v0.0.10): the
    /// names, then `after` as plain words, " · " between. Empty ones are left out.
    pub fn of_names(names: &[Name<'_>], after: Option<&str>) -> Words {
        let mut words = Words::default();
        let after = after.map(|text| Name { text, link: None });
        for name in names.iter().chain(after.iter()) {
            if name.text.trim().is_empty() {
                continue;
            }
            if !words.text.is_empty() {
                words.text.push_str(" · ");
            }
            let from = words.text.len();
            words.text.push_str(name.text);
            if let Some(key) = name.link {
                words.names.push((from..words.text.len(), key));
            }
        }
        words
    }

    /// The name that has the byte `at` of the text.
    pub fn name_at(&self, at: usize) -> Option<usize> {
        self.names.iter().position(|(range, _)| range.contains(&at))
    }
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
        assert_eq!(song_columns(492), (280, 200));
        assert_eq!(song_columns(10), (0, 0));
        // The trailing columns: the heart, the length and More, 4 px apart.
        assert_eq!(HEART_WIDTH + TRAILING_GAP + LENGTH_WIDTH, 84);
    }

    #[test]
    fn a_rows_words_have_what_the_others_leave() {
        let song = Beside {
            lead: Some(40),
            heart: Some(HEART_WIDTH),
            length: Some(LENGTH_WIDTH),
            more: Some(28),
            ..Beside::default()
        };
        let places = place_row(900, &song);
        assert_eq!(places.lead, Some((0, 40)));
        assert_eq!(places.more, Some((872, 28)));
        assert_eq!(places.length, Some((820, 48)));
        assert_eq!(places.heart, Some((784, 32)));
        assert_eq!(places.words, (52, 720));
        assert_eq!((places.handle, places.remove, places.detail), (None, None, None));
        // Everything keeps its width, and the words go first.
        assert_eq!(least_width(&song), 180);
        assert_eq!(place_row(180, &song).words, (52, 0));

        // A playlist's entry can be dragged and taken out.
        let entry = Beside {
            handle: Some(16),
            remove: Some(28),
            ..song
        };
        let places = place_row(900, &entry);
        assert_eq!((places.handle, places.lead), (Some((0, 16)), Some((28, 40))));
        assert_eq!((places.remove, places.more), (Some((872, 28)), Some((832, 28))));
        assert_eq!(places.words, (80, 652));

        // A heart alone, or More alone, stands as far from the words as the three do.
        let heart = Beside {
            heart: Some(32),
            ..Beside::default()
        };
        assert_eq!(place_row(100, &heart).words, (0, 56));
        let more = Beside {
            more: Some(28),
            ..Beside::default()
        };
        assert_eq!(place_row(100, &more).words, (0, 60));
    }

    #[test]
    fn a_detail_leaves_the_words_half_the_room() {
        let album = |detail| Beside {
            lead: Some(40),
            downloaded: Some(16),
            detail: Some(detail),
            more: Some(28),
            ..Beside::default()
        };
        let places = place_row(412, &album(60));
        assert_eq!(places.detail, Some((312, 60)));
        assert_eq!(places.downloaded, Some((284, 16)));
        assert_eq!(places.words, (52, 220));
        // 292 px for both, with the mark between them.
        let places = place_row(412, &album(900));
        assert_eq!(places.detail, Some((226, 146)));
        assert_eq!(places.words, (52, 134));
        // It is no part of what a row needs.
        assert_eq!(least_width(&album(900)), least_width(&album(60)));
    }

    #[test]
    fn the_lines_stand_in_the_middle() {
        assert_eq!(place_lines(52, 19, Some(16)), (7, 28));
        assert_eq!(place_lines(52, 19, None).0, 16);
        assert_eq!(place_lines(20, 19, Some(16)).0, 0);
        assert_eq!(lines_height(19, Some(16)), 37);
        assert_eq!(lines_height(19, None), 19);
    }

    #[test]
    fn a_line_knows_where_its_names_are() {
        let artist = Name {
            text: "Björk",
            link: Some("artist"),
        };
        let album = Name {
            text: "Début",
            link: None,
        };
        let words = Words::of_names(&[artist, album], Some("Also in Jellyfin"));
        assert_eq!(words.text, "Björk · Début · Also in Jellyfin");
        assert_eq!(words.names, [(0..6, "artist")]);
        assert_eq!(&words.text[words.names[0].0.clone()], "Björk");
        assert_eq!((words.name_at(0), words.name_at(5)), (Some(0), Some(0)));
        assert_eq!((words.name_at(6), words.name_at(12)), (None, None));
        // An album that has a page, after an artist without a name.
        let none = Name { text: " ", ..artist };
        let both = [
            none,
            Name {
                link: Some("album"),
                ..album
            },
        ];
        let words = Words::of_names(&both, None);
        assert_eq!(
            (words.text.as_str(), &words.names[..]),
            ("Début", &[(0..6, "album")][..])
        );
        assert_eq!(Words::of_names(&[], None), Words::default());
        assert_eq!(Words::plain("12 songs").names, []);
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
