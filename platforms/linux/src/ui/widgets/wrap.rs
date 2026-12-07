//! A text with a control beside it, or under it when the line is too
//! narrow for both, as Jellyfesh Web's rows wrap (`layout::wraps`): a
//! settings row's text and control ([`Wrap::new`]), a page's head and its
//! buttons ([`Wrap::head`]), or a page's two buttons ([`Wrap::actions`]).
//! Beside the text, the control keeps its natural width and the line's
//! height, where its own alignment places it: at the line's end, or right
//! after the text for buttons; under it, the control starts where the text
//! does.
//!
//! Its CSS name is `box`: given the class `header` inside a row, and with
//! the text a box of class `title`, libadwaita's action row styles (the
//! margins, the 50 px height, the title and subtitle) apply to it as to an
//! `AdwActionRow`'s header, so the row looks like its neighbours. An action
//! row's own title box and suffixes (a combo row's drop-down, a row's
//! buttons) are laid out in one too (`prefs::wrap_row`).

use std::cell::{Cell, RefCell};

use gtk::subclass::prelude::*;
use gtk::{glib, graphene, gsk, prelude::*};
use jf_tokens::space;

use crate::logic::layout;

/// How a wrap shares its line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spacing {
    /// The text's least width beside the control; `None`: its own width.
    basis: Option<i32>,
    /// Between the text and the control beside it.
    gap: i32,
    /// Between the text and the control under it, and under the control.
    under: i32,
    end: i32,
    /// Beside the text, the control is at the line's end (else right after
    /// the text).
    at_end: bool,
}

/// A settings row's: the web's 220 px for the text, an action row's 6 px
/// beside the control, 4 above it and 12 under it.
const ROW: Spacing = Spacing {
    basis: Some(layout::ROW_TEXT_BASIS),
    gap: 6,
    under: 4,
    end: 12,
    at_end: true,
};

/// A page's head (the web's `.head`, a flex row that wraps, `space.s3`
/// apart): the text keeps its own width.
const HEAD: Spacing = Spacing {
    basis: None,
    gap: space::S3 as i32,
    under: space::S3 as i32,
    end: 0,
    at_end: true,
};

/// A page's buttons (the web's `.page-actions`, a flex row that wraps,
/// `space.s2` apart): side by side from the line's start.
const ACTIONS: Spacing = Spacing {
    basis: None,
    gap: space::S2 as i32,
    under: space::S2 as i32,
    end: 0,
    at_end: false,
};

mod imp {
    use super::*;

    #[derive(Debug)]
    pub struct Wrap {
        pub text: RefCell<Option<gtk::Widget>>,
        pub control: RefCell<Option<gtk::Widget>>,
        pub spacing: Cell<Spacing>,
    }

    impl Default for Wrap {
        fn default() -> Self {
            Wrap {
                text: RefCell::new(None),
                control: RefCell::new(None),
                spacing: Cell::new(ROW),
            }
        }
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
            let s = self.spacing.get();
            let (control_min, control_nat, _, _) = control.measure(gtk::Orientation::Horizontal, -1);
            let (text_min, text_nat, _, _) = text.measure(gtk::Orientation::Horizontal, -1);
            if orientation == gtk::Orientation::Horizontal {
                // At least the wider of the two, one under the other.
                return (text_min.max(control_min), text_nat + s.gap + control_nat, -1, -1);
            }
            let width = if for_size < 0 {
                text_nat + s.gap + control_nat
            } else {
                for_size
            };
            let (min, nat) = if self.wraps(width, text_nat, control_nat) {
                let text_w = if s.at_end { width } else { text_nat.min(width) };
                let (text_min, text_nat, _, _) = text.measure(orientation, text_w);
                let (control_h, control_nat_h, _, _) = control.measure(orientation, control_nat.min(width));
                let under = s.under + s.end;
                (text_min + under + control_h, text_nat + under + control_nat_h)
            } else {
                let room = (width - s.gap - control_nat).max(0);
                let text_w = if s.at_end { room } else { text_nat.min(room) };
                let (text_min, text_nat, _, _) = text.measure(orientation, text_w);
                let (control_h, control_nat_h, _, _) = control.measure(orientation, control_nat);
                (text_min.max(control_h), text_nat.max(control_nat_h))
            };
            (min, nat, -1, -1)
        }

