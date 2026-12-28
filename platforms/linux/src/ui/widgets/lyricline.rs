//! One lyric line. Inactive and line-timed lines are plain text in their CSS
//! colour; the active word-timed line is drawn twice, the second time in the
//! sung colour clipped to the swept region, so the sweep moves smoothly
//! through each word instead of jumping a letter at a time.
//!
//! On one row a line too long for its column shrinks to fit it, down to
//! 60 %, and ends with "…" only past that (Desktop Lyrics, Now Playing's
//! cover), or has its edge fade: clipped at the column's edge and fading out
//! over the last 28 px (the player bar and the mini player, docs/ui.md
//! v0.0.9). The row keeps its height either way.
//!
//! Lines are crisp (ADR-0038): no glow, shadow or blur is drawn under the
//! words; colour alone tells sung from unsung.

use std::cell::{Cell, RefCell};

use gtk::subclass::prelude::*;
use gtk::{gdk, glib, graphene, pango, prelude::*};

use crate::logic::lyricsbar::{EdgeFade, LEAST_FIT, edge_fade, fit};
use crate::logic::sweep::{LineText, Span, sung_spans};

/// Line heights from the lyrics tokens: `lyrics.line` (1.18 in Luminous),
/// and `lyrics.line-cjk-line-height` for Han, Kana and Hangul (TYP-08).
const LINE_HEIGHT: f32 = jf_tokens::lyrics::LINE.line_height;
const LINE_HEIGHT_CJK: f32 = jf_tokens::lyrics::LINE_CJK_LINE_HEIGHT;
/// Room the edge fade's clip leaves above and below the row, for glyphs
/// that reach past it (accents, descenders of tall scripts).
const CLIP_ROOM: f32 = 8.0;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct LyricLine {
        pub text: RefCell<Option<LineText>>,
        pub layout: RefCell<Option<pango::Layout>>,
        pub width: Cell<i32>,
        pub font: RefCell<Option<pango::FontDescription>>,
        pub spans: RefCell<Vec<Vec<Span>>>,
        pub rows: RefCell<Vec<(f32, f32)>>,
        pub sweep: Cell<Option<(usize, f32)>>,
        pub sung: RefCell<Option<gdk::RGBA>>,
        pub rtl: Cell<bool>,
        pub centred: Cell<bool>,
        /// One row (the lyrics bar, Desktop Lyrics).
        pub single: Cell<bool>,
        /// On one row: clipped at the column's edge with a fade instead of
        /// shrinking to fit (the player bar, the mini player).
        pub fade: Cell<bool>,
    }

    impl std::fmt::Debug for LyricLine {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.debug_struct("LyricLine").finish_non_exhaustive()
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for LyricLine {
        const NAME: &'static str = "JfLyricLine";
        type Type = super::LyricLine;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_css_name("lyricline");
            klass.set_accessible_role(gtk::AccessibleRole::Label);
        }
    }

    impl ObjectImpl for LyricLine {}

    impl WidgetImpl for LyricLine {
        fn request_mode(&self) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::HeightForWidth
        }

        fn measure(&self, orientation: gtk::Orientation, for_size: i32) -> (i32, i32, i32, i32) {
            let obj = self.obj();
            match orientation {
                gtk::Orientation::Horizontal => {
                    let layout = obj.make_layout(-1);
                    let (w, _) = layout.pixel_size();
                    let min = if self.single.get() { 0 } else { w.min(120) };
                    (min, w, -1, -1)
                }
                _ => {
                    // One row keeps its height when its line shrinks.
                    let layout = obj.make_layout(if self.single.get() { -1 } else { for_size });
                    let (_, h) = layout.pixel_size();
                    (h, h, -1, -1)
                }
            }
        }

        fn size_allocate(&self, width: i32, _height: i32, _baseline: i32) {
            if width != self.width.get() {
                self.width.set(width);
                self.layout.borrow_mut().take();
            }
        }

        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let obj = self.obj();
            let Some((from, to)) = obj.edge().band else {
                obj.draw(snapshot);
                return;
            };
            // Nothing past the column's edges, and the last stretch fades out.
            let (w, h) = (obj.width() as f32, obj.height() as f32);
            let bounds = graphene::Rect::new(0.0, -CLIP_ROOM, w, h + 2.0 * CLIP_ROOM);
            snapshot.push_clip(&bounds);
            snapshot.push_mask(gtk::gsk::MaskMode::Alpha);
            snapshot.append_linear_gradient(
                &bounds,
                &graphene::Point::new(from as f32, 0.0),
                &graphene::Point::new(to as f32, 0.0),
                &[
                    gtk::gsk::ColorStop::new(0.0, gdk::RGBA::BLACK),
                    gtk::gsk::ColorStop::new(1.0, gdk::RGBA::new(0.0, 0.0, 0.0, 0.0)),
                ],
            );
            snapshot.pop();
            obj.draw(snapshot);
            snapshot.pop();
            snapshot.pop();
        }
    }
}

