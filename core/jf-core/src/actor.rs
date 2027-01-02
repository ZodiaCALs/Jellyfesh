//! The core actor: one thread owns all state and applies commands in order.
//!
//! Helpers run on their own threads so the actor never blocks on slow I/O:
//! the library worker (the single SQLite writer: roots and scans), the
//! media worker (lyrics files and tags, artwork, backdrop bakes; for source
//! tracks, lyrics and artwork through their plugin) and the helpers of the
//! online sources ([`crate::sources`]: plugin calls, stream URLs, logins).
//! All of them park on a channel when idle, so an idle core uses no CPU and
//! no timers tick.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex, RwLock, RwLockReadGuard, RwLockWriteGuard};
use std::thread;
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, Sender, after, never, select, unbounded};
use jf_engine::{
    Engine, EngineConfig, EngineEvent, EqSettings, HttpSource, MediaSource, OutputKind, PlayItem,
    PlaybackAnchor, ReplayGainInfo, ReplayGainMode, TrackInfo, monotonic_now_ns,
};
use jf_library::{Library, LibraryWatcher, ScanProgress, ScanReport};
use jf_plugin_host::patience::Patience;
use jf_plugin_host::{ImageRef, Item};
use jf_session::{Advance, PlaybackState, Queue, QueueItem, SessionStore, SourceTrack, TrackRef};

use crate::CoreError;
use crate::remote::{self, Op};
use crate::sources::{
    self, Answer, Bundled, Ctx, Done, Left, Loading, Rest, SearchJob, Sources, SourcesMsg, Then,
};
use crate::types::{
    ArtworkRef, Collection, Command, CommandId, Config, DevicesSnapshot, DownloadsPaused, DownloadsSnapshot,
    Event, ExternalPlayer, HueSource, LyricsSnapshot, LyricsSource, NowPlaying, PlaybackSnapshot,
    QualityNote, QueueSnapshot, RemoteAction, ScanStatus, SearchScope, SearchUpdate, Settings, Snapshot,
    SourceLibrary, SourceLibrarySnapshot, SourcesSnapshot, Status, StreamingQuality, ThemeSnapshot,
    UP_NEXT_WINDOW,
};
use crate::{items, lyrics, theme};

mod radio;
mod trial;

/// Queue changes are written at most this often.
const SAVE_DEBOUNCE: Duration = Duration::from_secs(1);
/// Previous restarts the current track after this much of it has played.
const RESTART_THRESHOLD_MS: i64 = 3_000;
/// Scan progress events are sent at most this often.
const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);
/// While playing, the position is saved this often so a killed process
/// resumes close to where it was. No timer runs while paused or stopped.
const POSITION_SAVE_INTERVAL: Duration = Duration::from_secs(10);
/// A play stopped early counts once this much of the track has played (or
/// half of a shorter track).
const PLAY_COUNTS_AFTER_MS: u64 = 4 * 60 * 1_000;
/// Watched folders are scanned once they have been quiet this long.
const WATCH_DEBOUNCE: Duration = Duration::from_secs(2);
/// The settings key of the bundled plugins the person uninstalled.
const DECLINED_BUNDLED_KEY: &str = "uninstalled_bundled_plugins";
/// The settings key where a beta kept a Jellyfesh Pro licence key: forgotten
/// at start, since the apps take codes (ADR-0032).
const LICENCE_KEY: &str = "pro_licence_key";
/// The plugins' own quality settings were carried over (ADR-0026 §2).
const QUALITY_CARRIED_KEY: &str = "quality_carried_over";
/// Set once the lyrics' weight and colour that Customize had before v0.2.0
/// were looked for (ADR-0059 §2).
const LYRICS_CARRIED_KEY: &str = "lyrics_look_carried_over";
/// How long the appearance plugin may take to give its look.
const LOOK_WAIT: Duration = Duration::from_secs(25);
/// Longest the core waits at shutdown for installs, uninstalls and logouts in flight (a logout
/// may take 45 s when the service is slow to revoke its tokens).
const JOB_DRAIN: Duration = Duration::from_secs(60);

pub(crate) enum Msg {
    Command(CommandId, Command),
    Library(LibraryMsg),
    Media(MediaMsg),
    Sources(SourcesMsg),
    /// What the app's store says about Jellyfesh Pro.
    StoreEntitlement(crate::types::StoreEntitlement),
    /// AI Lyrics helpers: plans, job stages and ends, model downloads.
    AiLyrics(crate::ai_lyrics::AiMsg),
    /// AI Sorting's helpers (ADR-0030).
    Sorting(crate::ai_sorting::SortMsg),
    /// The appearance plugin's look, for the request `generation`.
    Look {
        generation: u64,
        plugin: String,
        result: Result<jf_plugin_host::Look, String>,
    },
    /// A source picture is ready, or cannot be had.
    Artwork(crate::types::ArtworkReady),
    /// A download's thread (ADR-0025).
    Download(crate::downloads::DownloadMsg),
    /// A CSV import's thread (ADR-0031 §1).
    PlaylistImport(crate::playlist_import::ImportMsg),
    /// For You's helper threads (ADR-0031 §2).
    ForYou(crate::for_you::ForYouMsg),
    /// The Pro code list, as the code thread read it (ADR-0032).
    ProCode(crate::pro::CodeRead),
    /// A Radio refill's answers (ADR-0035).
    Radio(crate::radio::RadioMsg),
    Shutdown,
}

pub(crate) enum LibraryJob {
    /// Adds a folder and scans it.
    AddRoot(CommandId, PathBuf),
    RemoveRoot(CommandId, PathBuf),
    /// Checks every folder.
    Scan(CommandId),
    /// Scans paths the folder watcher reported.
    ScanPaths(Vec<PathBuf>),
    /// Turns folder watching on or off.
    Watch(bool),
    Shutdown,
}

pub(crate) enum LibraryMsg {
    ScanStarted,
    Progress(ScanProgress),
    ScanFinished(Result<ScanReport, String>),
    Failed(CommandId, String),
    /// The worker is done with the library, and changed it or not.
    Done {
        changed: bool,
    },
}

/// The play in progress, recorded in the play statistics when it ends.
struct PlayRecord {
    track: TrackRef,
    /// When it started, in milliseconds since the Unix epoch.
    started_ms: i64,
    duration_ms: Option<u64>,
}

/// Lyrics and theme to find for the track that started.
enum MediaJob {
    /// A file: sidecar or embedded lyrics, artwork from the library, the
    /// tags or the folder.
    Local {
        uid: u64,
        audio: PathBuf,
        library_id: Option<i64>,
        artwork: Option<PathBuf>,
        /// Where the song ends, for its lyrics' last pause.
        end_ms: Option<u32>,
    },
    /// A source track: lyrics and artwork through its plugin.
    Source {
        uid: u64,
        plugin: String,
        item: Box<Item>,
        /// The picture it was listed with, when the plugin has no `artwork`.
        listed: Option<ImageRef>,
        /// Now Playing's picture URL, which the fetched picture is kept under.
        artwork_url: Option<String>,
        end_ms: Option<u32>,
    },
}

impl MediaJob {
    fn uid(&self) -> u64 {
        match self {
            MediaJob::Local { uid, .. } | MediaJob::Source { uid, .. } => *uid,
        }
    }
}

pub(crate) enum MediaMsg {
    Lyrics(Box<LyricsSnapshot>),
    Theme(Box<ThemeSnapshot>),
    /// A source track's picture, fetched through its plugin and kept as a file.
    NowPlayingArtwork {
        uid: u64,
        path: PathBuf,
    },
}

/// State shared with [`crate::Core`] handles on other threads.
pub(crate) struct Shared {
    pub(crate) snapshot: RwLock<Snapshot>,
    pub(crate) subscribers: Mutex<Vec<Sender<Event>>>,
    pub(crate) queue: RwLock<Queue>,
    /// The remote session whose updates the `Remote` slice takes (0: none).
    pub(crate) remote_session: AtomicU64,
    /// Players the app registered, by source id.
    pub(crate) external: RwLock<HashMap<String, External>>,
    /// The plugin host, for queries the actor need not answer.
    pub(crate) host: RwLock<Option<jf_plugin_host::PluginHost>>,
    /// Source pictures fetched through the core (set once at start).
    pub(crate) artwork: std::sync::OnceLock<crate::artwork::Artwork>,
    /// The device each remote source last played on in this run (the next
    /// session plays there when no device is active).
    pub(crate) remote_devices: Mutex<HashMap<String, String>>,
    /// This core's finished downloads: their songs play the files, and rows
    /// show the Downloaded mark.
    pub(crate) finished: crate::downloads::Finished,
    /// When each part of the library last changed, as last published.
    pub(crate) library_revisions: Mutex<jf_library::LibraryRevisions>,
}

/// A player the app registered, with the name its source shows.
pub(crate) type External = (String, Arc<dyn ExternalPlayer>);

pub(crate) struct Actor {
    config: Config,
    shared: Arc<Shared>,
    library: Library,
    store: Option<SessionStore>,
    engine: Option<Engine>,
    engine_events: Receiver<EngineEvent>,
    status: Status,
    anchor: PlaybackAnchor,
    volume: f32,
    eq: EqSettings,
    rg_mode: ReplayGainMode,
    preamp_db: f32,
    /// The entry the engine was asked to start and has not reported yet.
    /// Engine events from before that request are stale while it is set.
    awaiting_start: Option<u64>,
    /// The entry handed to the engine for gapless continuation.
    armed_next: Option<u64>,
    /// Restore point from the saved session, used by the first start.
    resume_at: Option<(u64, u64)>,
    /// Consecutive entries that failed to start; stops a queue of
    /// unplayable files from looping forever.
    failures: usize,
    media_uid: Option<u64>,
    /// The song's lyrics as they were found, without estimated words.
    lyrics_found: Option<Arc<LyricsSnapshot>>,
    playback_version: u64,
    queue_version: u64,
    save_due: Option<Instant>,
    position_save_due: Option<Instant>,
    library_jobs: Sender<LibraryJob>,
    media_jobs: Sender<MediaJob>,
    /// Preferences; the source of truth for eq, ReplayGain and the rest.
    settings: Settings,
    muted: bool,
    devices_version: u64,
    /// The newest library revision published.
    library_revision: u64,
    play: Option<PlayRecord>,
    /// The current track's theme as its artwork gives it, before the hue
    /// setting applies (see `publish_theme`).
    artwork_theme: Option<Arc<ThemeSnapshot>>,
    /// Online sources: the plugin host and its helpers.
    sources: Sources,
    /// The entry being started whose stream URL is still being resolved;
    /// the engine gets it once the URL is there.
    pending_start: Option<u64>,
    /// The entry the core announced as buffering while its stream URL was
    /// resolved; cleared when it starts (or something else plays).
    buffering_uid: Option<u64>,
    /// The remote session, while Jellyfesh controls a service's player.
    remote: Option<remote::Session>,
    /// Jellyfesh Pro: where it comes from (ADR-0021).
    pro: crate::pro::Pro,
    /// The Proxy setting's password, and the setting in force.
    proxy: crate::proxy::Proxy,
    /// The appearance plugin the `Look` slice comes from.
    look: LookState,
    /// AI Lyrics: jobs, consents and speech models (ADR-0019).
    ai: crate::ai_lyrics::AiLyrics,
    sorting: crate::ai_sorting::AiSorting,
    /// The update thread (it publishes the `Update` slice itself).
    update: Option<Sender<crate::update::UpdateMsg>>,
    /// The queue entry automatic AI Lyrics last considered.
    auto_lyrics: Option<u64>,
    /// For helper threads the actor starts (the look).
    tx: Sender<Msg>,
    /// The network as the app last reported it (`SetNetworkState`).
    network: Network,
    /// Versions of the v0.0.8 slices.
    source_library_version: u64,
    /// The sources' likes and playlists (ADR-0024 §2), kept on disk.
    source_lists: crate::source_library::Lists,
    /// The sources the `SourceLibrary` slice last covered.
    library_sources: Vec<String>,
    /// Downloads (ADR-0025), kept on disk.
    downloads: crate::downloads::Downloads,
    /// CSV imports running (ADR-0031 §1).
    imports: crate::playlist_import::Imports,
    /// For You (ADR-0031 §2), kept on disk.
    for_you: crate::for_you::ForYou,
    /// The folders downloads went to (the downloads folder, and folders
    /// the Download sheet chose) that were made library roots in this run.
    downloads_roots: Vec<PathBuf>,
    downloads_version: u64,
    /// A source collection whose first pages play while the rest arrives.
    growing: Option<Growing>,
    /// The playing source song reopened at a new streaming level: its start
    /// is the same listen going on.
    reopening: Option<u64>,
    /// Radio (ADR-0035): the station while it is on.
    radio: crate::radio::Radio,
    /// Refreshes waiting for parts the actor hears about (ADR-0044).
    refreshes: Vec<PendingRefresh>,
    /// A source's list on its way to replace the queue (a Shuffle's whole
    /// list, ADR-0044; the first page of another): its request, and what
    /// stops it.
    gathering: Option<(CommandId, Loading)>,
    /// Lists on their way for something else (Play Last, a download, a
    /// playlist, AI Sorting), by request.
    collecting: HashMap<CommandId, Loading>,
    /// Looks being tried (ADR-0046), never saved.
    trial: Option<crate::trial::Trial>,
    trial_version: u64,
    /// The appearance plugin's look for tried settings, while it is asked.
    trial_look: trial::TrialLook,
}

/// A source's list whose first songs play while the rest of it comes.
#[derive(Debug)]
struct Growing {
    request: CommandId,
    /// Its queue entries so far. It stops growing once none of them is
    /// queued (the queue was replaced).
    uids: Vec<u64>,
    loading: Loading,
    /// What is left, while its source does not answer (ADR-0053): it is asked
    /// for with the next song, or when the person says so.
    left: Option<Left>,
    /// The person said so before `left` was known: while the list was asked
    /// for quietly, or as it was given up.
    asked: bool,
}

/// A page's Refresh waiting for parts the actor hears about (ADR-0044):
/// For You's shelves, the sources' lists.
#[derive(Debug)]
struct PendingRefresh {
    request: CommandId,
    /// For You is loading for it.
    for_you: bool,
    /// The sources whose lists are loading for it.
    lists: Vec<String>,
}

/// The network the platform reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Network {
    online: bool,
    metered: bool,
}

/// What the `Look` slice is made from.
#[derive(Debug, Default)]
struct LookState {
    version: u64,
    /// The appearance plugin and its version, while Pro is active.
    plugin: Option<(String, String)>,
    generation: u64,
    /// The plugin's last look and its id, published with the settings' glass
    /// style and backdrop again when those change.
    last: Option<(jf_plugin_host::Look, String)>,
    /// What the host read from the plugin's settings itself: the font
    /// (ADR-0039) and the shortcut keys (ADR-0052).
    choices: crate::look::PluginChoices,
}

impl Shared {
    pub(crate) fn new(queue: Queue) -> Self {
        Shared {
            snapshot: RwLock::new(Snapshot {
                playback: PlaybackSnapshot {
                    version: 0,
                    status: Status::Stopped,
                    anchor: stopped_anchor(0),
                    volume: 1.0,
                    eq: EqSettings::flat(),
                    replaygain_mode: ReplayGainMode::Off,
                    preamp_db: 0.0,
                },
                queue: QueueSnapshot {
                    version: 0,
                    len: 0,
                    position: None,
                    current: None,
                    shuffle: false,
                    repeat: jf_session::RepeatMode::Off,
                    up_next: Vec::new(),
                },
                now_playing: None,
                lyrics: None,
                theme: None,
                library_revision: 0,
                scanning: false,
                settings: Arc::new(Settings::default()),
                devices: Arc::new(DevicesSnapshot {
                    version: 0,
                    devices: Vec::new(),
                    selected: None,
                }),
                sources: Arc::new(SourcesSnapshot {
                    version: 0,
                    plugins: Vec::new(),
                    presets: Vec::new(),
                    allow_community: false,
                    community_warning: false,
                    secret_storage: Default::default(),
                    unavailable: None,
                    can_install_plugins: true,
                    community_plugins_url: None,
                }),
                remote: Arc::new(remote::ended(0, None)),
                muted: false,
                ai_lyrics: Arc::new(crate::types::AiLyricsSnapshot {
                    version: 0,
                    available: false,
                    plugin: None,
                    plan: None,
                    need: crate::types::AiLyricsNeed::Unavailable {
                        reason: "no AI Lyrics plugin is installed".into(),
                    },
                    jobs: Vec::new(),
                    models: Vec::new(),
                    consents: Vec::new(),
                }),
                ai_sorting: Arc::new(crate::types::AiSortingSnapshot {
                    version: 0,
                    available: false,
                    plugin: None,
                    engine: None,
                    facets: Vec::new(),
                    models: Vec::new(),
                    grouping: None,
                }),
                look: Arc::new(crate::types::LookSnapshot::defaults(0)),
                pro: Arc::new(crate::types::ProSnapshot {
                    version: 0,
                    active: false,
                    source: crate::types::ProSource::None,
                    preview: false,
                    stores: Vec::new(),
                    codes: true,
                    code: None,
                    entering: false,
                    code_error: None,
                    devices_in_use: None,
                    signs_in: false,
                    sign_in: None,
                    accounts: false,
                    account: None,
                    account_task: None,
                    account_error: None,
                    account_wait_ms: None,
                    account_devices: None,
                    sign_up: None,
                }),
                update: Arc::new(crate::types::UpdateSnapshot {
                    version: 0,
                    supported: false,
                    checking: false,
                    available: None,
                    last_checked_ms: None,
                    auto: false,
                    error: None,
                }),
                source_library: Arc::new(SourceLibrarySnapshot {
                    version: 0,
                    sources: Vec::new(),
                }),
                downloads: Arc::new(DownloadsSnapshot {
                    version: 0,
                    folder: PathBuf::new(),
                    items: Vec::new(),
                    bytes_used: 0,
                    paused: None,
                }),
                radio: Arc::default(),
                trial: Arc::default(),
            }),
            subscribers: Mutex::new(Vec::new()),
            queue: RwLock::new(queue),
            remote_session: AtomicU64::new(0),
            external: RwLock::new(HashMap::new()),
            host: RwLock::new(None),
            artwork: std::sync::OnceLock::new(),
            remote_devices: Mutex::new(HashMap::new()),
            finished: crate::downloads::Finished::default(),
            library_revisions: Mutex::default(),
        }
    }

    /// The plugin host, when sources run.
    pub(crate) fn host(&self) -> Option<jf_plugin_host::PluginHost> {
        self.host.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// A cached source picture, or `None` while it is fetched (see
    /// [`crate::Core::source_artwork`]).
    pub(crate) fn source_artwork(&self, url: &str, size_px: u32) -> Option<PathBuf> {
        self.artwork.get()?.get(url, size_px)
    }

    /// See [`crate::Core::forget_source_artwork`].
    pub(crate) fn forget_source_artwork(&self, url: &str, size_px: u32) -> bool {
        self.artwork
            .get()
            .is_some_and(|artwork| artwork.forget(url, size_px))
    }

    pub(crate) fn read_queue(&self) -> RwLockReadGuard<'_, Queue> {
        self.queue.read().unwrap_or_else(|e| e.into_inner())
    }

    fn write_queue(&self) -> RwLockWriteGuard<'_, Queue> {
        self.queue.write().unwrap_or_else(|e| e.into_inner())
    }

    pub(crate) fn snapshot(&self) -> Snapshot {
        self.snapshot.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub(crate) fn update(&self, f: impl FnOnce(&mut Snapshot)) {
        f(&mut self.snapshot.write().unwrap_or_else(|e| e.into_inner()));
    }

    pub(crate) fn emit(&self, event: Event) {
        let mut subs = self.subscribers.lock().unwrap_or_else(|e| e.into_inner());
        subs.retain(|s| s.send(event.clone()).is_ok());
    }

    /// Emits `event` if `keep` says so, deciding under the subscribers' lock
    /// so nothing emitted after a change of mind can overtake it.
    pub(crate) fn emit_if(&self, keep: impl FnOnce() -> bool, event: Event) {
        let mut subs = self.subscribers.lock().unwrap_or_else(|e| e.into_inner());
        if keep() {
            subs.retain(|s| s.send(event.clone()).is_ok());
        }
    }
}

fn stopped_anchor(generation: u64) -> PlaybackAnchor {
    PlaybackAnchor {
        track_generation: generation,
        position_us: 0,
        anchor_mono_ns: monotonic_now_ns(),
        rate: 0.0,
        duration_us: None,
    }
}

