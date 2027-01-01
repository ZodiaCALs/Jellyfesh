//! The exported API: the `JellyfeshCore` object, the `CoreListener` it calls, and the free
//! functions. The C ABI (`c_api`) wraps the same object.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, RwLock, RwLockReadGuard};
use std::thread::{self, JoinHandle, ThreadId};

use jf_core as jf;

use crate::convert::Conv;
use crate::error::CoreFfiError;
use crate::secrets::{Foreign, SecretStore};
use crate::types::*;

/// Receives the core's events: implement it in Swift, Kotlin or C# and pass it to
/// `JellyfeshCore.set_listener`.
///
/// It is called on one core thread, in order. Hop to the UI thread to update views, and never
/// block in `on_event` waiting for a thread that is calling `set_listener` or `shutdown`: they
/// wait for a call in progress to return.
#[uniffi::export(foreign)]
pub trait CoreListener: Send + Sync {
    fn on_event(&self, event: Event);
}

/// The running core: commands in, events and snapshots out, library queries on the caller's
/// thread (`docs/core-api.md`). Shut it down with `shutdown` (dropping the last reference does
/// too); afterwards queries fail with `CoreFfiError::ShutDown`, `send` returns 0 and `snapshot`
/// returns the last state.
#[derive(uniffi::Object)]
pub struct JellyfeshCore {
    state: RwLock<State>,
    pump: Arc<EventPump>,
    pump_thread: Mutex<Option<JoinHandle<()>>>,
    /// Run once the core has shut down (the C ABI's callbacks are not called from then on).
    after_shutdown: Mutex<Vec<AfterShutdown>>,
}

/// Something to do once the core has shut down.
pub(crate) type AfterShutdown = Box<dyn FnOnce() + Send>;

enum State {
    Running(Box<jf::Core>),
    ShutDown(Box<Snapshot>),
}

impl std::fmt::Debug for JellyfeshCore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let running = matches!(*read(&self.state), State::Running(_));
        f.debug_struct("JellyfeshCore")
            .field("running", &running)
            .finish_non_exhaustive()
    }
}

#[uniffi::export]
impl JellyfeshCore {
    /// Opens the library and session in `config.data_dir` and starts the core. Audio output
    /// opens on first playback.
    #[uniffi::constructor]
    pub fn new(config: CoreConfig) -> Result<Arc<Self>, CoreFfiError> {
        Self::start(config, None, None).map(Arc::new)
    }

    /// Like `new`, with the app's own store for the sign-ins of online sources (the Keychain,
    /// the Android Keystore, the Credential Manager). `new` uses the system keystore where the
    /// core reaches one itself (macOS, Windows, Linux) and keeps sign-ins in memory elsewhere.
    #[uniffi::constructor]
    pub fn with_secret_store(
        config: CoreConfig,
        secrets: Arc<dyn SecretStore>,
    ) -> Result<Arc<Self>, CoreFfiError> {
        Self::start(config, Some(secrets), None).map(Arc::new)
    }

    /// Queues a command and returns its id; a failure comes back as `Event::CommandFailed` with
    /// that id. Returns 0 after `shutdown`.
    pub fn send(&self, mut command: Command) -> u64 {
        match &*read(&self.state) {
            State::Running(core) => {
                // An app that does not know the Proxy setting leaves it as it is.
                if let Command::SetSettings { settings } | Command::TrySettings { settings } = &mut command
                    && settings.proxy.is_none()
                {
                    settings.proxy = core.snapshot().settings.proxy.clone().conv();
                }
                core.send(command.into()).0
            }
            State::ShutDown(_) => 0,
        }
    }

    /// Registers a player the app provides under the source id `id` (no dots, for example
    /// `apple-music`), shown as `name`; see [`ExternalPlayer`]. Registering an id again
    /// replaces its player.
    pub fn register_external_player(
        &self,
        id: String,
        name: String,
        player: Arc<dyn crate::ExternalPlayer>,
    ) -> Result<(), CoreFfiError> {
        self.query(|core| {
            core.register_external_player(&id, &name, Arc::new(crate::external::Foreign(player)))
        })
    }

