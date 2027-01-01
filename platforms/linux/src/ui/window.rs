//! The main window, laid out as Jellyfesh Web (ADR-0023): from 761 px wide
//! the places beside or above the pages (`ui::navigation`: the floating
//! sidebar panel, the Icon Rail or the Top Bar, ADR-0050); up to 760 px the
//! pages over the whole width with the phone tabs floating at the bottom.
//! The section and detail pages are
//! in a navigation view; Settings is one of its pages. The player floats
//! over every page (the capsule under 900 px, the player bar from 900 px)
//! and hides while Now Playing covers everything. The pages fade out just
//! above the floating player and tabs (Luminous).
//!
//! Movement (ADR-0056, `logic::motion`): all the pages are in one motion bin. A
//! place's page comes from where its place is in the list, a page opened from its
//! cover with the cover growing into its own, and Back is the same the other way;
//! the page left is drawn going, and the header bar, which has the window's
//! buttons, stays where it is. Now Playing grows out of the player's artwork. The
//! covers fly on a layer over the window (`ui::flight`).

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, glib};

use crate::logic::layout::{self, Chrome};
use crate::logic::motion::{self, Change as Switch};
use crate::logic::nav::{self, Tab, Turn};
use crate::ui::flight::Flight;
use crate::ui::i18n::{tr, trc};
use crate::ui::models::ItemData;
use crate::ui::navigation::{Navigation, look_places};
use crate::ui::nowplaying::{NowPlaying, Tab as NowPlayingTab};
use crate::ui::rows::Card;
use crate::ui::state::{App, Change, app, try_app};
use crate::ui::widgets::art::Art;
use crate::ui::widgets::fade::FadeBin;
use crate::ui::widgets::glyph::Glyph;
use crate::ui::widgets::markbox::{Mark, MarkBox};
use crate::ui::widgets::motion::{MotionBin, Parted};
use crate::ui::{actions, miniplayer, pages, playerbar, style};

pub use crate::logic::nav::Section;
pub use crate::ui::navigation::title;

fn tab_title(tab: Tab) -> String {
    match tab {
        Tab::Home => title(Section::Home),
        Tab::Library => trc("sidebar", "Library"),
        Tab::Search => title(Section::Search),
        Tab::Sources => title(Section::Sources),
        Tab::Settings => title(Section::Settings),
    }
}

/// The phone tabs: a floating Veil capsule (the web's `.tabs`).
struct PhoneTabs {
    root: MarkBox,
    /// Each with the pill behind its icon, which marks the one chosen.
    buttons: RefCell<Vec<(Tab, gtk::Button, gtk::Box)>>,
    current: Cell<Option<Tab>>,
}

impl PhoneTabs {
    fn new() -> PhoneTabs {
        let root: MarkBox = glib::Object::builder()
            .property("orientation", gtk::Orientation::Horizontal)
            .property("homogeneous", true)
            .property("valign", gtk::Align::End)
            .property("accessible-role", gtk::AccessibleRole::TabList)
            .build();
        root.add_css_class("phone-tabs");
        root.add_css_class("veil");
        root.set_height_request(layout::TABS_HEIGHT);
        root.set_margin_start(layout::TABS_SIDE);
        root.set_margin_end(layout::TABS_SIDE);
        root.set_margin_bottom(layout::TABS_BOTTOM);
        root.update_property(&[gtk::accessible::Property::Label(&tr("Library sections"))]);
        root.set_visible(false);
        let tabs = PhoneTabs {
            root,
            buttons: RefCell::new(Vec::new()),
            current: Cell::new(None),
        };
        tabs.fill();
        tabs
    }

    /// The tabs, in the look's order, then Settings.
    fn fill(&self) {
        while let Some(child) = self.root.first_child() {
            self.root.remove(&child);
        }
        let mut buttons = Vec::new();
        for tab in nav::tabs(&look_places()) {
            let pill = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            pill.add_css_class("tab-pill");
            pill.set_halign(gtk::Align::Center);
            let glyph = Glyph::new(tab.glyph(), 20);
            glyph.set_hexpand(true);
            pill.append(&glyph);
            let name = tab_title(tab);
            let label = gtk::Label::new(Some(&name));
            label.set_ellipsize(gtk::pango::EllipsizeMode::End);
            let column = gtk::Box::new(gtk::Orientation::Vertical, 3);
            column.set_valign(gtk::Align::Center);
            column.append(&pill);
            column.append(&label);
            let b = gtk::Button::builder()
                .child(&column)
                .accessible_role(gtk::AccessibleRole::Tab)
                .build();
            b.add_css_class("phone-tab");
            b.set_widget_name(tab.tag());
            b.update_property(&[gtk::accessible::Property::Label(&name)]);
            b.connect_clicked(move |_| show_tab(tab));
            self.root.append(&b);
            buttons.push((tab, b, pill));
        }
        *self.buttons.borrow_mut() = buttons;
    }

