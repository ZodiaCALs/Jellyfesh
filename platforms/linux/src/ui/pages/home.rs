//! Home (docs/ui.md, "Home"): the library's size, then Recently Added
//! (albums), Recently Played and Most Played (songs), in the look's order
//! with Favourites when it lists them (ADR-0020); a welcome instead while
//! the library is empty and no source is signed in. On phones For You is a
//! section of Home, after the library's size (v0.0.10).
//!
//! With the Compact layout (Settings › Appearance › Layout › Home, ADR-0050)
//! every section is columns of small rows instead of a shelf or a list
//! (`widgets::compactgrid`): the same albums and songs, which open and play as
//! there.

use std::collections::HashSet;

use adw::prelude::*;
use gtk::glib;
use jf_core::{Collection, HomeLayout, Track, TrackRef};

use crate::logic::layout::COMPACT_ITEMS;
use crate::ui::cards::Card;
use crate::ui::convert;
use crate::ui::fresh::Fresh;
use crate::ui::i18n::{tr, trc, trn};
use crate::ui::models::{Item, ItemData, Kind};
use crate::ui::pages::detail::fill_track_box;
use crate::ui::pages::{
    follow_title, frame, heading, keep_alive, large_title, refresh_button, scroller, small_title,
};
use crate::ui::rows::{Handler, ListRow, RowStyle, is_usable};
use crate::ui::state::{Change, app, spawn};
use crate::ui::thumbs::ArtKey;
use crate::ui::widgets::compactgrid::CompactGrid;
use crate::ui::widgets::maxwidth::MaxWidth;
use crate::ui::window::{self, Section};

const RECENT_TRACKS: usize = 200;
const RECENT_ALBUMS: usize = 12;
const RECENT_PLAYED: usize = 10;
const MOST_PLAYED: usize = 10;
const FAVOURITES: usize = 10;

/// Whether Home is laid out in columns of small rows.
fn is_compact() -> bool {
    app().settings.borrow().home_layout == HomeLayout::Compact
}

/// A row of the Compact layout, as a button around it: a click or Return
/// does `open`, the play button over its cover `play`.
fn compact_row(data: &ItemData, open: Handler, play: Handler) -> gtk::Button {
    let row = ListRow::new(RowStyle::COMPACT);
    row.set_on_play(play);
    row.bind(&Item::new(Some(data.clone())));
    let button = gtk::Button::builder().child(&row).build();
    button.add_css_class("compact-row");
    button.set_sensitive(is_usable(data));
    let name = crate::logic::format::dot_join([Some(data.title.as_str()), Some(data.subtitle.as_str())]);
    button.update_property(&[gtk::accessible::Property::Label(&name)]);
    button.connect_clicked(move |_| {
        if let Some(data) = row.data() {
            open(&data);
        }
    });
    button
}

/// A list of songs under a heading (Recently Played, Most Played); a row
/// plays the list from that song.
struct Shelf {
    /// The heading and the list, together, to put in the look's order.
    section: gtk::Box,
    heading: gtk::Label,
    list: gtk::ListBox,
    /// The Compact layout's columns, in the list's place.
    grid: CompactGrid,
    /// The songs it shows, and whether in columns.
    shown: std::cell::RefCell<Option<(Vec<ItemData>, bool)>>,
}

impl Shelf {
    fn new(title: &str) -> std::rc::Rc<Shelf> {
        let heading = heading(title);
        let list = gtk::ListBox::new();
        list.add_css_class("track-box");
        list.set_selection_mode(gtk::SelectionMode::None);
        list.update_property(&[gtk::accessible::Property::Label(title)]);
        let section = gtk::Box::new(gtk::Orientation::Vertical, 12);
        section.append(&heading);
        section.append(&list);
        let grid = CompactGrid::new(title);
        section.append(&grid);
        let shelf = std::rc::Rc::new(Shelf {
            section,
            heading,
            list,
            grid,
            shown: std::cell::RefCell::new(None),
        });
        shelf.list.connect_row_activated(glib::clone!(
            #[weak]
            shelf,
            move |_, row| {
                if let Ok(index) = usize::try_from(row.index()) {
                    shelf.play(index);
                }
            }
        ));
        shelf
    }

    /// Plays the list from its song `index`.
    fn play(&self, index: usize) {
        let tracks: Vec<TrackRef> = match &*self.shown.borrow() {
            Some((rows, _)) => rows.iter().filter_map(|d| d.track.clone()).collect(),
            None => Vec::new(),
        };
        crate::ui::actions::play(Collection::Tracks { tracks }, index, false);
    }

