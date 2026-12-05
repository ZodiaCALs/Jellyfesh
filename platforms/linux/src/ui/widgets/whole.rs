//! A child that is never given less than its natural width (Jellyfesh
//! Web's `flex: none`). The quality badge keeps its label whole this way,
//! up to the label's own cap, and the controls beside it give way instead.

use std::cell::RefCell;

use gtk::subclass::prelude::*;
use gtk::{glib, prelude::*};

mod imp {
    use super::*;

    #[derive(Debug, Default)]
    pub struct Whole {
        pub child: RefCell<Option<gtk::Widget>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Whole {
        const NAME: &'static str = "JfWhole";
        type Type = super::Whole;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_css_name("whole");
        }
    }

    impl ObjectImpl for Whole {
        fn dispose(&self) {
            if let Some(child) = self.child.borrow_mut().take() {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for Whole {
        fn request_mode(&self) -> gtk::SizeRequestMode {
            self.child
                .borrow()
                .as_ref()
                .map_or(gtk::SizeRequestMode::ConstantSize, |c| c.request_mode())
        }

        fn measure(&self, orientation: gtk::Orientation, for_size: i32) -> (i32, i32, i32, i32) {
            let Some(child) = self.child.borrow().clone() else {
                return (0, 0, -1, -1);
            };
            let (min, nat, min_baseline, nat_baseline) = child.measure(orientation, for_size);
            match orientation {
                gtk::Orientation::Horizontal => (nat, nat, -1, -1),
                _ => (min, nat, min_baseline, nat_baseline),
            }
        }

        fn size_allocate(&self, width: i32, height: i32, baseline: i32) {
            if let Some(child) = self.child.borrow().as_ref() {
                child.allocate(width, height, baseline, None);
            }
        }
    }
}

glib::wrapper! {
    pub struct Whole(ObjectSubclass<imp::Whole>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Whole {
    /// `child`, at its natural width or wider.
    pub fn new(child: &impl IsA<gtk::Widget>) -> Whole {
        let w: Whole = glib::Object::new();
        child.as_ref().set_parent(&w);
        *w.imp().child.borrow_mut() = Some(child.clone().upcast());
        w
    }
}
