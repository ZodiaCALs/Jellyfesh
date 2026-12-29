//! The mini player's window (docs/ui.md, "The mini player"; ADR-0049): where
//! its parts are, which part of its edge a pointer is on and what dragging it
//! asks for, and when it hides at the screen's edge and comes back. Every
//! length is the core's (`jf_core::MiniWindow`); the window (`ui::miniwindow`)
//! says what happens to it and draws what this answers.

use jf_core::{
    MiniPlayerLayout as Layout, MiniWindow, MiniWindowClose as Close, MiniWindowProgress as Progress,
    WindowDock, WindowRect as Rect, WindowScreen as Screen,
};

/// Between two lines of text, and between two of the buttons.
const LINE_GAP: f32 = 1.0;
const BUTTON_GAP: f32 = 4.0;
/// Between the lines and the buttons over the cover, and how far above the
/// lines their dark begins.
const COVER_GAP: f32 = 8.0;
pub const VEIL_FADE: f32 = 40.0;
/// From Close to the window's edge in a card's corner.
const CORNER_INSET: f32 = 8.0;

/// The heights of the text's rows, as the font has them; 0 for a row that
/// does not show.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Rows {
    pub title: f32,
    pub second: f32,
    pub sung: f32,
}

impl Rows {
    fn shown(&self) -> impl Iterator<Item = f32> {
        [self.title, self.second, self.sung]
            .into_iter()
            .filter(|h| *h > 0.0)
    }

    fn height(&self) -> f32 {
        let (rows, height) = self.shown().fold((0, 0.0), |(n, sum), h| (n + 1, sum + h));
        height + LINE_GAP * (rows - 1).max(0) as f32
    }
}

/// Where the window's parts are, from its top corner at the start (mirrored
/// where the interface reads from right to left).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Places {
    pub cover: Rect,
    /// The text's rows, one under the other.
    pub title: Rect,
    pub second: Rect,
    pub sung: Rect,
    pub previous: Rect,
    pub play: Rect,
    pub next: Rect,
    pub close: Rect,
    /// Beside Close: Keep on Top…, where the desktop has to be asked for it.
    pub pin: Rect,
    /// The progress line, or `None` where the ring runs along the edge.
    pub line: Option<Rect>,
    /// Where the dark over the cover is at its full strength.
    pub veil: f32,
}

