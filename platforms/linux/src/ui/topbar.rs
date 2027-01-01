//! The Top Bar (docs/ui.md, "Navigation layouts"; ADR-0050): the places in a
//! floating bar along the top of a wide window, in the sidebar's glass and
//! corners. From the start: the jellyfish, the places as capsules, the search
//! field, then Open Files… and Settings, and the window's buttons where the
//! desktop's setting has them. Between them the bar moves the window.
//!
//! The field gives up width first when the bar gets narrow, then the places'
//! names fold away, all at once (`logic::nav::top_bar_fit`); an icon alone
//! has its name as a tooltip.

use std::cell::{Cell, RefCell};

use gtk::subclass::prelude::*;
use gtk::{glib, graphene, gsk, prelude::*};

use crate::logic::nav::{self, Section};
use crate::ui::i18n::tr;
use crate::ui::navigation::{look_places, title};
use crate::ui::widgets::buttons::{self, Circle};
use crate::ui::widgets::glyph::Glyph;
use crate::ui::widgets::markbox::{Mark, MarkBox};
use crate::ui::window;

/// Between the bar's groups, and between two places.
const GROUP_GAP: i32 = 12;
const PLACE_GAP: i32 = 4;

mod label {
    use super::*;

    /// A place's icon, and its name where there is room for all of it. Its
    /// least width is the icon's and its natural one has both, so the bar
    /// knows the two widths of its places whichever shows.
    #[derive(Debug, Default)]
    pub struct PlaceLabel {
        pub glyph: RefCell<Option<Glyph>>,
        pub name: gtk::Label,
        pub folded: Cell<bool>,
    }

    /// Before the icon, between it and the name, and after the name.
    const START: i32 = 4;
    const GAP: i32 = 6;
    const END: i32 = 6;

