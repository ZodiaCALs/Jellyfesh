//! Section and detail pages.

pub mod detail;
pub mod discover;
pub mod downloads;
pub mod favourites;
pub mod foryou;
pub mod home;
pub mod library;
pub mod playlists;
pub mod search;
pub mod settings;
pub mod sourcelib;
pub mod sources;

use std::cell::Cell;

use adw::prelude::*;
use gtk::{glib, graphene};

use crate::logic::layout;
use crate::logic::nav::LIBRARY_SWITCHER;
use crate::ui::i18n::tr;
use crate::ui::state::{Change, app};
use crate::ui::widgets::buttons::{self, Circle, pill};
use crate::ui::widgets::glyph::Glyph;
use crate::ui::widgets::markbox::{Mark, MarkBox, follow_segments};
use crate::ui::widgets::titledscroll::TitledScroll;
use crate::ui::window::{self, Section};

/// The page for a sidebar section.
pub fn section_page(section: Section) -> adw::NavigationPage {
    match section {
        Section::Home => home::page(),
        Section::ForYou => foryou::page(),
        Section::Albums => library::albums(),
        Section::Artists => library::artists(),
        Section::Songs => library::songs(),
        Section::Playlists => playlists::page(),
        Section::Favourites => favourites::page(),
        Section::Downloads => downloads::page(),
        Section::Search => search::page(),
        Section::Sources => sources::page(),
        Section::Settings => settings::page(),
    }
}

thread_local! {
    /// When a page last began to show (µs, monotonic), to tell a page shown
    /// at once from one a swipe has been revealing.
    static LAST_SHOWING: Cell<i64> = const { Cell::new(0) };
}

/// A page with a flat header bar over the Misty field: the window's own
/// controls at its end, and on a page with one under it Jellyfesh Web's
/// "‹ Back" at its start. The library's places have the phone layout's
/// Library switcher under it. The window moves the pages (`window::switch_pages`);
/// a page's rows and covers come one after another the first time it has some.
pub fn frame(
    title: &str,
    tag: &str,
    content: &impl IsA<gtk::Widget>,
) -> (adw::NavigationPage, adw::HeaderBar) {
    frame_with_bar(title, tag, content, None)
}

/// [`frame`] with `bar` under the header bar, where it stays while the
/// content scrolls (Settings' bar while new looks are tried, ADR-0046).
pub fn frame_with_bar(
    title: &str,
    tag: &str,
    content: &impl IsA<gtk::Widget>,
    bar: Option<&gtk::Widget>,
) -> (adw::NavigationPage, adw::HeaderBar) {
    let header = adw::HeaderBar::new();
    header.add_css_class("flat");
    header.set_show_back_button(false);
    let back = back_button();
    header.pack_start(&back);
    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
    if let Some(section) = Section::from_tag(tag).filter(|s| s.in_library_tab()) {
        view.add_top_bar(&library_switcher(section));
    }
    if let Some(bar) = bar {
        view.add_top_bar(bar);
    }
    view.set_content(Some(content));
    view.set_top_bar_style(adw::ToolbarStyle::Flat);
    let page = adw::NavigationPage::builder()
        .title(title)
        .tag(tag)
        .child(&view)
        .build();
    page.add_css_class("jf-page");
    crate::ui::rowmoves::first_time(content);
    let fit = fit_header(&header, &view);
    let again = fit.clone();
    app().listen_for(&page, move |change| {
        if let Change::Layout = change {
            again();
        }
    });
    let back = back.downgrade();
    page.connect_showing(move |page| {
        LAST_SHOWING.with(|t| t.set(glib::monotonic_time()));
        let under = page
            .ancestor(adw::NavigationView::static_type())
            .and_downcast::<adw::NavigationView>()
            .and_then(|view| view.previous_page(page));
        if let Some(back) = back.upgrade() {
            back.set_visible(under.is_some());
        }
        fit();
    });
    (page, header)
}

