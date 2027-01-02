//! Misty glyphs: 24-unit outline icons with 1.75-unit round strokes (ICO-01),
//! filled only for active states (ICO-03), drawn as GSK paths in the
//! widget's CSS colour so they follow the theme without icon files.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use gtk::subclass::prelude::*;
use gtk::{gdk, glib, graphene, gsk, prelude::*};

use crate::logic::motion::{self, Drive, Pop, Shapes};
use crate::ui::style;
use crate::ui::widgets::motion::Frames;

/// Stroked outline or filled shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Stroke,
    Fill,
}

/// Path data per glyph name, in a 24 × 24 box (SVG path syntax). The
/// transport, toggle and top bar glyphs are the design canvas's own.
fn data(name: &str) -> Option<(Mode, &'static str)> {
    use Mode::{Fill, Stroke};
    Some(match name {
        "back" => (Stroke, "M15 5l-7 7 7 7"),
        "forward" => (Stroke, "M9 5l7 7-7 7"),
        "lyrics" => (Stroke, "M5 5h14v10H10l-5 4z M9 9h6"),
        "queue" => (Stroke, "M4 6h16M4 12h16M4 18h10"),
        "speaker" => (
            Stroke,
            "M11 5L6 9H3v6h3l5 4z M16 9a4 4 0 0 1 0 6M19 6a8 8 0 0 1 0 12",
        ),
        "volume-low" => (Stroke, "M11 5L6 9H3v6h3l5 4z"),
        "volume-high" => (
            Stroke,
            "M11 5L6 9H3v6h3l5 4z M15.5 9.5a3.5 3.5 0 0 1 0 5M18.5 6.5a8 8 0 0 1 0 11",
        ),
        "volume-muted" => (Stroke, "M11 5L6 9H3v6h3l5 4z M16 9.5l5 5M21 9.5l-5 5"),
        "shuffle" => (
            Stroke,
            "M3 7h3c1.7 0 3.2.9 4 2.3l3.9 5.4c.8 1.4 2.3 2.3 4 2.3H21 M18 14l3 3-3 3 \
             M3 17h3c1 0 1.9-.3 2.7-.8M15.3 7.8c.8-.5 1.7-.8 2.7-.8H21 M18 4l3 3-3 3",
        ),
        "repeat" => (
            Stroke,
            "M4 12V9a3 3 0 0 1 3-3h12 M16 3l3 3-3 3 M20 12v3a3 3 0 0 1-3 3H5 M8 21l-3-3 3-3",
        ),
        "repeat-one" => (
            Stroke,
            "M4 12V9a3 3 0 0 1 3-3h12 M16 3l3 3-3 3 M20 12v3a3 3 0 0 1-3 3H5 M8 21l-3-3 3-3 \
             M11.2 10.6l1.2-.8v4.4",
        ),
        "previous" => (Stroke, "M6 5v14 M19 6l-10 6 10 6z"),
        "next" => (Stroke, "M18 5v14 M5 6l10 6-10 6z"),
        "play" => (
            Fill,
            "M8 5.6v12.8a1 1 0 0 0 1.5.86l10-6.4a1 1 0 0 0 0-1.72l-10-6.4A1 1 0 0 0 8 5.6z",
        ),
        "pause" => (
            Fill,
            "M7.7 5h1.2a1.2 1.2 0 0 1 1.2 1.2v11.6a1.2 1.2 0 0 1-1.2 1.2H7.7a1.2 1.2 0 0 1-1.2-1.2V6.2A1.2 1.2 0 0 1 7.7 5z \
             M15.1 5h1.2a1.2 1.2 0 0 1 1.2 1.2v11.6a1.2 1.2 0 0 1-1.2 1.2h-1.2a1.2 1.2 0 0 1-1.2-1.2V6.2a1.2 1.2 0 0 1 1.2-1.2z",
        ),
        // The sidebar's and the phone tabs' glyphs are Jellyfesh Web's.
        "home" => (
            Stroke,
            "M4 11.5L12 5l8 6.5V19a1 1 0 0 1-1 1h-4.5v-5h-5v5H5a1 1 0 0 1-1-1z",
        ),
        // For You: a four-point spark (the web's).
        "spark" => (
            Stroke,
            "M12 3.5c.6 4.4 2.1 5.9 6.5 6.5-4.4.6-5.9 2.1-6.5 6.5-.6-4.4-2.1-5.9-6.5-6.5 4.4-.6 5.9-2.1 6.5-6.5z \
             M18.5 15.5c.3 1.7.8 2.2 2.5 2.5-1.7.3-2.2.8-2.5 2.5-.3-1.7-.8-2.2-2.5-2.5 1.7-.3 2.2-.8 2.5-2.5z",
        ),
        "album" => (
            Stroke,
            "M12 4a8 8 0 1 1 0 16a8 8 0 1 1 0-16z M12 9.5a2.5 2.5 0 1 1 0 5a2.5 2.5 0 1 1 0-5z",
        ),
        "artist" => (
            Stroke,
            "M12 4a4 4 0 1 1 0 8a4 4 0 1 1 0-8z M4.5 20a7.5 7.5 0 0 1 15 0",
        ),
        "song" => (
            Stroke,
            "M9 17.5V6l10-2v11.5 M9 17.5a2.5 2.5 0 1 1-5 0a2.5 2.5 0 1 1 5 0z \
             M19 15.5a2.5 2.5 0 1 1-5 0a2.5 2.5 0 1 1 5 0z",
        ),
        "playlist" => (
            Stroke,
            "M4 6h12M4 11h12M4 16h6 M17 18.5a2 2 0 1 1-4 0a2 2 0 1 1 4 0z M17 18.5V10l4-1",
        ),
        "heart" => (
            Stroke,
            "M12 19.5s-7-4.3-7-9.6A3.9 3.9 0 0 1 12 7.6a3.9 3.9 0 0 1 7 2.3c0 5.3-7 9.6-7 9.6z",
        ),
        "heart-filled" => (
            Fill,
            "M12 19.5s-7-4.3-7-9.6A3.9 3.9 0 0 1 12 7.6a3.9 3.9 0 0 1 7 2.3c0 5.3-7 9.6-7 9.6z",
        ),
        "search" => (Stroke, "M11 4a7 7 0 1 1 0 14a7 7 0 1 1 0-14z M20 20l-4-4"),
        // Settings › Appearance › Language (Jellyfesh Web's).
        "globe" => (
            Stroke,
            "M12 3.5a8.5 8.5 0 1 1 0 17 8.5 8.5 0 0 1 0-17z M3.5 12h17 \
             M12 3.5c2.5 2.3 3.5 5.3 3.5 8.5s-1 6.2-3.5 8.5c-2.5-2.3-3.5-5.3-3.5-8.5s1-6.2 3.5-8.5z",
        ),
        "sources" => (Stroke, "M5 6.5h14v4H5z M5 13.5h14v4H5z M8 8.5h.01 M8 15.5h.01"),
        "plugin" => (
            Stroke,
            "M10 6.5V5.4a2 2 0 0 1 4 0V6.5H17.5a1 1 0 0 1 1 1V11H19.6a2 2 0 0 1 0 4H18.5V18.5a1 1 0 0 1-1 1h-11\
             a1 1 0 0 1-1-1V15H6.4a2 2 0 0 0 0-4H5.5V7.5a1 1 0 0 1 1-1z",
        ),
        "shield" => (
            Stroke,
            "M12 3.5l7 2.6v5.3c0 4.4-2.9 7.6-7 9.1-4.1-1.5-7-4.7-7-9.1V6.1z M12 8.4v4.4 M12 15.8h.01",
        ),
        "switch" => (
            Stroke,
            "M8.5 7h7a5 5 0 0 1 0 10h-7a5 5 0 0 1 0-10z M15.5 9.7a2.3 2.3 0 1 1 0 4.6 2.3 2.3 0 0 1 0-4.6z",
        ),
        "settings" => (
            Stroke,
            "M5 7h9M18 7h1M5 17h3M12 17h7M14 5v4M8 15v4M5 12h5M14 12h5M10 10v4",
        ),
        "file" => (
            Stroke,
            "M6.5 3.5h7.5l4 4V20a.5.5 0 0 1-.5.5h-11A.5.5 0 0 1 6 20V4a.5.5 0 0 1 .5-.5z M14 3.5V8h4 \
             M9.5 13.5v3.5 M9.5 17a1.5 1.5 0 1 1-1.5-1.5h1.5 M9.5 13.5l4-1",
        ),
        "file-add" => (
            Stroke,
            "M6.5 3.5h7.5l4 4V20a.5.5 0 0 1-.5.5h-11A.5.5 0 0 1 6 20V4a.5.5 0 0 1 .5-.5z M14 3.5V8h4 \
             M12 11.2v5.6 M9.2 14h5.6",
        ),
        "library" => (Stroke, "M5 4.5v15M9.5 4.5v15M14 5.5l4.5 13.5"),
        "download" => (Stroke, "M12 4v11 M7.5 10.5L12 15l4.5-4.5 M5 19.5h14"),
        // The mini player: a small window in a screen (Jellyfesh Web's).
        "mini-player" => (Stroke, "M3.5 5.5h17v13h-17z M12 11.5h6v4.5h-6z"),
        "more" => (
            Fill,
            "M5 12a1.5 1.5 0 1 0 3 0a1.5 1.5 0 1 0-3 0z M10.5 12a1.5 1.5 0 1 0 3 0a1.5 1.5 0 1 0-3 0z \
             M16 12a1.5 1.5 0 1 0 3 0a1.5 1.5 0 1 0-3 0z",
        ),
        "drag" => (
            Fill,
            "M8 7a1.3 1.3 0 1 0 2.6 0a1.3 1.3 0 1 0-2.6 0z M13.4 7a1.3 1.3 0 1 0 2.6 0a1.3 1.3 0 1 0-2.6 0z \
             M8 12a1.3 1.3 0 1 0 2.6 0a1.3 1.3 0 1 0-2.6 0z M13.4 12a1.3 1.3 0 1 0 2.6 0a1.3 1.3 0 1 0-2.6 0z \
             M8 17a1.3 1.3 0 1 0 2.6 0a1.3 1.3 0 1 0-2.6 0z M13.4 17a1.3 1.3 0 1 0 2.6 0a1.3 1.3 0 1 0-2.6 0z",
        ),
        "plus" => (Stroke, "M12 5v14M5 12h14"),
        "close" => (Stroke, "M6 6l12 12M18 6L6 18"),
        "check" => (Stroke, "M5 12.5l4.5 4.5L19 7.5"),
        "folder" => (
            Stroke,
            "M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z",
        ),
        // Show in Files: the folder with its front let down.
        "folder-open" => (
            Stroke,
            "M4 18.5V7a2 2 0 0 1 2-2h3.5l2 2H17a2 2 0 0 1 2 2v1.5 \
             M4 18.5l2.3-6.6a2 2 0 0 1 1.9-1.4h11.4a1.3 1.3 0 0 1 1.23 1.73l-1.8 5a2 2 0 0 1-1.88 1.27z",
        ),
        // Sort: three lines, shorter downwards, beside an arrow down.
        "sort" => (
            Stroke,
            "M7 5v14M3.5 15.5L7 19l3.5-3.5 M13 6h7.5M13 12h5.5M13 18h3.5",
        ),
        "up" => (Stroke, "M5 15l7-7 7 7"),
        "down" => (Stroke, "M5 9l7 7 7-7"),
        // Desktop Lyrics' Lock and the mini player's Keep on Top….
        "lock" => (
            Stroke,
            "M7.5 11h9a1.5 1.5 0 0 1 1.5 1.5v6a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 6 18.5v-6A1.5 1.5 0 0 1 7.5 11z \
             M8.5 11V8a3.5 3.5 0 0 1 7 0v3",
        ),
        "pin" => (Stroke, "M8 4.5h8 M9.5 4.5v6L6.5 14.5h11l-3-4v-6 M12 14.5V20"),
        "trash" => (Stroke, "M5 7h14 M10 7V5h4v2 M7 7l1 12h8l1-12"),
        "info" => (Stroke, "M12 4a8 8 0 1 1 0 16a8 8 0 1 1 0-16z M12 11v5 M12 8v.01"),
        // The web's: a source that has nothing to show (Discover).
        "alert" => (Stroke, "M12 4 21 19.5H3zM12 10v4.5M12 17h.01"),
        "play-next" => (Stroke, "M4 6h10M4 11h10M4 16h6 M17 13v6M14 16h6"),
        "play-last" => (Stroke, "M4 6h16M4 11h16M4 16h6 M17 15v6M14 18h6"),
        "clear" => (Stroke, "M4 6h16M4 12h10M4 18h7 M15.5 14.5l5 5M20.5 14.5l-5 5"),
        "link" => (
            Stroke,
            "M14 5h5v5M19 5l-8 8 M10 6H6a1 1 0 0 0-1 1v11a1 1 0 0 0 1 1h11a1 1 0 0 0 1-1v-4",
        ),
        "refresh" => (Stroke, "M19 12a7 7 0 1 1-2.05-4.95 M19 4v4h-4"),
        // Output and remote devices (ADR-0018), by kind.
        "device-speaker" => (
            Stroke,
            "M7.5 3h9A1.5 1.5 0 0 1 18 4.5v15a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 6 19.5v-15A1.5 1.5 0 0 1 7.5 3z \
             M12 11a3.5 3.5 0 1 1 0 7a3.5 3.5 0 1 1 0-7z M12 6.5v.01",
        ),
        "device-computer" => (
            Stroke,
            "M5 5h14a1 1 0 0 1 1 1v9a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1z M9 20h6M12 16v4",
        ),
        "device-phone" => (
            Stroke,
            "M8 3h8a1.5 1.5 0 0 1 1.5 1.5v15A1.5 1.5 0 0 1 16 21H8a1.5 1.5 0 0 1-1.5-1.5v-15A1.5 1.5 0 0 1 8 3z \
             M11 18h2",
        ),
        "device-tv" => (
            Stroke,
            "M4 7h16a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V8a1 1 0 0 1 1-1z M8 3l4 4 4-4",
        ),
        "device-car" => (
            Stroke,
            "M5 16v2.5M19 16v2.5 M4 16h16v-3.5l-2-5.5H6l-2 5.5z M4 12.5h16 \
             M7.5 14.2v.01M16.5 14.2v.01",
        ),
        "device-other" => (
            Stroke,
            "M12 4a8 8 0 1 1 0 16a8 8 0 1 1 0-16z M12 9a3 3 0 1 1 0 6a3 3 0 1 1 0-6z",
        ),
        "devices" => (
            Stroke,
            "M4 5h11a1 1 0 0 1 1 1v7a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1z M6 18h7 \
             M18.5 9h2a.5.5 0 0 1 .5.5v9a.5.5 0 0 1-.5.5h-2a.5.5 0 0 1-.5-.5v-9a.5.5 0 0 1 .5-.5z",
        ),
        "stop" => (Stroke, "M7 7h10v10H7z"),
        // Radio (ADR-0035): a point sending waves both ways (the web's).
        "radio" => (
            Stroke,
            "M12 10.75a1.25 1.25 0 1 1 0 2.5a1.25 1.25 0 1 1 0-2.5z M8.75 8.5a5 5 0 0 0 0 7 \
             M15.25 8.5a5 5 0 0 1 0 7 M5.75 5.75a9 9 0 0 0 0 12.5 M18.25 5.75a9 9 0 0 1 0 12.5",
        ),
        // Now Playing's vinyl record (ADR-0038): a disc, a groove on each side,
        // and its label (the web's).
        "vinyl" => (
            Stroke,
            "M12 3.5a8.5 8.5 0 1 1 0 17a8.5 8.5 0 1 1 0-17z M12 9.5a2.5 2.5 0 1 1 0 5a2.5 2.5 0 1 1 0-5z \
             M16.2 7.8a6 6 0 0 1 1.8 4.2 M7.8 16.2a6 6 0 0 1-1.8-4.2",
        ),
        // Show Translations (ADR-0038): a character beside an A (the web's).
        "translate" => (
            Stroke,
            "M4 5.5h7.5 M7.75 4v1.5 M5.5 5.5c.9 2.9 2.8 5 5.5 6 M10 5.5c-.9 2.9-2.8 5-5.5 6 \
             M12.5 20l3.75-9 3.75 9 M13.9 16.8h4.7",
        ),
        _ => return None,
    })
}