/// The parts of `window`, whose rows of text are `rows` high. `pinned`: Keep
/// on Top… stands beside Close, and the lines and buttons leave it room.
pub fn places(window: &MiniWindow, rows: &Rows, pinned: bool) -> Places {
    let (width, height) = (window.width, window.height);
    let close = window.close;
    let beside = if pinned { close + 2.0 } else { 0.0 };
    // Previous, play and next from `x`, their middles on one line, `bottom`
    // the lower edge of the highest.
    let highest = window.play.max(window.skip);
    let buttons = |x: f32, bottom: f32| {
        let middle = bottom - highest / 2.0;
        let button = |x: f32, side: f32| Rect::new(x, middle - side / 2.0, side, side);
        let play = x + window.skip + BUTTON_GAP;
        (
            button(x, window.skip),
            button(play, window.play),
            button(play + window.play + BUTTON_GAP, window.skip),
        )
    };
    let buttons_width = 2.0 * window.skip + window.play + 2.0 * BUTTON_GAP;
    let text = |x: f32, top: f32, width: f32| {
        let mut y = top;
        let mut row = |h: f32| {
            let at = Rect::new(x, y, width.max(0.0), h);
            if h > 0.0 {
                y += h + LINE_GAP;
            }
            at
        };
        (row(rows.title), row(rows.second), row(rows.sung))
    };
    let line = (window.progress == Progress::Line).then(|| {
        Rect::new(
            window.progress_inset,
            height - 1.0 - window.progress_width,
            (width - 2.0 * window.progress_inset).max(0.0),
            window.progress_width,
        )
    });
    let close_at = |x: f32, y: f32| {
        (
            Rect::new(x, y, close, close),
            Rect::new(x - beside, y, close, close),
        )
    };
    match window.layout {
        Layout::Card => {
            let top = window.padding;
            let x = window.padding + window.cover + window.gap;
            let corner = window.close_at == Close::Corner;
            // The lines end before Close, in the corner as at the row's end.
            let end = width - window.end_padding - if corner { close + 2.0 } else { 0.0 } - beside;
            let (title, second, sung) = text(x, top, end - x);
            let (previous, play, next) = buttons(x, top + window.cover);
            let (close, pin) = if corner {
                close_at(width - CORNER_INSET - close, CORNER_INSET)
            } else {
                // The core left Close and 6 px before it at the row's end.
                close_at(width - (window.end_padding - 6.0), (height - close) / 2.0)
            };
            Places {
                cover: Rect::new(window.padding, top, window.cover, window.cover),
                title,
                second,
                sung,
                previous,
                play,
                next,
                close,
                pin,
                line,
                veil: 0.0,
            }
        }
        Layout::Bar => {
            let x = window.padding + window.cover + window.gap;
            let end = width - window.end_padding - beside;
            let (previous, play, next) = buttons(end - buttons_width, (height + highest) / 2.0);
            let (title, second, sung) = text(x, (height - rows.height()) / 2.0, previous.x - window.gap - x);
            // The core left Close and 4 px before it at the row's end.
            let (close, pin) = close_at(width - (window.end_padding - 4.0), (height - close) / 2.0);
            Places {
                cover: Rect::new(
                    window.padding,
                    (height - window.cover) / 2.0,
                    window.cover,
                    window.cover,
                ),
                title,
                second,
                sung,
                previous,
                play,
                next,
                close,
                pin,
                line,
                veil: 0.0,
            }
        }
        Layout::Cover => {
            let bottom = height - window.inset;
            let (previous, play, next) = buttons((width - buttons_width) / 2.0, bottom);
            let top = bottom - highest - COVER_GAP - rows.height();
            let (title, second, sung) = text(window.inset, top, width - 2.0 * window.inset);
            let (close, pin) = if window.close_at == Close::Top {
                // The two of them in the middle of the width.
                close_at((width - close + beside) / 2.0, window.progress_width + 6.0)
            } else {
                close_at(width - window.inset - close, window.inset)
            };
            Places {
                cover: Rect::new(0.0, 0.0, width, height),
                title,
                second,
                sung,
                previous,
                play,
                next,
                close,
                pin,
                line,
                veil: top,
            }
        }
    }
}

/// `rect` in a window `width` wide that reads from right to left.
pub fn mirrored(rect: Rect, width: f32) -> Rect {
    Rect::new(width - rect.x - rect.width, rect.y, rect.width, rect.height)
}

/// A side or a corner of the window's outline: the sides that move with the
/// pointer when it is dragged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Edge {
    /// -1 the left side, 1 the right one, 0 neither.
    pub across: i8,
    /// -1 the top, 1 the bottom, 0 neither.
    pub down: i8,
}

impl Edge {
    /// How far inside the outline the edge reaches.
    const DEPTH: f32 = 6.0;
    /// How far from a side a corner begins, where the outline has no rounding.
    const CORNER: f32 = 14.0;

    /// The edge at (`x`, `y`) in a window of this size and corner radius;
    /// `None` inside it and out of it.
    pub fn at(x: f32, y: f32, width: f32, height: f32, radius: f32) -> Option<Edge> {
        let inside = depth(x, y, width, height, radius);
        if !(0.0..=Edge::DEPTH).contains(&inside) {
            return None;
        }
        // On a round end the sides are where the outline runs more or less
        // straight up and down.
        let zone = Edge::CORNER.max(radius / 2.0);
        let side = |at: f32, size: f32| {
            if at < zone {
                -1
            } else if at > size - zone {
                1
            } else {
                0
            }
        };
        let edge = Edge {
            across: side(x, width),
            down: side(y, height),
        };
        (edge.across != 0 || edge.down != 0).then_some(edge)
    }