/// Under the Top Bar, which has the window's buttons (ADR-0050), a page's
/// header bar has only the page's own, and goes when it has none (Settings).
fn fit_header(header: &adw::HeaderBar, view: &adw::ToolbarView) -> std::rc::Rc<dyn Fn()> {
    let (header, view) = (header.downgrade(), view.downgrade());
    std::rc::Rc::new(move || {
        let (Some(header), Some(view)) = (header.upgrade(), view.upgrade()) else {
            return;
        };
        let under_bar = window::top_bar_shown();
        header.set_show_start_title_buttons(!under_bar);
        header.set_show_end_title_buttons(!under_bar);
        let shown = !under_bar || has_controls(header.upcast_ref());
        header.set_visible(shown);
        if let Some(content) = view.content() {
            content.set_margin_top(if shown { 0 } else { jf_tokens::space::S5 as i32 });
        }
    })
}

/// Whether a button or a field shows in `widget`, but for the window's own.
fn has_controls(widget: &gtk::Widget) -> bool {
    let mut child = widget.first_child();
    while let Some(c) = child {
        let control = c.is::<gtk::Button>() || c.is::<gtk::MenuButton>() || c.is::<gtk::SearchEntry>();
        if c.is_visible() && !c.is::<gtk::WindowControls>() && (control || has_controls(&c)) {
            return true;
        }
        child = c.next_sibling();
    }
    false
}

/// Jellyfesh Web's "‹ Back": back to the page underneath.
fn back_button() -> gtk::Button {
    let content = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    content.append(&Glyph::new("back", 18));
    content.append(&gtk::Label::new(Some(&tr("Back"))));
    let b = gtk::Button::builder().child(&content).visible(false).build();
    b.add_css_class("back-button");
    b.set_tooltip_text(Some(&tr("Back")));
    b.update_property(&[gtk::accessible::Property::Label(&tr("Back"))]);
    b.connect_clicked(|_| {
        window::go_back();
    });
    b
}

/// A page's tabs (Settings' sections, the Library switcher, Search's tabs):
/// the segmented control, one chosen at a time, across the page's column
/// when `fill`, else as wide as its words.
pub fn pill_tabs<K: Copy + 'static>(
    items: &[(K, String)],
    label: &str,
    fill: bool,
) -> (gtk::ScrolledWindow, Vec<(K, gtk::ToggleButton)>) {
    let row: MarkBox = glib::Object::builder()
        .property("orientation", gtk::Orientation::Horizontal)
        .property("accessible-role", gtk::AccessibleRole::TabList)
        .build();
    row.add_css_class("segmented");
    row.update_property(&[gtk::accessible::Property::Label(label)]);
    let mut buttons: Vec<(K, gtk::ToggleButton)> = Vec::new();
    for (key, text) in items {
        let b = gtk::ToggleButton::builder()
            .label(text)
            .hexpand(true)
            .accessible_role(gtk::AccessibleRole::Tab)
            .build();
        b.add_css_class("segment");
        if let Some((_, first)) = buttons.first() {
            b.set_group(Some(first));
        }
        b.connect_toggled(|b| {
            b.update_state(&[gtk::accessible::State::Selected(Some(b.is_active()))]);
        });
        row.append(&b);
        buttons.push((*key, b));
    }
    let segments: Vec<gtk::ToggleButton> = buttons.iter().map(|(_, b)| b.clone()).collect();
    follow_segments(&row, &segments);
    (tabs_track(&row, &buttons, fill), buttons)
}

/// The track that a row of segments stands in, and scrolls in where the
/// window is too narrow for all of them; the chosen one stays in view.
pub fn tabs_track<K>(row: &MarkBox, buttons: &[(K, gtk::ToggleButton)], fill: bool) -> gtk::ScrolledWindow {
    let scroll = gtk::ScrolledWindow::builder()
        .child(row)
        .hscrollbar_policy(gtk::PolicyType::External)
        .vscrollbar_policy(gtk::PolicyType::Never)
        .propagate_natural_width(true)
        .propagate_natural_height(true)
        .halign(if fill { gtk::Align::Fill } else { gtk::Align::Start })
        .overflow(gtk::Overflow::Hidden)
        .build();
    scroll.add_css_class("tabs-track");
    keep_chosen_tab_in_view(&scroll, row, buttons);
    scroll
}

