//! The lyrics bar (ADR-0022 §6, docs/ui.md "Lyrics, word by word"): with
//! Show Lyrics Bar on and timed lyrics, the line being sung fills word by
//! word in the highlight colour, with its translation when Show
//! Translations is on. The player bar shows it under the title, instead of
//! the artist; Desktop Lyrics shows it with the next line. In the player bar
//! and the mini player a line too long for its column fades out at the
//! column's edge, and its translation ends with "…" (v0.0.9). Between two
//! lines the one sung last stays, and dims in a long pause; an instrumental
//! the lyrics mark shows as dots. The second row keeps its place through the
//! song, so nothing moves from line to line.
//!
//! What shows when comes from the core's timing helper
//! (`jf_core::lyrics_bar`): the view wakes when a line or a word changes
//! (`LyricTimeline::next_change`) and draws every frame only while a word
//! is being sung.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use gtk::glib;
use gtk::prelude::*;
use jf_core::{LineKind, LyricsBar, LyricsSnapshot};

use crate::logic::lyrics::{aux_lines, shown_text};
use crate::logic::lyricsbar;
use crate::logic::schedule::cursor_ms;
use crate::logic::words::{self, Effects, Light};
use crate::ui::clock::frame_time_to_core_ns;
use crate::ui::i18n::tr;
use crate::ui::state::{Change, app, try_app};
use crate::ui::style;
use crate::ui::widgets::lyricline::LyricLine;

/// What the view shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// The line and its translation (the player bar).
    Line,
    /// The line, then the next one (Desktop Lyrics).
    WithNext,
    /// The line and its translation, centred under the cover (Now
    /// Playing's Artwork layout), whatever Show Lyrics Bar says.
    Cover,
    /// The line alone in the mini player, while its Show Lyrics Line is on:
    /// its window has one row for it (ADR-0049).
    Mini,
}

/// Told whether a line shows.
type ShowingFn = Box<dyn Fn(bool)>;

/// The lyrics on screen.
struct Shown {
    lyrics: Arc<LyricsSnapshot>,
    line: usize,
    /// Show Translations, as the second row was made for.
    translations: bool,
}

pub struct LyricsBarView {
    /// Always shown (so the clock keeps updating it); holds `content`.
    pub root: gtk::Box,
    /// The lines, shown while there is a line to show.
    content: gtk::Box,
    slot: gtk::Box,
    second: gtk::Label,
    line: RefCell<Option<LyricLine>>,
    shown: RefCell<Option<Shown>>,
    tick: RefCell<Option<gtk::TickCallbackId>>,
    mode: Mode,
    /// Called with true while a line shows.
    on_showing: RefCell<Option<ShowingFn>>,
}

impl std::fmt::Debug for LyricsBarView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LyricsBarView").finish_non_exhaustive()
    }
}

impl LyricsBarView {
    pub fn new(mode: Mode) -> Rc<LyricsBarView> {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.add_css_class("lyrics-bar");
        if mode == Mode::Cover {
            root.add_css_class("lyrics-cover");
        }
        let content = gtk::Box::new(gtk::Orientation::Vertical, 1);
        content.set_visible(false);
        let slot = gtk::Box::new(gtk::Orientation::Vertical, 0);
        slot.add_css_class("lyrics-bar-line");
        let second = gtk::Label::builder()
            .xalign(if matches!(mode, Mode::Line | Mode::Mini) {
                0.0
            } else {
                0.5
            })
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .single_line_mode(true)
            .build();
        second.add_css_class(match mode {
            Mode::Line | Mode::Cover | Mode::Mini => "lyrics-bar-translation",
            Mode::WithNext => "lyrics-bar-next",
        });
        content.append(&slot);
        content.append(&second);
        root.append(&content);
        let view = Rc::new(LyricsBarView {
            root,
            content,
            slot,
            second,
            line: RefCell::new(None),
            shown: RefCell::new(None),
            tick: RefCell::new(None),
            mode,
            on_showing: RefCell::new(None),
        });
        let a = app();
        let (draw, next) = (Rc::downgrade(&view), Rc::downgrade(&view));
        a.scheduler.add(
            &view.root,
            move |_, pos, running| {
                if let Some(v) = draw.upgrade() {
                    v.update(pos, running);
                }
            },
            move |_, pos| next.upgrade().and_then(|v| v.next_change(pos)),
        );
        // A new song, new lyrics or a changed setting redraws at once.
        let weak = Rc::downgrade(&view);
        a.listen_for(&view.root, move |change| {
            if matches!(
                change,
                Change::Lyrics | Change::Settings | Change::Remote | Change::NowPlaying | Change::Look
            ) && let Some(v) = weak.upgrade()
            {
                let pos = app().position_us();
                let running = app().display_clock().is_running();
                v.update(pos, running);
            }
        });
        view
    }

