//! Where the player goes (design-controls.md, "Mini-player and the desktop
//! player bar", "Library"): the floating mini-player capsule under 900 px,
//! the player bar from 900 px, the room pages leave for it, the capsule's
//! progress line, how far a large page title has scrolled away, and the
//! bands where content fades out (Luminous: the pages fade out just above
//! the floating player; the lyrics fade at their ends).

use jf_core::{MiniPlayerStyle, NowPlayingLayout};
use jf_tokens::{edge_blur, player, space};

use crate::logic::seek::Line;

/// The narrowest window (px) that shows the player bar; narrower windows
/// show the mini-player capsule. The bar then narrows by its own width, as
/// the web's does (`playerbar.rs`).
pub const PLAYER_BAR_MIN_WIDTH: u32 = 900;

/// The player bar's artwork and lines grow this wide before the transport
/// grows (docs/ui.md, the player bar, v0.0.9).
pub const BAR_LINES_COMFORTABLE: i32 = 280;
/// The player bar's transport (the capsule above the scrubber): from this
/// wide (or its controls' own width, if wider) up to this.
pub const BAR_TRANSPORT_MIN: i32 = 232;
pub const BAR_TRANSPORT_MAX: i32 = 340;
/// The heart after the bar's two lines (docs/ui.md, v0.0.10): 32 px of its
/// own, 4 px after them, at every width, outside the lines' 112–280 px.
pub const BAR_HEART: i32 = 36;

/// Where the player bar's tools fold as it narrows (docs/ui.md, "Room for
/// the title"), so the title keeps at least its v0.0.9 room with the heart:
/// under 1,100 px the volume slider folds into its button; then, under
/// 900 px, the mini player button moves into More; only then Lyrics and
/// Queue (under 760 px) and the volume button (under 640 px), where v0.0.9
/// folded them.
pub const BAR_SLIDER_FOLDS_UNDER: i32 = 1100;
pub const BAR_MINI_FOLDS_UNDER: i32 = 900;
pub const BAR_PANES_FOLD_UNDER: i32 = 760;
pub const BAR_VOLUME_FOLDS_UNDER: i32 = 640;

/// Narrower than this, the player bar goes. It shows from a 900 px window,
/// where the sidebar and the gutters leave it 588 px, so it is only this
/// narrow while a narrowing window switches to the capsule or the phone
/// tabs (the switch comes after the allocation that crossed the
/// breakpoint): hidden, it is never laid out short of its least width.
pub const BAR_HIDES_UNDER: i32 = 560;

/// Jellyfesh Web's settings rows (`.row` and its `.text`): the text has a
/// basis of 220 px beside the row's control.
pub const ROW_TEXT_BASIS: i32 = 220;

/// Whether a line `width` px wide puts its control (`control` px wide,
/// `gap` px after the text) under its text, as the web's wrapping rows do
/// once the text would have less than `basis` px beside it: a settings
/// row's [`ROW_TEXT_BASIS`], or the text's own width in a page's head (a
/// source's name with Accounts and Browse after it).
pub fn wraps(width: i32, basis: i32, gap: i32, control: i32) -> bool {
    width < basis + gap + control
}

/// The space a row of pill tabs keeps between the chosen one and its ends
/// when it scrolls to show it (the web's `scroll-padding-inline`).
pub const TAB_REVEAL_PADDING: f64 = 4.0;

/// Where a sideways scroll at `value` (showing `page` px of `upper`) goes
/// to show the stretch from `start`, `size` px wide, whole and `padding`
/// px from its ends (a phone's pill tabs, so the chosen one is in view):
/// it stays put when the stretch shows already, moves no further than
/// needed, and never past its own ends.
pub fn reveal(value: f64, page: f64, upper: f64, start: f64, size: f64, padding: f64) -> f64 {
    let (from, to) = (start - padding, start + size + padding);
    let wanted = if from < value || to - from > page {
        from
    } else if to > value + page {
        to - page
    } else {
        value
    };
    wanted.clamp(0.0, (upper - page).max(0.0))
}

/// Where children `widths` px wide and `gap` px apart begin a new line in a
/// row `width` px wide, as words do: the index of each line's first one. One
/// wider than the row has a line of its own.
pub fn flow_lines(widths: &[i32], width: i32, gap: i32) -> Vec<usize> {
    let mut lines = Vec::new();
    let mut end = 0;
    for (i, &w) in widths.iter().enumerate() {
        if lines.is_empty() || end + gap + w > width {
            lines.push(i);
            end = w;
        } else {
            end += gap + w;
        }
    }
    lines
}

/// An equaliser band's least column: its frequency label at 11 px ("16k").
/// The web's bands are `repeat(10, minmax(0, 1fr))`, its sliders
/// overflowing their cells; here the slider overflows its column alike.
pub const EQ_BAND_LEAST: i32 = 20;