glib::wrapper! {
    /// A lyric line with a word sweep.
    pub struct LyricLine(ObjectSubclass<imp::LyricLine>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

fn is_cjk(text: &str) -> bool {
    text.chars().any(|c| {
        matches!(c as u32,
            0x3040..=0x30FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xAC00..=0xD7AF | 0xF900..=0xFAFF | 0xFF66..=0xFF9F)
    })
}

/// Shrinks a one-row layout `width` px wide to the size its whole text fits
/// at, as far as it may.
fn fit_layout(layout: &pango::Layout, text: &str, width: i32) {
    let whole = layout.copy();
    whole.set_width(-1);
    whole.set_ellipsize(pango::EllipsizeMode::None);
    whole.set_text(text);
    let mut scale = fit(f64::from(whole.pixel_size().0), f64::from(width));
    // The words' widths are rounded a little differently at each size: a
    // line that is to fit does.
    for _ in 0..4 {
        if scale >= 1.0 {
            return;
        }
        let attrs = pango::AttrList::new();
        attrs.insert(pango::AttrFloat::new_scale(scale));
        whole.set_attributes(Some(&attrs));
        layout.set_attributes(Some(&attrs));
        if scale <= LEAST_FIT || whole.pixel_size().0 <= width {
            return;
        }
        scale = (scale * 0.99).max(LEAST_FIT);
    }
}

impl LyricLine {
    pub fn new(text: LineText) -> LyricLine {
        let l: LyricLine = glib::Object::new();
        l.update_property(&[gtk::accessible::Property::Label(&text.text)]);
        l.imp()
            .rtl
            .set(pango::find_base_dir(&text.text) == pango::Direction::Rtl);
        *l.imp().text.borrow_mut() = Some(text);
        l
    }

    /// Whether the line reads right to left (it starts at the right edge).
    pub fn is_rtl(&self) -> bool {
        self.imp().rtl.get()
    }

    /// Keeps the line on one row, shrunk when it does not fit (the lyrics
    /// bar and Desktop Lyrics).
    pub fn set_single_line(&self, single: bool) {
        let imp = self.imp();
        if imp.single.replace(single) != single {
            imp.layout.borrow_mut().take();
            self.queue_resize();
        }
    }

    /// On one row, clips the line at its column's edge with a fade instead
    /// of shrinking it (the player bar and the mini player).
    pub fn set_edge_fade(&self, fade: bool) {
        let imp = self.imp();
        if imp.fade.replace(fade) != fade {
            imp.layout.borrow_mut().take();
            self.queue_resize();
        }
    }

    /// Whether the line runs past its column's edge, fading out there.
    fn fades(&self) -> bool {
        let imp = self.imp();
        imp.single.get() && imp.fade.get()
    }

    /// Where the line sits in its column, and its fade when it is too long
    /// (only with the edge fade on).
    fn edge(&self) -> EdgeFade {
        if !self.fades() {
            return EdgeFade { x: 0.0, band: None };
        }
        let width = f64::from(self.layout().pixel_size().0);
        edge_fade(width, f64::from(self.width()), self.imp().rtl.get())
    }

    /// Centres the line (the Lyrics alignment setting) instead of starting
    /// it at the start edge.
    pub fn set_centred(&self, centred: bool) {
        let imp = self.imp();
        if imp.centred.replace(centred) != centred {
            imp.layout.borrow_mut().take();
            self.queue_resize();
        }
    }

    /// The sweep: the current word and its progress, or `None` (unsung).
    pub fn set_sweep(&self, sweep: Option<(usize, f32)>, sung: &gdk::RGBA) {
        let imp = self.imp();
        if imp.sweep.get() != sweep || imp.sung.borrow().as_ref() != Some(sung) {
            imp.sweep.set(sweep);
            *imp.sung.borrow_mut() = Some(*sung);
            self.queue_draw();
        }
    }

    fn make_layout(&self, width: i32) -> pango::Layout {
        let text = self.imp().text.borrow();
        let text = text.as_ref().map_or("", |t| t.text.as_str());
        let layout = self.create_pango_layout(Some(text));
        layout.set_wrap(pango::WrapMode::WordChar);
        // The edge fade keeps the whole line on one unbroken row.
        let fades = self.fades();
        if self.imp().single.get() && !fades {
            layout.set_ellipsize(pango::EllipsizeMode::End);
        }
        if width > 0 && !fades {
            layout.set_width(width * pango::SCALE);
        }
        if self.imp().single.get() && width > 0 && !fades {
            fit_layout(&layout, text, width);
        }
        if self.imp().centred.get() {
            layout.set_alignment(pango::Alignment::Center);
        }
        layout.set_line_spacing(if is_cjk(text) {
            LINE_HEIGHT_CJK
        } else {
            LINE_HEIGHT
        });
        layout
    }

    /// The layout for the allocated width, rebuilt when the width or font
    /// changes, with each word's position measured once.
    fn layout(&self) -> pango::Layout {
        let imp = self.imp();
        let font = self.pango_context().font_description();
        if *imp.font.borrow() != font {
            *imp.font.borrow_mut() = font;
            imp.layout.borrow_mut().take();
        }
        if let Some(l) = imp.layout.borrow().as_ref() {
            return l.clone();
        }
        let layout = self.make_layout(self.width());
        self.measure_words(&layout);
        *imp.layout.borrow_mut() = Some(layout.clone());
        layout
    }

    fn measure_words(&self, layout: &pango::Layout) {
        let imp = self.imp();
        let mut rows: Vec<(f32, f32)> = Vec::new();
        let mut iter = layout.iter();
        loop {
            let (_, logical) = iter.line_extents();
            rows.push((
                logical.y() as f32 / pango::SCALE as f32,
                logical.height() as f32 / pango::SCALE as f32,
            ));
            if !iter.next_line() {
                break;
            }
        }
        let text = imp.text.borrow();
        let mut spans = Vec::new();
        if let Some(t) = text.as_ref() {
            for range in &t.words {
                let mut word: Vec<Span> = Vec::new();
                for (offset, _) in t.text[range.clone()].char_indices() {
                    let index = i32::try_from(range.start + offset).unwrap_or(i32::MAX);
                    let r = layout.index_to_pos(index);
                    let (x, w) = (r.x() as f32, r.width() as f32);
                    let (x0, x1) = if w < 0.0 { (x + w, x) } else { (x, x + w) };
                    let (x0, x1) = (x0 / pango::SCALE as f32, x1 / pango::SCALE as f32);
                    let y = r.y() as f32 / pango::SCALE as f32;
                    let line = rows.iter().rposition(|(ry, _)| *ry <= y + 0.5).unwrap_or(0);
                    match word.iter_mut().find(|s| s.line == line) {
                        Some(s) => {
                            s.x0 = s.x0.min(x0);
                            s.x1 = s.x1.max(x1);
                        }
                        None => word.push(Span { line, x0, x1 }),
                    }
                }
                spans.push(word);
            }
        }
        *imp.spans.borrow_mut() = spans;
        *imp.rows.borrow_mut() = rows;
    }

    /// How far down a line that shrank to fit its row is drawn: in the
    /// middle of the row.
    fn drop(&self) -> f32 {
        if !self.imp().single.get() || self.fades() {
            return 0.0;
        }
        let height = self.layout().pixel_size().1;
        ((self.height() - height) / 2).max(0) as f32
    }

    fn draw(&self, snapshot: &gtk::Snapshot) {
        let (x, y) = (self.edge().x as f32, self.drop());
        if x != 0.0 || y != 0.0 {
            snapshot.save();
            snapshot.translate(&graphene::Point::new(x, y));
            self.draw_text(snapshot);
            snapshot.restore();
        } else {
            self.draw_text(snapshot);
        }
    }

    fn draw_text(&self, snapshot: &gtk::Snapshot) {
        let layout = self.layout();
        let base = self.color();
        snapshot.append_layout(&layout, &base);
        let imp = self.imp();
        let Some((word, progress)) = imp.sweep.get() else {
            return;
        };
        let Some(sung) = *imp.sung.borrow() else { return };
        let lit = sung_spans(&imp.spans.borrow(), Some(word), progress, imp.rtl.get());
        let rows = imp.rows.borrow();
        for span in lit {
            let Some((y, h)) = rows.get(span.line) else {
                continue;
            };
            snapshot.push_clip(&graphene::Rect::new(span.x0, *y, span.x1 - span.x0, *h));
            snapshot.append_layout(&layout, &sung);
            snapshot.pop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::is_cjk;

    #[test]
    fn detects_cjk_for_line_height() {
        assert!(is_cjk("清晨把港湾折进光里"));
        assert!(is_cjk("ひかり"));
        assert!(!is_cjk("Morning folds the harbour"));
    }
}
