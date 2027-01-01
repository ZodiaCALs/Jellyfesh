//! Where the places are in a wide window (docs/ui.md, "Navigation" and
//! "Navigation layouts"; ADR-0023, ADR-0050): the floating sidebar panel, the
//! Top Bar or the Icon Rail, as Settings › Appearance › Layout › Navigation
//! says. The three are views of the same places in the same order
//! (`logic::nav`). In windows up to 760 px the phone tabs take their place.

use std::cell::{Cell, RefCell};

use adw::prelude::*;
use gtk::glib;
use jf_core::Navigation as Layout;

use crate::logic::nav::{self, Section};
use crate::ui::i18n::{tr, trc};
use crate::ui::state::try_app;
use crate::ui::topbar::TopBar;
use crate::ui::widgets::glyph::Glyph;
use crate::ui::widgets::markbox::{Mark, MarkBox};
use crate::ui::window;

/// The sidebar panel's width: the web's 248 px column less its 12 px margin.
const SIDEBAR_WIDTH: i32 = 236;
/// The rail's: targets of 44 px and the panel's 12 px at each side.
const RAIL_WIDTH: i32 = 68;

/// A section's name, as the sidebar and the phone tabs show it.
pub fn title(section: Section) -> String {
    match section {
        Section::Home => trc("sidebar", "Home"),
        Section::ForYou => trc("sidebar", "For You"),
        Section::Albums => trc("sidebar", "Albums"),
        Section::Artists => trc("sidebar", "Artists"),
        Section::Songs => trc("sidebar", "Songs"),
        Section::Playlists => trc("sidebar", "Playlists"),
        Section::Favourites => trc("sidebar", "Favourites"),
        Section::Downloads => trc("sidebar", "Downloads"),
        Section::Search => trc("sidebar", "Search"),
        Section::Sources => trc("sidebar", "Sources"),
        Section::Settings => trc("sidebar", "Settings"),
    }
}

/// The look's places (ADR-0020), from the core: all eight while it is not
/// customized.
pub fn look_places() -> Vec<jf_core::Place> {
    try_app().map_or_else(
        || crate::logic::look::sidebar(&jf_core::LookSnapshot::defaults(0)),
        |a| crate::logic::look::sidebar(&a.look.borrow()),
    )
}

/// A row of the panel: its glyph and name, or in the rail the glyph alone,
/// with the name as its tooltip.
fn nav_row(tag: &str, glyph: &str, label: &str, rail: bool) -> gtk::ListBoxRow {
    let b = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let glyph = Glyph::new(glyph, 20);
    b.append(&glyph);
    let row = gtk::ListBoxRow::builder().child(&b).build();
    if rail {
        glyph.set_hexpand(true);
        row.set_tooltip_text(Some(label));
    } else {
        let text = gtk::Label::new(Some(label));
        text.set_xalign(0.0);
        text.set_ellipsize(gtk::pango::EllipsizeMode::End);
        b.append(&text);
    }
    row.add_css_class("nav-item");
    row.set_widget_name(tag);
    row.update_property(&[gtk::accessible::Property::Label(label)]);
    row
}

/// A separator wherever Search or Sources follows a library place (docs/ui.md,
/// "Navigation").
fn separate_places(row: &gtk::ListBoxRow, before: Option<&gtk::ListBoxRow>) {
    let library = |r: &gtk::ListBoxRow| Section::from_tag(&r.widget_name()).map(Section::is_library);
    let separated = library(row) == Some(false) && before.is_some_and(|b| library(b) == Some(true));
    if !separated {
        row.set_header(None::<&gtk::Widget>);
    } else if row.header().is_none() {
        let sep = gtk::Separator::new(gtk::Orientation::Horizontal);
        sep.add_css_class("nav-gap");
        row.set_header(Some(&sep));
    }
}

/// The floating panel at the side: the wordmark (which moves the window, as
/// a title bar does), the places, and Open Files… and Settings at its foot;
/// as the rail, the same with icons alone.
#[derive(Debug)]
struct Panel {
    root: MarkBox,
    places: gtk::ListBox,
    foot: gtk::ListBox,
    rail: bool,
    /// The row of the place shown.
    chosen: RefCell<Option<glib::WeakRef<gtk::ListBoxRow>>>,
}

