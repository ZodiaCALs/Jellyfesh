//! The column of lyric lines. It stacks its lines like a vertical box, and
//! draws each one with its own offset (the cascade when the active line
//! changes). Every line keeps its size (ADR-0038: no depth). A frame of the
//! cascade only draws the lines' finished pictures elsewhere: nothing is laid
//! out again, and a click finds each line in its place.
//!
//! For the keyboard the lines are one Tab stop, entered at the current line,
//! with Up and Down from line to line (`logic::lyrics::key_line`): a song has
//! too many lines to Tab through.

use std::cell::{Cell, RefCell};

use gtk::subclass::prelude::*;
use gtk::{glib, graphene, gsk, prelude::*};

use crate::logic::lyrics::{KeyStep, key_line};

/// Puts the keyboard's focus on a line.
type FocusLineFn = Box<dyn Fn(usize)>;

mod imp {
    use super::*;

    pub struct LyricsColumn {
        pub children: RefCell<Vec<gtk::Widget>>,
        /// Whether each line can be chosen; what follows the lines (Time
        /// These Lyrics) has no entry.
        pub choosable: RefCell<Vec<bool>>,
        /// The line Tab goes to.
        pub entry: Cell<Option<usize>>,
        pub focus_line: RefCell<Option<FocusLineFn>>,
        /// Per line: offset (px, down).
        pub motion: RefCell<Vec<f64>>,
        /// Per line, from the last allocation: top and height, unmoved.
        pub rects: RefCell<Vec<(f64, f64)>>,
        pub spacing: Cell<i32>,
    }

    impl std::fmt::Debug for LyricsColumn {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.debug_struct("LyricsColumn").finish_non_exhaustive()
        }
    }

    impl Default for LyricsColumn {
        fn default() -> Self {
            LyricsColumn {
                children: RefCell::new(Vec::new()),
                choosable: RefCell::new(Vec::new()),
                entry: Cell::new(None),
                focus_line: RefCell::new(None),
                motion: RefCell::new(Vec::new()),
                rects: RefCell::new(Vec::new()),
                spacing: Cell::new(20),
            }
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for LyricsColumn {
        const NAME: &'static str = "JfLyricsColumn";
        type Type = super::LyricsColumn;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_css_name("lyricscolumn");
            klass.set_accessible_role(gtk::AccessibleRole::List);
        }
    }

    impl ObjectImpl for LyricsColumn {
        fn dispose(&self) {
            for child in self.children.borrow_mut().drain(..) {
                child.unparent();
            }
        }
    }

    impl LyricsColumn {
        /// Takes the focus to the line `step` leads to from `from`; false
        /// when there is none that way.
        fn step(&self, from: Option<usize>, step: KeyStep) -> bool {
            let Some(line) = key_line(&self.choosable.borrow(), from, step) else {
                return false;
            };
            if let Some(f) = self.focus_line.borrow().as_ref() {
                f(line);
            }
            true
        }

        /// Takes the focus into what follows the lines.
        fn focus_the_rest(&self, direction: gtk::DirectionType) -> bool {
            let lines = self.choosable.borrow().len();
            let rest: Vec<gtk::Widget> = self.children.borrow().iter().skip(lines).cloned().collect();
            rest.iter().any(|w| w.child_focus(direction))
        }
    }

    impl WidgetImpl for LyricsColumn {
        fn focus(&self, direction: gtk::DirectionType) -> bool {
            use gtk::DirectionType::{Down, TabBackward, TabForward, Up};
            let obj = self.obj();
            // The child with the focus, and where it is among the children.
            let within = obj
                .focus_child()
                .filter(|_| obj.state_flags().contains(gtk::StateFlags::FOCUS_WITHIN))
                .and_then(|child| {
                    let at = self.children.borrow().iter().position(|c| *c == child)?;
                    Some((at, child))
                });
            let enter = || self.step(self.entry.get(), KeyStep::Enter);
            let lines = self.choosable.borrow().len();
            match (within, direction) {
                (None, TabBackward) => self.focus_the_rest(direction) || enter(),
                (None, _) => enter() || self.focus_the_rest(direction),
                // On a line: Up and Down go no further than the ends, and
                // Tab leaves.
                (Some((line, _)), Up) if line < lines => {
                    self.step(Some(line), KeyStep::Up);
                    true
                }
                (Some((line, _)), Down) if line < lines => {
                    if !self.step(Some(line), KeyStep::Down) {
                        self.focus_the_rest(direction);
                    }
                    true
                }
                (Some((line, _)), _) if line < lines => {
                    direction == TabForward && self.focus_the_rest(direction)
                }
                // After the lines.
                (Some((_, child)), _) => {
                    child.child_focus(direction) || (matches!(direction, TabBackward | Up) && enter())
                }
            }
        }

        fn request_mode(&self) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::HeightForWidth
        }

        fn measure(&self, orientation: gtk::Orientation, for_size: i32) -> (i32, i32, i32, i32) {
            let children = self.children.borrow();
            let shown = children.iter().filter(|c| c.should_layout());
            match orientation {
                gtk::Orientation::Horizontal => {
                    let (mut min, mut nat) = (0, 0);
                    for c in shown {
                        let (m, n, _, _) = c.measure(orientation, -1);
                        min = min.max(m);
                        nat = nat.max(n);
                    }
                    (min, nat, -1, -1)
                }
                _ => {
                    let (mut min, mut nat, mut count) = (0, 0, 0);
                    for c in shown {
                        let (m, n, _, _) = c.measure(orientation, for_size);
                        min += m;
                        nat += n;
                        count += 1;
                    }
                    let gaps = self.spacing.get() * (count - 1).max(0);
                    (min + gaps, nat + gaps, -1, -1)
                }
            }
        }

        fn size_allocate(&self, width: i32, _height: i32, _baseline: i32) {
            let children = self.children.borrow();
            let mut rects = self.rects.borrow_mut();
            rects.clear();
            let mut y = 0;
            for child in children.iter() {
                if !child.should_layout() {
                    rects.push((f64::from(y), 0.0));
                    continue;
                }
                let (_, h, _, _) = child.measure(gtk::Orientation::Vertical, width);
                rects.push((f64::from(y), f64::from(h)));
                let transform = gsk::Transform::new().translate(&graphene::Point::new(0.0, y as f32));
                child.allocate(width, h, -1, Some(transform));
                y += h + self.spacing.get();
            }
        }

        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let obj = self.obj();
            let motion = self.motion.borrow();
            for (i, child) in self.children.borrow().iter().enumerate() {
                match motion.get(i).copied().unwrap_or(0.0) {
                    0.0 => obj.snapshot_child(child, snapshot),
                    dy => {
                        snapshot.save();
                        snapshot.translate(&graphene::Point::new(0.0, dy as f32));
                        obj.snapshot_child(child, snapshot);
                        snapshot.restore();
                    }
                }
            }
        }
    }
}

