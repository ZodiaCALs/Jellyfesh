//! Radio (docs/ui.md, "Radio"; ADR-0035): what the app shows of the core's
//! `Radio` slice. The core picks the songs and keeps the queue filled; this
//! says what For You's card says and offers, and when the player bar, Now
//! Playing's More and the queue say "Playing from Radio" with Stop Radio.

use jf_core::RadioSnapshot;

/// The line under the card's title.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardText {
    /// "Playing from Radio".
    Playing,
    /// "Songs like your favourites, from your library and your sources."
    About,
    /// "Like a few songs, then start Radio."
    LikeFirst,
}

/// The card's button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardAction {
    Start,
    Stop,
    /// Nothing to start from: no button.
    None,
}

/// For You's Radio card.
pub fn card(radio: &RadioSnapshot) -> (CardText, CardAction) {
    if radio.on {
        (CardText::Playing, CardAction::Stop)
    } else if radio.seeds > 0 {
        (CardText::About, CardAction::Start)
    } else {
        (CardText::LikeFirst, CardAction::None)
    }
}

/// The player bar, Now Playing's More and the queue say "Playing from
/// Radio", with Stop Radio.
pub fn playing(radio: &RadioSnapshot) -> bool {
    radio.on
}

/// Favourites offers Radio when it lists any liked song: its own, or a
/// source's (the core says why when none of them can start Radio).
pub fn offered_on_favourites(has_favourites: bool, any_source_liked: bool) -> bool {
    has_favourites || any_source_liked
}

#[cfg(test)]
mod tests {
    use super::*;

    fn radio(on: bool, seeds: u32) -> RadioSnapshot {
        RadioSnapshot {
            version: 1,
            on,
            seeds,
            finding: false,
        }
    }

    #[test]
    fn the_card_asks_for_liked_songs_then_starts_and_stops() {
        assert_eq!(card(&radio(false, 0)), (CardText::LikeFirst, CardAction::None));
        assert_eq!(card(&radio(false, 3)), (CardText::About, CardAction::Start));
        assert_eq!(card(&radio(true, 3)), (CardText::Playing, CardAction::Stop));
        // Playing on after the liked songs went: still stoppable.
        assert_eq!(card(&radio(true, 0)), (CardText::Playing, CardAction::Stop));
    }

    #[test]
    fn the_player_says_radio_only_while_it_plays() {
        assert!(playing(&radio(true, 2)));
        assert!(!playing(&radio(false, 2)));
        assert!(!playing(&RadioSnapshot::default()));
    }

    #[test]
    fn favourites_offers_radio_with_any_liked_song() {
        assert!(offered_on_favourites(true, false));
        assert!(offered_on_favourites(false, true));
        assert!(!offered_on_favourites(false, false));
    }
}