    fn mark(&self, current: Tab) {
        let buttons = self.buttons.borrow();
        let pill = |tab: Option<Tab>| buttons.iter().find(|(t, ..)| Some(*t) == tab).map(|(.., p)| p);
        let before = self.current.replace(Some(current));
        if let Some(to) = pill(Some(current)).filter(|_| before != Some(current)) {
            self.root.glide(Mark::Capsule, pill(before), to);
        }
        for (tab, b, _) in buttons.iter() {
            let on = *tab == current;
            if on {
                b.add_css_class("on");
            } else {
                b.remove_css_class("on");
            }
            b.update_state(&[gtk::accessible::State::Selected(Some(on))]);
        }
    }
}

pub struct Shell {
    pub window: adw::ApplicationWindow,
    /// The places, and the pages beside or under them.
    body: gtk::Box,
    pub content: adw::NavigationView,
    /// All the pages, on their way in and out.
    pages_bin: MotionBin,
    /// A page is on its way out or in by `switch_pages`, not by a swipe.
    switching: Cell<bool>,
    /// Over everything: covers on their way.
    flight: Flight,
    navigation: Navigation,
    tabs: PhoneTabs,
    /// The pages, fading out above the floating player.
    fade: FadeBin,
    pub now_playing: NowPlaying,
    /// Now Playing over the library, in its motion bin.
    now_playing_bin: MotionBin,
    now_playing_open: Cell<bool>,
    mini: miniplayer::MiniPlayer,
    mini_bin: MotionBin,
    bar: playerbar::PlayerBar,
    bar_bin: MotionBin,
    /// The player that shows, if any.
    player: Cell<Option<Chrome>>,
    phone_layout: adw::Breakpoint,
    wide: adw::Breakpoint,
    chrome: Cell<Chrome>,
    phone: Cell<bool>,
    /// The space pages leave after their last row (`layout::page_end`).
    page_end: Cell<i32>,
    pages: RefCell<HashMap<Section, adw::NavigationPage>>,
    current: Cell<Section>,
    /// The place shown before it.
    before: Cell<Option<Section>>,
    /// The library place shown last, which the Library tab returns to.
    last_library: Cell<Option<Section>>,
    /// The place Search was opened from, which Escape goes back to.
    before_search: Cell<Section>,
}

impl std::fmt::Debug for Shell {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Shell").finish_non_exhaustive()
    }
}

thread_local! {
    static SHELL: RefCell<Option<Rc<Shell>>> = const { RefCell::new(None) };
}

pub fn shell() -> Option<Rc<Shell>> {
    SHELL.with(|s| s.borrow().clone())
}

/// The layer over the window on which covers fly.
pub fn flight() -> Option<Flight> {
    shell().map(|s| s.flight.clone())
}