    /// How the core asks the app which proxies the system has for an address, while the Proxy
    /// setting is System: register it right after the core starts, before anything is fetched
    /// (docs/proxy.md). Until then, and where the environment names proxies (`https_proxy`), those
    /// count. The core stops asking once it is shut down.
    pub fn set_system_proxies(&self, proxies: Arc<dyn crate::SystemProxies>) {
        if let State::Running(core) = &*read(&self.state) {
            core.set_system_proxies(Some(Arc::new(crate::proxies::Foreign(proxies))));
        }
    }

    /// What the app's store says about Jellyfesh Pro, after the app's store glue verified it
    /// with the platform (StoreKit 2, `StoreContext`, Play Billing). Send it at start and on every
    /// change the store reports; the `Pro` slice follows.
    pub fn set_store_entitlement(&self, entitlement: StoreEntitlement) -> Result<(), CoreFfiError> {
        self.query(|core| {
            core.set_store_entitlement(entitlement.into());
            Ok(())
        })
    }

    /// A plugin's settings schema in `language` (a BCP 47 tag: `zh-Hans`, `zh-TW`, `ja-JP`;
    /// English where it has no translation), with the settings in the plugin's order. `None`
    /// when the plugin is not installed.
    pub fn localized_settings_schema(
        &self,
        plugin: String,
        language: String,
    ) -> Result<Option<String>, CoreFfiError> {
        self.query(|core| Ok(core.localized_settings_schema(&plugin, &language)))
    }

    /// The language the person reads (a BCP 47 tag: `zh-Hans`, `zh-TW`, `ja-JP`): say it right
    /// after the start, and again when they choose another. From then on what sources tell people
    /// (the steps of a sign-in, why a song does not play, why a source cannot be reached) comes in
    /// it, where the plugin or the core has words for it; English otherwise.
    pub fn set_language(&self, language: String) -> Result<(), CoreFfiError> {
        self.query(|core| {
            core.set_language(&language);
            Ok(())
        })
    }

    /// The command a key press is for with the shortcut keys in force (`LookSnapshot.shortcuts`,
    /// ADR-0052), or `None` when it is for none and stays the app's. `typing`: a text field has
    /// the focus, where only the keys that work there too count. Cheap: ask for every key press.
    pub fn shortcut_for(
        &self,
        press: PressedKey,
        typing: bool,
    ) -> Result<Option<ShortcutCommand>, CoreFfiError> {
        self.query(|core| Ok(core.shortcut_for(&press.into(), typing)))
    }

    /// The shortcut settings (`"format": "shortcut"`) of a plugin's settings form, with
    /// `settings_json` as the form has them: each with its command and the keys it has, in the
    /// commands' order. The form shows a shortcut setting only when it is here (none on phones).
    pub fn plugin_shortcuts(
        &self,
        plugin: String,
        settings_json: String,
    ) -> Result<Vec<ShortcutRow>, CoreFfiError> {
        self.query(|core| Ok(core.plugin_shortcuts(&plugin, &settings_json)))
    }

    /// What comes of `choice` for `command` in that form: a key pressed while its recorder
    /// listens, no key, or the platform's own again. Nothing is stored: the form makes the
    /// answer's changes in its settings and tries them as any other change
    /// (`Command.TryPluginSettings`).
    pub fn choose_shortcut(
        &self,
        plugin: String,
        settings_json: String,
        command: ShortcutCommand,
        choice: ShortcutChoice,
    ) -> Result<ShortcutAnswer, CoreFfiError> {
        let choice = choice.into();
        self.query(|core| Ok(core.choose_shortcut(&plugin, &settings_json, command.into(), &choice)))
    }

    /// A source picture (an `ArtworkRef.Url` of a source item, Now Playing, a shelf, details or
    /// comments) as a cached file fitted to about `size_px`: the path at once when it is cached,
    /// otherwise `None` while the core fetches it, and an `Event.Artwork` follows.
    pub fn source_artwork(&self, url: String, size_px: u32) -> Result<Option<String>, CoreFfiError> {
        self.query(|core| Ok(core.source_artwork(&url, size_px)))
    }

