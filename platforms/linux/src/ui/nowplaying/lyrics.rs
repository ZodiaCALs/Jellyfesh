//! The lyrics panel (design-controls.md, "Now Playing"): every line of the
//! current song, the active one in `ink-90` and held at
//! `lyrics.anchor-position`, the others fainter (sung ones more), every line
//! at the same size and crisp, with no glow (ADR-0038); a word sweep for
//! word-timed lyrics; translation and
//! romanization lines per settings; the Lyrics size and alignment settings.
//! When the active line changes the lines move up in a cascade (`dur-3`
//! Fluid, each following line `lyrics.stagger` later). Between two lines the
//! one sung last stays the current one, except in a long pause, and an
//! instrumental the lyrics mark shows as dots: the core says which
//! (`LyricTimeline::place`). A timed line is a button: a click anywhere on
//! it, or Enter, sings on from its start; the keyboard enters the lines at
//! the current one and goes from line to line with Up and Down. With Gradual
//! Change (ADR-0051) a line's colours take longer to change, words fill with a
//! soft edge and the lines fade out further at the pane's ends.
//!
//! Drawing follows the core's rules: the cursor comes from the display
//! clock, the panel wakes at `LyricTimeline::next_change`, and a frame clock
//! runs only while a word is being swept or the lines move. With reduced
//! motion the active line is highlighted whole and the lines jump.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use adw::prelude::*;
use gtk::{glib, pango};
use jf_core::{AuxKind, Command, Cursor, LineKind, LyricsAlign, LyricsSnapshot};

use crate::logic::lyrics::{
    LineState, aux_lines, aux_sizes, background_vocals, cascade_ms, cascade_offset, change_ms, last_started,
    line_kind, line_size, line_state, pane_fade, scroll_target, shown_text,
};
use crate::logic::motion::{self, Allowed, FLUID};
use crate::logic::schedule::{self, cursor_ms};
use crate::logic::sweep;
use crate::ui::clock::frame_time_to_core_ns;
use crate::ui::i18n::{tr, trf};
use crate::ui::state::{app, try_app};
use crate::ui::style;
use crate::ui::widgets::fade::FadeBin;
use crate::ui::widgets::lyricline::LyricLine;
use crate::ui::widgets::lyricscolumn::LyricsColumn;

/// Manual scrolling pauses following for this long.
const FOLLOW_PAUSE: Duration = Duration::from_secs(4);
/// Lines further down the screen than this all start with the last one.
const MAX_STAGGERED: usize = 12;
/// The room above and below a line's words, inside the fill it shows under
/// the pointer (`.lyric-words` in style.css). It is always there, so
/// pointing at a line moves nothing, and is part of the space between lines.
const LINE_PADDING: i32 = 4;

struct Line {
    container: gtk::Box,
    /// What seeks to the line, when it has a time.
    button: Option<gtk::Button>,
    text: LyricLine,
    /// What is written under it, and whose size it takes.
    aux: Vec<(gtk::Label, AuxKind)>,
    /// How many words are timed (0: the line has no word timing).
    words: usize,
}

impl Line {
    fn set_sizes(&self, sizes: Sizes) {
        // The pane's width is not known yet: the stylesheet's sizes until then.
        if sizes.line <= 0.0 {
            return;
        }
        self.text.set_size(sizes.line);
        for (label, kind) in &self.aux {
            let px = match kind {
                AuxKind::Translation => sizes.translation,
                AuxKind::Romanization => sizes.romanization,
            };
            let attributes = pango::AttrList::new();
            attributes.insert(pango::AttrSize::new_size_absolute(
                (px * f64::from(pango::SCALE)) as i32,
            ));
            label.set_attributes(Some(&attributes));
        }
    }
}

/// The settings the lines were built for.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Look {
    translation: bool,
    romanization: bool,
    align: LyricsAlign,
}

/// How large the type is, in px.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Sizes {
    line: f64,
    translation: f64,
    romanization: f64,
}

/// Where the song is in its lines.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Here {
    /// The current line.
    current: Option<usize>,
    /// The line the view stays at: in a long pause the one sung last, with
    /// no line current.
    at: Option<usize>,
    /// The line that started last.
    started: Option<usize>,
}

/// A running cascade: per line, the offset it started from.
#[derive(Default)]
struct Cascade {
    from: Vec<f64>,
    delay_rank: Vec<usize>,
    duration_ms: f64,
    stagger_ms: f64,
}