/// Builds and shows the main window.
pub fn build(application: &adw::Application, state: &Rc<App>) -> adw::ApplicationWindow {
    // After a restart for another language, as large as it was.
    let (width, height, maximized) = crate::ui::i18n::reopened().map_or((1200, 780, false), |place| {
        (place.width, place.height, place.maximized)
    });
    let window = adw::ApplicationWindow::builder()
        .application(application)
        .title("Jellyfesh")
        .default_width(width)
        .default_height(height)
        .maximized(maximized)
        .width_request(360)
        .height_request(480)
        .icon_name(crate::ui::APP_ID)
        .build();
    window.add_css_class("jf-window");
    window.connect_realize(crate::ui::style::meet_renderer);
    crate::ui::frametimes::install(&window);

    let navigation = Navigation::new(state.settings.borrow().navigation);

    // Content: section pages and detail pages, with the floating player
    // above (the capsule or the bar, by the window's width) and, on
    // phones, the tabs. The app moves the pages itself; swipes keep
    // libadwaita's way.
    let content = adw::NavigationView::new();
    content.add_css_class("content-pages");
    // Back is a shortcut key like the others (`ui::keys`).
    content.set_pop_on_escape(false);
    content.set_animate_transitions(false);
    let pages_bin = MotionBin::new(&content);
    let fade = FadeBin::new(&pages_bin);
    let content_area = gtk::Overlay::new();
    content_area.set_child(Some(&fade));
    content_area.set_hexpand(true);
    content_area.set_vexpand(true);
    let mini = miniplayer::build();
    let mini_bin = MotionBin::new(&mini.root);
    let bar = playerbar::build();
    let bar_bin = MotionBin::new(&bar.root);
    for bin in [&mini_bin, &bar_bin] {
        bin.set_valign(gtk::Align::End);
        bin.set_visible(false);
        content_area.add_overlay(bin);
    }
    let tabs = PhoneTabs::new();
    content_area.add_overlay(&tabs.root);

    let body = gtk::Box::new(body_orientation(navigation.layout()), 0);
    body.add_css_class("jf-body");
    body.append(&navigation.root);
    body.append(&content_area);

    // Now Playing comes in over everything; once it covers the window, the
    // rest is hidden, so nothing under it is drawn or scheduled.
    let root = gtk::Overlay::new();
    root.set_child(Some(&body));
    let now_playing = NowPlaying::new();
    let now_playing_bin = MotionBin::new(&now_playing.widget());
    now_playing_bin.set_visible(false);
    root.add_overlay(&now_playing_bin);
    let toasts = adw::ToastOverlay::new();
    toasts.set_child(Some(&root));
    // Over all of it, the covers on their way, and the opening animation while
    // it plays.
    let top = gtk::Overlay::new();
    top.set_child(Some(&toasts));
    let flight = Flight::default();
    top.add_overlay(&flight);
    top.add_overlay(&crate::ui::opening::cover());
    window.set_content(Some(&top));

    // Up to 760 px: the phone layout (the setters apply during the
    // allocation, so the window never asks for the places' width).
    let phone_layout =
        adw::Breakpoint::new(adw::BreakpointCondition::parse(&nav::phone_condition()).expect("condition"));
    phone_layout.add_setter(&navigation.root, "visible", Some(&false.to_value()));
    phone_layout.add_setter(&tabs.root, "visible", Some(&true.to_value()));
    window.add_breakpoint(phone_layout.clone());
    // From 900 px: the player bar instead of the capsule, and larger titles.
    let wide =
        adw::Breakpoint::new(adw::BreakpointCondition::parse(&layout::bar_condition()).expect("condition"));
    window.add_breakpoint(wide.clone());

    *state.window.borrow_mut() = window.downgrade();
    *state.toasts.borrow_mut() = toasts.downgrade();
    crate::ui::style::move_kept_panel_material();
    crate::ui::style::apply_panels();

    let s = Rc::new(Shell {
        window: window.clone(),
        body,
        content: content.clone(),
        pages_bin,
        switching: Cell::new(false),
        flight,
        navigation,
        tabs,
        fade,
        now_playing,
        now_playing_bin,
        now_playing_open: Cell::new(false),
        mini,
        mini_bin,
        bar,
        bar_bin,
        player: Cell::new(None),
        phone_layout,
        wide,
        chrome: Cell::new(Chrome::Mini),
        phone: Cell::new(false),
        page_end: Cell::new(layout::page_end(0, false)),
        pages: RefCell::new(HashMap::new()),
        current: Cell::new(Section::Home),
        before: Cell::new(None),
        last_library: Cell::new(None),
        before_search: Cell::new(Section::Home),
    });
    SHELL.with(|sh| *sh.borrow_mut() = Some(s.clone()));
    // Breakpoints change during allocation: apply the new chrome after it.
    window.connect_current_breakpoint_notify(|_| {
        glib::idle_add_local_once(update_chrome);
    });
    update_chrome();
    // Back focuses the card or row that opened the page (PRI-06). A page that came
    // back by another way than `go_back` (a mouse's button, a key of the toolkit's)
    // comes as any; one that a swipe has been showing is there.
    content.connect_popped(|_, popped| {
        if let Some(s) = shell()
            && !s.switching.get()
            && pages::shown_at_once()
        {
            s.pages_bin.come(motion::back(style::movement()).coming);
        }
        refocus_opener(popped);
    });

    // Open When the Window Is Closed (ADR-0026 §4): closing the window while
    // music plays hides it and leaves the mini player.
    window.connect_close_request(|w| {
        let a = app();
        if a.settings.borrow().mini_player.open_when_window_closed && a.is_playing() {
            crate::ui::miniwindow::open();
            w.set_visible(false);
            return glib::Propagation::Stop;
        }
        crate::ui::miniwindow::close();
        glib::Propagation::Proceed
    });
    actions::install(&window);
    install_window_actions(&window);
    crate::ui::keys::attach(&window, crate::ui::keys::Reach::Everything);
    track_visibility(&window);
    show_section(Section::Home);
    // With the window's first frame; the app loads under it (ADR-0047). Not when the
    // app only starts again in another language.
    if crate::ui::opening::wanted() && crate::ui::i18n::reopened().is_none() {
        crate::ui::opening::play();
    }
    window
}

fn install_window_actions(window: &adw::ApplicationWindow) {
    let add_folder = gtk::gio::SimpleAction::new("add-folder", None);
    add_folder.connect_activate(|_, _| choose_folder());
    window.add_action(&add_folder);
    let rescan = gtk::gio::SimpleAction::new("rescan", None);
    rescan.connect_activate(|_, _| {
        app().send(jf_core::Command::Rescan);
    });
    window.add_action(&rescan);
    let open = gtk::gio::SimpleAction::new("open-files", None);
    open.connect_activate(|_, _| open_files());
    window.add_action(&open);
    let section = gtk::gio::SimpleAction::new("section", Some(glib::VariantTy::STRING));
    section.connect_activate(|_, p| {
        if let Some(s) = p
            .and_then(|p| p.get::<String>())
            .and_then(|t| Section::from_tag(&t))
        {
            show_section(s);
        }
    });
    window.add_action(&section);
}

/// Asks for a music folder, adds it to the library and scans it.
pub fn choose_folder() {
    let dialog = gtk::FileDialog::builder()
        .title(tr("Add Music Folder"))
        .accept_label(tr("Add"))
        .modal(true)
        .build();
    let parent = shell().map(|s| s.window.clone());
    dialog.select_folder(parent.as_ref(), gtk::gio::Cancellable::NONE, |result| {
        if let Ok(folder) = result
            && let Some(path) = folder.path()
        {
            // AddRoot scans the folder it adds.
            let a = app();
            a.send(jf_core::Command::AddRoot { path });
            a.toast(&tr("Adding the folder to your library…"));
        }
    });
}

