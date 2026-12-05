//! A row that lets one of its parts go when it cannot have them all. The
//! part (somewhere inside the row, in horizontal boxes) shows while the
//! row has room for its whole minimum width, and is hidden, with the room
//! it took, when it has not. Jellyfesh Web's Now Playing dock drops its
//! volume line this way in narrower windows, keeping the mute button.
//!
//! The row's minimum width is its minimum without the part, and its
//! natural width its natural with it, whichever shows; the part comes and
//! goes as the row is laid out, as an `AdwBreakpointBin`'s setters do.

use std::cell::{Cell, RefCell};

use gtk::subclass::prelude::*;
use gtk::{glib, prelude::*};

mod imp {
    use super::*;

    #[derive(Debug, Default)]
    pub struct Fold {
        pub row: RefCell<Option<gtk::Widget>>,
        pub part: RefCell<Option<gtk::Widget>>,
        /// The part's minimum and natural width when last shown.
        pub part_width: Cell<(i32, i32)>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Fold {
        const NAME: &'static str = "JfFold";
        type Type = super::Fold;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_css_name("fold");
        }
    }

    impl ObjectImpl for Fold {
        fn dispose(&self) {
            if let Some(row) = self.row.borrow_mut().take() {
                row.unparent();
            }
        }
    }

    impl WidgetImpl for Fold {
        fn measure(&self, orientation: gtk::Orientation, for_size: i32) -> (i32, i32, i32, i32) {
            let Some(row) = self.row.borrow().clone() else {
                return (0, 0, -1, -1);
            };
            if orientation == gtk::Orientation::Vertical {
                return row.measure(orientation, for_size);
            }
            let (min, nat, _, _) = row.measure(orientation, -1);
            match self.part_now() {
                Some((true, (part_min, _))) => ((min - part_min).max(0), nat, -1, -1),
                Some((false, (_, part_nat))) => (min, nat + part_nat, -1, -1),
                None => (min, nat, -1, -1),
            }
        }

        fn size_allocate(&self, width: i32, height: i32, baseline: i32) {
            let (Some(row), Some(part)) = (self.row.borrow().clone(), self.part.borrow().clone()) else {
                return;
            };
            if let Some((shown, (part_min, _))) = self.part_now() {
                let (min, _, _, _) = row.measure(gtk::Orientation::Horizontal, -1);
                let whole = if shown { min } else { min + part_min };
                let fits = width >= whole;
                if fits != shown {
                    part.set_visible(fits);
                }
            }
            row.allocate(width, height, baseline, None);
        }
    }

    impl Fold {
        /// Whether the part shows, and its width when shown; `None` while it
        /// counts for nothing either way (a box around it is hidden).
        fn part_now(&self) -> Option<(bool, (i32, i32))> {
            let row = self.row.borrow().clone()?;
            let part = self.part.borrow().clone()?;
            let mut above = part.parent();
            while let Some(w) = above {
                if w == row {
                    break;
                }
                if !w.is_visible() {
                    return None;
                }
                above = w.parent();
            }
            let shown = part.is_visible();
            if shown {
                let (min, nat, _, _) = part.measure(gtk::Orientation::Horizontal, -1);
                self.part_width.set((min, nat));
            }
            Some((shown, self.part_width.get()))
        }
    }
}

glib::wrapper! {
    pub struct Fold(ObjectSubclass<imp::Fold>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Fold {
    /// `row`, letting `part` (a widget inside it) go when short of room.
    pub fn new(row: &impl IsA<gtk::Widget>, part: &impl IsA<gtk::Widget>) -> Fold {
        let w: Fold = glib::Object::new();
        row.as_ref().set_parent(&w);
        *w.imp().row.borrow_mut() = Some(row.clone().upcast());
        *w.imp().part.borrow_mut() = Some(part.clone().upcast());
        w
    }
}
