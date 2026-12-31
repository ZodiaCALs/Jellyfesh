//! Favourites (docs/ui.md, "Favourites"): every song marked with a heart,
//! with Play and Shuffle, then the sources' likes, one section per
//! signed-in source (ADR-0024; `pages::sourcelib`). The sources' sections
//! are read-only: the heart marks a song in Jellyfesh only. "No Favourites
//! Yet" shows only when the sources have nothing either, or like nothing
//! yet: then above their "Nothing liked in {Service} yet." (v0.0.9).
//! Radio (ADR-0035) follows Play and Shuffle whenever any song is liked,
//! here or in a source.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use jf_core::Collection;

use crate::logic::{radio, sourcelib};
use crate::ui::actions;
use crate::ui::convert;
use crate::ui::fresh::Fresh;
use crate::ui::i18n::tr;
use crate::ui::models::ItemData;
use crate::ui::pages::detail::SongList;
use crate::ui::pages::library::LIST_WIDTH;
use crate::ui::pages::{
    column_scroller, frame, keep_alive, large_title, play_and_shuffle, refresh_button, show_small_title,
    status,
};
use crate::ui::rows::RowStyle;
use crate::ui::state::{Change, app, spawn};
use crate::ui::widgets::buttons::pill;

/// Favourites come in pages of this size until a short page ends the list
/// (the core gives no count).
const PAGE: usize = 200;

struct Favourites {
    rows: RefCell<Vec<ItemData>>,
    /// Why the library's favourites could not load.
    failed: RefCell<Option<String>>,
    actions: gtk::Box,
    play: gtk::Button,
    shuffle: gtk::Button,
    list: SongList,
    /// What comes under the list: `nothing` and `sources`.
    below: gtk::Box,
    sources: gtk::Box,
    /// "No Favourites Yet" above sources that like nothing yet.
    nothing: adw::StatusPage,
    /// Some source shows likes, their refresh or why they failed.
    any_liked: Cell<bool>,
    stack: gtk::Stack,
    error: adw::StatusPage,
}

pub fn page() -> adw::NavigationPage {
    let title = large_title(&tr("Favourites"));
    // Play and Shuffle under the title, as on Songs and in every app.
    let (actions_row, play, shuffle) = play_and_shuffle();
    play.connect_clicked(|_| actions::play(Collection::Favorites, 0, false));
    shuffle.connect_clicked(|_| actions::play(Collection::Favorites, 0, true));
    let radio_button = pill(&tr("Radio"), "radio", false);
    radio_button.connect_clicked(|_| crate::ui::radio::start());
    actions_row.append(&radio_button);
    let list = SongList::new(RowStyle::TRACK, "titled-rows", |i| {
        actions::play(Collection::Favorites, i, false)
    });
    list.view
        .update_property(&[gtk::accessible::Property::Label(&tr("Favourites"))]);
    let sources = gtk::Box::new(gtk::Orientation::Vertical, 12);
    sources.add_css_class("source-sections");
    sources.set_visible(false);
    let nothing = empty_status();
    nothing.set_vexpand(false);
    nothing.set_visible(false);
    let column = gtk::Box::new(gtk::Orientation::Vertical, 8);
    column.add_css_class("titled-list");
    column.append(&title);
    column.append(&actions_row);
    let below = gtk::Box::new(gtk::Orientation::Vertical, 8);
    below.add_css_class("titled-list");
    below.set_margin_top(8);
    below.append(&nothing);
    below.append(&sources);
    let small = adw::WindowTitle::new(&tr("Favourites"), "");
    small.set_opacity(0.0);
    let scroll = column_scroller(
        &column,
        &list.view,
        Some(below.upcast_ref()),
        LIST_WIDTH,
        Some((&title, &small)),
    );
    let stack = gtk::Stack::new();
    stack.add_named(&scroll, Some("list"));
    stack.add_named(&empty_status(), Some("empty"));
    let error = status(
        "dialog-information-symbolic",
        &tr("Could Not Load Favourites"),
        "",
    );
    stack.add_named(&error, Some("error"));
    let (page, header) = frame(&tr("Favourites"), "favourites", &stack);
    show_small_title(&header, &small);

    let this = Rc::new(Favourites {
        rows: RefCell::new(Vec::new()),
        failed: RefCell::new(None),
        actions: actions_row,
        play,
        shuffle,
        list,
        below,
        sources,
        nothing,
        any_liked: Cell::new(false),
        stack,
        error,
    });
    let weak = Rc::downgrade(&this);
    let fresh = Fresh::new(&page, move || {
        if let Some(f) = weak.upgrade() {
            refresh(&f);
        }
    });
    fresh.now();
    show_sources(&this);
    // Refresh (ADR-0044): the hearts read again, the sources' likes reloaded.
    let again = fresh.clone();
    refresh_button(
        &page,
        &header,
        || Some(jf_core::RefreshPage::Favourites),
        move |_| again.now(),
    );
    page.connect_showing(move |_| {
        crate::ui::pages::sourcelib::page_shown("favourites");
    });
    let weak = Rc::downgrade(&this);
    app().listen_for(&page, move |change| {
        let Some(f) = weak.upgrade() else { return };
        match change {
            Change::Library(parts) if parts.songs || parts.favorites => fresh.changed(),
            Change::SourceLibrary => show_sources(&f),
            _ => {}
        }
    });
    keep_alive(&page, this);
    page
}