/// Open Files… (the sidebar's foot): plays the chosen files, through the
/// file chooser portal, without adding them to the library.
pub fn open_files() {
    let audio = gtk::FileFilter::new();
    audio.set_name(Some(&tr("Audio Files")));
    // The files Jellyfesh plays, the same in every app (the core's list).
    for extension in jf_core::audio_extensions() {
        audio.add_suffix(&extension);
    }
    let filters = gtk::gio::ListStore::new::<gtk::FileFilter>();
    filters.append(&audio);
    let dialog = gtk::FileDialog::builder()
        .title(tr("Open Files"))
        .accept_label(tr("Play"))
        .modal(true)
        .filters(&filters)
        .default_filter(&audio)
        .build();
    let parent = shell().map(|s| s.window.clone());
    dialog.open_multiple(parent.as_ref(), gtk::gio::Cancellable::NONE, |result| {
        let Ok(files) = result else { return };
        let tracks: Vec<jf_core::TrackRef> = (0..files.n_items())
            .filter_map(|i| files.item(i).and_downcast::<gtk::gio::File>())
            .filter_map(|f| f.path())
            .map(jf_core::TrackRef::File)
            .collect();
        if !tracks.is_empty() {
            app().send(jf_core::Command::PlayTracks { tracks, start: 0 });
        }
    });
}

/// Watches whether the window can be seen, so time-driven views stop while
/// it is minimised or hidden (Still mode).
fn track_visibility(window: &adw::ApplicationWindow) {
    window.connect_realize(|w| {
        if let Some(surface) = w.surface()
            && let Ok(toplevel) = surface.downcast::<gdk::Toplevel>()
        {
            let update = |t: &gdk::Toplevel| {
                let state = t.state();
                let hidden = state.contains(gdk::ToplevelState::MINIMIZED)
                    || state.contains(gdk::ToplevelState::SUSPENDED);
                if let Some(a) = try_app() {
                    a.scheduler.set_window_live(!hidden);
                }
            };
            update(&toplevel);
            toplevel.connect_state_notify(move |t| update(t));
        }
    });
    window.connect_visible_notify(|w| {
        if let Some(a) = try_app() {
            a.scheduler.set_window_live(w.is_visible());
        }
    });
    // The system's settings may have changed meanwhile, in their own window.
    window.connect_is_active_notify(|w| {
        if w.is_active() {
            style::ask_the_system();
        }
    });
}

/// Hears of the window's new sizes until it goes (`size_changes`).
#[derive(Debug)]
pub struct SizeWatch(gdk::Surface, Option<glib::SignalHandlerId>);

impl Drop for SizeWatch {
    fn drop(&mut self) {
        if let Some(id) = self.1.take() {
            self.0.disconnect(id);
        }
    }
}

/// Calls `changed` each time the window has a new size, for what counts its
/// own from it. `None` before the window is on screen.
pub fn size_changes(changed: impl Fn() + 'static) -> Option<SizeWatch> {
    let surface = shell()?.window.surface()?;
    let changed = Rc::new(changed);
    let id = surface.connect_layout(move |_, _, _| {
        // Once GTK has laid the window out.
        let changed = changed.clone();
        glib::idle_add_local_once(move || changed());
    });
    Some(SizeWatch(surface, Some(id)))
}

/// Shows which section is on screen: in the places and the phone tabs.
fn mark_current(s: &Shell) {
    let current = s.current.get();
    s.navigation.mark(current);
    s.tabs.mark(nav::tab_of(current));
}

/// The places beside the pages, or above them.
fn body_orientation(layout: jf_core::Navigation) -> gtk::Orientation {
    match layout {
        jf_core::Navigation::TopBar => gtk::Orientation::Vertical,
        jf_core::Navigation::Sidebar | jf_core::Navigation::Rail => gtk::Orientation::Horizontal,
    }
}

/// Whether the window's places are in the Top Bar now, which then has the
/// window's buttons and the search field: not in the phone layout.
pub fn top_bar_shown() -> bool {
    shell().is_some_and(|s| !s.phone.get() && s.navigation.layout() == jf_core::Navigation::TopBar)
}

/// The place shown, or the one a page was opened from.
pub fn current_section() -> Option<Section> {
    shell().map(|s| s.current.get())
}

/// The place that the one shown has taken the place of.
pub fn section_before() -> Option<Section> {
    shell().and_then(|s| s.before.get())
}

/// The Top Bar's search field, while the bar shows with one.
pub fn bar_search_field() -> Option<gtk::SearchEntry> {
    shell()
        .filter(|_| top_bar_shown())
        .and_then(|s| s.navigation.search_field())
}

/// The key for Search: the Top Bar's field takes the focus where it is, and
/// opens Search once something is typed; else Search's page opens.
pub fn open_search() {
    close_now_playing();
    if bar_search_field().is_some() {
        pages::search::focus();
    } else {
        show_section(Section::Search);
    }
}

/// Goes back from Search to the place it was opened from (Escape in the Top
/// Bar's empty field), or to the page shown when it is another one.
pub fn leave_search() {
    let Some(s) = shell() else { return };
    if s.current.get() == Section::Search {
        show_section(s.before_search.get());
    }
    if let Some(page) = s.content.visible_page() {
        page.child_focus(gtk::DirectionType::TabForward);
    }
}