/// Where columns `gap` px apart go across `width` px, one for each entry of
/// `least` (its child's least width), as `(x, width)`: equal shares, as a
/// homogeneous GTK box gives them (the first columns take the odd pixels),
/// and a child wider than its share centred on it at its least width.
pub fn even_columns(width: i32, gap: i32, least: &[i32]) -> Vec<(i32, i32)> {
    let n = least.len() as i32;
    if n == 0 {
        return Vec::new();
    }
    let free = (width - gap * (n - 1)).max(0);
    let (share, extra) = (free / n, free % n);
    let mut x = 0;
    least
        .iter()
        .enumerate()
        .map(|(i, &child)| {
            let column = share + i32::from((i as i32) < extra);
            let w = column.max(child);
            let at = x + (column - w) / 2;
            x += column + gap;
            (at, w)
        })
        .collect()
}

/// What a bar `width` px wide has folded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BarFolds {
    /// The volume slider is in a popover from its button.
    pub slider: bool,
    /// The mini player button is in More.
    pub mini: bool,
    /// Lyrics and Queue are left to Now Playing and the keyboard.
    pub panes: bool,
    /// The volume button is left to the keyboard.
    pub volume: bool,
}

/// What the bar folds at `width` px, in order (the widths are increasing
/// steps of one another).
pub fn bar_folds(width: i32) -> BarFolds {
    BarFolds {
        slider: width < BAR_SLIDER_FOLDS_UNDER,
        mini: width < BAR_MINI_FOLDS_UNDER,
        panes: width < BAR_PANES_FOLD_UNDER,
        volume: width < BAR_VOLUME_FOLDS_UNDER,
    }
}

/// The widths of the player bar's artwork-and-lines and transport columns.
/// The first column is `lines` and the heart's [`BAR_HEART`] after them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BarColumns {
    pub lines: i32,
    pub transport: i32,
}

/// How the player bar shares `width` (docs/ui.md, v0.0.9 and v0.0.10): the
/// tools keep their own width (`tools`), with `gap` between the columns,
/// and the heart its 36 px; the artwork and lines get at least 112 px and
/// the transport at least 232 (or `transport_min`, its controls' width, if
/// wider). More room goes first to the artwork and lines, up to 280 px,
/// then to the transport, up to 340, then to the artwork and lines again.
/// Too narrow for both minimums, the transport keeps its own and the lines
/// take what is left.
pub fn bar_columns(width: i32, tools: i32, gap: i32, transport_min: i32) -> BarColumns {
    let least = transport_min.max(BAR_TRANSPORT_MIN);
    let free = (width - tools - 2 * gap - BAR_HEART).max(0);
    let transport = (free - BAR_LINES_COMFORTABLE)
        .clamp(least, BAR_TRANSPORT_MAX.max(least))
        .min(free);
    BarColumns {
        lines: free - transport,
        transport,
    }
}

/// The floating player along the bottom of the library.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chrome {
    /// The capsule: art, two lines of type, play and next.
    Mini,
    /// The desktop player bar: art and titles, transport and seek bar,
    /// Lyrics, Queue and volume.
    Bar,
}

impl Chrome {
    /// The player's height (player tokens).
    pub fn height(self) -> f64 {
        f64::from(match self {
            Chrome::Mini => player::MINI_HEIGHT,
            Chrome::Bar => player::BAR_HEIGHT,
        })
    }
}

/// The phone tab bar (Jellyfesh Web's `.tabs`): 68 px high, `space.s6`
/// above the window's bottom edge, 14 px from its sides.
pub const TABS_HEIGHT: i32 = 68;
pub const TABS_BOTTOM: i32 = space::S6 as i32;
pub const TABS_SIDE: i32 = 14;

/// How far above the window's bottom edge the player floats: `space.s4`,
/// or over the phone tabs with `space.s3` between (the web's dock).
pub fn dock_bottom(phone: bool) -> i32 {
    if phone {
        TABS_HEIGHT + TABS_BOTTOM + space::S3 as i32
    } else {
        space::S4 as i32
    }
}

/// The room a scrolled page leaves under its last row, so the floating
/// player (`chrome`, while something is queued) and the phone tabs never
/// cover it: everything up to the top of the highest of them, and
/// `space.s4` more.
pub fn bottom_room(chrome: Option<Chrome>, phone: bool) -> i32 {
    let gap = space::S4 as i32;
    match chrome {
        Some(c) => dock_bottom(phone) + c.height().round() as i32 + gap,
        None if phone => TABS_HEIGHT + TABS_BOTTOM + gap,
        None => 0,
    }
}