    /// The pointer over it (a CSS cursor name).
    pub fn cursor(self) -> &'static str {
        match (self.across, self.down) {
            (0, _) => "ns-resize",
            (_, 0) => "ew-resize",
            (a, d) if a == d => "nwse-resize",
            _ => "nesw-resize",
        }
    }

    /// Whether the window's top corner at the start of the screen stays where
    /// it is: the only edges to drag where an app cannot move its window.
    pub fn keeps_the_origin(self) -> bool {
        self.across >= 0 && self.down >= 0
    }

    /// The size a drag asks for: `start`'s with the pointer moved by (`dx`,
    /// `dy`). A square window dragged by one side follows that side.
    pub fn size(self, start: &Rect, dx: f32, dy: f32, square: bool) -> (f32, f32) {
        let mut width = start.width + f32::from(self.across) * dx;
        let mut height = start.height + f32::from(self.down) * dy;
        if square && self.down == 0 {
            height = width;
        }
        if square && self.across == 0 {
            width = height;
        }
        (width, height)
    }

    /// Where a window dragged from `start` is at its new size: the opposite
    /// side stays, and in a direction that is not dragged its middle does.
    pub fn frame(self, start: &Rect, width: f32, height: f32) -> Rect {
        let along = |side: i8, start: f32, was: f32, is: f32| match side {
            -1 => start + was - is,
            1 => start,
            _ => (start + (was - is) / 2.0).round(),
        };
        Rect::new(
            along(self.across, start.x, start.width, width),
            along(self.down, start.y, start.height, height),
            width,
            height,
        )
    }
}

/// How far inside the outline (`x`, `y`) is; negative out of it.
fn depth(x: f32, y: f32, width: f32, height: f32, radius: f32) -> f32 {
    let radius = radius.min(width.min(height) / 2.0);
    let x = (x - width / 2.0).abs() - (width / 2.0 - radius);
    let y = (y - height / 2.0).abs() - (height / 2.0 - radius);
    radius - x.max(0.0).hypot(y.max(0.0)) - x.max(y).min(0.0)
}

/// How far row `y` (px, from the top) of an outline with this corner radius
/// is from the window's sides: the parts beyond it are not the window's.
pub fn row_inset(y: f32, height: f32, radius: f32) -> f32 {
    let radius = radius.min(height / 2.0);
    let from_edge = (y + 0.5).min(height - y - 0.5);
    if from_edge >= radius || radius <= 0.0 {
        return 0.0;
    }
    let rise = radius - from_edge;
    radius - (radius * radius - rise * rise).max(0.0).sqrt()
}

/// Whether the window can go back to a place it had: its middle is on a
/// screen. One left on a display that is gone would be pushed to the edge of
/// another, and hide there at once.
pub fn still_there(place: &Rect, screens: &[Screen]) -> bool {
    let (x, y) = (place.x + place.width / 2.0, place.y + place.height / 2.0);
    screens.iter().any(|s| {
        let s = &s.bounds;
        (s.x..s.x + s.width).contains(&x) && (s.y..s.y + s.height).contains(&y)
    })
}

/// Whether the pointer at (`x`, `y`) is on the window kept at an edge, or
/// between it and that edge, where its tab was: there it does not hide, or
/// tab and window would take turns under a pointer at rest.
pub fn on_docked(dock: &WindowDock, x: f32, y: f32) -> bool {
    let (shown, tab) = (&dock.shown, &dock.tab);
    let left = shown.x.min(tab.x);
    let top = shown.y.min(tab.y);
    let right = (shown.x + shown.width).max(tab.x + tab.width);
    let bottom = (shown.y + shown.height).max(tab.y + tab.height);
    (left..=right).contains(&x) && (top..=bottom).contains(&y)
}

/// Who keeps the window above the others.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnTop {
    /// The app asks for it, so Keep on Top is a switch (X11).
    App,
    /// The person, in the desktop's window menu, which Keep on Top… opens:
    /// Wayland lets no app do it.
    Desktop,
    /// Nobody the app can ask: the desktop has no such menu.
    Nobody,
}

/// The desktops that open a window menu for an app on Wayland, as
/// `XDG_CURRENT_DESKTOP` names them.
const MENU_DESKTOPS: [&str; 5] = ["GNOME", "KDE", "COSMIC", "X-Cinnamon", "Pantheon"];

/// `menu` is whether the desktop has a window menu, as GTK knows it from 4.20
/// on; before that its names say it (`XDG_CURRENT_DESKTOP`).
pub fn on_top(on_x11: bool, menu: Option<bool>, desktop: &str) -> OnTop {
    let named = || {
        desktop
            .split(':')
            .any(|name| MENU_DESKTOPS.iter().any(|d| d.eq_ignore_ascii_case(name)))
    };
    if on_x11 {
        OnTop::App
    } else if menu.unwrap_or_else(named) {
        OnTop::Desktop
    } else {
        OnTop::Nobody
    }
}

