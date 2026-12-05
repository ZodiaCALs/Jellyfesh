//! Children in equal columns across the width, as a homogeneous box lays
//! them out, that can go narrower than its children: Jellyfesh Web's
//! equaliser bands are `repeat(10, minmax(0, 1fr))`, and its sliders
//! overflow their cells on a phone. A child wider than its column is
//! centred on it at its own least width (`layout::even_columns`).

use std::cell::{Cell, RefCell};

use gtk::subclass::prelude::*;
use gtk::{glib, graphene, gsk, prelude::*};

use crate::logic::layout;

mod imp {
    use super::*;

    #[derive(Debug, Default)]
    pub struct EvenColumns {
        pub children: RefCell<Vec<gtk::Widget>>,
        pub gap: Cell<i32>,
        /// The least width of a column, whatever its child's.
        pub least: Cell<i32>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for EvenColumns {
        const NAME: &'static str = "JfEvenColumns";
        type Type = super::EvenColumns;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_css_name("evencolumns");
        }
    }

    impl ObjectImpl for EvenColumns {
        fn dispose(&self) {
            for child in self.children.borrow_mut().drain(..) {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for EvenColumns {
        fn request_mode(&self) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::HeightForWidth
        }

        fn measure(&self, orientation: gtk::Orientation, for_size: i32) -> (i32, i32, i32, i32) {
            let children = self.shown();
            let n = children.len() as i32;
            if n == 0 {
                return (0, 0, -1, -1);
            }
            let gaps = self.gap.get() * (n - 1);
            if orientation == gtk::Orientation::Horizontal {
                let widest = children
                    .iter()
                    .map(|c| c.measure(orientation, -1).1)
                    .max()
                    .unwrap_or(0);
                return (n * self.least.get() + gaps, n * widest + gaps, -1, -1);
            }
            let width = if for_size < 0 {
                self.measure(gtk::Orientation::Horizontal, -1).1
            } else {
                for_size
            };
            let (mut min, mut nat) = (0, 0);
            for (child, (_, w)) in children.iter().zip(self.columns(&children, width)) {
                let (m, n, _, _) = child.measure(orientation, w);
                min = min.max(m);
                nat = nat.max(n);
            }
            (min, nat, -1, -1)
        }

        fn size_allocate(&self, width: i32, height: i32, _baseline: i32) {
            let children = self.shown();
            let rtl = self.obj().direction() == gtk::TextDirection::Rtl;
            for (child, (x, w)) in children.iter().zip(self.columns(&children, width)) {
                let x = if rtl { width - x - w } else { x };
                let at = gsk::Transform::new().translate(&graphene::Point::new(x as f32, 0.0));
                child.allocate(w, height, -1, Some(at));
            }
        }
    }

    impl EvenColumns {
        fn shown(&self) -> Vec<gtk::Widget> {
            self.children
                .borrow()
                .iter()
                .filter(|c| c.is_visible())
                .cloned()
                .collect()
        }

        fn columns(&self, children: &[gtk::Widget], width: i32) -> Vec<(i32, i32)> {
            let least: Vec<i32> = children
                .iter()
                .map(|c| c.measure(gtk::Orientation::Horizontal, -1).0)
                .collect();
            layout::even_columns(width, self.gap.get(), &least)
        }
    }
}

glib::wrapper! {
    pub struct EvenColumns(ObjectSubclass<imp::EvenColumns>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl EvenColumns {
    /// Columns `gap` px apart, each at least `least` px wide.
    pub fn new(gap: i32, least: i32) -> EvenColumns {
        let w: EvenColumns = glib::Object::new();
        w.imp().gap.set(gap);
        w.imp().least.set(least);
        w
    }

    pub fn append(&self, child: &impl IsA<gtk::Widget>) {
        child.as_ref().set_parent(self);
        self.imp().children.borrow_mut().push(child.clone().upcast());
        self.queue_resize();
    }
}