/// The space a scrolled page leaves after its last row, inside the room
/// [`bottom_room`] leaves under the page: Jellyfesh Web's `.content` ends
/// `edge-blur.bottom-height` and `space.s7` (`space.s4` on phones) above
/// the floating player, the phone tabs or, with neither, the window's
/// bottom edge. So the last row can scroll clear of the fade above the
/// player, with that much to spare.
pub fn page_end(room: i32, phone: bool) -> i32 {
    // The top of the player or the tabs: the room less its `space.s4`.
    let floor = if room > 0 { room - space::S4 as i32 } else { 0 };
    let gap = if phone { space::S4 } else { space::S7 } as i32;
    floor + edge_blur::BOTTOM_HEIGHT as i32 + gap - room
}

/// How far a short message stays above the window's bottom edge: `space.s3`
/// above the floating player or the phone tabs, whose room [`bottom_room`]
/// gives, so that it never covers what plays; libadwaita's own 24 px without
/// either.
pub fn message_bottom(room: i32) -> i32 {
    if room > 0 {
        room - space::S4 as i32 + space::S3 as i32
    } else {
        24
    }
}

/// The content's side gutters (the web's `layout.gutter-fluid`, at most
/// 32 px from 800 px wide, and `space.s4` on phones). Between 761 and 800 px
/// the web's is a pixel or two less; the app keeps 32.
pub fn gutter(phone: bool) -> i32 {
    if phone {
        space::S4 as i32
    } else {
        jf_tokens::layout::GUTTER_FLUID.max as i32
    }
}

/// The breakpoint condition for the player bar (libadwaita syntax).
pub fn bar_condition() -> String {
    format!("min-width: {PLAYER_BAR_MIN_WIDTH}px")
}

/// The mini-player's progress line (`player.mini-progress`, 2 px) along
/// the capsule's bottom edge: inset from both ends by the capsule's corner
/// radius, and never less than `player.mini-radius`, so it runs along the
/// straight part of the edge; flush with the edge.
pub fn mini_line(width: f64, height: f64, corner_radius: f64) -> Line {
    let radius = corner_radius.min(height / 2.0).max(0.0);
    let inset = radius.max(f64::from(player::MINI_RADIUS));
    let thickness = f64::from(player::MINI_PROGRESS);
    let x0 = inset.min(width / 2.0);
    Line {
        x0,
        x1: (width - inset).max(x0),
        y: height - thickness / 2.0,
    }
}

/// Album covers in the grid (Luminous): about this wide, four per row in
/// the default window (the approved mock-up's 214 px).
pub const GRID_COVER: f64 = 214.0;
/// The narrowest a grid cover gets, so two columns fit a 360 px window.
pub const GRID_COVER_MIN: i32 = 140;
/// Room around each cover in the grid (`space.s2` each side).
const GRID_CELL_PADDING: f64 = 2.0 * space::S2 as f64;

/// How many columns of covers a grid `width` px wide shows: as many as
/// keep them near `cover` px, at least two and at most twelve.
pub fn grid_columns(width: f64, cover: f64) -> u32 {
    if width <= 0.0 || cover <= 0.0 {
        return 2;
    }
    (width / (cover + GRID_CELL_PADDING)).round().clamp(2.0, 12.0) as u32
}

/// How far above the floating player the pages fade out (Luminous): the
/// player's margin (`space.s4`) and as much again, so the last visible row
/// dissolves just before the capsule.
pub const PLAYER_FADE: f64 = 2.0 * space::S4 as f64;

/// The fade bands (top, bottom) for content `height` px high, each at most
/// what was asked and together never more than the height, so short views
/// keep their middle opaque. Negative requests count as none.
pub fn fade_bands(height: f64, top: f64, bottom: f64) -> (f64, f64) {
    let (top, bottom) = (top.max(0.0), bottom.max(0.0));
    let height = height.max(0.0);
    let total = top + bottom;
    if total <= height || total == 0.0 {
        (top, bottom)
    } else {
        let k = height / total;
        (top * k, bottom * k)
    }
}

/// How much of a large title (its height `title_height`, scrolled by
/// `scrolled` px) has gone under the header bar, 0 to 1: the header bar's
/// own small title fades in as the large one leaves.
pub fn title_hidden(scrolled: f64, title_top: f64, title_height: f64) -> f64 {
    if title_height <= 0.0 {
        return 1.0;
    }
    ((scrolled - title_top) / title_height).clamp(0.0, 1.0)
}

/// The player at the bottom for the look's style (ADR-0020), and whether
/// it floats at the trailing corner: Bar is v0.0.6 (the bar in wide
/// windows, the capsule in narrow ones), Compact the capsule at every
/// width, Floating a smaller capsule at the trailing corner.
pub fn chrome_for(style: MiniPlayerStyle, wide: bool) -> (Chrome, bool) {
    match style {
        MiniPlayerStyle::Bar => (if wide { Chrome::Bar } else { Chrome::Mini }, false),
        MiniPlayerStyle::Compact => (Chrome::Mini, false),
        MiniPlayerStyle::Floating => (Chrome::Mini, true),
    }
}

