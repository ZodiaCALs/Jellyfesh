//! The window on its screens: where it first opens, how it grows, and the
//! edge it hides at (Hide at the Screen's Edge, Jellyfesh Pro).

use serde::{Deserialize, Serialize};

/// A rectangle, y downwards.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Rect {
        Rect { x, y, width, height }
    }

    fn right(&self) -> f32 {
        self.x + self.width
    }

    fn bottom(&self) -> f32 {
        self.y + self.height
    }

    /// The area the two share.
    fn shared(&self, other: &Rect) -> f32 {
        let width = self.right().min(other.right()) - self.x.max(other.x);
        let height = self.bottom().min(other.bottom()) - self.y.max(other.y);
        width.max(0.0) * height.max(0.0)
    }

    /// The squared distance between the centres.
    fn apart(&self, other: &Rect) -> f32 {
        let x = (self.x + self.width / 2.0) - (other.x + other.width / 2.0);
        let y = (self.y + self.height / 2.0) - (other.y + other.height / 2.0);
        x * x + y * y
    }
}

/// A display: all of it, and the part windows may use (without the menu bar,
/// the Dock or the taskbar).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Screen {
    pub bounds: Rect,
    pub work: Rect,
}

/// An edge the window can hide at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Edge {
    Left,
    Right,
    Top,
}

/// How near an edge a dropped window hides there.
pub const SNAP: f32 = 8.0;
/// The gap between the edge and the window while it shows there.
pub const EDGE_GAP: f32 = 8.0;
/// The least gap to the edges it does not hide at, more than [`SNAP`], so a
/// window in a corner stays with its edge.
const SIDE_GAP: f32 = 16.0;
/// The tab that stays at the edge while the window is hidden: how far it
/// stands out, and its length along the edge.
pub const TAB: f32 = 12.0;
pub const TAB_LENGTH: f32 = 72.0;
/// The gap to the screen's corner where the window first opens.
const FIRST_GAP: f32 = 24.0;

/// Where the window is while it is kept at an edge.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Dock {
    pub edge: Edge,
    /// Where it shows.
    pub shown: Rect,
    /// Where it is hidden, wholly past the edge.
    pub hidden: Rect,
    /// The tab at the edge that brings it back.
    pub tab: Rect,
}

/// The screen a window is on: the one it covers most, or the nearest.
fn screen_of<'a>(window: &Rect, screens: &'a [Screen]) -> Option<&'a Screen> {
    let on = screens
        .iter()
        .max_by(|a, b| window.shared(&a.bounds).total_cmp(&window.shared(&b.bounds)))?;
    if window.shared(&on.bounds) > 0.0 {
        return Some(on);
    }
    screens
        .iter()
        .min_by(|a, b| window.apart(&a.bounds).total_cmp(&window.apart(&b.bounds)))
}

/// `at` kept so that a length of `size` stays within `start..start + room`, or
/// at `start` when it has no room.
fn within(at: f32, size: f32, start: f32, room: f32) -> f32 {
    at.min(start + room - size).max(start)
}

/// The window kept wholly inside `work`.
fn inside(window: Rect, work: &Rect) -> Rect {
    Rect {
        x: within(window.x, window.width, work.x, work.width),
        y: within(window.y, window.height, work.y, work.height),
        ..window
    }
}

/// The edge a window dropped at `window` hides at, or `None` when it is clear
/// of every edge that can hide it. An edge can when the desktop has nothing
/// of its own there (a taskbar, the Dock, the menu bar) and no other display
/// continues past it, where the window would only move onto that display.
pub fn dock(window: Rect, screens: &[Screen]) -> Option<Dock> {
    let screen = screen_of(&window, screens)?;
    let (bounds, work) = (&screen.bounds, &screen.work);
    let free = |edge: Edge| {
        let (own, other_starts): (f32, &dyn Fn(&Rect) -> bool) = match edge {
            Edge::Left => (work.x - bounds.x, &|o| (o.right() - bounds.x).abs() < 1.0),
            Edge::Right => (bounds.right() - work.right(), &|o| {
                (o.x - bounds.right()).abs() < 1.0
            }),
            Edge::Top => (work.y - bounds.y, &|o| (o.bottom() - bounds.y).abs() < 1.0),
        };
        let beside = |o: &Rect| match edge {
            Edge::Left | Edge::Right => o.y < window.bottom() && o.bottom() > window.y,
            Edge::Top => o.x < window.right() && o.right() > window.x,
        };
        own.abs() < 1.0
            && !screens
                .iter()
                .any(|s| s.bounds != *bounds && other_starts(&s.bounds) && beside(&s.bounds))
    };
    let gaps = [
        (Edge::Left, window.x - bounds.x),
        (Edge::Right, bounds.right() - window.right()),
        (Edge::Top, window.y - bounds.y),
    ];
    // In a corner: the edge the window went past furthest, the sides before the top.
    let (edge, _) = gaps
        .into_iter()
        .filter(|(edge, gap)| *gap <= SNAP && free(*edge))
        .min_by(|a, b| a.1.total_cmp(&b.1))?;
    let work = Rect::new(
        work.x + SIDE_GAP,
        work.y + SIDE_GAP,
        work.width - 2.0 * SIDE_GAP,
        work.height - 2.0 * SIDE_GAP,
    );
    let mut shown = inside(window, &work);
    let mut hidden = shown;
    let tab = match edge {
        Edge::Left | Edge::Right => {
            let length = TAB_LENGTH.min(shown.height);
            let y = shown.y + (shown.height - length) / 2.0;
            if edge == Edge::Left {
                shown.x = bounds.x + EDGE_GAP;
                hidden.x = bounds.x - shown.width;
                Rect::new(bounds.x, y, TAB, length)
            } else {
                shown.x = bounds.right() - EDGE_GAP - shown.width;
                hidden.x = bounds.right();
                Rect::new(bounds.right() - TAB, y, TAB, length)
            }
        }
        Edge::Top => {
            let length = TAB_LENGTH.min(shown.width);
            shown.y = bounds.y + EDGE_GAP;
            hidden.y = bounds.y - shown.height;
            Rect::new(shown.x + (shown.width - length) / 2.0, bounds.y, length, TAB)
        }
    };
    Some(Dock {
        edge,
        shown,
        hidden,
        tab,
    })
}

