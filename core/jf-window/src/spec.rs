//! The window's size and the sizes of its parts.

use serde::{Deserialize, Serialize};

/// What the mini player shows (Settings › Appearance › Mini Player › Layout).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Layout {
    /// The cover, with the lines and the buttons beside it.
    #[default]
    Card,
    /// The cover alone; the lines and the buttons show over it while the
    /// pointer is on the window (or it has the keyboard's focus).
    Cover,
    /// One thin row: a small cover, the lines, the buttons.
    Bar,
}

/// The window's outline (Shape).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    /// Corners as the app's panels have them.
    #[default]
    Rounded,
    /// Straight corners.
    Square,
    /// Round ends; the Cover layout is a circle.
    Capsule,
}

/// How large the window is (Size).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Size {
    Small,
    #[default]
    Medium,
    Large,
    /// As the person dragged it (`width` and `height`).
    Custom,
}

/// How small and large a layout's window can be dragged.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Limits {
    pub min_width: f32,
    pub min_height: f32,
    pub max_width: f32,
    pub max_height: f32,
    /// Its width and height stay equal (the Cover layout).
    pub square: bool,
}

/// How many lines of text have room beside the cover.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Lines {
    /// "Title · Artist" on one line.
    One,
    /// The title over the artist; the line being sung takes the artist's
    /// place while there is one.
    Two,
    /// The title, the artist, and the line being sung on its own.
    Three,
}

/// Where Close Mini Player is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Close {
    /// In the top corner at the end; the title keeps clear of it.
    Corner,
    /// At the end of the row, in the middle of the height.
    End,
    /// At the top, in the middle of the width (a circle has no corner).
    Top,
}

/// How the song's progress is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Progress {
    /// A straight line along the bottom edge.
    Line,
    /// A ring along the circle's edge, from the top, clockwise.
    Ring,
}

/// What the window is made from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MiniWindowInputs {
    pub layout: Layout,
    pub shape: Shape,
    pub size: Size,
    /// The size with [`Size::Custom`].
    pub width: f32,
    pub height: f32,
    /// Show Lyrics Line.
    pub lyrics: bool,
    /// Hide at the Screen's Edge, with Jellyfesh Pro active.
    pub hide_at_edge: bool,
    /// The look's corners (0–2) and text size (0.85–1.3).
    pub corner_scale: f32,
    pub text_scale: f32,
}

impl Default for MiniWindowInputs {
    fn default() -> Self {
        let (width, height) = preset(Layout::Card, Size::Medium);
        MiniWindowInputs {
            layout: Layout::Card,
            shape: Shape::Rounded,
            size: Size::Medium,
            width,
            height,
            lyrics: true,
            hide_at_edge: false,
            corner_scale: 1.0,
            text_scale: 1.0,
        }
    }
}

/// The window, every length resolved.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MiniWindow {
    pub layout: Layout,
    pub shape: Shape,
    pub width: f32,
    pub height: f32,
    pub limits: Limits,
    /// The window's corner radius; half its height for a capsule or circle.
    pub corner: f32,
    /// From the window's edges to the cover (0 in the Cover layout, whose
    /// overlay keeps this far from the edge by `inset`).
    pub padding: f32,
    /// From the end edge to the lines and the buttons: Close has its room
    /// there when it is at the [`Close::End`].
    pub end_padding: f32,
    /// How far what lies over the cover keeps from its edges (Cover layout).
    pub inset: f32,
    /// The cover's side and corner radius.
    pub cover: f32,
    pub cover_corner: f32,
    /// Between the cover and the lines.
    pub gap: f32,
    pub lines: Lines,
    /// The line being sung has a place: Show Lyrics Line is on
    /// (`lyrics_line`) and the layout has room for it.
    pub lyrics: bool,
    pub lyrics_line: bool,
    /// Text sizes before the look's text scale.
    pub title: f32,
    pub second: f32,
    pub lyric: f32,
    /// Diameters: play, previous and next, and Close; `glyph` is the size of
    /// the drawing in play (previous' and next's are the same).
    pub play: f32,
    pub skip: f32,
    pub glyph: f32,
    pub close: f32,
    pub close_at: Close,
    pub progress: Progress,
    /// The line's thickness, or the ring's.
    pub progress_width: f32,
    /// From the window's sides to the line's ends.
    pub progress_inset: f32,
    /// The window hides at the screen's edge ([`crate::dock`]).
    pub hide_at_edge: bool,
    /// What it was made with, so it can be made again at another size
    /// ([`MiniWindow::sized`]).
    pub corner_scale: f32,
    pub text_scale: f32,
}