/// What the window does next at the screen's edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Hide,
    Show,
}

/// When the window, kept at an edge of the screen, slides out of sight and
/// when it comes back (Hide at the Screen's Edge, ADR-0049 §2). The rule
/// alone, without a clock.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EdgeHiding {
    /// The window is kept at an edge it can hide at.
    pub docked: bool,
    /// The pointer is on the window; on its tab while the window is hidden.
    pub pointed: bool,
    /// The window's menu is open.
    pub menu_open: bool,
    /// The keyboard is used in the window.
    pub focused: bool,
    /// The person moves the window or drags its edge.
    pub dragged: bool,
    pub hidden: bool,
}

impl EdgeHiding {
    /// The next step if nothing changes, and after how many ms.
    pub fn due(&self) -> Option<(Step, u32)> {
        use jf_tokens::mini_window::{HIDE_DELAY_MS, SHOW_DELAY_MS};
        if self.hidden {
            // With its edge gone (a display, or Pro) or the keyboard in it, it
            // shows at once.
            if !self.docked || self.focused {
                return Some((Step::Show, 0));
            }
            return self.pointed.then_some((Step::Show, SHOW_DELAY_MS));
        }
        let kept = !self.docked || self.pointed || self.menu_open || self.focused || self.dragged;
        (!kept).then_some((Step::Hide, HIDE_DELAY_MS))
    }

