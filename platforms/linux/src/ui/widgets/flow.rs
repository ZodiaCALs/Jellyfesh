//! Chips one after another at their own widths, going on in a new line
//! where they no longer fit, as words do (`layout::flow_lines`): the file
//! name's parts and the buttons that add one. A flow box would line them up
//! in columns, each as wide as its widest chip.

use std::cell::{Cell, RefCell};

use gtk::subclass::prelude::*;
use gtk::{glib, graphene, gsk, prelude::*};

use crate::logic::layout;

mod imp {
    use super::*;

    #[derive(Debug, Default)]
    pub struct Flow {
        pub children: RefCell<Vec<gtk::Widget>>,
        /// Between two chips, and between two lines.
        pub gap: Cell<i32>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Flow {
        const NAME: &'static str = "JfFlow";
        type Type = super::Flow;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_css_name("flow");
            klass.set_accessible_role(gtk::AccessibleRole::Group);
        }
    }

    impl ObjectImpl for Flow {
        fn dispose(&self) {
            for child in self.children.borrow_mut().drain(..) {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for Flow {
        fn request_mode(&self) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::HeightForWidth
        }

        fn measure(&self, orientation: gtk::Orientation, for_size: i32) -> (i32, i32, i32, i32) {
            let widths = self.widths();
            let gap = self.gap.get();
            if orientation == gtk::Orientation::Horizontal {
                let widest = widths.iter().copied().max().unwrap_or(0);
                let all = widths.iter().sum::<i32>() + gap * (widths.len() as i32 - 1).max(0);
                return (widest, all, -1, -1);
            }
            let width = if for_size < 0 { i32::MAX } else { for_size };
            let lines = layout::flow_lines(&widths, width, gap).len() as i32;
            let height = lines * self.line() + gap * (lines - 1).max(0);
            (height, height, -1, -1)
        }

        fn size_allocate(&self, width: i32, _height: i32, _baseline: i32) {
            let (widths, gap, line) = (self.widths(), self.gap.get(), self.line());
            let starts = layout::flow_lines(&widths, width, gap);
            let rtl = self.obj().direction() == gtk::TextDirection::Rtl;
            let (mut x, mut row) = (0, -1);
            for (i, (child, w)) in self.shown().iter().zip(&widths).enumerate() {
                if starts.contains(&i) {
                    x = 0;
                    row += 1;
                }
                let w = (*w).min(width.max(0));
                let left = if rtl { width - x - w } else { x };
                let at = gsk::Transform::new()
                    .translate(&graphene::Point::new(left as f32, (row * (line + gap)) as f32));
                child.allocate(w, line, -1, Some(at));
                x += w + gap;
            }
        }
    }

    impl Flow {
        pub fn shown(&self) -> Vec<gtk::Widget> {
            self.children
                .borrow()
                .iter()
                .filter(|c| c.is_visible())
                .cloned()
                .collect()
        }

        fn widths(&self) -> Vec<i32> {
            self.shown()
                .iter()
                .map(|c| c.measure(gtk::Orientation::Horizontal, -1).1)
                .collect()
        }

        /// A line's height: the highest chip's.
        fn line(&self) -> i32 {
            self.shown()
                .iter()
                .map(|c| c.measure(gtk::Orientation::Vertical, -1).1)
                .max()
                .unwrap_or(0)
        }
    }
}

glib::wrapper! {
    pub struct Flow(ObjectSubclass<imp::Flow>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Flow {
    /// Chips `gap` px apart, in a line and between the lines.
    pub fn new(gap: i32) -> Flow {
        let w: Flow = glib::Object::new();
        w.imp().gap.set(gap);
        w
    }

    pub fn append(&self, child: &impl IsA<gtk::Widget>) {
        child.as_ref().set_parent(self);
        self.imp().children.borrow_mut().push(child.clone().upcast());
        self.queue_resize();
    }

    pub fn remove_all(&self) {
        let children = std::mem::take(&mut *self.imp().children.borrow_mut());
        for child in children {
            child.unparent();
        }
        self.queue_resize();
    }
}
