//! For You (docs/ui.md, "For You"; ADR-0031 §2): the sources'
//! recommendations, then Because You Played, as Discover's shelves. It is a
//! page after Home in the sidebar and, on phones, a section of Home after
//! the library's size. Each time either appears it asks the core
//! (`RefreshForYou`), which answers at once with what it keeps and again as
//! the sources answer; nothing polls.
//!
//! A source's shelf is titled with its name and icon, with its credit and
//! "Updated {time} ago"; placeholders stand in while it loads with nothing
//! kept, and a source that failed says why, with Try Again for that source
//! alone. Its items play and open as on Discover.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use adw::prelude::*;
use gtk::glib;
use jf_core::{Command, ForYouSnapshot, ForYouSource, ItemKind, SourceItem};

use crate::logic::foryou::{self, Body, Shelf};
use crate::logic::search::LIBRARY;
use crate::ui::convert;
use crate::ui::i18n::{tr, trc, trf};
use crate::ui::models::ItemData;
use crate::ui::pages::discover::{card_row, placeholder_heading, placeholder_row};
use crate::ui::pages::sourcelib::updated;
use crate::ui::pages::{follow_title, frame, heading, keep_alive, large_title, scroller, small_title};
use crate::ui::state::{Change, app, spawn};
use crate::ui::thumbs::ArtKey;
use crate::ui::widgets::glyph::Glyph;
use crate::ui::widgets::maxwidth::MaxWidth;
use crate::ui::window::Section;

/// The For You page (desktops: the sidebar's place after Home).
pub fn page() -> adw::NavigationPage {
    let name = trc("sidebar", "For You");
    let title = large_title(&name);
    let body = gtk::Box::new(gtk::Orientation::Vertical, 12);
    body.add_css_class("for-you");
    body.append(&title);
    let shelves = Shelves::new();
    body.append(&shelves.root);
    // At most 1,100 px wide, lined up with the page's start, as Home.
    let clamp = MaxWidth::new(&body, 1100);
    let scroll = scroller(&clamp);
    let (page, header) = frame(&name, Section::ForYou.tag(), &scroll);
    let small = small_title(&header, &name);
    follow_title(&scroll, &title, &small);
    keep_alive(&page, shelves);
    page
}

/// For You as a section of Home (phones): its heading and shelves.
pub fn home_section() -> (gtk::Box, Rc<Shelves>) {
    let section = gtk::Box::new(gtk::Orientation::Vertical, 12);
    section.add_css_class("home-for-you");
    section.append(&heading(&tr("For You")));
    let shelves = Shelves::new();
    section.append(&shelves.root);
    (section, shelves)
}

/// For You's shelves, following the core's `ForYou` slice.
pub struct Shelves {
    root: gtk::Box,
    /// The slice the shelves were made from.
    shown: RefCell<Option<Arc<ForYouSnapshot>>>,
    /// The "Updated {time} ago" lines, with when their source was loaded.
    ages: RefCell<Vec<(gtk::Label, i64)>>,
    /// The library's covers by album or song, looked up once (the core's
    /// library rows carry none); `None` while looked up, or without one.
    covers: RefCell<HashMap<(ItemKind, String), Option<String>>>,
}

impl Shelves {
    fn new() -> Rc<Shelves> {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.add_css_class("for-you-shelves");
        let shelves = Rc::new(Shelves {
            root,
            shown: RefCell::new(None),
            ages: RefCell::new(Vec::new()),
            covers: RefCell::new(HashMap::new()),
        });
        // Each time it appears: what is stale loads, and the ages move on.
        let weak = Rc::downgrade(&shelves);
        shelves.root.connect_map(move |_| {
            app().send(Command::RefreshForYou { plugin: None });
            if let Some(s) = weak.upgrade() {
                s.show_ages();
            }
        });
        let weak = Rc::downgrade(&shelves);
        app().listen_for(&shelves.root, move |change| {
            if matches!(change, Change::ForYou | Change::Sources)
                && let Some(s) = weak.upgrade()
            {
                s.fill(matches!(change, Change::Sources));
            }
        });
        shelves.fill(false);
        shelves
    }