thread_local! {
    static PATHS: RefCell<HashMap<String, Option<(Mode, gsk::Path)>>> = RefCell::new(HashMap::new());
}

fn path(name: &str) -> Option<(Mode, gsk::Path)> {
    PATHS.with(|p| {
        p.borrow_mut()
            .entry(name.to_owned())
            .or_insert_with(|| {
                let (mode, d) = data(name)?;
                match gsk::Path::parse(d) {
                    Ok(path) => Some((mode, path)),
                    Err(e) => {
                        tracing::warn!("glyph {name}: {e}");
                        None
                    }
                }
            })
            .clone()
    })
}

/// A shape on its way to another.
#[derive(Debug, Clone)]
pub struct Turning {
    /// The one that goes.
    from: String,
    how: How,
    ms: f64,
}

#[derive(Debug, Clone, Copy)]
enum How {
    /// A heart that is given (true) or taken away.
    Pops(Pop, bool),
    Changes(Drive),
}

impl Turning {
    fn shapes(&self) -> Option<Shapes> {
        match self.how {
            How::Pops(pop, given) => pop.at(given, self.ms),
            How::Changes(drive) => motion::changing(drive, self.ms),
        }
    }
}

mod imp {
    use super::*;

    #[derive(Debug, Default)]
    pub struct Glyph {
        pub name: RefCell<String>,
        pub size: Cell<i32>,
        pub turning: RefCell<Option<Turning>>,
        pub frames: Frames,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Glyph {
        const NAME: &'static str = "JfGlyph";
        type Type = super::Glyph;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_css_name("glyph");
            klass.set_accessible_role(gtk::AccessibleRole::Presentation);
        }
    }