/// Shows a section's page (created once, then kept).
pub fn show_section(section: Section) {
    let Some(s) = shell() else { return };
    crate::ui::frametimes::mark(&format!("section {}", section.tag()));
    let page = s
        .pages
        .borrow_mut()
        .entry(section)
        .or_insert_with(|| {
            let page = pages::section_page(section);
            // A static page of the view (ADR-0045): once built it stays in the window, unmapped
            // while another place shows, so coming back to it shows it at once. Replaced out of
            // the view, it was taken out of the window and had to be realized, styled and laid
            // out again on every visit. Unmapped, its rows' level glyph stands still.
            s.content.add(&page);
            page
        })
        .clone();
    let before = s.current.replace(section);
    s.before.set((before != section).then_some(before));
    if section == Section::Search && before != Section::Search {
        s.before_search.set(before);
    }
    if section.in_library_tab() {
        s.last_library.set(Some(section));
    }
    let m = style::movement();
    let movement = match nav::turn(&look_places(), s.phone.get(), before, section) {
        Turn::Place(side) => motion::place(m, side),
        Turn::Section(side) => motion::section(m, side),
        Turn::Back => motion::back(m),
    };
    switch_pages(&s, movement, || s.content.replace(&[page]));
    mark_current(&s);
    if section == Section::Search {
        pages::search::focus();
    }
}

/// How high a page's bars at its top are: they stay where they are while the page
/// under them comes and goes.
fn top_of(page: Option<&adw::NavigationPage>) -> f64 {
    page.and_then(|p| p.child())
        .and_downcast::<adw::ToolbarView>()
        .map_or(0.0, |view| f64::from(view.top_bar_height()))
}

/// Shows another page with `swap`: the one that was there goes and the new one
/// comes, as `movement` says.
fn switch_pages(s: &Rc<Shell>, movement: Switch, swap: impl FnOnce()) {
    switch_pages_around(s, movement, None, swap);
}

/// [`switch_pages`] with `hole`, a place of the old page that is drawn elsewhere.
fn switch_pages_around(
    s: &Rc<Shell>,
    movement: Switch,
    hole: Option<gtk::graphene::Rect>,
    swap: impl FnOnce(),
) {
    let old = s.content.visible_page();
    let name = |page: Option<&adw::NavigationPage>| {
        page.and_then(|p| p.tag())
            .map_or_else(String::new, |t| t.to_string())
    };
    let still = top_of(old.as_ref());
    s.switching.set(true);
    let from = name(old.as_ref());
    if !s.pages_bin.is_mapped() {
        swap();
        s.switching.set(false);
        return;
    }
    let bin = s.pages_bin.clone();
    bin.switch_parted(&from, || {
        swap();
        let new = s.content.visible_page();
        // The same page again: nothing comes.
        let same = new == old;
        (
            name(new.as_ref()),
            (!same).then_some(movement),
            Parted {
                still: (still, still),
                hole,
            },
        )
    });
    s.switching.set(false);
    // The new page's bars, once they have their height.
    let content = s.content.downgrade();
    bin.before_drawing(move |bin| {
        if let Some(content) = content.upgrade() {
            bin.set_still(top_of(content.visible_page().as_ref()));
        }
    });
}

/// A phone tab: its section, or for Library the library place shown last.
fn show_tab(tab: Tab) {
    let Some(s) = shell() else { return };
    let section = match tab {
        Tab::Home => Section::Home,
        Tab::Search => Section::Search,
        Tab::Sources => Section::Sources,
        Tab::Settings => Section::Settings,
        Tab::Library if s.current.get().in_library_tab() => s.current.get(),
        Tab::Library => nav::library_tab_target(s.last_library.get()),
    };
    show_section(section);
}

/// Back to the current section's own page.
pub fn pop_to_section() {
    if let Some(s) = shell() {
        let section = s.current.get();
        switch_pages(&s, motion::back(style::movement()), || {
            let _ = s.content.pop_to_tag(section.tag());
        });
    }
}

/// The card or row that opened a page, and the one after it, to focus
/// again when the page is left (PRI-06).
struct Opener {
    page: glib::WeakRef<adw::NavigationPage>,
    focus: glib::WeakRef<gtk::Widget>,
    next: Option<glib::WeakRef<gtk::Widget>>,
}

/// The cover that the card in use (`focus`) shows.
fn cover_of(focus: &gtk::Widget) -> Option<Art> {
    let card = focus
        .downcast_ref::<Card>()
        .cloned()
        .or_else(|| focus.first_child().and_downcast::<Card>())?;
    card.art()
}

/// The large cover at the top of an album's or a playlist's page.
fn cover_in(page: &gtk::Widget) -> Option<Art> {
    if page.has_css_class("hero-art") {
        return page.downcast_ref::<Art>().cloned();
    }
    let mut child = page.first_child();
    while let Some(c) = child {
        // Never down into the songs.
        if !c.is::<gtk::ListBox>()
            && !c.is::<gtk::ListView>()
            && let Some(art) = cover_in(&c)
        {
            return Some(art);
        }
        child = c.next_sibling();
    }
    None
}

thread_local! {
    static OPENERS: RefCell<Vec<Opener>> = const { RefCell::new(Vec::new()) };
}