/// The floating capsule's widest (px); the capsule at the bottom centre
/// is up to 560 px.
pub const FLOATING_WIDTH: i32 = 360;

/// How Now Playing arranges itself for the look's layout (ADR-0020).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arrangement {
    /// The v0.0.6 stage: the artwork beside the pane.
    Stage,
    /// A large cover with the line being sung below it, in place of the
    /// Lyrics pane.
    Cover,
    /// The pane across the view, a small cover in the corner.
    WidePane,
}

/// Stage is v0.0.6. Artwork shows the cover and the sung line in place of
/// the Lyrics pane, and Queue, Info and Comments beside the cover as on the
/// stage. Lyrics puts any pane across the view. Narrow views keep their
/// one-thing-at-a-time layout.
pub fn arrangement(layout: NowPlayingLayout, lyrics_shown: bool, narrow: bool) -> Arrangement {
    if narrow {
        return Arrangement::Stage;
    }
    match layout {
        NowPlayingLayout::Stage => Arrangement::Stage,
        NowPlayingLayout::Artwork if lyrics_shown => Arrangement::Cover,
        NowPlayingLayout::Artwork => Arrangement::Stage,
        NowPlayingLayout::Lyrics => Arrangement::WidePane,
    }
}

/// The cover in the Artwork layout: up to 520 px, as the view allows (the
/// top bar, the dock, the title on up to two lines and the sung line with
/// its translation take about 480 px of the height, and the cover at most
/// half the width), never under 180.
pub fn cover_side(width: i32, height: i32) -> i32 {
    520.min(width / 2).min(height - 480).max(180)
}

/// The artwork's side in a narrow Now Playing showing the player alone:
/// `side` (what the view's size leaves it with titles of usual length), or
/// less when the player's other parts, as laid out (`chrome`: the top bar,
/// the gaps, the titles, the dock and any frame round the artwork), would
/// otherwise take the player past the view's `height` and push the dock
/// down from where it is beside the panels; never under `least`.
pub fn art_within(side: i32, height: i32, chrome: i32, least: i32) -> i32 {
    side.min(height - chrome).max(least)
}

/// Home's Compact sections (ADR-0050): columns at least this wide, this far
/// apart, with at most this many rows.
pub const COMPACT_COLUMN_MIN: i32 = 260;
pub const COMPACT_GAP: i32 = 12;
pub const COMPACT_ROWS: usize = 4;
/// The most items a section can show: three columns on the widest page, whose
/// content is 1,036 px wide.
pub const COMPACT_ITEMS: usize = 12;

/// How a Compact section lays `count` items out in `width` px.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompactGrid {
    pub columns: usize,
    pub rows: usize,
    /// How many of the items show; the rest have no room.
    pub shown: usize,
    pub column_width: i32,
}

impl CompactGrid {
    /// As many columns as fit, filled one after the other, in as few rows as
    /// that takes.
    pub fn new(width: i32, count: usize) -> CompactGrid {
        let columns = ((width + COMPACT_GAP) / (COMPACT_COLUMN_MIN + COMPACT_GAP)).max(1);
        let column_width = ((width - (columns - 1) * COMPACT_GAP) / columns).max(0);
        let columns = columns as usize;
        let shown = count.min(columns * COMPACT_ROWS);
        CompactGrid {
            columns,
            rows: shown.div_ceil(columns),
            shown,
            column_width,
        }
    }