    /// Shows the slice; the same shelves again (a new version alone) only
    /// move the ages on, unless `rebuild` (the sources' icons, or the
    /// library's covers, came).
    fn fill(self: &Rc<Self>, rebuild: bool) {
        let Some(snapshot) = app().for_you.borrow().clone() else {
            return;
        };
        self.look_up_covers(&snapshot);
        let same = self
            .shown
            .borrow()
            .as_ref()
            .is_some_and(|shown| foryou::same_shelves(shown, &snapshot));
        *self.shown.borrow_mut() = Some(snapshot.clone());
        if same && !rebuild {
            self.show_ages();
            return;
        }
        while let Some(child) = self.root.first_child() {
            self.root.remove(&child);
        }
        self.ages.borrow_mut().clear();
        let shelves = foryou::shelves(&snapshot);
        if shelves.is_empty() {
            self.root.append(&nothing_yet());
        }
        let now = now_ms();
        for shelf in shelves {
            let widget = match shelf {
                Shelf::Source(source, body) => self.source_shelf(source, body, now),
                Shelf::Because(because) => self.items_shelf(
                    &trf("Because You Played {artist}", &[("artist", &because.artist)]),
                    &because.items,
                ),
                Shelf::Placeholder => placeholder_shelf(),
            };
            self.root.append(&widget);
        }
    }

    /// Looks up the covers of the library's albums and songs on the
    /// shelves that are not known yet, and shows them once found.
    fn look_up_covers(self: &Rc<Self>, snapshot: &ForYouSnapshot) {
        let wanted: Vec<(ItemKind, String)> = {
            let mut covers = self.covers.borrow_mut();
            snapshot
                .sources
                .iter()
                .flat_map(|s| s.items.iter())
                .chain(snapshot.because.iter().flat_map(|b| b.items.iter()))
                .filter(|i| i.source == LIBRARY && matches!(i.kind, ItemKind::Album | ItemKind::Track))
                .map(|i| (i.kind, i.id.clone()))
                .filter(|key| covers.insert(key.clone(), None).is_none())
                .collect()
        };
        if wanted.is_empty() {
            return;
        }
        let weak = Rc::downgrade(self);
        spawn(async move {
            let found = app()
                .query(move |core| {
                    wanted
                        .into_iter()
                        .map(|(kind, id)| {
                            let n: i64 = id.parse().unwrap_or(0);
                            let hash = match kind {
                                ItemKind::Album => core
                                    .album_tracks(n)
                                    .ok()
                                    .and_then(|t| t.into_iter().find_map(|t| t.artwork_hash)),
                                _ => core.track(n).ok().flatten().and_then(|t| t.artwork_hash),
                            };
                            ((kind, id), hash)
                        })
                        .collect::<Vec<_>>()
                })
                .await;
            let (Some(s), Some(found)) = (weak.upgrade(), found) else {
                return;
            };
            let any = found.iter().any(|(_, hash)| hash.is_some());
            s.covers.borrow_mut().extend(found);
            if any {
                s.fill(true);
            }
        });
    }

    /// An item as a card shows it, with the library's cover where known.
    fn item_data(&self, item: &SourceItem) -> ItemData {
        let mut data = convert::source_item(item);
        if data.art.is_none()
            && item.source == LIBRARY
            && let Some(Some(hash)) = self.covers.borrow().get(&(item.kind, item.id.clone()))
        {
            data.art = Some(ArtKey::Hash(hash.clone()));
        }
        data
    }

    /// A shelf of covers under its title (Because You Played).
    fn items_shelf(&self, title: &str, items: &[SourceItem]) -> gtk::Box {
        let b = shelf_box();
        b.append(&heading(title));
        let items: Rc<Vec<ItemData>> = Rc::new(items.iter().map(|i| self.item_data(i)).collect());
        b.append(&card_row(&items));
        b
    }

    /// "Updated {time} ago", from now.
    fn show_ages(&self) {
        let now = now_ms();
        for (label, at) in self.ages.borrow().iter() {
            label.set_label(&updated(crate::logic::sourcelib::age_since(*at, now)));
        }
    }

