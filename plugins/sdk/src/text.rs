//! The text model in the app (API 1.4, permission `text`, ADR-0030):
//! sentence vectors from a multilingual model that runs on the device, the
//! model the person downloads in the app. Only inside
//! [`crate::Plugin::sort_songs`]; nothing leaves the device, and Jellyfesh
//! Web answers `unavailable`.

use crate::bindings::jellyfesh::plugin::text as wit;

pub use wit::{Model, TextError};

/// The most texts one [`embed`] call takes.
pub const MAX_TEXTS: usize = 64;
/// The longest text one [`embed`] call takes, in bytes.
pub const MAX_TEXT_BYTES: usize = 4096;

/// The models the app offers and whether each is downloaded (empty without
/// the `text` permission). Cheap: call it from [`crate::Plugin::sorter_plan`].
pub fn models() -> Vec<Model> {
    wit::models()
}

/// Whether the model `id` is downloaded and ready.
pub fn ready(id: &str) -> bool {
    models().iter().any(|m| m.id == id && m.ready)
}

/// One unit-length vector per text, in order: at most [`MAX_TEXTS`] texts
/// of at most [`MAX_TEXT_BYTES`] each, each cut at the model's longest input.
/// The time spent here never counts against the plugin's CPU budget.
pub fn embed(model: &str, texts: &[String]) -> core::result::Result<Vec<Vec<f32>>, TextError> {
    wit::embed(model, texts)
}