    impl ObjectImpl for Glyph {
        fn constructed(&self) {
            self.parent_constructed();
            self.size.set(20);
            self.obj().set_can_target(false);
        }
    }

    impl WidgetImpl for Glyph {
        fn measure(&self, _orientation: gtk::Orientation, _for_size: i32) -> (i32, i32, i32, i32) {
            let s = self.size.get();
            (s, s, -1, -1)
        }

        fn unmap(&self) {
            self.frames.stop();
            self.turning.take();
            self.parent_unmap();
        }

        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let turning = self.turning.borrow();
            let shapes = turning.as_ref().and_then(|t| Some((t, t.shapes()?)));
            let Some((turning, shapes)) = shapes else {
                self.draw(snapshot, &self.name.borrow(), 1.0, 1.0);
                return;
            };
            if shapes.old > 0.0 {
                self.draw(snapshot, &turning.from, shapes.old, shapes.scale);
            }
            if shapes.new > 0.0 {
                self.draw(snapshot, &self.name.borrow(), shapes.new, shapes.scale);
            }
        }
    }

    impl Glyph {
        /// Draws the glyph `name`, `shown` of it, `grown` times as large.
        fn draw(&self, snapshot: &gtk::Snapshot, name: &str, shown: f64, grown: f64) {
            let widget = self.obj();
            let size = self.size.get() as f32 * grown as f32;
            let color = widget.color();
            let color = color.with_alpha(color.alpha() * shown as f32);
            let Some(shape) = super::shape(name, size, &color) else {
                return;
            };
            let (w, h) = (widget.width() as f32, widget.height() as f32);
            snapshot.save();
            snapshot.translate(&graphene::Point::new((w - size) / 2.0, (h - size) / 2.0));
            snapshot.append_node(&shape);
            snapshot.restore();
        }
    }
}