impl Panel {
    fn new(rail: bool) -> Panel {
        let icon = gtk::Image::from_icon_name(crate::ui::APP_ID);
        icon.set_pixel_size(32);
        icon.add_css_class("brand-icon");
        let brand = gtk::Box::new(gtk::Orientation::Horizontal, 11);
        brand.add_css_class("brand");
        brand.append(&icon);
        if rail {
            brand.set_halign(gtk::Align::Center);
        } else {
            let name = gtk::Label::new(Some("Jellyfesh"));
            name.add_css_class("brand-name");
            brand.append(&name);
        }
        let handle = gtk::WindowHandle::new();
        handle.set_child(Some(&brand));

        let places = gtk::ListBox::new();
        places.add_css_class("navigation-sidebar");
        places.add_css_class("nav-places");
        places.set_selection_mode(gtk::SelectionMode::None);
        places.update_property(&[gtk::accessible::Property::Label(&tr("Library sections"))]);
        places.set_header_func(separate_places);
        places.connect_row_activated(|_, row| {
            if let Some(section) = Section::from_tag(&row.widget_name()) {
                window::close_now_playing();
                window::show_section(section);
            }
        });
        let scroll = gtk::ScrolledWindow::builder()
            .child(&places)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .build();
        scroll.add_css_class("nav-scroll");

        let foot = gtk::ListBox::new();
        foot.add_css_class("navigation-sidebar");
        foot.add_css_class("nav-foot");
        foot.set_selection_mode(gtk::SelectionMode::None);
        foot.append(&nav_row("open-files", "file", &tr("Open Files…"), rail));
        foot.append(&nav_row(
            Section::Settings.tag(),
            Section::Settings.glyph(),
            &title(Section::Settings),
            rail,
        ));
        foot.connect_row_activated(|_, row| {
            if row.widget_name() == "open-files" {
                window::open_files();
            } else {
                window::show_settings(None);
            }
        });

        let root = MarkBox::new(gtk::Orientation::Vertical, 0);
        root.add_css_class("sidebar-panel");
        if rail {
            root.add_css_class("rail");
        }
        root.set_size_request(if rail { RAIL_WIDTH } else { SIDEBAR_WIDTH }, -1);
        root.append(&handle);
        root.append(&scroll);
        root.append(&foot);
        let panel = Panel {
            root,
            places,
            foot,
            rail,
            chosen: RefCell::default(),
        };
        panel.fill();
        panel
    }

    /// The places, in the look's order (the header function puts a separator
    /// before Search and Sources).
    fn fill(&self) {
        while let Some(row) = self.places.row_at_index(0) {
            self.places.remove(&row);
        }
        for (section, _) in nav::sidebar(&look_places()) {
            self.places.append(&nav_row(
                section.tag(),
                section.glyph(),
                &title(section),
                self.rail,
            ));
        }
        self.places.invalidate_headers();
    }

    fn mark(&self, current: Section) {
        for list in [&self.places, &self.foot] {
            let mut i = 0;
            while let Some(row) = list.row_at_index(i) {
                let on = row.widget_name() == current.tag();
                if on {
                    let before = self
                        .chosen
                        .replace(Some(row.downgrade()))
                        .and_then(|r| r.upgrade());
                    if before.as_ref() != Some(&row) {
                        self.root.glide(Mark::Place, before.as_ref(), &row);
                    }
                    row.add_css_class("current");
                } else {
                    row.remove_css_class("current");
                }
                row.update_state(&[gtk::accessible::State::Selected(Some(on))]);
                i += 1;
            }
        }
    }
}

#[derive(Debug)]
enum View {
    Panel(Panel),
    Bar(TopBar),
}

/// The places' view, in the bin the window keeps for it.
#[derive(Debug)]
pub struct Navigation {
    /// The phone layout hides it, and shows its tabs.
    pub root: adw::Bin,
    layout: Cell<Layout>,
    view: RefCell<View>,
    current: Cell<Section>,
}

impl Navigation {
    pub fn new(layout: Layout) -> Navigation {
        let root = adw::Bin::new();
        let view = make(layout, &root);
        Navigation {
            root,
            layout: Cell::new(layout),
            view: RefCell::new(view),
            current: Cell::new(Section::Home),
        }
    }

    pub fn layout(&self) -> Layout {
        self.layout.get()
    }

    /// Shows the places in `layout`; true when they were elsewhere.
    pub fn set_layout(&self, layout: Layout) -> bool {
        if self.layout.replace(layout) == layout {
            return false;
        }
        let view = make(layout, &self.root);
        *self.view.borrow_mut() = view;
        self.mark(self.current.get());
        true
    }

    /// Puts the look's places in again.
    pub fn fill(&self) {
        match &*self.view.borrow() {
            View::Panel(panel) => panel.fill(),
            View::Bar(bar) => bar.fill(),
        }
        self.mark(self.current.get());
    }

    /// Marks the place shown.
    pub fn mark(&self, current: Section) {
        self.current.set(current);
        match &*self.view.borrow() {
            View::Panel(panel) => panel.mark(current),
            View::Bar(bar) => bar.mark(current),
        }
    }

    /// The Top Bar's search field, while it has one.
    pub fn search_field(&self) -> Option<gtk::SearchEntry> {
        match &*self.view.borrow() {
            View::Bar(bar) if bar.field.is_visible() => Some(bar.field.clone()),
            _ => None,
        }
    }
}

/// Makes the view of `layout` and puts it in `root`.
fn make(layout: Layout, root: &adw::Bin) -> View {
    match layout {
        Layout::TopBar => {
            let bar = TopBar::new();
            crate::ui::pages::search::attach(&bar.field);
            root.set_child(Some(&bar.root));
            View::Bar(bar)
        }
        Layout::Sidebar | Layout::Rail => {
            let panel = Panel::new(layout == Layout::Rail);
            root.set_child(Some(&panel.root));
            View::Panel(panel)
        }
    }
}
