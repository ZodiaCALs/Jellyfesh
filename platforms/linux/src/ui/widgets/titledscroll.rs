//! A large page title over a list or grid that scrolls with it
//! (design-controls.md, "Large titles"), without giving up the list's
//! recycling. GTK 4.14's grid view has no header, and a list in a plain box
//! would build every row; so this widget is itself scrollable: it puts the
//! title above its scrollable child and maps the scrolled window's
//! adjustment onto the child's own, which starts once the title has
//! scrolled away. Every scroll step only moves the two by transform. After
//! the child's last row (and the footer, if any) it can leave an end space,
//! as a page's end does.

use std::cell::{Cell, RefCell};
use std::sync::OnceLock;

use gtk::subclass::prelude::*;
use gtk::{glib, graphene, gsk, prelude::*};

mod imp {
    use super::*;

    #[derive(Debug)]
    pub struct TitledScroll {
        pub title: RefCell<Option<gtk::Widget>>,
        pub child: RefCell<Option<gtk::Widget>>,
        /// Below the child's last row, scrolling in once the child has
        /// scrolled to its end (the sources' sections on Albums and
        /// Artists).
        pub footer: RefCell<Option<gtk::Widget>>,
        /// Empty space after the last row and the footer (px).
        pub end_space: Cell<i32>,
        /// The widest the title, the child and the footer get (px), at the
        /// start of a wider window; 0: as wide as it is.
        pub max_width: Cell<i32>,
        /// The scrolled window's vertical adjustment, and the child's own.
        pub outer: RefCell<Option<gtk::Adjustment>>,
        pub outer_handler: RefCell<Option<glib::SignalHandlerId>>,
        pub inner: gtk::Adjustment,
        pub hadjustment: RefCell<Option<gtk::Adjustment>>,
        pub hpolicy: Cell<gtk::ScrollablePolicy>,
        pub vpolicy: Cell<gtk::ScrollablePolicy>,
        pub title_height: Cell<f64>,
        /// Set while this widget changes an adjustment itself.
        pub guard: Cell<bool>,
    }