/// Scrolls a row of tabs too wide for its window (a phone's) so the
/// chosen tab shows whole: when a tab is chosen, by a click or by the page
/// (Settings opened on Sources), and when the row's width changes.
fn keep_chosen_tab_in_view<K>(
    scroll: &gtk::ScrolledWindow,
    row: &MarkBox,
    buttons: &[(K, gtk::ToggleButton)],
) {
    let (scroll_w, row_w) = (scroll.downgrade(), row.downgrade());
    let tabs: Vec<glib::WeakRef<gtk::ToggleButton>> = buttons.iter().map(|(_, b)| b.downgrade()).collect();
    let reveal = move || {
        let (Some(scroll), Some(row)) = (scroll_w.upgrade(), row_w.upgrade()) else {
            return;
        };
        let Some(chosen) = tabs.iter().filter_map(|t| t.upgrade()).find(|t| t.is_active()) else {
            return;
        };
        let Some(bounds) = chosen.compute_bounds(&row) else {
            return;
        };
        let adj = scroll.hadjustment();
        let value = layout::reveal(
            adj.value(),
            adj.page_size(),
            adj.upper(),
            f64::from(bounds.x()),
            f64::from(bounds.width()),
            layout::TAB_REVEAL_PADDING,
        );
        if (value - adj.value()).abs() >= 1.0 {
            adj.set_value(value);
        }
    };
    let reveal = std::rc::Rc::new(reveal);
    // After the layout that placed the tab or changed the row's width.
    let later = move |reveal: &std::rc::Rc<dyn Fn()>| {
        let reveal = reveal.clone();
        glib::idle_add_local_once(move || reveal());
    };
    let reveal: std::rc::Rc<dyn Fn()> = reveal;
    for (_, b) in buttons {
        let reveal = reveal.clone();
        b.connect_toggled(move |b| {
            if b.is_active() {
                later(&reveal);
            }
        });
    }
    scroll.hadjustment().connect_changed(move |_| later(&reveal));
}

/// The phone layout's Library switcher (Albums, Artists, Songs, Playlists,
/// Favourites, Downloads) under a library page's header bar, with its own
/// place chosen; hidden from 761 px, where the sidebar lists them.
fn library_switcher(current: Section) -> gtk::Widget {
    let items: Vec<(Section, String)> = LIBRARY_SWITCHER.iter().map(|s| (*s, window::title(*s))).collect();
    let (scroll, buttons) = pill_tabs(&items, &crate::ui::i18n::trc("sidebar", "Library"), true);
    scroll.add_css_class("library-switcher");
    // Each page's switcher shows its own place whenever the page shows; the mark
    // glides there from the place of the page before.
    let quiet = std::rc::Rc::new(Cell::new(false));
    let places: Vec<(Section, glib::WeakRef<gtk::ToggleButton>)> =
        buttons.iter().map(|(s, b)| (*s, b.downgrade())).collect();
    let show_own = {
        let quiet = quiet.clone();
        move || {
            let of = |section: Option<Section>| {
                let found = places.iter().find(|(s, _)| Some(*s) == section)?;
                found.1.upgrade()
            };
            let Some(own) = of(Some(current)) else { return };
            quiet.set(true);
            own.set_active(true);
            quiet.set(false);
            if let (Some(row), Some(before)) = (
                own.parent().and_downcast::<MarkBox>(),
                of(window::section_before()),
            ) {
                row.glide(Mark::Thumb, Some(&before), &own);
            }
        }
    };
    show_own();
    scroll.connect_map(move |_| show_own());
    for (section, b) in buttons {
        let quiet = quiet.clone();
        b.connect_toggled(move |b| {
            if !quiet.get() && b.is_active() && section != current {
                window::show_section(section);
            }
        });
    }
    scroll.set_visible(window::is_phone());
    let weak = scroll.downgrade();
    app().listen_for(&scroll, move |c| {
        if let (Change::Layout, Some(s)) = (c, weak.upgrade()) {
            s.set_visible(window::is_phone());
        }
    });
    scroll.upcast()
}

/// Whether the page on screen began to show just now (not revealed by a
/// swipe that is ending).
pub fn shown_at_once() -> bool {
    let since = glib::monotonic_time() - LAST_SHOWING.with(Cell::get);
    since < 50_000
}