fn push(page: adw::NavigationPage) {
    let Some(s) = shell() else { return };
    close_now_playing();
    // The card or row in use on the page underneath (a click focuses it too).
    let under = s.content.visible_page();
    let focus = gtk::prelude::GtkWindowExt::focus(&s.window)
        .filter(|f| under.as_ref().is_some_and(|u| f.is_ancestor(u)));
    // The card's cover grows into the page's own; from a row or a name the page
    // comes as a place.
    let m = style::movement();
    let large = cover_in(page.upcast_ref());
    let small = focus.as_ref().and_then(cover_of);
    let flies = motion::from_cover(m).and_then(|movement| {
        let (small, large) = (small?, large?);
        let departure = s.flight.from(&small).filter(|_| small.key() == large.key())?;
        Some((movement, departure, large))
    });
    if let Some(focus) = focus {
        let next = focus.next_sibling().map(|n| n.downgrade());
        OPENERS.with(|o| {
            let mut o = o.borrow_mut();
            o.retain(|e| e.page.upgrade().is_some());
            o.push(Opener {
                page: page.downgrade(),
                focus: focus.downgrade(),
                next,
            });
        });
    }
    let Some((movement, departure, large)) = flies else {
        switch_pages(&s, motion::place(m, motion::Side::After), || {
            s.content.push(&page)
        });
        return;
    };
    let hole = departure.square_in(&s.pages_bin, &s.flight);
    switch_pages_around(&s, movement.page, hole, || s.content.push(&page));
    // Its words and its buttons, one after another.
    pages::detail::rise(page.upcast_ref());
    let flight = s.flight.clone();
    s.pages_bin.before_drawing(move |_| {
        flight.fly(departure, &large, movement.cover);
    });
}

/// Back from a detail page to the page under it; false on a section's own page.
pub fn go_back() -> bool {
    let Some(s) = shell() else { return false };
    let Some(page) = s.content.visible_page() else {
        return false;
    };
    if s.content.previous_page(&page).is_none() {
        return false;
    }
    let m = style::movement();
    // The cover goes back to the card it came from, if that is in sight.
    let card = OPENERS.with(|o| {
        let o = o.borrow();
        let opener = o.iter().find(|e| e.page.upgrade().as_ref() == Some(&page))?;
        cover_of(&opener.focus.upgrade()?)
    });
    let flies = motion::from_cover(m).and_then(|movement| {
        let (small, large) = (card?, cover_in(page.upcast_ref())?);
        let departure = s.flight.from(&large).filter(|_| small.key() == large.key())?;
        Some((movement, departure, small))
    });
    let hole = flies
        .as_ref()
        .and_then(|(_, departure, _)| departure.square_in(&s.pages_bin, &s.flight));
    switch_pages_around(&s, motion::back(m), hole, || {
        s.content.pop();
    });
    if let Some((movement, departure, small)) = flies {
        let flight = s.flight.clone();
        s.pages_bin.before_drawing(move |bin| {
            if flight.fly(departure, &small, movement.cover) {
                bin.come_as(movement.page.coming);
            }
        });
    }
    true
}

/// Going back from a page focuses the card or row that opened it and
/// brings it into view; if it is gone, the next one; else the page's first
/// control (PRI-06). The focus ring shows as for any keyboard use.
fn refocus_opener(popped: &adw::NavigationPage) {
    let opener = OPENERS.with(|o| {
        let mut o = o.borrow_mut();
        let at = o.iter().position(|e| e.page.upgrade().as_ref() == Some(popped))?;
        Some(o.remove(at))
    });
    let Some(opener) = opener else { return };
    glib::idle_add_local_once(move || {
        let Some(page) = shell().and_then(|s| s.content.visible_page()) else {
            return;
        };
        let shown = |w: &gtk::Widget| w.is_mapped() && w.is_ancestor(&page) && w.is_focusable();
        let target = opener
            .focus
            .upgrade()
            .filter(shown)
            .or_else(|| opener.next.as_ref().and_then(|n| n.upgrade()).filter(shown));
        match target {
            Some(widget) => {
                widget.grab_focus();
            }
            None => {
                page.child_focus(gtk::DirectionType::TabForward);
            }
        }
    });
}

pub fn show_album(id: i64, known: Option<ItemData>) {
    push(pages::detail::album_page(id, known));
}

pub fn show_artist(id: i64, known: Option<ItemData>) {
    push(pages::detail::artist_page(id, known));
}

/// Opens the library artist with this name, as songs and albums carry it
/// (the core gives them no artist id): the core's search finds the artist,
/// the one with exactly that name when there is one.
pub fn show_artist_named(name: &str) {
    let name = name.to_owned();
    crate::ui::state::spawn(async move {
        let wanted = name.clone();
        let found = app().query(move |core| core.search(&wanted, 5)).await;
        if let Some(Ok(results)) = found
            && let Some(a) = results
                .artists
                .iter()
                .find(|a| a.name == name)
                .or(results.artists.first())
        {
            show_artist(a.id, Some(crate::ui::convert::artist(a)));
        }
    });
}

pub fn show_playlist(id: i64, known: Option<ItemData>) {
    push(pages::playlists::playlist_page(id, known));
}

/// A source's Discover page (its shelves; Browse is in its header).
pub fn show_discover(plugin: &str) {
    push(pages::discover::page(plugin));
}

