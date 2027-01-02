//! One line of words that a long list has by the hundred: a song's title, its names,
//! its length.
//!
//! A label asks for its room again whenever its words change, and every widget around
//! it with it, up to the window. This keeps the room its row gives it: other words are
//! only drawn again, and they are shaped when somebody sees them. The line is as high
//! as its font says, whatever script the words are in, so a list's lines stand on the
//! same level from row to row.
//!
//! Names in the words can open a page: the one under the pointer is underlined, and a
//! click on it is its own ([`TextCell::open_names`]).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk::subclass::prelude::*;
use gtk::{glib, graphene, pango, prelude::*};

use crate::logic::rows::Words;
use crate::ui::style;

/// Where the words stand in the room they have.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Place {
    #[default]
    Start,
    Middle,
    End,
}

mod imp {
    use super::*;

    #[derive(Debug, Default)]
    pub struct TextCell {
        pub words: RefCell<Words>,
        pub place: Cell<Place>,
        /// A line's height in shares of its font's.
        pub line_height: Cell<f32>,
        /// Figures of one width, which line up from row to row.
        pub figures: Cell<bool>,
        /// The words as they are drawn.
        pub shaped: RefCell<Option<pango::Layout>>,
        /// How high a line is, in px, and where its letters stand, in Pango's units.
        pub line: Cell<Option<(i32, i32)>>,
        /// The name the pointer is over.
        pub over: Cell<Option<usize>>,
        /// Its names take the pointer.
        pub opens: Cell<bool>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for TextCell {
        const NAME: &'static str = "JfTextCell";
        type Type = super::TextCell;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_css_name("textcell");
            // The row says what all its cells say, as its own name.
            klass.set_accessible_role(gtk::AccessibleRole::Presentation);
        }
    }

    impl ObjectImpl for TextCell {}

    impl WidgetImpl for TextCell {
        /// The height of a line, and no width of its own. GTK keeps the answer, and
        /// asks again when the font is another.
        fn measure(&self, orientation: gtk::Orientation, _for_size: i32) -> (i32, i32, i32, i32) {
            if orientation == gtk::Orientation::Horizontal {
                return (0, 0, -1, -1);
            }
            self.shaped.take();
            self.line.set(None);
            let (height, _) = self.line();
            (height, height, -1, -1)
        }

        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let widget = self.obj();
            let (width, height) = (widget.width(), widget.height());
            if width <= 0 || self.words.borrow().text.is_empty() {
                return;
            }
            let layout = self.shaped(width * pango::SCALE);
            let (x, y) = self.origin(&layout, width, height);
            snapshot.save();
            snapshot.translate(&graphene::Point::new(x, y));
            snapshot.append_layout(&layout, &widget.color());
            snapshot.restore();
        }
    }

    impl TextCell {
        fn line(&self) -> (i32, i32) {
            if let Some(line) = self.line.get() {
                return line;
            }
            let probe = self.obj().create_pango_layout(Some("x"));
            let attributes = pango::AttrList::new();
            attributes.insert(pango::AttrFloat::new_line_height(f64::from(
                self.line_height.get(),
            )));
            probe.set_attributes(Some(&attributes));
            let line = (probe.pixel_size().1, probe.baseline());
            self.line.set(Some(line));
            line
        }

        /// The words shaped, and cut where they are wider than `width` (-1: uncut), in
        /// Pango's units.
        pub(super) fn shaped(&self, width: i32) -> pango::Layout {
            if let Some(layout) = self.shaped.borrow().as_ref() {
                layout.set_width(width);
                return layout.clone();
            }
            let layout = self.obj().create_pango_layout(Some(&self.words.borrow().text));
            layout.set_single_paragraph_mode(true);
            layout.set_ellipsize(pango::EllipsizeMode::End);
            layout.set_width(width);
            self.dress(&layout);
            *self.shaped.borrow_mut() = Some(layout.clone());
            layout
        }

        /// The figures, and the line under the name the pointer is over.
        pub(super) fn dress(&self, layout: &pango::Layout) {
            let attributes = pango::AttrList::new();
            if self.figures.get() {
                attributes.insert(pango::AttrFontFeatures::new("tnum"));
            }
            let words = self.words.borrow();
            if let Some((range, _)) = self.over.get().and_then(|over| words.names.get(over)) {
                let ink = style::style().rgba("ink.ink-90");
                let part = |share: f32| (share * f32::from(u16::MAX)) as u16;
                let mut over = [
                    pango::Attribute::from(pango::AttrInt::new_underline(pango::Underline::Single)),
                    pango::AttrColor::new_foreground(part(ink.red()), part(ink.green()), part(ink.blue()))
                        .into(),
                ];
                for attribute in &mut over {
                    attribute.set_start_index(range.start as u32);
                    attribute.set_end_index(range.end as u32);
                }
                over.into_iter()
                    .for_each(|attribute| attributes.insert(attribute));
            }
            layout.set_attributes(Some(&attributes));
        }

        /// Where the layout is drawn in `width` by `height` px: its letters stand on the
        /// line of the cell's own font.
        pub(super) fn origin(&self, layout: &pango::Layout, width: i32, height: i32) -> (f32, f32) {
            let (_, logical) = layout.pixel_extents();
            let free = width - logical.width();
            let rtl = self.obj().direction() == gtk::TextDirection::Rtl;
            let x = match self.place.get() {
                Place::Middle => free / 2,
                Place::Start if rtl => free,
                Place::End if !rtl => free,
                _ => 0,
            };
            let (line, baseline) = self.line();
            let fall = (baseline - layout.baseline()) as f32 / pango::SCALE as f32;
            ((x - logical.x()) as f32, ((height - line) / 2) as f32 + fall)
        }
    }
}