impl Actor {
    /// Opens the databases, restores the session and starts the helper
    /// threads. Returns the actor and the shared state for `Core`.
    pub(crate) fn new(config: Config, tx: Sender<Msg>) -> Result<(Actor, Arc<Shared>), CoreError> {
        let db = config.data_dir.join("library.sqlite");
        let library = Library::open(&db, &config.cache_dir)?;
        let mut store = if config.persist_session || config.restore_session {
            Some(SessionStore::open(&config.data_dir.join("session.sqlite"))?)
        } else {
            None
        };

        let mut queue = Queue::new();
        let mut resume_at = None;
        let mut volume = 1.0_f32;
        let mut eq = EqSettings::flat();
        let mut rg = (ReplayGainMode::Off, 0.0_f32);
        let mut settings: Option<Settings> = None;
        let mut declined_bundled = std::collections::BTreeSet::new();
        if config.restore_session
            && let Some(store) = &mut store
        {
            match store.load_queue() {
                Ok(Some(q)) => queue = q,
                Ok(None) => {}
                Err(e) => tracing::warn!("could not restore the queue: {e}"),
            }
            if let Ok(Some(pb)) = store.load_playback() {
                resume_at = pb.uid.map(|u| (u, pb.position_ms));
            }
            if let Ok(Some(v)) = store.setting::<f32>("volume") {
                volume = v.clamp(0.0, 1.0);
            }
            if let Ok(Some(e)) = store.setting::<EqSettings>("eq") {
                eq = e;
            }
            if let Ok(Some(r)) = store.setting::<(ReplayGainMode, f32)>("replaygain") {
                rg = r;
            }
            match store.setting::<Settings>("settings") {
                Ok(found) => {
                    settings = found.map(|mut s| {
                        // Saved before the Now Playing Background (ADR-0029 §6).
                        if s.now_playing_background == crate::types::NowPlayingBackground::Artwork {
                            s.backdrop_in_step(None);
                        }
                        s.downloads = s.downloads.normalized();
                        s.lyrics_in_range();
                        s
                    })
                }
                Err(e) => tracing::warn!("could not restore settings: {e}"),
            }
            match store.setting(DECLINED_BUNDLED_KEY) {
                Ok(found) => declined_bundled = found.unwrap_or_default(),
                Err(e) => tracing::warn!("could not restore the uninstalled bundled plugins: {e}"),
            }
        }
        // Settings from before v0.0.3 lived under separate keys.
        let mut settings = settings.unwrap_or_else(|| Settings {
            eq: eq.clone(),
            replaygain_mode: rg.0,
            preamp_db: rg.1,
            ..Settings::default()
        });
        // Allow Unofficial Plugins stays on only once its warning was accepted,
        // and never in a store build (ADR-0033, ADR-0021 §4). A switch an
        // earlier version left on waits for the one warning; it is saved off.
        let allow = sources::restored_switch(&config, settings.allow_community_plugins);
        if allow != settings.allow_community_plugins {
            settings.allow_community_plugins = allow;
            if config.persist_session
                && let Some(store) = &store
                && let Err(e) = store.set_setting("settings", &settings)
            {
                tracing::warn!("could not save Allow Unofficial Plugins off: {e}");
            }
        }
        // ADR-0026 §2: the plugins' own quality settings went in v0.0.8. Once,
        // the level they agreed on becomes the app's, read before the bundled
        // plugins' new versions drop them from their stored settings.
        if config.restore_session
            && config.persist_session
            && let Some(store) = &store
            && !store
                .setting::<bool>(QUALITY_CARRIED_KEY)
                .ok()
                .flatten()
                .unwrap_or(false)
        {
            if settings.streaming_quality == StreamingQuality::Auto
                && let Some(level) = crate::quality::carried_over(&config.data_dir.join("plugins"))
            {
                tracing::info!(?level, "the plugins' streaming quality is now the app's");
                settings.streaming_quality = level;
                if let Err(e) = store.set_setting("settings", &settings) {
                    tracing::warn!("could not save the carried-over streaming quality: {e}");
                }
            }
            if let Err(e) = store.set_setting(QUALITY_CARRIED_KEY, &true) {
                tracing::warn!("could not note the carried-over streaming quality: {e}");
            }
        }
        // ADR-0059 §2: the lyrics' weight and colour were Customize's until v0.2.0.
        // Once, what it had becomes the app's, before its new version drops it.
        if config.restore_session
            && config.persist_session
            && let Some(store) = &store
            && !store
                .setting::<bool>(LYRICS_CARRIED_KEY)
                .ok()
                .flatten()
                .unwrap_or(false)
        {
            let (weight, colour) = crate::look::carried_over(&config.data_dir.join("plugins"));
            if weight.is_some() || colour.is_some() {
                settings.lyrics_weight = settings.lyrics_weight.or(weight);
                settings.lyrics_colour = settings.lyrics_colour.or(colour);
                if let Err(e) = store.set_setting("settings", &settings) {
                    tracing::warn!("could not save the lyrics' look from Customize: {e}");
                }
            }
            if let Err(e) = store.set_setting(LYRICS_CARRIED_KEY, &true) {
                tracing::warn!("could not note the lyrics' look from Customize: {e}");
            }
        }
        let (eq, rg) = (
            settings.eq.clone(),
            (settings.replaygain_mode, settings.preamp_db),
        );

        let shared = Arc::new(Shared::new(queue));
        let library_jobs = spawn_library_worker(
            db.clone(),
            config.cache_dir.clone(),
            config.watch_folders && settings.watch_folders,
            tx.clone(),
        )?;
        let mut sources = Sources::new(&config, settings.allow_community_plugins, &shared, &tx);
        // Before anything below fetches: the first request goes the right way.
        let proxy = crate::proxy::Proxy::start(&mut settings.proxy, sources.secret_store());
        sources.install_bundled(config.bundled_plugins.clone(), declined_bundled);
        *shared.host.write().unwrap_or_else(|e| e.into_inner()) = sources.ctx().map(|ctx| ctx.host.clone());

        // Jellyfesh Pro: what was kept about a code; its launch check starts once the actor
        // runs. A licence key a beta kept is forgotten (ADR-0032 §1).
        if config.persist_session
            && let Some(store) = &store
            && store.setting::<String>(LICENCE_KEY).ok().flatten().is_some()
            && let Err(e) = store.remove_setting(LICENCE_KEY)
        {
            tracing::warn!("could not forget the old licence key: {e}");
        }
        let code_jobs = crate::pro::spawn(
            config.pro.codes_url.clone(),
            config.pro.keys.clone(),
            crate::pro::described(&config.device),
            sources.secrets(),
            tx.clone(),
        )
        .map_err(|e| tracing::warn!("could not start the Pro code check: {e}"))
        .ok();
        let pro = crate::pro::Pro::new(
            &config.pro,
            config.distribution,
            config.data_dir.join("pro-code.json"),
            config.persist_session,
            code_jobs,
        );
        if let Some(host) = shared.host() {
            host.set_pro(pro.active());
        }
        let _ = shared.artwork.set(crate::artwork::Artwork::new(
            &config.cache_dir,
            sources.ctx(),
            tx.clone(),
        ));
        let speech_store = config.speech_store.clone().unwrap_or_else(|| {
            let dir = config.data_dir.join("speech-models");
            match &config.speech_model_url {
                Some(url) => jf_speech::ModelStore::with_base_url(dir, url),
                None => jf_speech::ModelStore::new(dir),
            }
        });
        let computer = config.computer.unwrap_or_else(jf_models::Device::this);
        let ai = crate::ai_lyrics::AiLyrics::new(
            tx.clone(),
            &config.data_dir,
            speech_store,
            config.speech.clone(),
            shared.host(),
            computer,
        );
        let sorting = crate::ai_sorting::AiSorting::new(
            tx.clone(),
            &config.data_dir,
            config
                .text_store
                .clone()
                .unwrap_or_else(|| crate::ai_sorting::default_store(&config.data_dir, &config.update_url)),
            config.text_access.clone(),
            shared.host(),
            ai.made().clone(),
            computer,
        );
        let update = crate::update::spawn(
            shared.clone(),
            config.update_url.clone(),
            &config.data_dir,
            config.distribution == crate::types::Distribution::Direct,
            settings.check_for_updates,
        )
        .map_err(|e| tracing::warn!("could not start the update check: {e}"))
        .ok();
        let actor_tx = tx.clone();
        let media_jobs = spawn_media_worker(
            db,
            config.cache_dir.clone(),
            sources.ctx(),
            ai.made().clone(),
            shared.artwork.get().map(|a| a.dir().to_owned()),
            tx,
        )?;

        let source_lists = crate::source_library::Lists::new(config.data_dir.join("source-library"));
        let for_you = crate::for_you::ForYou::new(
            &config.data_dir,
            sources
                .ctx()
                .map(|ctx| crate::keep::Policies::of_host(&ctx.host))
                .unwrap_or_default(),
            unix_ms(),
        );
        let downloads = crate::downloads::Downloads::load(
            config.data_dir.join("downloads.json"),
            shared.finished.clone(),
        );
        let radio = crate::radio::Radio::new(config.radio_seed);
        let mut actor = Actor {
            config,
            shared: shared.clone(),
            library,
            store,
            engine: None,
            engine_events: never(),
            status: Status::Stopped,
            anchor: stopped_anchor(0),
            volume,
            eq,
            rg_mode: rg.0,
            preamp_db: rg.1,
            awaiting_start: None,
            armed_next: None,
            resume_at,
            failures: 0,
            media_uid: None,
            lyrics_found: None,
            playback_version: 0,
            queue_version: 0,
            save_due: None,
            position_save_due: None,
            library_jobs,
            media_jobs,
            settings,
            muted: false,
            devices_version: 0,
            library_revision: 0,
            play: None,
            artwork_theme: None,
            sources,
            pending_start: None,
            buffering_uid: None,
            remote: None,
            pro,
            proxy,
            look: LookState::default(),
            ai,
            sorting,
            update,
            auto_lyrics: None,
            tx: actor_tx,
            network: Network {
                online: true,
                metered: false,
            },
            source_library_version: 0,
            source_lists,
            library_sources: Vec::new(),
            downloads,
            imports: crate::playlist_import::Imports::default(),
            for_you,
            downloads_roots: Vec::new(),
            downloads_version: 0,
            growing: None,
            reopening: None,
            radio,
            refreshes: Vec::new(),
            gathering: None,
            collecting: HashMap::new(),
            trial: None,
            trial_version: 0,
            trial_look: trial::TrialLook::default(),
        };
        actor.sources.set_level(actor.streaming_level());
        let revisions = actor.library.revisions().unwrap_or_default();
        let revision = revisions.all;
        actor.library_revision = revision;
        *shared.library_revisions.lock().unwrap_or_else(|e| e.into_inner()) = revisions;
        // A fixed hue colours the app before anything plays.
        let idle = actor.current_theme().map(Arc::new);
        shared.update(|s| s.theme = idle);
        let settings = Arc::new(actor.settings.clone());
        shared.update(|s| {
            s.library_revision = revision;
            s.settings = settings;
        });
        actor.publish_playback();
        actor.publish_queue();
        // The launch check (ADR-0032 §3): in the background, never waited for.
        if let Some(read) = actor.pro.launch() {
            actor.on_pro_read(read);
        }
        actor.publish_pro();
        // Radio was on with the restored queue: it goes on (ADR-0035).
        if actor.config.restore_session
            && !actor.shared.read_queue().is_empty()
            && let Some(store) = &actor.store
        {
            match store.setting::<crate::radio::Kept>(crate::radio::KEPT_KEY) {
                Ok(Some(kept)) => actor.radio.restore(kept),
                Ok(None) => {}
                Err(e) => tracing::warn!("could not restore Radio: {e}"),
            }
        }
        actor.publish_sources(true);
        actor.ai.publish(&actor.shared);
        // Downloads from the last run go on.
        actor.pump_downloads();
        actor.publish_downloads();
        Ok((actor, shared))
    }

    pub(crate) fn run(mut self, rx: Receiver<Msg>) {
        self.resume_on_launch();
        // The glass style and the backdrop the settings kept, with Pro as it
        // starts (ADR-0039); the appearance plugin's look follows when it loads.
        self.republish_look();
        loop {
            let save_timer = match self.save_due {
                Some(due) => after(due.saturating_duration_since(Instant::now())),
                None => never(),
            };
            if self.status == Status::Playing && self.config.persist_session {
                self.position_save_due
                    .get_or_insert_with(|| Instant::now() + POSITION_SAVE_INTERVAL);
            } else {
                self.position_save_due = None;
            }
            let position_timer = match self.position_save_due {
                Some(due) => after(due.saturating_duration_since(Instant::now())),
                None => never(),
            };
            let pro_timer = match self.pro.next_wake() {
                Some(wait) => after(wait),
                None => never(),
            };
            let engine_events = self.engine_events.clone();
            let trial_look = self.trial_look.reply().unwrap_or_else(never);
            select! {
                recv(rx) -> msg => match msg {
                    Ok(Msg::Command(id, cmd)) => self.on_command(id, cmd),
                    Ok(Msg::Library(msg)) => self.on_library(msg),
                    Ok(Msg::Media(msg)) => self.on_media(msg),
                    Ok(Msg::Sources(msg)) => self.on_sources(msg),
                    Ok(Msg::StoreEntitlement(entitlement)) => self.on_store_entitlement(entitlement),
                    Ok(Msg::AiLyrics(msg)) => self.on_ai_lyrics(msg),
                    Ok(Msg::Sorting(msg)) => {
                        self.sorting.on_message(msg);
                        self.sources_follow_models();
                        self.sorting.publish(&self.shared);
                    }
                    Ok(Msg::Look { generation, plugin, result }) => self.on_look(generation, &plugin, result),
                    Ok(Msg::Artwork(ready)) => self.shared.emit(Event::Artwork(Arc::new(ready))),
                    Ok(Msg::Download(msg)) => self.on_download(msg),
                    Ok(Msg::PlaylistImport(msg)) => self.on_import(msg),
                    Ok(Msg::ForYou(msg)) => self.on_for_you(msg),
                    Ok(Msg::ProCode(read)) => self.on_pro_read(read),
                    Ok(Msg::Radio(msg)) => self.on_radio(msg),
                    Ok(Msg::Shutdown) | Err(_) => break,
                },
                recv(engine_events) -> ev => match ev {
                    Ok(ev) => self.on_engine(ev),
                    Err(_) => self.engine_events = never(),
                },
                recv(trial_look) -> reply => self.on_trial_look(reply),
                recv(save_timer) -> _ => self.save_queue(),
                recv(pro_timer) -> _ => {
                    let read = self.pro.wake();
                    self.pro_settled(read);
                }
                recv(position_timer) -> _ => {
                    self.position_save_due = None;
                    self.save_playback();
                }
            }
        }
        self.finish_source_jobs(&rx);
        self.shutdown();
    }

    /// Lets the installs, uninstalls and logouts in flight finish before the core stops, so a
    /// sign-out deletes the secrets even when the app quits right after it, and reports their
    /// results (a failure as `CommandFailed`, the `Sources` slice). Nothing else is applied
    /// any more. At most [`JOB_DRAIN`].
    fn finish_source_jobs(&mut self, rx: &Receiver<Msg>) {
        let deadline = Instant::now() + JOB_DRAIN;
        while self.sources.jobs_in_flight() > 0 {
            let Some(left) = deadline.checked_duration_since(Instant::now()) else {
                tracing::warn!("stopping with online source jobs still running");
                return;
            };
            match rx.recv_timeout(left) {
                Ok(Msg::Sources(msg @ SourcesMsg::Done { .. })) => self.on_sources(msg),
                Ok(_) => {}
                Err(_) => return,
            }
        }
    }

    fn shutdown(&mut self) {
        // A play cut short by quitting is not recorded: the session resumes it.
        self.play = None;
        self.save_playback();
        self.save_queue();
        if let Some(engine) = self.engine.take() {
            engine.stop();
        }
    }

    // ---- commands -----------------------------------------------------

    fn on_command(&mut self, id: CommandId, cmd: Command) {
        if let Err(e) = self.apply(id, cmd) {
            // A list it asked for is not on its way.
            self.gathering.take_if(|(request, _)| *request == id);
            self.collecting.remove(&id);
            self.shared.emit(Event::CommandFailed {
                id,
                error: e.to_string(),
            });
        }
    }