/// Browses a source's catalogue: its root (`item` `None`, titled `title`),
/// or the page of an album, artist, playlist or folder it listed.
pub fn show_source(plugin: &str, item: Option<jf_core::SourceItem>, title: &str) {
    push(pages::sources::browse_page(plugin, item, title));
}

/// Whether the window shows the phone layout (up to 760 px wide).
pub fn is_phone() -> bool {
    shell().is_some_and(|s| s.phone.get())
}

/// The capsule under 900 px, the bar from 900 px, while something is queued;
/// the sidebar panel from 761 px, the phone tabs up to 760; pages leave room
/// for the player and the tabs under their last row.
fn update_chrome() {
    let Some(s) = shell() else { return };
    let current = s.window.current_breakpoint();
    let phone = current.as_ref() == Some(&s.phone_layout);
    let wide = current.as_ref() == Some(&s.wide);
    // The look's player: Bar (v0.0.6), Compact or Floating (ADR-0020).
    let style = try_app().map_or(jf_core::MiniPlayerStyle::Bar, |a| {
        crate::logic::look::mini_player(&a.look.borrow())
    });
    let (chrome, floating) = layout::chrome_for(style, wide);
    let clamp = &s.mini.root;
    clamp.set_maximum_size(if floating { layout::FLOATING_WIDTH } else { 560 });
    clamp.set_tightening_threshold(if floating { layout::FLOATING_WIDTH } else { 400 });
    s.mini_bin.set_halign(if floating {
        gtk::Align::End
    } else {
        gtk::Align::Fill
    });
    if floating {
        clamp.add_css_class("floating");
    } else {
        clamp.remove_css_class("floating");
    }
    s.chrome.set(chrome);
    if chrome == Chrome::Bar {
        s.window.add_css_class("wide");
    } else {
        s.window.remove_css_class("wide");
    }
    if phone {
        s.window.add_css_class("phone");
    } else {
        s.window.remove_css_class("phone");
    }
    // The player floats over the content's gutters, over the tabs on phones.
    let side = layout::gutter(phone);
    for w in [&s.mini_bin, &s.bar_bin] {
        w.set_margin_start(side);
        w.set_margin_end(side);
        w.set_margin_bottom(layout::dock_bottom(phone));
    }
    let has_current = try_app()
        .is_some_and(|a| a.now.borrow().is_some() || a.queue.borrow().current.is_some() || a.is_remote());
    show_player(&s, has_current.then_some(chrome));
    // Pages end above the floating player and tabs, so they never cover a
    // last row, and fade out just above them; their last row can scroll
    // clear of the fade.
    let room = layout::bottom_room(has_current.then_some(chrome), phone);
    s.fade.set_margin_bottom(room);
    s.fade
        .set_fades(0.0, if room > 0 { layout::PLAYER_FADE } else { 0.0 });
    crate::ui::style::place_messages(layout::message_bottom(room));
    let end = layout::page_end(room, phone);
    let end_changed = s.page_end.replace(end) != end;
    let phone_changed = s.phone.replace(phone) != phone;
    mark_top_bar(&s);
    if let Some(a) = try_app() {
        if end_changed {
            a.announce(&Change::PageEnd);
        }
        if phone_changed {
            a.announce(&Change::Layout);
        }
    }
}

/// Shows the capsule, the bar or no player. It rises from below the window's edge
/// when the first song starts and sinks there when the queue ends; a window that
/// has another width now just has the other one.
fn show_player(s: &Shell, player: Option<Chrome>) {
    let before = s.player.replace(player);
    if before == player {
        return;
    }
    let bin = |chrome| match chrome {
        Chrome::Mini => &s.mini_bin,
        Chrome::Bar => &s.bar_bin,
    };
    let movement = |chrome| {
        let height = match chrome {
            Chrome::Mini => jf_tokens::player::MINI_HEIGHT,
            Chrome::Bar => jf_tokens::player::BAR_HEIGHT,
        };
        let hidden = f64::from(height) + f64::from(bin(chrome).margin_bottom());
        motion::player(style::movement(), hidden)
    };
    match (before, player) {
        (None, Some(chrome)) => {
            bin(chrome).set_visible(true);
            bin(chrome).come(movement(chrome).coming);
        }
        (Some(chrome), None) => {
            bin(chrome).go(movement(chrome).going, |bin| bin.set_visible(false));
        }
        _ => {
            for (own, chrome) in [(&s.mini_bin, Chrome::Mini), (&s.bar_bin, Chrome::Bar)] {
                own.settle();
                own.set_visible(player == Some(chrome));
            }
        }
    }
}

/// The artwork in the player that shows.
fn player_art(s: &Shell) -> Option<Art> {
    match s.player.get()? {
        Chrome::Mini => Some(s.mini.art.clone()),
        Chrome::Bar => Some(s.bar.art.clone()),
    }
}

/// The space a scrolled page leaves after its last row, for the player and
/// the tabs on screen now (`layout::page_end`; `Change::PageEnd` says when
/// it changes).
pub fn page_end() -> i32 {
    shell().map_or_else(|| layout::page_end(0, false), |s| s.page_end.get())
}

