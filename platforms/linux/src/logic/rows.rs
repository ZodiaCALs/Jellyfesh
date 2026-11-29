//! What a list row offers around its artwork (docs/ui.md, "Rows and
//! cards", v0.0.9): a song row shows a play button over its artwork or
//! number, and More at its end, while the pointer is over it or it has
//! keyboard focus. The play button plays from the row, as activating it
//! does. Right-click opens the same menu as More.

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
}