    fn apply(&mut self, id: CommandId, cmd: Command) -> Result<(), CoreError> {
        if self.remote.as_ref().is_some_and(|s| !s.is_alive()) {
            self.remote = None;
        }
        // Anything else that replaces the queue stops a Shuffle still
        // gathering its list (ADR-0044).
        if matches!(
            cmd,
            Command::PlayTracks { .. }
                | Command::PlayCollection { .. }
                | Command::ClearQueue
                | Command::StartRadio
        ) {
            self.stop_gathering();
        }
        if let Some(op) = self.remote_op(&cmd) {
            let stop = op == Op::Stop;
            if let Some(session) = &self.remote {
                session.send(op);
            }
            if stop {
                // The worker pauses the player and ends; the slice is cleared now.
                remote::end(&self.shared, self.remote.take());
            }
            return Ok(());
        }
        match cmd {
            Command::PlayTracks { tracks, start } => {
                if tracks.is_empty() {
                    return Err(CoreError::Other("nothing to play".into()));
                }
                // Something else plays: Radio ends (ADR-0035).
                self.radio_off();
                if let Some(plugin) = self.remote_plugin(&tracks, start) {
                    return self.play_remote_tracks(&plugin, &tracks, start, None);
                }
                self.refuse_remote_tracks(&tracks)?;
                self.shared.write_queue().set_items(tracks, Some(start))?;
                self.resume_at = None;
                self.failures = 0;
                self.queue_changed();
                self.start_current()?;
            }
            Command::Enqueue { tracks, play_next } => {
                self.refuse_remote_tracks(&tracks)?;
                {
                    let mut q = self.shared.write_queue();
                    if play_next {
                        q.insert_next(tracks);
                    } else {
                        q.append(tracks);
                    }
                }
                self.queue_changed();
                self.rearm();
            }
            Command::RemoveFromQueue { uid } => {
                let outcome = self.shared.write_queue().remove(uid)?;
                self.queue_changed();
                if outcome.was_current {
                    if self.is_active() && self.shared.read_queue().current().is_some() {
                        self.start_current()?;
                    } else {
                        self.stop_playback(Status::Stopped);
                    }
                } else {
                    self.rearm();
                }
                self.radio_check();
            }
            Command::MoveInQueue { uid, to } => {
                self.shared.write_queue().move_item(uid, to)?;
                self.queue_changed();
                self.rearm();
                self.radio_check();
            }
            Command::JumpTo { uid } => {
                self.shared.write_queue().jump_to(uid)?;
                self.resume_at = None;
                self.failures = 0;
                self.queue_changed();
                self.start_current()?;
            }
            Command::ClearQueue => {
                self.radio_off();
                self.shared.write_queue().clear();
                self.queue_changed();
                self.stop_playback(Status::Stopped);
            }
            Command::SetShuffle { on } => {
                self.shared.write_queue().set_shuffle(on);
                self.queue_changed();
                self.rearm();
            }
            Command::SetRepeat { mode } => {
                self.shared.write_queue().set_repeat(mode);
                self.queue_changed();
                self.rearm();
            }
            Command::Play => self.play()?,
            Command::Pause => self.pause(),
            Command::TogglePlayPause => {
                if self.status == Status::Playing {
                    self.pause();
                } else {
                    self.play()?;
                }
            }
            Command::Stop => self.stop_playback(Status::Stopped),
            Command::Next => {
                let next = self.shared.write_queue().next(Advance::Manual);
                self.queue_changed();
                self.failures = 0;
                match next {
                    Some(_) => self.start_current()?,
                    None => self.end_of_queue(),
                }
            }
            Command::Previous => {
                if self.is_active() && self.position_us() > RESTART_THRESHOLD_MS * 1_000 {
                    self.seek(0);
                } else {
                    self.shared.write_queue().previous();
                    self.queue_changed();
                    self.failures = 0;
                    if self.shared.read_queue().current().is_some() {
                        self.start_current()?;
                    }
                }
            }
            Command::Seek { position_ms } => self.seek(position_ms),
            Command::SetVolume { volume } => {
                let volume = if volume.is_finite() {
                    volume.clamp(0.0, 1.0)
                } else {
                    1.0
                };
                self.volume = volume;
                if let Some(engine) = &self.engine {
                    engine.set_volume(volume);
                }
                self.save_setting("volume", &volume);
                self.publish_playback();
            }
            Command::SetEq { eq } => {
                let settings = Settings {
                    eq,
                    ..self.settings.clone()
                };
                self.apply_settings(settings);
            }
            Command::SetReplayGain { mode, preamp_db } => {
                let preamp_db = if preamp_db.is_finite() {
                    preamp_db.clamp(-15.0, 15.0)
                } else {
                    0.0
                };
                let settings = Settings {
                    replaygain_mode: mode,
                    preamp_db,
                    ..self.settings.clone()
                };
                self.apply_settings(settings);
            }
            Command::AddRoot { path } => {
                let path = std::path::absolute(&path).unwrap_or(path);
                self.library_job(LibraryJob::AddRoot(id, path))?;
            }
            Command::RemoveRoot { path } => {
                let path = std::path::absolute(&path).unwrap_or(path);
                self.library_job(LibraryJob::RemoveRoot(id, path))?;
            }
            Command::Rescan => self.library_job(LibraryJob::Scan(id))?,
            Command::PlayCollection {
                collection:
                    Collection::Source {
                        plugin,
                        id: node,
                        item_kind,
                    },
                start,
                shuffle,
            } => {
                if self.is_remote(&plugin) {
                    let context = if self.external(&plugin).is_some() {
                        sources::bare_item(&node, crate::remote::host_kind(item_kind))
                    } else {
                        self.sources.remote_node(&plugin, &node, item_kind)?
                    };
                    // Shuffle with no song chosen starts anywhere: services start at the
                    // offset given (Spotify even with shuffle on), so the core picks one.
                    let start = if shuffle && start == 0 {
                        random_below(context.child_count.map_or(0, |n| n as usize))
                    } else {
                        start
                    };
                    let op = Op::Play {
                        context: Some(Box::new(context)),
                        tracks: Vec::new(),
                        start: u32::try_from(start).unwrap_or(u32::MAX),
                        shuffle: Some(shuffle),
                    };
                    return self.start_remote(&plugin, op);
                }
                let loading = self.start_gathering(id);
                self.sources.fetch_collection(
                    id,
                    plugin,
                    node,
                    item_kind,
                    Then::Play { start, shuffle },
                    loading,
                )?;
            }
            Command::PlayCollection {
                collection: Collection::LikedSongs { plugin },
                start,
                shuffle,
            } => {
                if self.is_remote(&plugin) {
                    return Err(self.remote_queue_refusal(&plugin));
                }
                let loading = self.start_gathering(id);
                self.sources
                    .fetch_liked_songs(id, plugin, Then::Play { start, shuffle }, loading)?;
            }
            Command::EnqueueCollection {
                collection:
                    Collection::Source {
                        plugin,
                        id: node,
                        item_kind,
                    },
                play_next,
            } => {
                if self.is_remote(&plugin) {
                    return Err(self.remote_queue_refusal(&plugin));
                }
                let loading = self.start_collecting(id);
                self.sources.fetch_collection(
                    id,
                    plugin,
                    node,
                    item_kind,
                    Then::Enqueue { play_next },
                    loading,
                )?;
            }
            Command::EnqueueCollection {
                collection: Collection::LikedSongs { plugin },
                play_next,
            } => {
                if self.is_remote(&plugin) {
                    return Err(self.remote_queue_refusal(&plugin));
                }
                let loading = self.start_collecting(id);
                self.sources
                    .fetch_liked_songs(id, plugin, Then::Enqueue { play_next }, loading)?;
            }
            Command::PlayCollection {
                collection,
                start,
                shuffle,
            } => {
                let requested_start = start;
                let (tracks, start) = self.collection_entries(&collection, start)?;
                if tracks.is_empty() {
                    return Err(CoreError::Other("nothing to play".into()));
                }
                self.radio_off();
                let start = start.min(tracks.len() - 1);
                if let Some(plugin) = self.remote_plugin(&tracks, start) {
                    return self.play_remote_tracks(&plugin, &tracks, start, Some(shuffle));
                }
                self.refuse_remote_tracks(&tracks)?;
                {
                    let mut q = self.shared.write_queue();
                    q.set_shuffle(shuffle);
                    if shuffle && requested_start == 0 {
                        // Shuffle with no song chosen: any song first.
                        q.set_items_from_any(tracks);
                    } else {
                        q.set_items(tracks, Some(start))?;
                    }
                }
                self.resume_at = None;
                self.failures = 0;
                self.queue_changed();
                self.start_current()?;
            }
            Command::EnqueueCollection {
                collection,
                play_next,
            } => {
                let tracks = self.collection_tracks(&collection)?;
                self.refuse_remote_tracks(&tracks)?;
                {
                    let mut q = self.shared.write_queue();
                    if play_next {
                        q.insert_next(tracks);
                    } else {
                        q.append(tracks);
                    }
                }
                self.queue_changed();
                self.rearm();
            }
            Command::SetSettings { settings } => {
                // While looks are tried, the copy's looks join the trial (ADR-0046).
                let settings = self.settings_beside_trial(settings);
                self.apply_settings(settings);
                self.settings_set_beside_trial();
            }
            Command::SetProxyPassword { password } => {
                let mut settings = self.settings.clone();
                self.proxy
                    .set_password(&mut settings.proxy, password.as_str().to_owned());
                let same = settings.proxy == self.settings.proxy;
                self.apply_settings(settings);
                if same {
                    // Another password for the same proxy.
                    self.network_changed();
                }
            }
            Command::SetMuted { muted } => {
                self.muted = muted;
                if let Some(engine) = &self.engine {
                    engine.set_volume(if muted { 0.0 } else { self.volume });
                }
                self.shared.update(|s| s.muted = muted);
                self.publish_playback();
            }
            Command::SetCrossfade { crossfade } => {
                let settings = Settings {
                    crossfade,
                    ..self.settings.clone()
                };
                self.apply_settings(settings);
            }
            Command::SetOutputDevice { name } => {
                let settings = Settings {
                    output_device: name,
                    ..self.settings.clone()
                };
                self.apply_settings(settings);
            }
            Command::RefreshDevices => self.refresh_devices()?,
            Command::Search { query, scope } => self.search(id, query, &scope, false)?,
            Command::CreatePlaylist { name, tracks } => {
                let playlist = self.library.create_playlist(&name)?;
                let added = if tracks.is_empty() {
                    Ok(Vec::new())
                } else {
                    let items: Vec<_> = tracks.iter().map(items::item_for).collect();
                    self.library.add_to_playlist(playlist, &items, None)
                };
                self.library_changed();
                self.shared.emit(Event::PlaylistCreated {
                    request: id,
                    id: playlist,
                });
                added?;
            }
            Command::RenamePlaylist { id: playlist, name } => {
                self.library.rename_playlist(playlist, &name)?;
                self.library_changed();
            }
            Command::DeletePlaylist { id: playlist } => {
                self.library.delete_playlist(playlist)?;
                self.library_changed();
            }
            Command::AddToPlaylist { id: playlist, tracks } => {
                let items: Vec<_> = tracks.iter().map(items::item_for).collect();
                self.library.add_to_playlist(playlist, &items, None)?;
                self.library_changed();
            }
            Command::AddCollectionToPlaylist {
                id: playlist,
                collection:
                    Collection::Source {
                        plugin,
                        id: node,
                        item_kind,
                    },
            } => {
                if self.is_remote(&plugin) {
                    return Err(self.remote_playlist_refusal(&plugin));
                }
                self.require_playlist(playlist)?;
                let loading = self.start_collecting(id);
                self.sources.fetch_collection(
                    id,
                    plugin,
                    node,
                    item_kind,
                    Then::AddToPlaylist { playlist },
                    loading,
                )?;
            }
            Command::AddCollectionToPlaylist {
                id: playlist,
                collection: Collection::LikedSongs { plugin },
            } => {
                if self.is_remote(&plugin) {
                    return Err(self.remote_playlist_refusal(&plugin));
                }
                self.require_playlist(playlist)?;
                let loading = self.start_collecting(id);
                self.sources
                    .fetch_liked_songs(id, plugin, Then::AddToPlaylist { playlist }, loading)?;
            }
            Command::AddCollectionToPlaylist {
                id: playlist,
                collection,
            } => {
                self.require_playlist(playlist)?;
                let tracks = self.collection_tracks(&collection)?;
                if tracks.is_empty() {
                    return Err(CoreError::Other("nothing to add".into()));
                }
                let items: Vec<_> = tracks.iter().map(items::item_for).collect();
                self.library.add_to_playlist(playlist, &items, None)?;
                self.library_changed();
            }
            Command::RemoveFromPlaylist {
                id: playlist,
                entries,
            } => {
                self.library.remove_from_playlist(playlist, &entries)?;
                self.library_changed();
            }
            Command::MovePlaylistEntry {
                id: playlist,
                entry,
                to,
            } => {
                self.library.move_playlist_entry(playlist, entry, to)?;
                self.library_changed();
            }
            Command::ImportPlaylist { path } if crate::playlist_import::is_csv(&path) => {
                self.import_csv(id, path)?
            }
            Command::CancelPlaylistImport { request } => self.imports.cancel(request)?,
            Command::ImportPlaylist { path } => {
                let name = items::file_title(&path);
                let playlist = self.library.import_m3u(&path, &name)?;
                self.library_changed();
                self.shared.emit(Event::PlaylistCreated {
                    request: id,
                    id: playlist,
                });
            }
            Command::SetFavorite { track, favorite } => {
                self.library.set_favorite(&items::item_for(&track), favorite)?;
                self.library_changed();
                self.publish_radio();
            }
            Command::InstallPlugin { path } => {
                let path = std::path::absolute(&path).unwrap_or(path);
                self.sources.install(id, path)?;
            }
            Command::UninstallPlugin { id: plugin } => self.sources.uninstall(id, plugin)?,
            Command::SetPluginEnabled { id: plugin, enabled } => {
                let result = self.sources.set_enabled(&plugin, enabled);
                self.publish_sources(true);
                result?;
            }
            Command::SetPluginSettings {
                id: plugin,
                settings_json,
            } => {
                self.sources.set_settings(&plugin, &settings_json)?;
                // The stored settings are out before the trial lets go of them.
                self.publish_sources(true);
                self.plugin_settings_saved(&plugin);
                self.plugin_settings_changed(&plugin);
            }
            Command::AllowCommunityPlugins => {
                // The person accepted the one warning (ADR-0033): remembered
                // for good, and the switch turns on with every community plugin.
                self.sources
                    .switch(self.settings.allow_community_plugins)
                    .accept(self.sources.store_build())
                    .map_err(|refusal| CoreError::Other(refusal.to_string()))?;
                self.sources.accept_warning()?;
                let settings = Settings {
                    allow_community_plugins: true,
                    ..self.settings.clone()
                };
                self.apply_settings(settings);
            }
            // A login is numbered by the command that starts it (`Sources::begin_login`).
            Command::BeginLogin { plugin, method } => self.sources.begin_login(id, &plugin, method, false)?,
            Command::AddAccount { plugin, method } => self.sources.begin_login(id, &plugin, method, true)?,
            Command::SwitchAccount { plugin, account } => {
                self.sources.switch_account(&plugin, &account)?;
                self.publish_sources(true);
            }
            Command::SignOutAccount { plugin, account } => self.sources.logout(id, plugin, Some(account))?,
            Command::ConnectSource {
                preset,
                address,
                method,
            } => {
                let result = self.sources.connect(id, &preset, address.as_deref(), method);
                self.publish_sources(true);
                result?;
            }
            Command::SubmitLogin { plugin, flow, fields } => {
                self.sources.submit_login(&plugin, flow, fields)?
            }
            Command::CancelLogin { plugin, flow } => self.sources.cancel_login(&plugin, flow)?,
            Command::Logout { plugin } => self.sources.logout(id, plugin, None)?,
            Command::Browse { plugin, node, page } => self.sources.browse(id, plugin, node, page)?,
            Command::Remote { action } => self.remote_action(action)?,
            Command::ResetPluginSettings { plugin } => {
                self.sources.reset_settings(&plugin)?;
                self.publish_sources(true);
                self.plugin_settings_saved(&plugin);
                self.plugin_settings_changed(&plugin);
            }
            Command::MakeLyrics { song } => {
                let song = self.lyrics_song(&song)?;
                self.ai.make(song).map_err(CoreError::Other)?;
                self.ai.publish(&self.shared);
            }
            Command::CancelLyrics { job } => {
                self.ai.cancel(job).map_err(CoreError::Other)?;
                self.ai.publish(&self.shared);
            }
            Command::DeleteMadeLyrics { song } => {
                let song = self.lyrics_song(&song)?;
                let outcome = self.ai.delete_made(&song.identity).map_err(CoreError::Other)?;
                self.made_lyrics_changed(outcome);
            }
            Command::AllowAudioUpload { plugin, origin } => {
                self.ai
                    .set_consent(&plugin, &origin, true)
                    .map_err(CoreError::Other)?;
                self.ai.publish(&self.shared);
            }
            Command::RevokeAudioUpload { plugin, origin } => {
                self.ai
                    .set_consent(&plugin, &origin, false)
                    .map_err(CoreError::Other)?;
                self.ai.publish(&self.shared);
            }
            Command::ChooseSpeechModel { id: model } => {
                self.ai.choose_model(&model).map_err(CoreError::Other)?;
                self.sources_follow_models();
                self.ai.publish(&self.shared);
            }
            Command::DownloadSpeechModel { id: model } => {
                self.ai.download(&model).map_err(CoreError::Other)?;
                self.ai.publish(&self.shared);
            }
            Command::CancelSpeechModelDownload { id: model } => {
                self.ai.cancel_download(&model).map_err(CoreError::Other)?;
                self.ai.publish(&self.shared);
            }
            Command::DeleteSpeechModel { id: model } => {
                self.ai.delete_model(&model).map_err(CoreError::Other)?;
                self.sources_follow_models();
                self.ai.publish(&self.shared);
            }
            Command::GroupSongs { collection, by } => self.group_songs(id, collection, by)?,
            Command::CancelGrouping => {
                self.sorting.cancel();
                self.sorting.publish(&self.shared);
            }
            Command::SortPlaylistByGroups { id: playlist } => self.sort_playlist_by_groups(playlist)?,
            Command::MakeGroupPlaylists { names } => self.make_group_playlists(id, names)?,
            Command::ChooseTextModel { id: model } => {
                self.sorting.choose_model(&model).map_err(CoreError::Other)?;
                self.sources_follow_models();
                self.sorting.publish(&self.shared);
            }
            Command::DownloadTextModel { id: model } => {
                self.sorting.download(&model).map_err(CoreError::Other)?;
                self.sorting.publish(&self.shared);
            }
            Command::CancelTextModelDownload { id: model } => {
                self.sorting.cancel_download(&model).map_err(CoreError::Other)?;
                self.sorting.publish(&self.shared);
            }
            Command::DeleteTextModel { id: model } => {
                self.sorting.delete_model(&model).map_err(CoreError::Other)?;
                self.sources_follow_models();
                self.sorting.publish(&self.shared);
            }
            Command::ClearSortingResults => self.sorting.clear_results().map_err(CoreError::Other)?,
            Command::EnterCode { code } => self.pro_step(|pro| pro.enter(id, &code))?,
            Command::RemoveCode => {
                self.pro.remove_code();
                self.pro_changed();
            }
            Command::CheckCode => {
                let read = self.pro.check_now().map_err(|e| CoreError::Other(e.into()))?;
                self.pro_settled(read);
            }
            Command::SignInDevice => {
                let read = self.pro.sign_in(id).map_err(CoreError::Other)?;
                self.pro_settled(read);
            }
            Command::LookForAccounts => self.pro_step(|pro| pro.look_for_accounts(id))?,
            Command::SignInAccount {
                name,
                password,
                instead_of,
            } => self.pro_step(|pro| pro.sign_in_account(id, &name, password, instead_of))?,
            Command::MakeAccount { name, password, code } => {
                self.pro_step(|pro| pro.make_account(id, &name, password, code.as_deref()))?;
            }
            Command::LeaveAccount => self.pro_step(crate::pro::Pro::leave_account)?,
            Command::ChangeAccountPassword { current, new } => {
                self.pro_step(|pro| pro.change_account_password(id, current, new))?;
            }
            Command::LoadAccountDevices => self.pro_step(|pro| pro.load_account_devices(id))?,
            Command::SignOutAccountDevices { device } => {
                self.pro_step(|pro| pro.sign_out_account_devices(id, device))?;
            }
            Command::DeleteAccount { password } => self.pro_step(|pro| pro.delete_account(id, password))?,
            Command::ForgetAccountError => {
                self.pro.forget_account_error();
                self.publish_pro();
            }
            Command::PutOffSignIn => {
                self.pro.put_off_sign_in();
                self.publish_pro();
            }
            Command::CheckForUpdates => self.check_for_updates()?,
            Command::Discover { source } => self.discover(id, source, false)?,
            Command::Details { item } => self.details(id, item)?,
            Command::Comments { item, page } => self.comments(id, item, page)?,
            Command::StartRadio => self.start_radio()?,
            Command::StopRadio => self.stop_radio(),
            Command::Refresh { page } => self.refresh(id, page)?,
            Command::CancelCollectionLoading { request } => self.cancel_loading(request),
            Command::TrySettings { settings } => self.try_settings(&settings),
            Command::TryPluginSettings {
                id: plugin,
                settings_json,
            } => self.try_plugin_settings(&plugin, &settings_json)?,
            Command::KeepTrial => self.keep_trial()?,
            Command::UndoTrial => self.undo_trial(),
            Command::SetNetworkState { online, metered } => {
                let back = online && !self.network.online;
                let changed = online != self.network.online;
                self.network = Network { online, metered };
                if changed {
                    self.radio_network(online);
                }
                // Another network may have another proxy.
                jf_net::shared().forget();
                if back {
                    self.network_changed();
                }
                // Downloads wait while the network is off (or metered, with Wi-Fi Only).
                self.downloads_follow_network();
                self.publish_downloads();
                // Auto follows the network from the next song.
                self.update_streaming_level(false);
            }
            Command::SearchMore { plugin, kind, cursor } => {
                self.sources.search_more(id, plugin, kind, cursor)?;
            }
            Command::RefreshSourceLibrary { plugin } => self.refresh_source_library(plugin.as_deref())?,
            Command::RefreshForYou { plugin } => self.refresh_for_you(plugin.as_deref())?,
            Command::SourceLibraryMore { plugin, part, cursor } => {
                self.sources.library_more(id, plugin, part, cursor)?;
            }
            Command::SavePlaylistCopy {
                plugin,
                id: playlist,
                name,
            } => {
                if name.trim().is_empty() {
                    return Err(CoreError::Library(jf_library::LibraryError::EmptyPlaylistName));
                }
                let loading = self.start_collecting(id);
                self.sources.copy_playlist(id, plugin, playlist, name, loading)?;
            }
            Command::Download { target, choices } => self.download(id, target, choices.map(|c| *c))?,
            Command::CancelDownload { id: download } => {
                self.downloads.cancel(download).map_err(CoreError::Other)?;
                self.pump_downloads();
                self.publish_downloads();
            }
            Command::RetryDownload { id: download } => {
                self.downloads.retry(download).map_err(CoreError::Other)?;
                self.pump_downloads();
                self.publish_downloads();
            }
            Command::RemoveDownload { id: download } => {
                let removed = self.downloads.remove(download).map_err(CoreError::Other)?;
                self.forget_downloads(removed.into_iter().collect());
                self.publish_downloads();
            }
            Command::RemoveAllDownloads => {
                let removed = self.downloads.remove_all();
                self.publish_downloads();
                self.forget_downloads(removed.map_err(CoreError::Other)?);
            }
        }
        Ok(())
    }

    // ---- remote sessions (ADR-0018) -----------------------------------------

    /// While a remote session runs, the transport commands it takes.
    fn remote_op(&self, cmd: &Command) -> Option<Op> {
        self.remote.as_ref().filter(|s| s.is_alive())?;
        Some(match cmd {
            Command::Play => Op::Resume,
            Command::Pause => Op::Pause,
            Command::TogglePlayPause => Op::Toggle,
            Command::Stop => Op::Stop,
            Command::Next => Op::Next,
            Command::Previous => Op::Previous,
            Command::Seek { position_ms } => Op::Seek(*position_ms),
            Command::SetShuffle { on } => Op::Shuffle(*on),
            Command::SetRepeat { mode } => Op::Repeat(*mode),
            _ => return None,
        })
    }

    fn remote_action(&mut self, action: RemoteAction) -> Result<(), CoreError> {
        if matches!(action, RemoteAction::End) {
            remote::end(&self.shared, self.remote.take());
            return Ok(());
        }
        let Some(session) = self.remote.as_ref().filter(|s| s.is_alive()) else {
            return Err(CoreError::Other("nothing is playing on another device".into()));
        };
        session.send(match action {
            RemoteAction::Refresh => Op::Refresh,
            RemoteAction::Transfer { device } => Op::Transfer(device),
            RemoteAction::SetVolume { percent } => Op::Volume(percent.min(100)),
            RemoteAction::End => unreachable!("handled above"),
        });
        Ok(())
    }

    /// The player an app registered under `source`, if any.
    fn external(&self, source: &str) -> Option<External> {
        self.shared
            .external
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .get(source)
            .cloned()
    }

    /// Whether `source` plays elsewhere: a remote plugin or an app's player.
    fn is_remote(&self, source: &str) -> bool {
        self.external(source).is_some() || self.sources.is_remote(source)
    }

    /// The remote source whose track `start` is, if it is one.
    fn remote_plugin(&self, tracks: &[TrackRef], start: usize) -> Option<String> {
        match tracks.get(start)? {
            TrackRef::Source(track) if self.is_remote(&track.plugin) => Some(track.plugin.clone()),
            _ => None,
        }
    }

    /// Remote sources' tracks never join the queue (`mixed_queue` is theirs
    /// to decide, and the engine cannot play them anyway).
    fn refuse_remote_tracks(&self, tracks: &[TrackRef]) -> Result<(), CoreError> {
        match tracks.iter().find_map(|t| match t {
            TrackRef::Source(track) if self.is_remote(&track.plugin) => Some(track.plugin.clone()),
            _ => None,
        }) {
            Some(plugin) => Err(self.remote_queue_refusal(&plugin)),
            None => Ok(()),
        }
    }

    fn remote_queue_refusal(&self, plugin: &str) -> CoreError {
        CoreError::Other(format!(
            "{} plays on your own devices; its songs cannot join the queue",
            self.remote_name(plugin)
        ))
    }

    /// Add to Playlist… on a remote source's collection (ADR-0028 §1): its
    /// songs play only on the person's own devices, as for the queue.
    fn remote_playlist_refusal(&self, plugin: &str) -> CoreError {
        CoreError::Other(format!(
            "{} plays on your own devices; its albums and playlists cannot be added to a playlist",
            self.remote_name(plugin)
        ))
    }

    /// A remote source's name: the app's player's, or the plugin's.
    fn remote_name(&self, plugin: &str) -> String {
        match self.external(plugin) {
            Some((name, _)) => name,
            None => self.sources.display_name(plugin),
        }
    }

    /// Fails unless playlist `id` exists, as adding to it would.
    fn require_playlist(&self, id: i64) -> Result<(), CoreError> {
        if self.library.has_playlist(id)? {
            Ok(())
        } else {
            Err(jf_library::LibraryError::PlaylistNotFound(id).into())
        }
    }

    /// Plays the tracks of one remote source (others in the list are left
    /// out), from `start`.
    fn play_remote_tracks(
        &mut self,
        plugin: &str,
        tracks: &[TrackRef],
        start: usize,
        shuffle: Option<bool>,
    ) -> Result<(), CoreError> {
        let mut items = Vec::new();
        let mut first = 0;
        for (i, track) in tracks.iter().enumerate() {
            if let TrackRef::Source(track) = track
                && track.plugin == plugin
            {
                if i == start {
                    first = items.len();
                }
                items.push(if self.external(plugin).is_some() {
                    sources::track_item(track)
                } else {
                    self.sources.remote_track(track)?
                });
            }
        }
        let op = Op::Play {
            context: None,
            tracks: items,
            start: u32::try_from(first).unwrap_or(0),
            shuffle,
        };
        self.start_remote(plugin, op)
    }

    // ---- streaming quality (ADR-0026) ------------------------------------

    /// The level streams are asked for: the setting, Auto resolved for the
    /// network.
    fn streaming_level(&self) -> StreamingQuality {
        crate::quality::streaming_level(self.settings.streaming_quality, self.network.metered)
    }

    /// Passes the level on to the sources: the next song is asked for at it
    /// (resolved ahead again for a gapless join). When the person changed the
    /// setting (`reopen`), the playing source song also reopens where it is.
    fn update_streaming_level(&mut self, reopen: bool) {
        if !self.sources.set_level(self.streaming_level()) {
            return;
        }
        self.rearm();
        if reopen {
            self.reopen_for_level();
        }
    }

    /// Reopens the playing source song where it is, so a new level applies
    /// at once (ADR-0026 §1); the listen goes on (no new play or history
    /// entry). A song still waiting for its stream is asked for again when
    /// that arrives; a paused one keeps its stream until the next song.
    fn reopen_for_level(&mut self) {
        if self.remote.is_some() || self.status != Status::Playing || self.pending_start.is_some() {
            return;
        }
        let Some(item) = self.shared.read_queue().current() else {
            return;
        };
        if !matches!(item.track, TrackRef::Source(_)) {
            return;
        }
        let position_ms = u64::try_from(self.position_us() / 1_000).unwrap_or(0);
        let play = self.play.take();
        self.resume_at = Some((item.uid, position_ms));
        self.reopening = Some(item.uid);
        let started = self.start_current();
        self.play = play;
        if let Err(e) = started {
            self.shared.emit(Event::Error {
                message: e.to_string(),
            });
            self.stop_playback(Status::Stopped);
        }
    }

    /// Pauses local playback and starts a session with `first`.
    fn start_remote(&mut self, plugin: &str, first: Op) -> Result<(), CoreError> {
        let (backend, source): (Box<dyn remote::Backend>, remote::Source) = match self.external(plugin) {
            Some((name, player)) => (
                Box::new(remote::ExternalBackend(player)),
                remote::Source {
                    id: plugin.to_owned(),
                    name,
                    links: jf_plugin_host::links::Links::default(),
                },
            ),
            None => {
                let (backend, source) = self.sources.remote_backend(plugin)?;
                (Box::new(backend), source)
            }
        };
        if self.status == Status::Playing {
            self.pause();
        }
        // Playing elsewhere ends Radio (ADR-0035).
        self.radio_off();
        // The new session takes the slice over first, so the old one ends quietly.
        let session = remote::Session::start(backend, source, self.shared.clone(), first)?;
        self.remote = Some(session);
        Ok(())
    }

    /// Local playback is starting: a remote session ends (the service's
    /// player carries on as it was).
    fn end_remote(&mut self) {
        if self.remote.is_some() {
            remote::end(&self.shared, self.remote.take());
        }
    }

    /// The tracks of a collection, in its natural order.
    fn collection_tracks(&self, collection: &Collection) -> Result<Vec<TrackRef>, CoreError> {
        let library = |q: jf_library::TrackQuery| -> Result<Vec<TrackRef>, CoreError> {
            Ok(self
                .library
                .track_ids(&q)?
                .into_iter()
                .map(TrackRef::Library)
                .collect())
        };
        match collection {
            Collection::Album { id } => library(jf_library::TrackQuery {
                album_id: Some(*id),
                sort: jf_library::TrackSort::Album,
                limit: usize::MAX,
                ..jf_library::TrackQuery::default()
            }),
            Collection::Artist { id } => library(jf_library::TrackQuery {
                artist_id: Some(*id),
                sort: jf_library::TrackSort::Artist,
                limit: usize::MAX,
                ..jf_library::TrackQuery::default()
            }),
            Collection::Songs { sort, descending } => library(jf_library::TrackQuery {
                sort: *sort,
                descending: *descending,
                limit: usize::MAX,
                ..jf_library::TrackQuery::default()
            }),
            Collection::Tracks { tracks } => Ok(tracks.clone()),
            Collection::Playlist { .. } | Collection::Favorites => {
                Ok(self.collection_entries(collection, 0)?.0)
            }
            // Fetched through the plugin, off the actor (see `apply`).
            Collection::Source { .. } | Collection::LikedSongs { .. } => Err(CoreError::Other(
                "source collections are fetched through their plugin".into(),
            )),
        }
    }

    /// The playable entries of a playlist or the favourites, and the queue
    /// index of the list's entry `start`.
    fn collection_entries(
        &self,
        collection: &Collection,
        start: usize,
    ) -> Result<(Vec<TrackRef>, usize), CoreError> {
        match collection {
            Collection::Playlist { id } => {
                if !self.library.has_playlist(*id)? {
                    return Err(CoreError::Other(format!("there is no playlist {id}")));
                }
                Ok(items::queue_entries(self.library.playlist_plays(*id)?, start))
            }
            Collection::Favorites => Ok(items::queue_entries(self.library.favorite_plays()?, start)),
            _ => Ok((self.collection_tracks(collection)?, start)),
        }
    }

    /// Publishes the library's revision after a change made here, unless it is
    /// out already.
    fn library_changed(&mut self) {
        self.tell_library_revision(false);
    }

    /// Publishes the library's revision: a new one, or (`again`) the one that
    /// is out already, too.
    fn tell_library_revision(&mut self, again: bool) {
        let revisions = match self.library.revisions() {
            Ok(revisions) => revisions,
            Err(e) => {
                tracing::warn!("could not read the library revision: {e}");
                return;
            }
        };
        let revision = revisions.all;
        if revision <= self.library_revision && !again {
            return;
        }
        self.library_revision = revision;
        // Before the event: an app asks for them when it hears of the change.
        *self
            .shared
            .library_revisions
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = revisions;
        self.shared.update(|s| s.library_revision = revision);
        self.shared.emit(Event::LibraryChanged { revision });
    }

    /// Finished downloads learn their library tracks once scanned.
    fn link_downloads(&mut self) {
        let library = &self.library;
        if self
            .downloads
            .link(|path| library.track_id_at(path).ok().flatten())
        {
            self.publish_downloads();
        }
    }

    /// What failed for want of a way out is tried again: the network is back,
    /// or goes through another proxy.
    fn network_changed(&mut self) {
        // A Pro code check that failed (ADR-0032 §3).
        let read = self.pro.network_back();
        self.pro_settled(read);
        self.go_on_loading(false);
    }

