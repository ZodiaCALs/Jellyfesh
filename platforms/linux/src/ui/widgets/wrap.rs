//! A settings row's text with its control beside it, or under it when the
//! row is too narrow for both, as Jellyfesh Web's rows wrap
//! (`layout::row_wraps`). Beside the text, the control keeps its natural
//! width at the row's end, centred in the row's height; under it, the
//! control starts where the text does.
//!
//! Its CSS name is `box`: given the class `header` inside a row, and with
//! the text a box of class `title`, libadwaita's action row styles (the
//! margins, the 50 px height, the title and subtitle) apply to it as to an
//! `AdwActionRow`'s header, so the row looks like its neighbours. A combo
//! row's own title box and drop-down are laid out in one too
//! (`prefs::wrap_combo`).

use std::cell::RefCell;

use gtk::subclass::prelude::*;
use gtk::{glib, graphene, gsk, prelude::*};

use crate::logic::layout;

/// Between the text and the control beside it (an action row's 6 px).
const GAP: i32 = 6;
/// Between the text and the control under it, and under the control.
const GAP_UNDER: i32 = 4;
const END_UNDER: i32 = 12;

mod imp {
    use super::*;

    #[derive(Debug, Default)]
    pub struct Wrap {
        pub text: RefCell<Option<gtk::Widget>>,
        pub control: RefCell<Option<gtk::Widget>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Wrap {
        const NAME: &'static str = "JfWrap";
        type Type = super::Wrap;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_css_name("box");
        }
    }

    impl ObjectImpl for Wrap {
        fn dispose(&self) {
            for child in [self.text.borrow_mut().take(), self.control.borrow_mut().take()]
                .into_iter()
                .flatten()
            {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for Wrap {
        fn request_mode(&self) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::HeightForWidth
        }

        fn measure(&self, orientation: gtk::Orientation, for_size: i32) -> (i32, i32, i32, i32) {
            let Some((text, control)) = self.children() else {
                return (0, 0, -1, -1);
            };
            let (control_min, control_nat, _, _) = control.measure(gtk::Orientation::Horizontal, -1);
            if orientation == gtk::Orientation::Horizontal {
                // At least the wider of the two, one under the other.
                let (text_min, text_nat, _, _) = text.measure(orientation, -1);
                return (text_min.max(control_min), text_nat + GAP + control_nat, -1, -1);
            }
            let width = if for_size < 0 {
                text.measure(gtk::Orientation::Horizontal, -1).1 + GAP + control_nat
            } else {
                for_size
            };
            let (min, nat) = if layout::row_wraps(width, control_nat, GAP) {
                let (text_min, text_nat, _, _) = text.measure(orientation, width);
                let (control_h, control_nat_h, _, _) = control.measure(orientation, control_nat.min(width));
                let under = GAP_UNDER + END_UNDER;
                (text_min + under + control_h, text_nat + under + control_nat_h)
            } else {
                let (text_min, text_nat, _, _) =
                    text.measure(orientation, (width - GAP - control_nat).max(0));
                let (control_h, control_nat_h, _, _) = control.measure(orientation, control_nat);
                (text_min.max(control_h), text_nat.max(control_nat_h))
            };
            (min, nat, -1, -1)
        }

        fn size_allocate(&self, width: i32, height: i32, _baseline: i32) {
            let Some((text, control)) = self.children() else {
                return;
            };
            let rtl = self.obj().direction() == gtk::TextDirection::Rtl;
            let (_, control_nat, _, _) = control.measure(gtk::Orientation::Horizontal, -1);
            let place = |child: &gtk::Widget, x: i32, y: i32, w: i32, h: i32| {
                let x = if rtl { width - x - w } else { x };
                let at = gsk::Transform::new().translate(&graphene::Point::new(x as f32, y as f32));
                child.allocate(w, h, -1, Some(at));
            };
            if layout::row_wraps(width, control_nat, GAP) {
                let text_h = text.measure(gtk::Orientation::Vertical, width).1;
                let control_w = control_nat.min(width);
                let control_h = control.measure(gtk::Orientation::Vertical, control_w).1;
                place(&text, 0, 0, width, text_h);
                place(&control, 0, text_h + GAP_UNDER, control_w, control_h);
            } else {
                let text_w = (width - GAP - control_nat).max(0);
                let text_h = text.measure(gtk::Orientation::Vertical, text_w).1.min(height);
                place(&text, 0, (height - text_h) / 2, text_w, text_h);
                // The row's height, as an action row's box gives its
                // suffixes: the control's own alignment centres it (or, for
                // a combo row's suffixes, each of their parts).
                place(&control, width - control_nat, 0, control_nat, height);
            }
        }
    }

    impl Wrap {
        fn children(&self) -> Option<(gtk::Widget, gtk::Widget)> {
            Some((self.text.borrow().clone()?, self.control.borrow().clone()?))
        }
    }
}

glib::wrapper! {
    pub struct Wrap(ObjectSubclass<imp::Wrap>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Wrap {
    /// `text` with `control` beside it, or under it when short of room.
    pub fn new(text: &impl IsA<gtk::Widget>, control: &impl IsA<gtk::Widget>) -> Wrap {
        let w: Wrap = glib::Object::new();
        text.as_ref().set_parent(&w);
        control.as_ref().set_parent(&w);
        *w.imp().text.borrow_mut() = Some(text.clone().upcast());
        *w.imp().control.borrow_mut() = Some(control.clone().upcast());
        w
    }
}