glib::wrapper! {
    /// A column of lyric lines with per-line offsets.
    pub struct LyricsColumn(ObjectSubclass<imp::LyricsColumn>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Default for LyricsColumn {
    fn default() -> Self {
        glib::Object::new()
    }
}

impl LyricsColumn {
    pub fn new(spacing: i32) -> LyricsColumn {
        let c = Self::default();
        c.imp().spacing.set(spacing);
        c
    }

    /// Adds a line; `choosable`: the keyboard can go to it.
    pub fn append_line(&self, line: &impl IsA<gtk::Widget>, choosable: bool) {
        self.imp().choosable.borrow_mut().push(choosable);
        self.append(line);
    }

    /// Adds a widget after the lines.
    pub fn append(&self, child: &impl IsA<gtk::Widget>) {
        child.set_parent(self);
        self.imp().children.borrow_mut().push(child.clone().upcast());
        self.imp().motion.borrow_mut().push(0.0);
        self.queue_resize();
    }

    pub fn clear(&self) {
        for child in self.imp().children.borrow_mut().drain(..) {
            child.unparent();
        }
        self.imp().choosable.borrow_mut().clear();
        self.imp().entry.set(None);
        self.imp().motion.borrow_mut().clear();
        self.imp().rects.borrow_mut().clear();
        self.queue_resize();
    }

    /// The line Tab goes to: the one the view stays at.
    pub fn set_entry(&self, line: Option<usize>) {
        self.imp().entry.set(line);
    }

    /// Calls `f` to put the keyboard's focus on a line.
    pub fn connect_focus_line(&self, f: impl Fn(usize) + 'static) {
        *self.imp().focus_line.borrow_mut() = Some(Box::new(f));
    }

    pub fn len(&self) -> usize {
        self.imp().children.borrow().len()
    }

    /// Line `index`'s top and height in the column, as laid out (without
    /// its offset).
    pub fn line_rect(&self, index: usize) -> Option<(f64, f64)> {
        self.imp()
            .rects
            .borrow()
            .get(index)
            .copied()
            .filter(|(_, h)| *h > 0.0)
    }

    /// Whether the column has been laid out for its lines.
    pub fn is_laid_out(&self) -> bool {
        self.imp().rects.borrow().len() == self.len() && self.len() > 0
    }

    /// The offset line `index` is drawn with now.
    pub fn motion(&self, index: usize) -> f64 {
        self.imp().motion.borrow().get(index).copied().unwrap_or(0.0)
    }

    /// Sets every line's offset, for the next frame.
    pub fn set_motion(&self, f: impl Fn(usize) -> f64) {
        let mut changed = false;
        {
            let mut motion = self.imp().motion.borrow_mut();
            for (i, m) in motion.iter_mut().enumerate() {
                let next = f(i);
                if *m != next {
                    *m = next;
                    changed = true;
                }
            }
        }
        if changed {
            self.queue_draw();
        }
    }
}