    /// Applies new settings: the parts the core owns take effect at once;
    /// all of them are saved and published.
    fn apply_settings(&mut self, mut settings: Settings) {
        // What the app shows, tried looks included (ADR-0046), decides what is
        // published again.
        let shown_before = self.shown_settings().into_owned();
        // Allow Unofficial Plugins (ADR-0033): off always works; on only once
        // its warning was accepted (`AllowCommunityPlugins`), never in a store
        // build (ADR-0021 §4). A refused change leaves it as it was.
        match self
            .sources
            .switch(self.settings.allow_community_plugins)
            .set(settings.allow_community_plugins, self.sources.store_build())
        {
            Ok(changed) => settings.allow_community_plugins = changed.switch.on,
            Err(refusal) => {
                tracing::info!("Allow Unofficial Plugins stays off: {refusal}");
                settings.allow_community_plugins = self.settings.allow_community_plugins;
            }
        }
        let mut settings = settings;
        settings.preamp_db = if settings.preamp_db.is_finite() {
            settings.preamp_db.clamp(-15.0, 15.0)
        } else {
            0.0
        };
        settings.crossfade.duration_ms = settings.crossfade.duration_ms.clamp(1_000, 12_000);
        settings.transparency = if settings.transparency.is_finite() {
            settings.transparency.clamp(0.0, 1.0)
        } else {
            0.5
        };
        settings.downloads = settings.downloads.normalized();
        settings.backdrop_in_step(Some(&self.settings));
        // The welcome guide, once seen, stays seen (ADR-0042): a copy of the
        // settings an app made before the guide was closed leaves it on.
        settings.welcome_seen |= self.settings.welcome_seen;
        // So does the plugin guide (ADR-0048).
        settings.plugin_guide_seen |= self.settings.plugin_guide_seen;
        settings.mini_player = settings.mini_player.normalized();
        settings.lyrics_in_range();
        self.proxy.set(&mut settings.proxy);
        let proxy_changed = settings.proxy != self.settings.proxy;
        let downloads_changed = settings.downloads != self.settings.downloads;
        if let Some(engine) = &self.engine {
            if settings.eq != self.settings.eq {
                engine.set_eq(settings.eq.clone());
            }
            if (settings.replaygain_mode, settings.preamp_db)
                != (self.settings.replaygain_mode, self.settings.preamp_db)
            {
                engine.set_replaygain(settings.replaygain_mode, settings.preamp_db);
            }
            if settings.crossfade != self.settings.crossfade {
                engine.set_crossfade(settings.crossfade);
            }
        }
        self.eq = settings.eq.clone();
        self.rg_mode = settings.replaygain_mode;
        self.preamp_db = settings.preamp_db;
        let devices_changed = settings.output_device != self.settings.output_device;
        let community_changed = settings.allow_community_plugins != self.settings.allow_community_plugins;
        let updates_changed = settings.check_for_updates != self.settings.check_for_updates;
        let quality_changed = settings.streaming_quality != self.settings.streaming_quality;
        let switch_output = devices_changed
            && matches!(self.config.output, OutputKind::Device { name: None })
            && self.engine.is_some();
        if settings.watch_folders != self.settings.watch_folders && self.config.watch_folders {
            let _ = self.library_job(LibraryJob::Watch(settings.watch_folders));
        }
        self.settings = settings;
        if switch_output && let Some(engine) = &self.engine {
            // Playback moves to the new device where it is.
            engine.set_output(self.output());
        }
        self.save_setting("settings", &self.settings);
        let shown = self.shown_settings().into_owned();
        let hue_changed = shown.hue_source != shown_before.hue_source;
        let words_changed = shown.word_estimate != shown_before.word_estimate;
        let snapshot = Arc::new(shown);
        self.shared.update(|s| s.settings = snapshot.clone());
        self.shared.emit(Event::Settings(snapshot));
        if quality_changed {
            self.update_streaming_level(true);
        }
        if proxy_changed {
            self.network_changed();
        }
        // The Look slice says which glass style and backdrop to draw (ADR-0039),
        // whether Now Playing shows the vinyl record (ADR-0038 §4), and the
        // mini player's window (ADR-0049).
        self.refresh_shown_look();
        if hue_changed {
            self.publish_theme(true);
        }
        if words_changed {
            self.publish_lyrics();
        }
        if updates_changed && let Some(update) = &self.update {
            let _ = update.send(crate::update::UpdateMsg::Auto(self.settings.check_for_updates));
        }
        if community_changed {
            // On: every community plugin turns on with it; off: they all stop,
            // keeping their accounts and settings (ADR-0033).
            self.sources
                .set_allow_community(self.settings.allow_community_plugins);
            self.publish_sources(true);
        }
        if downloads_changed {
            self.downloads_follow_network();
            self.publish_downloads();
        }
        if devices_changed {
            let selected = self.settings.output_device.clone();
            self.devices_version += 1;
            let version = self.devices_version;
            let devices = {
                let current = self.shared.snapshot();
                Arc::new(DevicesSnapshot {
                    version,
                    devices: current.devices.devices.clone(),
                    selected,
                })
            };
            self.shared.update(|s| s.devices = devices.clone());
            self.shared.emit(Event::Devices(devices));
        }
        self.publish_playback();
    }

    /// Lists output devices and publishes them.
    fn refresh_devices(&mut self) -> Result<(), CoreError> {
        if let Some(engine) = &self.engine {
            // Following the system default: playback moves when it changed.
            engine.devices_changed();
        }
        let devices = jf_engine::list_devices().unwrap_or_default();
        self.devices_version += 1;
        let snapshot = Arc::new(DevicesSnapshot {
            version: self.devices_version,
            devices,
            selected: self.settings.output_device.clone(),
        });
        self.shared.update(|s| s.devices = snapshot.clone());
        self.shared.emit(Event::Devices(snapshot));
        Ok(())
    }

    /// Searches the library at once; the sources answer on the search
    /// thread, each in its own section merged with the ones before.
    fn search(
        &mut self,
        id: CommandId,
        query: String,
        scope: &SearchScope,
        refresh: bool,
    ) -> Result<(), CoreError> {
        let plugins = match scope {
            SearchScope::Library => Vec::new(),
            SearchScope::All if query.trim().is_empty() => Vec::new(),
            SearchScope::All => self.sources.search_plugins(),
            SearchScope::Plugin { id: plugin } => {
                self.sources.check_search(plugin)?;
                vec![(plugin.clone(), self.sources.merges(plugin))]
            }
        };
        self.sources.begin_search(id, &query);
        let library = match scope {
            SearchScope::Plugin { .. } => None,
            SearchScope::All | SearchScope::Library => {
                let results = self.library.search(&query, 50)?;
                let (items, rows) = sources::library_answer(&results);
                Some(Answer {
                    source: sources::LIBRARY.into(),
                    items,
                    rows,
                })
            }
        };
        if let Some(answer) = &library {
            let update = SearchUpdate {
                request: id,
                query: query.clone(),
                source: sources::LIBRARY.into(),
                items: answer.rows.clone(),
                merged: true,
                groups: sources::search_groups(&answer.rows),
                error: None,
                done: plugins.is_empty(),
            };
            self.sources.emit_search(&self.shared, update);
        }
        if plugins.is_empty() {
            if refresh {
                self.shared.emit(Event::Refreshed {
                    request: id,
                    error: None,
                });
            }
        } else {
            self.sources.start_search(SearchJob {
                request: id,
                query,
                library,
                plugins,
                refresh,
            })?;
        }
        Ok(())
    }

    fn library_job(&self, job: LibraryJob) -> Result<(), CoreError> {
        self.library_jobs
            .send(job)
            .map_err(|_| CoreError::Other("the library worker has stopped".into()))
    }

    fn is_active(&self) -> bool {
        matches!(self.status, Status::Playing | Status::Paused)
    }

    fn play(&mut self) -> Result<(), CoreError> {
        match self.status {
            Status::Playing => {}
            // Paused before its stream URL arrived: start it now.
            Status::Paused if self.pending_start.is_some() => {
                self.status = Status::Playing;
                self.start_current()?;
            }
            Status::Paused => {
                if let Some(engine) = &self.engine {
                    engine.play();
                }
                self.status = Status::Playing;
                self.publish_playback();
            }
            Status::Stopped | Status::Ended => {
                if self.shared.read_queue().current().is_none() {
                    if self.shared.write_queue().next(Advance::Manual).is_none() {
                        return Err(CoreError::Other("the queue is empty".into()));
                    }
                    self.queue_changed();
                }
                self.failures = 0;
                self.start_current()?;
            }
        }
        Ok(())
    }

    fn pause(&mut self) {
        if self.status == Status::Playing {
            if let Some(engine) = &self.engine {
                engine.pause();
            }
            self.status = Status::Paused;
            self.publish_playback();
            self.save_playback();
        }
    }

    fn seek(&mut self, position_ms: u64) {
        if let Some(uid) = self.pending_start {
            // Not started yet: start there.
            self.resume_at = Some((uid, position_ms));
            self.anchor.position_us = i64::try_from(position_ms).unwrap_or(i64::MAX / 1_000) * 1_000;
            self.publish_playback();
            return;
        }
        match &self.engine {
            Some(engine) if self.is_active() => engine.seek(position_ms),
            _ => {
                let current = self.shared.read_queue().current_uid();
                self.resume_at = current.map(|u| (u, position_ms));
            }
        }
    }

    fn position_us(&self) -> i64 {
        self.anchor.position_at(monotonic_now_ns())
    }

    // ---- playback -----------------------------------------------------

    /// Starts the current queue entry, skipping entries that cannot be
    /// resolved to a playable file. A source track whose stream URL is not
    /// known yet waits for it (`pending_start`); [`Actor::on_sources`]
    /// starts it once its plugin has answered.
    fn start_current(&mut self) -> Result<(), CoreError> {
        self.end_remote();
        self.finish_play(false);
        self.pending_start = None;
        let len = self.shared.read_queue().len();
        for _ in 0..len.max(1) {
            let Some(item) = self.shared.read_queue().current() else {
                break;
            };
            match self.resolve(&item, false) {
                Ok(Resolution::Ready(play)) => {
                    if self.buffering_uid != Some(item.uid) {
                        self.set_buffering(None);
                    }
                    let next = self.lookahead();
                    self.ensure_engine()?;
                    let resume = self
                        .resume_at
                        .take()
                        .filter(|(uid, ms)| *uid == item.uid && *ms > 0);
                    if let Some(engine) = &self.engine {
                        engine.set_queue(vec![play], 0);
                        engine.set_upcoming_after(item.uid, next.iter().cloned().collect());
                        if let Some((_, ms)) = resume {
                            engine.seek(ms);
                        }
                        engine.play();
                    }
                    self.armed_next = next.map(|p| p.id);
                    self.awaiting_start = Some(item.uid);
                    self.status = Status::Playing;
                    // Hold the progress at the start point until the engine
                    // reports the new track with a fresh anchor.
                    let at_us = resume.map_or(0, |(_, ms)| i64::try_from(ms).unwrap_or(0) * 1_000);
                    self.anchor = PlaybackAnchor {
                        position_us: at_us,
                        ..stopped_anchor(self.anchor.track_generation + 1)
                    };
                    self.publish_playback();
                    return Ok(());
                }
                Ok(Resolution::Pending) => {
                    self.wait_for_stream(&item);
                    return Ok(());
                }
                Err(e) => {
                    self.shared.emit(Event::Error {
                        message: format!("skipping {}: {e}", describe(&item.track)),
                    });
                    self.failures += 1;
                    if self.failures > len {
                        break;
                    }
                    let next = self.shared.write_queue().next(Advance::Manual);
                    self.queue_changed();
                    if next.is_none() {
                        break;
                    }
                }
            }
        }
        self.end_of_queue();
        Ok(())
    }

    /// The current entry is a source track whose stream URL is on its way:
    /// silence what played, show it as starting (buffering), and resolve the
    /// entry after it meanwhile.
    fn wait_for_stream(&mut self, item: &QueueItem) {
        if let Some(engine) = &self.engine {
            engine.stop();
        }
        self.pending_start = Some(item.uid);
        // Engine events from before are stale from here on.
        self.awaiting_start = Some(item.uid);
        self.armed_next = None;
        self.status = Status::Playing;
        let at_us = match self.resume_at {
            Some((uid, ms)) if uid == item.uid => i64::try_from(ms).unwrap_or(0) * 1_000,
            _ => 0,
        };
        self.anchor = PlaybackAnchor {
            position_us: at_us,
            ..stopped_anchor(self.anchor.track_generation + 1)
        };
        self.publish_playback();
        self.set_buffering(Some(item.uid));
        let _ = self.lookahead();
    }

    /// Announces which entry is waiting for its stream (`None`: none).
    fn set_buffering(&mut self, uid: Option<u64>) {
        if self.buffering_uid == uid {
            return;
        }
        if let Some(old) = self.buffering_uid.take() {
            self.shared.emit(Event::Buffering {
                uid: old,
                buffering: false,
            });
        }
        if let Some(uid) = uid {
            self.shared.emit(Event::Buffering { uid, buffering: true });
            self.buffering_uid = Some(uid);
        }
    }

    /// Records the play in progress, if any: as counted when it played to its
    /// end (`natural`) or far enough, as skipped otherwise.
    fn finish_play(&mut self, natural: bool) {
        let Some(play) = self.play.take() else {
            return;
        };
        let counted = natural || {
            let played_ms = u64::try_from(self.position_us() / 1_000).unwrap_or(0);
            let needed = play
                .duration_ms
                .map_or(PLAY_COUNTS_AFTER_MS, |d| (d / 2).min(PLAY_COUNTS_AFTER_MS));
            played_ms >= needed
        };
        let item = items::item_for(&play.track);
        match self.library.record_play(&item, play.started_ms, counted) {
            Ok(()) => self.library_changed(),
            Err(e) => tracing::warn!("could not record a play of {}: {e}", describe(&play.track)),
        }
    }

    fn ensure_engine(&mut self) -> Result<(), CoreError> {
        if self.engine.is_none() {
            let config = |output| EngineConfig {
                output,
                buffer_ms: self.config.buffer_ms,
                // HTTP streams keep what they downloaded here while they play.
                cache_dir: Some(self.config.cache_dir.join("streams")),
                // Source streams refresh their URLs through their plugin.
                resolver: self.sources.refresher(),
            };
            let engine = match Engine::new(config(self.output())) {
                Ok(engine) => engine,
                // The device chosen in the settings is gone (unplugged):
                // play on the system default rather than not at all.
                Err(e) if self.output() != self.config.output => {
                    self.shared.emit(Event::Error {
                        message: format!(
                            "{} is not available ({e}); playing on the system default device",
                            self.settings.output_device.as_deref().unwrap_or_default()
                        ),
                    });
                    Engine::new(config(self.config.output.clone()))?
                }
                Err(e) => return Err(e.into()),
            };
            engine.set_volume(if self.muted { 0.0 } else { self.volume });
            engine.set_crossfade(self.settings.crossfade);
            engine.set_eq(self.eq.clone());
            engine.set_replaygain(self.rg_mode, self.preamp_db);
            self.engine_events = engine.events();
            self.engine = Some(engine);
        }
        Ok(())
    }

    /// Where audio goes: the configured output, where the system default
    /// device gives way to the device chosen in the settings.
    fn output(&self) -> OutputKind {
        match &self.config.output {
            OutputKind::Device { name: None } => OutputKind::Device {
                name: self.settings.output_device.clone(),
            },
            other => other.clone(),
        }
    }

    /// The entry that plays next on its own, resolved for the engine. A
    /// source track is resolved ahead (so gapless joins and crossfades work
    /// across source tracks) and armed once its URL is there.
    fn lookahead(&mut self) -> Option<PlayItem> {
        let (current, item) = {
            let q = self.shared.read_queue();
            (q.current_uid(), q.peek_next(Advance::Auto))
        };
        // Streams of entries that were next, or were passed over, are not wanted any more.
        self.sources
            .only_resolve(&[current, item.as_ref().map(|i| i.uid)]);
        match self.resolve(&item?, true) {
            Ok(Resolution::Ready(play)) => Some(play),
            Ok(Resolution::Pending) | Err(_) => None,
        }
    }

    /// Hands the engine the entry that now follows the current one, when
    /// that changed.
    fn rearm(&mut self) {
        // While a source track waits for its stream, its start arms the next.
        if !self.is_active() || self.pending_start.is_some() {
            return;
        }
        let next = self.lookahead();
        let id = next.as_ref().map(|p| p.id);
        if id != self.armed_next {
            // Relative to the entry the queue is at: the engine may already be past it
            // (short tracks), and must not take the list as following a later one.
            let current = self.shared.read_queue().current_uid();
            if let Some(engine) = &self.engine {
                match current {
                    Some(uid) => engine.set_upcoming_after(uid, next.into_iter().collect()),
                    None => engine.set_upcoming(next.into_iter().collect()),
                }
            }
            self.armed_next = id;
        }
    }

    fn stop_playback(&mut self, status: Status) {
        self.finish_play(false);
        if let Some(engine) = &self.engine {
            engine.stop();
        }
        self.status = status;
        self.awaiting_start = None;
        self.pending_start = None;
        self.set_buffering(None);
        self.armed_next = None;
        self.sources.only_resolve(&[]);
        self.anchor = stopped_anchor(self.anchor.track_generation);
        self.publish_playback();
        self.set_now_playing(None);
        self.save_playback();
    }

    /// The queue played out: stop, and rewind to the first entry so Play
    /// starts it again.
    fn end_of_queue(&mut self) {
        self.stop_playback(Status::Ended);
        let first = self.shared.read_queue().item_at(0).map(|i| i.uid);
        if let Some(uid) = first {
            let _ = self.shared.write_queue().jump_to(uid);
            self.queue_changed();
        }
        self.radio_queue_ended();
    }

    fn on_engine(&mut self, ev: EngineEvent) {
        match ev {
            EngineEvent::TrackStarted { id, info, .. } => self.on_track_started(id, info),
            EngineEvent::Anchor(anchor) => {
                if self.awaiting_start.is_none() {
                    self.anchor = anchor;
                    self.publish_playback();
                }
            }
            EngineEvent::TrackEnded { .. } => {}
            EngineEvent::Buffering { id, buffering } => {
                let current = self.shared.read_queue().current_uid();
                if current == Some(id) || self.awaiting_start == Some(id) {
                    self.shared.emit(Event::Buffering { uid: id, buffering });
                }
            }
            EngineEvent::OutputFailed { message } => {
                // The output died and could not be reopened. The engine keeps
                // the position and reopens the output on the next play: show
                // that as paused, with the reason.
                self.shared.emit(Event::Error { message });
                if self.status == Status::Playing {
                    self.status = Status::Paused;
                    self.publish_playback();
                    self.save_playback();
                }
            }
            EngineEvent::QueueEnded => {
                if self.awaiting_start.is_some() || !self.is_active() {
                    return; // from before the latest start, or already stopped
                }
                self.finish_play(true);
                // Nothing was armed (the next entry could not be resolved, or
                // the queue really ends): move on in the session queue.
                let next = self.shared.write_queue().next(Advance::Auto);
                self.queue_changed();
                match next {
                    Some(_) => {
                        if let Err(e) = self.start_current() {
                            self.shared.emit(Event::Error {
                                message: e.to_string(),
                            });
                            self.stop_playback(Status::Stopped);
                        }
                    }
                    None => self.end_of_queue(),
                }
            }
            EngineEvent::Error { id, message } => {
                self.shared.emit(Event::Error { message });
                // Without an id: an output problem that did not stop playback
                // (a device switch that failed keeps the old device).
                let Some(id) = id else {
                    return;
                };
                if self.awaiting_start == Some(id) {
                    // The entry just started could not be opened. The engine
                    // moves on to the armed next entry by itself (reported as
                    // a gapless start), or reports that its queue ended.
                    self.awaiting_start = None;
                } else if self.awaiting_start.is_none() && self.armed_next == Some(id) {
                    // The next entry failed at a join: step onto it, so the
                    // queue moves past it when the engine reports the end.
                    self.shared.write_queue().next(Advance::Auto);
                    self.armed_next = None;
                    self.queue_changed();
                } else {
                    return; // from before the latest start
                }
                self.failures += 1;
                if self.failures > self.shared.read_queue().len() {
                    self.stop_playback(Status::Stopped);
                }
            }
        }
    }

    fn on_track_started(&mut self, id: u64, info: TrackInfo) {
        if self.buffering_uid == Some(id) {
            self.set_buffering(None);
        }
        let current = self.shared.read_queue().current_uid();
        if self.awaiting_start == Some(id) && current == Some(id) {
            self.awaiting_start = None;
        } else if self.awaiting_start.is_none() && current == Some(id) {
            // Repeat one: the same entry started again.
            self.finish_play(true);
        } else if self.awaiting_start.is_none() && self.armed_next == Some(id) {
            self.finish_play(true);
            let advanced = self.shared.write_queue().next(Advance::Auto).map(|i| i.uid);
            if advanced != Some(id) {
                let _ = self.shared.write_queue().jump_to(id);
            }
        } else {
            return; // stale: from before the latest start
        }
        self.failures = 0;
        self.status = Status::Playing;
        // A list whose source did not answer: its rest is asked for again (ADR-0053).
        self.go_on_loading(false);
        // Reopened at a new streaming level: the same listen goes on.
        let reopened = self.reopening.take() == Some(id);

        let Some(item) = self.shared.read_queue().current() else {
            return;
        };
        if !reopened {
            // The history is part of the queue state and is saved with it.
            self.shared
                .write_queue()
                .record_played(item.track.clone(), unix_ms());
            self.queue_changed();
        }

        let mut now = match self.now_playing(&item) {
            Ok(meta) => meta,
            Err(e) => {
                self.shared.emit(Event::Error {
                    message: e.to_string(),
                });
                return;
            }
        };
        let decoded = crate::details::engine_format(&info);
        now.quality = Some(match self.sources.facts(item.uid) {
            // A source's codec and bitrate hints fill in what the decoder does not say.
            Some(facts) if matches!(item.track, TrackRef::Source(_)) => {
                crate::details::with_hints(decoded, facts.codec.as_deref(), facts.bitrate_kbps)
            }
            _ => decoded,
        });
        now.format = Some(info);
        let previous = self
            .shared
            .snapshot
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .now_playing
            .clone()
            .filter(|p| p.uid == item.uid);
        match previous {
            // The cover found for it stays (the play record, too).
            Some(previous) if reopened => now.artwork = previous.artwork.clone(),
            _ => {
                self.play = Some(PlayRecord {
                    track: item.track.clone(),
                    started_ms: unix_ms(),
                    duration_ms: now.duration_ms,
                });
            }
        }
        let changed = self.media_uid != Some(item.uid);
        let job = self.media_job(&item, &now);
        let (title, artist) = (now.title.clone(), now.artist.clone());
        self.set_now_playing(Some(now));
        if changed && let Some(job) = job {
            self.media_uid = Some(item.uid);
            let _ = self.media_jobs.send(job);
        }
        self.armed_next = None;
        self.rearm();
        self.publish_playback();
        self.save_playback();
        if !reopened {
            // Radio hears what played, and refills when the queue runs low.
            self.radio_played(&item.track, &title, artist.as_deref());
        }
    }

    /// The lyrics, artwork and theme to find for a queue entry.
    fn media_job(&self, item: &QueueItem, now: &NowPlaying) -> Option<MediaJob> {
        let end_ms = now.duration_ms.and_then(|ms| u32::try_from(ms).ok());
        match &item.track {
            TrackRef::Source(track) => self.sources.ctx().map(|ctx| {
                let item_record = ctx.track_item(track);
                let listed = item_record.artwork.clone();
                MediaJob::Source {
                    uid: item.uid,
                    plugin: track.plugin.clone(),
                    item: Box::new(item_record),
                    listed,
                    artwork_url: track.artwork_url.clone(),
                    end_ms,
                }
            }),
            TrackRef::Library(_) | TrackRef::File(_) => now.path.clone().map(|audio| MediaJob::Local {
                uid: item.uid,
                audio,
                library_id: match item.track {
                    TrackRef::Library(id) => Some(id),
                    TrackRef::File(_) | TrackRef::Source(_) => None,
                },
                artwork: match &now.artwork {
                    Some(ArtworkRef::File(path)) => Some(path.clone()),
                    _ => None,
                },
                end_ms,
            }),
        }
    }

    /// Resolves a queue entry to the engine's play item and display data. A
    /// source track is `Pending` until its plugin has given its stream URL
    /// (asking for it the first time).
    fn resolve(&mut self, item: &QueueItem, later: bool) -> Result<Resolution, CoreError> {
        match &item.track {
            TrackRef::Source(track) => {
                if let Some(path) = self.shared.finished.file(&track.plugin, &track.id) {
                    // A finished download plays its file, offline too.
                    let file = QueueItem {
                        uid: item.uid,
                        track: TrackRef::File(path),
                    };
                    return Ok(Resolution::Ready(self.resolve_local(&file)?.0));
                }
                match self.sources.stream(item.uid, track, later)? {
                    Some(source) => Ok(Resolution::Ready(source_play_item(item.uid, track, source))),
                    None => Ok(Resolution::Pending),
                }
            }
            TrackRef::Library(_) | TrackRef::File(_) => Ok(Resolution::Ready(self.resolve_local(item)?.0)),
        }
    }