/// What makes a glyph look as it does: its name, its size and its colour.
type Look = (String, [u32; 5]);

thread_local! {
    /// The shapes that were drawn. A list has the same heart in every row, and a
    /// renderer that has drawn one shape knows it again.
    static SHAPES: RefCell<HashMap<Look, gsk::RenderNode>> = RefCell::new(HashMap::new());
}

/// Enough for every glyph in the colours of a theme; those of a colour that changes
/// are let go.
const SHAPES_KEPT: usize = 400;

fn shape(name: &str, size: f32, color: &gdk::RGBA) -> Option<gsk::RenderNode> {
    let look = [size, color.red(), color.green(), color.blue(), color.alpha()];
    let look: Look = (name.to_owned(), look.map(f32::to_bits));
    if let Some(shape) = SHAPES.with(|s| s.borrow().get(&look).cloned()) {
        return Some(shape);
    }
    let (mode, path) = path(name)?;
    let snapshot = gtk::Snapshot::new();
    snapshot.scale(size / 24.0, size / 24.0);
    match mode {
        Mode::Stroke => {
            let stroke = gsk::Stroke::new(1.75);
            stroke.set_line_cap(gsk::LineCap::Round);
            stroke.set_line_join(gsk::LineJoin::Round);
            snapshot.append_stroke(&path, &stroke, color);
        }
        Mode::Fill => snapshot.append_fill(&path, gsk::FillRule::Winding, color),
    }
    let shape = snapshot.to_node()?;
    SHAPES.with(|s| {
        let mut shapes = s.borrow_mut();
        if shapes.len() >= SHAPES_KEPT {
            shapes.clear();
        }
        shapes.insert(look, shape.clone());
    });
    Some(shape)
}