glib::wrapper! {
    /// One line of words in its CSS class's font and colour.
    pub struct TextCell(ObjectSubclass<imp::TextCell>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl TextCell {
    /// A cell of the CSS class `class`, whose lines are `line_height` of its font's (the
    /// type roles of the tokens have both).
    pub fn new(class: &str, line_height: f32) -> TextCell {
        let cell: TextCell = glib::Object::new();
        cell.imp().line_height.set(line_height);
        cell.add_css_class(class);
        cell
    }

    pub fn placed(self, place: Place) -> TextCell {
        self.imp().place.set(place);
        self
    }

    pub fn with_figures(self) -> TextCell {
        self.imp().figures.set(true);
        self
    }

    pub fn set_text(&self, text: &str) {
        let imp = self.imp();
        let same = {
            let words = imp.words.borrow();
            words.text == text && words.names.is_empty()
        };
        if !same {
            self.set_words(Words::plain(text));
        }
    }

    /// Shows `words`; drawn again only if they are others.
    pub fn set_words(&self, words: Words) {
        let imp = self.imp();
        if *imp.words.borrow() == words {
            return;
        }
        *imp.words.borrow_mut() = words;
        imp.shaped.take();
        if imp.over.take().is_some() {
            self.set_cursor(None);
        }
        self.queue_draw();
    }

    /// How wide its words are uncut, in px.
    pub fn natural(&self) -> i32 {
        if self.imp().words.borrow().text.is_empty() {
            return 0;
        }
        self.imp().shaped(-1).pixel_size().0
    }

    /// The name at a point of the cell.
    fn name_at(&self, x: f64, y: f64) -> Option<usize> {
        let imp = self.imp();
        if imp.words.borrow().names.is_empty() {
            return None;
        }
        let layout = imp.shaped(self.width() * pango::SCALE);
        let (left, top) = imp.origin(&layout, self.width(), self.height());
        let units = |px: f64| (px * f64::from(pango::SCALE)) as i32;
        let (inside, at, _) = layout.xy_to_index(units(x - f64::from(left)), units(y - f64::from(top)));
        let at = usize::try_from(at).ok().filter(|_| inside)?;
        imp.words.borrow().name_at(at)
    }

    /// Shows which name the pointer is over.
    fn point(&self, over: Option<usize>) {
        let imp = self.imp();
        if imp.over.replace(over) == over {
            return;
        }
        if let Some(layout) = imp.shaped.borrow().as_ref() {
            imp.dress(layout);
        }
        self.set_cursor_from_name(over.map(|_| "pointer"));
        self.queue_draw();
    }

    /// Lets its names take the pointer: a click on one calls `open` with the key of its
    /// page, and is no click on the row. A finger's tap is the row's.
    pub fn open_names(&self, open: impl Fn(&'static str) + 'static) {
        if self.imp().opens.replace(true) {
            return;
        }
        let motion = gtk::EventControllerMotion::new();
        motion.connect_motion(glib::clone!(
            #[weak(rename_to = cell)]
            self,
            move |_, x, y| cell.point(cell.name_at(x, y))
        ));
        motion.connect_leave(glib::clone!(
            #[weak(rename_to = cell)]
            self,
            move |_| cell.point(None)
        ));
        self.add_controller(motion);
        let click = gtk::GestureClick::builder()
            .button(gtk::gdk::BUTTON_PRIMARY)
            .build();
        let pressed: Rc<Cell<Option<usize>>> = Rc::default();
        click.connect_pressed(glib::clone!(
            #[weak(rename_to = cell)]
            self,
            #[strong]
            pressed,
            move |click, _, x, y| {
                let touch = click
                    .current_event_device()
                    .is_some_and(|d| d.source() == gtk::gdk::InputSource::Touchscreen);
                let name = cell.name_at(x, y).filter(|_| !touch);
                pressed.set(name);
                if name.is_some() {
                    click.set_state(gtk::EventSequenceState::Claimed);
                }
            }
        ));
        click.connect_released(glib::clone!(
            #[weak(rename_to = cell)]
            self,
            move |_, _, x, y| {
                let Some(name) = pressed.take().filter(|name| cell.name_at(x, y) == Some(*name)) else {
                    return;
                };
                let key = cell.imp().words.borrow().names.get(name).map(|(_, key)| *key);
                if let Some(key) = key {
                    open(key);
                }
            }
        ));
        self.add_controller(click);
    }
}
