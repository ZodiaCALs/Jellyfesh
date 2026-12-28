//! The lyrics bar and Desktop Lyrics (ADR-0022 §6, docs/ui.md "Lyrics, word
//! by word"): one line of the lyrics (and its translation when Show
//! Translations is on), filling word by word in the highlight colour. What
//! shows when comes from the core's timing helper (`jf_core::lyrics_bar`);
//! this turns its answer into what the line widget draws.

use jf_core::LyricsBar;

/// Whether the player shows the lyrics bar: the setting is on, the engine
/// plays (a remote session has its own lyrics) and the lyrics are timed.
pub fn shown(setting: bool, remote: bool, synced: bool) -> bool {
    setting && !remote && synced
}

/// The sweep the line widget draws from each word's progress (0 to come,
/// 1 sung): the word being sung (every word before it lit) and how much of
/// it, or the last word whole once the line is sung. `None` without word
/// timing.
pub fn sweep(words: &[f32]) -> Option<(usize, f32)> {
    if words.is_empty() {
        return None;
    }
    match words.iter().position(|w| *w < 1.0) {
        Some(i) => Some((i, words[i].clamp(0.0, 1.0))),
        None => Some((words.len() - 1, 1.0)),
    }
}

/// Whether a word is being sung now: the bar is then drawn every frame.
pub fn sweeping(bar: &LyricsBar) -> bool {
    bar.words.iter().any(|w| *w > 0.0 && *w < 1.0)
}

/// How far a sung line too long for its column fades out at the column's
/// edge, in px (the player bar and the mini player; docs/ui.md, v0.0.9).
pub const EDGE_FADE: f64 = 28.0;

/// Where a one-row line `text_width` wide sits in a column `width` wide,
/// and how it fades when it is too long.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EdgeFade {
    /// The line's x: a left-to-right line starts at the column's left
    /// edge, a right-to-left one at its right edge.
    pub x: f64,
    /// For a line too long for the column, the fade's band at the edge it
    /// runs past: from this x (opaque) to that x (clear).
    pub band: Option<(f64, f64)>,
}

/// The line's place and fade in its column; the band is at most half the
/// column, so a narrow column still shows the line's start.
pub fn edge_fade(text_width: f64, width: f64, rtl: bool) -> EdgeFade {
    let x = if rtl { width - text_width } else { 0.0 };
    let band = (text_width > width + 0.5 && width > 0.0).then(|| {
        let fade = EDGE_FADE.min(width / 2.0);
        if rtl { (fade, 0.0) } else { (width - fade, width) }
    });
    EdgeFade { x, band }
}

/// The smallest a one-row line gets to fit its column, as a share of its
/// size.
pub const LEAST_FIT: f64 = 0.6;

/// The size a line `text_width` wide takes to fit a column `width` wide, as
/// a share of its own (Desktop Lyrics and the line under the cover, whose
/// words must be seen as they are sung): down to [`LEAST_FIT`], where a line
/// longer still ends with "…".
pub fn fit(text_width: f64, width: f64) -> f64 {
    if text_width <= width || width <= 0.0 {
        return 1.0;
    }
    (width / text_width).max(LEAST_FIT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_shows_for_timed_lyrics_on_this_device() {
        assert!(shown(true, false, true));
        assert!(!shown(false, false, true));
        assert!(!shown(true, true, true));
        assert!(!shown(true, false, false));
    }

    #[test]
    fn the_sweep_follows_the_words() {
        assert_eq!(sweep(&[]), None);
        assert_eq!(sweep(&[0.0, 0.0]), Some((0, 0.0)));
        assert_eq!(sweep(&[1.0, 0.25, 0.0]), Some((1, 0.25)));
        assert_eq!(sweep(&[1.0, 1.0, 0.0]), Some((2, 0.0)));
        assert_eq!(sweep(&[1.0, 1.0]), Some((1, 1.0)));
    }

    #[test]
    fn frames_only_while_a_word_is_sung() {
        let bar = |words: Vec<f32>| LyricsBar {
            line: Some(0),
            next: None,
            words,
            line_progress: 0.0,
        };
        assert!(sweeping(&bar(vec![1.0, 0.5, 0.0])));
        assert!(!sweeping(&bar(vec![1.0, 0.0])));
        assert!(!sweeping(&bar(vec![])));
    }

    #[test]
    fn a_line_too_long_for_its_column_fades_at_the_edge_it_runs_past() {
        // It fits: drawn whole from its start edge.
        assert_eq!(edge_fade(120.0, 200.0, false), EdgeFade { x: 0.0, band: None });
        assert_eq!(edge_fade(120.0, 200.0, true), EdgeFade { x: 80.0, band: None });
        // Too long: it fades out over the last 28 px of the column.
        assert_eq!(
            edge_fade(500.0, 200.0, false),
            EdgeFade {
                x: 0.0,
                band: Some((172.0, 200.0))
            }
        );
        // Right to left: it keeps to the right edge and fades at the left.
        assert_eq!(
            edge_fade(500.0, 200.0, true),
            EdgeFade {
                x: -300.0,
                band: Some((28.0, 0.0))
            }
        );
        // A narrow column fades over half its width at most.
        assert_eq!(edge_fade(500.0, 40.0, false).band, Some((20.0, 40.0)));
        // Nothing to draw in: no fade.
        assert_eq!(edge_fade(500.0, 0.0, false).band, None);
    }

    #[test]
    fn a_line_too_long_for_its_column_shrinks_to_fit() {
        assert_eq!(fit(680.0, 680.0), 1.0);
        assert_eq!(fit(850.0, 680.0), 0.8);
        // No smaller than 60 %.
        assert_eq!(fit(2_000.0, 680.0), LEAST_FIT);
        assert_eq!(fit(500.0, 0.0), 1.0);
    }
}