    /// What to show for a queue entry.
    fn now_playing(&self, item: &QueueItem) -> Result<NowPlaying, CoreError> {
        match &item.track {
            TrackRef::Source(track) => {
                let link = self.sources.ctx().and_then(|ctx| {
                    ctx.links(&track.plugin)
                        .url_for(jf_plugin_host::ItemKind::Track, &track.id)
                });
                let mut now = source_now_playing(item, track, link);
                if let Some(path) = self.shared.finished.file(&track.plugin, &track.id) {
                    // Its download plays: a file plays as it is.
                    now.path = Some(path);
                    now.quality_note = Some(crate::types::QualityNote::FilesPlayAsTheyAre);
                    return Ok(now);
                }
                let (qualities, note) = self.sources.offered_qualities(&track.plugin);
                now.qualities = qualities;
                now.quality_note = note;
                // The level its stream was asked for, else the one it would be asked for now.
                now.quality_level = Some(
                    self.sources
                        .facts(item.uid)
                        .map_or_else(|| self.sources.level_for(&track.plugin), |facts| facts.level),
                );
                Ok(now)
            }
            TrackRef::Library(_) | TrackRef::File(_) => Ok(self.resolve_local(item)?.1),
        }
    }

    /// Resolves a library track or a file.
    fn resolve_local(&self, item: &QueueItem) -> Result<(PlayItem, NowPlaying), CoreError> {
        match &item.track {
            TrackRef::Library(id) => {
                let track = self
                    .library
                    .track(*id)?
                    .ok_or_else(|| CoreError::Other(format!("library track {id} no longer exists")))?;
                let artwork = self
                    .library
                    .artwork_path(*id)
                    .ok()
                    .flatten()
                    .or_else(|| theme::folder_artwork(&track.path));
                let rg = &track.replaygain;
                let play = PlayItem {
                    id: item.uid,
                    source: MediaSource::File(track.path.clone()),
                    album: album_key(
                        track.album_id.map(|id| id.to_string()),
                        track.album.as_deref(),
                        track.album_artist.as_deref().or(track.artist.as_deref()),
                    ),
                    replaygain: Some(ReplayGainInfo {
                        track_gain_db: rg.track_gain_db,
                        track_peak: rg.track_peak,
                        album_gain_db: rg.album_gain_db,
                        album_peak: rg.album_peak,
                    }),
                };
                // Each artist's name opens its page (ADR-0038 §3); without them, plain text.
                let artists = match self.library.artist_pieces(*id) {
                    Ok(pieces) => crate::names::library_artists(pieces),
                    Err(error) => {
                        tracing::warn!(%error, "no artist links for a library track");
                        crate::names::plain_artists(track.artist.as_deref())
                    }
                };
                let now = NowPlaying {
                    uid: item.uid,
                    track: item.track.clone(),
                    path: Some(track.path.clone()),
                    title: track.title.clone(),
                    artist: track.artist.clone(),
                    album: track.album.clone(),
                    duration_ms: track.duration_ms,
                    artwork: artwork.map(ArtworkRef::File),
                    format: None,
                    link: None,
                    artists,
                    album_page: crate::names::library_album(track.album.as_deref(), track.album_id),
                    quality: None,
                    qualities: Vec::new(),
                    quality_note: Some(QualityNote::FilesPlayAsTheyAre),
                    quality_level: None,
                };
                Ok((play, now))
            }
            TrackRef::File(path) => {
                if !path.is_file() {
                    return Err(CoreError::Other(format!("{} is missing", path.display())));
                }
                // Tags are read from the file itself (headers only, no
                // artwork); a file without readable tags still plays.
                let tags = jf_library::read_file_tags(path, false).unwrap_or_default();
                let rg = &tags.replaygain;
                let play = PlayItem {
                    id: item.uid,
                    source: MediaSource::File(path.clone()),
                    // Files: the same album tag in the same folder.
                    album: album_key(
                        path.parent().map(|d| d.display().to_string()),
                        tags.album.as_deref(),
                        tags.album_artist.as_deref().or(tags.artist.as_deref()),
                    ),
                    replaygain: Some(ReplayGainInfo {
                        track_gain_db: rg.track_gain_db,
                        track_peak: rg.track_peak,
                        album_gain_db: rg.album_gain_db,
                        album_peak: rg.album_peak,
                    }),
                };
                let title = tags.title.clone().unwrap_or_else(|| {
                    path.file_stem()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_else(|| path.display().to_string())
                });
                let now = NowPlaying {
                    uid: item.uid,
                    track: item.track.clone(),
                    path: Some(path.clone()),
                    title,
                    artists: crate::names::plain_artists(tags.artist.as_deref()),
                    album_page: None,
                    artist: tags.artist,
                    album: tags.album,
                    duration_ms: tags.duration_ms,
                    artwork: theme::folder_artwork(path).map(ArtworkRef::File),
                    format: None,
                    link: None,
                    quality: None,
                    qualities: Vec::new(),
                    quality_note: Some(QualityNote::FilesPlayAsTheyAre),
                    quality_level: None,
                };
                Ok((play, now))
            }
            TrackRef::Source(_) => Err(CoreError::Other("a source track is not a local file".into())),
        }
    }

    // ---- helper results -------------------------------------------------

    fn on_library(&mut self, msg: LibraryMsg) {
        match msg {
            LibraryMsg::ScanStarted => self.shared.update(|s| s.scanning = true),
            LibraryMsg::Progress(p) => self.shared.emit(Event::Scan(ScanStatus::Progress(p))),
            LibraryMsg::ScanFinished(result) => {
                self.shared.update(|s| s.scanning = false);
                self.shared.emit(Event::Scan(match result {
                    Ok(report) => ScanStatus::Finished(report),
                    Err(e) => ScanStatus::Failed(e),
                }));
            }
            LibraryMsg::Failed(id, error) => self.shared.emit(Event::CommandFailed { id, error }),
            LibraryMsg::Done { changed } => {
                // Also when a change of the actor's own told this revision
                // already: what a scan found is told after its end.
                if changed {
                    self.tell_library_revision(true);
                }
                self.link_downloads();
            }
        }
    }

    fn on_store_entitlement(&mut self, entitlement: crate::types::StoreEntitlement) {
        tracing::debug!(?entitlement.store, entitlement.active, "store entitlement");
        if self.pro.set_entitlement(&entitlement) {
            self.pro_changed();
        }
    }

    fn on_media(&mut self, msg: MediaMsg) {
        let current = self.shared.read_queue().current_uid();
        match msg {
            // Only for the entry they were asked for, while it is still the one playing: after
            // the queue ends (and rewinds) a late answer must not bring back its lyrics or theme.
            MediaMsg::Lyrics(l) if Some(l.uid) == current && Some(l.uid) == self.media_uid => {
                let found: Arc<LyricsSnapshot> = Arc::from(l);
                self.lyrics_found = Some(found.clone());
                self.publish_lyrics();
                self.consider_automatic_lyrics(&found);
            }
            MediaMsg::NowPlayingArtwork { uid, path }
                if Some(uid) == current && Some(uid) == self.media_uid =>
            {
                let now = self.shared.snapshot().now_playing.clone();
                if let Some(now) = now.filter(|n| n.uid == uid) {
                    let mut now = (*now).clone();
                    now.artwork = Some(ArtworkRef::File(path));
                    self.set_now_playing(Some(now));
                }
            }
            MediaMsg::Theme(t) if t.uid == current && t.uid == self.media_uid => {
                self.artwork_theme = Some(Arc::from(t));
                self.publish_theme(false);
            }
            _ => {} // for a track that is no longer current
        }
    }

    /// Publishes the song's lyrics as they were found, or with words estimated
    /// for lines that have none while Estimate the Words is on (ADR-0059 §4).
    fn publish_lyrics(&mut self) {
        let Some(found) = self.lyrics_found.clone() else {
            return;
        };
        let shown = if self.shown_settings().word_estimate {
            let now = self.shared.snapshot().now_playing.clone();
            let end_ms = now
                .filter(|now| now.uid == found.uid)
                .and_then(|now| now.duration_ms)
                .and_then(|ms| u32::try_from(ms).ok());
            lyrics::estimated(&found, end_ms).map_or(found, Arc::new)
        } else {
            found
        };
        self.shared.update(|s| s.lyrics = Some(shown.clone()));
        self.shared.emit(Event::Lyrics(shown));
    }

    fn on_sources(&mut self, msg: SourcesMsg) {
        match msg {
            SourcesMsg::Done { id, result } => {
                self.sources.job_done();
                let declined_changed = match result {
                    Ok(Done::Installed(plugin)) => self.sources.installed(&plugin, true),
                    Ok(Done::Uninstalled(plugin)) => self.sources.uninstalled(&plugin),
                    Ok(Done::LoggedOut { note }) => {
                        if let Some(message) = note {
                            self.shared.emit(Event::Error { message });
                        }
                        false
                    }
                    Err(error) => {
                        self.shared.emit(Event::CommandFailed { id, error });
                        false
                    }
                };
                if declined_changed {
                    self.save_setting(DECLINED_BUNDLED_KEY, self.sources.declined());
                }
                self.publish_sources(true);
            }
            SourcesMsg::Bundled(outcome) => {
                if let Bundled::Failed { path, error } = &outcome {
                    let name = path.file_name().map_or_else(
                        || path.display().to_string(),
                        |n| n.to_string_lossy().into_owned(),
                    );
                    tracing::warn!(path = %path.display(), %error, "a bundled plugin was not installed");
                    self.shared.emit(Event::Error {
                        message: format!("The bundled plugin {name} could not be installed: {error}"),
                    });
                }
                if self.sources.bundled_outcome(&outcome).is_some() {
                    self.publish_sources(true);
                }
            }
            SourcesMsg::Refresh | SourcesMsg::SecretsChecked => self.publish_sources(false),
            SourcesMsg::LoginEnded { flow } => {
                self.sources.login_ended(flow);
                self.publish_sources(false);
            }
            SourcesMsg::Resolved { uid, asked, result } => self.on_resolved(uid, asked, result),
            SourcesMsg::Collection {
                id,
                then: Then::Play { .. },
                ..
            } if !self.gathering.as_ref().is_some_and(|(r, _)| *r == id) => {
                // A list that came after something else replaced the queue,
                // or after it was cancelled: not wanted any more (ADR-0044).
            }
            SourcesMsg::Collection {
                id,
                plugin,
                then,
                result,
                more,
            } => {
                let loading = match then {
                    Then::Play { .. } => self.gathering.take().map(|(_, loading)| loading),
                    _ => self.collecting.remove(&id),
                };
                let uids = match self.queue_collection(&plugin, then, result) {
                    Ok(uids) => uids.filter(|_| more),
                    Err(e) => {
                        self.shared.emit(Event::CommandFailed {
                            id,
                            error: e.to_string(),
                        });
                        None
                    }
                };
                match (uids, loading) {
                    (Some(uids), Some(loading)) => {
                        self.growing = Some(Growing {
                            request: id,
                            uids,
                            loading,
                            left: None,
                            asked: false,
                        });
                    }
                    // It is in, or nothing of it plays: nothing more of it is wanted.
                    (_, Some(loading)) => self.stop_loading(id, &loading),
                    (_, None) => {}
                }
            }
            SourcesMsg::CollectionMore {
                id,
                plugin,
                items,
                rest,
            } => self.collection_more(id, &plugin, &items, rest),
            SourcesMsg::LibraryList {
                plugin,
                account,
                part,
                result,
            } => {
                // Lists asked for before a switch belong to the other account.
                if self.source_lists.account(&plugin) == account.as_deref() {
                    self.source_lists.set_policies(self.content_policies());
                    self.source_lists.loaded(&plugin, part, result, unix_ms());
                    self.publish_source_library();
                }
            }
            SourcesMsg::PlaylistCopy {
                request,
                plugin,
                name,
                result,
            } => {
                self.collecting.remove(&request);
                if let Err(e) = self.save_playlist_copy(request, &plugin, &name, result) {
                    self.shared.emit(Event::CommandFailed {
                        id: request,
                        error: e.to_string(),
                    });
                }
            }
        }
    }

    /// A source track's stream URL arrived (or will not).
    fn on_resolved(
        &mut self,
        uid: u64,
        asked: StreamingQuality,
        result: Result<(HttpSource, crate::sources::StreamFacts), crate::sources::NoStream>,
    ) {
        let current = self.shared.read_queue().current_uid();
        if asked != self.sources.level() {
            // Asked for at a level that changed meanwhile: ask again at the new one.
            self.sources.drop_resolving(uid);
            if self.pending_start != Some(uid) || current != Some(uid) {
                self.rearm();
            } else if self.status == Status::Playing
                && let Err(e) = self.start_current()
            {
                self.shared.emit(Event::Error {
                    message: e.to_string(),
                });
                self.stop_playback(Status::Stopped);
            }
            return;
        }
        let result = self.sources.resolved(uid, result);
        if result.is_err() {
            // A song Radio queued would not start: its source rests (ADR-0035).
            self.radio_entry_failed(uid);
        }
        if self.pending_start == Some(uid) && current == Some(uid) {
            if let Err(error) = &result
                && error.busy
            {
                // Paused meanwhile: Play asks again.
                if self.status == Status::Playing {
                    self.source_stayed_busy(&error.text);
                }
                return;
            }
            if let Err(error) = result {
                // Like a file that cannot be opened: say why, move on.
                self.pending_start = None;
                let what = self
                    .shared
                    .read_queue()
                    .current()
                    .map(|i| describe(&i.track))
                    .unwrap_or_default();
                self.shared.emit(Event::Error {
                    message: format!("skipping {what}: {}", error.text),
                });
                self.failures += 1;
                if self.failures > self.shared.read_queue().len() {
                    self.stop_playback(Status::Stopped);
                    return;
                }
                let next = self.shared.write_queue().next(Advance::Manual);
                self.queue_changed();
                if next.is_none() {
                    self.end_of_queue();
                    return;
                }
            } else if self.status != Status::Playing {
                // Paused meanwhile: it starts on Play.
                return;
            }
            if let Err(e) = self.start_current() {
                self.shared.emit(Event::Error {
                    message: e.to_string(),
                });
                self.stop_playback(Status::Stopped);
            }
        } else if result.is_ok()
            && self.shared.read_queue().peek_next(Advance::Auto).map(|i| i.uid) == Some(uid)
        {
            // The entry after the current one: arm it for a gapless join.
            self.rearm();
        } else if result.is_err() {
            // Radio's songs that would not start went: it refills.
            self.radio_check();
        }
    }

    /// The current entry's service was busy for a minute (ADR-0053). Its other
    /// songs would fare no better, so none of them is tried in its place: the
    /// next entry that needs another service, or none, plays. Without one the
    /// music stops here, and Play asks again.
    fn source_stayed_busy(&mut self, why: &str) {
        self.pending_start = None;
        let (what, other) = {
            let q = self.shared.read_queue();
            let Some(current) = q.current() else {
                return;
            };
            let TrackRef::Source(busy) = &current.track else {
                return;
            };
            let other = q.up_next(q.len()).into_iter().find(|entry| match &entry.track {
                TrackRef::Source(track) => {
                    track.plugin != busy.plugin
                        || self.shared.finished.file(&track.plugin, &track.id).is_some()
                }
                TrackRef::Library(_) | TrackRef::File(_) => true,
            });
            (describe(&current.track), other)
        };
        let message = match other {
            Some(_) => format!("skipping {what}: {why}"),
            None => format!("{what} did not start. {why}"),
        };
        self.shared.emit(Event::Error { message });
        let Some(other) = other else {
            self.stop_playback(Status::Stopped);
            return;
        };
        let _ = self.shared.write_queue().jump_to(other.uid);
        self.queue_changed();
        if self.status == Status::Playing
            && let Err(e) = self.start_current()
        {
            self.shared.emit(Event::Error {
                message: e.to_string(),
            });
            self.stop_playback(Status::Stopped);
        }
    }

    // ---- AI Sorting (ADR-0030) --------------------------------------------

    /// GroupSongs: a library collection is resolved here, a source's is
    /// fetched through its plugin first (`Then::Group`).
    fn group_songs(
        &mut self,
        id: CommandId,
        collection: Collection,
        by: crate::types::GroupBy,
    ) -> Result<(), CoreError> {
        self.sorting.require_pro().map_err(CoreError::Other)?;
        if let Collection::Source {
            plugin,
            id: node,
            item_kind,
        } = &collection
        {
            let loading = self.start_collecting(id);
            self.sources.fetch_collection(
                id,
                plugin.clone(),
                node.clone(),
                *item_kind,
                Then::Group { by },
                loading,
            )?;
            self.sorting.set_pending(id, collection.clone());
            return Ok(());
        }
        if let Collection::LikedSongs { plugin } = &collection {
            let loading = self.start_collecting(id);
            self.sources
                .fetch_liked_songs(id, plugin.clone(), Then::Group { by }, loading)?;
            self.sorting.set_pending(id, collection.clone());
            return Ok(());
        }
        let playlist = matches!(collection, Collection::Playlist { .. });
        let songs = self.sorting_songs(&collection)?;
        self.sorting
            .start(collection, by, songs, self.sources.ctx(), playlist, true)
            .map_err(CoreError::Other)?;
        self.sorting.publish(&self.shared);
        Ok(())
    }

    /// The songs of a library collection as AI Sorting reads them.
    fn sorting_songs(&self, collection: &Collection) -> Result<Vec<crate::ai_sorting::SongInput>, CoreError> {
        let from_track = |track: TrackRef, entry: Option<i64>, catalogue: Option<&jf_library::Track>| match (
            &track, catalogue,
        ) {
            (TrackRef::Source(t), _) => crate::ai_sorting::SongInput {
                title: t.title.clone(),
                artist: t.artist.clone(),
                album: t.album.clone(),
                track: track.clone(),
                entry,
                genres: Vec::new(),
                path: None,
            },
            (_, Some(t)) => crate::ai_sorting::SongInput {
                title: t.title.clone(),
                artist: t.artist.clone(),
                album: t.album.clone(),
                genres: t.genre.iter().cloned().collect(),
                path: Some(t.path.clone()),
                track: track.clone(),
                entry,
            },
            (TrackRef::File(path), None) => crate::ai_sorting::SongInput {
                title: path
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                artist: None,
                album: None,
                genres: Vec::new(),
                path: Some(path.clone()),
                track: track.clone(),
                entry,
            },
            (TrackRef::Library(_), None) => crate::ai_sorting::SongInput {
                title: String::new(),
                artist: None,
                album: None,
                genres: Vec::new(),
                path: None,
                track: track.clone(),
                entry,
            },
        };
        if let Collection::Playlist { id } = collection {
            let entries = self
                .library
                .playlist_entries(*id, 0, crate::ai_sorting::MAX_SONGS + 1)?;
            return Ok(entries
                .iter()
                .map(|e| {
                    from_track(
                        items::track_for(&e.item, e.track.as_ref()),
                        Some(e.entry_id),
                        e.track.as_ref(),
                    )
                })
                .collect());
        }
        let tracks = self.collection_tracks(collection)?;
        Ok(tracks
            .into_iter()
            .map(|t| {
                let catalogue = match &t {
                    TrackRef::Library(id) => self.library.track(*id).ok().flatten(),
                    _ => None,
                };
                from_track(t, None, catalogue.as_ref())
            })
            .collect())
    }

    /// Sort Playlist: the playlist's entries in the finished grouping's order.
    fn sort_playlist_by_groups(&mut self, playlist: i64) -> Result<(), CoreError> {
        self.sorting.require_pro().map_err(CoreError::Other)?;
        let grouping = self.sorting.finished().map_err(CoreError::Other)?;
        if grouping.collection != (Collection::Playlist { id: playlist }) || !grouping.can_sort_playlist {
            return Err(CoreError::Other(
                "the finished grouping is not of this playlist".into(),
            ));
        }
        let order: Vec<i64> = grouping
            .groups
            .iter()
            .flat_map(|g| g.songs.iter().filter_map(|s| s.entry))
            .collect();
        self.library
            .reorder_playlist(playlist, &order)
            .map_err(|e| match e {
                jf_library::LibraryError::PlaylistEntryNotFound { .. } => {
                    CoreError::Other("The playlist changed after it was grouped.".into())
                }
                e => e.into(),
            })?;
        self.library_changed();
        Ok(())
    }

    /// Make a Playlist for Each Group, with the names the app worded.
    fn make_group_playlists(
        &mut self,
        id: CommandId,
        names: Vec<crate::types::GroupName>,
    ) -> Result<(), CoreError> {
        self.sorting.require_pro().map_err(CoreError::Other)?;
        let grouping = self.sorting.finished().map_err(CoreError::Other)?;
        if !grouping.can_make_playlists {
            return Err(CoreError::Other(
                "these songs cannot be added to playlists".into(),
            ));
        }
        let named: std::collections::HashMap<&str, &str> = names
            .iter()
            .map(|n| (n.group.as_str(), n.name.as_str()))
            .collect();
        let mut planned = Vec::new();
        for group in &grouping.groups {
            let name = named
                .get(group.key.as_str())
                .map(|n| n.trim())
                .filter(|n| !n.is_empty())
                .ok_or_else(|| CoreError::Other(format!("no name for the group {:?}", group.key)))?;
            planned.push((
                name.to_owned(),
                group
                    .songs
                    .iter()
                    .map(|s| items::item_for(&s.track))
                    .collect::<Vec<_>>(),
            ));
        }
        for (name, entries) in planned {
            let playlist = self.library.create_playlist(&name)?;
            if !entries.is_empty() {
                self.library.add_to_playlist(playlist, &entries, None)?;
            }
            self.shared.emit(Event::PlaylistCreated {
                request: id,
                id: playlist,
            });
        }
        self.library_changed();
        Ok(())
    }

    /// Queues a fetched source collection (to play, perhaps its first pages);
    /// returns its queue entries when it plays.
    fn queue_collection(
        &mut self,
        plugin: &str,
        then: Then,
        result: Result<Vec<Item>, String>,
    ) -> Result<Option<Vec<u64>>, CoreError> {
        let items = result.map_err(CoreError::Other)?;
        match then {
            Then::Play {
                start: requested,
                shuffle,
            } => {
                let (tracks, start) = sources::collection_queue(plugin, &items, requested)?;
                self.radio_off();
                let uids = {
                    let mut q = self.shared.write_queue();
                    q.set_shuffle(shuffle);
                    if shuffle && requested == 0 {
                        // Shuffle with no song chosen: any song first.
                        q.set_items_from_any(tracks)
                    } else {
                        q.set_items(tracks, Some(start))?
                    }
                };
                self.resume_at = None;
                self.failures = 0;
                self.queue_changed();
                self.start_current()?;
                return Ok(Some(uids));
            }
            Then::Download { choices } => {
                let tracks: Vec<SourceTrack> = items
                    .iter()
                    .filter(|i| {
                        i.kind == jf_plugin_host::ItemKind::Track && i.playable && i.unplayable.is_none()
                    })
                    .map(|i| sources::source_track(plugin, i))
                    .collect();
                if tracks.is_empty() {
                    return Err(CoreError::Other("nothing to download".into()));
                }
                self.downloads
                    .add(tracks, self.sources.display_name(plugin), choices);
                self.pump_downloads();
                self.publish_downloads();
            }
            Then::AddToPlaylist { playlist } => {
                let entries: Vec<_> = sources::collection_songs(plugin, &items)?
                    .iter()
                    .map(items::item_for)
                    .collect();
                self.library.add_to_playlist(playlist, &entries, None)?;
                self.library_changed();
            }
            Then::Group { by } => {
                let songs: Vec<crate::ai_sorting::SongInput> = items
                    .iter()
                    .filter(|i| i.kind == jf_plugin_host::ItemKind::Track)
                    .map(|i| {
                        let track = sources::source_track(plugin, i);
                        crate::ai_sorting::SongInput {
                            title: track.title.clone(),
                            artist: track.artist.clone(),
                            album: track.album.clone(),
                            track: TrackRef::Source(track),
                            entry: None,
                            genres: Vec::new(),
                            path: None,
                        }
                    })
                    .collect();
                let remote = self.is_remote(plugin);
                let collection = self
                    .sorting
                    .take_pending()
                    .ok_or_else(|| CoreError::Other("the grouping was replaced".into()))?;
                self.sorting
                    .start(collection, by, songs, self.sources.ctx(), false, !remote)
                    .map_err(CoreError::Other)?;
                self.sorting.publish(&self.shared);
            }
            Then::Enqueue { play_next } => {
                let (tracks, _) = sources::collection_queue(plugin, &items, 0)?;
                {
                    let mut q = self.shared.write_queue();
                    if play_next {
                        q.insert_next(tracks);
                    } else {
                        q.append(tracks);
                    }
                }
                self.queue_changed();
                self.rearm();
            }
        }
        Ok(None)
    }

