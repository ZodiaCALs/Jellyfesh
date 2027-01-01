//! On-device text understanding for AI Sorting (ADR-0030 §5).
//!
//! A multilingual sentence-embedding model (IBM's Granite Embedding 107M
//! multilingual, an XLM-RoBERTa-style encoder) turns texts into unit-length
//! vectors, so that the dot product of two vectors is their cosine
//! similarity. Everything here is safe Rust with no runtime beyond the
//! standard library:
//!
//! * [`safetensors`]: the container the published weights and our model file
//!   use (an 8-byte header length, a JSON header, raw tensors).
//! * [`Tokenizer`]: SentencePiece unigram (NFKC, `▁` for spaces, Viterbi
//!   over the vocabulary's scores).
//! * [`TextModel`]: our model file (8-bit layers, 4-bit embedding rows read
//!   from the file as needed) and the encoder that runs it.
//! * [`convert`]: makes our model file from the published files
//!   (`tools/jf-text-model` runs it in CI), byte for byte the same on every
//!   run.

use std::sync::atomic::AtomicBool;

mod catalogue;
mod convert;
mod encoder;
mod half;
mod math;
mod model;
mod quant;
pub mod safetensors;
mod tokenizer;

#[cfg(test)]
mod tests;

pub use catalogue::{DEFAULT_MODEL, TextModelInfo, catalogue, model, recommended};
pub use convert::{Conversion, convert};
pub use model::{FORMAT, ModelConfig, Pooling, TextModel};
pub use tokenizer::Tokenizer;

/// Why a model could not be made, opened or run.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TextError {
    /// A file could not be read or written; the text says which and why.
    #[error("{0}")]
    Io(String),
    /// A file is not what it should be; the text says what is wrong.
    #[error("{0}")]
    Format(String),
    /// The cancel flag was set.
    #[error("cancelled")]
    Cancelled,
}

impl TextError {
    pub(crate) fn io(what: impl std::fmt::Display, error: &std::io::Error) -> TextError {
        TextError::Io(format!("{what}: {error}"))
    }

    pub(crate) fn format(what: impl Into<String>) -> TextError {
        TextError::Format(what.into())
    }
}

/// Threads an embedding uses unless told otherwise: `min(4, cores − 1)`, at
/// least one, as speech recognition does (ADR-0019 §5).
pub fn default_threads() -> usize {
    let cores = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    cores.saturating_sub(1).clamp(1, 4)
}

/// Stops an embedding early when set.
pub type Cancel = AtomicBool;
