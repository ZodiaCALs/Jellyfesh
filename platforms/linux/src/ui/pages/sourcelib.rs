//! The sources' likes and playlists on Favourites and Playlists (ADR-0024
//! §2–3; docs/ui.md, "Favourites" and "Playlists"): after the library's
//! own, a section per signed-in source with its name and credit ("Content
//! from Spotify"), its lists, why a list could not load, and how old a
//! cached list is ("Updated 5 minutes ago"). On Favourites a source whose
//! likes came back empty says "Nothing liked in {Service} yet.". Songs play
//! from their rows, albums are cards, artists and playlists open their
//! pages. The pages ask for fresh lists when they show, and again when
//! returned to after ten minutes.

use std::cell::RefCell;
use std::collections::HashMap;

use adw::prelude::*;
use gtk::glib;
use jf_core::{Command, ItemKind, SearchGroup, SourceLibraryPart};

use crate::logic::sourcelib::{self, Age, Section, Shown};
use crate::ui::i18n::{tr, trf, trn};
use crate::ui::pages::heading;
use crate::ui::state::app;

thread_local! {
    /// When each page last asked for fresh lists (ms since the epoch).
    static ASKED: RefCell<HashMap<&'static str, i64>> = RefCell::new(HashMap::new());
}

fn now_ms() -> i64 {
    glib::real_time() / 1000
}

/// A page (`favourites` or `playlists`) shows: fresh lists, unless it asked
/// less than ten minutes ago.
pub fn page_shown(page: &'static str) {
    let now = now_ms();
    let ask = ASKED.with(|asked| {
        let mut asked = asked.borrow_mut();
        let ask = sourcelib::should_refresh(asked.get(page).copied(), now);
        if ask {
            asked.insert(page, now);
        }
        ask
    });
    if ask {
        app().send_quiet(Command::RefreshSourceLibrary { plugin: None });
    }
}

fn kind_of(part: SourceLibraryPart) -> ItemKind {
    match part {
        SourceLibraryPart::LikedSongs => ItemKind::Track,
        SourceLibraryPart::LikedAlbums => ItemKind::Album,
        SourceLibraryPart::LikedArtists => ItemKind::Artist,
        SourceLibraryPart::Playlists => ItemKind::Playlist,
    }
}

/// "Updated {time} ago".
pub(crate) fn updated(age: Age) -> String {
    match age {
        Age::Minutes(n) => trn("Updated {n} minute ago", "Updated {n} minutes ago", n),
        Age::Hours(n) => trn("Updated {n} hour ago", "Updated {n} hours ago", n),
        Age::Days(n) => trn("Updated {n} day ago", "Updated {n} days ago", n),
    }
}

fn line(text: &str, class: &str) -> gtk::Label {
    let l = gtk::Label::builder().label(text).xalign(0.0).wrap(true).build();
    l.add_css_class(class);
    l
}

/// A spinner for a list whose first answer is on the way.
fn loading() -> gtk::Spinner {
    let spinner = gtk::Spinner::builder()
        .spinning(true)
        .halign(gtk::Align::Start)
        .build();
    spinner.add_css_class("source-loading");
    spinner.update_property(&[gtk::accessible::Property::Label(&tr("Loading"))]);
    spinner
}

/// Play and Shuffle for a source's liked songs: all of them, every page
/// (`Collection::LikedSongs`); a Shuffle gathers them first.
fn whole_list_actions(plugin: &str) -> gtk::Box {
    let (row, play, shuffle) = crate::ui::pages::play_and_shuffle();
    row.add_css_class("source-list-actions");
    let liked = jf_core::Collection::LikedSongs {
        plugin: plugin.to_owned(),
    };
    let played = liked.clone();
    play.connect_clicked(move |_| crate::ui::actions::play(played.clone(), 0, false));
    shuffle.connect_clicked(move |_| crate::ui::actions::play(liked.clone(), 0, true));
    row
}

/// Fills `into` with the sources' sections; hidden when there are none.
pub fn fill(into: &gtk::Box, sections: &[Section<'_>]) {
    while let Some(c) = into.first_child() {
        into.remove(&c);
    }
    let now = now_ms();
    for Section { source, shown } in sections {
        let h = heading(&source.name);
        h.add_css_class("source-heading");
        into.append(&h);
        if let Some(service) = &source.attribution {
            into.append(&line(
                &trf("Content from {service}", &[("service", service)]),
                "dim-label",
            ));
        }
        match shown {
            Shown::Lists(lists) => {
                // One spinner for the lists whose first answer is on the way.
                let mut waiting = false;
                let remote = app()
                    .sources
                    .borrow()
                    .plugins
                    .iter()
                    .any(|p| p.id == source.plugin && p.remote_playback);
                for list in lists {
                    // The liked songs play and shuffle whole, every page (ADR-0044).
                    if sourcelib::plays_whole(list, remote) {
                        into.append(&whole_list_actions(&source.plugin));
                    }
                    let group = SearchGroup {
                        kind: kind_of(list.part),
                        items: list.entries.iter().map(|e| e.item.clone()).collect(),
                        next: None,
                        total: list.total,
                    };
                    crate::ui::pages::search::render_group(into, &group, None);
                    if list.entries.is_empty() && list.loading && list.error.is_none() && !waiting {
                        waiting = true;
                        into.append(&loading());
                    }
                    if let Some(error) = &list.error {
                        into.append(&line(error, "error-text"));
                    }
                    if let Some(age) = sourcelib::age(list, now) {
                        into.append(&line(&updated(age), "dim-label"));
                    }
                }
            }
            Shown::NothingLiked(newest) => {
                into.append(&line(
                    &trf("Nothing liked in {service} yet.", &[("service", &source.name)]),
                    "source-nothing",
                ));
                if let Some(age) = sourcelib::age(newest, now) {
                    into.append(&line(&updated(age), "dim-label"));
                }
            }
        }
    }
    into.set_visible(into.first_child().is_some());
}