    /// Takes back a `source_artwork` request whose picture nothing that shows waits for any more
    /// (its rows were scrolled past). True when it still waited its turn: it is not fetched, no
    /// `Event.Artwork` comes for it, and it has to be asked for again. False when it is being
    /// fetched or is done: its event comes as usual.
    pub fn forget_source_artwork(&self, url: String, size_px: u32) -> Result<bool, CoreFfiError> {
        self.query(|core| Ok(core.forget_source_artwork(&url, size_px)))
    }

    /// Removes the player registered under `id`.
    pub fn unregister_external_player(&self, id: String) {
        if let State::Running(core) = &*read(&self.state) {
            core.unregister_external_player(&id);
        }
    }

    /// The current state of every slice.
    pub fn snapshot(&self) -> Snapshot {
        match &*read(&self.state) {
            State::Running(core) => core.snapshot().into(),
            State::ShutDown(last) => (**last).clone(),
        }
    }

    /// Sets the listener that receives every event from now on, replacing any earlier one;
    /// `None` removes it. When this returns, the earlier listener is no longer called (unless
    /// this is called from inside its own `on_event`). Read `snapshot` after setting it for the
    /// state so far.
    pub fn set_listener(&self, listener: Option<Arc<dyn CoreListener>>) {
        self.pump.set(listener);
    }

    pub fn albums(&self, offset: u32, limit: u32) -> Result<Vec<Album>, CoreFfiError> {
        self.query(|core| core.albums(offset.conv(), limit.conv()))
    }

    /// A page of albums in the given order.
    pub fn albums_sorted(
        &self,
        sort: AlbumSort,
        descending: bool,
        offset: u32,
        limit: u32,
    ) -> Result<Vec<Album>, CoreFfiError> {
        self.query(|core| core.albums_sorted(sort.into(), descending, offset.conv(), limit.conv()))
    }

    pub fn artists(&self, offset: u32, limit: u32) -> Result<Vec<Artist>, CoreFfiError> {
        self.query(|core| core.artists(offset.conv(), limit.conv()))
    }

    pub fn tracks(&self, query: TrackQuery) -> Result<Vec<Track>, CoreFfiError> {
        self.query(|core| core.tracks(&query.into()))
    }

    /// One library track by id.
    pub fn track(&self, id: i64) -> Result<Option<Track>, CoreFfiError> {
        self.query(|core| core.track(id))
    }

    /// The tracks of an album, by disc and track number.
    pub fn album_tracks(&self, album_id: i64) -> Result<Vec<Track>, CoreFfiError> {
        self.query(|core| core.album_tracks(album_id))
    }

    /// The albums an artist appears on, by year then title.
    pub fn artist_albums(&self, artist_id: i64) -> Result<Vec<Album>, CoreFfiError> {
        self.query(|core| core.artist_albums(artist_id))
    }

    /// Searches the library only (fast, synchronous). `Command::Search` searches the sources too.
    pub fn search_library(&self, text: String, limit: u32) -> Result<SearchResults, CoreFfiError> {
        self.query(|core| core.search(&text, limit.conv()))
    }

    /// Library tracks to play for a search: an exactly named album or artist plays whole,
    /// anything else plays the matching tracks.
    pub fn tracks_for_query(&self, text: String, limit: u32) -> Result<Vec<TrackRef>, CoreFfiError> {
        self.query(|core| core.tracks_for_query(&text, limit.conv()))
    }

    /// The most recently added tracks.
    pub fn recently_added(&self, limit: u32) -> Result<Vec<Track>, CoreFfiError> {
        self.query(|core| core.recently_added(limit.conv()))
    }

    /// Recently played tracks (plays that counted), newest first.
    pub fn recently_played(&self, limit: u32) -> Result<Vec<TrackRow>, CoreFfiError> {
        self.query(|core| core.recently_played(limit.conv()))
    }