    /// A source's shelf: its icon and name, its credit and age, then its
    /// covers, placeholders, or why it failed with Try Again.
    fn source_shelf(&self, source: &ForYouSource, body: Body<'_>, now: i64) -> gtk::Box {
        let b = shelf_box();
        let top = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        top.add_css_class("for-you-heading");
        top.append(&source_icon(&source.plugin));
        let h = heading(&source.name);
        h.set_margin_top(0);
        top.append(&h);
        b.append(&top);
        let credit = source
            .attribution
            .as_ref()
            .map(|_| trf("Content from {service}", &[("service", &source.name)]));
        let age = foryou::updated(source, now);
        if credit.is_some() || age.is_some() {
            let line = gtk::Box::new(gtk::Orientation::Horizontal, 12);
            line.add_css_class("for-you-notes");
            if let Some(credit) = credit {
                line.append(&note(&credit));
            }
            if let (Some(age), Some(at)) = (age, source.refreshed_at_ms) {
                let label = note(&updated(age));
                self.ages.borrow_mut().push((label.clone(), at));
                line.append(&label);
            }
            b.append(&line);
        }
        match body {
            Body::Items => {
                let items: Rc<Vec<ItemData>> =
                    Rc::new(source.items.iter().map(|i| self.item_data(i)).collect());
                b.append(&card_row(&items));
            }
            Body::Placeholder => {
                let row = placeholder_row();
                row.update_property(&[gtk::accessible::Property::Label(&tr("Loading"))]);
                b.append(&row);
            }
            Body::Error(message) => {
                let text = gtk::Label::builder()
                    .label(message)
                    .xalign(0.0)
                    .wrap(true)
                    .build();
                text.add_css_class("for-you-problem");
                b.append(&text);
                let again = gtk::Button::with_label(&tr("Try Again"));
                again.add_css_class("pill");
                again.set_halign(gtk::Align::Start);
                let plugin = source.plugin.clone();
                again.connect_clicked(move |_| {
                    app().send(Command::RefreshForYou {
                        plugin: Some(plugin.clone()),
                    });
                });
                b.append(&again);
            }
        }
        b
    }
}

fn now_ms() -> i64 {
    glib::real_time() / 1000
}

fn shelf_box() -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Vertical, 8);
    b.add_css_class("for-you-shelf");
    b
}

/// A secondary line under a shelf's title.
fn note(text: &str) -> gtk::Label {
    let l = gtk::Label::builder().label(text).xalign(0.0).wrap(true).build();
    l.add_css_class("attribution");
    l
}

/// The source's own icon, or the Sources glyph without one.
fn source_icon(plugin: &str) -> gtk::Widget {
    let icon = app()
        .sources
        .borrow()
        .plugins
        .iter()
        .find(|p| p.id == plugin)
        .and_then(|p| p.icon.clone());
    match icon {
        Some(path) => {
            let image = gtk::Image::from_file(path);
            image.set_pixel_size(22);
            image.add_css_class("for-you-icon");
            image.upcast()
        }
        None => Glyph::new("sources", 20).upcast(),
    }
}

/// A shelf being made: the shapes of its title and covers.
fn placeholder_shelf() -> gtk::Box {
    let b = shelf_box();
    b.update_property(&[gtk::accessible::Property::Label(&tr("Loading"))]);
    let line = placeholder_heading();
    line.add_css_class("for-you-placeholder-heading");
    b.append(&line);
    b.append(&placeholder_row());
    b
}

/// Nothing anywhere and nothing loading.
fn nothing_yet() -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Vertical, 6);
    b.add_css_class("for-you-empty");
    let title = gtk::Label::builder()
        .label(tr("Nothing for You Yet"))
        .xalign(0.0)
        .wrap(true)
        .accessible_role(gtk::AccessibleRole::Heading)
        .build();
    title.add_css_class("welcome-title");
    let text = gtk::Label::builder()
        .label(tr(
            "Play some music or sign in to a source to see recommendations here.",
        ))
        .xalign(0.0)
        .wrap(true)
        .build();
    text.add_css_class("welcome-text");
    b.append(&title);
    b.append(&text);
    b
}
