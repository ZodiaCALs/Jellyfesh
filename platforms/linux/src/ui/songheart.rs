//! The song playing's heart in the player bar, after its two lines, and in
//! the capsule, between the title and play (docs/ui.md, "The player bar",
//! v0.0.10). It shows all the time while a song is loaded and acts and
//! reads as a row's heart: it marks the song in Jellyfesh's favourites. Now
//! Playing keeps its own beside its title. A remote session's song has
//! none, as in Now Playing.

use std::cell::{Cell, RefCell};

use gtk::glib;
use gtk::prelude::*;
use jf_core::{Command, TrackRef};

use crate::ui::i18n::tr;
use crate::ui::rows::show_heart;
use crate::ui::state::{Change, app, spawn, try_app};
use crate::ui::widgets::buttons::{self, Circle};

/// The song the hearts show, and whether it is a favourite.
#[derive(Debug, Clone, PartialEq)]
struct Shown {
    track: TrackRef,
    title: String,
    favorite: bool,
}

thread_local! {
    static HEARTS: RefCell<Vec<glib::WeakRef<gtk::Button>>> = const { RefCell::new(Vec::new()) };
    static SHOWN: RefCell<Option<Shown>> = const { RefCell::new(None) };
    static LISTENING: Cell<bool> = const { Cell::new(false) };
}

/// A heart for the song playing, as large as the rows'.
pub fn button() -> gtk::Button {
    let heart = buttons::icon(Circle::Heart, "heart", &tr("Add to Favourites"));
    heart.add_css_class("row-button");
    heart.add_css_class("song-heart");
    heart.set_focus_on_click(false);
    heart.connect_clicked(|_| {
        toggle();
    });
    HEARTS.with(|h| h.borrow_mut().push(heart.downgrade()));
    if !LISTENING.with(|l| l.replace(true)) {
        app().listen(|change| {
            let hearts = matches!(change, Change::Library(parts) if parts.favorites || parts.songs);
            if hearts || matches!(change, Change::NowPlaying | Change::Remote) {
                refresh();
            }
        });
        refresh();
    } else {
        show(&heart, SHOWN.with(|s| s.borrow().clone()).as_ref());
    }
    heart
}

/// Marks the song in Jellyfesh's favourites, or takes it out; false when
/// nothing of this device's plays.
pub fn toggle() -> bool {
    let Some(shown) = SHOWN.with(|s| s.borrow().clone()) else {
        return false;
    };
    app().send(Command::SetFavorite {
        track: shown.track,
        favorite: !shown.favorite,
    });
    true
}

/// Asks the core whether the song playing is a favourite, then shows it.
fn refresh() {
    let Some(a) = try_app() else { return };
    let now = a.now.borrow().clone();
    let current = now.filter(|_| !a.is_remote());
    let Some(np) = current else {
        SHOWN.with(|s| *s.borrow_mut() = None);
        show_all(None);
        return;
    };
    let (uid, track, title) = (np.uid, np.track.clone(), np.title.clone());
    // Until the core answers, the song keeps what was known of it.
    let known = SHOWN.with(|s| {
        s.borrow()
            .as_ref()
            .is_some_and(|k| k.track == track)
            .then(|| s.borrow().clone())
            .flatten()
    });
    let pending = Shown {
        track: track.clone(),
        title: title.clone(),
        favorite: known.is_some_and(|k| k.favorite),
    };
    SHOWN.with(|s| *s.borrow_mut() = Some(pending.clone()));
    show_all(Some(&pending));
    spawn(async move {
        let wanted = track.clone();
        let favorite = app()
            .query(move |core| core.is_favorite(&wanted).unwrap_or(false))
            .await
            .unwrap_or(false);
        let still = app()
            .now
            .borrow()
            .as_ref()
            .is_some_and(|n| n.uid == uid && n.track == track);
        if still && !app().is_remote() {
            let shown = Shown {
                track,
                title,
                favorite,
            };
            SHOWN.with(|s| *s.borrow_mut() = Some(shown.clone()));
            show_all(Some(&shown));
        }
    });
}

fn show_all(shown: Option<&Shown>) {
    let hearts: Vec<gtk::Button> = HEARTS.with(|h| {
        let mut h = h.borrow_mut();
        h.retain(|w| w.upgrade().is_some());
        h.iter().filter_map(|w| w.upgrade()).collect()
    });
    for heart in hearts {
        show(&heart, shown);
    }
}

fn show(heart: &gtk::Button, shown: Option<&Shown>) {
    heart.set_visible(shown.is_some());
    if let Some(s) = shown {
        show_heart(heart, s.favorite, &s.title, Some(&s.track));
    }
}