    /// More of a source collection that started playing joins its queue,
    /// unless the queue was replaced meanwhile. A failed page ends it; what
    /// came stays queued.
    fn collection_more(&mut self, id: CommandId, plugin: &str, items: &[Item], rest: Option<Rest>) {
        // An earlier collection's page: the one growing now goes on.
        let Some(mut growing) = self.growing.take_if(|g| g.request == id) else {
            return;
        };
        let tracks = sources::collection_more(plugin, items);
        let added = !tracks.is_empty();
        if added {
            growing
                .uids
                .extend(self.shared.write_queue().extend_arriving(tracks));
        }
        let asked = std::mem::take(&mut growing.asked);
        let mut go_on = false;
        match rest {
            None => {}
            Some(Rest::Coming) => self.growing = Some(growing),
            Some(Rest::Left(left)) => {
                growing.left = Some(left);
                self.growing = Some(growing);
                go_on = asked;
            }
        }
        if added {
            self.queue_changed();
            self.rearm();
        }
        if go_on {
            self.go_on_loading(true);
        }
    }

    /// Goes on with the list that plays, if its source did not answer the
    /// last time (ADR-0053): by itself with the next song and when the network
    /// is back, or because the person `asked` for it (Load the Rest, any
    /// Refresh). Asked while the list is read and nobody sees it, it goes on
    /// for the person once it turns out that something is left.
    fn go_on_loading(&mut self, asked: bool) {
        let Some(growing) = &mut self.growing else {
            return;
        };
        let Some(left) = &growing.left else {
            growing.asked |= asked && !growing.loading.is_shown();
            return;
        };
        if (asked || left.by_itself)
            && self
                .sources
                .go_on(growing.request, &left.reading, &growing.loading, asked)
        {
            growing.left = None;
        }
    }

    /// Stops the list that grows once none of its songs is queued.
    fn check_growing(&mut self) {
        let replaced = self.growing.as_ref().is_some_and(|growing| {
            let q = self.shared.read_queue();
            !growing.uids.iter().any(|uid| q.get(*uid).is_some())
        });
        if replaced && let Some(growing) = self.growing.take() {
            self.stop_loading(growing.request, &growing.loading);
        }
    }

    /// `CancelCollectionLoading`: stops the list that `request` loads,
    /// whatever it is for. What is queued stays.
    fn cancel_loading(&mut self, request: CommandId) {
        if self.gathering.as_ref().is_some_and(|(r, _)| *r == request) {
            self.stop_gathering();
        } else if let Some(growing) = self.growing.take_if(|g| g.request == request) {
            self.stop_loading(request, &growing.loading);
        } else if let Some(loading) = self.collecting.remove(&request) {
            self.stop_loading(request, &loading);
            self.sorting.drop_pending(request);
        }
    }

    /// Stops a list being read. The apps hear that it is over, if they show
    /// that it loads.
    fn stop_loading(&self, request: CommandId, loading: &Loading) {
        loading.cancel.cancel();
        if loading.is_shown() {
            self.shared.emit(Event::CollectionLoading(Arc::new(
                crate::types::CollectionLoadingUpdate {
                    request,
                    loaded: 0,
                    total: None,
                    limit: jf_plugin_host::gather::SONGS,
                    done: true,
                    capped: false,
                    notice: None,
                },
            )));
        }
    }

    /// What stops a list that is read for something else than playing it.
    fn start_collecting(&mut self, id: CommandId) -> Loading {
        let loading = Loading::default();
        self.collecting.insert(id, loading.clone());
        loading
    }

    // ---- publishing and persistence ----------------------------------

    fn publish_sources(&mut self, force: bool) {
        // Plugins came, went, were turned on or off, signed in or out. First
        // of all, as AI Lyrics and AI Sorting may set their plugin's model.
        let ai = self.ai.plugins_changed(self.pro.active(), false);
        let sorting = self.sorting.plugins_changed(self.pro.active(), false);
        let force = force | self.ai.take_model_named() | self.sorting.take_model_named();
        let lists = &mut self.source_lists;
        self.sources.publish(
            self.settings.allow_community_plugins,
            &self.shared,
            force,
            &mut |plugin, account| lists.unsupported(plugin, account),
        );
        self.sync_source_library();
        self.sync_for_you();
        if ai {
            self.ai.publish(&self.shared);
        }
        if sorting {
            self.sorting.publish(&self.shared);
        }
        self.refresh_look(false);
        // Settings tried for a plugin that went are dropped (ADR-0046).
        self.check_trial_plugin();
        // The sources Radio mixes may have changed (ADR-0035).
        self.publish_radio();
    }

    /// AI Lyrics or AI Sorting had their plugin's settings name another
    /// model: the sources show the settings.
    fn sources_follow_models(&mut self) {
        if self.ai.take_model_named() | self.sorting.take_model_named() {
            self.publish_sources(true);
        }
    }

    fn publish_playback(&mut self) {
        self.playback_version += 1;
        if let Some(engine) = &self.engine
            && self.awaiting_start.is_none()
        {
            self.anchor = engine.anchor();
        }
        if !self.is_active() {
            self.anchor.rate = 0.0;
        }
        let snap = PlaybackSnapshot {
            version: self.playback_version,
            status: self.status,
            anchor: self.anchor,
            volume: self.volume,
            eq: self.eq.clone(),
            replaygain_mode: self.rg_mode,
            preamp_db: self.preamp_db,
        };
        self.shared.update(|s| s.playback = snap.clone());
        self.shared.emit(Event::Playback(snap));
    }

    fn publish_queue(&mut self) {
        self.queue_version += 1;
        // Source songs show their links (ADR-0028 §3), each plugin looked up once.
        let mut links = items::RowLinks::new(self.shared.host(), self.shared.finished.clone());
        let snap = {
            let q = self.shared.read_queue();
            QueueSnapshot {
                version: self.queue_version,
                len: q.len(),
                position: q.position(),
                current: q.current().map(|e| items::queue_item(e, &mut links)),
                shuffle: q.is_shuffled(),
                repeat: q.repeat(),
                up_next: q
                    .up_next(UP_NEXT_WINDOW)
                    .into_iter()
                    .map(|e| items::queue_item(e, &mut links))
                    .collect(),
            }
        };
        self.shared.update(|s| s.queue = snap.clone());
        self.shared.emit(Event::Queue(snap));
    }

    fn queue_changed(&mut self) {
        self.check_growing();
        self.publish_queue();
        if self.config.persist_session && self.save_due.is_none() {
            self.save_due = Some(Instant::now() + SAVE_DEBOUNCE);
        }
    }

    fn set_now_playing(&mut self, now: Option<NowPlaying>) {
        let now = now.map(Arc::new);
        if now.is_none() {
            self.media_uid = None;
        }
        let cleared = now.is_none();
        if cleared {
            self.artwork_theme = None;
            self.lyrics_found = None;
        }
        self.shared.update(|s| {
            s.now_playing = now.clone();
            if cleared {
                s.lyrics = None;
                s.theme = None;
            }
        });
        self.shared.emit(Event::NowPlaying(now));
        if cleared {
            // With a fixed hue the colours stay; with the artwork's, shells
            // fall back to the default theme on NowPlaying(None).
            self.publish_theme(false);
        }
    }

    /// The theme to show: the artwork's, with the hue setting applied. With a
    /// fixed hue there is one even when nothing plays.
    fn current_theme(&self) -> Option<ThemeSnapshot> {
        let fixed = match self.shown_settings().hue_source {
            HueSource::Fixed { hue } if hue.is_finite() => Some(hue.rem_euclid(360.0)),
            _ => None,
        };
        match (&self.artwork_theme, fixed) {
            (Some(t), None) => Some((**t).clone()),
            (Some(t), Some(hue)) => Some(ThemeSnapshot {
                hue,
                from_artwork: false,
                light: jf_palette::resolve_theme(hue, jf_palette::Appearance::Light),
                dark: jf_palette::resolve_theme(hue, jf_palette::Appearance::Dark),
                ..(**t).clone()
            }),
            (None, Some(hue)) => Some(idle_theme(hue)),
            (None, None) => None,
        }
    }

    /// Publishes the current theme. `revert` also publishes the default theme
    /// when there is none (the hue setting went back to the artwork while
    /// nothing plays), so shells hear of the change.
    fn publish_theme(&mut self, revert: bool) {
        let theme = self
            .current_theme()
            .or_else(|| revert.then(|| idle_theme(jf_tokens::DEFAULT_HUE)))
            .map(Arc::new);
        if let Some(theme) = theme {
            self.shared.update(|s| s.theme = Some(theme.clone()));
            self.shared.emit(Event::Theme(theme));
        }
    }

    fn save_queue(&mut self) {
        self.save_due = None;
        if !self.config.persist_session {
            return;
        }
        if let Some(store) = &mut self.store {
            let q = self.shared.read_queue();
            if let Err(e) = store.save_queue(&q) {
                tracing::warn!("could not save the queue: {e}");
            }
        }
    }

    fn save_playback(&mut self) {
        if !self.config.persist_session {
            return;
        }
        let uid = self.shared.read_queue().current_uid();
        let position_ms = match self.resume_at {
            // Not played yet in this run: keep the restored position.
            Some((resume_uid, ms)) if !self.is_active() && Some(resume_uid) == uid => ms,
            _ => u64::try_from(self.position_us() / 1_000).unwrap_or(0),
        };
        if let Some(store) = &self.store {
            let state = PlaybackState {
                uid,
                position_ms,
                was_playing: self.status == Status::Playing,
            };
            if let Err(e) = store.save_playback(&state) {
                tracing::warn!("could not save the playback position: {e}");
            }
        }
    }

    fn save_setting<T: serde::Serialize>(&self, key: &str, value: &T) {
        if !self.config.persist_session {
            return;
        }
        if let Some(store) = &self.store
            && let Err(e) = store.set_setting(key, value)
        {
            tracing::warn!("could not save setting {key}: {e}");
        }
    }
}

impl Drop for Actor {
    fn drop(&mut self) {
        // Also on a panic: the worker holds a sender of its own queue (for the
        // folder watcher), so it stops only when told to.
        let _ = self.library_jobs.send(LibraryJob::Shutdown);
    }
}

/// The key the engine compares to join tracks of one album gaplessly while
/// crossfading others: `scope` (a library album id, or a folder) and the
/// album's names. No album tag, no key.
fn album_key(scope: Option<String>, album: Option<&str>, artist: Option<&str>) -> Option<String> {
    let album = album.map(str::trim).filter(|a| !a.is_empty())?;
    Some(format!(
        "{}\u{1f}{}\u{1f}{}",
        scope.unwrap_or_default(),
        album.to_lowercase(),
        artist.unwrap_or_default().trim().to_lowercase()
    ))
}

/// The theme of a fixed hue with nothing playing (no artwork, no backdrops).
fn idle_theme(hue: f32) -> ThemeSnapshot {
    ThemeSnapshot {
        uid: None,
        hue,
        from_artwork: false,
        light: jf_palette::resolve_theme(hue, jf_palette::Appearance::Light),
        dark: jf_palette::resolve_theme(hue, jf_palette::Appearance::Dark),
        backdrop_light: None,
        backdrop_dark: None,
        blurred_cover_light: None,
        blurred_cover_dark: None,
        fluid: jf_palette::fluid_palette_for_hue(hue),
    }
}

fn describe(track: &TrackRef) -> String {
    match track {
        TrackRef::Library(id) => format!("library track {id}"),
        TrackRef::File(path) => path.display().to_string(),
        TrackRef::Source(t) => format!("{} ({})", t.title, t.plugin),
    }
}

/// How far a queue entry is from playing.
enum Resolution {
    /// The engine can play it now.
    Ready(PlayItem),
    /// A source track whose stream URL its plugin is still resolving.
    Pending,
}

/// The engine's item for a source track: its stream, and an album key for
/// gapless joins inside one album of one source.
fn source_play_item(uid: u64, track: &SourceTrack, source: HttpSource) -> PlayItem {
    PlayItem {
        id: uid,
        source: MediaSource::Http(source),
        album: album_key(
            Some(track.plugin.clone()),
            track.album.as_deref(),
            track.artist.as_deref(),
        ),
        replaygain: None,
    }
}

// ---- v0.0.8: source libraries and downloads -----------------------------

impl Actor {
    /// The folder downloads go to: the one the person chose, else the app's
    /// default, else one the core works out.
    fn downloads_folder(&self) -> PathBuf {
        self.settings
            .downloads
            .folder
            .clone()
            .or_else(|| self.config.downloads_dir.clone())
            .unwrap_or_else(|| default_downloads_dir(&self.config.data_dir))
    }

    /// Publishes the `Downloads` slice.
    fn publish_downloads(&mut self) {
        self.downloads_version += 1;
        let paused = self.downloads_paused();
        let (items, bytes_used) = self.downloads.items(|plugin| self.sources.display_name(plugin));
        let snapshot = Arc::new(DownloadsSnapshot {
            version: self.downloads_version,
            folder: self.downloads_folder(),
            items,
            bytes_used,
            paused,
        });
        if self
            .shared
            .snapshot
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .downloads
            .as_ref()
            == snapshot.as_ref()
        {
            return;
        }
        self.shared.update(|s| s.downloads = snapshot.clone());
        self.shared.emit(Event::Downloads(snapshot));
    }

    /// Why queued downloads cannot run now.
    fn downloads_paused(&self) -> Option<DownloadsPaused> {
        crate::downloads::paused(
            self.network.online,
            self.network.metered,
            &self.settings.downloads,
        )
    }

    /// `Download`: a song, or every song of a collection (fetched first),
    /// from a source that offers downloads, with the Download sheet's
    /// `choices` when it asked (ADR-0041). Choices the person keeps become
    /// Settings › Downloads once the source can download.
    fn download(
        &mut self,
        request: CommandId,
        target: crate::types::DownloadTarget,
        choices: Option<crate::types::DownloadChoices>,
    ) -> Result<(), CoreError> {
        use crate::types::DownloadTarget;
        match target {
            DownloadTarget::Track {
                track: TrackRef::Source(track),
            } => {
                self.sources.check_download_song(&track)?;
                self.keep_download_choices(choices.as_ref());
                let source = self.sources.display_name(&track.plugin);
                self.downloads.add(vec![track], source, choices);
                self.pump_downloads();
                self.publish_downloads();
                Ok(())
            }
            DownloadTarget::Track { .. } => Err(CoreError::Other(
                "only songs from your sources can be downloaded".into(),
            )),
            DownloadTarget::Collection {
                plugin,
                id,
                item_kind,
            } => {
                self.sources.check_download(&plugin)?;
                self.keep_download_choices(choices.as_ref());
                let loading = self.start_collecting(request);
                self.sources.fetch_collection(
                    request,
                    plugin,
                    id,
                    item_kind,
                    Then::Download { choices },
                    loading,
                )
            }
        }
    }

    /// Use These Settings Next Time and Don't Ask Again (ADR-0041): the
    /// sheet's choices become Settings › Downloads, saved and published as
    /// `SetSettings` would.
    fn keep_download_choices(&mut self, choices: Option<&crate::types::DownloadChoices>) {
        if let Some(downloads) = choices.and_then(|c| c.settings_after(&self.settings.downloads)) {
            let settings = Settings {
                downloads,
                ..self.settings.clone()
            };
            self.apply_settings(settings);
        }
    }

    /// Starts queued downloads while the network lets them.
    fn pump_downloads(&mut self) {
        let paused = self.downloads_paused().is_some();
        let folder = self.downloads_folder();
        let ctx = self.sources.ctx();
        self.downloads
            .pump(ctx.as_ref(), &self.settings.downloads, &folder, paused, &self.tx);
    }

    /// The network or the settings changed: running downloads stop where
    /// they are while they must wait, and go on when they may.
    fn downloads_follow_network(&mut self) {
        if self.downloads_paused().is_some() {
            self.downloads.pause_all();
        } else {
            self.pump_downloads();
        }
    }

    /// A download's thread said something.
    fn on_download(&mut self, msg: crate::downloads::DownloadMsg) {
        use crate::downloads::DownloadMsg;
        let progress = matches!(msg, DownloadMsg::Progress { .. });
        let finished = match &msg {
            DownloadMsg::Finished { id, path, .. } => {
                let folder = self.downloads_folder();
                Some((
                    path.clone(),
                    self.downloads.folder_of(*id, &folder).unwrap_or(folder),
                ))
            }
            _ => None,
        };
        let offline = !self.network.online;
        if self.downloads.on_msg(msg, offline)
            && let Some((path, folder)) = finished
        {
            self.download_to_library(path, folder);
        }
        if !progress {
            self.pump_downloads();
        }
        self.publish_downloads();
    }

    /// A finished download joins the library: the folder it went to (the
    /// downloads folder, or one the Download sheet chose) becomes a library
    /// root (once), and later files are scanned.
    fn download_to_library(&mut self, path: PathBuf, folder: PathBuf) {
        let covered = self.downloads_roots.contains(&folder)
            || self
                .library
                .roots()
                .is_ok_and(|roots| roots.iter().any(|root| path.starts_with(root)));
        let job = if covered {
            LibraryJob::ScanPaths(vec![path])
        } else {
            self.downloads_roots.push(folder.clone());
            LibraryJob::AddRoot(CommandId(0), folder)
        };
        if let Err(e) = self.library_job(job) {
            tracing::warn!("could not add a download to the library: {e}");
        }
    }

    /// Removed downloads leave the library.
    fn forget_downloads(&mut self, paths: Vec<PathBuf>) {
        if !paths.is_empty()
            && let Err(e) = self.library_job(LibraryJob::ScanPaths(paths))
        {
            tracing::warn!("could not take removed downloads out of the library: {e}");
        }
    }

    /// `RefreshSourceLibrary`: reloads the lists of one source, or of every
    /// source the slice covers; meanwhile they show the kept ones, loading.
    fn refresh_source_library(&mut self, plugin: Option<&str>) -> Result<(), CoreError> {
        let covered: Vec<String> = self
            .sources
            .library_sources()
            .into_iter()
            .map(|(id, ..)| id)
            .collect();
        if let Some(plugin) = plugin
            && !covered.iter().any(|id| id == plugin)
        {
            return Err(CoreError::Other(format!(
                "{} has no likes or playlists to show (it is off, signed out, or does not list them)",
                self.sources.display_name(plugin)
            )));
        }
        for id in covered
            .iter()
            .filter(|id| plugin.is_none_or(|p| p == id.as_str()))
        {
            self.sources.fetch_library(id)?;
            self.source_lists.loading(id);
        }
        self.publish_source_library();
        Ok(())
    }

    /// Publishes the `SourceLibrary` slice: every source it covers, with its
    /// lists as kept (the core learns their items, to play and browse them).
    fn publish_source_library(&mut self) {
        self.source_lists.set_policies(self.content_policies());
        let mut sources = Vec::new();
        for (plugin, name, attribution) in self.sources.library_sources() {
            let lists =
                self.source_lists
                    .lists(&plugin, |item| self.sources.known_item(&plugin, item), unix_ms());
            sources.push(SourceLibrary {
                plugin,
                name,
                attribution,
                lists,
            });
        }
        self.library_sources = sources.iter().map(|s| s.plugin.clone()).collect();
        self.source_library_version += 1;
        let snapshot = Arc::new(SourceLibrarySnapshot {
            version: self.source_library_version,
            sources,
        });
        self.shared.update(|s| s.source_library = snapshot.clone());
        self.shared.emit(Event::SourceLibrary(snapshot));
        // Radio's liked songs come from these lists too (ADR-0035).
        self.publish_radio();
        self.check_refreshes();
    }

    /// After the `Sources` slice: the `SourceLibrary` slice follows when the
    /// sources it covers changed; the kept lists of a source that signed out
    /// or was uninstalled are deleted, and so are an account's when it
    /// signed out (ADR-0029 §1). A source whose active account changed shows
    /// that account's kept lists and refreshes them.
    fn sync_source_library(&mut self) {
        // What each source lets its lists keep: those of a source that keeps
        // nothing stay in memory, and what an older version wrote goes.
        self.source_lists.set_policies(self.content_policies());
        self.source_lists.delete_kept_nothing();
        let covered: Vec<String> = self
            .sources
            .library_sources()
            .into_iter()
            .map(|(id, ..)| id)
            .collect();
        for (plugin, account) in self.source_lists.kept() {
            let gone = if account.is_none() && !covered.contains(&plugin) {
                self.sources.library_gone(&plugin)
            } else {
                self.sources.account_gone(&plugin, account.as_deref())
            };
            if gone {
                self.source_lists.forget(&plugin, account.as_deref());
            }
        }
        let mut switched = false;
        for plugin in &covered {
            let account = self.sources.active_account(plugin);
            if self.source_lists.set_account(plugin, account.as_deref()) {
                switched = true;
                if self.sources.fetch_library(plugin).is_ok() {
                    self.source_lists.loading(plugin);
                }
            }
        }
        if switched || covered != self.library_sources || self.source_library_version == 0 {
            self.publish_source_library();
        }
    }

    // ---- CSV playlists and For You (ADR-0031) -----------------------------

    /// `ImportPlaylist` of a CSV file: read here, its songs found on a
    /// thread of its own (with its own library connection).
    fn import_csv(&mut self, id: CommandId, path: PathBuf) -> Result<(), CoreError> {
        let songs = crate::playlist_import::read_file(&path)?;
        let name = items::file_title(&path);
        let total = u32::try_from(songs.len()).unwrap_or(u32::MAX);
        let cancel = self.imports.begin(id, name.clone(), total);
        self.shared.emit(Event::PlaylistImport(Arc::new(
            crate::types::PlaylistImportUpdate {
                request: id,
                name,
                total,
                done: 0,
                found: 0,
                searching: false,
                finished: false,
                playlist: None,
                missing: Vec::new(),
            },
        )));
        let ctx = self.sources.ctx();
        let sources = ctx
            .as_deref()
            .map(crate::playlist_import::import_sources)
            .unwrap_or_default();
        let db = self.config.data_dir.join("library.sqlite");
        let cache = self.config.cache_dir.clone();
        let tx = self.tx.clone();
        let spawned = std::thread::Builder::new()
            .name("jf-import".into())
            .spawn(move || {
                let library = Library::open(&db, &cache)
                    .inspect_err(|e| tracing::warn!(error = %e, "an import could not open the library"))
                    .ok();
                crate::playlist_import::run(
                    id,
                    &songs,
                    library.as_ref(),
                    &sources,
                    ctx.as_ref(),
                    &cancel,
                    &|msg| {
                        let _ = tx.send(Msg::PlaylistImport(msg));
                    },
                );
            });
        if let Err(e) = spawned {
            self.imports.end(id);
            return Err(e.into());
        }
        Ok(())
    }