    #[glib::object_subclass]
    impl ObjectSubclass for PlaceLabel {
        const NAME: &'static str = "JfPlaceLabel";
        type Type = super::PlaceLabel;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_css_name("placelabel");
            klass.set_accessible_role(gtk::AccessibleRole::Presentation);
        }
    }

    impl ObjectImpl for PlaceLabel {
        fn dispose(&self) {
            while let Some(child) = self.obj().first_child() {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for PlaceLabel {
        fn measure(&self, orientation: gtk::Orientation, _for_size: i32) -> (i32, i32, i32, i32) {
            let glyph = self
                .glyph
                .borrow()
                .as_ref()
                .map_or(0, |g| g.measure(orientation, -1).1);
            let name = self.name.measure(orientation, -1).1;
            if orientation == gtk::Orientation::Horizontal {
                return (glyph, START + glyph + GAP + name + END, -1, -1);
            }
            let height = glyph.max(name);
            (height, height, -1, -1)
        }

        fn size_allocate(&self, width: i32, height: i32, _baseline: i32) {
            let Some(glyph) = self.glyph.borrow().clone() else {
                return;
            };
            let natural = self.measure(gtk::Orientation::Horizontal, -1).1;
            let folded = width < natural;
            self.folded.set(folded);
            self.name.set_child_visible(!folded);
            let rtl = self.obj().direction() == gtk::TextDirection::Rtl;
            let place = |child: &gtk::Widget, x: i32, w: i32| {
                let h = child.measure(gtk::Orientation::Vertical, w).1;
                let x = if rtl { width - x - w } else { x };
                let at = graphene::Point::new(x as f32, ((height - h) / 2) as f32);
                child.allocate(w, h, -1, Some(gsk::Transform::new().translate(&at)));
            };
            let icon = glyph.measure(gtk::Orientation::Horizontal, -1).1;
            let start = if folded { (width - icon) / 2 } else { START };
            place(glyph.upcast_ref(), start, icon);
            if !folded {
                place(
                    self.name.upcast_ref(),
                    start + icon + GAP,
                    width - start - icon - GAP - END,
                );
            }
        }
    }
}

glib::wrapper! {
    pub struct PlaceLabel(ObjectSubclass<label::PlaceLabel>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl PlaceLabel {
    fn new(glyph: &str, name: &str) -> PlaceLabel {
        let w: PlaceLabel = glib::Object::new();
        let icon = Glyph::new(glyph, 20);
        icon.set_parent(&w);
        w.imp().name.set_label(name);
        w.imp().name.set_parent(&w);
        *w.imp().glyph.borrow_mut() = Some(icon);
        w
    }

    /// The name does not show: its button says it as a tooltip.
    fn is_folded(&self) -> bool {
        self.imp().folded.get()
    }
}

mod row {
    use super::*;

    /// The bar's groups, from the start.
    #[derive(Debug)]
    pub struct Parts {
        pub start: gtk::WindowControls,
        pub mark: gtk::Widget,
        pub places: MarkBox,
        pub field: gtk::SearchEntry,
        pub tools: gtk::Box,
        pub end: gtk::WindowControls,
    }

    #[derive(Debug, Default)]
    pub struct TopBarRow {
        pub parts: RefCell<Option<Parts>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for TopBarRow {
        const NAME: &'static str = "JfTopBarRow";
        type Type = super::TopBarRow;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_css_name("topbarrow");
        }
    }

    impl ObjectImpl for TopBarRow {
        fn dispose(&self) {
            self.parts.borrow_mut().take();
            while let Some(child) = self.obj().first_child() {
                child.unparent();
            }
        }
    }

    impl Parts {
        /// The room everything but the places and the field takes, with the
        /// spaces between them all.
        fn fixed(&self) -> i32 {
            let width = |w: &gtk::Widget| w.measure(gtk::Orientation::Horizontal, -1).1;
            let controls = |c: &gtk::WindowControls| {
                if c.is_empty() {
                    0
                } else {
                    width(c.upcast_ref()) + GROUP_GAP
                }
            };
            let field = if self.field.is_visible() { GROUP_GAP } else { 0 };
            controls(&self.start)
                + width(&self.mark)
                + GROUP_GAP
                + field
                + GROUP_GAP
                + width(self.tools.upcast_ref())
                + controls(&self.end)
        }

        /// The places' widths as icons alone and with their names.
        fn places(&self) -> (i32, i32) {
            let (folded, named, _, _) = self.places.measure(gtk::Orientation::Horizontal, -1);
            (folded, named)
        }
    }

    impl WidgetImpl for TopBarRow {
        fn measure(&self, orientation: gtk::Orientation, _for_size: i32) -> (i32, i32, i32, i32) {
            let parts = self.parts.borrow();
            let Some(p) = parts.as_ref() else {
                return (0, 0, -1, -1);
            };
            if orientation == gtk::Orientation::Horizontal {
                let (folded, named) = p.places();
                let (least, most) = if p.field.is_visible() {
                    (nav::SEARCH_FIELD_LEAST, nav::SEARCH_FIELD_MAX)
                } else {
                    (0, 0)
                };
                let fixed = p.fixed();
                return (fixed + folded + least, fixed + named + most, -1, -1);
            }
            let height = [
                p.places.upcast_ref::<gtk::Widget>(),
                p.field.upcast_ref(),
                &p.mark,
            ]
            .iter()
            .map(|w| w.measure(orientation, -1).1)
            .max()
            .unwrap_or(0);
            (height, height, -1, -1)
        }

        fn size_allocate(&self, width: i32, height: i32, _baseline: i32) {
            let parts = self.parts.borrow();
            let Some(p) = parts.as_ref() else { return };
            let search = p.field.is_visible();
            let (folded, named) = p.places();
            let fit = nav::top_bar_fit(width - p.fixed(), named, folded, search);
            let rtl = self.obj().direction() == gtk::TextDirection::Rtl;
            let place = |child: &gtk::Widget, x: i32, w: i32| {
                let (least, natural, _, _) = child.measure(gtk::Orientation::Vertical, w);
                let h = natural.min(height).max(least);
                let x = if rtl { width - x - w } else { x };
                let at = graphene::Point::new(x as f32, ((height - h) / 2) as f32);
                child.allocate(w, h, -1, Some(gsk::Transform::new().translate(&at)));
            };
            let natural = |w: &gtk::Widget| w.measure(gtk::Orientation::Horizontal, -1).1;
            // The desktop's setting may leave either side without buttons.
            p.start.set_child_visible(!p.start.is_empty());
            p.end.set_child_visible(!p.end.is_empty());
            // From the start: the window's buttons, the mark and the places.
            let mut x = 0;
            if !p.start.is_empty() {
                let w = natural(p.start.upcast_ref());
                place(p.start.upcast_ref(), x, w);
                x += w + GROUP_GAP;
            }
            let mark = natural(&p.mark);
            place(&p.mark, x, mark);
            x += mark + GROUP_GAP;
            place(p.places.upcast_ref(), x, if fit.names { named } else { folded });
            // From the end: the window's buttons, the tools and the field.
            let mut end = width;
            if !p.end.is_empty() {
                let w = natural(p.end.upcast_ref());
                place(p.end.upcast_ref(), end - w, w);
                end -= w + GROUP_GAP;
            }
            let tools = natural(p.tools.upcast_ref());
            place(p.tools.upcast_ref(), end - tools, tools);
            end -= tools + GROUP_GAP;
            if search {
                place(p.field.upcast_ref(), end - fit.search, fit.search);
            }
        }
    }
}

glib::wrapper! {
    pub struct TopBarRow(ObjectSubclass<row::TopBarRow>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

/// The bar, and what in it follows the page shown.
#[derive(Debug)]
pub struct TopBar {
    pub root: gtk::WindowHandle,
    /// Stands for Search: `pages::search` listens to it.
    pub field: gtk::SearchEntry,
    places: MarkBox,
    buttons: RefCell<Vec<(Section, gtk::Button)>>,
    settings: gtk::Button,
    /// The place shown last.
    current: Cell<Option<Section>>,
}

impl TopBar {
    pub fn new() -> TopBar {
        let mark = gtk::Image::from_icon_name(crate::ui::APP_ID);
        mark.set_pixel_size(32);
        mark.add_css_class("brand-icon");
        let places: MarkBox = glib::Object::builder()
            .property("orientation", gtk::Orientation::Horizontal)
            .property("spacing", PLACE_GAP)
            .property("accessible-role", gtk::AccessibleRole::TabList)
            .build();
        places.update_property(&[gtk::accessible::Property::Label(&tr("Library sections"))]);
        // As narrow as the bar needs it; the bar gives it its width.
        let field = gtk::SearchEntry::builder()
            .placeholder_text(tr("Songs, albums and artists"))
            .search_delay(0)
            .width_request(0)
            .build();
        field.set_width_chars(1);
        field.update_property(&[gtk::accessible::Property::Label(&tr("Search"))]);
        let open = buttons::icon(Circle::Page, "file", &tr("Open Files…"));
        open.connect_clicked(|_| window::open_files());
        let settings = buttons::icon(Circle::Page, Section::Settings.glyph(), &title(Section::Settings));
        settings.connect_clicked(|_| window::show_settings(None));
        let tools = gtk::Box::new(gtk::Orientation::Horizontal, PLACE_GAP);
        tools.append(&open);
        tools.append(&settings);
        let start = gtk::WindowControls::new(gtk::PackType::Start);
        let end = gtk::WindowControls::new(gtk::PackType::End);
        let row: TopBarRow = glib::Object::new();
        for part in [
            start.upcast_ref::<gtk::Widget>(),
            mark.upcast_ref(),
            places.upcast_ref(),
            field.upcast_ref(),
            tools.upcast_ref(),
            end.upcast_ref(),
        ] {
            part.set_parent(&row);
        }
        // The desktop's setting may move the window's buttons.
        for controls in [&start, &end] {
            let row = row.downgrade();
            controls.connect_empty_notify(move |_| {
                if let Some(row) = row.upgrade() {
                    row.queue_resize();
                }
            });
        }
        *row.imp().parts.borrow_mut() = Some(row::Parts {
            start,
            mark: mark.upcast(),
            places: places.clone(),
            field: field.clone(),
            tools,
            end,
        });
        let root = gtk::WindowHandle::new();
        root.add_css_class("nav-bar");
        root.set_child(Some(&row));
        let bar = TopBar {
            root,
            field,
            places,
            buttons: RefCell::new(Vec::new()),
            settings,
            current: Cell::new(None),
        };
        bar.fill();
        bar
    }

    /// The places, in the look's order, and the field while the look keeps
    /// Search.
    pub fn fill(&self) {
        while let Some(child) = self.places.first_child() {
            self.places.remove(&child);
        }
        let look = look_places();
        self.field.set_visible(nav::has_search_field(&look));
        let mut made = Vec::new();
        for section in nav::top_bar(&look) {
            let name = title(section);
            let label = PlaceLabel::new(section.glyph(), &name);
            let button = gtk::Button::builder()
                .child(&label)
                .accessible_role(gtk::AccessibleRole::Tab)
                .has_tooltip(true)
                .build();
            button.add_css_class("nav-capsule");
            button.update_property(&[gtk::accessible::Property::Label(&name)]);
            let label = label.downgrade();
            button.connect_query_tooltip(move |_, _, _, _, tooltip| {
                tooltip.set_text(Some(&name));
                label.upgrade().is_some_and(|l| l.is_folded())
            });
            button.connect_clicked(move |_| {
                window::close_now_playing();
                window::show_section(section);
            });
            self.places.append(&button);
            made.push((section, button));
        }
        *self.buttons.borrow_mut() = made;
    }

    /// Marks the place shown: its capsule, or Settings' own button.
    pub fn mark(&self, current: Section) {
        let buttons = self.buttons.borrow();
        let button = |section: Option<Section>| {
            let found = buttons.iter().find(|(s, _)| Some(*s) == section);
            found.map(|(_, button)| button)
        };
        let before = self.current.replace(Some(current));
        if let (Some(from), Some(to)) = (button(before), button(Some(current)))
            && before != Some(current)
        {
            self.places.glide(Mark::Capsule, Some(from), to);
        }
        let places = buttons
            .iter()
            .map(|(section, button)| (*section, button, "current"));
        for (section, button, class) in places.chain([(Section::Settings, &self.settings, "on")]) {
            let on = section == current;
            if on {
                button.add_css_class(class);
            } else {
                button.remove_css_class(class);
            }
            if section != Section::Settings {
                button.update_state(&[gtk::accessible::State::Selected(Some(on))]);
            }
        }
    }
}