        fn size_allocate(&self, width: i32, height: i32, _baseline: i32) {
            let Some((text, control)) = self.children() else {
                return;
            };
            let s = self.spacing.get();
            let rtl = self.obj().direction() == gtk::TextDirection::Rtl;
            let (_, control_nat, _, _) = control.measure(gtk::Orientation::Horizontal, -1);
            let (_, text_nat, _, _) = text.measure(gtk::Orientation::Horizontal, -1);
            let place = |child: &gtk::Widget, x: i32, y: i32, w: i32, h: i32| {
                let x = if rtl { width - x - w } else { x };
                let at = gsk::Transform::new().translate(&graphene::Point::new(x as f32, y as f32));
                child.allocate(w, h, -1, Some(at));
            };
            if self.wraps(width, text_nat, control_nat) {
                // A text takes the line; a button keeps its own width.
                let text_w = if s.at_end { width } else { text_nat.min(width) };
                let text_h = text.measure(gtk::Orientation::Vertical, text_w).1;
                let control_w = control_nat.min(width);
                let control_h = control.measure(gtk::Orientation::Vertical, control_w).1;
                place(&text, 0, 0, text_w, text_h);
                place(&control, 0, text_h + s.under, control_w, control_h);
            } else {
                let room = (width - s.gap - control_nat).max(0);
                let text_w = if s.at_end { room } else { text_nat.min(room) };
                let text_h = text.measure(gtk::Orientation::Vertical, text_w).1.min(height);
                place(&text, 0, (height - text_h) / 2, text_w, text_h);
                // The line's height, as an action row's box gives its
                // suffixes: the control's own alignment places it (or, for
                // a combo row's suffixes, each of their parts).
                let x = if s.at_end {
                    width - control_nat
                } else {
                    text_w + s.gap
                };
                place(&control, x, 0, control_nat, height);
            }
        }
    }

    impl Wrap {
        fn children(&self) -> Option<(gtk::Widget, gtk::Widget)> {
            Some((self.text.borrow().clone()?, self.control.borrow().clone()?))
        }

        /// Whether the control goes under the text in a line `width` px
        /// wide.
        fn wraps(&self, width: i32, text: i32, control: i32) -> bool {
            let s = self.spacing.get();
            layout::wraps(width, s.basis.unwrap_or(text), s.gap, control)
        }
    }
}

glib::wrapper! {
    pub struct Wrap(ObjectSubclass<imp::Wrap>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Wrap {
    /// A settings row's `text` with `control` beside it, or under it when
    /// the text would have less than the web's 220 px beside it.
    pub fn new(text: &impl IsA<gtk::Widget>, control: &impl IsA<gtk::Widget>) -> Wrap {
        Self::build(text.upcast_ref(), control.upcast_ref(), ROW)
    }

    /// A page's head: its `text` (a title) with `control` (its buttons)
    /// at the end of the line, or under it when the two don't fit side by
    /// side.
    pub fn head(text: &impl IsA<gtk::Widget>, control: &impl IsA<gtk::Widget>) -> Wrap {
        Self::build(text.upcast_ref(), control.upcast_ref(), HEAD)
    }

    /// A page's two buttons side by side, the second under the first when
    /// the line is too narrow for both (New Playlist… and Import
    /// Playlist… in a 360 px window).
    pub fn actions(first: &impl IsA<gtk::Widget>, second: &impl IsA<gtk::Widget>) -> Wrap {
        Self::build(first.upcast_ref(), second.upcast_ref(), ACTIONS)
    }

    fn build(text: &gtk::Widget, control: &gtk::Widget, spacing: Spacing) -> Wrap {
        let w: Wrap = glib::Object::new();
        w.imp().spacing.set(spacing);
        text.set_parent(&w);
        control.set_parent(&w);
        *w.imp().text.borrow_mut() = Some(text.clone());
        *w.imp().control.borrow_mut() = Some(control.clone());
        w
    }
}
