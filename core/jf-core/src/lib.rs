//! The Jellyfesh core facade: commands in, state snapshots and events out,
//! on one actor thread.
//!
//! A UI (a native shell through FFI, or the `jf` CLI) does three things:
//!
//! 1. [`Core::subscribe`] to receive [`Event`]s, and [`Core::snapshot`] for
//!    the current state;
//! 2. [`Core::send`] [`Command`]s, which the actor applies in order;
//! 3. read paged library data with the query methods ([`Core::search`],
//!    [`Core::tracks`], …), which run on the caller's thread against a
//!    read-only connection.
//!
//! Progress bars and lyrics never poll: they extrapolate from the
//! [`PlaybackAnchor`] in the playback slice (see `docs/architecture.md`).
//!
//! Online sources are plugins run by `jf-plugin-host` inside the core
//! ([`SourcesConfig`]; the `Sources` slice and the source commands). Their
//! secrets go to a [`SecretStore`]: the system keystore by default, or one
//! the app passes in.

mod actor;
mod ai_lyrics;
mod ai_sorting;
mod artwork;
mod details;
mod discover;
mod downloads;
mod for_you;
mod items;
mod keep;
mod look;
pub mod lyrics;
mod made;
mod names;
mod network;
mod on_device;
pub mod paths;
mod playlist_import;
mod pro;
mod proxy;
mod quality;
mod radio;
mod remote;
mod secrets;
mod source_library;
mod sources;
pub mod targets;
pub mod theme;
pub mod timing;
mod trial;
mod types;
mod update;
mod waits;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use crossbeam_channel::{Receiver, Sender, unbounded};

pub use jf_engine::{
    BandKind, CrossfadeSettings, DeviceInfo, EqBand, EqSettings, OutputKind, PlaybackAnchor, ReplayGainMode,
    TrackInfo, monotonic_now_ns,
};
pub use jf_library::{
    Album, AlbumSort, Artist, LibraryRevisions, LibraryStats, ScanProgress, ScanReport, SearchResults, Track,
    TrackQuery, TrackSort,
};
/// A password the person typed (Jellyfesh Pro accounts): wiped when it is let
/// go of, and never shown by `Debug`.
pub use jf_licence::account::Password;
pub use jf_lyrics::{AuxKind, AuxTrack, Cursor, Line, LineKind, LyricDoc, LyricTimeline, Word};
/// The computer or phone the on-device models run on ([`Config::computer`]).
pub use jf_models::Device;
/// How the app tells the core which proxy the system has for an address
/// ([`Core::set_system_proxies`]).
pub use jf_net::SystemProxies;
pub use jf_palette::{
    Appearance, FLUID_COLORS, FLUID_STOPS, Theme, fluid_offset, fluid_palette_for_hue, fluid_spec,
    glass_recipe,
};
/// What embedders need of the plugin host: the secret store they may pass
/// in [`SourcesConfig::secrets`], and the knobs in [`SourcesConfig::host`].
pub use jf_plugin_host::{
    HostOptions, Limits, MemorySecretStore, SecretError, SecretStore, trust::TrustList,
};
pub use jf_radio::Explore as RadioExplore;
pub use jf_session::{HistoryEntry, RepeatMode, SourceTrack, TrackRef};
pub use network::address_is_local;
pub use proxy::proxy_address_ok;
pub use timing::{DisplayClock, LyricsBar, lyrics_bar};
pub use types::*;
pub use waits::Waits;

use actor::{Actor, Msg, Shared};
use jf_library::Library;
use jf_plugin_host::schema::{Profile, SettingsSchema};
use jf_plugin_host::shortcuts;

