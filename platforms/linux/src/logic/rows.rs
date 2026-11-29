//! What a list row and a grid card offer around their artwork (docs/ui.md,
//! "Rows and cards", v0.0.9): a song row shows a play button over its
//! artwork or number, and More at its end, while the pointer is over it or
//! it has keyboard focus; album and playlist cards show a play button on
//! the cover and More. The play button plays from the row, as activating
//! it does. Right-click opens the same menu as More.

use jf_core::{ItemKind, SourceItem};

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

#[cfg(test)]
mod tests {
    use jf_core::{SourceTrack, TrackRef};

    use super::*;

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
    fn container_menus_start_with_play_and_shuffle() {
        assert!(menu_plays(ItemKind::Album));
        assert!(menu_plays(ItemKind::Artist));
        assert!(menu_plays(ItemKind::Playlist));
        assert!(!menu_plays(ItemKind::Track));
        assert!(!menu_plays(ItemKind::Folder));
    }
}