    /// The step was taken.
    pub fn take(&mut self, step: Step) {
        self.hidden = step == Step::Hide;
        // The pointer was on the other of the two, the window or its tab.
        self.pointed = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jf_core::{LookSnapshot, MiniPlayerShape as Shape, MiniWindowLines as Lines};

    /// The Card at Medium, as the look has it by default, and other windows
    /// made from it as the core makes them.
    fn card() -> MiniWindow {
        LookSnapshot::defaults(0).mini_window
    }

    fn window(layout: Layout, shape: Shape, width: f32, height: f32) -> MiniWindow {
        MiniWindow {
            layout,
            shape,
            ..card()
        }
        .sized(width, height)
    }

    const ROWS: Rows = Rows {
        title: 17.0,
        second: 15.0,
        sung: 18.0,
    };

    fn inside(r: &Rect, w: &MiniWindow) -> bool {
        r.x >= -0.01 && r.y >= -0.01 && r.x + r.width <= w.width + 0.01 && r.y + r.height <= w.height + 0.01
    }

    fn apart(a: &Rect, b: &Rect) -> bool {
        a.x + a.width <= b.x + 0.01
            || b.x + b.width <= a.x + 0.01
            || a.y + a.height <= b.y + 0.01
            || b.y + b.height <= a.y + 0.01
    }

    #[test]
    fn a_card_has_the_lines_and_the_buttons_beside_its_cover() {
        let w = card();
        assert_eq!((w.width, w.height), (340.0, 122.0));
        let p = places(&w, &Rows { sung: 0.0, ..ROWS }, false);
        assert_eq!(p.cover, Rect::new(w.padding, w.padding, w.cover, w.cover));
        assert_eq!(p.title.x, w.padding + w.cover + w.gap);
        assert_eq!(p.second.y, p.title.y + 17.0 + 1.0);
        // The lines end before Close, the buttons at the cover's foot.
        assert_eq!(p.title.x + p.title.width, w.width - w.end_padding - w.close - 2.0);
        assert_eq!(p.play.y + p.play.height, w.padding + w.cover);
        assert_eq!(p.previous.y + 1.0, p.play.y + 2.0, "their middles on one line");
        assert_eq!(p.close, Rect::new(340.0 - 8.0 - 22.0, 8.0, 22.0, 22.0));
        // The progress line: 1 px over the edge, between the corners.
        let line = p.line.unwrap();
        assert_eq!(line.y, 122.0 - 1.0 - 2.0);
        assert_eq!(line.x, w.progress_inset);
    }

    #[test]
    fn every_part_has_its_room_in_every_window() {
        for layout in [Layout::Card, Layout::Cover, Layout::Bar] {
            for shape in [Shape::Rounded, Shape::Square, Shape::Capsule] {
                for (width, height) in [
                    (120.0, 120.0),
                    (260.0, 40.0),
                    (340.0, 122.0),
                    (720.0, 220.0),
                    (960.0, 640.0),
                ] {
                    for pinned in [false, true] {
                        let w = window(layout, shape, width, height);
                        // As many rows as the core has room for, at its sizes.
                        let rows = Rows {
                            title: w.title * 1.2,
                            second: if w.lines == Lines::One {
                                0.0
                            } else {
                                w.second * 1.2
                            },
                            sung: 0.0,
                        };
                        let p = places(&w, &rows, pinned);
                        let at = format!("{layout:?} {shape:?} {}x{} {p:?}", w.width, w.height);
                        for part in [p.cover, p.title, p.previous, p.play, p.next, p.close] {
                            assert!(inside(&part, &w), "{at}");
                        }
                        assert!(p.title.width > 20.0, "the title has room: {at}");
                        let mut parts = vec![p.title, p.play, p.previous, p.next, p.close];
                        if pinned {
                            parts.push(p.pin);
                        }
                        if layout != Layout::Cover {
                            parts.push(p.cover);
                        }
                        for (i, a) in parts.iter().enumerate() {
                            for b in &parts[i + 1..] {
                                assert!(apart(a, b), "{a:?} on {b:?}: {at}");
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_circles_buttons_are_in_the_middle_and_its_progress_is_a_ring() {
        let w = window(Layout::Cover, Shape::Capsule, 224.0, 224.0);
        let p = places(&w, &Rows { sung: 0.0, ..ROWS }, false);
        assert_eq!(p.line, None);
        assert_eq!(p.play.x + p.play.width / 2.0, 112.0);
        assert_eq!(p.close.x + p.close.width / 2.0, 112.0);
        assert_eq!(p.veil, p.title.y);
        // With Keep on Top… the two share the middle.
        let pinned = places(&w, &ROWS, true);
        assert_eq!((pinned.pin.x + pinned.close.x + pinned.close.width) / 2.0, 112.0);
        // Read from right to left everything is on the other side.
        let m = mirrored(p.previous, w.width);
        assert!((m.x - p.next.x).abs() < 0.01);
    }

    #[test]
    fn the_outline_has_sides_and_corners_to_drag() {
        let at = |x: f32, y: f32| Edge::at(x, y, 340.0, 122.0, 16.0);
        let edge = |across, down| Some(Edge { across, down });
        assert_eq!(at(2.0, 60.0), edge(-1, 0));
        assert_eq!(at(338.0, 60.0), edge(1, 0));
        assert_eq!(at(170.0, 1.0), edge(0, -1));
        assert_eq!(at(170.0, 121.0), edge(0, 1));
        assert_eq!(at(336.0, 116.0), edge(1, 1));
        assert_eq!(at(170.0, 60.0), None, "inside");
        assert_eq!(at(0.5, 0.5), None, "out of the round corner");
        assert_eq!(Edge { across: 1, down: 1 }.cursor(), "nwse-resize");
        assert_eq!(Edge { across: -1, down: 1 }.cursor(), "nesw-resize");
        assert!(Edge { across: 1, down: 0 }.keeps_the_origin());
        assert!(!Edge { across: 1, down: -1 }.keeps_the_origin());
    }

    #[test]
    fn a_drag_moves_the_side_it_holds() {
        let start = Rect::new(100.0, 50.0, 340.0, 122.0);
        let left = Edge { across: -1, down: 0 };
        assert_eq!(left.size(&start, -40.0, 9.0, false), (380.0, 122.0));
        assert_eq!(
            left.frame(&start, 380.0, 130.0),
            Rect::new(60.0, 46.0, 380.0, 130.0)
        );
        let corner = Edge { across: 1, down: 1 };
        assert_eq!(corner.size(&start, 20.0, 10.0, false), (360.0, 132.0));
        assert_eq!(
            corner.frame(&start, 360.0, 132.0),
            Rect::new(100.0, 50.0, 360.0, 132.0)
        );
        // A square follows the side that is dragged.
        let cover = Rect::new(0.0, 0.0, 224.0, 224.0);
        assert_eq!(left.size(&cover, -40.0, 0.0, true), (264.0, 264.0));
        let bottom = Edge { across: 0, down: 1 };
        assert_eq!(bottom.size(&cover, 5.0, -24.0, true), (200.0, 200.0));
    }

    #[test]
    fn the_outlines_rows_follow_its_corners() {
        assert_eq!(row_inset(0.0, 100.0, 0.0), 0.0);
        assert_eq!(row_inset(50.0, 100.0, 16.0), 0.0);
        assert!(row_inset(0.0, 100.0, 16.0) > 10.0);
        // A circle's middle row reaches its sides, its first almost nothing.
        assert!(row_inset(49.0, 100.0, 50.0) < 0.1);
        assert!(row_inset(0.0, 100.0, 50.0) > 40.0);
        assert_eq!(row_inset(3.0, 100.0, 50.0), row_inset(96.0, 100.0, 50.0));
    }

    fn screen(x: f32, width: f32, height: f32) -> Screen {
        let bounds = Rect::new(x, 0.0, width, height);
        Screen { bounds, work: bounds }
    }

    #[test]
    fn keep_on_top_is_a_switch_only_where_the_app_can_do_it() {
        assert_eq!(on_top(true, None, "ubuntu:GNOME"), OnTop::App);
        assert_eq!(on_top(true, Some(false), ""), OnTop::App);
        // On Wayland the desktop's menu, where there is one.
        for desktop in ["GNOME", "ubuntu:GNOME", "KDE", "pantheon"] {
            assert_eq!(on_top(false, None, desktop), OnTop::Desktop, "{desktop}");
        }
        for desktop in ["", "sway", "Hyprland", "weston", "GNOMEish"] {
            assert_eq!(on_top(false, None, desktop), OnTop::Nobody, "{desktop}");
        }
        // What GTK heard from the desktop itself goes before its name.
        assert_eq!(on_top(false, Some(true), "sway"), OnTop::Desktop);
        assert_eq!(on_top(false, Some(false), "GNOME"), OnTop::Nobody);
    }

    #[test]
    fn a_place_on_a_display_that_is_gone_is_forgotten() {
        let (laptop, beside) = (screen(0.0, 1366.0, 768.0), screen(1366.0, 1920.0, 1080.0));
        let there = Rect::new(2600.0, 40.0, 340.0, 122.0);
        assert!(still_there(&there, &[laptop, beside]));
        assert!(!still_there(&there, &[laptop]));
        assert!(!still_there(&there, &[]));
        // Dragged partly over the edge it is still there, and stays at it.
        assert!(still_there(&Rect::new(1190.0, 40.0, 340.0, 122.0), &[laptop]));
        assert!(!still_there(&Rect::new(1200.0, 40.0, 340.0, 122.0), &[laptop]));
    }

    #[test]
    fn a_pointer_between_the_window_and_its_edge_keeps_it() {
        let screen = screen(0.0, 1600.0, 900.0);
        let dock = jf_core::dock_window(Rect::new(1255.0, 300.0, 340.0, 122.0), &[screen]).unwrap();
        // 8 px from the edge, where the tab was, and on the window.
        assert!(on_docked(&dock, 1599.0, 360.0));
        assert!(on_docked(&dock, 1300.0, 310.0));
        assert!(!on_docked(&dock, 1200.0, 360.0));
        assert!(!on_docked(&dock, 1599.0, 500.0));
    }

    #[test]
    fn at_the_edge_it_hides_when_the_pointer_has_left() {
        let mut e = EdgeHiding {
            docked: true,
            ..EdgeHiding::default()
        };
        assert_eq!(e.due(), Some((Step::Hide, 600)));
        for kept in [
            EdgeHiding { pointed: true, ..e },
            EdgeHiding { menu_open: true, ..e },
            EdgeHiding { focused: true, ..e },
            EdgeHiding { dragged: true, ..e },
            EdgeHiding { docked: false, ..e },
        ] {
            assert_eq!(kept.due(), None, "{kept:?}");
        }
        e.take(Step::Hide);
        assert_eq!(e.due(), None, "hidden it stays so");
        e.pointed = true;
        assert_eq!(e.due(), Some((Step::Show, 80)));
        e.take(Step::Show);
        assert_eq!(e.due(), Some((Step::Hide, 600)));
        // Its edge gone, it comes back at once.
        e.take(Step::Hide);
        e.docked = false;
        assert_eq!(e.due(), Some((Step::Show, 0)));
    }
}
