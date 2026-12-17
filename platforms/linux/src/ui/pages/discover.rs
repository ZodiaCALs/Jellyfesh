//! A source's Discover page (docs/ui.md "Discover", ADR-0022): choosing a
//! source on the Sources page opens it. The source's name and status, then
//! its shelves from the core (`Command::Discover`, `Event::Discover`), each
//! with its title and See All when it has more (which browses it): row
//! shelves scroll sideways, grid shelves wrap, chart shelves are numbered
//! lists. Accounts and Browse (the source's own folders) follow its name,
//! or go under it when the line is narrow, as on the web.
//! While loading, placeholders the shape of the shelves; on failure, or
//! with nothing to show, the web's line: the reason, or "Nothing here
//! yet.", and Try Again.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use adw::prelude::*;
use jf_core::{Command, CommandId, DiscoverPage, Shelf, ShelfStyle};

use crate::logic::discover::{self, Known};
use crate::ui::convert;
use crate::ui::i18n::tr;
use crate::ui::models::{Item, ItemData};
use crate::ui::pages::detail::{fill_track_box, track_box};
use crate::ui::pages::sources::{account_text, attribution_text, badge_text};
use crate::ui::pages::{follow_title, frame, heading, keep_alive, large_title, pill, scroller, small_title};
use crate::ui::rows::{Card, RowStyle};
use crate::ui::state::{Change, app};
use crate::ui::widgets::maxwidth::MaxWidth;
use crate::ui::widgets::wrap::Wrap;
use crate::ui::{actions, window};

/// The cover size on shelves.
const CARD: i32 = 160;

struct Discover {
    plugin: String,
    stack: gtk::Stack,
    shelves: gtk::Box,
    /// Why there are no shelves, in the line over Try Again.
    problem: gtk::Label,
    request: Cell<Option<CommandId>>,
}

pub fn page(plugin: &str) -> adw::NavigationPage {
    let a = app();
    let name = a.source_name(plugin);
    let summary = a
        .sources
        .borrow()
        .plugins
        .iter()
        .find(|p| p.id == plugin)
        .cloned();
    let title = large_title(&name);
    let line = gtk::Label::builder().xalign(0.0).wrap(true).build();
    line.add_css_class("page-subtitle");
    if let Some(p) = &summary {
        line.set_label(&crate::logic::format::dot_join([
            Some(badge_text(p).as_str()),
            Some(account_text(p).as_str()),
        ]));
    }
    let top = gtk::Box::new(gtk::Orientation::Vertical, 6);
    top.append(&title);
    top.append(&line);
    // Accounts and Browse at the end of the name's line, or under it when
    // the two don't fit side by side, as on the web (a phone's header bar
    // has no room for them beside Back and the window's buttons).
    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    actions.set_valign(gtk::Align::End);
    // Accounts (v0.0.10): the source's accounts, Add Account… and Sign Out;
    // the line under the title says which one is active.
    let accounts = summary.as_ref().and_then(crate::ui::sources_ui::accounts_button);
    if let Some(b) = &accounts {
        actions.append(b);
    }
    // Browse: the source's own folders.
    let browse = pill(&tr("Browse"), "folder", false);
    let (id, shown_name) = (plugin.to_owned(), name.clone());
    browse.connect_clicked(move |_| window::show_source(&id, None, &shown_name));
    actions.append(&browse);
    let body = gtk::Box::new(gtk::Orientation::Vertical, 20);
    body.add_css_class("discover");
    body.append(&Wrap::head(&top, &actions));
    if let Some(text) = attribution_text(plugin) {
        let note = gtk::Label::builder().label(text).xalign(0.0).wrap(true).build();
        note.add_css_class("attribution");
        body.append(&note);
    }
    // A newer version in Jellyfesh's Community Plugins (ADR-0029 §5).
    if let Some(notice) = summary
        .as_ref()
        .and_then(crate::ui::pages::sources::update_notice)
    {
        body.append(&notice);
    }

    let stack = gtk::Stack::new();
    stack.set_vhomogeneous(false);
    stack.add_named(&placeholders(), Some("loading"));
    let shelves = gtk::Box::new(gtk::Orientation::Vertical, 12);
    stack.add_named(&shelves, Some("shelves"));
    let (block, problem, again) = problem_block();
    stack.add_named(&block, Some("error"));
    body.append(&stack);
    // What the source gives Jellyfesh ends its page (ADR-0029 §4).
    if let Some(offers) = summary.as_ref().and_then(crate::ui::pages::sources::offers_block) {
        body.append(&offers);
    }

    // At the page's start, as Home's and For You's columns are.
    let clamp = MaxWidth::new(&body, 1100);
    let scroll = scroller(&clamp);
    let (page, header) = frame(&name, &format!("discover-{plugin}"), &scroll);
    let small = small_title(&header, &name);
    follow_title(&scroll, &title, &small);
    let (id, weak_line, weak_accounts) = (
        plugin.to_owned(),
        line.downgrade(),
        accounts.as_ref().map(|b| b.downgrade()),
    );
    a.listen_for(&page, move |change| {
        if !matches!(change, Change::Sources) {
            return;
        }
        let Some(p) = app()
            .sources
            .borrow()
            .plugins
            .iter()
            .find(|p| p.id == id)
            .cloned()
        else {
            return;
        };
        if let Some(line) = weak_line.upgrade() {
            line.set_label(&crate::logic::format::dot_join([
                Some(badge_text(&p).as_str()),
                Some(account_text(&p).as_str()),
            ]));
        }
        if let Some(popover) = weak_accounts
            .as_ref()
            .and_then(|b| b.upgrade())
            .and_then(|b| b.popover())
        {
            crate::ui::sources_ui::fill_accounts(&popover, &p);
        }
    });

    let d = Rc::new(Discover {
        plugin: plugin.to_owned(),
        stack,
        shelves,
        problem,
        request: Cell::new(None),
    });
    let weak = Rc::downgrade(&d);
    again.connect_clicked(move |_| {
        if let Some(d) = weak.upgrade() {
            d.load();
        }
    });
    // Refresh (ADR-0044): the page fetched afresh, answered to the Refresh's
    // id; the shelves shown stay until it comes.
    let (weak, source) = (Rc::downgrade(&d), plugin.to_owned());
    crate::ui::pages::refresh_button(
        &page,
        &header,
        move || {
            Some(jf_core::RefreshPage::Discover {
                source: source.clone(),
            })
        },
        move |id| {
            if let Some(d) = weak.upgrade() {
                d.request.set(id);
            }
        },
    );
    let weak = Rc::downgrade(&d);
    a.listen_for(&page, move |change| {
        let Some(d) = weak.upgrade() else { return };
        match change {
            Change::Discover(answer) if Some(answer.request) == d.request.get() => d.show(answer),
            Change::Failed(id, message) if Some(*id) == d.request.get() => d.fail(message),
            _ => {}
        }
    });
    d.load();
    keep_alive(&page, d);
    page
}

