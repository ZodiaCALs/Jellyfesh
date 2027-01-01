//! Downloading, verifying and deleting Whisper models: the store all
//! on-device models share (`jf-models`), with the speech catalogue.
//!
//! In the store's folder, a model `ggml-base.bin` has up to three files: the
//! `.part` of a download in progress or interrupted (continued with an HTTP
//! range request), the model itself (renamed from the `.part` file only after
//! its SHA-1, and SHA-256 once the catalogue has it, matched), and a
//! `.verified` record of its size, modification time and digests.

use std::io;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

use crate::{ModelInfo, SpeechError, catalogue};

impl jf_models::Model for ModelInfo {
    fn id(&self) -> &'static str {
        self.id
    }
    fn file(&self) -> &'static str {
        self.file
    }
    fn url(&self) -> &'static str {
        self.url
    }
    fn approx_bytes(&self) -> u64 {
        self.approx_bytes
    }
    fn sha1(&self) -> Option<&'static str> {
        self.sha1
    }
    fn sha256(&self) -> Option<&'static str> {
        self.sha256
    }
}

impl From<jf_models::ModelError> for SpeechError {
    fn from(error: jf_models::ModelError) -> SpeechError {
        match error {
            jf_models::ModelError::Download(message) => SpeechError::Download(message),
            jf_models::ModelError::Cancelled => SpeechError::Cancelled,
        }
    }
}

/// The folder where speech models are downloaded, and where they are found.
///
/// Nothing is downloaded unless [`ModelStore::download`] is called. Methods
/// may run on any thread; a download blocks its caller until it ends.
#[derive(Debug, Clone)]
pub struct ModelStore(jf_models::ModelStore<ModelInfo>);

impl ModelStore {
    /// A store in `dir` (created on the first download) for the [`catalogue`]'s models.
    pub fn new(dir: impl Into<PathBuf>) -> ModelStore {
        ModelStore(jf_models::ModelStore::new(dir, catalogue()))
    }

    /// A store that downloads `{base_url}/{file}` instead of the catalogue's
    /// URLs, such as a local test server.
    pub fn with_base_url(dir: impl Into<PathBuf>, base_url: &str) -> ModelStore {
        ModelStore(jf_models::ModelStore::with_base_url(dir, base_url, catalogue()))
    }

    /// The store as every catalogue's is, for what treats them alike.
    pub fn shared(&self) -> &jf_models::ModelStore<ModelInfo> {
        &self.0
    }

    /// The model file, once it is downloaded and verified (see
    /// [`jf_models::ModelStore::path`]). `None` for unknown ids.
    pub fn path(&self, id: &str) -> Option<PathBuf> {
        self.0.path(id)
    }

    /// Downloads the model `id` unless it is already here, and answers its
    /// path (see [`jf_models::ModelStore::download`]).
    pub fn download(
        &self,
        id: &str,
        progress: &mut dyn FnMut(u64, u64),
        cancel: &AtomicBool,
    ) -> Result<PathBuf, SpeechError> {
        self.0.download(id, progress, cancel).map_err(SpeechError::from)
    }

    /// Deletes the model `id`: its file, a partial download and the
    /// verification record (see [`jf_models::ModelStore::delete`]).
    pub fn delete(&self, id: &str) -> io::Result<()> {
        self.0.delete(id)
    }

    /// The models this store offers: the [`catalogue`]'s.
    pub fn models(&self) -> &'static [ModelInfo] {
        self.0.models()
    }

    /// The model with this id, as this store offers it.
    pub fn model(&self, id: &str) -> Option<&'static ModelInfo> {
        self.0.model(id)
    }

    /// A store for `models` instead of the catalogue's, downloading
    /// `{base_url}/{file}`: tests verify small files of their own with it.
    #[cfg(any(test, feature = "test-support"))]
    pub fn with_models(dir: impl Into<PathBuf>, base_url: &str, models: &'static [ModelInfo]) -> ModelStore {
        ModelStore(jf_models::ModelStore::with_base_url(dir, base_url, models))
    }
}