/// Errors from the core.
#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("library: {0}")]
    Library(#[from] jf_library::LibraryError),
    #[error("session: {0}")]
    Session(#[from] jf_session::SessionError),
    #[error("queue: {0}")]
    Queue(#[from] jf_session::QueueError),
    #[error("audio: {0}")]
    Engine(#[from] jf_engine::EngineError),
    #[error("lyrics: {0}")]
    Lyrics(#[from] jf_lyrics::LyricsError),
    #[error("theme: {0}")]
    Palette(#[from] jf_palette::PaletteError),
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Other(String),
}

/// A running core. Cheap to share between threads; dropping it saves the
/// session and stops playback.
pub struct Core {
    tx: Sender<Msg>,
    shared: Arc<Shared>,
    queries: Mutex<Library>,
    next_id: AtomicU64,
    /// How this core's app answers for the system's proxies.
    system_proxies: Mutex<Option<Arc<dyn SystemProxies>>>,
    thread: Option<JoinHandle<()>>,
}

impl std::fmt::Debug for Core {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Core")
            .field("running", &self.thread.is_some())
            .finish_non_exhaustive()
    }
}

impl Core {
    /// Opens the library and session in `config.data_dir`, restores the
    /// session and starts the actor. Audio output opens on first playback.
    pub fn start(config: Config) -> Result<Core, CoreError> {
        std::fs::create_dir_all(&config.data_dir)?;
        std::fs::create_dir_all(&config.cache_dir)?;
        // The first open creates and migrates the catalogue; the actor and
        // its workers open their own connections after it.
        let queries = Library::open(&config.data_dir.join("library.sqlite"), &config.cache_dir)?;
        let (tx, rx) = unbounded();
        let (actor, shared) = Actor::new(config, tx.clone())?;
        let thread = thread::Builder::new()
            .name("jf-core".into())
            .spawn(move || actor.run(rx))?;
        Ok(Core {
            tx,
            shared,
            queries: Mutex::new(queries),
            next_id: AtomicU64::new(1),
            system_proxies: Mutex::new(None),
            thread: Some(thread),
        })
    }

    /// Queues a command for the actor. A failure comes back as
    /// [`Event::CommandFailed`] with the returned id.
    pub fn send(&self, command: Command) -> CommandId {
        let id = CommandId(self.next_id.fetch_add(1, Ordering::Relaxed));
        let _ = self.tx.send(Msg::Command(id, command));
        id
    }

    /// A new event stream. Subscribe before sending commands whose events
    /// you need.
    pub fn subscribe(&self) -> Receiver<Event> {
        let (tx, rx) = unbounded();
        self.shared
            .subscribers
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(tx);
        rx
    }

    /// The current state of every slice.
    pub fn snapshot(&self) -> Snapshot {
        self.shared.snapshot()
    }

    /// Whether the sound is off ([`Snapshot::muted`]), without a copy of the
    /// other slices.
    pub fn is_muted(&self) -> bool {
        self.shared
            .snapshot
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .muted
    }

    /// Registers a player the app provides (ADR-0018 item 5) under the
    /// source id `id`, shown as `name` (for example `apple-music`, "Apple
    /// Music"). Ids must not look like plugin ids (no dots), so they never
    /// collide. Registering an id again replaces its player; a remote session
    /// already running with the old one carries on until it ends.
    pub fn register_external_player(
        &self,
        id: &str,
        name: &str,
        player: Arc<dyn ExternalPlayer>,
    ) -> Result<(), CoreError> {
        if id.is_empty() || id.contains('.') || id.len() > 64 {
            return Err(CoreError::Other(format!(
                "{id:?} cannot name an external player: use a short id without dots"
            )));
        }
        self.shared
            .external
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .insert(id.to_owned(), (name.to_owned(), player));
        Ok(())
    }

    /// What the app's store says about Jellyfesh Pro (ADR-0021 §2), after the
    /// app's store glue verified it with the platform (StoreKit 2,
    /// `StoreContext`, Play Billing). Send it at start and whenever the store
    /// reports a change (a purchase, a restore, a refund); the `Pro` slice
    /// follows. Stores the build does not sell in are ignored.
    pub fn set_store_entitlement(&self, entitlement: StoreEntitlement) {
        let _ = self.tx.send(Msg::StoreEntitlement(entitlement));
    }

    /// Which proxies the system has, for the Proxy setting's System
    /// ([`ProxyMode::System`]): register it right after the start, before
    /// anything is fetched. Without it (`None`), and where the environment
    /// names proxies (`https_proxy`, …), those count. One set of proxies
    /// serves the whole process: the one registered last, until the core it
    /// was registered with ends.
    pub fn set_system_proxies(&self, system: Option<Arc<dyn SystemProxies>>) {
        let before = std::mem::replace(
            &mut *self.system_proxies.lock().unwrap_or_else(|e| e.into_inner()),
            system.clone(),
        );
        match (system, before) {
            (Some(system), _) => jf_net::shared().set_system(Some(system)),
            (None, Some(before)) => jf_net::shared().end_system(&before),
            (None, None) => {}
        }
    }

    /// A plugin's settings schema in `language` (a BCP 47 tag: `zh-Hans`,
    /// `zh-TW`, `ja-JP`; English where the plugin has no translation), with
    /// the settings in the plugin's order (ADR-0020 §3). `None` when the
    /// plugin is not installed or sources are off.
    pub fn localized_settings_schema(&self, plugin: &str, language: &str) -> Option<String> {
        self.shared.host()?.localized_settings_schema(plugin, language)
    }

    /// The language the person reads (a BCP 47 tag: `zh-Hans`, `zh-TW`,
    /// `ja-JP`): say it right after the start, and again when they choose
    /// another. From then on what sources tell people (the steps of a sign-in,
    /// why a song does not play, why a source cannot be reached), and why AI
    /// Lyrics, AI Sorting or the download of a model failed, comes in it, where
    /// the plugin or the core has words for it (plugin API 1.8); English
    /// otherwise.
    pub fn set_language(&self, language: &str) {
        if let Some(host) = self.shared.host() {
            host.set_language(language);
        }
    }

    /// The command a key press is for with the shortcut keys in force
    /// ([`LookSnapshot::shortcuts`], ADR-0052), or `None` when it is for none
    /// and stays the app's. While a text field has the focus (`typing`), only
    /// the keys that work there too count.
    pub fn shortcut_for(&self, press: &PressedKey, typing: bool) -> Option<ShortcutCommand> {
        let look = self
            .shared
            .snapshot
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .look
            .clone();
        shortcuts::command_for(&look.shortcuts, press, typing)
    }

    /// The shortcut settings of `plugin` (`"format": "shortcut"`), for its
    /// settings form: each with its command and the keys it has with
    /// `settings_json`, the form's own copy of the settings, in the commands'
    /// order. The form shows a shortcut setting only when it is here: there
    /// are none on phones, whose app has no keys.
    pub fn plugin_shortcuts(&self, plugin: &str, settings_json: &str) -> Vec<ShortcutRow> {
        self.shortcut_form(plugin, settings_json)
            .map(|(schema, settings, platform)| shortcuts::rows(&schema, &settings, platform))
            .unwrap_or_default()
    }

    /// What comes of `choice` for `command` in that form: a key pressed while
    /// its recorder listens, no key, or the platform's own again. Nothing is
    /// stored: the form makes the answer's changes in its copy of the
    /// settings and tries them as any other change
    /// ([`Command::TryPluginSettings`]). [`ShortcutAnswer::Cancelled`] when
    /// the plugin is gone.
    pub fn choose_shortcut(
        &self,
        plugin: &str,
        settings_json: &str,
        command: ShortcutCommand,
        choice: &ShortcutChoice,
    ) -> ShortcutAnswer {
        self.shortcut_form(plugin, settings_json)
            .map_or(ShortcutAnswer::Cancelled, |(schema, settings, platform)| {
                shortcuts::choose(&schema, &settings, platform, command, choice)
            })
    }

    /// A plugin's schema and its form's settings, where the app has keys.
    fn shortcut_form(
        &self,
        plugin: &str,
        settings_json: &str,
    ) -> Option<(SettingsSchema, serde_json::Value, shortcuts::Platform)> {
        let platform = shortcuts::Platform::current()?;
        let info = self.shared.host()?.plugin(plugin)?;
        let schema = SettingsSchema::parse_with(&info.settings_schema_text, Profile::LATEST).ok()?;
        let settings = serde_json::from_str(settings_json).unwrap_or_default();
        Some((schema, settings, platform))
    }

    /// A source picture (`ArtworkRef::Url` of a source item, Now Playing, a
    /// Discover shelf, details or comments) as a file in the artwork cache,
    /// fitted to about `size_px` (ADR-0022 §5). When it is cached, the path
    /// comes back at once; otherwise this returns `None`, starts fetching it
    /// through its plugin (the plugin's allowlist and the picture's headers)
    /// and an `Event::Artwork` follows with the path, or with `None` when it
    /// cannot be had. Cheap enough to call for every list row as it appears:
    /// requests are deduplicated and fetched a few at a time, the newest
    /// first.
    pub fn source_artwork(&self, url: &str, size_px: u32) -> Option<std::path::PathBuf> {
        self.shared.source_artwork(url, size_px)
    }

    /// Takes back a [`Core::source_artwork`] request whose picture nothing
    /// that shows waits for any more: the rows that asked were scrolled past.
    /// True when it still waited its turn: it is not fetched, no
    /// `Event::Artwork` comes for it, and it has to be asked for again. False
    /// when it is being fetched or is done (its event comes as usual).
    /// Without this, a fling through a source's long list downloads every
    /// cover that went past.
    pub fn forget_source_artwork(&self, url: &str, size_px: u32) -> bool {
        self.shared.forget_source_artwork(url, size_px)
    }

    /// Removes the player registered under `id`; its tracks can no longer
    /// start a session.
    pub fn unregister_external_player(&self, id: &str) {
        self.shared
            .external
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .remove(id);
    }

    /// A page of the queue in playback order.
    pub fn queue_window(&self, offset: usize, limit: usize) -> Vec<QueueItem> {
        let window = self.shared.read_queue().window(offset, limit);
        let mut links = self.row_links();
        window
            .into_iter()
            .map(|e| items::queue_item(e, &mut links))
            .collect()
    }

    /// Recently played tracks, oldest first.
    pub fn history(&self) -> Vec<HistoryEntry> {
        self.shared.read_queue().history().cloned().collect()
    }

    pub fn track(&self, id: i64) -> Result<Option<Track>, CoreError> {
        Ok(self.library()?.track(id)?)
    }

    pub fn tracks(&self, query: &TrackQuery) -> Result<Vec<Track>, CoreError> {
        Ok(self.library()?.tracks(query)?)
    }

    pub fn albums(&self, offset: usize, limit: usize) -> Result<Vec<Album>, CoreError> {
        Ok(self.library()?.albums(offset, limit)?)
    }

    pub fn artists(&self, offset: usize, limit: usize) -> Result<Vec<Artist>, CoreError> {
        Ok(self.library()?.artists(offset, limit)?)
    }

    /// One artist by id (its name and track count), or `None`.
    pub fn artist(&self, id: i64) -> Result<Option<Artist>, CoreError> {
        Ok(self.library()?.artist(id)?)
    }

    pub fn search(&self, text: &str, limit: usize) -> Result<SearchResults, CoreError> {
        Ok(self.library()?.search(text, limit)?)
    }

    pub fn roots(&self) -> Result<Vec<std::path::PathBuf>, CoreError> {
        Ok(self.library()?.roots()?)
    }

    pub fn stats(&self) -> Result<LibraryStats, CoreError> {
        Ok(self.library()?.stats()?)
    }

    /// When each part of the library last changed: what a list has to read
    /// again after an [`Event::LibraryChanged`], and what it need not. A song
    /// played changes the plays alone, a heart the favourites alone. Never
    /// waits for a query.
    pub fn library_revisions(&self) -> LibraryRevisions {
        *self
            .shared
            .library_revisions
            .lock()
            .unwrap_or_else(|e| e.into_inner())
    }

    /// Library tracks to play for a search. A query that names an album
    /// exactly plays that album in disc and track order; one that names an
    /// artist plays their tracks album by album; anything else plays the
    /// matching tracks in result order.
    pub fn tracks_for_query(&self, text: &str, limit: usize) -> Result<Vec<TrackRef>, CoreError> {
        let library = self.library()?;
        let results = library.search(text, limit)?;
        let wanted = text.trim().to_lowercase();
        let all = |q: TrackQuery| -> Result<Vec<TrackRef>, CoreError> {
            Ok(library
                .track_ids(&q)?
                .into_iter()
                .map(TrackRef::Library)
                .collect())
        };
        if let Some(album) = results.albums.iter().find(|a| a.title.to_lowercase() == wanted) {
            return all(TrackQuery {
                album_id: Some(album.id),
                sort: TrackSort::Album,
                limit: usize::MAX,
                ..TrackQuery::default()
            });
        }
        if let Some(artist) = results.artists.iter().find(|a| a.name.to_lowercase() == wanted) {
            return all(TrackQuery {
                artist_id: Some(artist.id),
                sort: TrackSort::Artist,
                limit: usize::MAX,
                ..TrackQuery::default()
            });
        }
        Ok(results.tracks.iter().map(|t| TrackRef::Library(t.id)).collect())
    }

    /// The tracks of an album, by disc and track number.
    pub fn album_tracks(&self, album_id: i64) -> Result<Vec<Track>, CoreError> {
        Ok(self.library()?.album_tracks(album_id)?)
    }

    /// The albums an artist appears on, by year then title.
    pub fn artist_albums(&self, artist_id: i64) -> Result<Vec<Album>, CoreError> {
        Ok(self.library()?.artist_albums(artist_id)?)
    }

    /// A page of albums in the given order.
    pub fn albums_sorted(
        &self,
        sort: AlbumSort,
        descending: bool,
        offset: usize,
        limit: usize,
    ) -> Result<Vec<Album>, CoreError> {
        Ok(self.library()?.albums_sorted(sort, descending, offset, limit)?)
    }

    /// The most recently added tracks.
    pub fn recently_added(&self, limit: usize) -> Result<Vec<Track>, CoreError> {
        Ok(self.library()?.recently_added(limit)?)
    }

    /// Recently played tracks (plays that counted), newest first.
    pub fn recently_played(&self, limit: usize) -> Result<Vec<TrackRow>, CoreError> {
        let rows = self.library()?.recently_played(limit)?;
        let mut links = self.row_links();
        Ok(rows
            .iter()
            .map(|r| items::row(&r.item, r.track.as_ref(), r.favorite, &mut links))
            .collect())
    }

    /// The most played tracks, most first.
    pub fn most_played(&self, limit: usize) -> Result<Vec<TrackRow>, CoreError> {
        let rows = self.library()?.most_played(limit)?;
        let mut links = self.row_links();
        Ok(rows
            .iter()
            .map(|r| items::row(&r.item, r.track.as_ref(), r.favorite, &mut links))
            .collect())
    }

    /// Every playlist, by name.
    pub fn playlists(&self) -> Result<Vec<PlaylistSummary>, CoreError> {
        let lists = self.library()?.playlists()?;
        Ok(lists.into_iter().map(items::playlist_summary).collect())
    }

    /// One playlist, or `None` when there is no such playlist.
    pub fn playlist(&self, id: i64) -> Result<Option<PlaylistSummary>, CoreError> {
        Ok(self.library()?.playlist(id)?.map(items::playlist_summary))
    }

    /// Up to `limit` entries of a playlist in order, from position `offset`.
    pub fn playlist_entries(
        &self,
        id: i64,
        offset: usize,
        limit: usize,
    ) -> Result<Vec<PlaylistEntry>, CoreError> {
        let mut links = self.row_links();
        let (entries, favorites) = {
            let library = self.library()?;
            let entries = library.playlist_entries(id, offset, limit)?;
            (entries, library.playlist_favorites(id, offset, limit)?)
        };
        Ok(entries
            .iter()
            .enumerate()
            .map(|(n, e)| PlaylistEntry {
                entry_id: e.entry_id,
                position: u32::try_from(e.position).unwrap_or(u32::MAX),
                row: items::row(
                    &e.item,
                    e.track.as_ref(),
                    favorites.get(n).copied().unwrap_or(false),
                    &mut links,
                ),
            })
            .collect())
    }

    /// Writes a playlist to `path`, replacing the file atomically: CSV for a
    /// path ending `.csv` (ADR-0031 §1: every entry; a source's songs with
    /// its name and link, library songs and files without), else M3U8
    /// (UTF-8, with `#EXTINF` lines; source entries are left out).
    pub fn export_playlist(&self, id: i64, path: &std::path::Path) -> Result<(), CoreError> {
        if playlist_import::is_csv(path) {
            let host = self.shared.host();
            let source = |plugin: &str| {
                host.as_ref()
                    .and_then(|h| h.plugin(plugin))
                    .map(|info| (info.name, info.links))
            };
            let library = self.library()?;
            return playlist_import::export(&library, id, path, &source);
        }
        Ok(self.library()?.export_m3u(id, path)?)
    }

    /// A page of favourites, the latest first.
    pub fn favorites(&self, offset: usize, limit: usize) -> Result<Vec<TrackRow>, CoreError> {
        let rows = self.library()?.favorites(offset, limit)?;
        let mut links = self.row_links();
        Ok(rows
            .iter()
            .map(|r| items::row(&r.item, r.track.as_ref(), true, &mut links))
            .collect())
    }

    /// Whether a track is a favourite.
    pub fn is_favorite(&self, track: &TrackRef) -> Result<bool, CoreError> {
        Ok(self.library()?.is_favorite(&items::item_for(track))?)
    }

    /// Whether each of these tracks is a favourite, in their order: for the
    /// rows of a page (Songs, an album, search, a source's list), together
    /// with the page, and for the rows that show after the favourites changed.
    /// One call for them all, not one for each row as it comes into view.
    pub fn favorites_among(&self, tracks: &[TrackRef]) -> Result<Vec<bool>, CoreError> {
        let items: Vec<_> = tracks.iter().map(items::item_for).collect();
        Ok(self.library()?.favorites_among(&items)?)
    }

    /// A square-fitted JPEG of the artwork with this content hash, at about
    /// `size_px` (64, 128, 256, 512 or 1024), created on first use. `None`
    /// for an unknown hash.
    ///
    /// Making one (decoding the cover, tens of milliseconds for a large one)
    /// happens on the caller's thread without holding the library, so the
    /// other queries go on meanwhile, and requests for the same thumbnail
    /// at the same time make it once.
    pub fn artwork_thumbnail(
        &self,
        hash: &str,
        size_px: u32,
    ) -> Result<Option<std::path::PathBuf>, CoreError> {
        let job = self.library()?.thumbnail_job(hash, size_px)?;
        Ok(job.map(jf_library::ThumbnailJob::make).transpose()?)
    }

    /// Stops the actor after it has saved the session. Plugin installs,
    /// uninstalls and logouts already sent finish first (at most a minute),
    /// and their results are still reported to subscribers.
    pub fn shutdown(mut self) {
        self.stop();
    }

    fn stop(&mut self) {
        self.set_system_proxies(None);
        let _ = self.tx.send(Msg::Shutdown);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }

    fn library(&self) -> Result<std::sync::MutexGuard<'_, Library>, CoreError> {
        Ok(self.queries.lock().unwrap_or_else(|e| e.into_inner()))
    }

    /// The plugins' links, for the source rows of one list.
    fn row_links(&self) -> items::RowLinks {
        items::RowLinks::new(self.shared.host(), self.shared.finished.clone())
    }
}

/// Audio output devices, for a device picker.
pub fn output_devices() -> Result<Vec<DeviceInfo>, CoreError> {
    Ok(jf_engine::list_devices()?)
}

/// What a download's file would be called with `template` (Settings ›
/// Downloads › File Names, its live preview): the folders and the file,
/// joined with `/`, for an example song whose fields are named after
/// themselves ("Album Artist/Album/01 Title.flac"). An empty template shows
/// the default one's.
pub fn download_preview(template: &str) -> String {
    jf_plugin_host::filenames::preview(template)
}

/// File Names as the name picker shows it (ADR-0034 §1): the parts of
/// `template` (fields, folder breaks, separators and typed text), what is
/// wrong with it, whether it can be saved, and the live preview
/// ([`download_preview`]).
pub fn download_template(template: &str) -> DownloadTemplate {
    jf_plugin_host::filenames::template::show(template)
}

/// `template` with one part added at the end, removed or moved (ADR-0034
/// §1): what the name picker's buttons do. Show the result with
/// [`download_template`]; save it only when it is valid.
pub fn edit_download_template(template: &str, edit: &TemplateEdit) -> String {
    jf_plugin_host::filenames::template::edit(template, edit)
}

/// The extensions of the audio files Jellyfesh plays and its library scans,
/// lowercase without the dot (`mp3`, `flac`, …): what file pickers (Open,
/// Import) and drag and drop accept, the same in every app.
pub fn audio_extensions() -> Vec<String> {
    jf_library::audio_extensions()
        .iter()
        .map(|ext| (*ext).to_owned())
        .collect()
}

/// The equalizer presets every app offers, in their order. Applying one sets
/// [`Settings::eq`] to its settings (keeping the person's preamp is up to the app).
pub fn eq_presets() -> Vec<EqPreset> {
    EqSettings::presets()
        .into_iter()
        .map(|(id, settings)| EqPreset {
            id: id.to_owned(),
            settings,
        })
        .collect()
}

impl Drop for Core {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_file_name_preview_follows_the_template() {
        assert_eq!(super::download_preview(""), "Album Artist/Album/01 Title.flac");
        assert_eq!(
            super::download_preview("{source}/{year}/{artist} - {title}"),
            "Source/2026/Artist - Title.flac"
        );
        assert_eq!(super::download_preview("{album}: {title}?"), "Album_ Title_.flac");
    }

    #[test]
    fn the_name_picker_reads_checks_and_edits_templates() {
        use crate::{TemplateEdit, TemplateField, TemplateIssue, TemplatePart, TemplateSeparator};
        let shown = super::download_template("{album_artist}/{album}/{track} {title}");
        assert_eq!(
            shown.parts,
            [
                TemplatePart::field(TemplateField::AlbumArtist),
                TemplatePart::Folder,
                TemplatePart::field(TemplateField::Album),
                TemplatePart::Folder,
                TemplatePart::field(TemplateField::Track),
                TemplatePart::separator(TemplateSeparator::Space),
                TemplatePart::field(TemplateField::Title),
            ]
        );
        assert!(shown.valid && shown.issues.is_empty());
        assert_eq!(shown.preview, "Album Artist/Album/01 Title.flac");

        let warned = super::download_template("{album}/{track}");
        assert_eq!(warned.issues, [TemplateIssue::NoTitle]);
        assert!(warned.valid, "a warning can be saved");
        let wrong = super::download_template("{artist}/");
        assert_eq!(wrong.issues, [TemplateIssue::EndsWithFolder]);
        assert!(!wrong.valid);
        assert_eq!(wrong.preview, "Artist.flac", "the preview shows what it would do");
        let empty = super::download_template("");
        assert_eq!(empty.issues, [TemplateIssue::Empty]);
        assert_eq!((empty.valid, empty.preview.as_str()), (false, ""));

        let added = super::edit_download_template(
            "{artist}",
            &TemplateEdit::Add {
                part: TemplatePart::separator(TemplateSeparator::Dash),
            },
        );
        let added = super::edit_download_template(
            &added,
            &TemplateEdit::Add {
                part: TemplatePart::field(TemplateField::Title),
            },
        );
        assert_eq!(added, "{artist} - {title}");
        assert_eq!(
            super::edit_download_template(&added, &TemplateEdit::Move { from: 2, to: 0 }),
            "{title}{artist} - "
        );
        assert_eq!(
            super::edit_download_template(&added, &TemplateEdit::Remove { index: 1 }),
            "{artist}{title}"
        );
    }
}
