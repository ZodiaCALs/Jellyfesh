//! View logic that is not a widget: plain Rust, unit-tested on every
//! platform. The GTK code in `ui` calls into these modules and only turns
//! their results into widgets.
//!
//! Nothing here sorts, filters, matches or persists library data: that stays
//! in the core (ADR-0001). These modules decide how to *show* what the core
//! reports: time formats, slider and player geometry, motion plans, redraw
//! times, page windows, settings forms, and what the remote session's
//! slice and the items' links offer.

pub mod about;
pub mod account;
pub mod ailyrics;
pub mod aisorting;
pub mod appearance;
pub mod browse;
pub mod build;
pub mod byitself;
// WCAG checks of the Luminous field and glass, run by the tests.
pub mod comments;
#[cfg(test)]
pub mod contrast;
pub mod details;
pub mod device;
pub mod discover;
pub mod downloads;
pub mod easing;
pub mod eq;
pub mod fluid;
pub mod fonts;
pub mod format;
pub mod foryou;
pub mod hue;
pub mod keys;
pub mod language;
pub mod layout;
pub mod library;
pub mod links;
pub mod look;
pub mod lru;
pub mod lyrics;
pub mod lyricsbar;
pub mod lyricslook;
pub mod miniwindow;
pub mod models;
pub mod motion;
pub mod names;
pub mod nav;
pub mod nowplaying;
pub mod opening;
pub mod paging;
pub mod playback;
pub mod pluginguide;
pub mod plugins;
pub mod pro;
pub mod quality;
pub mod queue;
pub mod radio;
pub mod refresh;
pub mod remote;
pub mod rows;
pub mod schedule;
pub mod schema;
pub mod search;
pub mod seek;
pub mod signin;
pub mod sourcelib;
pub mod sweep;
pub mod theme;
pub mod tokens_css;
pub mod trial;
pub mod unofficial;
pub mod vinyl;
pub mod welcome;
pub mod words;