    impl Default for TitledScroll {
        fn default() -> Self {
            TitledScroll {
                title: RefCell::new(None),
                child: RefCell::new(None),
                footer: RefCell::new(None),
                end_space: Cell::new(0),
                max_width: Cell::new(0),
                outer: RefCell::new(None),
                outer_handler: RefCell::new(None),
                inner: gtk::Adjustment::new(0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
                hadjustment: RefCell::new(None),
                hpolicy: Cell::new(gtk::ScrollablePolicy::Minimum),
                vpolicy: Cell::new(gtk::ScrollablePolicy::Minimum),
                title_height: Cell::new(0.0),
                guard: Cell::new(false),
            }
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for TitledScroll {
        const NAME: &'static str = "JfTitledScroll";
        type Type = super::TitledScroll;
        type ParentType = gtk::Widget;
        type Interfaces = (gtk::Scrollable,);

        fn class_init(klass: &mut Self::Class) {
            klass.set_css_name("titledscroll");
        }
    }

    impl ObjectImpl for TitledScroll {
        fn properties() -> &'static [glib::ParamSpec] {
            static PROPS: OnceLock<Vec<glib::ParamSpec>> = OnceLock::new();
            PROPS.get_or_init(|| {
                vec![
                    glib::ParamSpecOverride::for_interface::<gtk::Scrollable>("hadjustment"),
                    glib::ParamSpecOverride::for_interface::<gtk::Scrollable>("vadjustment"),
                    glib::ParamSpecOverride::for_interface::<gtk::Scrollable>("hscroll-policy"),
                    glib::ParamSpecOverride::for_interface::<gtk::Scrollable>("vscroll-policy"),
                ]
            })
        }

        fn set_property(&self, _id: usize, value: &glib::Value, pspec: &glib::ParamSpec) {
            match pspec.name() {
                "hadjustment" => {
                    let adj = value.get::<Option<gtk::Adjustment>>().ok().flatten();
                    if let Some(child) = self
                        .child
                        .borrow()
                        .as_ref()
                        .and_then(|c| c.dynamic_cast_ref::<gtk::Scrollable>())
                    {
                        child.set_hadjustment(adj.as_ref());
                    }
                    *self.hadjustment.borrow_mut() = adj;
                }
                "vadjustment" => {
                    let adj = value.get::<Option<gtk::Adjustment>>().ok().flatten();
                    self.obj().set_outer(adj);
                }
                "hscroll-policy" => {
                    if let Ok(p) = value.get() {
                        self.hpolicy.set(p);
                    }
                }
                "vscroll-policy" => {
                    if let Ok(p) = value.get() {
                        self.vpolicy.set(p);
                    }
                }
                _ => {}
            }
        }

        fn property(&self, _id: usize, pspec: &glib::ParamSpec) -> glib::Value {
            match pspec.name() {
                "hadjustment" => self.hadjustment.borrow().to_value(),
                "vadjustment" => self.outer.borrow().to_value(),
                "hscroll-policy" => self.hpolicy.get().to_value(),
                _ => self.vpolicy.get().to_value(),
            }
        }

        fn dispose(&self) {
            if let (Some(adj), Some(id)) = (
                self.outer.borrow_mut().take(),
                self.outer_handler.borrow_mut().take(),
            ) {
                adj.disconnect(id);
            }
            if let Some(t) = self.title.borrow_mut().take() {
                t.unparent();
            }
            if let Some(c) = self.child.borrow_mut().take() {
                c.unparent();
            }
            if let Some(f) = self.footer.borrow_mut().take() {
                f.unparent();
            }
        }
    }

    impl WidgetImpl for TitledScroll {
        fn request_mode(&self) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::HeightForWidth
        }

        /// What the title and the footer ask for. The child takes the width and the
        /// height it gets: asking it would have every row in sight say its size each
        /// time the text of one changes, for a window whose size does not go by them.
        fn measure(&self, orientation: gtk::Orientation, for_size: i32) -> (i32, i32, i32, i32) {
            let for_size = match orientation {
                gtk::Orientation::Vertical => self.column(for_size),
                _ => for_size,
            };
            let (mut min, mut nat) = (0, 0);
            let footer = self.footer.borrow().clone().filter(|f| f.is_visible());
            for w in [self.title.borrow().clone(), footer].into_iter().flatten() {
                let (m, n, _, _) = w.measure(orientation, for_size);
                if orientation == gtk::Orientation::Horizontal {
                    min = min.max(m);
                    nat = nat.max(n);
                } else {
                    min += m;
                    nat += n;
                }
            }
            (min, nat, -1, -1)
        }

        fn size_allocate(&self, width: i32, height: i32, _baseline: i32) {
            let (Some(title), Some(child)) = (self.title.borrow().clone(), self.child.borrow().clone())
            else {
                return;
            };
            let full = width;
            let width = self.column(full);
            let x = if self.obj().direction() == gtk::TextDirection::Rtl {
                (full - width) as f32
            } else {
                0.0
            };
            let title_h = title.measure(gtk::Orientation::Vertical, width).1.max(0);
            self.title_height.set(f64::from(title_h));
            let footer = self.footer.borrow().clone().filter(|f| f.is_visible());
            let footer_h = footer
                .as_ref()
                .map_or(0, |f| f.measure(gtk::Orientation::Vertical, width).1.max(0));
            let outer = self.outer.borrow().clone();
            let v = outer.as_ref().map_or(0.0, |a| a.value()).max(0.0);
            // The child scrolls only once the title is gone, and only to its
            // end; then the footer and the end space scroll in.
            let inner_max = (self.inner.upper() - f64::from(height)).max(0.0);
            let inner_value = (v - f64::from(title_h)).clamp(0.0, inner_max);
            self.guard.set(true);
            self.inner.set_value(inner_value);
            self.guard.set(false);
            title.allocate(
                width,
                title_h,
                -1,
                Some(gsk::Transform::new().translate(&graphene::Point::new(x, -v as f32))),
            );
            let child_y = (f64::from(title_h) - v + inner_value) as f32;
            child.allocate(
                width,
                height,
                -1,
                Some(gsk::Transform::new().translate(&graphene::Point::new(x, child_y))),
            );
            let rows = self.rows_height(&child);
            if let Some(footer) = &footer {
                let footer_y = (f64::from(title_h) + rows - v) as f32;
                let _ = footer.measure(gtk::Orientation::Horizontal, -1);
                footer.allocate(
                    width,
                    footer_h,
                    -1,
                    Some(gsk::Transform::new().translate(&graphene::Point::new(x, footer_y))),
                );
            }
            if let Some(outer) = outer {
                let upper = f64::from(title_h) + rows + f64::from(footer_h) + f64::from(self.end_space.get());
                let page = f64::from(height);
                let value = v.clamp(0.0, (upper - page).max(0.0));
                self.guard.set(true);
                outer.configure(
                    value,
                    0.0,
                    upper.max(page),
                    self.inner.step_increment().max(1.0),
                    page * 0.9,
                    page,
                );
                self.guard.set(false);
            }
        }
    }

    impl TitledScroll {
        /// The width of the column in a widget `width` wide.
        fn column(&self, width: i32) -> i32 {
            match self.max_width.get() {
                0 => width,
                max => width.min(max),
            }
        }