    fn fill(self: &std::rc::Rc<Self>, rows: Vec<ItemData>, compact: bool) {
        // What it shows already stays: Home is read again whenever a song was
        // played or liked, which most of its sections do not show.
        let shown = Some((rows, compact));
        if *self.shown.borrow() == shown {
            return;
        }
        *self.shown.borrow_mut() = shown;
        let shown = self.shown.borrow();
        let rows = shown.as_ref().map_or(&[][..], |(rows, _)| rows);
        self.grid.remove_all();
        fill_track_box(&self.list, RowStyle::TRACK, if compact { &[] } else { rows });
        if compact {
            for (index, data) in rows.iter().enumerate() {
                let shelf = std::rc::Rc::downgrade(self);
                let play: Handler = std::rc::Rc::new(move |_| {
                    if let Some(shelf) = shelf.upgrade() {
                        shelf.play(index);
                    }
                });
                self.grid.append(&compact_row(data, play.clone(), play));
            }
        }
        self.heading.set_visible(!rows.is_empty());
        self.list.set_visible(!rows.is_empty() && !compact);
        self.grid.set_visible(!rows.is_empty() && compact);
    }
}

struct Home {
    stats: gtk::Label,
    welcome: gtk::Widget,
    /// The sections, in the look's order.
    sections: gtk::Box,
    added_section: gtk::Box,
    added_heading: gtk::Label,
    added: gtk::Box,
    added_scroll: gtk::ScrolledWindow,
    /// The Compact layout's columns, in the shelf's place.
    added_grid: CompactGrid,
    /// The albums Recently Added shows, and whether in columns.
    added_shown: std::cell::RefCell<Option<(Vec<ItemData>, bool)>>,
    played: std::rc::Rc<Shelf>,
    most: std::rc::Rc<Shelf>,
    favourites: std::rc::Rc<Shelf>,
    /// For You, shown on phones (the sidebar has its own page).
    for_you: gtk::Box,
    _for_you_shelves: std::rc::Rc<crate::ui::pages::foryou::Shelves>,
    /// The order the sections were last put in.
    order: std::cell::RefCell<Vec<jf_core::HomeSection>>,
    /// The layout they were last filled for.
    compact: std::cell::Cell<bool>,
}

pub fn page() -> adw::NavigationPage {
    let body = gtk::Box::new(gtk::Orientation::Vertical, 12);
    body.add_css_class("home");
    let title = large_title(&tr("Home"));
    let stats = gtk::Label::new(None);
    stats.set_xalign(0.0);
    stats.set_wrap(true);
    stats.add_css_class("page-subtitle");
    body.append(&title);

    let welcome = welcome();
    body.append(&welcome);

    let added_heading = heading(&tr("Recently Added"));
    let added = gtk::Box::new(gtk::Orientation::Horizontal, 16);
    added.add_css_class("shelf");
    let added_scroll = gtk::ScrolledWindow::builder()
        .child(&added)
        .vscrollbar_policy(gtk::PolicyType::Never)
        .hscrollbar_policy(gtk::PolicyType::Automatic)
        .build();
    added_scroll.add_css_class("shelf-scroll");
    let added_section = gtk::Box::new(gtk::Orientation::Vertical, 12);
    added_section.append(&added_heading);
    added_section.append(&added_scroll);
    let added_grid = CompactGrid::new(&tr("Recently Added"));
    added_section.append(&added_grid);

    let played = Shelf::new(&tr("Recently Played"));
    let most = Shelf::new(&tr("Most Played"));
    let favourites = Shelf::new(&trc("sidebar", "Favourites"));
    let sections = gtk::Box::new(gtk::Orientation::Vertical, 12);
    body.append(&sections);
    let (for_you, for_you_shelves) = crate::ui::pages::foryou::home_section();
    for_you.set_visible(window::is_phone());

    // At most 1,100 px wide, lined up with the page's start (the web's).
    let clamp = MaxWidth::new(&body, 1100);
    let scroll = scroller(&clamp);
    let (page, header) = frame(&tr("Home"), "home", &scroll);
    let small = small_title(&header, &tr("Home"));
    follow_title(&scroll, &title, &small);

    let home = std::rc::Rc::new(Home {
        stats,
        welcome: welcome.upcast(),
        sections,
        added_section,
        added_heading,
        added,
        added_scroll,
        added_grid,
        added_shown: std::cell::RefCell::new(None),
        played,
        most,
        favourites,
        for_you,
        _for_you_shelves: for_you_shelves,
        order: std::cell::RefCell::new(Vec::new()),
        compact: std::cell::Cell::new(is_compact()),
    });
    arrange(&home);
    let weak = std::rc::Rc::downgrade(&home);
    let fresh = Fresh::new(&page, move || {
        if let Some(home) = weak.upgrade() {
            refresh(&home);
        }
    });
    fresh.now();
    // Refresh (ADR-0044): the library's lists read again, and For You on phones.
    let again = fresh.clone();
    refresh_button(
        &page,
        &header,
        || crate::logic::refresh::section(Section::Home, window::is_phone()),
        move |_| again.now(),
    );
    let weak = std::rc::Rc::downgrade(&home);
    app().listen_for(&page, move |change| {
        let Some(home) = weak.upgrade() else { return };
        match change {
            // Playlists are not on Home.
            Change::Library(parts) if parts.songs || parts.favorites || parts.plays => fresh.changed(),
            Change::Sources => fresh.changed(),
            Change::Look => {
                arrange(&home);
                fresh.changed();
            }
            Change::Layout => home.for_you.set_visible(window::is_phone()),
            Change::Settings if home.compact.get() != is_compact() => fresh.changed(),
            _ => {}
        }
    });
    // The page keeps the parts alive.
    keep_alive(&page, home);
    page
}