/// A large page title (design-controls.md, "Large titles"): `text-h2`, or
/// `text-h1` on wide windows (CSS); it scrolls with the content.
pub fn large_title(text: &str) -> gtk::Label {
    let l = gtk::Label::builder()
        .label(text)
        .xalign(0.0)
        .wrap(true)
        .accessible_role(gtk::AccessibleRole::Heading)
        .build();
    l.add_css_class("large-title");
    l
}

/// The header bar's own small title, which fades in as the large one
/// scrolls under it.
pub fn small_title(header: &adw::HeaderBar, text: &str) -> adw::WindowTitle {
    let title = adw::WindowTitle::new(text, "");
    title.set_opacity(0.0);
    header.set_title_widget(Some(&title));
    title
}

/// Fades `small` in as `large` (inside `scroll`'s content) scrolls away.
pub fn follow_title(scroll: &gtk::ScrolledWindow, large: &impl IsA<gtk::Widget>, small: &adw::WindowTitle) {
    let (large, small) = (
        large.clone().upcast::<gtk::Widget>().downgrade(),
        small.downgrade(),
    );
    let follow = move |adj: &gtk::Adjustment| {
        let (Some(large), Some(small)) = (large.upgrade(), small.upgrade()) else {
            return;
        };
        let height = f64::from(large.height());
        // The large title's top in the scrolled content: where it is on
        // screen now, plus how far the content has scrolled.
        let Some(content) = large.ancestor(gtk::Viewport::static_type()) else {
            return;
        };
        let top = large
            .compute_point(&content, &graphene::Point::new(0.0, 0.0))
            .map_or(0.0, |p| f64::from(p.y()))
            + adj.value();
        let hidden = layout::title_hidden(adj.value(), top.max(0.0), height);
        if (small.opacity() - hidden).abs() > 0.01 {
            small.set_opacity(hidden);
        }
    };
    scroll.vadjustment().connect_value_changed(follow);
}

/// A scrolled list or grid under a large title that scrolls away with it,
/// and the small title for the page's header bar ([`show_small_title`]),
/// which fades in as it goes. `max_width` clamps the title like the list
/// under it.
pub fn titled_scroller(
    title: &str,
    list: &(impl IsA<gtk::Scrollable> + IsA<gtk::Widget>),
    max_width: Option<i32>,
) -> (gtk::ScrolledWindow, adw::WindowTitle) {
    titled_scroller_with(title, None, list, max_width)
}

/// [`titled_scroller`] with `below` (a page's Play and Shuffle) under the
/// large title, scrolling away with it.
pub fn titled_scroller_with(
    title: &str,
    below: Option<&gtk::Widget>,
    list: &(impl IsA<gtk::Scrollable> + IsA<gtk::Widget>),
    max_width: Option<i32>,
) -> (gtk::ScrolledWindow, adw::WindowTitle) {
    let label = large_title(title);
    let block: gtk::Widget = match below {
        Some(below) => {
            let b = gtk::Box::new(gtk::Orientation::Vertical, 0);
            b.add_css_class("title-block");
            b.append(&label);
            b.append(below);
            b.upcast()
        }
        None => label.clone().upcast(),
    };
    let holder: gtk::Widget = match max_width {
        Some(w) => {
            // Full width up to `w`, as the list under it (the web's
            // pages fill the width between their gutters).
            let clamp = adw::Clamp::builder()
                .child(&block)
                .maximum_size(w)
                .tightening_threshold(w)
                .build();
            clamp.add_css_class("title-clamp");
            clamp.upcast()
        }
        None => {
            block.add_css_class("title-wide");
            block
        }
    };
    let titled = TitledScroll::new(&holder, list);
    let s = scroller(&titled);
    let small = adw::WindowTitle::new(title, "");
    small.set_opacity(0.0);
    let weak = (titled.downgrade(), small.downgrade());
    s.vadjustment().connect_value_changed(move |adj| {
        let (Some(titled), Some(small)) = (weak.0.upgrade(), weak.1.upgrade()) else {
            return;
        };
        let hidden = layout::title_hidden(adj.value(), 0.0, titled.title_height());
        if (small.opacity() - hidden).abs() > 0.01 {
            small.set_opacity(hidden);
        }
    });
    (s, small)
}