impl MiniWindow {
    /// The same window dragged to `width` × `height`: the nearest size it can
    /// have ([`fit`]), with every part of it. While the person drags it, the
    /// app shows this; when they let go, it saves the size as Custom.
    pub fn sized(&self, width: f32, height: f32) -> MiniWindow {
        mini_window(&MiniWindowInputs {
            layout: self.layout,
            shape: self.shape,
            size: Size::Custom,
            width,
            height,
            lyrics: self.lyrics_line,
            hide_at_edge: self.hide_at_edge,
            corner_scale: self.corner_scale,
            text_scale: self.text_scale,
        })
    }
}

/// Small, Medium and Large of each layout. Card's Medium is the Mac's mini
/// player of v0.0.8. Custom reads as Medium.
fn preset(layout: Layout, size: Size) -> (f32, f32) {
    match (layout, size) {
        (Layout::Card, Size::Small) => (288.0, 100.0),
        (Layout::Card, Size::Large) => (424.0, 152.0),
        (Layout::Card, _) => (340.0, 122.0),
        (Layout::Cover, Size::Small) => (168.0, 168.0),
        (Layout::Cover, Size::Large) => (320.0, 320.0),
        (Layout::Cover, _) => (224.0, 224.0),
        (Layout::Bar, Size::Small) => (320.0, 44.0),
        (Layout::Bar, Size::Large) => (520.0, 64.0),
        (Layout::Bar, _) => (400.0, 52.0),
    }
}

/// How small and large each layout's window can be dragged.
pub fn limits(layout: Layout) -> Limits {
    let (min_width, min_height, max_width, max_height) = match layout {
        Layout::Card => (260.0, 92.0, 720.0, 220.0),
        Layout::Cover => (120.0, 120.0, 640.0, 640.0),
        Layout::Bar => (260.0, 40.0, 960.0, 88.0),
    };
    Limits {
        min_width,
        min_height,
        max_width,
        max_height,
        square: layout == Layout::Cover,
    }
}

/// The size nearest to `width` × `height` that the layout can have. The Cover
/// layout follows the smaller of the two, so it never grows past the pointer;
/// Card and Bar are never so high for their width that the cover and the
/// buttons leave the title no room.
pub fn fit(layout: Layout, width: f32, height: f32) -> (f32, f32) {
    let medium = preset(layout, Size::Medium);
    let width = if width.is_finite() { width } else { medium.0 };
    let height = if height.is_finite() { height } else { medium.1 };
    let limits = limits(layout);
    if limits.square {
        let side = width
            .min(height)
            .round()
            .clamp(limits.min_width, limits.max_width);
        return (side, side);
    }
    let width = width.round().clamp(limits.min_width, limits.max_width);
    let share = if layout == Layout::Bar { 0.2 } else { 0.42 };
    let highest = (width * share).floor().min(limits.max_height);
    (width, height.round().clamp(limits.min_height, highest))
}

/// How far the lines beside the cover keep from the buttons under them, when
/// all three lines show.
const LINES_CLEAR: f32 = 4.0;