fn welcome() -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Vertical, 12);
    b.add_css_class("welcome");
    let t = gtk::Label::new(Some(&tr("Welcome to Jellyfesh")));
    t.add_css_class("welcome-title");
    t.set_xalign(0.0);
    let d = gtk::Label::new(Some(&tr(
        "Add your music folders, or connect a server in Sources.",
    )));
    d.set_wrap(true);
    d.set_xalign(0.0);
    d.add_css_class("welcome-text");
    let add = gtk::Button::with_label(&tr("Add Music Folder…"));
    add.add_css_class("suggested-action");
    add.connect_clicked(|_| window::choose_folder());
    let source = gtk::Button::with_label(&tr("Add a Source"));
    source.connect_clicked(|_| window::show_section(Section::Sources));
    let buttons = crate::ui::widgets::wrap::Wrap::actions(&add, &source);
    b.append(&t);
    b.append(&d);
    b.append(&buttons);
    b.set_visible(false);
    b
}

/// Albums of the most recently added tracks, newest first, each once.
fn recent_albums(tracks: &[Track]) -> Vec<ItemData> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for t in tracks {
        let Some(album_id) = t.album_id else { continue };
        if !seen.insert(album_id) {
            continue;
        }
        out.push(ItemData {
            kind: Kind::Album,
            id: album_id,
            title: t.album.clone().unwrap_or_else(convert::unknown_album),
            subtitle: t
                .album_artist
                .clone()
                .or_else(|| t.artist.clone())
                .unwrap_or_else(convert::unknown_artist),
            art: t.artwork_hash.clone().map(ArtKey::Hash),
            album_id: Some(album_id),
            // Go to Artist in the card's menu.
            artist: t.album_artist.clone().or_else(|| t.artist.clone()),
            playable: true,
            ..ItemData::default()
        });
        if out.len() == RECENT_ALBUMS {
            break;
        }
    }
    out
}

/// The sections in the look's order (Luminous's while it is not
/// customized): the library's size, Recently Added, Recently Played, Most
/// Played and Favourites, each where the look lists it; For You follows the
/// library's size, or comes first without it.
fn arrange(home: &Home) {
    use jf_core::HomeSection;
    let order = crate::logic::look::home(&app().look.borrow());
    if *home.order.borrow() == order && home.for_you.parent().is_some() {
        return;
    }
    while let Some(child) = home.sections.first_child() {
        home.sections.remove(&child);
    }
    if !order.contains(&HomeSection::Summary) {
        home.sections.append(&home.for_you);
    }
    for section in &order {
        let widget: gtk::Widget = match section {
            HomeSection::Summary => home.stats.clone().upcast(),
            HomeSection::RecentlyAdded => home.added_section.clone().upcast(),
            HomeSection::RecentlyPlayed => home.played.section.clone().upcast(),
            HomeSection::MostPlayed => home.most.section.clone().upcast(),
            HomeSection::Favourites => home.favourites.section.clone().upcast(),
        };
        home.sections.append(&widget);
        if *section == HomeSection::Summary {
            home.sections.append(&home.for_you);
        }
    }
    *home.order.borrow_mut() = order;
}