    /// Tells `f` whether a line shows (the player bar hides the artist).
    pub fn connect_showing(&self, f: impl Fn(bool) + 'static) {
        *self.on_showing.borrow_mut() = Some(Box::new(f));
    }

    /// The lyrics and their timeline, while the bar is to show.
    fn lyrics(&self) -> Option<Arc<LyricsSnapshot>> {
        let a = try_app()?;
        let setting = match self.mode {
            Mode::Line => a.settings.borrow().show_lyrics_bar,
            Mode::Mini => a.settings.borrow().mini_player.show_lyrics_line,
            Mode::WithNext | Mode::Cover => true,
        };
        let lyrics = a.song_lyrics()?;
        let synced = lyrics.timeline.is_some() && lyrics.doc.as_ref().is_some_and(|d| d.is_synced());
        lyricsbar::shown(setting, a.is_remote(), synced).then_some(lyrics)
    }

    /// What shows at `pos_us`; `None` before the first line.
    fn line_at(lyrics: &LyricsSnapshot, pos_us: i64) -> Option<LyricsBar> {
        let bar = jf_core::lyrics_bar(lyrics.timeline.as_ref()?, cursor_ms(pos_us));
        bar.line.is_some().then_some(bar)
    }

    /// When the bar next changes while playing.
    fn next_change(&self, pos_us: i64) -> Option<i64> {
        let lyrics = self.lyrics()?;
        let next = lyrics.timeline.as_ref()?.next_change(cursor_ms(pos_us))?;
        Some(i64::from(next) * 1_000)
    }

    /// Draws the bar at `pos_us`.
    pub fn update(self: &Rc<Self>, pos_us: i64, running: bool) {
        let Some(lyrics) = self.lyrics() else {
            self.hide();
            return;
        };
        let Some((now, doc)) = Self::line_at(&lyrics, pos_us).zip(lyrics.doc.as_ref()) else {
            self.hide();
            return;
        };
        let Some((index, line)) = now.line.and_then(|i| Some((i, doc.lines.get(i)?))) else {
            self.hide();
            return;
        };
        let translations = try_app().is_some_and(|a| a.settings.borrow().show_translation);
        let (same_song, same_line) = self.shown.borrow().as_ref().map_or((false, false), |s| {
            let song = Arc::ptr_eq(&s.lyrics, &lyrics) && s.translations == translations;
            (song, song && s.line == index)
        });
        if !same_song {
            // The row for the translation (or the next line) is there for the
            // whole song when any line of it has one.
            self.second.set_visible(match self.mode {
                Mode::Mini => false,
                Mode::Line | Mode::Cover => doc
                    .lines
                    .iter()
                    .any(|l| !aux_lines(doc, l, translations, false).is_empty()),
                Mode::WithNext => true,
            });
        }
        if !same_line {
            let kind = if now.dots { LineKind::Dots } else { LineKind::Words };
            let widget = LyricLine::new(shown_text(line, kind));
            if now.dots {
                widget.update_property(&[gtk::accessible::Property::Label(&tr("Instrumental"))]);
            }
            widget.set_single_line(true);
            // In the player bar and the mini player a long line fades out
            // at its column's edge (docs/ui.md, v0.0.9).
            widget.set_edge_fade(matches!(self.mode, Mode::Line | Mode::Mini));
            widget.set_centred(!matches!(self.mode, Mode::Line | Mode::Mini));
            widget.add_css_class("lyrics-bar-text");
            if let Some(timeline) = lyrics.timeline.as_ref().filter(|_| !line.words.is_empty()) {
                widget.set_times(words::times(timeline, index));
            }
            let reads_left = widget.is_rtl();
            if let Some(old) = self.line.borrow_mut().take() {
                self.slot.remove(&old);
            }
            self.slot.append(&widget);
            *self.line.borrow_mut() = Some(widget);
            let second = match self.mode {
                Mode::Line | Mode::Cover | Mode::Mini => aux_lines(doc, line, translations, false)
                    .into_iter()
                    .map(|(_, text)| text)
                    .next(),
                Mode::WithNext => now
                    .next
                    .and_then(|n| doc.lines.get(n))
                    .map(|l| shown_text(l, LineKind::Words).text),
            };
            self.second.set_label(second.as_deref().unwrap_or_default());
            // At the line's own edge, as in the Lyrics pane; a label wider than
            // its words would set them by their script.
            self.second.set_halign(match self.mode {
                Mode::Line | Mode::Mini if reads_left => gtk::Align::End,
                Mode::Line | Mode::Mini => gtk::Align::Start,
                Mode::WithNext | Mode::Cover => gtk::Align::Center,
            });
            *self.shown.borrow_mut() = Some(Shown {
                lyrics: lyrics.clone(),
                line: index,
                translations,
            });
        }
        // In a long pause the line stays, dimmed.
        if now.current {
            self.content.remove_css_class("resting");
        } else {
            self.content.add_css_class("resting");
        }
        self.show();
        if self.sing(&now, pos_us) && running {
            self.start_tick();
        } else {
            self.stop_tick();
        }
    }