    /// The most played tracks, most first.
    pub fn most_played(&self, limit: u32) -> Result<Vec<TrackRow>, CoreFfiError> {
        self.query(|core| core.most_played(limit.conv()))
    }

    /// Every playlist, by name.
    pub fn playlists(&self) -> Result<Vec<PlaylistSummary>, CoreFfiError> {
        self.query(|core| core.playlists())
    }

    /// One playlist, or `None` when there is no such playlist.
    pub fn playlist(&self, id: i64) -> Result<Option<PlaylistSummary>, CoreFfiError> {
        self.query(|core| core.playlist(id))
    }

    /// Up to `limit` entries of a playlist in order, from position `offset`.
    pub fn playlist_entries(
        &self,
        id: i64,
        offset: u32,
        limit: u32,
    ) -> Result<Vec<PlaylistEntry>, CoreFfiError> {
        self.query(|core| core.playlist_entries(id, offset.conv(), limit.conv()))
    }

    /// Writes a playlist to `path` as M3U8 (UTF-8, with `#EXTINF` lines), replacing the file
    /// atomically. Source entries are left out.
    pub fn export_playlist(&self, id: i64, path: String) -> Result<(), CoreFfiError> {
        self.query(|core| core.export_playlist(id, std::path::Path::new(&path)))
    }

    /// A page of favourites, the latest first.
    pub fn favorites(&self, offset: u32, limit: u32) -> Result<Vec<TrackRow>, CoreFfiError> {
        self.query(|core| core.favorites(offset.conv(), limit.conv()))
    }

    /// Whether a track is a favourite.
    pub fn is_favorite(&self, track: TrackRef) -> Result<bool, CoreFfiError> {
        self.query(|core| core.is_favorite(&track.into()))
    }

    /// Whether each of these tracks is a favourite, in their order: for the rows of a page,
    /// together with the page, and for the rows that show after the favourites changed. One call
    /// for them all, not one for each row as it comes into view.
    pub fn favorites_among(&self, tracks: Vec<TrackRef>) -> Result<Vec<bool>, CoreFfiError> {
        let tracks: Vec<jf::TrackRef> = tracks.into_iter().map(Into::into).collect();
        self.query(|core| core.favorites_among(&tracks))
    }

    /// A square-fitted JPEG of the artwork with this content hash at about `size_px` (64, 128,
    /// 256, 512 or 1024), created on first use: its path, or `None` for an unknown hash.
    pub fn artwork_thumbnail(&self, hash: String, size_px: u32) -> Result<Option<String>, CoreFfiError> {
        self.query(|core| core.artwork_thumbnail(&hash, size_px))
    }

    /// A page of the queue in playback order.
    pub fn queue_window(&self, offset: u32, limit: u32) -> Result<Vec<QueueItem>, CoreFfiError> {
        self.query(|core| Ok(core.queue_window(offset.conv(), limit.conv())))
    }

    /// Recently played queue entries, oldest first.
    pub fn history(&self) -> Result<Vec<HistoryEntry>, CoreFfiError> {
        self.query(|core| Ok(core.history()))
    }

    /// The library folders.
    pub fn roots(&self) -> Result<Vec<String>, CoreFfiError> {
        self.query(|core| core.roots())
    }

    pub fn stats(&self) -> Result<LibraryStats, CoreFfiError> {
        self.query(|core| core.stats())
    }

    /// When each part of the library last changed: what a list reads again after a
    /// `LibraryChanged` event, and what it need not (a song played changes the plays alone).
    /// Answered at once, never behind a query.
    pub fn library_revisions(&self) -> Result<LibraryRevisions, CoreFfiError> {
        self.query(|core| Ok(core.library_revisions()))
    }

