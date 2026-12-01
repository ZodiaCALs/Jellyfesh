//! Grouping songs (API 1.4, ADR-0030): what the embedder gives a
//! `sorter.classify` call.
//!
//! The host has no text model of its own. The core hands each
//! [`PluginHost::sort_songs`](crate::PluginHost::sort_songs) call a
//! [`TextAccess`], which serves the plugin's `text.embed` during that call
//! only.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use crate::types::{SortFacet, SortSong, TextFailure};

/// The app's text model, for one `sorter.classify` call.
pub trait TextAccess: Send + Sync {
    /// One unit-length vector per text, in order (`text.embed`). The host
    /// has checked the permission, the call, the number of texts and their
    /// length, and checks the vectors it returns.
    fn embed(&self, model: &str, texts: &[String], cancel: &AtomicBool)
    -> Result<Vec<Vec<f32>>, TextFailure>;
}

/// One `sorter.classify` call.
#[derive(Clone)]
pub struct SortJob {
    pub facet: SortFacet,
    /// At most 64 songs and 1 MiB of text (the host refuses more).
    pub songs: Vec<SortSong>,
    /// The text model for this call.
    pub access: Arc<dyn TextAccess>,
    /// Set it to stop the call: `text.embed` answers `cancelled`, the
    /// plugin's code traps at the next tick, and the reply is
    /// `CallError::Cancelled`.
    pub cancel: Arc<AtomicBool>,
}

impl std::fmt::Debug for SortJob {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SortJob")
            .field("facet", &self.facet)
            .field("songs", &self.songs.len())
            .finish_non_exhaustive()
    }
}