/// A page's column (its title and what comes before its list) over a list that
/// builds only the rows in view, then `footer`: at most `max_width` px wide, at
/// the page's start. `small`, in the header bar, fades in as `large` goes.
pub fn column_scroller(
    column: &gtk::Box,
    list: &gtk::ListView,
    footer: Option<&gtk::Widget>,
    max_width: i32,
    fades: Option<(&gtk::Label, &adw::WindowTitle)>,
) -> gtk::ScrolledWindow {
    // The list follows the column as its next row would.
    column.set_margin_bottom(column.spacing());
    let titled = TitledScroll::new(column, list);
    titled.set_max_width(max_width);
    if let Some(footer) = footer {
        titled.set_footer(footer);
    }
    let s = scroller(&titled);
    if let Some((large, small)) = fades {
        let weak = (column.downgrade(), large.downgrade(), small.downgrade());
        s.vadjustment().connect_value_changed(move |adj| {
            let (Some(column), Some(large), Some(small)) =
                (weak.0.upgrade(), weak.1.upgrade(), weak.2.upgrade())
            else {
                return;
            };
            let top = large
                .compute_point(&column, &graphene::Point::new(0.0, 0.0))
                .map_or(0.0, |p| f64::from(p.y()));
            let hidden = layout::title_hidden(adj.value(), top.max(0.0), f64::from(large.height()));
            if (small.opacity() - hidden).abs() > 0.01 {
                small.set_opacity(hidden);
            }
        });
    }
    s
}

/// Puts a small title made by [`titled_scroller`] in a header bar.
pub fn show_small_title(header: &adw::HeaderBar, small: &adw::WindowTitle) {
    header.set_title_widget(Some(small));
}

/// A scrolled area for a page's content. It ends with the space Jellyfesh
/// Web's pages leave after their last row ([`window::page_end`]), so that
/// row can scroll clear of the fade above the floating player.
pub fn scroller(child: &impl IsA<gtk::Widget>) -> gtk::ScrolledWindow {
    let child = child.upcast_ref::<gtk::Widget>();
    // A list or a grid scrolls itself: its end space follows its last row
    // in a titled scroll (one without a title, if it had none).
    let titled = child
        .downcast_ref::<TitledScroll>()
        .cloned()
        .or_else(|| TitledScroll::untitled(child));
    let content = titled
        .as_ref()
        .map_or_else(|| child.clone(), |t| t.clone().upcast());
    let s = gtk::ScrolledWindow::builder()
        .child(&content)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .build();
    s.add_css_class("page-scroll");
    s.vadjustment()
        .connect_value_changed(|_| crate::ui::widgets::motion::scrolled());
    let weak = content.downgrade();
    let end = move || {
        let Some(content) = weak.upgrade() else { return };
        let space = window::page_end();
        match content.downcast_ref::<TitledScroll>() {
            Some(titled) => titled.set_end_space(space),
            None => content.set_margin_bottom(space),
        }
    };
    end();
    app().listen_for(&s, move |c| {
        if matches!(c, Change::PageEnd) {
            end();
        }
    });
    s
}

/// An empty or error state.
pub fn status(icon: &str, title: &str, description: &str) -> adw::StatusPage {
    let s = adw::StatusPage::builder()
        .icon_name(icon)
        .title(title)
        .description(description)
        .vexpand(true)
        .build();
    s.add_css_class("compact");
    s
}

/// A section heading inside a page.
pub fn heading(text: &str) -> gtk::Label {
    // It wraps rather than widen a phone's page ("What {service} Gives
    // Jellyfesh" is wider than a 360 px window's column).
    let l = gtk::Label::builder()
        .label(text)
        .xalign(0.0)
        .wrap(true)
        .wrap_mode(gtk::pango::WrapMode::WordChar)
        .accessible_role(gtk::AccessibleRole::Heading)
        .build();
    l.add_css_class("section-heading");
    l
}

/// Play (accent) and Shuffle (glass) side by side, as on album pages.
pub fn play_and_shuffle() -> (gtk::Box, gtk::Button, gtk::Button) {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    row.add_css_class("page-actions");
    let play = pill(&crate::ui::i18n::tr("Play"), "play", true);
    let shuffle = pill(&crate::ui::i18n::tr("Shuffle"), "shuffle", false);
    row.append(&play);
    row.append(&shuffle);
    (row, play, shuffle)
}

