//! A list row's text (docs/ui.md, "Rows, glass and Misty 1.2", v0.0.10):
//! the title over the line under it and, on a song row from 720 px of row
//! width, the album in a column of its own, the title taking 1.4 parts of
//! the room and the album 1, so the albums line up down a list.
//!
//! A song's line comes in two versions, "Artist · Album" and "Artist" (the
//! album then has its column), and the row's width picks one as it is laid
//! out: nothing changes its text during layout.

use std::cell::Cell;

use gtk::subclass::prelude::*;
use gtk::{glib, prelude::*};

use crate::logic::rows::{album_column, song_columns};

/// Between the title and the line under it.
const LINE_SPACING: i32 = 2;
/// Between the title's column and the album's.
const ALBUM_GAP: i32 = 12;

mod imp {
    use super::*;

    #[derive(Debug, Default)]
    pub struct RowText {
        pub title: gtk::Label,
        /// "Artist · Album", or a plain line.
        pub line: gtk::Label,
        /// "Artist", while the album has its column.
        pub line_wide: gtk::Label,
        pub album: gtk::Label,
        pub has_line: Cell<bool>,
        /// A song row whose album may take a column of its own.
        pub has_album: Cell<bool>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for RowText {
        const NAME: &'static str = "JfRowText";
        type Type = super::RowText;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_css_name("rowtext");
        }
    }

    impl ObjectImpl for RowText {
        fn constructed(&self) {
            self.parent_constructed();
            let obj = self.obj();
            for (label, classes) in [
                (&self.title, &["row-title"][..]),
                (&self.line, &["row-subtitle", "row-names"][..]),
                (&self.line_wide, &["row-subtitle", "row-names"][..]),
                (&self.album, &["row-subtitle", "row-album"][..]),
            ] {
                label.set_xalign(0.0);
                label.set_ellipsize(gtk::pango::EllipsizeMode::End);
                label.set_single_line_mode(true);
                for class in classes {
                    label.add_css_class(class);
                }
                label.set_parent(&*obj);
            }
            self.line_wide.set_child_visible(false);
            self.album.set_child_visible(false);
            // A name is underlined while the pointer is over it.
            for label in [&self.line, &self.line_wide, &self.album] {
                crate::ui::rows::underline_hovered(label);
            }
        }