/// Where the window opens the first time: the top corner at the end of the
/// screen, clear of its edges.
pub fn first_place(width: f32, height: f32, screen: &Screen) -> Rect {
    let work = &screen.work;
    inside(
        Rect::new(
            work.right() - width - FIRST_GAP,
            work.y + FIRST_GAP,
            width,
            height,
        ),
        work,
    )
}

/// The window with a new size (another layout or size): the sides nearest to
/// the screen's stay where they are, so it grows into the screen, and all of
/// it is on the screen.
pub fn resized(window: Rect, width: f32, height: f32, screens: &[Screen]) -> Rect {
    let Some(screen) = screen_of(&window, screens) else {
        return Rect::new(window.x, window.y, width, height);
    };
    let work = &screen.work;
    let x = if window.x + window.width / 2.0 > work.x + work.width / 2.0 {
        window.right() - width
    } else {
        window.x
    };
    let y = if window.y + window.height / 2.0 > work.y + work.height / 2.0 {
        window.bottom() - height
    } else {
        window.y
    };
    inside(Rect::new(x, y, width, height), work)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// 1920 × 1080 with a taskbar of 48 at the bottom.
    const DESKTOP: Screen = Screen {
        bounds: Rect::new(0.0, 0.0, 1920.0, 1080.0),
        work: Rect::new(0.0, 0.0, 1920.0, 1032.0),
    };

    fn card(x: f32, y: f32) -> Rect {
        Rect::new(x, y, 340.0, 122.0)
    }

    #[test]
    fn a_window_clear_of_the_edges_stays() {
        assert_eq!(dock(card(700.0, 400.0), &[DESKTOP]), None);
        assert_eq!(
            dock(card(24.0, 24.0), &[DESKTOP]),
            None,
            "the usual gap is no dock"
        );
        assert_eq!(
            dock(card(700.0, 905.0), &[DESKTOP]),
            None,
            "the bottom never hides it"
        );
        assert_eq!(dock(card(0.0, 0.0), &[]), None);
    }

    #[test]
    fn dropped_at_a_side_it_hides_past_it_behind_a_tab() {
        let left = dock(card(-60.0, 300.0), &[DESKTOP]).unwrap();
        assert_eq!(left.edge, Edge::Left);
        assert_eq!(left.shown, card(8.0, 300.0));
        assert_eq!(left.hidden, card(-340.0, 300.0));
        assert_eq!(left.tab, Rect::new(0.0, 325.0, 12.0, 72.0));
        let right = dock(card(1920.0 - 340.0 - 4.0, 300.0), &[DESKTOP]).unwrap();
        assert_eq!(right.edge, Edge::Right);
        assert_eq!(right.shown, card(1920.0 - 348.0, 300.0));
        assert_eq!(right.hidden, card(1920.0, 300.0));
        assert_eq!(right.tab, Rect::new(1908.0, 325.0, 12.0, 72.0));
        let top = dock(card(700.0, -10.0), &[DESKTOP]).unwrap();
        assert_eq!(top.edge, Edge::Top);
        assert_eq!(top.shown, card(700.0, 8.0));
        assert_eq!(top.hidden, card(700.0, -122.0));
        assert_eq!(top.tab, Rect::new(834.0, 0.0, 72.0, 12.0));
        // A bar's tab is no longer than the bar is high.
        let bar = dock(Rect::new(-5.0, 300.0, 400.0, 44.0), &[DESKTOP]).unwrap();
        assert_eq!(bar.tab, Rect::new(0.0, 300.0, 12.0, 44.0));
    }

    /// Where it shows, it is still docked: the same answer again, so an app can
    /// ask when the window opens at the place it kept.
    #[test]
    fn the_place_it_shows_at_docks_again() {
        for window in [
            card(-60.0, 300.0),
            card(1700.0, 1000.0),
            card(700.0, -10.0),
            card(-10.0, -40.0),
        ] {
            let first = dock(window, &[DESKTOP]).unwrap();
            assert_eq!(dock(first.shown, &[DESKTOP]), Some(first));
        }
    }

    #[test]
    fn in_a_corner_the_side_it_went_past_furthest_wins() {
        assert_eq!(dock(card(-40.0, -10.0), &[DESKTOP]).unwrap().edge, Edge::Left);
        assert_eq!(dock(card(-10.0, -40.0), &[DESKTOP]).unwrap().edge, Edge::Top);
        assert_eq!(
            dock(card(0.0, 0.0), &[DESKTOP]).unwrap().edge,
            Edge::Left,
            "even: the side"
        );
        // Hidden at a side, it stays wholly between the top and the taskbar.
        let low = dock(card(-40.0, 1000.0), &[DESKTOP]).unwrap();
        assert_eq!(low.shown.y, 1032.0 - 122.0 - 16.0);
    }

    /// The desktop's own bars keep their edges: the Mac's menu bar, a Dock at
    /// the side, a taskbar at the left.
    #[test]
    fn edges_with_a_bar_do_not_hide_it() {
        let mac = Screen {
            bounds: Rect::new(0.0, 0.0, 1512.0, 982.0),
            work: Rect::new(64.0, 38.0, 1448.0, 944.0),
        };
        assert_eq!(dock(card(700.0, 0.0), &[mac]), None, "the menu bar");
        assert_eq!(dock(card(0.0, 300.0), &[mac]), None, "the Dock at the left");
        assert_eq!(dock(card(1400.0, 300.0), &[mac]).unwrap().edge, Edge::Right);
    }

    /// Between two displays the window would only move onto the other one.
    #[test]
    fn an_edge_another_display_continues_past_does_not_hide_it() {
        let second = Screen {
            bounds: Rect::new(1920.0, 200.0, 1280.0, 720.0),
            work: Rect::new(1920.0, 200.0, 1280.0, 672.0),
        };
        let both = [DESKTOP, second];
        assert_eq!(dock(card(1600.0, 400.0), &both), None);
        assert_eq!(
            dock(card(1600.0, 40.0), &both).unwrap().edge,
            Edge::Right,
            "beside the second display's top there is nothing"
        );
        assert_eq!(dock(card(1925.0, 400.0), &both), None, "and back from the second");
        assert_eq!(dock(card(2900.0, 400.0), &both).unwrap().edge, Edge::Right);
    }

    #[test]
    fn it_first_opens_at_the_top_end_corner() {
        assert_eq!(first_place(340.0, 122.0, &DESKTOP), card(1556.0, 24.0));
        let small = Screen {
            bounds: Rect::new(0.0, 0.0, 300.0, 200.0),
            work: Rect::new(0.0, 0.0, 300.0, 200.0),
        };
        let first = first_place(340.0, 122.0, &small);
        assert_eq!(first.x, 0.0, "wider than the screen: from its start");
    }

    #[test]
    fn a_new_size_grows_into_the_screen() {
        // At the top right: the right and top sides stay.
        assert_eq!(
            resized(card(1556.0, 24.0), 424.0, 152.0, &[DESKTOP]),
            Rect::new(1472.0, 24.0, 424.0, 152.0)
        );
        // At the bottom left: the left and bottom sides stay.
        assert_eq!(
            resized(card(24.0, 880.0), 320.0, 320.0, &[DESKTOP]),
            Rect::new(24.0, 682.0, 320.0, 320.0)
        );
        // Off the screen (a display was unplugged): back on it.
        let back = resized(card(4000.0, 300.0), 340.0, 122.0, &[DESKTOP]);
        assert_eq!(back.x, 1580.0);
        assert_eq!(
            resized(card(5.0, 5.0), 10.0, 10.0, &[]),
            Rect::new(5.0, 5.0, 10.0, 10.0)
        );
    }

    proptest! {
        /// Whatever the place: what shows is wholly on the display, what is hidden is
        /// wholly past it, and the tab is on it.
        #[test]
        fn docks_are_on_and_off_the_screen(
            x in -2000.0_f32..3000.0,
            y in -2000.0_f32..3000.0,
            width in 120.0_f32..960.0,
            height in 40.0_f32..640.0,
        ) {
            let window = Rect::new(x, y, width, height);
            if let Some(d) = dock(window, &[DESKTOP]) {
                let bounds = DESKTOP.bounds;
                prop_assert!((bounds.shared(&d.shown) - width * height).abs() < 1.0);
                prop_assert_eq!(bounds.shared(&d.hidden), 0.0);
                prop_assert!((bounds.shared(&d.tab) - d.tab.width * d.tab.height).abs() < 1.0);
                let again = dock(d.shown, &[DESKTOP]);
                prop_assert_eq!(again.map(|a| a.edge), Some(d.edge));
            }
            let grown = resized(window, width, height, &[DESKTOP]);
            prop_assert!(grown.x >= 0.0 && grown.y >= 0.0);
        }
    }
}