// ---- Refresh (ADR-0044) ---------------------------------------------------------------

thread_local! {
    /// Each page's Refresh button, so F5 presses the one of the page shown.
    static REFRESH: std::cell::RefCell<Vec<(glib::WeakRef<adw::NavigationPage>, glib::WeakRef<gtk::Button>)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// A page's Refresh (ADR-0044), at the end of its header bar: it asks the
/// core to reload the page (`what`: its kind; `None` asks nothing), then
/// `reload` reads the page's library lists again, given the Refresh's id
/// when one went out (the Discover page, search sections and browse pages
/// answer with it). A spinner takes the glyph's place until the core says
/// the refresh ended; a part that failed shows as a toast, while the page
/// keeps what it showed. F5 presses the button of the page shown
/// ([`refresh_shown_page`]).
pub fn refresh_button(
    page: &adw::NavigationPage,
    header: &adw::HeaderBar,
    what: impl Fn() -> Option<jf_core::RefreshPage> + 'static,
    reload: impl Fn(Option<jf_core::CommandId>) + 'static,
) -> gtk::Button {
    let label = crate::ui::i18n::tr("Refresh");
    let spinner = gtk::Spinner::new();
    let glyphs = gtk::Stack::new();
    glyphs.add_named(&Glyph::new("refresh", Circle::Page.glyph()), Some("idle"));
    glyphs.add_named(&spinner, Some("busy"));
    let button = buttons::icon_with(Circle::Page, &glyphs, &label);
    button.add_css_class("refresh-button");
    let pending: std::rc::Rc<Cell<Option<jf_core::CommandId>>> = std::rc::Rc::default();
    let busy = {
        let (glyphs, spinner, button) = (glyphs.downgrade(), spinner.downgrade(), button.downgrade());
        move |on: bool| {
            if let (Some(glyphs), Some(spinner), Some(button)) =
                (glyphs.upgrade(), spinner.upgrade(), button.upgrade())
            {
                glyphs.set_visible_child_name(if on { "busy" } else { "idle" });
                spinner.set_spinning(on);
                button.update_state(&[gtk::accessible::State::Busy(on)]);
            }
        }
    };
    let busy = std::rc::Rc::new(busy);
    {
        let (pending, busy) = (pending.clone(), busy.clone());
        button.connect_clicked(move |_| {
            if pending.get().is_some() {
                return;
            }
            // The button says why a refresh failed (not the window's toast too).
            let sent = what().map(|page| app().send_quiet(jf_core::Command::Refresh { page }));
            if sent.is_some() {
                pending.set(sent);
                busy(true);
            }
            reload(sent);
        });
    }
    app().listen_for(&button, move |change| {
        let (id, error) = match change {
            Change::Refreshed(id, error) => (*id, *error),
            Change::Failed(id, error) => (*id, Some(*error)),
            _ => return,
        };
        if pending.get() != Some(id) {
            return;
        }
        pending.set(None);
        busy(false);
        if let Some(error) = error {
            app().toast(error);
        }
    });
    header.pack_end(&button);
    REFRESH.with(|r| {
        let mut r = r.borrow_mut();
        r.retain(|(p, b)| p.upgrade().is_some() && b.upgrade().is_some());
        r.push((page.downgrade(), button.downgrade()));
    });
    button
}

/// F5: presses the Refresh button of the page shown, if it has one.
pub fn refresh_shown_page() {
    let Some(shown) = window::shell().and_then(|s| s.content.visible_page()) else {
        return;
    };
    let button = REFRESH.with(|r| {
        r.borrow()
            .iter()
            .find(|(p, _)| p.upgrade().as_ref() == Some(&shown))
            .and_then(|(_, b)| b.upgrade())
    });
    if let Some(button) = button.filter(|b| b.is_sensitive()) {
        button.emit_clicked();
    }
}

/// Keeps `value` alive as long as `widget` exists.
pub fn keep_alive<T: 'static>(widget: &impl IsA<gtk::Widget>, value: T) {
    let cell = std::cell::RefCell::new(Some(value));
    widget.as_ref().connect_destroy(move |_| {
        cell.borrow_mut().take();
    });
}