pub struct Lyrics {
    pub root: gtk::Overlay,
    /// The panel with the lines fading out at its top and bottom.
    pub faded: FadeBin,
    stack: gtk::Stack,
    scroll: gtk::ScrolledWindow,
    column: LyricsColumn,
    lines: RefCell<Vec<Line>>,
    lyrics: RefCell<Option<Arc<LyricsSnapshot>>>,
    synced: Cell<bool>,
    /// The current line, the one the view stays at and the one that started
    /// last ([`Here`]).
    active: Cell<Option<usize>>,
    at: Cell<Option<usize>>,
    last: Cell<Option<usize>>,
    tick: RefCell<Option<gtk::TickCallbackId>>,
    paused_until: Cell<Option<Instant>>,
    animation: RefCell<Option<adw::TimedAnimation>>,
    cascade: RefCell<Cascade>,
    look: Cell<Option<Look>>,
    width: Cell<i32>,
    /// Set while the lines wait for their first layout.
    waiting_layout: Cell<bool>,
    /// The panel's size, as last reported.
    size: Cell<(i32, i32)>,
    /// The sizes of a line, its translation and its romanization, in px.
    sizes: Cell<Sizes>,
    /// This panel, for callbacks that outlive a borrow of it.
    weak_self: RefCell<std::rc::Weak<Lyrics>>,
    empty: adw::StatusPage,
    remote: adw::StatusPage,
    /// Making lyrics, in the empty state and after the lines.
    making_empty: super::making::Making,
    making_lines: super::making::Making,
    /// The service whose remote session plays, if one does.
    remote_service: RefCell<Option<String>>,
}

impl std::fmt::Debug for Lyrics {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Lyrics").finish_non_exhaustive()
    }
}

fn settings_look() -> Look {
    let s = app().settings.borrow().clone();
    Look {
        translation: s.show_translation,
        romanization: s.show_romanization,
        align: s.lyrics_align,
    }
}

/// The type's sizes in a pane `width` px wide: Lyrics Size, and the whole
/// app's Text Size with it.
fn settings_sizes(width: i32) -> Sizes {
    let scale = try_app().map_or(1.0, |a| {
        f64::from(a.settings.borrow().lyrics_scale) * crate::logic::look::text_scale(&a.look.borrow())
    });
    let (translation, romanization) = aux_sizes(scale);
    Sizes {
        line: line_size(f64::from(width), scale),
        translation,
        romanization,
    }
}