/// Grey shapes of a heading and a row of covers, twice, while loading.
fn placeholders() -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Vertical, 12);
    b.update_property(&[gtk::accessible::Property::Label(&tr("Loading"))]);
    for _ in 0..2 {
        b.append(&placeholder_heading());
        b.append(&placeholder_row());
    }
    b
}

/// The grey shape of a shelf's heading.
pub(crate) fn placeholder_heading() -> gtk::Box {
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    line.add_css_class("placeholder");
    line.add_css_class("placeholder-heading");
    line.set_size_request(180, 22);
    line.set_halign(gtk::Align::Start);
    line
}

/// Grey covers the shape of a shelf's row, clipped at the page's edge.
pub(crate) fn placeholder_row() -> gtk::ScrolledWindow {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 16);
    for _ in 0..6 {
        let cover = gtk::Box::new(gtk::Orientation::Vertical, 0);
        cover.add_css_class("placeholder");
        cover.set_size_request(CARD, CARD);
        row.append(&cover);
    }
    gtk::ScrolledWindow::builder()
        .child(&row)
        .vscrollbar_policy(gtk::PolicyType::Never)
        .hscrollbar_policy(gtk::PolicyType::External)
        .build()
}

impl Discover {
    fn load(&self) {
        self.stack.set_visible_child_name("loading");
        let request = app().send_quiet(Command::Discover {
            source: self.plugin.clone(),
        });
        self.request.set(Some(request));
    }

    fn fail(&self, message: &str) {
        self.request.set(None);
        self.problem.set_label(message);
        self.stack.set_visible_child_name("error");
    }

    /// An answer to the request: the page shown last can come first and the
    /// fresh one after it (ADR-0037), so the request stays open. A refresh
    /// that failed comes with the shelves shown last and its error, which
    /// the Refresh button tells.
    fn show(&self, answer: &Arc<DiscoverPage>) {
        if let Some(e) = &answer.error
            && answer.shelves.is_empty()
        {
            self.fail(e);
            return;
        }
        while let Some(c) = self.shelves.first_child() {
            self.shelves.remove(&c);
        }
        let shown = discover::shown(&answer.shelves);
        if shown.is_empty() {
            self.problem.set_label(&tr("Nothing here yet."));
            self.stack.set_visible_child_name("error");
            return;
        }
        for shelf in shown {
            self.shelves.append(&shelf_view(&self.plugin, shelf));
        }
        self.stack.set_visible_child_name("shelves");
    }
}

