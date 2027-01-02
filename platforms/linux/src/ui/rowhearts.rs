//! Hearts of the songs whose list does not say whether they are favourites:
//! search results, and whatever a source lists. Their rows ask the core, a
//! whole list in one question, when they are made and after each change of
//! the library, so a heart clicked here or on another page fills at once.

use std::cell::RefCell;
use std::collections::HashSet;
use std::time::{Duration, Instant};

use jf_core::TrackRef;

use crate::ui::models::Item;
use crate::ui::state::{spawn, try_app};

thread_local! {
    /// The items to ask about next.
    static ASKING: RefCell<Vec<Item>> = const { RefCell::new(Vec::new()) };
    /// The songs the core last called favourites: a list filled again (its
    /// next page, another source's answer) shows their hearts from the start.
    static FAVOURITES: RefCell<HashSet<TrackRef>> = RefCell::new(HashSet::new());
    /// The song whose heart was asked to change last, and when.
    static CLICKED: RefCell<Option<(TrackRef, Instant)>> = const { RefCell::new(None) };
}

/// A song's heart was clicked (or its menu, or the key): the core is asked.
pub fn clicked(track: &TrackRef) {
    CLICKED.with(|c| *c.borrow_mut() = Some((track.clone(), Instant::now())));
}

/// Whether a song's heart is the one clicked just now: it springs as it changes,
/// wherever it shows. One that is only found out changes at once.
pub fn just_clicked(track: Option<&TrackRef>) -> bool {
    const JUST: Duration = Duration::from_secs(2);
    CLICKED.with(|c| {
        c.borrow()
            .as_ref()
            .is_some_and(|(clicked, when)| Some(clicked) == track && when.elapsed() < JUST)
    })
}

/// Whether the core last called a song a favourite.
pub fn known(track: Option<&TrackRef>) -> bool {
    track.is_some_and(|t| FAVOURITES.with(|f| f.borrow().contains(t)))
}

/// Asks whether an item's song is a favourite, if its list does not say.
/// Items named in the same turn of the main loop share one question.
pub fn ask(item: &Item) {
    if !item.with(|d| d.is_some_and(|d| d.asks_heart && d.track.is_some())) {
        return;
    }
    let first = ASKING.with(|a| {
        let mut asking = a.borrow_mut();
        asking.push(item.clone());
        asking.len() == 1
    });
    if first {
        spawn(ask_together());
    }
}

async fn ask_together() {
    let asked: Vec<(Item, TrackRef)> = ASKING
        .take()
        .into_iter()
        .filter_map(|item| {
            let track = item.with(|d| d.and_then(|d| d.track.clone()))?;
            Some((item, track))
        })
        .collect();
    let Some(app) = try_app() else { return };
    let tracks: Vec<TrackRef> = asked.iter().map(|(_, t)| t.clone()).collect();
    let answers = app
        .query(move |core| {
            tracks
                .iter()
                .map(|t| core.is_favorite(t).ok())
                .collect::<Vec<_>>()
        })
        .await
        .unwrap_or_default();
    for ((item, track), answer) in asked.iter().zip(answers) {
        if let Some(favorite) = answer {
            answered(item, track, favorite);
        }
    }
}

/// The core's answer about a song: kept, and shown by the item's row.
fn answered(item: &Item, track: &TrackRef, favorite: bool) {
    FAVOURITES.with(|f| {
        let mut favourites = f.borrow_mut();
        if favorite {
            favourites.insert(track.clone());
        } else {
            favourites.remove(track);
        }
    });
    item.set_favorite(track, favorite);
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use super::*;
    use crate::ui::models::ItemData;

    #[test]
    fn an_answer_shows_once_and_is_known_to_the_next_list() {
        let track = TrackRef::Library(7);
        let item = Item::new(Some(ItemData {
            track: Some(track.clone()),
            asks_heart: true,
            ..ItemData::default()
        }));
        let drawn = Rc::new(Cell::new(0));
        let count = drawn.clone();
        item.connect_changed(move |_| count.set(count.get() + 1));
        let shown = || item.with(|d| d.is_some_and(|d| d.favorite));
        assert!(!shown() && !known(Some(&track)));

        answered(&item, &track, true);
        assert!(shown() && known(Some(&track)));
        // The same answer again (the library changed elsewhere) draws nothing.
        answered(&item, &track, true);
        assert_eq!(drawn.get(), 1);

        answered(&item, &track, false);
        assert!(!shown() && !known(Some(&track)));
        assert_eq!(drawn.get(), 2);

        // Only the one clicked springs.
        assert!(!just_clicked(Some(&track)));
        clicked(&track);
        assert!(just_clicked(Some(&track)) && !just_clicked(Some(&TrackRef::Library(8))));
        assert!(!just_clicked(None));

        // An answer about the song the item had before leaves it alone.
        answered(&item, &TrackRef::Library(8), true);
        assert!(!shown());
        assert_eq!(drawn.get(), 2);
        assert!(!known(None));
    }
}