/// The window for `inputs`.
pub fn mini_window(inputs: &MiniWindowInputs) -> MiniWindow {
    let layout = inputs.layout;
    let (width, height) = match inputs.size {
        Size::Custom => fit(layout, inputs.width, inputs.height),
        size => preset(layout, size),
    };
    let scale = if inputs.corner_scale.is_finite() {
        inputs.corner_scale.clamp(0.0, 2.0)
    } else {
        1.0
    };
    let text = if inputs.text_scale.is_finite() {
        inputs.text_scale.clamp(0.5, 2.0)
    } else {
        1.0
    };
    let half = height / 2.0;
    let rounded = |radius: f32| (radius * scale).min(half);
    let base = MiniWindow {
        layout,
        shape: inputs.shape,
        width,
        height,
        limits: limits(layout),
        corner: 0.0,
        padding: 0.0,
        end_padding: 0.0,
        inset: 0.0,
        cover: height,
        cover_corner: 0.0,
        gap: 0.0,
        lines: Lines::Two,
        lyrics: inputs.lyrics,
        lyrics_line: inputs.lyrics,
        title: 0.0,
        second: 0.0,
        lyric: 0.0,
        play: 0.0,
        skip: 0.0,
        glyph: 0.0,
        close: 22.0,
        close_at: Close::Corner,
        progress: Progress::Line,
        progress_width: 2.0,
        progress_inset: 0.0,
        hide_at_edge: inputs.hide_at_edge,
        corner_scale: scale,
        text_scale: text,
    };
    match layout {
        Layout::Card => {
            let round = inputs.shape == Shape::Capsule;
            let padding = (height * if round { 0.1 } else { 0.115 }).round();
            // The progress line has a row of its own under the cover; a capsule's cover is a
            // circle in its round end, and the line lies between the ends.
            let cover = height - 2.0 * padding - if round { 0.0 } else { 10.0 };
            let corner = match inputs.shape {
                Shape::Rounded => rounded(16.0),
                Shape::Square => 0.0,
                Shape::Capsule => half,
            };
            let title = (height * 0.115).round().clamp(12.0, 20.0);
            let second = (title - 2.0).max(11.0);
            let lyric = (title - 1.0).max(12.0);
            // Three lines keep clear of the buttons under them, which give up a little of
            // their size for that; where even that does not do, there are two lines.
            let play = (height * 0.28).round().min(48.0);
            let smaller = (height * 0.25).round().min(48.0);
            let room = cover - (title * 1.2 + second * 1.2 + lyric * 1.35) * text - LINES_CLEAR;
            let three = smaller <= room;
            let play = if three {
                play.min(room).floor().max(smaller)
            } else {
                play
            };
            MiniWindow {
                corner,
                padding,
                end_padding: if round {
                    padding + base.close + 6.0
                } else {
                    padding
                },
                cover,
                cover_corner: match inputs.shape {
                    Shape::Rounded => (12.0 * scale).min(cover / 2.0),
                    Shape::Square => 0.0,
                    Shape::Capsule => cover / 2.0,
                },
                gap: (height * 0.1).round(),
                lines: if three { Lines::Three } else { Lines::Two },
                title,
                second,
                lyric,
                play,
                skip: play - 2.0,
                glyph: (play * 0.38).round(),
                close_at: if round { Close::End } else { Close::Corner },
                progress_inset: corner.max(padding),
                ..base
            }
        }
        Layout::Cover => {
            let round = inputs.shape == Shape::Capsule;
            let corner = match inputs.shape {
                Shape::Rounded => rounded((height * 0.09).round().clamp(12.0, 28.0)),
                Shape::Square => 0.0,
                Shape::Capsule => half,
            };
            let title = (height * 0.0625).round().clamp(12.0, 22.0);
            let play = (height * 0.2).round().clamp(32.0, 64.0);
            // Inside a circle, what lies over the cover keeps within its inscribed square.
            let inset = if round {
                (height * 0.15).round()
            } else {
                (height * 0.06).round()
            };
            MiniWindow {
                corner,
                inset,
                cover: height,
                cover_corner: corner,
                lines: Lines::Two,
                lyrics: false,
                title,
                second: (title - 2.0).max(11.0),
                lyric: (title - 1.0).max(12.0),
                play,
                skip: (play * 0.75).round(),
                glyph: (play * 0.4).round(),
                close_at: if round { Close::Top } else { Close::Corner },
                progress: if round { Progress::Ring } else { Progress::Line },
                progress_width: if round { 3.0 } else { 2.0 },
                progress_inset: if round { 0.0 } else { corner.max(inset) },
                ..base
            }
        }
        Layout::Bar => {
            let padding = (height * 0.115).round();
            let cover = height - 2.0 * padding;
            let corner = match inputs.shape {
                Shape::Rounded => rounded(14.0),
                Shape::Square => 0.0,
                Shape::Capsule => half,
            };
            let title = (height * 0.25).round().clamp(12.0, 18.0);
            let second = (title - 2.0).max(11.0);
            let play = (height * 0.62).round();
            let lines = if (title * 1.2 + second * 1.2) * text <= cover {
                Lines::Two
            } else {
                Lines::One
            };
            MiniWindow {
                corner,
                padding,
                end_padding: (corner * 0.5).max(padding).round() + base.close + 4.0,
                cover,
                cover_corner: match inputs.shape {
                    Shape::Rounded => (corner - padding).max(4.0 * scale),
                    Shape::Square => 0.0,
                    Shape::Capsule => cover / 2.0,
                },
                gap: (height * 0.2).round(),
                lines,
                lyrics: inputs.lyrics && lines == Lines::Two,
                title,
                second,
                lyric: second + 1.0,
                play,
                skip: play - 4.0,
                glyph: (play * 0.4).round(),
                close_at: Close::End,
                progress_inset: corner.max(padding),
                ..base
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    const LAYOUTS: [Layout; 3] = [Layout::Card, Layout::Cover, Layout::Bar];
    const SHAPES: [Shape; 3] = [Shape::Rounded, Shape::Square, Shape::Capsule];
    const SIZES: [Size; 3] = [Size::Small, Size::Medium, Size::Large];

    fn window(layout: Layout, shape: Shape, size: Size) -> MiniWindow {
        mini_window(&MiniWindowInputs {
            layout,
            shape,
            size,
            ..MiniWindowInputs::default()
        })
    }

    /// The default is the Mac's mini player as it was: 340 × 122, the cover 84 with
    /// corners of 12, padding 14 and three lines, but for the buttons: they were 34 and 32,
    /// and the line being sung stood on the play button.
    #[test]
    fn the_default_is_the_card_as_it_was() {
        let card = mini_window(&MiniWindowInputs::default());
        assert_eq!((card.width, card.height, card.corner), (340.0, 122.0, 16.0));
        assert_eq!((card.padding, card.cover, card.cover_corner), (14.0, 84.0, 12.0));
        assert_eq!(
            (card.gap, card.title, card.second, card.lyric),
            (12.0, 14.0, 12.0, 13.0)
        );
        assert_eq!((card.play, card.skip, card.glyph), (31.0, 29.0, 12.0));
        assert_eq!(
            (card.lines, card.lyrics, card.close_at),
            (Lines::Three, true, Close::Corner)
        );
        assert!(!card.hide_at_edge);
    }

    #[test]
    fn sizes_grow_and_stay_within_their_limits() {
        for layout in LAYOUTS {
            for shape in SHAPES {
                let [small, medium, large] = SIZES.map(|size| window(layout, shape, size));
                assert!(
                    small.width < medium.width && medium.width < large.width,
                    "{layout:?}"
                );
                assert!(
                    small.height < medium.height && medium.height < large.height,
                    "{layout:?}"
                );
                assert!(
                    small.play <= medium.play && medium.play <= large.play,
                    "{layout:?}"
                );
                for spec in [small, medium, large] {
                    assert_eq!(fit(layout, spec.width, spec.height), (spec.width, spec.height));
                }
            }
        }
    }

    #[test]
    fn shapes_are_what_they_say() {
        for layout in LAYOUTS {
            for size in SIZES {
                let square = window(layout, Shape::Square, size);
                assert_eq!((square.corner, square.cover_corner), (0.0, 0.0));
                let capsule = window(layout, Shape::Capsule, size);
                assert_eq!(capsule.corner, capsule.height / 2.0, "{layout:?} {size:?}");
                assert_eq!(capsule.cover_corner, capsule.cover / 2.0, "a round cover");
                let rounded = window(layout, Shape::Rounded, size);
                assert!(rounded.corner > 0.0 && rounded.corner < rounded.height / 2.0);
            }
        }
        // In a capsule's round end the cover is a circle with the same centre.
        for layout in [Layout::Card, Layout::Bar] {
            let capsule = window(layout, Shape::Capsule, Size::Medium);
            assert_eq!(capsule.padding + capsule.cover / 2.0, capsule.corner);
        }
        // The Cover layout as a circle: its progress is a ring, Close is at the top.
        let circle = window(Layout::Cover, Shape::Capsule, Size::Medium);
        assert_eq!(circle.width, circle.height);
        assert_eq!((circle.progress, circle.close_at), (Progress::Ring, Close::Top));
    }

    /// The look's corners scale the rounded shape; the other two are what they are.
    #[test]
    fn the_look_scales_rounded_corners() {
        let with = |shape, corner_scale| {
            mini_window(&MiniWindowInputs {
                shape,
                corner_scale,
                ..MiniWindowInputs::default()
            })
            .corner
        };
        assert_eq!(with(Shape::Rounded, 0.0), 0.0);
        assert_eq!(with(Shape::Rounded, 2.0), 32.0);
        assert_eq!(with(Shape::Capsule, 0.0), 61.0);
        assert_eq!(with(Shape::Square, 2.0), 0.0);
        assert_eq!(with(Shape::Rounded, f32::NAN), 16.0);
    }

    /// Larger text takes the third line's room, then the second's.
    #[test]
    fn lines_give_way_to_large_text() {
        let lines = |layout, size, text_scale| {
            mini_window(&MiniWindowInputs {
                layout,
                size,
                text_scale,
                ..MiniWindowInputs::default()
            })
            .lines
        };
        assert_eq!(lines(Layout::Card, Size::Small, 1.0), Lines::Two);
        assert_eq!(lines(Layout::Card, Size::Medium, 1.0), Lines::Three);
        assert_eq!(lines(Layout::Card, Size::Medium, 1.3), Lines::Two);
        assert_eq!(lines(Layout::Card, Size::Large, 1.0), Lines::Three);
        assert_eq!(lines(Layout::Bar, Size::Medium, 1.0), Lines::Two);
        assert_eq!(lines(Layout::Bar, Size::Small, 1.3), Lines::One);
    }

    /// The sung line has a place in Card and Bar while the setting is on, never over a
    /// cover alone.
    #[test]
    fn the_sung_line_has_a_place_where_there_is_one() {
        let lyrics = |layout, lyrics, text_scale| {
            mini_window(&MiniWindowInputs {
                layout,
                lyrics,
                text_scale,
                ..MiniWindowInputs::default()
            })
            .lyrics
        };
        assert!(lyrics(Layout::Card, true, 1.0) && lyrics(Layout::Bar, true, 1.0));
        assert!(!lyrics(Layout::Card, false, 1.0) && !lyrics(Layout::Bar, false, 1.0));
        assert!(!lyrics(Layout::Cover, true, 1.0));
        let one_line = MiniWindowInputs {
            layout: Layout::Bar,
            size: Size::Small,
            text_scale: 1.3,
            ..MiniWindowInputs::default()
        };
        assert!(!mini_window(&one_line).lyrics, "one line is the title's");
    }

    #[test]
    fn a_dragged_size_is_kept_within_the_limits() {
        assert_eq!(fit(Layout::Card, 512.4, 140.0), (512.0, 140.0));
        assert_eq!(
            fit(Layout::Card, 10.0, 9000.0),
            (260.0, 109.0),
            "no higher than its width allows"
        );
        assert_eq!(fit(Layout::Card, 9000.0, 9000.0), (720.0, 220.0));
        assert_eq!(
            fit(Layout::Cover, 300.0, 210.0),
            (210.0, 210.0),
            "the smaller side"
        );
        assert_eq!(fit(Layout::Cover, 40.0, 40.0), (120.0, 120.0));
        assert_eq!(fit(Layout::Bar, 500.0, 200.0), (500.0, 88.0));
        assert_eq!(fit(Layout::Bar, 260.0, 88.0), (260.0, 52.0));
        assert_eq!(fit(Layout::Card, f32::NAN, f32::INFINITY), (340.0, 122.0));
        let dragged = mini_window(&MiniWindowInputs {
            size: Size::Custom,
            width: 500.0,
            height: 180.0,
            ..MiniWindowInputs::default()
        });
        assert_eq!((dragged.width, dragged.height), (500.0, 180.0));
        assert_eq!(dragged.lines, Lines::Three);
        // Another layout keeps as much of the dragged size as it can.
        let bar = mini_window(&MiniWindowInputs {
            layout: Layout::Bar,
            size: Size::Custom,
            width: 500.0,
            height: 180.0,
            ..MiniWindowInputs::default()
        });
        assert_eq!((bar.width, bar.height), (500.0, 88.0));
    }

    /// While it is dragged the window keeps what it was made with, and at a size of its own it
    /// is the same window.
    #[test]
    fn a_window_can_be_made_again_at_another_size() {
        let inputs = MiniWindowInputs {
            layout: Layout::Bar,
            shape: Shape::Capsule,
            corner_scale: 0.5,
            text_scale: 1.3,
            hide_at_edge: true,
            ..MiniWindowInputs::default()
        };
        let window = mini_window(&inputs);
        assert_eq!(window.sized(window.width, window.height), window);
        let wide = window.sized(700.0, 60.0);
        assert_eq!((wide.width, wide.height), (700.0, 60.0));
        assert!(wide.hide_at_edge && wide.shape == Shape::Capsule && wide.text_scale == 1.3);
        // The sung line comes back once there is room for it.
        let small = window.sized(260.0, 40.0);
        assert!(!small.lyrics && small.sized(700.0, 80.0).lyrics);
    }

    #[test]
    fn the_settings_names_are_stable() {
        assert_eq!(
            serde_json::to_string(&LAYOUTS).unwrap(),
            r#"["card","cover","bar"]"#
        );
        assert_eq!(
            serde_json::to_string(&SHAPES).unwrap(),
            r#"["rounded","square","capsule"]"#
        );
        assert_eq!(serde_json::to_string(&Size::Custom).unwrap(), r#""custom""#);
    }

    fn inputs() -> impl Strategy<Value = MiniWindowInputs> {
        (
            0..3_usize,
            0..3_usize,
            0..4_usize,
            prop_oneof![0.0_f32..2000.0, Just(f32::NAN), Just(f32::NEG_INFINITY)],
            prop_oneof![0.0_f32..2000.0, Just(f32::NAN), Just(f32::INFINITY)],
            any::<bool>(),
            0.0_f32..2.0,
            0.85_f32..1.3,
        )
            .prop_map(
                |(layout, shape, size, width, height, lyrics, corner_scale, text_scale)| MiniWindowInputs {
                    layout: LAYOUTS[layout],
                    shape: SHAPES[shape],
                    size: [Size::Small, Size::Medium, Size::Large, Size::Custom][size],
                    width,
                    height,
                    lyrics,
                    hide_at_edge: false,
                    corner_scale,
                    text_scale,
                },
            )
    }

    proptest! {
        /// Whatever the settings hold, everything has its room: the cover fits the height, the
        /// buttons and a title of some characters fit beside it, and corners are never larger
        /// than half the height (no ellipses).
        #[test]
        fn everything_fits(inputs in inputs()) {
            let w = mini_window(&inputs);
            let limits = w.limits;
            prop_assert!(w.width >= limits.min_width && w.width <= limits.max_width);
            prop_assert!(w.height >= limits.min_height && w.height <= limits.max_height);
            prop_assert!(!limits.square || w.width == w.height);
            prop_assert!(w.corner <= w.height / 2.0);
            prop_assert!(w.cover_corner <= w.cover / 2.0);
            prop_assert!(w.cover + 2.0 * w.padding <= w.height);
            prop_assert!(w.progress_inset * 2.0 < w.width);
            prop_assert!(w.title >= 12.0 && w.second >= 11.0);
            let buttons = w.play + 2.0 * w.skip + 8.0;
            match w.layout {
                Layout::Card => {
                    let beside = w.width - w.padding - w.cover - w.gap - w.end_padding;
                    prop_assert!(beside >= buttons.min(120.0), "{beside} for {buttons}");
                    prop_assert!(w.play <= w.cover);
                    if w.lines == Lines::Three {
                        let lines = (w.title * 1.2 + w.second * 1.2 + w.lyric * 1.35) * w.text_scale;
                        prop_assert!(lines + LINES_CLEAR + w.play <= w.cover, "{lines} in {w:?}");
                    }
                }
                Layout::Bar => {
                    let titles = w.width - w.padding - w.cover - 2.0 * w.gap - buttons - w.end_padding;
                    prop_assert!(titles >= 24.0, "{titles} px for the title in {w:?}");
                    prop_assert!(w.play <= w.height);
                }
                Layout::Cover => {
                    prop_assert!(buttons <= w.width - 2.0 * w.inset + 8.0, "{buttons} in {w:?}");
                }
            }
        }
    }
}