/// The web's line for a page without shelves: the alert glyph and why
/// (the source's reason, or "Nothing here yet."), with Try Again under it,
/// at the page's start.
fn problem_block() -> (gtk::Box, gtk::Label, gtk::Button) {
    let glyph = crate::ui::widgets::glyph::Glyph::new("alert", 18);
    glyph.set_valign(gtk::Align::Center);
    let problem = gtk::Label::builder()
        .xalign(0.0)
        .wrap(true)
        .wrap_mode(gtk::pango::WrapMode::WordChar)
        .build();
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    line.add_css_class("discover-problem");
    line.append(&glyph);
    line.append(&problem);
    let again = gtk::Button::with_label(&tr("Try Again"));
    again.add_css_class("pill");
    again.set_halign(gtk::Align::Start);
    let block = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(12)
        .accessible_role(gtk::AccessibleRole::Alert)
        .build();
    block.append(&line);
    block.append(&again);
    (block, problem, again)
}

/// A shelf's title: the core's own shelves worded by id.
fn shelf_title(shelf: &Shelf) -> String {
    match discover::known(shelf) {
        Some(Known::ForYou) => tr("For You"),
        Some(Known::RecentlyAdded) => tr("Recently Added"),
        Some(Known::MostPlayed) => tr("Most Played"),
        Some(Known::Rediscover) => tr("Rediscover"),
        None => shelf.title.clone(),
    }
}

/// A shelf: its heading with See All, then its items.
fn shelf_view(plugin: &str, shelf: &Shelf) -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Vertical, 8);
    b.add_css_class("discover-shelf");
    let title = shelf_title(shelf);
    let top = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let h = heading(&title);
    h.set_hexpand(true);
    top.append(&h);
    if let Some(folder) = discover::see_all(plugin, shelf) {
        let all = gtk::Button::with_label(&tr("See All"));
        all.add_css_class("flat");
        all.set_valign(gtk::Align::Center);
        let (id, title) = (plugin.to_owned(), title.clone());
        all.connect_clicked(move |_| window::show_source(&id, Some(folder.clone()), &title));
        top.append(&all);
    }
    b.append(&top);
    let items: Rc<Vec<ItemData>> = Rc::new(shelf.items.iter().map(convert::source_item).collect());
    match shelf.style {
        ShelfStyle::Row => b.append(&card_row(&items)),
        ShelfStyle::Grid => {
            let grid = gtk::FlowBox::builder()
                .selection_mode(gtk::SelectionMode::None)
                .homogeneous(true)
                .column_spacing(16)
                .row_spacing(16)
                .min_children_per_line(2)
                .max_children_per_line(8)
                .build();
            grid.add_css_class("shelf-grid");
            for (i, data) in items.iter().enumerate() {
                grid.append(&card(&items, i, data));
            }
            b.append(&grid);
        }
        ShelfStyle::Chart => {
            let numbered: Vec<ItemData> = items
                .iter()
                .enumerate()
                .map(|(i, d)| ItemData {
                    number: u32::try_from(i + 1).ok(),
                    ..d.clone()
                })
                .collect();
            let played = items.clone();
            let list = track_box(RowStyle::CHART, move |i| actions::activate_in_list(&played, i));
            fill_track_box(&list, RowStyle::CHART, &numbered);
            list.update_property(&[gtk::accessible::Property::Label(&title)]);
            b.append(&list);
        }
    }
    b
}

/// A row shelf's covers, scrolling sideways (For You's shelves too).
pub(crate) fn card_row(items: &Rc<Vec<ItemData>>) -> gtk::ScrolledWindow {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 16);
    row.add_css_class("shelf");
    for (i, data) in items.iter().enumerate() {
        // Each keeps its width in the row, which scrolls.
        let c = card(items, i, data);
        c.set_size_request(CARD, -1);
        row.append(&c);
    }
    let scroll = gtk::ScrolledWindow::builder()
        .child(&row)
        .vscrollbar_policy(gtk::PolicyType::Never)
        .hscrollbar_policy(gtk::PolicyType::Automatic)
        .build();
    scroll.add_css_class("shelf-scroll");
    scroll
}

/// A cover: songs play the shelf from them; albums, artists and playlists
/// open their page. In a grid it may narrow to the card's least, so two
/// still fit a 360 px window, as the web's grid shelves do.
fn card(items: &Rc<Vec<ItemData>>, index: usize, data: &ItemData) -> Card {
    let c = Card::new(CARD);
    c.bind(&Item::new(Some(data.clone())));
    let items = items.clone();
    c.set_open(move |_| actions::activate_in_list(&items, index));
    c
}