glib::wrapper! {
    /// A Misty glyph drawn in the widget's CSS colour.
    pub struct Glyph(ObjectSubclass<imp::Glyph>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Glyph {
    pub fn new(name: &str, size: i32) -> Glyph {
        let g: Glyph = glib::Object::new();
        g.imp().size.set(size);
        g.set_name_glyph(name);
        g
    }

    /// Changes the glyph at once; redraws only when it differs.
    pub fn set_name_glyph(&self, name: &str) {
        if *self.imp().name.borrow() != name {
            *self.imp().name.borrow_mut() = name.to_owned();
            self.imp().frames.stop();
            self.imp().turning.take();
            self.queue_draw();
        }
    }

    /// Lets the glyph change into `name` (Repeat and Repeat One, a speaker and a
    /// muted one).
    pub fn turn_to(&self, name: &str) {
        self.turn(name, How::Changes(motion::shape(style::movement())));
    }

    /// Lets a heart that is given (or a mark that something is done) spring up as
    /// `name`, or one that is taken away shrink first.
    pub fn pop_to(&self, name: &str, given: bool) {
        self.turn(name, How::Pops(motion::pop(style::movement(), given), given));
    }

    fn turn(&self, name: &str, how: How) {
        let imp = self.imp();
        let from = imp.name.borrow().clone();
        if from == name {
            return;
        }
        self.set_name_glyph(name);
        let turning = Turning { from, how, ms: 0.0 };
        if !self.is_mapped() || turning.shapes().is_none() {
            return;
        }
        *imp.turning.borrow_mut() = Some(turning);
        imp.frames.run(self, |glyph, ms| {
            let imp = glyph.imp();
            let mut turning = imp.turning.borrow_mut();
            let more = turning.as_mut().is_some_and(|t| {
                t.ms += ms;
                t.shapes().is_some()
            });
            if !more {
                turning.take();
                imp.frames.ended();
            }
            glyph.queue_draw();
            more
        });
    }

    pub fn glyph_name(&self) -> String {
        self.imp().name.borrow().clone()
    }

    pub fn set_pixel_size(&self, size: i32) {
        if self.imp().size.get() != size {
            self.imp().size.set(size);
            self.queue_resize();
        }
    }
}

/// The arrow at the end of a row that opens something.
pub fn forward() -> Glyph {
    let g = Glyph::new("forward", 18);
    g.add_css_class("row-forward");
    g.set_valign(gtk::Align::Center);
    g
}

/// The glyph inside an icon button (`buttons::icon`).
pub fn of(button: &impl IsA<gtk::Widget>) -> Option<Glyph> {
    let child = button.as_ref().first_child()?;
    child.downcast::<Glyph>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_glyph_has_data() {
        for name in [
            "back",
            "vinyl",
            "translate",
            "lyrics",
            "queue",
            "speaker",
            "shuffle",
            "repeat",
            "repeat-one",
            "previous",
            "next",
            "play",
            "pause",
            "home",
            "album",
            "artist",
            "song",
            "playlist",
            "heart",
            "heart-filled",
            "search",
            "sources",
            "more",
            "drag",
            "plus",
            "close",
            "check",
            "folder",
            "folder-open",
            "sort",
            "up",
            "down",
            "lock",
            "pin",
            "trash",
            "info",
            "play-next",
            "play-last",
            "clear",
            "link",
            "refresh",
            "volume-low",
            "volume-high",
            "volume-muted",
            "forward",
            "devices",
            "stop",
            "settings",
            "file",
            "library",
            "download",
            "mini-player",
            "plugin",
            "shield",
            "switch",
            "file-add",
            "alert",
        ] {
            assert!(data(name).is_some(), "{name}");
        }
        assert!(data("nope").is_none());
    }

    #[test]
    fn every_remote_device_kind_has_a_glyph_that_parses() {
        use jf_core::RemoteDeviceKind as K;
        for kind in [K::Computer, K::Smartphone, K::Speaker, K::Tv, K::Car, K::Other] {
            let name = crate::logic::remote::device_glyph(kind);
            let (_, d) = data(name).unwrap_or_else(|| panic!("{name}"));
            assert!(gsk::Path::parse(d).is_ok(), "{name}");
        }
        for name in [
            "devices",
            "stop",
            "link",
            "device-speaker",
            "settings",
            "file",
            "library",
            "download",
            "mini-player",
            "alert",
            "folder-open",
            "sort",
            "up",
            "down",
            "lock",
            "pin",
        ] {
            let (_, d) = data(name).unwrap_or_else(|| panic!("{name}"));
            assert!(gsk::Path::parse(d).is_ok(), "{name}");
        }
    }

    #[test]
    fn every_section_has_a_glyph_that_parses() {
        for section in crate::logic::nav::Section::ALL {
            let name = section.glyph();
            let (_, d) = data(name).unwrap_or_else(|| panic!("{name}"));
            assert!(gsk::Path::parse(d).is_ok(), "{name}");
        }
    }
}