    /// Saves the session, stops playback and the listener, and releases the listener. Further
    /// calls do nothing.
    pub fn shutdown(&self) {
        let core = {
            let mut state = self.state.write().unwrap_or_else(PoisonError::into_inner);
            let State::Running(core) = &*state else {
                return;
            };
            let last = Box::new(Snapshot::from(core.snapshot()));
            match std::mem::replace(&mut *state, State::ShutDown(last)) {
                State::Running(core) => core,
                State::ShutDown(_) => unreachable!("checked above"),
            }
        };
        self.pump.set(None);
        core.shutdown();
        // The event channel closes with the core, so the pump thread ends; joining it means no
        // event is delivered after this returns. A listener can call this from `on_event`,
        // on the pump thread itself, which must not join itself.
        let pump_thread = lock(&self.pump_thread).take();
        if let Some(handle) = pump_thread
            && handle.thread().id() != thread::current().id()
        {
            let _ = handle.join();
        }
        for after in std::mem::take(&mut *lock(&self.after_shutdown)) {
            after();
        }
    }
}

/// The instruction sets whisper.cpp uses on x86 as shipped: built with `GGML_NATIVE=OFF` on a
/// machine of the same architecture, ggml still enables SSE 4.2, AVX, AVX2, BMI2, FMA and F16C
/// (never AVX-512 or AMX). Each with whether this processor has it.
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
fn speech_instructions() -> [(&'static str, bool); 6] {
    [
        ("sse4.2", std::arch::is_x86_feature_detected!("sse4.2")),
        ("avx", std::arch::is_x86_feature_detected!("avx")),
        ("avx2", std::arch::is_x86_feature_detected!("avx2")),
        ("bmi2", std::arch::is_x86_feature_detected!("bmi2")),
        ("fma", std::arch::is_x86_feature_detected!("fma")),
        ("f16c", std::arch::is_x86_feature_detected!("f16c")),
    ]
}

/// whisper.cpp's recogniser, when this library has it and the processor can run it. On a
/// processor without the instructions above, recognition would stop the app with an illegal
/// instruction, so AI Lyrics' on-device mode is unavailable there instead.
fn on_device_speech() -> Option<Arc<dyn jf_speech::Recognizer>> {
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    {
        let missing: Vec<&str> = speech_instructions()
            .into_iter()
            .filter(|(_, has)| !has)
            .map(|(name, _)| name)
            .collect();
        if !missing.is_empty() {
            tracing::warn!(?missing, "this processor cannot run on-device speech recognition");
            return None;
        }
    }
    jf_speech::recognizer()
}

impl JellyfeshCore {
    /// Starts the core and the thread that forwards its events to the listener, with the app's
    /// secret store if it passed one; `after_shutdown` runs once the core has shut down.
    pub(crate) fn start(
        config: CoreConfig,
        secrets: Option<Arc<dyn SecretStore>>,
        after_shutdown: Option<AfterShutdown>,
    ) -> Result<Self, CoreFfiError> {
        let mut config = jf::Config::from(config);
        // whisper.cpp where this library was built with it (AI Lyrics on this device).
        config.speech = on_device_speech();
        config.computer = Some(crate::device::computer());
        if let Some(store) = secrets {
            config.sources.secrets = Some(Arc::new(Foreign(store)));
        }
        let core = jf::Core::start(config)?;
        let events = core.subscribe();
        let pump = Arc::new(EventPump::default());
        let handle = thread::Builder::new().name("jf-ffi-events".into()).spawn({
            let pump = pump.clone();
            move || {
                for event in events {
                    pump.deliver(event);
                }
            }
        })?;
        let _ = pump.thread.set(handle.thread().id());
        Ok(JellyfeshCore {
            state: RwLock::new(State::Running(Box::new(core))),
            pump,
            pump_thread: Mutex::new(Some(handle)),
            after_shutdown: Mutex::new(after_shutdown.into_iter().collect()),
        })
    }

    /// Runs `after` once the core has shut down, or now if it has.
    pub(crate) fn when_shut_down(&self, after: AfterShutdown) {
        let state = read(&self.state);
        match &*state {
            State::Running(_) => lock(&self.after_shutdown).push(after),
            State::ShutDown(_) => {
                drop(state);
                after();
            }
        }
    }

    /// Runs a query against the running core and converts its result.
    fn query<T: Conv<U>, U>(
        &self,
        run: impl FnOnce(&jf::Core) -> Result<T, jf::CoreError>,
    ) -> Result<U, CoreFfiError> {
        match &*read(&self.state) {
            State::Running(core) => Ok(run(core)?.conv()),
            State::ShutDown(_) => Err(CoreFfiError::ShutDown),
        }
    }
}

impl Drop for JellyfeshCore {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Forwards the core's events to the current listener, on the core's event thread.
#[derive(Default)]
pub(crate) struct EventPump {
    listener: Mutex<Option<Arc<dyn CoreListener>>>,
    /// Held while the listener runs, so replacing the listener can wait for a call in progress.
    delivering: Mutex<()>,
    /// The thread that delivers, which must never wait for itself.
    thread: OnceLock<ThreadId>,
}

impl EventPump {
    pub(crate) fn set(&self, listener: Option<Arc<dyn CoreListener>>) {
        let old = std::mem::replace(&mut *lock(&self.listener), listener);
        if self.thread.get() != Some(&thread::current().id()) {
            // A delivery in progress may still be using the old listener: wait for it.
            drop(lock(&self.delivering));
        }
        drop(old);
    }

    fn deliver(&self, event: jf::Event) {
        let _delivering = lock(&self.delivering);
        let Some(listener) = lock(&self.listener).clone() else {
            return;
        };
        let event = Event::from(event);
        // A panic must not end the pump: later events would never arrive.
        if catch_unwind(AssertUnwindSafe(|| listener.on_event(event))).is_err() {
            tracing::error!("the core listener panicked; one event was not delivered");
        }
    }
}

// ---- free functions -----------------------------------------------------------------------------

/// Audio output devices, for a device picker.
#[uniffi::export]
pub fn output_devices() -> Result<Vec<DeviceInfo>, CoreFfiError> {
    Ok(jf::output_devices()?.conv())
}

/// Whether `address` is one the Proxy setting can use (`http://…`, `https://…`, `socks5://…`, or a
/// server and its port alone), for the settings page to say so while it is typed.
#[uniffi::export]
pub fn proxy_address_ok(address: String) -> bool {
    jf::proxy_address_ok(&address)
}

/// The extensions of the audio files Jellyfesh plays and its library scans, lowercase without
/// the dot (`mp3`, `flac`, …): what file pickers and drag and drop accept.
#[uniffi::export]
pub fn audio_extensions() -> Vec<String> {
    jf::audio_extensions()
}

/// The equalizer presets, in the order every app lists them. Applying one sets `Settings.eq`.
#[uniffi::export]
pub fn eq_presets() -> Vec<EqPreset> {
    jf::eq_presets().conv()
}

/// Nanoseconds on the monotonic clock that playback anchors are stamped with. Read it for
/// `DisplayClock` (it is the same clock in the same process).
#[uniffi::export]
pub fn monotonic_now_ns() -> u64 {
    jf::monotonic_now_ns()
}

/// The platform's default folder for the library and session databases (`JF_DATA_DIR`
/// overrides it). Apps usually pass their own container's folder instead.
#[uniffi::export]
pub fn default_data_dir() -> Option<String> {
    jf::paths::default_data_dir().conv()
}

/// The platform's default cache folder (`JF_CACHE_DIR` overrides it).
#[uniffi::export]
pub fn default_cache_dir() -> Option<String> {
    jf::paths::default_cache_dir().conv()
}

/// What the one-line lyrics bar (and Desktop Lyrics) shows at `t_ms`: the line, the next
/// line and each word's progress (ADR-0022 §6). Apps that draw every frame port it instead
/// (`tests/contract/lyrics-bar.json`).
#[uniffi::export]
pub fn lyrics_bar(timeline: LyricTimeline, t_ms: u32) -> LyricsBar {
    jf::lyrics_bar(&timeline.into(), t_ms).into()
}

/// Whether a server address (a URL such as `http://192.168.1.20:4533`, or a host with an
/// optional port) is on the local network by Android's definition: private IPv4 (10/8,
/// 172.16/12, 192.168/16), shared 100.64/10, link-local 169.254/16 and fe80::/10, unique local
/// fc00::/7, multicast and broadcast, and `.local` names. Loopback is not; other host names count
/// as not local (they would need a lookup). Android apps targeting SDK 37 ask for
/// ACCESS_LOCAL_NETWORK before connecting to such a server (Add a Source checks the address typed
/// with it; `PluginSummary.local_network` says it for saved sources).
#[uniffi::export]
pub fn address_is_local(address: String) -> bool {
    jf::address_is_local(&address)
}

/// What a download's file would be called with `template` (Settings › Downloads › File Names,
/// the live preview): "Album Artist/Album/01 Title.flac".
#[uniffi::export]
pub fn download_preview(template: String) -> String {
    jf::download_preview(&template)
}

/// File Names as the name picker shows it (ADR-0034 §1): `template`'s parts, what is wrong with
/// it, whether it can be saved, and the live preview.
#[uniffi::export]
pub fn download_template(template: String) -> DownloadTemplate {
    jf::download_template(&template).into()
}

/// `template` with one part added, removed or moved (the name picker's buttons); show the result
/// with `download_template` and save it only when it is valid.
#[uniffi::export]
pub fn edit_download_template(template: String, edit: TemplateEdit) -> String {
    jf::edit_download_template(&template, &edit.into())
}

/// The mini player's window while the person drags its edge (ADR-0049): `window` at `width` ×
/// `height`, or the nearest size its layout can have, with every part of it. When they let go,
/// save its size as `MiniPlayerSize::Custom`.
#[uniffi::export]
pub fn mini_window_sized(window: MiniWindow, width: f32, height: f32) -> MiniWindow {
    jf::MiniWindow::from(window).sized(width, height).into()
}

/// Hide at the Screen's Edge (ADR-0049): where a mini player dropped at `window` shows, hides and
/// leaves its tab, or none when it is clear of every edge it can hide at: the left, right or top
/// one of its display, where the desktop has nothing of its own and no other display continues.
/// Pass every display, in one space of logical pixels with y downwards. Ask again when the
/// window was moved, was resized or the displays changed.
#[uniffi::export]
pub fn mini_window_dock(window: WindowRect, screens: Vec<WindowScreen>) -> Option<WindowDock> {
    let screens: Vec<jf::WindowScreen> = screens.conv();
    jf::dock_window(window.into(), &screens).conv()
}

/// Where a mini player of this size opens the first time: the top corner at the end of the
/// screen, clear of its edges.
#[uniffi::export]
pub fn mini_window_first_place(width: f32, height: f32, screen: WindowScreen) -> WindowRect {
    jf::first_window_place(width, height, &screen.into()).into()
}

/// The mini player at `window` with a new size (another layout or size): the sides nearest to
/// the screen's stay where they are, so it grows into the screen, and all of it is on the screen.
#[uniffi::export]
pub fn mini_window_resized(
    window: WindowRect,
    width: f32,
    height: f32,
    screens: Vec<WindowScreen>,
) -> WindowRect {
    let screens: Vec<jf::WindowScreen> = screens.conv();
    jf::resized_window(window.into(), width, height, &screens).into()
}

/// The version of this library (`jf-ffi`, released with the core).
#[uniffi::export]
pub fn library_version() -> String {
    env!("CARGO_PKG_VERSION").to_owned()
}

fn lock<T: ?Sized>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn read<T>(lock: &RwLock<T>) -> RwLockReadGuard<'_, T> {
    lock.read().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn on_device_speech_needs_the_instructions_whisper_was_built_for() {
        #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
        let capable = speech_instructions().iter().all(|(_, has)| *has);
        #[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
        let capable = true;
        assert_eq!(
            on_device_speech().is_some(),
            capable && jf_speech::recognizer().is_some()
        );
    }
}
