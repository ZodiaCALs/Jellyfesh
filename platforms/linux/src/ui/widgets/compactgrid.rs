//! A section of Home's Compact layout (docs/ui.md, "Home"; ADR-0050): its
//! rows in columns as wide as the page lets them be, filled one column after
//! the other, four rows at most (`layout::CompactGrid`). Rows without room are
//! not shown. It is one Tab stop, entered where it was left, with the arrows
//! from row to row, as a list is.

use std::cell::RefCell;

use gtk::subclass::prelude::*;
use gtk::{glib, graphene, gsk, prelude::*};

use crate::logic::layout::{COMPACT_GAP, CompactGrid as Grid};

mod imp {
    use super::*;

    #[derive(Debug, Default)]
    pub struct CompactGrid {
        pub children: RefCell<Vec<gtk::Widget>>,
        /// The row the focus was on last.
        pub entry: RefCell<Option<gtk::Widget>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for CompactGrid {
        const NAME: &'static str = "JfCompactGrid";
        type Type = super::CompactGrid;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_css_name("compactgrid");
            klass.set_accessible_role(gtk::AccessibleRole::List);
        }
    }

    impl ObjectImpl for CompactGrid {
        fn dispose(&self) {
            self.obj().remove_all();
        }
    }

    impl WidgetImpl for CompactGrid {
        fn request_mode(&self) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::HeightForWidth
        }

        fn measure(&self, orientation: gtk::Orientation, for_size: i32) -> (i32, i32, i32, i32) {
            let children = self.children.borrow();
            let widest = |o| children.iter().map(|c| c.measure(o, -1).0).max().unwrap_or(0);
            if orientation == gtk::Orientation::Horizontal {
                let least = widest(orientation);
                return (least, least, -1, -1);
            }
            let rows = Grid::new(for_size.max(0), children.len()).rows as i32;
            let height = rows * widest(orientation);
            (height, height, -1, -1)
        }

        fn size_allocate(&self, width: i32, _height: i32, _baseline: i32) {
            let children = self.children.borrow();
            let grid = Grid::new(width, children.len());
            let row_height = children
                .iter()
                .map(|c| c.measure(gtk::Orientation::Vertical, -1).0)
                .max()
                .unwrap_or(0);
            let rtl = self.obj().direction() == gtk::TextDirection::Rtl;
            for (i, child) in children.iter().enumerate() {
                child.set_child_visible(i < grid.shown);
                if i >= grid.shown {
                    continue;
                }
                let (column, row) = grid.cell(i);
                let x = column as i32 * (grid.column_width + COMPACT_GAP);
                let x = if rtl { width - x - grid.column_width } else { x };
                let at = graphene::Point::new(x as f32, (row as i32 * row_height) as f32);
                child.allocate(
                    grid.column_width,
                    row_height,
                    -1,
                    Some(gsk::Transform::new().translate(&at)),
                );
            }
        }

        fn focus(&self, direction: gtk::DirectionType) -> bool {
            use gtk::DirectionType::{TabBackward, TabForward};
            let obj = self.obj();
            let within = obj.state_flags().contains(gtk::StateFlags::FOCUS_WITHIN);
            if within {
                // Tab leaves; the arrows go to the row that way.
                let moved = !matches!(direction, TabForward | TabBackward) && self.parent_focus(direction);
                *self.entry.borrow_mut() = obj.focus_child();
                return moved;
            }
            let entry = self.entry.borrow().clone();
            let first = self.children.borrow().first().cloned();
            [entry, first]
                .into_iter()
                .flatten()
                .any(|child| child.is_mapped() && child.grab_focus())
        }
    }
}

glib::wrapper! {
    pub struct CompactGrid(ObjectSubclass<imp::CompactGrid>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl CompactGrid {
    /// A section's rows, named `label`.
    pub fn new(label: &str) -> CompactGrid {
        let grid: CompactGrid = glib::Object::new();
        grid.update_property(&[gtk::accessible::Property::Label(label)]);
        grid
    }

    pub fn append(&self, child: &impl IsA<gtk::Widget>) {
        child.as_ref().set_parent(self);
        self.imp().children.borrow_mut().push(child.clone().upcast());
        self.queue_resize();
    }

    pub fn remove_all(&self) {
        self.imp().entry.borrow_mut().take();
        let children = std::mem::take(&mut *self.imp().children.borrow_mut());
        for child in children {
            child.unparent();
        }
    }
}
