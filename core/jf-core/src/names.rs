//! Now Playing's artist and album links (ADR-0038 §3): the artist line in
//! pieces, each name with the page it opens, and the album's page, for a
//! library song, a source's song and a remote session's track.

use jf_session::SourceTrack;

use crate::types::{ArtistLink, ItemKind, ItemRef, SourceItem};

/// A library song's artist line: its artists' names (`Library::artist_pieces`)
/// linked to the library's artist pages.
pub(crate) fn library_artists(pieces: Vec<jf_library::ArtistPiece>) -> Vec<ArtistLink> {
    pieces
        .into_iter()
        .map(|piece| ArtistLink {
            text: piece.text,
            page: piece.artist.map(|id| ItemRef::Artist { id }),
        })
        .collect()
}

/// A library song's album page.
pub(crate) fn library_album(album: Option<&str>, album_id: Option<i64>) -> Option<ItemRef> {
    shown(album)?;
    album_id.map(|id| ItemRef::Album { id })
}

/// A file's artist line: plain text, as files have no pages.
pub(crate) fn plain_artists(artist: Option<&str>) -> Vec<ArtistLink> {
    shown(artist).map(|text| vec![plain(text)]).unwrap_or_default()
}

/// A source's song's artist line: its primary artist (the name before the
/// first separator merging knows, `merge::primary_artist_name`) linked to the
/// source's artist page when the source gave the artist's id, the rest as
/// written. Plugins give only the primary artist's id, so the other names
/// stay plain text.
pub(crate) fn source_artists(plugin: &str, artist: Option<&str>, artist_id: Option<&str>) -> Vec<ArtistLink> {
    let Some(text) = shown(artist) else {
        return Vec::new();
    };
    let Some(id) = artist_id.filter(|id| !id.trim().is_empty()) else {
        return vec![plain(text)];
    };
    let page = ItemRef::Source {
        plugin: plugin.to_owned(),
        item_kind: ItemKind::Artist,
        id: id.to_owned(),
    };
    let primary = jf_plugin_host::merge::primary_artist_name(text);
    if primary.is_empty() {
        return vec![ArtistLink {
            text: text.to_owned(),
            page: Some(page),
        }];
    }
    // `primary` is a slice of `text`.
    let start = (primary.as_ptr() as usize) - (text.as_ptr() as usize);
    let end = start + primary.len();
    let mut links = Vec::new();
    if start > 0 {
        links.push(plain(&text[..start]));
    }
    links.push(ArtistLink {
        text: primary.to_owned(),
        page: Some(page),
    });
    if end < text.len() {
        links.push(plain(&text[end..]));
    }
    links
}

/// A source's song's album page, when the source gave the album's id.
pub(crate) fn source_album(plugin: &str, album: Option<&str>, album_id: Option<&str>) -> Option<ItemRef> {
    shown(album)?;
    let id = album_id.filter(|id| !id.trim().is_empty())?;
    Some(ItemRef::Source {
        plugin: plugin.to_owned(),
        item_kind: ItemKind::Album,
        id: id.to_owned(),
    })
}

/// A source track's artist line and album page.
pub(crate) fn source_track(track: &SourceTrack) -> (Vec<ArtistLink>, Option<ItemRef>) {
    (
        source_artists(&track.plugin, track.artist.as_deref(), track.artist_id.as_deref()),
        source_album(&track.plugin, track.album.as_deref(), track.album_id.as_deref()),
    )
}

/// A remote session's track: as a source's song.
pub(crate) fn remote_item(item: Option<&SourceItem>) -> (Vec<ArtistLink>, Option<ItemRef>) {
    let Some(item) = item else {
        return (Vec::new(), None);
    };
    (
        source_artists(&item.source, item.subtitle.as_deref(), item.artist_id.as_deref()),
        source_album(&item.source, item.album.as_deref(), item.album_id.as_deref()),
    )
}

fn shown(text: Option<&str>) -> Option<&str> {
    text.map(str::trim).filter(|t| !t.is_empty())
}