    /// Draws the line's words as they are at `pos_us`; true while every frame is to be
    /// drawn.
    fn sing(&self, now: &LyricsBar, pos_us: i64) -> bool {
        let (line, shown) = (self.line.borrow(), self.shown.borrow());
        let (Some(widget), Some(shown), Some(a)) = (line.as_ref(), shown.as_ref(), try_app()) else {
            return false;
        };
        let (gradual, effects) = {
            let settings = a.settings.borrow();
            let effects = Effects::of(&settings, style::movement());
            (settings.lyrics_gradual, effects)
        };
        // Gradual Change softens the words' edge here too (ADR-0051 §4).
        widget.set_soft_edge(gradual);
        // A line without its words' times shows whole, in the sung colour, and so
        // does every line where the words do not light by themselves.
        let whole = now.words.is_empty() || effects.light == Light::Line;
        if whole {
            widget.add_css_class("sung");
        } else {
            widget.remove_css_class("sung");
        }
        let cursor = shown
            .lyrics
            .timeline
            .as_ref()
            .map(|t| t.cursor(cursor_ms(pos_us)));
        let Some(cursor) = cursor.filter(|_| now.current && !whole) else {
            widget.end_sweep(0);
            return false;
        };
        // Desktop Lyrics draws light ink over the desktop, whatever the
        // appearance.
        let sung = match self.mode {
            Mode::Line | Mode::Cover | Mode::Mini => style::lyrics_sung(),
            Mode::WithNext => style::lyrics_sung_on_dark(),
        };
        widget.sing(effects, &cursor, shown.line, pos_us as f64 / 1_000.0, &sung)
    }

    fn show(&self) {
        if !self.content.is_visible() {
            self.content.set_visible(true);
            if let Some(f) = self.on_showing.borrow().as_ref() {
                f(true);
            }
        }
    }

    fn hide(&self) {
        self.stop_tick();
        if self.content.is_visible() {
            self.content.set_visible(false);
            if let Some(f) = self.on_showing.borrow().as_ref() {
                f(false);
            }
        }
        self.shown.borrow_mut().take();
    }

    /// Every frame while a word is sung: the bar follows the clock.
    fn start_tick(self: &Rc<Self>) {
        if self.tick.borrow().is_some() {
            return;
        }
        let weak = Rc::downgrade(self);
        let id = self.root.add_tick_callback(move |_, clock| {
            let Some(view) = weak.upgrade() else {
                return glib::ControlFlow::Break;
            };
            let Some(a) = try_app() else {
                return glib::ControlFlow::Break;
            };
            let now = frame_time_to_core_ns(clock.frame_time());
            let pos = a.display_clock().position_us(now);
            // The line as it is now, while it is still the one on screen.
            let now = view
                .shown
                .borrow()
                .as_ref()
                .and_then(|s| Self::line_at(&s.lyrics, pos).filter(|now| now.line == Some(s.line)));
            if !now.is_some_and(|now| view.sing(&now, pos)) {
                // The word ended or the line moved on: the scheduler takes
                // over until the next change.
                view.tick.borrow_mut().take();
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
}