/// Brings back the main window (the mini player's cover, and its menu's Open
/// Jellyfesh), shown again if Open When the Window Is Closed hid it.
pub fn present() {
    if let Some(s) = shell() {
        s.window.present();
    }
}

/// Opens Now Playing on `tab` (or where it was) over the window, whose pages are
/// hidden once covered: in Lively out of the player's artwork, which grows into its
/// own, while its parts rise one after another.
pub fn open_now_playing(tab: Option<NowPlayingTab>) {
    let Some(s) = shell() else { return };
    crate::ui::frametimes::mark("now-playing open");
    s.now_playing.prepare(tab);
    if s.now_playing_open.replace(true) {
        return;
    }
    let stage = motion::now_playing(style::movement());
    let departure = stage.artwork.and_then(|_| s.flight.from(&player_art(&s)?));
    s.now_playing_bin.set_visible(true);
    let body = s.body.downgrade();
    s.now_playing_bin.come_then(stage.opening, move |_| {
        if let Some(body) = body.upgrade() {
            body.set_visible(false);
        }
    });
    if let Some(drive) = stage.artwork {
        s.now_playing.rise();
        let (flight, now_playing) = (s.flight.clone(), s.now_playing.clone());
        s.now_playing_bin.before_drawing(move |_| {
            if let (Some(departure), Some(art)) = (departure, now_playing.artwork()) {
                flight.fly(departure, &art, drive);
            }
        });
    }
    s.now_playing.focus_default();
    if let Some(a) = try_app() {
        a.scheduler.refresh();
    }
}

/// Closes Now Playing: the pages show again under it at once as it goes, and its
/// artwork goes back into the player.
pub fn close_now_playing() {
    let Some(s) = shell() else { return };
    if !s.now_playing_open.replace(false) {
        return;
    }
    crate::ui::frametimes::mark("now-playing close");
    let stage = motion::now_playing(style::movement());
    let departure = stage
        .artwork
        .and_then(|_| s.flight.from(&s.now_playing.artwork()?));
    s.body.set_visible(true);
    if let (Some(drive), Some(departure)) = (stage.artwork, departure) {
        let (flight, art) = (s.flight.clone(), player_art(&s));
        // Once the pages and the player under it have their places again.
        s.now_playing_bin.before_drawing(move |_| {
            if let Some(art) = art {
                flight.fly(departure, &art, drive);
            }
        });
    }
    s.now_playing_bin.go(stage.closing, |bin| {
        bin.set_visible(false);
    });
}

pub fn now_playing_open() -> bool {
    shell().is_some_and(|s| s.now_playing_open.get())
}

/// Where the window is, on `page` (as the `show` action names it), for the
/// process that takes over from this one.
pub fn place(page: &str) -> crate::logic::language::Reopen {
    let (width, height, maximized) = shell().map_or((1200, 780, false), |s| {
        let (width, height) = s.window.default_size();
        (width, height, s.window.is_maximized())
    });
    crate::logic::language::Reopen {
        page: page.to_owned(),
        scrolled: pages::settings::scrolled() as i32,
        width,
        height,
        maximized,
    }
}

/// Opens Settings, optionally on a section (`appearance`, `playback`,
/// `library`, `sources`, `extensions`, `about`; `lyrics` is in Appearance,
/// `shortcuts` in About).
pub fn show_settings(section: Option<&str>) {
    close_now_playing();
    // Before the page shows, if it is there already: it comes with the section.
    if current_section() != Some(Section::Settings) {
        pages::settings::show(section);
    }
    show_section(Section::Settings);
    pages::settings::show(section);
}

/// Puts the places where the settings say (ADR-0050), tried or kept.
fn apply_navigation() {
    let (Some(s), Some(a)) = (shell(), try_app()) else {
        return;
    };
    let layout = a.settings.borrow().navigation;
    if s.navigation.set_layout(layout) {
        s.body.set_orientation(body_orientation(layout));
        mark_top_bar(&s);
        a.announce(&Change::Layout);
    }
}

/// Styles that differ while the Top Bar shows (the bar of tried looks).
fn mark_top_bar(s: &Shell) {
    if top_bar_shown() {
        s.window.add_css_class("with-top-bar");
    } else {
        s.window.remove_css_class("with-top-bar");
    }
}

/// Reacts to app-wide changes the window owns.
pub fn listen() {
    app().listen(|change| {
        if matches!(change, Change::NowPlaying | Change::Queue | Change::Remote) {
            update_chrome();
        }
        if let Change::Settings = change {
            crate::ui::style::apply_movement();
            crate::ui::style::apply_appearance();
            crate::ui::style::apply_glass();
            crate::ui::style::apply_theme(false);
            apply_navigation();
        }
        if let Change::Theme = change {
            crate::ui::style::apply_theme(true);
        }
        // The look applies live: its stylesheets, glass in the theme, the
        // artwork's corners, the sidebar's places and tabs and the player
        // at the bottom.
        if let Change::Look = change {
            crate::ui::style::apply_look();
            crate::ui::style::apply_theme(false);
            crate::ui::widgets::art::redraw_all();
            if let Some(s) = shell() {
                s.navigation.fill();
                s.tabs.fill();
                mark_current(&s);
            }
            update_chrome();
        }
    });
}