    /// A CSV import's progress, or its end: the playlist is made of the
    /// songs found (none when nothing was found).
    fn on_import(&mut self, msg: crate::playlist_import::ImportMsg) {
        use crate::playlist_import::ImportMsg;
        match msg {
            ImportMsg::Progress {
                request,
                done,
                found,
                searching,
            } => {
                if let Some((name, total)) = self.imports.get(request) {
                    self.shared.emit(Event::PlaylistImport(Arc::new(
                        crate::types::PlaylistImportUpdate {
                            request,
                            name,
                            total,
                            done,
                            found,
                            searching,
                            finished: false,
                            playlist: None,
                            missing: Vec::new(),
                        },
                    )));
                }
            }
            ImportMsg::Finished {
                request,
                found,
                missing,
            } => {
                let Some((name, total)) = self.imports.end(request) else {
                    return;
                };
                let playlist = if found.is_empty() {
                    None
                } else {
                    match self.make_imported(&name, &found) {
                        Ok(playlist) => Some(playlist),
                        Err(e) => {
                            self.shared.emit(Event::CommandFailed {
                                id: request,
                                error: e.to_string(),
                            });
                            return;
                        }
                    }
                };
                if let Some(playlist) = playlist {
                    self.library_changed();
                    self.shared.emit(Event::PlaylistCreated {
                        request,
                        id: playlist,
                    });
                }
                self.shared.emit(Event::PlaylistImport(Arc::new(
                    crate::types::PlaylistImportUpdate {
                        request,
                        name,
                        total,
                        done: total,
                        found: u32::try_from(found.len()).unwrap_or(u32::MAX),
                        searching: false,
                        finished: true,
                        playlist,
                        missing,
                    },
                )));
            }
        }
    }

    /// A playlist named `name` of the songs an import found, all or nothing.
    fn make_imported(&self, name: &str, found: &[TrackRef]) -> Result<i64, CoreError> {
        let playlist = self.library.create_playlist(name)?;
        let entries: Vec<_> = found.iter().map(items::item_for).collect();
        if let Err(e) = self.library.add_to_playlist(playlist, &entries, None) {
            let _ = self.library.delete_playlist(playlist);
            return Err(e.into());
        }
        Ok(playlist)
    }

    /// What each installed source lets the core keep of its items
    /// (ADR-0037).
    fn content_policies(&self) -> crate::keep::Policies {
        self.sources
            .ctx()
            .map(|ctx| crate::keep::Policies::of_host(&ctx.host))
            .unwrap_or_default()
    }

    /// The sources For You covers now. For You also learns what each source
    /// lets it keep (ADR-0037).
    fn for_you_covered(&mut self) -> Vec<crate::for_you::Covered> {
        let Some(ctx) = self.sources.ctx() else {
            return Vec::new();
        };
        self.for_you
            .set_policies(crate::keep::Policies::of_host(&ctx.host));
        crate::for_you::covered(&ctx)
    }

    // ---- Refresh and whole lists (ADR-0044) ----------------------------

    /// `Refresh`: reloads what the page shows, past what the core keeps for
    /// it; `Event::Refreshed` follows once every part has answered.
    fn refresh(&mut self, id: CommandId, page: crate::types::RefreshPage) -> Result<(), CoreError> {
        use crate::types::RefreshPage;
        self.go_on_loading(true);
        match page {
            // The library's own lists: the apps read them again.
            RefreshPage::Songs | RefreshPage::Home { for_you: false } => self.refreshed(id, None),
            RefreshPage::Playlist { id: playlist } => {
                self.require_playlist(playlist)?;
                self.refreshed(id, None);
            }
            RefreshPage::Album { id: album } => {
                if self.library.album(album)?.is_none() {
                    return Err(CoreError::Other(format!("there is no album {album}")));
                }
                self.refreshed(id, None);
            }
            RefreshPage::Artist { id: artist } => {
                if self.library.artist(artist)?.is_none() {
                    return Err(CoreError::Other(format!("there is no artist {artist}")));
                }
                self.refreshed(id, None);
            }
            RefreshPage::ForYou | RefreshPage::Home { for_you: true } => {
                let covered = self.for_you_covered();
                for source in &covered {
                    self.refresh_plugin(&source.plugin);
                }
                let start = self.for_you.refresh_everything(&covered, unix_ms());
                self.start_for_you(start);
                self.refreshes.push(PendingRefresh {
                    request: id,
                    for_you: true,
                    lists: Vec::new(),
                });
                // For You shows Radio, whose liked songs need the sources' lists.
                self.refresh_unloaded_likes();
                self.publish_for_you();
            }
            RefreshPage::Albums | RefreshPage::Artists | RefreshPage::Playlists | RefreshPage::Favourites => {
                let mut lists = Vec::new();
                for (plugin, ..) in self.sources.library_sources() {
                    self.refresh_plugin(&plugin);
                    match self.sources.fetch_library(&plugin) {
                        Ok(()) => {
                            self.source_lists.loading(&plugin);
                            lists.push(plugin);
                        }
                        Err(e) => tracing::info!(%plugin, "its lists could not be refreshed: {e}"),
                    }
                }
                self.refreshes.push(PendingRefresh {
                    request: id,
                    for_you: false,
                    lists,
                });
                self.publish_source_library();
            }
            RefreshPage::Search { query, scope } => {
                for (plugin, _) in self.sources.search_plugins() {
                    self.refresh_plugin(&plugin);
                }
                self.search(id, query, &scope, true)?;
            }
            RefreshPage::Discover { source } => {
                self.refresh_plugin(&source);
                self.discover(id, source, true)?;
            }
            RefreshPage::Source {
                plugin,
                node,
                item_kind,
            } => self.sources.refresh_browse(id, plugin, node, item_kind)?,
        }
        Ok(())
    }

    /// A Refresh asks the service: nothing that its plugin keeps in memory
    /// answers it (ADR-0053).
    fn refresh_plugin(&self, plugin: &str) {
        if let Some(host) = self.shared.host() {
            host.refresh(plugin);
        }
    }

    fn refreshed(&self, request: CommandId, error: Option<String>) {
        self.shared.emit(Event::Refreshed { request, error });
    }

    /// Ends the refreshes whose parts have all answered: For You loads
    /// nothing more, and none of their sources' lists is loading.
    fn check_refreshes(&mut self) {
        if self.refreshes.is_empty() {
            return;
        }
        let for_you_busy = self.for_you.busy();
        let pending = std::mem::take(&mut self.refreshes);
        for refresh in pending {
            let waiting = (refresh.for_you && for_you_busy)
                || refresh
                    .lists
                    .iter()
                    .any(|plugin| self.source_lists.loading_any(plugin));
            if waiting {
                self.refreshes.push(refresh);
                continue;
            }
            let error = if refresh.for_you {
                self.for_you.first_error()
            } else {
                refresh
                    .lists
                    .iter()
                    .find_map(|plugin| self.source_lists.first_error(plugin))
            };
            self.refreshed(refresh.request, error);
        }
    }

    /// A source's list is to replace the queue: what stops it, and it is the
    /// one gathering now.
    fn start_gathering(&mut self, id: CommandId) -> Loading {
        let loading = Loading::default();
        self.gathering = Some((id, loading.clone()));
        loading
    }

    /// Stops the list on its way to the queue, if there is one: the queue
    /// stays as it is.
    fn stop_gathering(&mut self) {
        if let Some((request, loading)) = self.gathering.take() {
            self.stop_loading(request, &loading);
        }
    }

    /// `RefreshForYou`: loads what is stale, or one source at once; the
    /// slice goes out at once with what is kept.
    fn refresh_for_you(&mut self, plugin: Option<&str>) -> Result<(), CoreError> {
        let covered = self.for_you_covered();
        if let Some(plugin) = plugin
            && !covered.iter().any(|c| c.plugin == plugin)
        {
            return Err(CoreError::Other(format!(
                "{} has no recommendations to show (it is off, signed out, or does not recommend)",
                self.sources.display_name(plugin)
            )));
        }
        let newest = self
            .library
            .recently_played(1)
            .ok()
            .and_then(|plays| plays.first().and_then(|p| p.last_played_ms));
        let start = self.for_you.refresh(plugin, &covered, newest, unix_ms());
        self.start_for_you(start);
        self.publish_for_you();
        // For You shows Radio: its liked songs need the sources' lists.
        if plugin.is_none() {
            self.refresh_unloaded_likes();
        }
        Ok(())
    }

    /// Starts the helper threads a refresh asked for.
    fn start_for_you(&mut self, start: crate::for_you::Start) {
        use crate::for_you::ForYouMsg;
        let ctx = self.sources.ctx();
        for (plugin, account) in start.sources {
            let Some(ctx) = ctx.clone() else {
                let active = self.sources.active_account(&plugin);
                let result = Err("online sources are not available".to_owned());
                self.for_you
                    .on_source(&plugin, account, result, active.as_deref(), unix_ms());
                continue;
            };
            let tx = self.tx.clone();
            let (name, asked) = (plugin.clone(), account.clone());
            let spawned = std::thread::Builder::new()
                .name("jf-for-you".into())
                .spawn(move || {
                    let result = crate::for_you::fetch_source(&ctx, &name);
                    let _ = tx.send(Msg::ForYou(ForYouMsg::Source {
                        plugin: name,
                        account: asked,
                        result,
                    }));
                });
            if let Err(e) = spawned {
                let active = self.sources.active_account(&plugin);
                self.for_you
                    .on_source(&plugin, account, Err(e.to_string()), active.as_deref(), unix_ms());
            }
        }
        if start.because {
            let db = self.config.data_dir.join("library.sqlite");
            let cache = self.config.cache_dir.clone();
            let tx = self.tx.clone();
            let spawned = std::thread::Builder::new()
                .name("jf-for-you".into())
                .spawn(move || {
                    let (shelves, from_ms) = match Library::open(&db, &cache) {
                        Ok(library) => crate::for_you::make_because(&library, ctx.as_deref()),
                        Err(e) => {
                            tracing::warn!(error = %e, "Because You Played could not open the library");
                            (Vec::new(), None)
                        }
                    };
                    let _ = tx.send(Msg::ForYou(ForYouMsg::Because { shelves, from_ms }));
                });
            if spawned.is_err() {
                self.for_you.on_because(Vec::new(), None, unix_ms());
            }
        }
    }

    /// A For You helper thread answered.
    fn on_for_you(&mut self, msg: crate::for_you::ForYouMsg) {
        use crate::for_you::ForYouMsg;
        // What each source lets For You keep, before its answer is kept.
        if let Some(ctx) = self.sources.ctx() {
            self.for_you
                .set_policies(crate::keep::Policies::of_host(&ctx.host));
        }
        match msg {
            ForYouMsg::Source {
                plugin,
                account,
                result,
            } => {
                let active = self.sources.active_account(&plugin);
                self.for_you
                    .on_source(&plugin, account, result, active.as_deref(), unix_ms());
            }
            ForYouMsg::Because { shelves, from_ms } => self.for_you.on_because(shelves, from_ms, unix_ms()),
        }
        self.publish_for_you();
    }

    fn publish_for_you(&mut self) {
        let covered = self.for_you_covered();
        let ctx = self.sources.ctx();
        let snapshot = self
            .for_you
            .snapshot(&covered, &self.library, ctx.as_deref(), unix_ms());
        self.shared.emit(Event::ForYou(Arc::new(snapshot)));
        self.check_refreshes();
    }

    /// After the `Sources` slice, once For You has been asked for: a
    /// signed-out account's shelf goes, and a source whose active account
    /// changed shows that account's kept shelf and loads it again.
    fn sync_for_you(&mut self) {
        if !self.for_you.shown() {
            return;
        }
        let sources = &self.sources;
        self.for_you
            .prune(&|plugin, account| sources.account_gone(plugin, account));
        let covered = self.for_you_covered();
        let (changed, switched) = self.for_you.covered_changed(&covered);
        for plugin in &switched {
            self.for_you.account_switched(plugin);
            let start = self.for_you.refresh(Some(plugin), &covered, None, unix_ms());
            self.start_for_you(start);
        }
        if changed {
            self.publish_for_you();
        }
    }

    /// Save as Playlist…: the songs of a source playlist became a Jellyfesh
    /// playlist (as the source's items).
    fn save_playlist_copy(
        &mut self,
        request: CommandId,
        plugin: &str,
        name: &str,
        result: Result<Vec<Item>, String>,
    ) -> Result<(), CoreError> {
        let found = result.map_err(CoreError::Other)?;
        let entries: Vec<_> = found
            .iter()
            .map(|i| items::item_for(&TrackRef::Source(sources::source_track(plugin, i))))
            .collect();
        let playlist = self.library.create_playlist(name)?;
        let added = if entries.is_empty() {
            Ok(Vec::new())
        } else {
            self.library.add_to_playlist(playlist, &entries, None)
        };
        self.library_changed();
        self.shared.emit(Event::PlaylistCreated {
            request,
            id: playlist,
        });
        added?;
        Ok(())
    }
}

/// A random number below `n` (0 when `n` is 0 or 1).
fn random_below(n: usize) -> usize {
    use std::hash::{BuildHasher, RandomState};
    if n < 2 {
        return 0;
    }
    let random = RandomState::new().hash_one(std::time::SystemTime::now());
    usize::try_from(random % n as u64).unwrap_or(0)
}

/// The downloads folder when the app passes none: `Jellyfesh` in
/// `$XDG_MUSIC_DIR`, else in `Music` in the home folder, else
/// `<data_dir>/Downloads`.
fn default_downloads_dir(data_dir: &Path) -> PathBuf {
    let music = std::env::var_os("XDG_MUSIC_DIR")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            std::env::var_os("HOME")
                .or_else(|| std::env::var_os("USERPROFILE"))
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .map(|home| home.join("Music"))
        });
    match music {
        Some(music) => music.join("Jellyfesh"),
        None => data_dir.join("Downloads"),
    }
}

// ---- v0.0.7: Pro, the look, AI Lyrics, updates, Discover and details ---

impl Actor {
    fn publish_pro(&mut self) {
        let snapshot = Arc::new(self.pro.snapshot());
        self.shared.update(|s| s.pro = snapshot.clone());
        self.shared.emit(Event::Pro(snapshot));
    }

    /// Pro started or stopped: the plugin host, AI Lyrics and the look follow.
    fn pro_changed(&mut self) {
        let active = self.pro.active();
        if let Some(host) = self.shared.host() {
            host.set_pro(active);
        }
        self.publish_pro();
        if self.ai.plugins_changed(active, false) {
            self.ai.publish(&self.shared);
        }
        if self.sorting.plugins_changed(active, false) {
            self.sorting.publish(&self.shared);
        }
        self.sources_follow_models();
        // Keep chosen while it needed Pro: kept now that Pro is active (ADR-0046).
        self.keep_waiting_trial();
        self.refresh_look(false);
        // The glass style, the Fluid backdrop and the vinyl record need Pro,
        // with or without an appearance plugin (ADR-0039, ADR-0038 §4).
        self.republish_look();
        // Whether keeping the looks tried needs Pro follows Pro.
        if self.trial.is_some() {
            self.publish_trial();
        }
    }

    /// Enter Code (ADR-0032) or something with an account (ADR-0057): what can't
    /// be right fails at once, and the slice says why; anything else waits for
    /// its answer, and a refusal fails the command then.
    fn pro_step(
        &mut self,
        step: impl FnOnce(&mut crate::pro::Pro) -> Result<Option<crate::pro::CodeRead>, String>,
    ) -> Result<(), CoreError> {
        match step(&mut self.pro) {
            Ok(read) => {
                self.pro_settled(read);
                Ok(())
            }
            Err(error) => {
                self.publish_pro();
                Err(CoreError::Other(error))
            }
        }
    }

    /// The code thread's answer, or one made at once when it cannot run.
    fn on_pro_read(&mut self, read: crate::pro::CodeRead) {
        let refused = self.pro.on_read(read);
        self.pro_changed();
        if let Some((id, error)) = refused {
            self.shared.emit(Event::CommandFailed { id, error });
        }
    }

    /// After a Pro step that may have started a read: publishes, and applies
    /// an answer that came at once.
    fn pro_settled(&mut self, read: Option<crate::pro::CodeRead>) {
        match read {
            Some(read) => self.on_pro_read(read),
            None => self.pro_changed(),
        }
    }

    fn check_for_updates(&mut self) -> Result<(), CoreError> {
        if self.config.distribution != crate::types::Distribution::Direct {
            return Err(CoreError::Other(
                "this edition of Jellyfesh is updated by its store or package manager".into(),
            ));
        }
        match &self.update {
            Some(update) => {
                let _ = update.send(crate::update::UpdateMsg::CheckNow);
                Ok(())
            }
            None => Err(CoreError::Other("the update check is not running".into())),
        }
    }

    /// Asks the appearance plugin for its look when it, its version or Pro
    /// changed (`force`: its settings changed); without one, or without Pro,
    /// the look goes back to the defaults.
    fn refresh_look(&mut self, force: bool) {
        let host = self.shared.host();
        let found = if self.pro.active() {
            host.as_ref().and_then(|host| {
                host.plugins()
                    .into_iter()
                    .find(|p| p.enabled && p.capabilities.contains(&jf_plugin_host::Capability::Appearance))
                    .map(|p| (p.id, p.version))
            })
        } else {
            None
        };
        if !force && found == self.look.plugin {
            return;
        }
        self.look.plugin.clone_from(&found);
        self.look.generation += 1;
        let (Some((plugin, _)), Some(host)) = (found, host) else {
            self.publish_look(None, None);
            return;
        };
        // Its font and its shortcut keys are read here, from its settings
        // (plugin API 1.6 and 1.7).
        self.look.choices = host
            .plugin(&plugin)
            .map(|info| crate::look::PluginChoices::read(&info.settings_schema_text, &info.settings))
            .unwrap_or_default();
        let (generation, tx) = (self.look.generation, self.tx.clone());
        let spawned = thread::Builder::new().name("jf-look".into()).spawn(move || {
            let result = match host.appearance_look(&plugin).recv_timeout(LOOK_WAIT) {
                Ok(Ok(look)) => Ok(look),
                Ok(Err(e)) => Err(e.to_string()),
                Err(_) => Err("the plugin did not answer in time".into()),
            };
            let _ = tx.send(Msg::Look {
                generation,
                plugin,
                result,
            });
        });
        if spawned.is_err() {
            self.publish_look(None, None);
        }
    }

    fn on_look(&mut self, generation: u64, plugin: &str, result: Result<jf_plugin_host::Look, String>) {
        if generation != self.look.generation {
            return;
        }
        match result {
            Ok(look) => self.publish_look(Some(&look), Some(plugin)),
            Err(error) => {
                tracing::warn!(%plugin, %error, "no look from the appearance plugin");
                self.publish_look(None, None);
            }
        }
    }

    fn publish_look(&mut self, look: Option<&jf_plugin_host::Look>, plugin: Option<&str>) {
        self.look.last = look.cloned().zip(plugin.map(str::to_owned));
        self.republish_look();
    }

    /// Publishes the `Look` slice again from the plugin's last look, the
    /// settings and Pro (ADR-0039: the glass style and the backdrop follow
    /// the settings, and need Pro; ADR-0038 §4: so does the vinyl record).
    fn republish_look(&mut self) {
        self.look.version += 1;
        let snapshot = Arc::new(self.resolved_look(self.look.version));
        self.shared.update(|s| s.look = snapshot.clone());
        self.shared.emit(Event::Look(snapshot));
    }

    /// A plugin's settings changed: AI Lyrics asks for its plan again, AI
    /// Sorting takes its new key (and asks for its plan again), the look for
    /// the look.
    fn plugin_settings_changed(&mut self, plugin: &str) {
        if self.ai.plugin() == Some(plugin) {
            self.ai.refresh_plan();
            self.ai.publish(&self.shared);
        }
        // AI Sorting's settings are part of the key its verdicts are
        // remembered under, so the key is taken again (asking for the plan
        // too); the commands that change settings publish the sources first,
        // which has usually done it already.
        if self.sorting.plugin() == Some(plugin) && self.sorting.plugins_changed(self.pro.active(), false) {
            self.sorting.publish(&self.shared);
        }
        if self.look.plugin.as_ref().is_some_and(|(id, _)| id == plugin) {
            self.refresh_look(true);
        }
    }

    fn on_ai_lyrics(&mut self, msg: crate::ai_lyrics::AiMsg) {
        let outcome = self.ai.on_message(msg);
        self.sources_follow_models();
        self.ai.publish(&self.shared);
        self.made_lyrics_changed(outcome);
    }

    /// Made lyrics came or went for a song: when it plays, its lyrics are
    /// looked up again.
    fn made_lyrics_changed(&mut self, outcome: crate::ai_lyrics::Outcome) {
        let Some(identity) = outcome.made else {
            return;
        };
        let Some(item) = self.shared.read_queue().current() else {
            return;
        };
        if self.song_identity(&item.track).as_deref() != Some(identity.as_str()) {
            return;
        }
        let now = self.shared.snapshot().now_playing.clone();
        if let Some(now) = now.filter(|n| n.uid == item.uid)
            && let Some(job) = self.media_job(&item, &now)
        {
            self.media_uid = Some(item.uid);
            let _ = self.media_jobs.send(job);
        }
    }

    /// What identifies a song's made lyrics.
    fn song_identity(&self, track: &TrackRef) -> Option<String> {
        let path = match track {
            TrackRef::Library(id) => self.library.track(*id).ok().flatten().map(|t| t.path),
            TrackRef::File(_) | TrackRef::Source(_) => None,
        };
        crate::made::identity(track, path.as_deref())
    }

    /// A song to make lyrics for: the one playing, or a library song.
    fn lyrics_song(&self, song: &crate::types::SongRef) -> Result<crate::ai_lyrics::Song, CoreError> {
        use crate::ai_lyrics::{Song, SongAudio};
        let other = |text: &str| CoreError::Other(text.into());
        let (uid, track, text) = match song {
            crate::types::SongRef::Current => {
                if self.remote.is_some() {
                    return Err(other(
                        "AI Lyrics cannot make lyrics for a song playing on another device",
                    ));
                }
                let item = self
                    .shared
                    .read_queue()
                    .current()
                    .ok_or_else(|| other("nothing is playing"))?;
                // Plain lyrics the song has are the plugin's to time.
                let text = self.shared.snapshot().lyrics.as_ref().and_then(|l| {
                    let doc = l.doc.as_ref().filter(|_| l.uid == item.uid)?;
                    let made = matches!(l.source, Some(LyricsSource::Made { .. }));
                    (doc.timing == jf_lyrics::Timing::Unsynced && !made).then(|| {
                        doc.lines
                            .iter()
                            .map(|line| line.text.as_str())
                            .collect::<Vec<_>>()
                            .join("\n")
                    })
                });
                (Some(item.uid), item.track.clone(), text)
            }
            crate::types::SongRef::Library { id } => (None, TrackRef::Library(*id), None),
        };
        let song = match &track {
            TrackRef::Library(id) => {
                let found = self
                    .library
                    .track(*id)?
                    .ok_or_else(|| other("that song is not in the library"))?;
                Song {
                    identity: crate::made::identity(&track, Some(&found.path)).unwrap_or_default(),
                    title: found.title,
                    artist: found.artist,
                    album: found.album,
                    duration_ms: found.duration_ms,
                    text,
                    language: None,
                    audio: SongAudio::File(found.path),
                    uid,
                    library_id: Some(*id),
                }
            }
            TrackRef::File(path) => {
                let tags = jf_library::read_file_tags(path, false).ok();
                Song {
                    identity: crate::made::identity(&track, None).unwrap_or_default(),
                    title: tags
                        .as_ref()
                        .and_then(|t| t.title.clone())
                        .unwrap_or_else(|| items::file_title(path)),
                    artist: tags.as_ref().and_then(|t| t.artist.clone()),
                    album: tags.as_ref().and_then(|t| t.album.clone()),
                    duration_ms: tags.as_ref().and_then(|t| t.duration_ms),
                    text,
                    language: None,
                    audio: SongAudio::File(path.clone()),
                    uid,
                    library_id: None,
                }
            }
            TrackRef::Source(source) => {
                let ctx = self
                    .sources
                    .ctx()
                    .ok_or_else(|| other("online sources are off"))?;
                let info = ctx
                    .host
                    .plugin(&source.plugin)
                    .ok_or_else(|| other("the song's source is not installed"))?;
                if info.playback_mode != jf_plugin_host::PlaybackMode::Stream
                    || !info
                        .capabilities
                        .contains(&jf_plugin_host::Capability::ResolveStream)
                {
                    return Err(CoreError::Other(format!(
                        "AI Lyrics cannot read the songs {} plays in its own app",
                        info.name
                    )));
                }
                if !info.content_policy.ai_processing {
                    // Its terms keep its songs out of AI (ADR-0035): never sent, never made.
                    return Err(CoreError::Other(format!(
                        "{} doesn't allow AI features to use its songs",
                        info.name
                    )));
                }
                Song {
                    identity: crate::made::identity(&track, None).unwrap_or_default(),
                    title: source.title.clone(),
                    artist: source.artist.clone(),
                    album: source.album.clone(),
                    duration_ms: source.duration_ms,
                    text,
                    language: None,
                    audio: SongAudio::Source {
                        plugin: source.plugin.clone(),
                        item: Box::new(ctx.track_item(source)),
                    },
                    uid,
                    library_id: None,
                }
            }
        };
        Ok(song)
    }