/// Whether the look shows `section` on Home.
fn shows(home: &Home, section: jf_core::HomeSection) -> bool {
    home.order.borrow().contains(&section)
}

fn refresh(home: &std::rc::Rc<Home>) {
    let favourites_shown = shows(home, jf_core::HomeSection::Favourites);
    let compact = is_compact();
    home.compact.set(compact);
    // The Compact layout's columns have room for more songs than its lists.
    let songs = |list: usize| if compact { COMPACT_ITEMS } else { list };
    let (played_count, most_count, favourite_count) =
        (songs(RECENT_PLAYED), songs(MOST_PLAYED), songs(FAVOURITES));
    let weak = std::rc::Rc::downgrade(home);
    spawn(async move {
        let a = app();
        let result = a
            .query(move |core| {
                let stats = core.stats().ok();
                let added = core.recently_added(RECENT_TRACKS).unwrap_or_default();
                let most: Vec<ItemData> = core
                    .most_played(most_count)
                    .map(|rows| rows.iter().map(convert::track_row).collect())
                    .unwrap_or_default();
                let played: Vec<ItemData> = match core.recently_played(played_count) {
                    Ok(rows) => rows.iter().map(convert::track_row).collect(),
                    // Until play statistics land: the queue's play history.
                    Err(_) => {
                        let mut seen = HashSet::new();
                        core.history()
                            .into_iter()
                            .rev()
                            .filter(|h| seen.insert(h.track.clone()))
                            .filter_map(|h| match h.track {
                                TrackRef::Library(id) => {
                                    core.track(id).ok().flatten().map(|t| convert::track(&t))
                                }
                                _ => None,
                            })
                            .take(played_count)
                            .collect()
                    }
                };
                let favourites: Vec<ItemData> = if favourites_shown {
                    core.favorites(0, favourite_count)
                        .map(|rows| rows.iter().map(convert::track_row).collect())
                        .unwrap_or_default()
                } else {
                    Vec::new()
                };
                (stats, recent_albums(&added), played, most, favourites)
            })
            .await;
        let (Some(home), Some((stats, albums, played, most, favourites))) = (weak.upgrade(), result) else {
            return;
        };
        let tracks = stats.map_or(0, |s| s.tracks);
        home.stats.set_label(&match stats {
            Some(s) if s.tracks > 0 => format!(
                "{} · {} · {}",
                trn("{n} song", "{n} songs", s.tracks),
                trn("{n} album", "{n} albums", s.albums),
                trn("{n} artist", "{n} artists", s.artists)
            ),
            _ => String::new(),
        });
        home.stats.set_visible(!home.stats.label().is_empty());
        // The welcome, while there is nothing to play: no library and no
        // source signed in.
        let signed_in = app().sources.borrow().plugins.iter().any(|p| p.account.is_some());
        home.welcome.set_visible(tracks == 0 && !signed_in);

        home.played.fill(played, compact);
        home.most.fill(most, compact);
        home.favourites.fill(favourites, compact);
        // The shelf stays as it is while it shows these albums.
        let shown = Some((albums, compact));
        if *home.added_shown.borrow() == shown {
            return;
        }
        *home.added_shown.borrow_mut() = shown;
        let shown = home.added_shown.borrow();
        let albums = shown.as_ref().map_or(&[][..], |(albums, _)| albums);
        while let Some(child) = home.added.first_child() {
            home.added.remove(&child);
        }
        home.added_grid.remove_all();
        for data in albums {
            if compact {
                let open: Handler = std::rc::Rc::new(|d| window::show_album(d.id, Some(d.clone())));
                let play: Handler = std::rc::Rc::new(|d| {
                    if let Some(album) = crate::ui::actions::collection_of(d) {
                        crate::ui::actions::play(album, 0, false);
                    }
                });
                home.added_grid.append(&compact_row(data, open, play));
                continue;
            }
            let card = Card::new(160);
            card.set_size_request(160, -1);
            card.bind(&Item::new(Some(data.clone())));
            card.set_open(|d| window::show_album(d.id, Some(d.clone())));
            home.added.append(&card);
        }
        home.added_heading.set_visible(!albums.is_empty());
        home.added_scroll.set_visible(!albums.is_empty() && !compact);
        home.added_grid.set_visible(!albums.is_empty() && compact);
    });
}
