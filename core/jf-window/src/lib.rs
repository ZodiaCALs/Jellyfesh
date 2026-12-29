//! The mini player's window (ADR-0049): how large it is for its layout, size
//! and shape, where its parts go, and the screen edge it hides at. Pure
//! geometry, the same in every app: the core and Jellyfesh Web resolve the
//! settings with it, and the apps place their windows by what it answers.
//!
//! Lengths are logical pixels (points, epx, CSS px), y runs downwards (the Mac
//! app turns its screens over first), and text sizes come before the look's
//! text scale, which the apps apply to all their text.

mod edge;
mod spec;

pub use edge::{Dock, EDGE_GAP, Edge, Rect, SNAP, Screen, TAB, TAB_LENGTH, dock, first_place, resized};
pub use spec::{
    Close, Layout, Limits, Lines, MiniWindow, MiniWindowInputs, Progress, Shape, Size, fit, limits,
    mini_window,
};