    /// The column and row of item `index`.
    pub fn cell(&self, index: usize) -> (usize, usize) {
        let rows = self.rows.max(1);
        (index / rows, index % rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_stays_clear_of_the_player() {
        assert_eq!(message_bottom(bottom_room(None, false)), 24);
        for (chrome, phone) in [
            (Some(Chrome::Bar), false),
            (Some(Chrome::Mini), false),
            (Some(Chrome::Mini), true),
        ] {
            let top = dock_bottom(phone) + chrome.unwrap().height().round() as i32;
            assert_eq!(message_bottom(bottom_room(chrome, phone)), top + 12);
        }
        let tabs = TABS_HEIGHT + TABS_BOTTOM;
        assert_eq!(message_bottom(bottom_room(None, true)), tabs + 12);
    }

    #[test]
    fn a_compact_section_fills_its_columns_one_after_the_other() {
        // The widest page: three columns of four.
        let wide = CompactGrid::new(1_036, 20);
        assert_eq!((wide.columns, wide.rows, wide.shown), (3, 4, 12));
        assert_eq!(wide.shown, COMPACT_ITEMS);
        assert!(wide.column_width >= COMPACT_COLUMN_MIN);
        assert_eq!(
            [wide.cell(0), wide.cell(3), wide.cell(4)],
            [(0, 0), (0, 3), (1, 0)]
        );
        // As many columns as fit, each at least 260 px.
        assert_eq!(CompactGrid::new(803, 20).columns, 2);
        assert_eq!(CompactGrid::new(804, 20).columns, 3);
        assert_eq!(CompactGrid::new(804, 20).column_width, 260);
        // Few items take as few rows as they need, in every column.
        let few = CompactGrid::new(804, 5);
        assert_eq!((few.rows, few.shown), (2, 5));
        assert_eq!(few.cell(4), (2, 0));
        // A phone: one column, four rows.
        let phone = CompactGrid::new(328, 10);
        assert_eq!((phone.columns, phone.rows, phone.shown), (1, 4, 4));
        assert_eq!(phone.column_width, 328);
        // Nothing to show, and no room yet.
        assert_eq!(CompactGrid::new(804, 0).rows, 0);
        assert_eq!(CompactGrid::new(0, 3).column_width, 0);
    }

    #[test]
    fn the_bars_lines_grow_to_280_before_the_transport_grows() {
        // A 761 px bar (24 px of padding) with Lyrics and Queue shown: the
        // transport waits at 232 px and the lines get the rest, beside the
        // heart's 36 px.
        let owners = bar_columns(761 - 24, 300, 16, 0);
        assert_eq!(owners.transport, BAR_TRANSPORT_MIN);
        assert_eq!(owners.lines, 761 - 24 - 300 - 32 - BAR_HEART - 232);
        assert!(owners.lines >= 112, "at least 112 px");
        // The lines reach 280 px, then the transport grows...
        let middle = bar_columns(900, 300, 16, 0);
        assert_eq!(middle.lines, BAR_LINES_COMFORTABLE);
        assert_eq!(
            middle.transport,
            900 - 300 - 32 - BAR_HEART - BAR_LINES_COMFORTABLE
        );
        // ...up to 340 px, and the lines take the rest.
        let wide = bar_columns(1256, 400, 16, 0);
        assert_eq!(wide.transport, BAR_TRANSPORT_MAX);
        assert_eq!(wide.lines, 1256 - 400 - 32 - BAR_HEART - 340);
    }

    /// The tools' width in a bar `width` px wide playing Hi-Res Lossless
    /// (`widgets::buttons`, `playerbar.rs`): the badge (121 px), Lyrics,
    /// Queue, the volume button, the mini player button and More (40 px
    /// each) and the volume slider's row (128 px, with its button), 2 px
    /// apart; and the gap between the columns, 16 px, or 8 once Lyrics and
    /// Queue have folded. Until v0.1.2 all but More were 44 px and the badge
    /// 117. v0.0.9 folded the slider under 900 px, Lyrics and Queue under
    /// 760 and the volume button under 640, and had no heart.
    fn tools(width: i32, v009: bool) -> (i32, i32) {
        let (badge, button) = if v009 { (117, 44) } else { (121, 40) };
        let folds = if v009 {
            BarFolds {
                slider: width < 900,
                mini: false,
                panes: width < 760,
                volume: width < 640,
            }
        } else {
            bar_folds(width)
        };
        let mut shown = vec![badge, 40];
        if !folds.panes {
            shown.extend([button, button]);
        }
        if !folds.volume {
            shown.push(if folds.slider { button } else { button + 88 });
        }
        if !folds.mini {
            shown.push(button);
        }
        let spacing = 2 * (shown.len() as i32 - 1);
        let gap = if folds.panes { 8 } else { 16 };
        (shown.iter().sum::<i32>() + spacing, gap)
    }

    /// The artwork and lines in a bar `width` px wide (24 px of padding).
    fn lines(width: i32, v009: bool) -> i32 {
        let (tools, gap) = tools(width, v009);
        // v0.0.9's bar had no heart.
        let heart = if v009 { BAR_HEART } else { 0 };
        bar_columns(width - 24 + heart, tools, gap, BAR_TRANSPORT_MIN).lines
    }

    #[test]
    fn the_title_keeps_its_v009_room_with_the_heart() {
        // The transport's controls (controls-d.css, `playerbar.rs`): four
        // 40 px circles and play's 44, 6 px apart inside 2 px of padding,
        // its least width.
        assert_eq!(2 + 4 * 40 + 44 + 4 * 6 + 2, BAR_TRANSPORT_MIN);
        // A 1,000 px window with the sidebar (236 px, 12 px from the edge)
        // and the bar 32 px from the content's sides: a 688 px bar. The
        // slider and the mini player button have folded, then Lyrics and
        // Queue, and the columns are 8 px apart. The artwork (48 px) and
        // the 26 px around it leave the title 101 px, where v0.0.9 left 91.
        let bar = 1000 - (236 + 12) - 2 * 32;
        assert_eq!(bar, 688);
        assert_eq!(
            bar_folds(bar),
            BarFolds {
                slider: true,
                mini: true,
                panes: true,
                volume: false
            }
        );
        assert_eq!(lines(bar, false) - 48 - 26, 101);
        assert_eq!(lines(bar, true) - 48 - 26, 91);
        // Wherever the tools fold, the title has at least the room it had;
        // wider, the lines have their 280 px.
        for width in 480..BAR_SLIDER_FOLDS_UNDER {
            assert!(lines(width, false) >= lines(width, true), "{width} px");
        }
        for width in BAR_SLIDER_FOLDS_UNDER..1600 {
            assert!(lines(width, false) >= BAR_LINES_COMFORTABLE, "{width} px");
        }
    }

    #[test]
    fn the_bars_tools_fold_volume_first_then_the_mini_player() {
        let at = |width| {
            let f = bar_folds(width);
            (f.slider, f.mini, f.panes, f.volume)
        };
        assert_eq!(at(1100), (false, false, false, false));
        assert_eq!(at(1099), (true, false, false, false));
        assert_eq!(at(899), (true, true, false, false));
        assert_eq!(at(759), (true, true, true, false));
        assert_eq!(at(639), (true, true, true, true));
    }

    #[test]
    fn the_bars_transport_keeps_its_controls_width() {
        // Controls wider than 232 px (larger type, say): the transport is
        // never narrower.
        let c = bar_columns(761 - 24, 300, 16, 247);
        assert_eq!(
            (c.lines, c.transport),
            (761 - 24 - 300 - 32 - BAR_HEART - 247, 247)
        );
        // Too narrow for both minimums: the lines give way.
        let narrow = bar_columns(590 - 24, 210, 8, 247);
        assert_eq!(narrow.transport, 247);
        assert_eq!(narrow.lines, 590 - 24 - 210 - 16 - BAR_HEART - 247);
        // Nothing left: nothing negative.
        assert_eq!(
            bar_columns(100, 300, 16, 0),
            BarColumns {
                lines: 0,
                transport: 0
            }
        );
    }

    #[test]
    fn the_player_for_the_looks_style() {
        assert_eq!(chrome_for(MiniPlayerStyle::Bar, true), (Chrome::Bar, false));
        assert_eq!(chrome_for(MiniPlayerStyle::Bar, false), (Chrome::Mini, false));
        assert_eq!(chrome_for(MiniPlayerStyle::Compact, true), (Chrome::Mini, false));
        assert_eq!(chrome_for(MiniPlayerStyle::Floating, true), (Chrome::Mini, true));
        assert_eq!(chrome_for(MiniPlayerStyle::Floating, false), (Chrome::Mini, true));
    }

    #[test]
    fn now_playing_arrangements() {
        use NowPlayingLayout::*;
        assert_eq!(arrangement(Stage, true, false), Arrangement::Stage);
        assert_eq!(arrangement(Artwork, true, false), Arrangement::Cover);
        assert_eq!(arrangement(Artwork, false, false), Arrangement::Stage);
        assert_eq!(arrangement(Lyrics, false, false), Arrangement::WidePane);
        assert_eq!(
            arrangement(Lyrics, true, true),
            Arrangement::Stage,
            "narrow views"
        );
    }

    #[test]
    fn the_cover_fits_the_view() {
        assert_eq!(cover_side(1600, 1100), 520);
        assert_eq!(cover_side(1200, 780), 300);
        assert_eq!(cover_side(700, 1000), 350);
        assert_eq!(cover_side(1200, 500), 180);
    }

    #[test]
    fn a_narrow_players_artwork_leaves_the_dock_its_place() {
        // 400 × 760: the usual allowance gives the artwork 320 px; with the
        // title on two lines the rest of the player takes 445 px, so the
        // artwork gives up 5 and the player fills the view exactly.
        assert_eq!(art_within(320, 760, 445, 160), 315);
        assert_eq!(art_within(320, 760, 445, 160) + 445, 760);
        // With the title on one line there is room to spare: no change.
        assert_eq!(art_within(320, 760, 407, 160), 320);
        // However short the view, never under the least.
        assert_eq!(art_within(320, 480, 445, 160), 160);
    }

    #[test]
    fn the_bar_starts_at_900_px() {
        assert_eq!(PLAYER_BAR_MIN_WIDTH, 900);
        assert_eq!(bar_condition(), "min-width: 900px");
    }

    #[test]
    fn the_dock_floats_over_the_phone_tabs() {
        assert_eq!(dock_bottom(false), 16);
        assert_eq!(dock_bottom(true), 104);
        // Wide: the player and s4 above and below it, as before.
        assert_eq!(bottom_room(Some(Chrome::Bar), false), 112);
        assert_eq!(bottom_room(Some(Chrome::Mini), false), 96);
        assert_eq!(bottom_room(None, false), 0);
        // Phones: the tabs (68 + 24), the capsule 12 above them, s4 above.
        assert_eq!(bottom_room(Some(Chrome::Mini), true), 184);
        assert_eq!(bottom_room(None, true), 108);
        assert_eq!(gutter(false), 32);
        assert_eq!(gutter(true), 16);
    }

    #[test]
    fn settings_rows_wrap_their_control_as_the_webs_rows_do() {
        let row_wraps = |width, control| wraps(width, ROW_TEXT_BASIS, 6, control);
        // Lyrics Size's three segments (221 px), 6 px from the title.
        assert!(!row_wraps(447, 221));
        assert!(row_wraps(446, 221));
        // A 360 px window leaves a row 270 px: the segments go under the
        // title, and so do the downloads folder's two buttons (222 px).
        assert!(row_wraps(270, 221));
        assert!(row_wraps(270, 222));
        // Settings at its widest (`layout.reading`, 704 px, less the
        // gutters, the card's and the row's padding) keeps them beside it.
        let widest = jf_tokens::layout::READING as i32 - 2 * 32 - 2 * 12 - 2 * 12;
        assert_eq!(widest, 592);
        assert!(!row_wraps(widest, 222));
    }

    #[test]
    fn a_chosen_tab_scrolls_into_view_and_no_further() {
        let reveal = |value, start, size| reveal(value, 312.0, 640.0, start, size, TAB_REVEAL_PADDING);
        // Sources, past the end of a 360 px window's row: its end and 4 px
        // come to the row's end.
        assert_eq!(reveal(0.0, 448.0, 90.0), 448.0 + 90.0 + 4.0 - 312.0);
        // A tab in view stays where it is.
        assert_eq!(reveal(100.0, 200.0, 90.0), 100.0);
        // One before the view: its start and 4 px come to the row's start.
        assert_eq!(reveal(300.0, 100.0, 80.0), 96.0);
        // The last one: no further than the row's end.
        assert_eq!(reveal(0.0, 560.0, 80.0), 640.0 - 312.0);
        // The first: no further than its start.
        assert_eq!(reveal(200.0, 4.0, 90.0), 0.0);
        // Wider than the row: from its start.
        assert_eq!(reveal(0.0, 100.0, 400.0), 96.0);
        // A row that fits never scrolls.
        assert_eq!(super::reveal(0.0, 400.0, 300.0, 200.0, 90.0, 4.0), 0.0);
    }

    #[test]
    fn a_pages_head_wraps_once_its_title_leaves_no_room() {
        // A source's name with Accounts and Browse 12 px after it, in a
        // 360 px window's 328 px: beside a short name...
        assert!(!wraps(328, 140, 12, 160));
        // ...under a longer one, as the web's head wraps.
        assert!(wraps(328, 160, 12, 160));
        assert!(!wraps(328, 156, 12, 160));
    }

    #[test]
    fn chips_wrap_as_words_do() {
        let chips = [60, 100, 40, 100];
        assert_eq!(flow_lines(&chips, 320, 6), [0], "300 and three gaps: 318 px");
        assert_eq!(flow_lines(&chips, 317, 6), [0, 3]);
        assert_eq!(flow_lines(&chips, 160, 6), [0, 1, 3]);
        assert_eq!(flow_lines(&chips, 50, 6), [0, 1, 2, 3], "each on its own");
        assert!(flow_lines(&[], 320, 6).is_empty());
    }

    #[test]
    fn equaliser_bands_share_the_row_as_a_box_and_overflow_as_the_webs_do() {
        // Wide: what a homogeneous box gives ten columns 4 px apart, the
        // odd pixels to the first.
        let wide = even_columns(528, 4, &[34; 10]);
        assert_eq!(wide[0], (0, 50));
        assert_eq!(wide[1], (54, 50));
        assert_eq!(wide[2], (108, 49));
        assert_eq!(wide[9], (528 - 49, 49));
        // A 360 px window's row (270 px) leaves 23 or 24 px a column: the
        // sliders keep their 34 px, centred on their columns.
        let narrow = even_columns(270, 4, &[34; 10]);
        assert_eq!(narrow[0], (-5, 34));
        assert_eq!(narrow[1], (23, 34));
        for (i, (x, w)) in narrow.iter().enumerate() {
            let column = if i < 4 { 24 } else { 23 };
            let start = 28 * i.min(4) as i32 + 27 * i.saturating_sub(4) as i32;
            let off_centre = (2 * x + w) - (2 * start + column);
            assert!(off_centre.abs() <= 1, "band {i} is centred ({off_centre})");
        }
        // The least: ten labels' columns and the gaps, inside the row's
        // padding.
        let least = 10 * EQ_BAND_LEAST + 9 * 4;
        assert!(least <= 270 - 2 * 12, "{least}");
        assert!(even_columns(100, 4, &[]).is_empty());
    }

    #[test]
    fn the_bar_hides_only_where_it_cannot_show() {
        // The narrowest bar: a 900 px window less the sidebar (236 px and
        // 12 px from the edge) and the gutters.
        let narrowest = PLAYER_BAR_MIN_WIDTH as i32 - (236 + 12) - 2 * gutter(false);
        assert_eq!(narrowest, 588);
        assert!(BAR_HIDES_UNDER < narrowest);
        // Its least width with everything folded: 24 px of padding, the
        // artwork and the space around it, the heart, the transport's
        // controls, the badge and More 2 px apart, the columns 8 px apart.
        let least = 24 + 48 + 26 + BAR_HEART + BAR_TRANSPORT_MIN + (121 + 2 + 40) + 2 * 8;
        assert!(least < BAR_HIDES_UNDER, "{least}");
    }

    #[test]
    fn a_page_ends_where_the_web_ends_its_content() {
        // With the player bar: 64 px (the 32 px fade and s7) after the last
        // row, which ends 176 px above the window's edge as on the web
        // (80 + 16 + 48 + 32), clear of the fade by s7.
        let room = bottom_room(Some(Chrome::Bar), false);
        assert_eq!(page_end(room, false), 64);
        assert_eq!(room + page_end(room, false), 176);
        assert_eq!(room + page_end(room, false) - (room + PLAYER_FADE as i32), 32);
        assert_eq!(page_end(bottom_room(Some(Chrome::Mini), false), false), 64);
        // Nothing queued: the web's 48 + 32 above the window's edge.
        assert_eq!(page_end(bottom_room(None, false), false), 80);
        // Phones: s4 to spare above the fade, over the capsule or the tabs.
        let room = bottom_room(Some(Chrome::Mini), true);
        assert_eq!(page_end(room, true), 48);
        assert_eq!(room + page_end(room, true), 232);
        assert_eq!(page_end(bottom_room(None, true), true), 48);
    }

    #[test]
    fn players_follow_the_tokens() {
        assert_eq!(Chrome::Mini.height(), 64.0);
        assert_eq!(Chrome::Bar.height(), 80.0);
    }

    #[test]
    fn the_progress_line_runs_along_the_straight_bottom_edge() {
        // The capsule is a pill: 64 px high, so its corners are 32 px.
        let line = mini_line(560.0, 64.0, 999.0);
        assert_eq!(line.x0, 32.0);
        assert_eq!(line.x1, 528.0);
        assert_eq!(line.y, 63.0);
        // Rounder corners than mini-radius never shorten the inset below it.
        let square = mini_line(560.0, 64.0, 0.0);
        assert_eq!(square.x0, 16.0);
        assert_eq!(square.x1, 544.0);
        // A capsule narrower than its corners has a line of no length.
        let tiny = mini_line(40.0, 64.0, 999.0);
        assert_eq!(tiny.length(), 0.0);
    }

    #[test]
    fn grids_show_about_four_large_covers_in_the_default_window() {
        // The default 1200 px window less the sidebar and the grid's
        // padding leaves about 880 px: four covers.
        assert_eq!(grid_columns(880.0, GRID_COVER), 4);
        // The mock-up's 1280 px window.
        assert_eq!(grid_columns(984.0, GRID_COVER), 4);
        assert_eq!(grid_columns(1_400.0, GRID_COVER), 6);
        // Phones keep two columns, very wide windows at most twelve.
        assert_eq!(grid_columns(312.0, GRID_COVER), 2);
        assert_eq!(grid_columns(10_000.0, GRID_COVER), 12);
        assert_eq!(grid_columns(0.0, GRID_COVER), 2);
        // Two columns of the narrowest covers fit a 360 px window's grid.
        assert!(2.0 * (f64::from(GRID_COVER_MIN) + GRID_CELL_PADDING) <= 360.0 - 48.0);
    }

    #[test]
    fn fades_fit_in_their_view() {
        assert_eq!(PLAYER_FADE, 32.0);
        assert_eq!(fade_bands(600.0, 0.0, PLAYER_FADE), (0.0, 32.0));
        assert_eq!(fade_bands(600.0, 80.0, 120.0), (80.0, 120.0));
        // A view shorter than both bands shares its height between them.
        assert_eq!(fade_bands(100.0, 80.0, 120.0), (40.0, 60.0));
        assert_eq!(fade_bands(0.0, 10.0, 10.0), (0.0, 0.0));
        assert_eq!(fade_bands(100.0, -5.0, 0.0), (0.0, 0.0));
    }

    #[test]
    fn the_small_title_fades_in_as_the_large_one_leaves() {
        assert_eq!(title_hidden(0.0, 16.0, 40.0), 0.0);
        assert_eq!(title_hidden(36.0, 16.0, 40.0), 0.5);
        assert_eq!(title_hidden(400.0, 16.0, 40.0), 1.0);
        assert_eq!(title_hidden(0.0, 16.0, 0.0), 1.0);
    }
}
