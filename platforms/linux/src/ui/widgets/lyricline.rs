//! One lyric line. Inactive and line-timed lines are plain text in their CSS
//! colour; the active word-timed line is drawn twice, the second time in the
//! sung colour clipped to the swept region, so the sweep moves smoothly
//! through each word instead of jumping a letter at a time. With Gradual
//! Change (ADR-0051) the sung part ends in a soft edge, and what was sung of a
//! line that is no longer the current one fades instead of going at once.
//!
//! On one row a line too long for its column shrinks to fit it, down to
//! 60 %, and ends with "…" only past that (Desktop Lyrics, Now Playing's
//! cover), or has its edge fade: clipped at the column's edge and fading out
//! over the last 28 px (the player bar and the mini player, docs/ui.md
//! v0.0.9). The row keeps its height either way.
//!
//! Lines are crisp (ADR-0038): no glow, shadow or blur is drawn under the
//! words; colour alone tells sung from unsung. Where the words rise and swell
//! (ADR-0059, `logic::words`), the current line draws each of them by itself,
//! from the glyphs its one layout gave it: nothing else moves for it, and no
//! line is laid out again.

use std::cell::{Cell, RefCell};
use std::cmp::Ordering;
use std::rc::Rc;

use adw::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, glib, graphene, pango};
use jf_core::Cursor;

use crate::logic::lyricsbar::{EdgeFade, LEAST_FIT, edge_fade, fit};
use crate::logic::motion::FLUID;
use crate::logic::sweep::{LineText, SoftSpan, Span, soft_spans};
use crate::logic::words::{Effects, WordTime};