fn plain(text: &str) -> ArtistLink {
    ArtistLink {
        text: text.to_owned(),
        page: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn artist(plugin: &str, id: &str) -> Option<ItemRef> {
        Some(ItemRef::Source {
            plugin: plugin.into(),
            item_kind: ItemKind::Artist,
            id: id.into(),
        })
    }

    fn texts(links: &[ArtistLink]) -> String {
        links.iter().map(|l| l.text.as_str()).collect()
    }

    #[test]
    fn a_sources_primary_artist_opens_its_page() {
        let links = source_artists("org.x", Some("Main Artist, Guest feat. Other"), Some("a1"));
        assert_eq!(links.len(), 2);
        assert_eq!(links[0].text, "Main Artist");
        assert_eq!(links[0].page, artist("org.x", "a1"));
        assert_eq!(links[1].text, ", Guest feat. Other");
        assert_eq!(links[1].page, None, "plugins name only the primary artist");
        assert_eq!(texts(&links), "Main Artist, Guest feat. Other");

        let one = source_artists("org.x", Some(" Solo "), Some("a2"));
        assert_eq!(one.len(), 1);
        assert_eq!(one[0].text, "Solo");
        assert_eq!(one[0].page, artist("org.x", "a2"));
    }

    #[test]
    fn without_an_id_the_names_are_plain() {
        let links = source_artists("org.x", Some("A & B"), None);
        assert_eq!(links.len(), 1);
        assert_eq!((links[0].text.as_str(), &links[0].page), ("A & B", &None));
        assert_eq!(source_artists("org.x", Some("A"), Some(" ")).len(), 1);
        assert!(source_artists("org.x", Some("A"), Some(" "))[0].page.is_none());
        assert!(source_artists("org.x", None, Some("a1")).is_empty());
        assert!(source_artists("org.x", Some(""), Some("a1")).is_empty());
        assert_eq!(plain_artists(Some("A feat. B")).len(), 1);
        assert!(plain_artists(Some("A feat. B"))[0].page.is_none());
        assert!(plain_artists(None).is_empty());
    }

    #[test]
    fn albums_open_their_page_when_known() {
        assert_eq!(
            source_album("org.x", Some("Album"), Some("al1")),
            Some(ItemRef::Source {
                plugin: "org.x".into(),
                item_kind: ItemKind::Album,
                id: "al1".into(),
            })
        );
        assert_eq!(source_album("org.x", Some("Album"), None), None);
        assert_eq!(
            source_album("org.x", None, Some("al1")),
            None,
            "no title, no link"
        );
        assert_eq!(
            library_album(Some("Album"), Some(7)),
            Some(ItemRef::Album { id: 7 })
        );
        assert_eq!(library_album(Some("Album"), None), None);
        assert_eq!(library_album(Some(" "), Some(7)), None);
    }

    #[test]
    fn a_remote_track_links_as_a_sources_song() {
        let item = SourceItem {
            source: "org.remote".into(),
            kind: ItemKind::Track,
            id: "t1".into(),
            title: "Song".into(),
            subtitle: Some("Lead & Friend".into()),
            album: Some("Album".into()),
            duration_ms: None,
            artwork: None,
            artwork_hash: None,
            playable: true,
            unplayable_reason: None,
            track: None,
            also_in: Vec::new(),
            link: None,
            artist_id: Some("ar".into()),
            album_id: Some("al".into()),
            downloaded: false,
        };
        let (artists, album) = remote_item(Some(&item));
        assert_eq!(artists[0].text, "Lead");
        assert_eq!(artists[0].page, artist("org.remote", "ar"));
        assert_eq!(artists[1].text, " & Friend");
        assert!(matches!(
            album,
            Some(ItemRef::Source {
                item_kind: ItemKind::Album,
                ..
            })
        ));
        assert_eq!(remote_item(None), (Vec::new(), None));
    }

    #[test]
    fn a_library_songs_artists_are_its_pieces() {
        let links = library_artists(vec![
            jf_library::ArtistPiece {
                text: "A".into(),
                artist: Some(1),
            },
            jf_library::ArtistPiece {
                text: " feat. ".into(),
                artist: None,
            },
            jf_library::ArtistPiece {
                text: "B".into(),
                artist: Some(2),
            },
        ]);
        assert_eq!(links[0].page, Some(ItemRef::Artist { id: 1 }));
        assert_eq!(links[1].page, None);
        assert_eq!(links[2].page, Some(ItemRef::Artist { id: 2 }));
        assert_eq!(texts(&links), "A feat. B");
    }
}