    /// When the AI Lyrics plugin makes lyrics by itself: a song that started
    /// without synced lyrics (and without made ones) gets a job, once.
    fn consider_automatic_lyrics(&mut self, lyrics: &LyricsSnapshot) {
        if self.auto_lyrics == Some(lyrics.uid) || !self.ai.automatic() {
            return;
        }
        let synced = lyrics
            .doc
            .as_ref()
            .is_some_and(|d| d.timing != jf_lyrics::Timing::Unsynced);
        let made = matches!(lyrics.source, Some(LyricsSource::Made { .. }));
        if synced || made {
            return;
        }
        self.auto_lyrics = Some(lyrics.uid);
        let Ok(song) = self.lyrics_song(&crate::types::SongRef::Current) else {
            return;
        };
        if self.ai.made().has(&song.identity) || self.ai.busy_with(&song.identity) {
            return;
        }
        match self.ai.make(song) {
            Ok(_) => self.ai.publish(&self.shared),
            Err(error) => tracing::debug!(%error, "no automatic lyrics"),
        }
    }

    /// Starts the restored queue where it was, when the person asked for that
    /// (Settings: resume on launch) and the session was restored.
    fn resume_on_launch(&mut self) {
        if !(self.config.restore_session && self.config.resume_on_start && self.settings.resume_on_launch)
            || self.resume_at.is_none()
        {
            return;
        }
        let Some(item) = self.shared.read_queue().current() else {
            return;
        };
        // A service's own player is not started by itself.
        if let TrackRef::Source(track) = &item.track
            && self.sources.is_remote(&track.plugin)
        {
            return;
        }
        if let Err(e) = self.play() {
            tracing::warn!("could not resume playback: {e}");
        }
    }

    /// `Discover`, or with `fresh` its page's Refresh (ADR-0044): no kept
    /// page first, the fresh one always (a failure keeps the shelves shown
    /// last, with the error), then `Event::Refreshed`.
    fn discover(&mut self, id: CommandId, source: String, fresh: bool) -> Result<(), CoreError> {
        if source == sources::LIBRARY {
            let page = crate::discover::library_page(&self.library, id, unix_ms());
            let error = page.error.clone();
            self.shared.emit(Event::Discover(Arc::new(page)));
            if fresh {
                self.refreshed(id, error);
            }
            return Ok(());
        }
        let ctx = self
            .sources
            .ctx()
            .ok_or_else(|| CoreError::Other("online sources are off".into()))?;
        if ctx.host.plugin(&source).is_none() {
            return Err(CoreError::Other(format!("the source {source} is not installed")));
        }
        let shared = self.shared.clone();
        thread::Builder::new().name("jf-discover".into()).spawn(move || {
            use crate::discover::{KeptPage, page_of, source_shelves};
            // The page shown last, at once (ADR-0037); then the fresh one, when
            // it differs. A refresh that fails leaves the last page showing.
            let info = ctx.host.plugin(&source);
            let kept = info.as_ref().and_then(|info| ctx.kept_pages.get(info, unix_ms()));
            if let Some(kept) = kept.as_ref().filter(|_| !fresh) {
                shared.emit(Event::Discover(Arc::new(page_of(
                    &ctx,
                    &source,
                    id,
                    &kept.shelves,
                ))));
            }
            let (shelves, error) = source_shelves(&ctx, &source);
            if fresh {
                // A refresh that fails keeps the page shown last, saying why.
                let shown = match (&error, &kept) {
                    (Some(_), Some(kept)) => &kept.shelves,
                    _ => &shelves,
                };
                let mut page = page_of(&ctx, &source, id, shown);
                page.error.clone_from(&error);
                shared.emit(Event::Discover(Arc::new(page)));
                if error.is_none()
                    && let Some(info) = &info
                {
                    ctx.kept_pages.put(
                        info,
                        KeptPage {
                            shelves,
                            at_ms: unix_ms(),
                        },
                    );
                }
                shared.emit(Event::Refreshed { request: id, error });
                return;
            }
            if error.is_none()
                && let Some(info) = &info
            {
                ctx.kept_pages.put(
                    info,
                    KeptPage {
                        shelves: shelves.clone(),
                        at_ms: unix_ms(),
                    },
                );
            }
            let shown = kept.is_some_and(|kept| error.is_some() || kept.shelves == shelves);
            if !shown {
                let mut page = page_of(&ctx, &source, id, &shelves);
                page.error = error;
                shared.emit(Event::Discover(Arc::new(page)));
            }
        })?;
        Ok(())
    }

    fn details(&mut self, id: CommandId, item: crate::types::ItemRef) -> Result<(), CoreError> {
        use crate::details::{LocalSong, SourceRequest};
        use crate::types::{DetailsPage, Fact, FactKey, ItemRef};
        let not_found = || CoreError::Other("that is not in the library".into());
        // The large thumbnail is found here and made off the actor (ADR-0037).
        let large =
            |hash: Option<&str>| hash.and_then(|h| self.library.thumbnail_job(h, 1024).ok().flatten());
        match &item {
            ItemRef::Track { id: track } => {
                let found = self.library.track(*track)?.ok_or_else(not_found)?;
                let image = large(found.artwork_hash.as_deref());
                crate::details::local_song(
                    self.shared.clone(),
                    id,
                    LocalSong {
                        item: item.clone(),
                        path: found.path,
                        title: Some(found.title),
                        artist: found.artist,
                        image,
                    },
                )?;
            }
            ItemRef::File { path } => crate::details::local_song(
                self.shared.clone(),
                id,
                LocalSong {
                    item: item.clone(),
                    path: path.clone(),
                    title: None,
                    artist: None,
                    image: None,
                },
            )?,
            ItemRef::Album { id: album } => {
                let found = self.library.album(*album)?.ok_or_else(not_found)?;
                let tracks = self.library.album_tracks(*album)?;
                let genre = tracks.iter().find_map(|t| t.genre.clone());
                let mut facts = Vec::new();
                if let Some(year) = found.year {
                    facts.push(Fact {
                        key: FactKey::Released,
                        value: year.to_string(),
                    });
                }
                if let Some(genre) = genre {
                    facts.push(Fact {
                        key: FactKey::Genre,
                        value: genre,
                    });
                }
                let image = large(found.artwork_hash.as_deref());
                let mut page = DetailsPage {
                    request: id,
                    item: item.clone(),
                    title: found.title,
                    subtitle: found.album_artist,
                    description: None,
                    image: None,
                    facts,
                    technical: None,
                    comment_count: None,
                    attribution: None,
                    error: None,
                };
                match image {
                    Some(jf_library::ThumbnailJob::Ready(path)) => page.image = Some(ArtworkRef::File(path)),
                    Some(job) => {
                        let shared = self.shared.clone();
                        thread::Builder::new().name("jf-details".into()).spawn(move || {
                            page.image = job.make().ok().map(ArtworkRef::File);
                            shared.emit(Event::Details(Arc::new(page)));
                        })?;
                        return Ok(());
                    }
                    None => {}
                }
                self.shared.emit(Event::Details(Arc::new(page)));
            }
            ItemRef::Artist { id: artist } => {
                let found = self.library.artist(*artist)?.ok_or_else(not_found)?;
                let page = DetailsPage {
                    request: id,
                    item: item.clone(),
                    title: found.name,
                    subtitle: None,
                    description: None,
                    image: None,
                    facts: Vec::new(),
                    technical: None,
                    comment_count: None,
                    attribution: None,
                    error: None,
                };
                self.shared.emit(Event::Details(Arc::new(page)));
            }
            ItemRef::Source {
                plugin,
                item_kind,
                id: item_id,
            } => {
                let ctx = self
                    .sources
                    .ctx()
                    .ok_or_else(|| CoreError::Other("online sources are off".into()))?;
                let host_item = ctx.item(plugin, item_id, crate::remote::host_kind(*item_kind));
                // The song playing: what the engine decoded.
                let now = self.shared.snapshot().now_playing.clone();
                let technical = now.as_ref().and_then(|now| match &now.track {
                    TrackRef::Source(t) if &t.plugin == plugin && &t.id == item_id => {
                        now.quality.clone().map(|format| crate::types::TechnicalInfo {
                            format,
                            container: None,
                            file_size_bytes: None,
                            duration_ms: now.duration_ms,
                            replaygain: None,
                            path: None,
                        })
                    }
                    _ => None,
                });
                let attribution = ctx.host.plugin(plugin).and_then(|i| i.content_policy.attribution);
                crate::details::source_details(
                    self.shared.clone(),
                    ctx.host.clone(),
                    id,
                    SourceRequest {
                        item: item.clone(),
                        plugin: plugin.clone(),
                        host_item,
                        attribution,
                        technical,
                    },
                )?;
            }
        }
        Ok(())
    }

    fn comments(
        &mut self,
        id: CommandId,
        item: crate::types::ItemRef,
        page: Option<String>,
    ) -> Result<(), CoreError> {
        let crate::types::ItemRef::Source {
            plugin,
            item_kind,
            id: item_id,
        } = &item
        else {
            let page = crate::details::no_comments(id, item);
            self.shared.emit(Event::Comments(Arc::new(page)));
            return Ok(());
        };
        let ctx = self
            .sources
            .ctx()
            .ok_or_else(|| CoreError::Other("online sources are off".into()))?;
        let host_item = ctx.item(plugin, item_id, crate::remote::host_kind(*item_kind));
        let attribution = ctx.host.plugin(plugin).and_then(|i| i.content_policy.attribution);
        crate::details::source_comments(
            self.shared.clone(),
            ctx.host.clone(),
            id,
            item.clone(),
            plugin.clone(),
            host_item,
            page,
            attribution,
        )?;
        Ok(())
    }
}

/// What to show for a source track: the metadata it was listed with.
fn source_now_playing(item: &QueueItem, track: &SourceTrack, link: Option<String>) -> NowPlaying {
    let (artists, album_page) = crate::names::source_track(track);
    NowPlaying {
        artists,
        album_page,
        uid: item.uid,
        track: item.track.clone(),
        path: None,
        title: track.title.clone(),
        artist: track.artist.clone(),
        album: track.album.clone(),
        duration_ms: track.duration_ms,
        artwork: items::stored_artwork(track),
        format: None,
        link,
        quality: None,
        qualities: Vec::new(),
        quality_note: None,
        quality_level: None,
    }
}

pub(crate) fn unix_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

// ---- helper threads ----------------------------------------------------

fn spawn_library_worker(
    db: PathBuf,
    cache: PathBuf,
    watch: bool,
    tx: Sender<Msg>,
) -> Result<Sender<LibraryJob>, CoreError> {
    let (jobs, rx) = unbounded::<LibraryJob>();
    let own_jobs = jobs.clone();
    thread::Builder::new().name("jf-library".into()).spawn(move || {
        let send = |msg| {
            let _ = tx.send(Msg::Library(msg));
        };
        let library = match Library::open(&db, &cache) {
            Ok(l) => l,
            Err(e) => {
                for job in rx.iter() {
                    match job {
                        LibraryJob::AddRoot(id, _) | LibraryJob::RemoveRoot(id, _) | LibraryJob::Scan(id) => {
                            send(LibraryMsg::Failed(id, e.to_string()));
                        }
                        LibraryJob::Shutdown => break,
                        LibraryJob::ScanPaths(_) | LibraryJob::Watch(_) => {}
                    }
                }
                return;
            }
        };
        let mut worker = LibraryWorker {
            library,
            tx: tx.clone(),
            jobs: own_jobs,
            watcher: None,
        };
        if watch {
            worker.watch(true);
        }
        // A job taken off the queue while gathering watcher reports.
        let mut pending: Option<LibraryJob> = None;
        loop {
            let job = match pending.take() {
                Some(job) => job,
                None => match rx.recv() {
                    Ok(job) => job,
                    Err(_) => break,
                },
            };
            match job {
                LibraryJob::AddRoot(id, path) => match worker.library.add_root(&path) {
                    Ok(_) => {
                        send(LibraryMsg::Done { changed: true });
                        worker.rewatch();
                        worker.scan(Some(id), Some(&[path]));
                    }
                    Err(e) => send(LibraryMsg::Failed(id, e.to_string())),
                },
                LibraryJob::RemoveRoot(id, path) => match worker.library.remove_root(&path) {
                    Ok(()) => {
                        send(LibraryMsg::Done { changed: true });
                        worker.rewatch();
                    }
                    Err(e) => send(LibraryMsg::Failed(id, e.to_string())),
                },
                LibraryJob::Scan(id) => {
                    // A full scan also brings back watches of folders that
                    // were missing (a drive mounted again).
                    worker.rewatch();
                    worker.scan(Some(id), None);
                }
                LibraryJob::ScanPaths(mut paths) => {
                    // Reports that piled up during a long scan go in one pass.
                    while let Ok(next) = rx.try_recv() {
                        match next {
                            LibraryJob::ScanPaths(more) => paths.extend(more),
                            other => {
                                pending = Some(other);
                                break;
                            }
                        }
                    }
                    paths.sort();
                    paths.dedup();
                    worker.scan(None, Some(&paths));
                }
                LibraryJob::Watch(on) => worker.watch(on),
                LibraryJob::Shutdown => break,
            }
        }
        // Dropping the worker stops the watcher thread.
    })?;
    Ok(jobs)
}

/// The library worker's state: the writing connection and the folder watcher.
struct LibraryWorker {
    library: Library,
    tx: Sender<Msg>,
    /// The worker's own queue, for the watcher's reports.
    jobs: Sender<LibraryJob>,
    watcher: Option<LibraryWatcher>,
}

impl LibraryWorker {
    fn send(&self, msg: LibraryMsg) {
        let _ = self.tx.send(Msg::Library(msg));
    }

    /// Scans every root (`paths` `None`) or the given paths, reporting
    /// progress, the result and whether the library changed.
    fn scan(&self, id: Option<CommandId>, paths: Option<&[PathBuf]>) {
        self.send(LibraryMsg::ScanStarted);
        let mut last = Instant::now();
        let mut progress = |p| {
            if last.elapsed() >= PROGRESS_INTERVAL {
                last = Instant::now();
                let _ = self.tx.send(Msg::Library(LibraryMsg::Progress(p)));
            }
        };
        let before = self.library.revision().ok();
        let result = match paths {
            Some(paths) => self.library.scan_paths(paths, &mut progress),
            None => self.library.scan(&mut progress),
        };
        match result {
            Ok(report) => {
                let changed = self.library.revision().ok() != before;
                self.send(LibraryMsg::ScanFinished(Ok(report)));
                self.send(LibraryMsg::Done { changed });
            }
            Err(e) => {
                if let Some(id) = id {
                    self.send(LibraryMsg::Failed(id, e.to_string()));
                }
                self.send(LibraryMsg::ScanFinished(Err(e.to_string())));
            }
        }
    }

    /// Starts or stops watching the roots.
    fn watch(&mut self, on: bool) {
        if !on {
            self.watcher = None;
            return;
        }
        if self.watcher.is_some() {
            return;
        }
        let roots = self.library.roots().unwrap_or_default();
        let jobs = self.jobs.clone();
        match LibraryWatcher::new(roots, WATCH_DEBOUNCE, move |paths| {
            let _ = jobs.send(LibraryJob::ScanPaths(paths));
        }) {
            Ok(watcher) => {
                for (root, kind) in watcher.unwatched() {
                    tracing::warn!("not watching {}: {kind:?}", root.display());
                }
                self.watcher = Some(watcher);
            }
            Err(e) => tracing::warn!("folder watching is off: {e}"),
        }
    }

    /// Watches the current roots, again.
    fn rewatch(&mut self) {
        let Some(watcher) = &mut self.watcher else {
            return;
        };
        if let Some(e) = watcher.take_error() {
            tracing::warn!("folder watching: {e}");
        }
        let roots = self.library.roots().unwrap_or_default();
        if let Err(e) = watcher.set_roots(roots) {
            tracing::warn!("folder watching: {e}");
        }
    }
}

fn spawn_media_worker(
    db: PathBuf,
    cache: PathBuf,
    sources: Option<Arc<Ctx>>,
    made: crate::made::MadeLyrics,
    artwork_dir: Option<PathBuf>,
    tx: Sender<Msg>,
) -> Result<Sender<MediaJob>, CoreError> {
    let (jobs, rx) = unbounded::<MediaJob>();
    thread::Builder::new().name("jf-media".into()).spawn(move || {
        let library = Library::open(&db, &cache).ok();
        let mut covers = theme::Covers::new(cache);
        for mut job in rx.iter() {
            // Only the newest request matters when several are queued.
            while let Ok(newer) = rx.try_recv() {
                job = newer;
            }
            let uid = job.uid();
            let mut lyrics_later = None;
            let bytes = match job {
                MediaJob::Local {
                    uid,
                    audio,
                    library_id,
                    artwork,
                    end_ms,
                } => {
                    // Files outside the library: their own tags, with the cover.
                    let file_tags = if library_id.is_none() {
                        jf_library::read_file_tags(&audio, true).ok()
                    } else {
                        None
                    };
                    let found = lyrics::find_lyrics(&audio, || match library_id {
                        Some(id) => library.as_ref()?.embedded_lyrics(id).ok().flatten(),
                        None => file_tags.as_ref()?.lyrics.clone(),
                    });
                    let (mut doc, mut source) = match found {
                        Some((doc, source)) => (Some(doc), Some(source)),
                        None => (None, None),
                    };
                    // No synced lyrics of its own: the ones AI Lyrics made, if any.
                    if doc
                        .as_ref()
                        .is_none_or(|d| d.timing == jf_lyrics::Timing::Unsynced)
                        && let Some((made_doc, meta)) = made.get(&crate::made::file_identity(&audio))
                    {
                        doc = Some(made_doc);
                        source = Some(LyricsSource::Made {
                            plugin: meta.plugin,
                            engine: meta.engine,
                        });
                    }
                    let timeline = doc.as_ref().map(|d| d.timeline_until(end_ms));
                    let lyrics = LyricsSnapshot {
                        uid,
                        doc,
                        timeline,
                        source,
                        estimated: false,
                    };
                    let _ = tx.send(Msg::Media(MediaMsg::Lyrics(Box::new(lyrics))));
                    file_tags
                        .and_then(|t| t.cover)
                        .or_else(|| artwork.as_deref().and_then(|p| std::fs::read(p).ok()))
                }
                MediaJob::Source {
                    uid,
                    plugin,
                    item,
                    listed,
                    artwork_url,
                    end_ms,
                } => {
                    let song = SourceSong {
                        uid,
                        plugin: plugin.clone(),
                        item: item.clone(),
                        end_ms,
                    };
                    let found = sources
                        .as_ref()
                        .map(|ctx| ctx.lyrics(&plugin, &item, &mut Patience::none(), || false));
                    match found {
                        // A busy source: its lyrics may still come, after the picture.
                        Some(Err(_)) => lyrics_later = Some(song),
                        found => {
                            let found = found.and_then(|f| f.ok().flatten());
                            let lyrics = song.lyrics(sources.as_deref(), &made, found);
                            let _ = tx.send(Msg::Media(MediaMsg::Lyrics(Box::new(lyrics))));
                        }
                    }
                    if !rx.is_empty() {
                        continue; // another track already: its artwork matters
                    }
                    let bytes = sources
                        .as_ref()
                        .and_then(|ctx| ctx.artwork(&plugin, &item, listed, None));
                    // Now Playing shows the picture from the cache, fetched with the plugin's headers,
                    // under the name lists give the song, so Recently Played finds it there.
                    if let (Some(bytes), Some(dir)) = (&bytes, &artwork_dir) {
                        let key = crate::artwork::stored_picture(
                            &plugin,
                            jf_plugin_host::ItemKind::Track,
                            &item.id,
                            artwork_url.as_deref(),
                        )
                        .unwrap_or_else(|| format!("jellyfesh-track:{plugin}:{}", item.id));
                        match crate::artwork::store_now_playing(dir, &key, bytes) {
                            Ok(path) => {
                                let _ = tx.send(Msg::Media(MediaMsg::NowPlayingArtwork { uid, path }));
                            }
                            Err(error) => tracing::info!(%error, "could not keep the Now Playing picture"),
                        }
                    }
                    bytes
                }
            };
            let theme::Dressed {
                theme: t,
                backdrops,
                blurred_covers,
            } = covers.of(bytes.as_deref());
            let (backdrop_light, backdrop_dark) = backdrops.unzip();
            let (blurred_cover_light, blurred_cover_dark) = blurred_covers.unzip();
            let snapshot = ThemeSnapshot {
                uid: Some(uid),
                hue: t.pick.hue,
                from_artwork: t.pick.from_artwork,
                light: t.light,
                dark: t.dark,
                backdrop_light,
                backdrop_dark,
                blurred_cover_light,
                blurred_cover_dark,
                fluid: t.fluid,
            };
            let _ = tx.send(Msg::Media(MediaMsg::Theme(Box::new(snapshot))));
            if let (Some(song), Some(ctx)) = (lyrics_later, &sources) {
                // Until another song plays.
                let found = ctx.lyrics_later(&song.plugin, &song.item, || !rx.is_empty());
                if rx.is_empty() {
                    let lyrics = song.lyrics(Some(ctx.as_ref()), &made, found);
                    let _ = tx.send(Msg::Media(MediaMsg::Lyrics(Box::new(lyrics))));
                }
            }
        }
    })?;
    Ok(jobs)
}

/// A source's song whose lyrics are wanted.
struct SourceSong {
    uid: u64,
    plugin: String,
    item: Box<Item>,
    /// Where the song ends, for the last line.
    end_ms: Option<u32>,
}

impl SourceSong {
    /// Its lyrics: the plugin's (`found`, and whether they may be synced), or the ones AI Lyrics
    /// made where those are better.
    fn lyrics(
        self,
        sources: Option<&Ctx>,
        made: &crate::made::MadeLyrics,
        found: Option<(jf_lyrics::LyricDoc, bool)>,
    ) -> LyricsSnapshot {
        let SourceSong {
            uid,
            plugin,
            item,
            end_ms,
        } = self;
        // Made lyrics show synced only where the source's content policy allows it.
        let sync_allowed = sources
            .and_then(|ctx| ctx.host.plugin(&plugin))
            .is_none_or(|info| info.content_policy.lyrics_sync);
        let own_synced = found
            .as_ref()
            .is_some_and(|(doc, synced)| *synced && doc.timing != jf_lyrics::Timing::Unsynced);
        let made_lyrics = (sync_allowed && !own_synced)
            .then(|| made.get(&crate::made::source_identity(&plugin, &item.id)))
            .flatten();
        match (found, made_lyrics) {
            (_, Some((doc, meta))) => LyricsSnapshot {
                uid,
                timeline: Some(doc.timeline_until(end_ms)),
                doc: Some(doc),
                source: Some(LyricsSource::Made {
                    plugin: meta.plugin,
                    engine: meta.engine,
                }),
                estimated: false,
            },
            (Some((doc, synced)), None) => LyricsSnapshot {
                uid,
                // Unsynced (content policy): no timeline to follow.
                timeline: synced.then(|| doc.timeline_until(end_ms)),
                doc: Some(doc),
                source: Some(LyricsSource::Plugin(plugin)),
                estimated: false,
            },
            (None, None) => LyricsSnapshot {
                uid,
                doc: None,
                timeline: None,
                source: None,
                estimated: false,
            },
        }
    }
}

/// Used by tests and the CLI: true when `path` looks like audio the engine
/// can open.
pub(crate) fn is_audio_path(path: &Path) -> bool {
    const EXTS: [&str; 13] = [
        "mp3", "flac", "ogg", "oga", "m4a", "mp4", "aac", "wav", "aif", "aiff", "aifc", "caf", "mka",
    ];
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| EXTS.iter().any(|x| x.eq_ignore_ascii_case(e)))
}