/// Line heights from the lyrics tokens: `lyrics.line` (1.18 in Luminous),
/// and `lyrics.line-cjk-line-height` for Han, Kana and Hangul (TYP-08).
const LINE_HEIGHT: f32 = jf_tokens::lyrics::LINE.line_height;
const LINE_HEIGHT_CJK: f32 = jf_tokens::lyrics::LINE_CJK_LINE_HEIGHT;
/// Room the edge fade's clip leaves above and below the row, for glyphs
/// that reach past it (accents, descenders of tall scripts).
const CLIP_ROOM: f32 = 8.0;
/// The width of the edge of what is sung without Gradual Change, in px: none, but
/// enough to tell which way the line reads.
const SHARP: f32 = 0.01;
/// Room beside a word that is half sung, for what its letters reach into the
/// space around it, as a share of the text's size.
const INK_ROOM: f32 = 0.3;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct LyricLine {
        /// Gradual Change: the sung part's edge is soft.
        pub soft: Cell<bool>,
        /// What the sung part has given up of itself, 0 to 1, while it fades.
        pub faded: Cell<f64>,
        pub fading: RefCell<Option<adw::TimedAnimation>>,
        pub text: RefCell<Option<LineText>>,
        pub layout: RefCell<Option<pango::Layout>>,
        pub width: Cell<i32>,
        /// The size of its letters in px; 0 leaves it to the stylesheet.
        pub size: Cell<f64>,
        pub font: RefCell<Option<pango::FontDescription>>,
        pub spans: RefCell<Vec<Vec<Span>>>,
        pub rows: RefCell<Vec<(f32, f32)>>,
        pub sweep: Cell<Option<(usize, f32)>>,
        pub sung: RefCell<Option<gdk::RGBA>>,
        /// When each word is sung, and what it does then.
        pub times: RefCell<Vec<WordTime>>,
        pub effects: Cell<Effects>,
        /// Where the song was when the words were drawn last, in ms.
        pub at: Cell<f64>,
        pub moving: Cell<bool>,
        /// The words by themselves, from the layout they were made for.
        pub(super) apart: RefCell<Option<(pango::Layout, Rc<Vec<Word>>)>>,
        /// What share of its font's size the text has, which shrinks on one row.
        pub size_kept: Cell<f64>,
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
        fn unmap(&self) {
            // Nobody sees the rest of a fade.
            if let Some(fading) = self.fading.take() {
                fading.skip();
            }
            self.parent_unmap();
        }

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
/// at, as far as it may, and says to what share of its size.
fn fit_layout(layout: &pango::Layout, text: &str, width: i32) -> f64 {
    let whole = layout.copy();
    whole.set_width(-1);
    whole.set_ellipsize(pango::EllipsizeMode::None);
    whole.set_text(text);
    let mut scale = fit(f64::from(whole.pixel_size().0), f64::from(width));
    // The words' widths are rounded a little differently at each size: a
    // line that is to fit does.
    for _ in 0..4 {
        if scale >= 1.0 {
            return 1.0;
        }
        let attrs = pango::AttrList::new();
        attrs.insert(pango::AttrFloat::new_scale(scale));
        whole.set_attributes(Some(&attrs));
        layout.set_attributes(Some(&attrs));
        if scale <= LEAST_FIT || whole.pixel_size().0 <= width {
            return scale;
        }
        scale = (scale * 0.99).max(LEAST_FIT);
    }
    scale
}

/// Letters that keep their shape when they stand apart: not those of a script
/// that joins them, whose word swells as one.
fn stands_apart(script: pango::Script) -> bool {
    use pango::Script::{
        Armenian, Common, Cyrillic, Georgian, Greek, Han, Hangul, Hebrew, Hiragana, Inherited, Katakana,
        Latin,
    };
    matches!(
        script,
        Latin
            | Greek
            | Cyrillic
            | Armenian
            | Georgian
            | Hebrew
            | Han
            | Hiragana
            | Katakana
            | Hangul
            | Common
            | Inherited
    )
}

/// Glyphs in their places in the layout, which are drawn as one.
#[derive(Default)]
struct Ink {
    runs: Vec<(pango::Font, pango::GlyphString, graphene::Point)>,
    /// What was drawn last, unsung and sung.
    drawn: RefCell<[Option<(gdk::RGBA, gtk::gsk::RenderNode)>; 2]>,
}

impl Ink {
    /// The glyphs in `colour`, made again only for another one.
    fn node(&self, sung: bool, colour: &gdk::RGBA) -> Option<gtk::gsk::RenderNode> {
        let drawn = &mut self.drawn.borrow_mut()[usize::from(sung)];
        if let Some((_, node)) = drawn.as_ref().filter(|(was, _)| was == colour) {
            return Some(node.clone());
        }
        let snapshot = gtk::Snapshot::new();
        for (font, glyphs, at) in &self.runs {
            if let Some(text) = gtk::gsk::TextNode::new(font, glyphs, colour, at) {
                snapshot.append_node(text);
            }
        }
        let node = snapshot.to_node()?;
        *drawn = Some((*colour, node.clone()));
        Some(node)
    }

    fn draw(&self, snapshot: &gtk::Snapshot, sung: bool, colour: &gdk::RGBA) {
        if let Some(node) = self.node(sung, colour) {
            snapshot.append_node(&node);
        }
    }
}

/// One letter of a word, or what its script draws as one.
struct Letter {
    /// Where its characters are in the line's text.
    at: usize,
    x0: f32,
    x1: f32,
    ink: Ink,
}

/// The part of a word on one row of its line.
struct Piece {
    row: usize,
    baseline: f32,
    x0: f32,
    x1: f32,
    ink: Ink,
    letters: Vec<Letter>,
}

/// A word by itself, as the layout set it.
#[derive(Default)]
struct Word {
    pieces: Vec<Piece>,
    /// Its letters do not stand alone: the word swells as one.
    joined: bool,
}

impl Word {
    /// Its part on `row`, with room from `x0` to `x1` too.
    fn piece(&mut self, row: usize, baseline: f32, x0: f32, x1: f32) -> &mut Piece {
        let at = match self.pieces.iter().position(|p| p.row == row) {
            Some(at) => at,
            None => {
                self.pieces.push(Piece {
                    row,
                    baseline,
                    x0,
                    x1,
                    ink: Ink::default(),
                    letters: Vec::new(),
                });
                self.pieces.len() - 1
            }
        };
        let piece = &mut self.pieces[at];
        piece.x0 = piece.x0.min(x0);
        piece.x1 = piece.x1.max(x1);
        piece
    }

    /// How many letters it has, and where one is among them as they are read.
    fn letters(&self) -> usize {
        self.pieces.iter().map(|p| p.letters.len()).sum()
    }

    fn place_of(&self, letter: &Letter) -> usize {
        let all = self.pieces.iter().flat_map(|p| &p.letters);
        all.filter(|other| other.at < letter.at).count()
    }
}

/// A letter's glyphs in a run.
struct Spot {
    word: usize,
    /// Where its characters are in the line's text.
    at: usize,
    glyphs: std::ops::Range<usize>,
    x0: f32,
    x1: f32,
}

/// The letters of a run that begins at `x`, each with the one of `words` (bytes of
/// the line's text) it is in; what is in none, a space, is left out.
fn letters_of(run: &pango::GlyphItem, mut x: f32, words: &[std::ops::Range<usize>]) -> Vec<Spot> {
    let (item, glyphs) = (run.item(), run.glyph_string());
    let (infos, clusters) = (glyphs.glyph_info(), glyphs.log_clusters());
    let mut spots = Vec::new();
    let mut from = 0;
    while from < infos.len() {
        let same = clusters[from..].iter().take_while(|c| **c == clusters[from]);
        let to = from + same.count();
        let width: i32 = infos[from..to].iter().map(|g| g.geometry().width()).sum();
        let (x0, x1) = (x, x + width as f32 / pango::SCALE as f32);
        let at = item.offset() as usize + clusters[from] as usize;
        let word = words.partition_point(|r| r.end <= at);
        if words.get(word).is_some_and(|r| r.contains(&at)) {
            spots.push(Spot {
                word,
                at,
                glyphs: from..to,
                x0,
                x1,
            });
        }
        (x, from) = (x1, to);
    }
    spots
}

/// The glyphs `range` of a run.
fn part_of(run: &pango::GlyphItem, range: std::ops::Range<usize>) -> pango::GlyphString {
    let glyphs = run.glyph_string();
    let mut part = pango::GlyphString::new();
    part.set_size(range.len() as i32);
    let infos = &glyphs.glyph_info()[range.clone()];
    for (to, from) in part.glyph_info_mut().iter_mut().zip(infos) {
        *to = from.clone();
    }
    part.log_clusters_mut()
        .copy_from_slice(&glyphs.log_clusters()[range]);
    part
}

/// The words of a line by themselves: for each of `ranges` (bytes of the layout's
/// text) its glyphs as the layout set them on `rows`, and the letters of one that
/// `swells`.
fn words_apart(
    layout: &pango::Layout,
    ranges: &[std::ops::Range<usize>],
    rows: &[(f32, f32)],
    swells: impl Fn(usize) -> bool,
) -> Vec<Word> {
    const SCALE: f32 = pango::SCALE as f32;
    let mut words: Vec<Word> = ranges.iter().map(|_| Word::default()).collect();
    let mut iter = layout.iter();
    loop {
        if let Some(run) = iter.run_readonly() {
            let (_, place) = iter.run_extents();
            let baseline = iter.baseline() as f32 / SCALE;
            let row = rows.iter().rposition(|(top, _)| *top <= baseline).unwrap_or(0);
            let item = run.item();
            let (font, joined) = (item.analysis().font(), !stands_apart(item.analysis().script()));
            let ink = |glyphs: std::ops::Range<usize>, x: f32| {
                let at = graphene::Point::new(x, baseline);
                (font.clone(), part_of(&run, glyphs), at)
            };
            let spots = letters_of(&run, place.x() as f32 / SCALE, ranges);
            for letters in spots.chunk_by(|a, b| a.word == b.word) {
                let (first, last) = (&letters[0], &letters[letters.len() - 1]);
                let word = &mut words[first.word];
                word.joined |= joined;
                let piece = word.piece(row, baseline, first.x0, last.x1);
                piece
                    .ink
                    .runs
                    .push(ink(first.glyphs.start..last.glyphs.end, first.x0));
                if swells(first.word) {
                    piece.letters.extend(letters.iter().map(|l| Letter {
                        at: l.at,
                        x0: l.x0,
                        x1: l.x1,
                        ink: Ink {
                            runs: vec![ink(l.glyphs.clone(), l.x0)],
                            ..Ink::default()
                        },
                    }));
                }
            }
        }
        if !iter.next_run() {
            break;
        }
    }
    words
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

    /// When the line's words are sung, for what they do then besides lighting.
    pub fn set_times(&self, times: Vec<WordTime>) {
        *self.imp().times.borrow_mut() = times;
        self.imp().apart.take();
    }

    /// Gradual Change: the sung part of a word ends in a soft edge
    /// (`lyrics.sweep-edge`) instead of a sharp one.
    pub fn set_soft_edge(&self, soft: bool) {
        if self.imp().soft.replace(soft) != soft {
            self.queue_draw();
        }
    }

    /// Draws the words of the line, the current one and `index`th of the song, as they
    /// are at `cursor`, `ms` from the song's start: what is sung in `sung`, and what
    /// else they do. True while every frame is to be drawn.
    pub fn sing(&self, effects: Effects, cursor: &Cursor, index: usize, ms: f64, sung: &gdk::RGBA) -> bool {
        let imp = self.imp();
        let lit = effects.lit(cursor, index, imp.times.borrow().len());
        if let Some(fading) = imp.fading.take() {
            fading.pause();
        }
        if imp.effects.replace(effects) != effects {
            imp.apart.take();
        }
        let moving = lit.is_some() && effects.moving(&imp.times.borrow(), ms);
        // One more frame, with everything where it belongs.
        let moved = imp.moving.replace(moving) || moving;
        let was = (imp.sweep.replace(lit), *imp.sung.borrow(), imp.faded.replace(0.0));
        if was != (lit, Some(*sung), 0.0) || (moved && imp.at.get() != ms) {
            imp.at.set(ms);
            *imp.sung.borrow_mut() = Some(*sung);
            self.queue_draw();
        }
        moving || effects.fills(cursor, index, &imp.times.borrow())
    }

    /// The line is no longer the current one: what was sung of it fades over
    /// `ms`, as the line's own colour changes.
    pub fn end_sweep(&self, ms: u32) {
        let imp = self.imp();
        if imp.sweep.get().is_none() || imp.fading.borrow().is_some() {
            return;
        }
        if ms == 0 || !self.is_mapped() {
            imp.sweep.set(None);
            imp.apart.take();
            self.queue_draw();
            return;
        }
        let line = self.downgrade();
        let fade = adw::CallbackAnimationTarget::new(move |t| {
            if let Some(line) = line.upgrade() {
                line.imp().faded.set(FLUID.ease(t));
                line.queue_draw();
            }
        });
        let fading = adw::TimedAnimation::new(self, 0.0, 1.0, ms, fade);
        fading.set_easing(adw::Easing::Linear);
        let line = self.downgrade();
        fading.connect_done(move |_| {
            if let Some(line) = line.upgrade() {
                let imp = line.imp();
                imp.fading.take();
                imp.faded.set(0.0);
                imp.sweep.set(None);
                imp.apart.take();
                line.queue_draw();
            }
        });
        *imp.fading.borrow_mut() = Some(fading.clone());
        fading.play();
    }

    /// Draws the line's letters `px` high instead of at the stylesheet's size.
    pub fn set_size(&self, px: f64) {
        let imp = self.imp();
        if imp.size.replace(px) != px {
            imp.layout.borrow_mut().take();
            self.queue_resize();
        }
    }

    /// The stylesheet's font at the line's size.
    fn font(&self) -> Option<pango::FontDescription> {
        let mut font = self.pango_context().font_description()?;
        let px = self.imp().size.get();
        if px > 0.0 {
            font.set_absolute_size(px * f64::from(pango::SCALE));
        }
        Some(font)
    }

    /// The size of the line's letters, in px.
    fn em(&self) -> f32 {
        let Some(font) = self.font() else {
            return 0.0;
        };
        let size = font.size() as f32 / pango::SCALE as f32;
        if font.is_size_absolute() {
            size
        } else {
            size * 96.0 / 72.0
        }
    }

    fn make_layout(&self, width: i32) -> pango::Layout {
        let text = self.imp().text.borrow();
        let text = text.as_ref().map_or("", |t| t.text.as_str());
        let layout = self.create_pango_layout(Some(text));
        layout.set_font_description(self.font().as_ref());
        layout.set_wrap(pango::WrapMode::WordChar);
        // The edge fade keeps the whole line on one unbroken row.
        let fades = self.fades();
        if self.imp().single.get() && !fades {
            layout.set_ellipsize(pango::EllipsizeMode::End);
        }
        if width > 0 && !fades {
            layout.set_width(width * pango::SCALE);
        }
        let fits = self.imp().single.get() && width > 0 && !fades;
        self.imp().size_kept.set(match fits {
            true => fit_layout(&layout, text, width),
            false => 1.0,
        });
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
        let imp = self.imp();
        let Some(((word, progress), sung)) = imp.sweep.get().zip(*imp.sung.borrow()) else {
            snapshot.append_layout(&layout, &base);
            return;
        };
        let (spans, rtl) = (imp.spans.borrow(), imp.rtl.get());
        let edge = if imp.soft.get() {
            jf_tokens::lyrics::SWEEP_EDGE * self.em()
        } else {
            SHARP
        };
        let (mut lit, edges) = soft_spans(&spans, Some(word), progress, edge, rtl);
        if imp.effects.get().move_any(&imp.times.borrow()) {
            self.draw_words(snapshot, &layout, word, &edges, (base, sung));
            return;
        }
        snapshot.append_layout(&layout, &base);
        lit.extend(edges.iter().filter(|e| e.is_sung()).map(|e| e.span));
        let rows = imp.rows.borrow();
        let area = |span: &Span| {
            let (y, h) = rows.get(span.line)?;
            Some(graphene::Rect::new(span.x0, *y, span.x1 - span.x0, *h))
        };
        // What was sung of a line that is left fades.
        let left = 1.0 - imp.faded.get();
        for area in lit.iter().filter_map(area) {
            snapshot.push_clip(&area);
            fading(snapshot, left, |s| s.append_layout(&layout, &sung));
            snapshot.pop();
        }
        for edge in edges.iter().filter(|e| !e.is_sung() && !e.is_unsung()) {
            let Some(area) = area(&edge.span) else { continue };
            snapshot.push_clip(&area);
            sung_up_to(snapshot, edge, &area, left, |s| s.append_layout(&layout, &sung));
            snapshot.pop();
        }
    }

    /// Draws the line word by word, each as far up and as large as it is now. What was
    /// sung is lit: the words before `word`, and that one up to its `edges`.
    fn draw_words(
        &self,
        snapshot: &gtk::Snapshot,
        layout: &pango::Layout,
        word: usize,
        edges: &[SoftSpan],
        (base, sung): (gdk::RGBA, gdk::RGBA),
    ) {
        let imp = self.imp();
        let words = self.words(layout);
        let (times, effects, ms) = (imp.times.borrow(), imp.effects.get(), imp.at.get());
        let em = f64::from(self.em()) * imp.size_kept.get();
        // Once the line is left the words come down as their light goes.
        let paint = Paint {
            base,
            sung,
            left: 1.0 - imp.faded.get(),
            room: INK_ROOM * em as f32,
        };
        let rows = imp.rows.borrow();
        for (index, (one, time)) in words.iter().zip(times.iter()).enumerate() {
            let up = effects.risen(time, ms) * em * paint.left;
            snapshot.save();
            snapshot.translate(&graphene::Point::new(0.0, -up as f32));
            for piece in &one.pieces {
                let row = rows.get(piece.row).copied().unwrap_or_default();
                let lit = match index.cmp(&word) {
                    Ordering::Less => Lit::All,
                    Ordering::Equal => {
                        let edge = edges.iter().find(|e| e.span.line == piece.row);
                        edge.map_or(Lit::None, |e| Lit::UpTo(*e))
                    }
                    Ordering::Greater => Lit::None,
                };
                let across = (piece.x0, piece.x1);
                if !effects.swelling(time, ms) {
                    paint.draw(snapshot, &piece.ink, across, row, lit);
                    continue;
                }
                let size = |place: usize, of: usize| {
                    let size = effects.swell(time, place, of, ms);
                    1.0 + (size - 1.0) * paint.left
                };
                if one.joined {
                    grown(snapshot, size(0, 1), across, piece.baseline, |s| {
                        paint.draw(s, &piece.ink, across, row, lit);
                    });
                    continue;
                }
                let letters = one.letters();
                for letter in &piece.letters {
                    let across = (letter.x0, letter.x1);
                    let size = size(one.place_of(letter), letters);
                    grown(snapshot, size, across, piece.baseline, |s| {
                        paint.draw(s, &letter.ink, across, row, lit);
                    });
                }
            }
            snapshot.restore();
        }
    }

    /// The line's words by themselves, taken apart once for a layout.
    fn words(&self, layout: &pango::Layout) -> Rc<Vec<Word>> {
        let imp = self.imp();
        if let Some((of, words)) = imp.apart.borrow().as_ref()
            && of == layout
        {
            return words.clone();
        }
        let (text, times, effects) = (imp.text.borrow(), imp.times.borrow(), imp.effects.get());
        let ranges = text.as_ref().map_or(&[][..], |t| &t.words);
        let swells = |word: usize| times.get(word).is_some_and(|t| effects.swells(t));
        let words = Rc::new(words_apart(layout, ranges, &imp.rows.borrow(), swells));
        *imp.apart.borrow_mut() = Some((layout.clone(), words.clone()));
        words
    }
}

/// How much of something is sung.
#[derive(Clone, Copy)]
enum Lit {
    None,
    All,
    UpTo(SoftSpan),
}

/// The colours a line's words are drawn in now.
struct Paint {
    base: gdk::RGBA,
    sung: gdk::RGBA,
    /// How much of what is sung shows: all of it while the line is the current one.
    left: f64,
    /// Room beside letters that are half sung ([`INK_ROOM`]), in px.
    room: f32,
}

impl Paint {
    /// Draws `ink`, which stands from `x0` to `x1` on a row that begins at `top`.
    fn draw(
        &self,
        snapshot: &gtk::Snapshot,
        ink: &Ink,
        (x0, x1): (f32, f32),
        (top, height): (f32, f32),
        lit: Lit,
    ) {
        ink.draw(snapshot, false, &self.base);
        let edge = match lit {
            Lit::None => return,
            Lit::All => None,
            Lit::UpTo(edge) => {
                let span = Span { x0, x1, ..edge.span };
                Some(SoftSpan { span, ..edge }).filter(|e| !e.is_sung())
            }
        };
        match edge {
            None => fading(snapshot, self.left, |s| ink.draw(s, true, &self.sung)),
            Some(edge) if edge.is_unsung() => {}
            Some(edge) => {
                let (room, wide) = (self.room, x1 - x0 + 2.0 * self.room);
                let area = graphene::Rect::new(x0 - room, top - room, wide, height + 2.0 * room);
                sung_up_to(snapshot, &edge, &area, self.left, |s| {
                    ink.draw(s, true, &self.sung);
                });
            }
        }
    }
}

/// Draws something `size` times as large where it stands on its line.
fn grown(
    snapshot: &gtk::Snapshot,
    size: f64,
    (x0, x1): (f32, f32),
    baseline: f32,
    draw: impl FnOnce(&gtk::Snapshot),
) {
    let x = (x0 + x1) / 2.0;
    snapshot.save();
    snapshot.translate(&graphene::Point::new(x, baseline));
    snapshot.scale(size as f32, size as f32);
    snapshot.translate(&graphene::Point::new(-x, -baseline));
    draw(snapshot);
    snapshot.restore();
}

/// Draws with `draw`, as much of it as is `left`.
fn fading(snapshot: &gtk::Snapshot, left: f64, draw: impl FnOnce(&gtk::Snapshot)) {
    if left >= 1.0 {
        draw(snapshot);
        return;
    }
    snapshot.push_opacity(left);
    draw(snapshot);
    snapshot.pop();
}

/// Draws with `draw` in `area` what is sung up to `edge`, as much of it as is `left`.
fn sung_up_to(
    snapshot: &gtk::Snapshot,
    edge: &SoftSpan,
    area: &graphene::Rect,
    left: f64,
    draw: impl FnOnce(&gtk::Snapshot),
) {
    let (sung, unsung) = (edge.sung, edge.unsung);
    if (sung - unsung).abs() <= 2.0 * SHARP {
        let (start, end) = (area.x(), area.x() + area.width());
        let (x0, x1) = if sung <= unsung {
            (start, sung)
        } else {
            (sung, end)
        };
        let width = (x1 - x0).max(0.0);
        snapshot.push_clip(&graphene::Rect::new(x0, area.y(), width, area.height()));
        fading(snapshot, left, draw);
        snapshot.pop();
        return;
    }
    // The mask has what is left: a mask in something that fades does not fade with it
    // in GTK's older renderer.
    snapshot.push_mask(gtk::gsk::MaskMode::Alpha);
    snapshot.append_linear_gradient(
        area,
        &graphene::Point::new(sung, 0.0),
        &graphene::Point::new(unsung, 0.0),
        &[
            gtk::gsk::ColorStop::new(0.0, gdk::RGBA::BLACK.with_alpha(left as f32)),
            gtk::gsk::ColorStop::new(1.0, gdk::RGBA::BLACK.with_alpha(0.0)),
        ],
    );
    snapshot.pop();
    draw(snapshot);
    snapshot.pop();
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
