//! Now Playing's names and buttons (ADR-0038): the line under the title as
//! Pango markup, each artist and the album a link to the page the core says
//! it opens, and when Show Translations shows.

use jf_core::{ArtistLink, ItemKind, ItemRef, LyricDoc};

use crate::logic::browse::Container;
use crate::logic::rows::escape_markup;

/// The link of the album in [`names_markup`].
pub const ALBUM: &str = "album";
/// The prefix of an artist's link in [`names_markup`]: `artist:` and its
/// piece's index.
const ARTIST: &str = "artist:";

/// Where a name leads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NamePage {
    /// The library's artist page.
    LibraryArtist(i64),
    /// The library's album page.
    LibraryAlbum(i64),
    /// A source's artist or album page.
    Source(Container),
}

/// The page `page` (from `NowPlaying::artists` or `album_page`) opens,
/// titled `title` until the page has its own.
pub fn page_of(page: &ItemRef, title: &str) -> Option<NamePage> {
    match page {
        ItemRef::Artist { id } => Some(NamePage::LibraryArtist(*id)),
        ItemRef::Album { id } => Some(NamePage::LibraryAlbum(*id)),
        ItemRef::Source {
            plugin,
            item_kind,
            id,
        } if matches!(item_kind, ItemKind::Artist | ItemKind::Album) => Some(NamePage::Source(Container {
            plugin: plugin.clone(),
            kind: *item_kind,
            id: id.clone(),
            title: title.trim().to_owned(),
            artist: None,
            artist_id: None,
        })),
        _ => None,
    }
}

/// The line under the title as Pango markup: the artist pieces, each with a
/// page a link (`artist:{index}`), then " · " and the album, a link
/// ([`ALBUM`]) when it has a page. Without artist pieces, `unknown` (plain).
pub fn names_markup(artists: &[ArtistLink], unknown: &str, album: Option<&str>, album_page: bool) -> String {
    let mut out = String::new();
    if artists.iter().all(|a| a.text.trim().is_empty()) {
        out.push_str(&escape_markup(unknown));
    }
    for (index, piece) in artists.iter().enumerate() {
        match piece.page {
            Some(_) => out.push_str(&format!(
                "<a href=\"{ARTIST}{index}\">{}</a>",
                escape_markup(&piece.text)
            )),
            None => out.push_str(&escape_markup(&piece.text)),
        }
    }
    if let Some(album) = album.map(str::trim).filter(|a| !a.is_empty()) {
        out.push_str(" · ");
        if album_page {
            out.push_str(&format!("<a href=\"{ALBUM}\">{}</a>", escape_markup(album)));
        } else {
            out.push_str(&escape_markup(album));
        }
    }
    out
}

/// The page a link of [`names_markup`] opens.
pub fn page_for_link(
    key: &str,
    artists: &[ArtistLink],
    album: Option<&str>,
    album_page: Option<&ItemRef>,
) -> Option<NamePage> {
    if key == ALBUM {
        return page_of(album_page?, album.unwrap_or_default());
    }
    let index: usize = key.strip_prefix(ARTIST)?.parse().ok()?;
    let piece = artists.get(index)?;
    page_of(piece.page.as_ref()?, &piece.text)
}

/// Show Translations shows while the lyrics have a translation track with a
/// line (ADR-0038 §2).
pub fn has_translation(doc: Option<&LyricDoc>) -> bool {
    doc.is_some_and(|d| {
        d.tracks
            .iter()
            .any(|t| t.kind == jf_core::AuxKind::Translation && !t.lines.is_empty())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(text: &str, page: Option<ItemRef>) -> ArtistLink {
        ArtistLink {
            text: text.into(),
            page,
        }
    }

    fn pieces() -> Vec<ArtistLink> {
        vec![
            link("A & Co", Some(ItemRef::Artist { id: 7 })),
            link(" feat. ", None),
            link(
                "Guest",
                Some(ItemRef::Source {
                    plugin: "org.example.music".into(),
                    item_kind: ItemKind::Artist,
                    id: "ar9".into(),
                }),
            ),
        ]
    }

    #[test]
    fn each_name_with_a_page_is_a_link() {
        assert_eq!(
            names_markup(&pieces(), "Unknown Artist", Some("Night <Swim>"), true),
            "<a href=\"artist:0\">A &amp; Co</a> feat. <a href=\"artist:2\">Guest</a> · \
             <a href=\"album\">Night &lt;Swim&gt;</a>"
        );
        assert_eq!(
            names_markup(&[link("Plain", None)], "Unknown Artist", Some("Album"), false),
            "Plain · Album"
        );
        assert_eq!(names_markup(&[], "Unknown Artist", None, false), "Unknown Artist");
    }

    #[test]
    fn links_open_the_pages_the_core_named() {
        let artists = pieces();
        assert_eq!(
            page_for_link("artist:0", &artists, None, None),
            Some(NamePage::LibraryArtist(7))
        );
        let Some(NamePage::Source(container)) = page_for_link("artist:2", &artists, None, None) else {
            panic!("the source's artist page");
        };
        assert_eq!(
            (
                container.plugin.as_str(),
                container.kind,
                container.id.as_str(),
                container.title.as_str()
            ),
            ("org.example.music", ItemKind::Artist, "ar9", "Guest")
        );
        assert_eq!(
            page_for_link("artist:1", &artists, None, None),
            None,
            "plain text"
        );
        assert_eq!(page_for_link("artist:9", &artists, None, None), None);
        assert_eq!(
            page_for_link(
                "album",
                &artists,
                Some("Night Swim"),
                Some(&ItemRef::Album { id: 3 })
            ),
            Some(NamePage::LibraryAlbum(3))
        );
        assert_eq!(page_for_link("album", &artists, Some("Night Swim"), None), None);
        assert_eq!(
            page_of(&ItemRef::Track { id: 1 }, "Song"),
            None,
            "only artists and albums have name pages"
        );
    }

    /// A document with these tracks (`jf_core` does not name every part of
    /// one, so it is read from JSON).
    fn doc(tracks: serde_json::Value) -> LyricDoc {
        serde_json::from_value(serde_json::json!({
            "language": null, "timing": "line", "offset_ms": 0, "agents": [], "lines": [],
            "tracks": tracks, "source": { "format": "lrc", "origin": null }, "metadata": {}
        }))
        .expect("a lyric document")
    }

    #[test]
    fn translations_show_with_a_translated_line() {
        let line = serde_json::json!({ "0": { "text": "A line", "words": [] } });
        assert!(!has_translation(None));
        assert!(!has_translation(Some(&doc(serde_json::json!([])))));
        assert!(has_translation(Some(&doc(serde_json::json!([
            { "kind": "translation", "language": "en", "lines": line }
        ])))));
        assert!(!has_translation(Some(&doc(serde_json::json!([
            { "kind": "translation", "language": "en", "lines": {} }
        ])))));
        assert!(!has_translation(Some(&doc(serde_json::json!([
            { "kind": "romanization", "language": "ja-Latn", "lines": line }
        ])))));
    }
}