        fn dispose(&self) {
            while let Some(child) = self.obj().first_child() {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for RowText {
        fn measure(&self, orientation: gtk::Orientation, _for_size: i32) -> (i32, i32, i32, i32) {
            let size = |label: &gtk::Label| {
                let (min, natural, _, _) = label.measure(orientation, -1);
                (min, natural)
            };
            let title = size(&self.title);
            let line = if self.has_line.get() {
                size(&self.line)
            } else {
                (0, 0)
            };
            if orientation == gtk::Orientation::Horizontal {
                let wide = if self.has_line.get() {
                    size(&self.line_wide)
                } else {
                    (0, 0)
                };
                return (title.0.max(line.0).max(wide.0), title.1.max(line.1), -1, -1);
            }
            let gap = if self.has_line.get() { LINE_SPACING } else { 0 };
            let album = if self.has_album.get() {
                size(&self.album)
            } else {
                (0, 0)
            };
            (
                (title.0 + gap + line.0).max(album.0),
                (title.1 + gap + line.1).max(album.1),
                -1,
                -1,
            )
        }

        fn size_allocate(&self, width: i32, height: i32, _baseline: i32) {
            let obj = self.obj();
            // The row's own width: its content and its padding (`space.s3`
            // each side, style.css).
            let row_width = obj
                .parent()
                .map_or(width, |p| p.width() + 2 * jf_tokens::space::S3 as i32);
            let wide = self.has_album.get() && album_column(row_width);
            let has_line = self.has_line.get();
            let (line, other) = if wide {
                (&self.line_wide, &self.line)
            } else {
                (&self.line, &self.line_wide)
            };
            line.set_child_visible(has_line);
            other.set_child_visible(false);
            self.album.set_child_visible(wide);
            let (text_width, album_width) = if wide {
                song_columns(width, ALBUM_GAP)
            } else {
                (width, 0)
            };
            let rtl = obj.direction() == gtk::TextDirection::Rtl;
            // As wide as its words at most: in a wider label, words written from right to left
            // stand at the far end, away from the artwork.
            let place = |child: &gtk::Label, x: i32, y: i32, w: i32, h: i32| {
                let w = child.measure(gtk::Orientation::Horizontal, -1).1.min(w);
                let x = if rtl { width - x - w } else { x };
                child.size_allocate(&gtk::Allocation::new(x, y, w, h), -1);
            };
            let height_of = |label: &gtk::Label, w: i32| {
                let _ = label.measure(gtk::Orientation::Horizontal, -1);
                label.measure(gtk::Orientation::Vertical, w).1
            };
            let title_height = height_of(&self.title, text_width);
            let line_height = if has_line { height_of(line, text_width) } else { 0 };
            let gap = if has_line { LINE_SPACING } else { 0 };
            let top = ((height - title_height - gap - line_height) / 2).max(0);
            place(&self.title, 0, top, text_width, title_height);
            if has_line {
                place(line, 0, top + title_height + gap, text_width, line_height);
            }
            if wide {
                let album_height = height_of(&self.album, album_width);
                let y = ((height - album_height) / 2).max(0);
                place(&self.album, text_width + ALBUM_GAP, y, album_width, album_height);
            }
        }
    }
}

glib::wrapper! {
    pub struct RowText(ObjectSubclass<imp::RowText>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Default for RowText {
    fn default() -> Self {
        glib::Object::new()
    }
}

impl RowText {
    pub fn set_title(&self, title: &str) {
        self.imp().title.set_text(title);
    }

    /// No words for now; the lines keep their places.
    pub fn blank(&self) {
        let imp = self.imp();
        for label in [&imp.title, &imp.line, &imp.line_wide, &imp.album] {
            label.set_text("");
        }
    }

    /// A plain line under the title (an album's artist, a playlist's
    /// count), or none.
    pub fn set_plain_line(&self, line: &str) {
        let imp = self.imp();
        imp.line.set_text(line);
        imp.line_wide.set_text("");
        imp.album.set_text("");
        self.set_lines(!line.is_empty(), false);
    }

    /// A song's names as Pango markup, whose links take no Tab stop:
    /// `narrow` under the title ("Artist · Album"), and `wide` with the
    /// album in its column from 720 px of row width (`album`, `None` when
    /// the row leaves the album out).
    pub fn set_song_lines(&self, narrow: &str, wide: &str, album: Option<&str>) {
        let imp = self.imp();
        for (label, markup) in [
            (&imp.line, narrow),
            (&imp.line_wide, wide),
            (&imp.album, album.unwrap_or_default()),
        ] {
            label.set_markup(markup);
            crate::ui::rows::without_tab_stop(label);
        }
        self.set_lines(!narrow.is_empty(), album.is_some_and(|a| !a.is_empty()));
    }

    /// The labels that may hold links.
    pub fn link_labels(&self) -> [gtk::Label; 3] {
        let imp = self.imp();
        [imp.line.clone(), imp.line_wide.clone(), imp.album.clone()]
    }

    fn set_lines(&self, has_line: bool, has_album: bool) {
        let imp = self.imp();
        // Both are kept, whichever changed.
        let line_changed = imp.has_line.replace(has_line) != has_line;
        let changed = imp.has_album.replace(has_album) != has_album || line_changed;
        if !has_line {
            imp.line.set_child_visible(false);
            imp.line_wide.set_child_visible(false);
        }
        if !has_album {
            imp.album.set_child_visible(false);
        }
        if changed {
            self.queue_resize();
        }
    }
}