impl Lyrics {
    pub fn new() -> Rc<Lyrics> {
        let gap = jf_tokens::lyrics::LINE_GAP.round() as i32;
        let column = LyricsColumn::new((gap - 2 * LINE_PADDING).max(0));
        column.add_css_class("lyrics-column");
        column.update_property(&[gtk::accessible::Property::Label(&tr("Lyrics"))]);
        let scroll = gtk::ScrolledWindow::builder()
            .child(&column)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .build();
        scroll.add_css_class("lyrics-scroll");
        // The lines follow the song, scrolling by themselves: the
        // scrollbar shows for scrolling by hand, not at each new line
        // (style.css).
        scroll.add_css_class("following");
        let stack = gtk::Stack::new();
        stack.add_named(&scroll, Some("lines"));
        let empty = adw::StatusPage::builder()
            .title(tr("No Lyrics"))
            .description(tr(
                "Jellyfesh shows lyrics from a .lrc, .ttml or .vtt file next to the song, or from its tags.",
            ))
            .build();
        empty.add_css_class("compact");
        empty.add_css_class("lyrics-empty");
        let making_empty = super::making::Making::new();
        empty.set_child(Some(&making_empty.root));
        let making_lines = super::making::Making::new();
        making_lines.root.add_css_class("after-lines");
        stack.add_named(&empty, Some("empty"));
        // While a remote session plays, the service has the lyrics.
        let remote = adw::StatusPage::new();
        remote.add_css_class("compact");
        remote.add_css_class("lyrics-empty");
        stack.add_named(&remote, Some("remote"));
        // An empty drawing area over the panel reports its size, for the
        // anchor padding and the fluid type size.
        let sizer = gtk::DrawingArea::new();
        sizer.set_can_target(false);
        let root = gtk::Overlay::new();
        root.set_child(Some(&stack));
        root.add_overlay(&sizer);
        let lyrics = Rc::new(Lyrics {
            faded: FadeBin::new(&root),
            root,
            stack,
            scroll,
            column,
            lines: RefCell::new(Vec::new()),
            lyrics: RefCell::new(None),
            synced: Cell::new(false),
            active: Cell::new(None),
            at: Cell::new(None),
            last: Cell::new(None),
            tick: RefCell::new(None),
            paused_until: Cell::new(None),
            animation: RefCell::new(None),
            cascade: RefCell::new(Cascade::default()),
            look: Cell::new(None),
            width: Cell::new(0),
            waiting_layout: Cell::new(false),
            size: Cell::new((0, 0)),
            sizes: Cell::new(Sizes::default()),
            weak_self: RefCell::new(std::rc::Weak::new()),
            empty,
            remote,
            making_empty,
            making_lines,
            remote_service: RefCell::new(None),
        });
        *lyrics.weak_self.borrow_mut() = Rc::downgrade(&lyrics);
        lyrics.apply_gradual();
        // Scrolling by hand (wheel, touchpad, scrollbar, touch, keys) pauses
        // following for a few seconds; layout changes do not.
        let wheel = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::BOTH_AXES);
        wheel.set_propagation_phase(gtk::PropagationPhase::Capture);
        let weak = Rc::downgrade(&lyrics);
        wheel.connect_scroll(move |_, _, _| {
            if let Some(l) = weak.upgrade() {
                l.manual();
            }
            glib::Propagation::Proceed
        });
        lyrics.scroll.add_controller(wheel);
        let drag = gtk::GestureDrag::new();
        drag.set_propagation_phase(gtk::PropagationPhase::Capture);
        let weak = Rc::downgrade(&lyrics);
        drag.connect_drag_update(move |_, _, dy| {
            if dy.abs() > 4.0
                && let Some(l) = weak.upgrade()
            {
                l.manual();
            }
        });
        lyrics.scroll.vscrollbar().add_controller(drag);
        // A finger moving the lines, and the keys that scroll them, pause
        // it too, as on the web. Both watch from the panel, ahead of the
        // scrolled window, which takes a touch as its own once it moves.
        let touch = gtk::GestureDrag::new();
        touch.set_touch_only(true);
        touch.set_propagation_phase(gtk::PropagationPhase::Capture);
        let weak = Rc::downgrade(&lyrics);
        touch.connect_drag_update(move |_, _, dy| {
            if dy.abs() > 4.0
                && let Some(l) = weak.upgrade()
            {
                l.manual();
            }
        });
        lyrics.root.add_controller(touch);
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let weak = Rc::downgrade(&lyrics);
        keys.connect_key_pressed(move |_, key, _, modifiers| {
            use gtk::gdk::{Key, ModifierType};
            // Not with Ctrl: Ctrl+Up and Ctrl+Down set the volume.
            let plain = !modifiers
                .intersects(ModifierType::CONTROL_MASK | ModifierType::ALT_MASK | ModifierType::SUPER_MASK);
            let scrolls = matches!(
                key,
                Key::Up
                    | Key::Down
                    | Key::Page_Up
                    | Key::Page_Down
                    | Key::KP_Up
                    | Key::KP_Down
                    | Key::KP_Page_Up
                    | Key::KP_Page_Down
            );
            if plain
                && scrolls
                && let Some(l) = weak.upgrade()
            {
                l.manual();
            }
            glib::Propagation::Proceed
        });
        lyrics.root.add_controller(keys);
        let weak = Rc::downgrade(&lyrics);
        lyrics.column.connect_focus_line(move |line| {
            if let Some(l) = weak.upgrade() {
                l.focus_line(line);
            }
        });
        // A line shows its fill while the pointer moves over it, not when
        // the lines move under a pointer at rest.
        let pointer = gtk::EventControllerMotion::new();
        let at = Cell::new((f64::NAN, f64::NAN));
        let column = lyrics.column.downgrade();
        pointer.connect_motion(move |_, x, y| {
            if at.replace((x, y)) != (x, y)
                && let Some(c) = column.upgrade()
            {
                c.add_css_class("pointing");
            }
        });
        lyrics.scroll.add_controller(pointer);
        let weak = Rc::downgrade(&lyrics);
        // The size arrives during layout; the padding and type size follow
        // right after it, so a frame never lays itself out again and again.
        sizer.connect_resize(move |_, w, h| {
            let Some(l) = weak.upgrade() else { return };
            if l.size.replace((w, h)) == (w, h) {
                return;
            }
            let weak = Rc::downgrade(&l);
            glib::idle_add_local_once(move || {
                if let Some(l) = weak.upgrade() {
                    let (w, h) = l.size.get();
                    l.resized(w, h);
                }
            });
        });
        lyrics
    }

    fn manual(&self) {
        self.paused_until.set(Some(Instant::now() + FOLLOW_PAUSE));
        // Scrolling by hand shows the scrollbar, as anywhere else.
        self.scroll.remove_css_class("following");
        self.settle();
    }

    /// Ends a cascade at once: every line where it belongs.
    fn settle(&self) {
        if let Some(a) = self.animation.borrow_mut().take() {
            a.pause();
        }
        self.column.set_motion(|_| 0.0);
    }

    /// Re-lays the panel for its size: padding so the first and last lines
    /// can reach the anchor, and the fluid line size.
    pub fn resized(&self, width: i32, height: i32) {
        // The first line's words begin at the anchor, its padding above it.
        let top = ((f64::from(height) * f64::from(jf_tokens::lyrics::ANCHOR_POSITION)) as i32 - LINE_PADDING)
            .max(0);
        if self.column.margin_top() != top {
            self.column.set_margin_top(top);
            self.column.set_margin_bottom((height - top).max(0));
        }
        self.width.set(width);
        self.apply_size();
        self.place_after_layout();
    }

    /// Puts the active line back at the anchor once the lines have been
    /// laid out again (a new size, type size or alignment), without a
    /// cascade.
    fn place_after_layout(&self) {
        if self.lines.borrow().is_empty() || self.waiting_layout.replace(true) {
            return;
        }
        // A frame lays the column out; the next one places it.
        let frames = Cell::new(0);
        let lyrics = self.weak_self.borrow().clone();
        self.column.add_tick_callback(move |column, _| {
            let Some(l) = lyrics.upgrade() else {
                return glib::ControlFlow::Break;
            };
            frames.set(frames.get() + 1);
            if frames.get() < 2 || !column.is_laid_out() {
                return glib::ControlFlow::Continue;
            }
            l.waiting_layout.set(false);
            l.follow_with(l.at.get(), false);
            glib::ControlFlow::Break
        });
    }

    /// Sets the type in the sizes for the pane's width and Lyrics Size; true
    /// when they changed.
    fn apply_size(&self) -> bool {
        let sizes = settings_sizes(self.width.get());
        if self.sizes.replace(sizes) == sizes {
            return false;
        }
        for line in self.lines.borrow().iter() {
            line.set_sizes(sizes);
        }
        true
    }

    /// Gradual Change, or not: how long a line's colours take to change
    /// (style.css), the edge of what is sung, and how far the lines fade out at
    /// the pane's ends.
    fn apply_gradual(&self) {
        let gradual = app().settings.borrow().lyrics_gradual;
        let allowed = style::allowed();
        for (class, on) in [
            ("gradual", gradual && allowed == Allowed::Full),
            ("still", !allowed.moves()),
        ] {
            if on {
                self.column.add_css_class(class);
            } else {
                self.column.remove_css_class(class);
            }
        }
        for line in self.lines.borrow().iter() {
            line.text.set_soft_edge(gradual);
        }
        let share = pane_fade(gradual);
        if self.faded.set_fade_shares(share, share) {
            self.place_after_layout();
        }
    }

    /// Applies changed Lyrics settings: sizes and Gradual Change at once;
    /// translation, romanization and alignment rebuild the lines.
    pub fn apply_settings(self: &Rc<Self>) {
        self.apply_gradual();
        let look = settings_look();
        let sized = self.apply_size();
        if self.look.get().is_some_and(|l| l != look) {
            self.rebuild();
        } else if sized {
            self.place_after_layout();
        }
    }

    /// While a remote session plays (`service`), the pane says that the
    /// service has the lyrics; afterwards the engine's lyrics show again.
    pub fn set_remote(self: &Rc<Self>, service: Option<&str>) {
        let service = service.map(str::to_owned);
        if *self.remote_service.borrow() == service {
            return;
        }
        *self.remote_service.borrow_mut() = service.clone();
        match service {
            Some(name) => {
                self.stop_tick();
                self.remote.set_description(Some(&trf(
                    "Lyrics aren't shown while {service} plays.",
                    &[("service", &name)],
                )));
                self.stack.set_visible_child_name("remote");
            }
            None => self.rebuild(),
        }
    }

    /// Shows the lyrics of the current song.
    pub fn set_lyrics(self: &Rc<Self>, lyrics: Option<Arc<LyricsSnapshot>>) {
        let same = match (&*self.lyrics.borrow(), &lyrics) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if same && !self.lines.borrow().is_empty() {
            return;
        }
        *self.lyrics.borrow_mut() = lyrics;
        self.rebuild();
    }

    /// What making lyrics offers for the song playing (`logic::ailyrics`):
    /// in the empty state once the core has said there are none, and after
    /// the lines.
    pub fn update_making(&self) {
        use crate::logic::ailyrics::{self, Offer};
        let Some(a) = try_app() else { return };
        let uid = a.now.borrow().as_ref().map(|n| n.uid);
        let lyrics = self.lyrics.borrow().clone().filter(|l| Some(l.uid) == uid);
        if uid.is_none() || self.remote_service.borrow().is_some() {
            self.making_empty.show(&Offer::None, false, None);
            self.making_lines.show(&Offer::None, false, None);
            return;
        }
        let ai = a.ai_lyrics.borrow().clone();
        let offer = ailyrics::offer(ailyrics::job_for(&ai, uid), &ai);
        let times = ailyrics::times_existing(lyrics.as_deref());
        // While the lyrics are still being looked for, nothing is offered.
        let empty_offer = if lyrics.is_some() {
            offer.clone()
        } else {
            Offer::None
        };
        self.making_empty.show(&empty_offer, times, None);
        let lines_offer = if ailyrics::shows(&offer, lyrics.as_deref()) {
            offer
        } else {
            Offer::None
        };
        self.making_lines
            .show(&lines_offer, times, ailyrics::made_with(lyrics.as_deref()));
    }

    /// Rebuilds the lines (new song or changed Lyrics settings).
    pub fn rebuild(self: &Rc<Self>) {
        self.stop_tick();
        if self.remote_service.borrow().is_some() {
            return;
        }
        if let Some(a) = self.animation.borrow_mut().take() {
            a.pause();
        }
        *self.cascade.borrow_mut() = Cascade::default();
        self.column.clear();
        self.lines.borrow_mut().clear();
        self.active.set(None);
        self.at.set(None);
        self.last.set(None);
        let look = settings_look();
        self.look.set(Some(look));
        if look.align == LyricsAlign::Center {
            self.column.add_css_class("centred");
        } else {
            self.column.remove_css_class("centred");
        }
        let lyrics = self.lyrics.borrow().clone();
        let Some(doc) = lyrics.as_ref().and_then(|l| l.doc.as_ref()) else {
            let loading = lyrics.is_none() && try_app().is_some_and(|a| a.now.borrow().is_some());
            let hint = tr(
                "Jellyfesh shows lyrics from a .lrc, .ttml or .vtt file next to the song, or from its tags.",
            );
            self.empty
                .set_title(&if loading { String::new() } else { tr("No Lyrics") });
            self.empty
                .set_description(if loading { None } else { Some(&hint) });
            self.stack.set_visible_child_name("empty");
            self.update_making();
            return;
        };
        let synced = doc.is_synced();
        let timeline = lyrics
            .as_ref()
            .and_then(|l| l.timeline.as_ref())
            .filter(|_| synced);
        let kinds: Vec<LineKind> = doc
            .lines
            .iter()
            .enumerate()
            .map(|(i, line)| line_kind(line, timeline, i))
            .collect();
        if kinds.iter().all(|kind| *kind == LineKind::End) {
            self.stack.set_visible_child_name("empty");
            self.update_making();
            return;
        }
        self.synced.set(synced);
        let centred = look.align == LyricsAlign::Center;
        let mut lines = Vec::with_capacity(doc.lines.len());
        for (index, (line, kind)) in doc.lines.iter().zip(kinds).enumerate() {
            let words = gtk::Box::new(gtk::Orientation::Vertical, 4);
            let text = LyricLine::new(shown_text(line, kind));
            text.add_css_class("lyric-text");
            text.set_centred(centred);
            words.append(&text);
            // A right-to-left line keeps its translation and romanization at
            // its own edge.
            let (xalign, justify) = match (centred, text.is_rtl()) {
                (true, _) => (0.5, gtk::Justification::Center),
                (false, true) => (1.0, gtk::Justification::Right),
                (false, false) => (0.0, gtk::Justification::Left),
            };
            let aux = aux_lines(doc, line, look.translation, look.romanization)
                .into_iter()
                .map(|(kind, text)| match kind {
                    AuxKind::Translation => (&["lyric-translation"][..], kind, text),
                    AuxKind::Romanization => (&["lyric-romanization"][..], kind, text),
                });
            // The voices behind a line, in the translation's size.
            let background = background_vocals(line).map(|text| {
                let classes = &["lyric-translation", "lyric-background"][..];
                (classes, AuxKind::Translation, text)
            });
            let mut under = Vec::new();
            for (classes, kind, text) in background.into_iter().chain(aux) {
                let label = gtk::Label::new(Some(&text));
                label.set_xalign(xalign);
                label.set_justify(justify);
                label.set_wrap(true);
                label.set_wrap_mode(pango::WrapMode::WordChar);
                for class in classes {
                    label.add_css_class(class);
                }
                words.append(&label);
                under.push((label, kind));
            }
            let container = gtk::Box::builder()
                .accessible_role(gtk::AccessibleRole::ListItem)
                .build();
            container.add_css_class("lyric");
            container.add_css_class(if synced { "future" } else { "plain" });
            let name = match kind {
                LineKind::Dots => tr("Instrumental"),
                _ => shown_text(line, kind).text,
            };
            let button = line
                .start_ms
                .filter(|_| synced)
                .map(|start| self.jump_button(index, start, &name, &words));
            match &button {
                Some(button) => container.append(button),
                None => {
                    words.set_hexpand(true);
                    words.add_css_class("lyric-words");
                    container.append(&words);
                }
            }
            let shown = kind != LineKind::End;
            container.set_visible(shown);
            self.column.append_line(&container, button.is_some() && shown);
            let line = Line {
                container,
                button,
                text,
                aux: under,
                words: line.words.len(),
            };
            line.set_sizes(self.sizes.get());
            lines.push(line);
        }
        *self.lines.borrow_mut() = lines;
        self.apply_gradual();
        // Time These Lyrics, a job, or who made them: after the last line.
        self.column.append(&self.making_lines.root);
        self.update_making();
        self.stack.set_visible_child_name("lines");
        self.scroll.vadjustment().set_value(0.0);
        self.column.set_motion(|_| 0.0);
        if let Some(a) = try_app() {
            // Read first: drawing asks the clock for the song's length.
            let running = a.clock.borrow().is_running();
            self.update(a.position_us(), running);
        }
    }

    /// A timed line, as a button around its words: a click anywhere on it,
    /// or Enter, sings on from its start, and the list goes back to
    /// following the song.
    fn jump_button(
        self: &Rc<Self>,
        index: usize,
        start_ms: u32,
        name: &str,
        words: &gtk::Box,
    ) -> gtk::Button {
        let button = gtk::Button::builder()
            .child(words)
            .hexpand(true)
            // The keyboard stays where it was, so Space still plays and
            // pauses after a click.
            .focus_on_click(false)
            .build();
        button.add_css_class("lyric-words");
        button.add_css_class("lyric-jump");
        button.set_cursor_from_name(Some("pointer"));
        button.update_property(&[
            gtk::accessible::Property::Label(name),
            gtk::accessible::Property::Description(&tr("Play from this line")),
        ]);
        let weak = Rc::downgrade(self);
        button.connect_clicked(move |_| {
            if let Some(l) = weak.upgrade() {
                l.jump(index, start_ms);
            }
        });
        // A press that moves is no click. (A finger that moves scrolls: the
        // scrolled window takes the touch.)
        let drag = gtk::GestureDrag::new();
        drag.set_propagation_phase(gtk::PropagationPhase::Capture);
        drag.connect_drag_update(|drag, dx, dy| {
            if drag
                .widget()
                .is_some_and(|w| w.drag_check_threshold(0, 0, dx as i32, dy as i32))
            {
                drag.set_state(gtk::EventSequenceState::Claimed);
            }
        });
        button.add_controller(drag);
        button
    }

    /// Puts the keyboard's focus on a line, and the line where the current
    /// one is. It pauses following, as scrolling by hand does, or the next
    /// line sung would take the list away from the chosen one.
    fn focus_line(self: &Rc<Self>, index: usize) {
        let Some(button) = self.lines.borrow().get(index).and_then(|l| l.button.clone()) else {
            return;
        };
        // The scrolled window would first jump the least way to the line,
        // which may leave it in the fade at the pane's end.
        let viewport = self.scroll.child().and_downcast::<gtk::Viewport>();
        if let Some(v) = &viewport {
            v.set_scroll_to_focus(false);
        }
        let focused = button.grab_focus();
        if let Some(v) = &viewport {
            v.set_scroll_to_focus(true);
        }
        if focused {
            self.manual();
            self.bring(Some(index), true);
        }
    }

    /// Sings from line `index`, playing on when the music was paused.
    fn jump(self: &Rc<Self>, index: usize, start_ms: u32) {
        self.paused_until.set(None);
        let a = app();
        a.send(Command::Seek {
            position_ms: u64::from(start_ms),
        });
        if !a.is_playing() {
            a.send(Command::Play);
        }
        // Another line comes back with the position; the current one may
        // have been scrolled away.
        if self.active.get() == Some(index) {
            self.follow(Some(index));
        }
    }

    fn cursor(&self, pos_us: i64) -> Option<Cursor> {
        let lyrics = self.lyrics.borrow();
        let timeline = lyrics.as_ref()?.timeline.as_ref()?;
        Some(timeline.cursor(cursor_ms(pos_us)))
    }

    fn here(&self, pos_us: i64) -> Option<Here> {
        let lyrics = self.lyrics.borrow();
        let timeline = lyrics.as_ref()?.timeline.as_ref()?;
        let t = cursor_ms(pos_us);
        let place = timeline.place(t);
        Some(Here {
            current: place.line.filter(|_| place.current),
            at: place.line,
            started: last_started(&timeline.line_starts, t),
        })
    }

    /// When the lyrics next change while playing.
    pub fn next_change(&self, pos_us: i64) -> Option<i64> {
        if !self.synced.get() {
            return None;
        }
        let lyrics = self.lyrics.borrow();
        let timeline = lyrics.as_ref()?.timeline.as_ref()?;
        match schedule::lyrics_plan(timeline, cursor_ms(pos_us), false) {
            schedule::Plan::At(t) => Some(t),
            _ => None,
        }
    }

    /// Draws the lyrics at `pos_us`.
    pub fn update(self: &Rc<Self>, pos_us: i64, running: bool) {
        if !self.synced.get() {
            return;
        }
        let Some(cursor) = self.cursor(pos_us) else { return };
        let Some(here) = self.here(pos_us) else {
            return;
        };
        let was = Here {
            current: self.active.get(),
            at: self.at.get(),
            started: self.last.get(),
        };
        if here != was {
            self.active.set(here.current);
            self.at.set(here.at);
            self.last.set(here.started);
            self.column.set_entry(here.at);
            self.restyle();
        }
        // A line that only dims (a long pause) moves nothing.
        let begins = here.current != was.current && here.current.is_some();
        if begins || here.at != was.at {
            self.follow(here.at);
        }
        let sweeping = self.apply_sweep(&cursor);
        if sweeping && running {
            self.start_tick();
        } else {
            self.stop_tick();
        }
    }

    fn restyle(&self) {
        let ms = change_ms(app().settings.borrow().lyrics_gradual, style::allowed());
        let lines = self.lines.borrow();
        for (i, line) in lines.iter().enumerate() {
            let state = line_state(i, self.active.get(), self.last.get());
            let c = &line.container;
            for (s, class) in [
                (LineState::Past, "past"),
                (LineState::Active, "active"),
                (LineState::Future, "future"),
            ] {
                if state == s {
                    c.add_css_class(class);
                } else {
                    c.remove_css_class(class);
                }
            }
            if line.words > 0 && state == LineState::Active && style::allowed().moves() {
                c.add_css_class("swept");
            } else {
                c.remove_css_class("swept");
            }
            c.update_state(&[gtk::accessible::State::Selected(Some(state == LineState::Active))]);
            if state != LineState::Active {
                line.text.end_sweep(ms);
            }
        }
    }

    /// The look changed: the lines take its highlight again.
    pub fn apply_look(&self) {
        self.restyle();
    }

    /// Updates the active line's sweep; true while a word is being swept.
    fn apply_sweep(&self, cursor: &Cursor) -> bool {
        let Some(index) = self.active.get() else {
            return false;
        };
        let lines = self.lines.borrow();
        let Some(line) = lines.get(index) else {
            return false;
        };
        if line.words == 0 || !style::allowed().moves() {
            return false;
        }
        let singing = cursor.line == Some(index);
        let sweep = if singing {
            cursor.word.map(|w| (w, cursor.word_progress))
        } else {
            // In the pause after the line every word of it stays lit.
            Some((line.words - 1, 1.0))
        };
        line.text.set_sweep(sweep, &style::lyrics_sung());
        if !singing {
            return false;
        }
        let lyrics = self.lyrics.borrow();
        let doc_line = lyrics
            .as_ref()
            .and_then(|l| l.doc.as_ref())
            .and_then(|d| d.lines.get(index));
        doc_line.is_some_and(|l| sweep::is_sweeping(l, cursor))
    }

    fn start_tick(self: &Rc<Self>) {
        if self.tick.borrow().is_some() {
            return;
        }
        let weak = Rc::downgrade(self);
        let id = self.scroll.add_tick_callback(move |_, clock| {
            let Some(lyrics) = weak.upgrade() else {
                return glib::ControlFlow::Break;
            };
            let Some(a) = try_app() else {
                return glib::ControlFlow::Break;
            };
            let now = frame_time_to_core_ns(clock.frame_time());
            let pos = a.clock.borrow_mut().position_us(now);
            let Some(cursor) = lyrics.cursor(pos) else {
                lyrics.tick.borrow_mut().take();
                return glib::ControlFlow::Break;
            };
            if cursor.line != lyrics.active.get() || !lyrics.apply_sweep(&cursor) {
                // The word finished or the line moved on: the scheduler takes
                // over until the next change.
                lyrics.tick.borrow_mut().take();
                a.scheduler.refresh();
                return glib::ControlFlow::Break;
            }
            glib::ControlFlow::Continue
        });
        *self.tick.borrow_mut() = Some(id);
    }

    fn stop_tick(&self) {
        if let Some(id) = self.tick.borrow_mut().take() {
            id.remove();
        }
    }

    /// Brings `index` to the anchor (unless the person scrolled recently),
    /// the lines settling in a cascade.
    fn follow(self: &Rc<Self>, index: Option<usize>) {
        self.follow_with(index, true);
    }

    /// [`Lyrics::follow`], in a cascade when `cascade` (and motion is
    /// allowed), or at once (the first placement of a song's lines).
    fn follow_with(self: &Rc<Self>, index: Option<usize>, cascade: bool) {
        let following = !self.paused_until.get().is_some_and(|t| Instant::now() < t);
        if !self.column.is_laid_out() {
            // Not laid out yet: place the lines once the column has its size
            // (on a coming frame, which only runs while the panel shows).
            if self.waiting_layout.replace(true) {
                return;
            }
            let weak = Rc::downgrade(self);
            self.column.add_tick_callback(move |column, _| {
                let Some(l) = weak.upgrade() else {
                    return glib::ControlFlow::Break;
                };
                if !column.is_laid_out() {
                    return glib::ControlFlow::Continue;
                }
                l.waiting_layout.set(false);
                l.follow_with(l.at.get(), false);
                glib::ControlFlow::Break
            });
            return;
        }
        if following {
            // Following again: the scroll moves by itself, out of sight.
            self.scroll.add_css_class("following");
        }
        self.bring(index.filter(|_| following), cascade);
    }

    /// Moves line `index` to the anchor (`None`: the view stays), in a
    /// cascade or at once, as [`Lyrics::follow_with`].
    fn bring(self: &Rc<Self>, index: Option<usize>, cascade: bool) {
        let adj = self.scroll.vadjustment();
        let from = adj.value();
        let target = match index.and_then(|i| self.column.line_rect(i)) {
            Some((top, height)) => {
                let viewport = adj.page_size();
                // Rects are in the column's own coordinates; its top margin
                // (the room above the first line) is part of the content.
                scroll_target(
                    top + f64::from(self.column.margin_top()),
                    height,
                    viewport,
                    f64::from(jf_tokens::lyrics::ANCHOR_POSITION),
                    pane_fade(app().settings.borrow().lyrics_gradual),
                    adj.upper() - viewport,
                )
            }
            None => from,
        };
        if (target - from).abs() >= 1.0 {
            // The pointer has not moved to the line now under it.
            self.column.remove_css_class("pointing");
        }
        if target == from && (0..self.column.len()).all(|i| self.column.motion(i) == 0.0) {
            return;
        }
        let plan = motion::lyrics_cascade(style::allowed()).filter(|_| cascade);
        let Some((duration_ms, stagger_ms)) = plan.filter(|_| self.scroll.is_mapped()) else {
            // Reduced motion, or not on screen: the lines jump.
            if let Some(a) = self.animation.borrow_mut().take() {
                a.pause();
            }
            adj.set_value(target);
            self.column.set_motion(|_| 0.0);
            return;
        };
        // The view jumps to the target, and each line starts from where it
        // is drawn now, moving the rest of the way in the cascade.
        let distance = target - from;
        adj.set_value(target);
        let n = self.column.len();
        let viewport_top = f64::from(self.column.margin_top()) - from;
        let mut rank = vec![0; n];
        let mut first_on_screen: Option<usize> = None;
        for (i, r) in rank.iter_mut().enumerate() {
            let Some((top, height)) = self.column.line_rect(i) else {
                continue;
            };
            // Where the line is on screen before the move.
            let y = top + viewport_top;
            if y + height >= 0.0 {
                let first = *first_on_screen.get_or_insert(i);
                *r = (i - first).min(MAX_STAGGERED);
            }
        }
        let start: Vec<f64> = (0..n).map(|i| self.column.motion(i) + distance).collect();
        let lines_moving = rank.iter().copied().max().unwrap_or(0) + 1;
        let total = cascade_ms(lines_moving, duration_ms, stagger_ms);
        *self.cascade.borrow_mut() = Cascade {
            from: start.clone(),
            delay_rank: rank,
            duration_ms,
            stagger_ms,
        };
        self.column.set_motion(|i| start[i]);
        if let Some(a) = self.animation.borrow_mut().take() {
            a.pause();
        }
        let weak = Rc::downgrade(self);
        let callback = adw::CallbackAnimationTarget::new(move |t| {
            let Some(l) = weak.upgrade() else { return };
            let c = l.cascade.borrow();
            let elapsed = t * total;
            l.column.set_motion(|i| {
                let dy = c.from.get(i).copied().unwrap_or(0.0);
                let k = c.delay_rank.get(i).copied().unwrap_or(0);
                cascade_offset(k, elapsed, c.duration_ms, c.stagger_ms, dy, &FLUID)
            });
        });
        let ms = total.ceil() as u32;
        let anim = adw::TimedAnimation::new(&self.scroll, 0.0, 1.0, ms.max(1), callback);
        anim.set_easing(adw::Easing::Linear);
        let weak = Rc::downgrade(self);
        anim.connect_done(move |_| {
            if let Some(l) = weak.upgrade() {
                l.animation.borrow_mut().take();
            }
        });
        anim.play();
        *self.animation.borrow_mut() = Some(anim);
    }
}