/// Loads the library's favourites, then shows them.
fn refresh(f: &Rc<Favourites>) {
    let weak = Rc::downgrade(f);
    spawn(async move {
        let result = app()
            .query(|core| {
                let mut all = Vec::new();
                loop {
                    let page = core.favorites(all.len(), PAGE).map_err(|e| e.to_string())?;
                    let short = page.len() < PAGE;
                    all.extend(page.iter().map(convert::track_row));
                    if short {
                        return Ok::<_, String>(all);
                    }
                }
            })
            .await;
        let Some(f) = weak.upgrade() else { return };
        match result {
            Some(Ok(rows)) => {
                f.list.fill(&rows);
                *f.rows.borrow_mut() = rows;
                f.failed.replace(None);
            }
            Some(Err(e)) => {
                f.failed.replace(Some(e));
            }
            None => return,
        }
        show(&f);
    });
}

/// "No Favourites Yet".
fn empty_status() -> adw::StatusPage {
    status(
        "starred-symbolic",
        &tr("No Favourites Yet"),
        &tr("Songs you mark with the heart appear here."),
    )
}

/// The sources' likes, after the library's.
fn show_sources(f: &Favourites) {
    let library = app().source_library.borrow().clone();
    let sections = sourcelib::likes(&library);
    f.any_liked.set(sourcelib::any_liked(&sections));
    crate::ui::pages::sourcelib::fill(&f.sources, &sections);
    show(f);
}

fn show(f: &Favourites) {
    let has_rows = !f.rows.borrow().is_empty();
    f.actions
        .set_visible(radio::offered_on_favourites(has_rows, f.any_liked.get()));
    f.play.set_visible(has_rows);
    f.shuffle.set_visible(has_rows);
    let has_sources = f.sources.is_visible();
    // No favourites here and no source likes anything yet: say so above
    // the sources' "Nothing liked in {Service} yet." (as the web does).
    f.nothing
        .set_visible(!has_rows && has_sources && !f.any_liked.get());
    f.below.set_visible(has_sources || f.nothing.is_visible());
    if let Some(e) = f.failed.borrow().as_deref()
        && !has_sources
    {
        f.error.set_description(Some(e));
        f.stack.set_visible_child_name("error");
        return;
    }
    f.stack
        .set_visible_child_name(if has_rows || has_sources { "list" } else { "empty" });
}