        /// How tall the child's rows are: its adjustment's upper, which a
        /// list pads to its page when its rows are fewer; then where its
        /// lowest row ends (all of a short list's rows are laid out).
        fn rows_height(&self, child: &gtk::Widget) -> f64 {
            let upper = self.inner.upper();
            if upper > self.inner.page_size() + 0.5 {
                return upper;
            }
            // The list itself, inside a clamp around it.
            let mut list = child.clone();
            while let Some(inner) = list.first_child().filter(|c| c.is::<gtk::Scrollable>()) {
                list = inner;
            }
            let mut bottom: f64 = 0.0;
            let mut row = list.first_child();
            while let Some(r) = row {
                if r.is_visible()
                    && let Some(bounds) = r.compute_bounds(child)
                {
                    bottom = bottom.max(f64::from(bounds.y() + bounds.height()));
                }
                row = r.next_sibling();
            }
            bottom.min(upper)
        }
    }

    impl ScrollableImpl for TitledScroll {}
}

glib::wrapper! {
    /// A title that scrolls away above a recycling list or grid.
    pub struct TitledScroll(ObjectSubclass<imp::TitledScroll>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::Scrollable;
}

impl TitledScroll {
    /// `child` must be scrollable (a list view, a grid view or a clamp
    /// around one).
    pub fn new(
        title: &impl IsA<gtk::Widget>,
        child: &(impl IsA<gtk::Scrollable> + IsA<gtk::Widget>),
    ) -> TitledScroll {
        Self::build(title.upcast_ref(), child.upcast_ref(), child.upcast_ref())
    }

    /// `child` without a title, for its end space; `None` if `child` is
    /// not scrollable.
    pub fn untitled(child: &gtk::Widget) -> Option<TitledScroll> {
        let scrollable = child.dynamic_cast_ref::<gtk::Scrollable>()?;
        let nothing = gtk::Box::new(gtk::Orientation::Vertical, 0);
        Some(Self::build(nothing.upcast_ref(), child, scrollable))
    }

    fn build(title: &gtk::Widget, child: &gtk::Widget, scrollable: &gtk::Scrollable) -> TitledScroll {
        let w: TitledScroll = glib::Object::new();
        w.set_overflow(gtk::Overflow::Hidden);
        let imp = w.imp();
        title.set_parent(&w);
        child.set_parent(&w);
        scrollable.set_vadjustment(Some(&imp.inner));
        *imp.title.borrow_mut() = Some(title.clone());
        *imp.child.borrow_mut() = Some(child.clone());
        // The child scrolled itself (to show a focused row): follow it.
        let weak = w.downgrade();
        imp.inner.connect_value_changed(move |inner| {
            let Some(w) = weak.upgrade() else { return };
            let imp = w.imp();
            if imp.guard.get() {
                return;
            }
            if let Some(outer) = imp.outer.borrow().as_ref() {
                outer.set_value(inner.value() + imp.title_height.get());
            }
        });
        w
    }

    fn set_outer(&self, adj: Option<gtk::Adjustment>) {
        let imp = self.imp();
        if let (Some(old), Some(id)) = (
            imp.outer.borrow_mut().take(),
            imp.outer_handler.borrow_mut().take(),
        ) {
            old.disconnect(id);
        }
        if let Some(a) = &adj {
            let weak = self.downgrade();
            let id = a.connect_value_changed(move |_| {
                if let Some(w) = weak.upgrade()
                    && !w.imp().guard.get()
                {
                    w.queue_allocate();
                }
            });
            *imp.outer_handler.borrow_mut() = Some(id);
        }
        *imp.outer.borrow_mut() = adj;
        self.queue_allocate();
    }

    /// Puts `footer` below the child's last row.
    pub fn set_footer(&self, footer: &impl IsA<gtk::Widget>) {
        let imp = self.imp();
        if let Some(old) = imp.footer.borrow_mut().take() {
            old.unparent();
        }
        footer.set_parent(self);
        *imp.footer.borrow_mut() = Some(footer.clone().upcast());
        self.queue_resize();
    }

    /// Leaves `space` px empty after the last row and the footer.
    pub fn set_end_space(&self, space: i32) {
        if self.imp().end_space.replace(space.max(0)) != space.max(0) {
            self.queue_allocate();
        }
    }

    /// Keeps everything at most `width` px wide, at the start of a wider
    /// window, as `widgets::maxwidth` keeps a page's column.
    pub fn set_max_width(&self, width: i32) {
        self.imp().max_width.set(width.max(0));
        self.queue_resize();
    }

    /// The title's height as last laid out.
    pub fn title_height(&self) -> f64 {
        self.imp().title_height.get()
    }
}
