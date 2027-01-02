//! Commands, events and snapshots: the whole surface a UI talks to.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use jf_engine::{
    CrossfadeSettings, DeviceInfo, EqSettings, OutputKind, PlaybackAnchor, ReplayGainMode, TrackInfo,
};
use jf_library::{ScanProgress, ScanReport};
use jf_licence::account::Password;
use jf_lyrics::{LyricDoc, LyricTimeline};
/// What an on-device model is good at.
pub use jf_models::Note as ModelNote;
use jf_palette::Theme;
/// Glass styles and the Fluid backdrop's motion presets and colours (ADR-0039).
pub use jf_palette::{
    FluidGlow, FluidKeyframe, FluidMotion, FluidPalette, FluidSpec, GlassRecipe, GlassStyle,
};
use jf_plugin_host::{HostOptions, SecretStore};
use jf_radio::Explore as RadioExplore;
use jf_session::{RepeatMode, TrackRef};
use serde::{Deserialize, Serialize};

/// How the core is set up.
#[derive(Clone)]
pub struct Config {
    /// Holds `library.sqlite` and `session.sqlite`.
    pub data_dir: PathBuf,
    /// Holds artwork and baked backdrops; safe to delete.
    pub cache_dir: PathBuf,
    /// Where audio goes. The engine (and the audio device) is only opened
    /// when something is first played.
    pub output: OutputKind,
    /// Output buffer length.
    pub buffer_ms: u32,
    /// Restore the saved queue, position and settings on start.
    pub restore_session: bool,
    /// Save the queue, position and settings as they change.
    pub persist_session: bool,
    /// Watch the library folders for changes while the user's setting
    /// ([`Settings::watch_folders`]) is on. Short-lived tools turn it off.
    pub watch_folders: bool,
    /// Let [`Settings::resume_on_launch`] start playback when the core starts.
    /// Apps started without their window (by a media button, or by the system
    /// after a restart) clear it, so no audio starts before their media
    /// session exists; they send `Play` themselves when they want it.
    pub resume_on_start: bool,
    /// Online sources: plugins in `<data_dir>/plugins`, secrets, limits.
    pub sources: SourcesConfig,
    /// `.jfpkg` plugin packages the app ships inside its bundle. At start
    /// the core installs each one that is not installed and updates one
    /// whose bundled version is newer than the installed one, verified and
    /// trusted like any other package; one the person uninstalled stays
    /// uninstalled (remembered with the settings) until they install it
    /// again themselves. Failures are reported as [`Event::Error`].
    pub bundled_plugins: Vec<PathBuf>,
    /// How this build reached the person (ADR-0021 §4): which stores can sell
    /// Jellyfesh Pro here, and whether the core checks for updates
    /// ([`Distribution::Direct`] only).
    pub distribution: Distribution,
    /// On-device speech recognition for AI Lyrics (ADR-0019 §5):
    /// `jf_speech::recognizer()` in builds with Whisper, `None` elsewhere
    /// (then the on-device mode says it is unavailable).
    pub speech: Option<Arc<dyn jf_speech::Recognizer>>,
    /// Where speech models are downloaded from: `None` for whisper.cpp's
    /// published models (`jf_speech::catalogue`); tests point it at a local
    /// server (`{url}/{file}`).
    pub speech_model_url: Option<String>,
    /// The releases API the update check asks (direct downloads only):
    /// GitHub's list for the project by default; tests point it at a local
    /// server.
    pub update_url: String,
    /// Jellyfesh Pro in this build: Preview, the public keys the code list
    /// is checked against and where it is read ([`ProConfig::for_this_build`]
    /// by default).
    pub pro: ProConfig,
    /// The speech-model store to use instead of `<data_dir>/speech-models`
    /// with the catalogue's models (tests bring their own models).
    pub speech_store: Option<jf_speech::ModelStore>,
    /// The text-model store to use instead of `<data_dir>/text-models`
    /// downloading from the release (ADR-0030; tests bring their own).
    pub text_store: Option<jf_models::ModelStore<jf_text::TextModelInfo>>,
    /// The text model AI Sorting uses instead of the downloaded one (tests).
    pub text_access: Option<Arc<dyn jf_plugin_host::TextAccess>>,
    /// The computer or phone the on-device models run on: what it is offered
    /// and recommended. `None`: this one, with its memory where
    /// `/proc/meminfo` says it; the FFI asks macOS and Windows for theirs.
    pub computer: Option<jf_models::Device>,
    /// The platform's default downloads folder (ADR-0025 §2): the app passes
    /// `Jellyfesh` in the person's Music folder (`~/Music/Jellyfesh` on
    /// macOS, `Music\Jellyfesh` on Windows, `$XDG_MUSIC_DIR/Jellyfesh` on
    /// Linux, `Music/Jellyfesh` in Android's shared storage). `None`: the core
    /// works it out from the environment (`$XDG_MUSIC_DIR`, else `Music` in
    /// the home folder), else `<data_dir>/Downloads`.
    /// [`DownloadSettings::folder`] replaces it when the person chose one.
    pub downloads_dir: Option<PathBuf>,
    /// The seed of Radio's stations (ADR-0035), so a test can follow its
    /// picks; `None` (the default) draws a new one for each station.
    pub radio_seed: Option<u64>,
    /// What the Jellyfesh Pro server is told about this device when a code
    /// signs it in (ADR-0043 §2). The app fills it in; what it leaves empty
    /// stays out.
    pub device: DeviceDetails,
}

/// This device, as the Jellyfesh Pro server sees it (ADR-0043 §2): only in
/// builds with a server, and only once a code is entered.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DeviceDetails {
    /// `macos`, `windows`, `linux` or `android`; empty (or anything else):
    /// the platform the core was built for.
    pub platform: String,
    /// The system and its version, as the platform names them: "macOS
    /// 15.2", "Windows 11 (10.0.26100)", "Ubuntu 24.04.1 LTS", "Android 15".
    pub os: String,
    /// The device's model, never the name its owner gave it: "Mac14,2",
    /// "Pixel 9". Empty when unknown.
    pub model: String,
}

/// Jellyfesh Pro in this build (ADR-0021, ADR-0032, ADR-0043).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProConfig {
    /// Pro features work for everyone (a Pro Preview build).
    pub preview: bool,
    /// The public keys the code list's signature is checked against.
    pub keys: Vec<jf_licence::PublicKey>,
    /// Where the code list is read (ADR-0032 §2).
    pub codes_url: String,
    /// The Jellyfesh Pro server built in (ADR-0043): its address, for as long
    /// as the code list names no other (ADR-0054). Without it, or without
    /// `server_keys`, codes are checked against the list alone until the list
    /// names one.
    pub server_url: Option<String>,
    /// The public keys the server's answers are checked against.
    pub server_keys: Vec<jf_licence::PublicKey>,
    /// The time the code check reads: the system's, or a test's.
    pub clock: ProClock,
}

impl ProConfig {
    /// What this build was made with: Preview when `JF_PRO_PREVIEW=1`, the
    /// keys from `JF_LICENCE_PUBLIC_KEYS` and the list at `JF_PRO_CODES_URL`
    /// (else the repository's `pro-codes` branch), and the server at
    /// `JF_PRO_SERVER_URL` with the keys `JF_PRO_SERVER_KEYS`, at build time.
    pub fn for_this_build() -> ProConfig {
        ProConfig {
            preview: crate::pro::preview_build(),
            keys: jf_licence::release_keys(),
            codes_url: jf_licence::list::release_url(),
            server_url: jf_licence::server::release_url(),
            server_keys: jf_licence::server::release_keys(),
            clock: ProClock::system(),
        }
    }

    /// Whether a Pro server is built in: this build knows where one is and
    /// how to check its answers without a list that names it.
    pub fn has_server(&self) -> bool {
        self.server_url.is_some() && !self.server_keys.is_empty()
    }
}

/// The time as Jellyfesh Pro's code check sees it (ADR-0032 §3): the
/// system clock, or one a test sets, in ms since the Unix epoch.
#[derive(Clone, Default)]
pub struct ProClock(Option<Arc<std::sync::atomic::AtomicI64>>);

impl ProClock {
    /// The system clock.
    pub fn system() -> ProClock {
        ProClock(None)
    }

    /// A clock that reads `ms` until [`ProClock::set`] moves it.
    pub fn manual(ms: i64) -> ProClock {
        ProClock(Some(Arc::new(std::sync::atomic::AtomicI64::new(ms))))
    }

    /// Moves a manual clock; the system clock ignores it.
    pub fn set(&self, ms: i64) {
        if let Some(clock) = &self.0 {
            clock.store(ms, std::sync::atomic::Ordering::SeqCst);
        }
    }

    /// The time now.
    pub fn now_ms(&self) -> i64 {
        match &self.0 {
            Some(clock) => clock.load(std::sync::atomic::Ordering::SeqCst),
            None => std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX)),
        }
    }
}

impl std::fmt::Debug for ProClock {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.0 {
            None => f.write_str("ProClock::System"),
            Some(_) => write!(f, "ProClock::Manual({})", self.now_ms()),
        }
    }
}

/// Two clocks are the same clock.
impl PartialEq for ProClock {
    fn eq(&self, other: &ProClock) -> bool {
        match (&self.0, &other.0) {
            (None, None) => true,
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl Eq for ProClock {}

/// The releases the update check reads (ADR-0021 §5).
pub const RELEASES_URL: &str = "https://api.github.com/repos/ZodiaCALs/Jellyfesh/releases?per_page=10";

impl std::fmt::Debug for Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Config")
            .field("data_dir", &self.data_dir)
            .field("cache_dir", &self.cache_dir)
            .field("output", &self.output)
            .field("buffer_ms", &self.buffer_ms)
            .field("restore_session", &self.restore_session)
            .field("persist_session", &self.persist_session)
            .field("watch_folders", &self.watch_folders)
            .field("resume_on_start", &self.resume_on_start)
            .field("sources", &self.sources)
            .field("bundled_plugins", &self.bundled_plugins)
            .field("distribution", &self.distribution)
            .field("speech", &self.speech.is_some())
            .field("speech_model_url", &self.speech_model_url)
            .field("update_url", &self.update_url)
            .field("pro", &self.pro)
            .field("speech_store", &self.speech_store)
            .field("downloads_dir", &self.downloads_dir)
            .field("radio_seed", &self.radio_seed)
            .field("device", &self.device)
            .finish()
    }
}

impl Config {
    /// Defaults: the default audio device, 200 ms buffer, session restored
    /// and saved, folders watched, sources on with the platform keystore,
    /// no bundled plugins.
    pub fn new(data_dir: impl Into<PathBuf>, cache_dir: impl Into<PathBuf>) -> Self {
        Config {
            data_dir: data_dir.into(),
            cache_dir: cache_dir.into(),
            output: OutputKind::Device { name: None },
            buffer_ms: 200,
            restore_session: true,
            persist_session: true,
            watch_folders: true,
            resume_on_start: true,
            sources: SourcesConfig::default(),
            bundled_plugins: Vec::new(),
            distribution: Distribution::Source,
            speech: None,
            speech_model_url: None,
            update_url: RELEASES_URL.to_owned(),
            pro: ProConfig::for_this_build(),
            speech_store: None,
            text_store: None,
            text_access: None,
            computer: None,
            downloads_dir: None,
            radio_seed: None,
            device: DeviceDetails::default(),
        }
    }
}

/// How this build of the app reached the person (ADR-0021 §4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Distribution {
    /// A download from the project's release page: checks for updates itself.
    Direct,
    /// The Mac App Store.
    AppStore,
    /// The Microsoft Store.
    MicrosoftStore,
    /// Google Play.
    GooglePlay,
    /// Jellyfesh Web.
    Web,
    /// Built from source.
    #[default]
    Source,
}

impl Distribution {
    /// The store that sells Jellyfesh Pro in this build, if any.
    pub fn store(self) -> Option<Store> {
        match self {
            Distribution::AppStore => Some(Store::AppStore),
            Distribution::MicrosoftStore => Some(Store::MicrosoftStore),
            Distribution::GooglePlay => Some(Store::GooglePlay),
            Distribution::Direct | Distribution::Web | Distribution::Source => None,
        }
    }
}

/// A store that sells Jellyfesh Pro (product `org.jellyfesh.pro`; `pro` on
/// Google Play).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Store {
    AppStore,
    MicrosoftStore,
    GooglePlay,
}

/// What a store says about Jellyfesh Pro, as the app's store glue verified it
/// with the platform ([`crate::Core::set_store_entitlement`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreEntitlement {
    pub store: Store,
    /// The store's product id (`org.jellyfesh.pro`, or `pro` on Google Play).
    pub product: String,
    /// Whether the person owns it now (false after a refund or revocation).
    pub active: bool,
    /// The store's transaction or order id, if it gives one.
    pub transaction: Option<String>,
}

/// How online sources (plugins) run.
#[derive(Debug, Clone)]
pub struct SourcesConfig {
    /// Run the plugin host. Tools that never touch sources turn it off; the
    /// source commands then fail and the `Sources` slice says why.
    pub enabled: bool,
    /// Where sign-in tokens, API keys and cookie-jar keys go (ADR-0015).
    /// `None` uses the platform keystore: Keychain, Credential Manager or
    /// the Secret Service, through `keyring`. Apps pass their own (Android
    /// Keystore, or a Swift or C# implementation of the FFI's
    /// `SecretStore`). Whichever store is used is checked once at start; if
    /// it cannot be reached, sign-ins are kept in memory for this run only,
    /// and the `Sources` slice ([`SourcesSnapshot::secret_storage`]) and an
    /// [`Event::Error`] say so. Passwords are never stored.
    pub secrets: Option<Arc<dyn SecretStore>>,
    /// The plugin host's trust list, name resolution, sandbox limits and
    /// workers. Production defaults; tests change them.
    pub host: HostOptions,
    /// How long a search waits for each source before reporting it as late.
    pub search_timeout: Duration,
    /// The clock the waits for a busy source go by (ADR-0053): the system's,
    /// or a test's.
    pub waits: crate::Waits,
}

impl Default for SourcesConfig {
    fn default() -> Self {
        SourcesConfig {
            enabled: true,
            secrets: None,
            host: HostOptions::default(),
            search_timeout: Duration::from_secs(8),
            waits: crate::Waits::system(),
        }
    }
}

/// Identifies a sent command, so a failure can be matched to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CommandId(pub u64);

/// Everything a UI can ask the core to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// Replace the queue with `tracks` and play the one at `start`.
    PlayTracks {
        tracks: Vec<TrackRef>,
        start: usize,
    },
    /// Add to the queue: right after the current entry ("Play Next") or at
    /// the end ("Play Last").
    Enqueue {
        tracks: Vec<TrackRef>,
        play_next: bool,
    },
    RemoveFromQueue {
        uid: u64,
    },
    MoveInQueue {
        uid: u64,
        to: usize,
    },
    /// Play the queue entry with this uid.
    JumpTo {
        uid: u64,
    },
    ClearQueue,
    SetShuffle {
        on: bool,
    },
    SetRepeat {
        mode: RepeatMode,
    },
    /// Resume, or start the current entry when stopped.
    Play,
    Pause,
    TogglePlayPause,
    Stop,
    Next,
    /// Restarts the current track after the first three seconds, otherwise
    /// goes to the previous entry.
    Previous,
    Seek {
        position_ms: u64,
    },
    /// Linear volume, 0.0 to 1.0.
    SetVolume {
        volume: f32,
    },
    SetEq {
        eq: EqSettings,
    },
    SetReplayGain {
        mode: ReplayGainMode,
        preamp_db: f32,
    },
    AddRoot {
        path: PathBuf,
    },
    RemoveRoot {
        path: PathBuf,
    },
    /// Scan every library folder for changes.
    Rescan,

    // ---- collections ----------------------------------------------------
    /// Replace the queue with a whole collection (in its natural order:
    /// album by disc and track, artist album by album, playlist as listed)
    /// and play from `start`, shuffled when `shuffle` is set. With `shuffle`
    /// and `start` 0 (a Shuffle button: no song chosen) any song can come
    /// first. A source collection plays as soon as its first page is in;
    /// later pages join the queue as they arrive.
    PlayCollection {
        collection: Collection,
        start: usize,
        shuffle: bool,
    },
    /// Add a whole collection to the queue.
    EnqueueCollection {
        collection: Collection,
        play_next: bool,
    },

    // ---- settings and output -------------------------------------------
    /// Replace all settings (the UI sends back a modified copy of the
    /// `Settings` slice). The core applies what it owns at once.
    SetSettings {
        settings: Settings,
    },
    /// The password of the Proxy setting's name ([`ProxySettings::name`]), for
    /// the proxy it names now; blank forgets it. It goes to the keystore, never
    /// into the settings.
    SetProxyPassword {
        password: Password,
    },
    SetMuted {
        muted: bool,
    },
    SetCrossfade {
        crossfade: CrossfadeSettings,
    },
    /// Output device by name from the `Devices` slice; `None` follows the
    /// system default.
    SetOutputDevice {
        name: Option<String>,
    },
    /// List output devices again (shells send this on OS device
    /// notifications; the core never polls).
    RefreshDevices,

    // ---- playlists and favourites --------------------------------------
    /// A new playlist, optionally with tracks.
    CreatePlaylist {
        name: String,
        tracks: Vec<TrackRef>,
    },
    RenamePlaylist {
        id: i64,
        name: String,
    },
    DeletePlaylist {
        id: i64,
    },
    AddToPlaylist {
        id: i64,
        tracks: Vec<TrackRef>,
    },
    /// Add to Playlist… on an album, artist or playlist card (ADR-0028 §1):
    /// appends the collection's songs to playlist `id`, in its natural order.
    /// A library collection adds the songs `AddToPlaylist` would get from
    /// the app. A source's collection is fetched through its plugin, every
    /// page, and adds its playable songs; a remote source's (ADR-0018) is
    /// refused. The library's revision shows the change; a failure is the
    /// command's error.
    AddCollectionToPlaylist {
        id: i64,
        collection: Collection,
    },
    RemoveFromPlaylist {
        id: i64,
        entries: Vec<i64>,
    },
    MovePlaylistEntry {
        id: i64,
        entry: i64,
        to: usize,
    },
    /// Import an M3U, M3U8 or CSV file as a new playlist. A CSV file
    /// (`.csv`) is imported on a thread of its own: `Event::PlaylistImport`
    /// reports how it goes and how it ended (ADR-0031 §1).
    ImportPlaylist {
        path: PathBuf,
    },
    /// Stops a CSV import's search of the sources (`request`: its
    /// `ImportPlaylist` command); the songs found so far make the playlist.
    CancelPlaylistImport {
        request: CommandId,
    },
    SetFavorite {
        track: TrackRef,
        favorite: bool,
    },

    // ---- online sources (plugins) -------------------------------------------
    /// Install (or update) a `.jfpkg` plugin package. Official packages
    /// start on; community ones need Allow Unofficial Plugins on
    /// ([`Settings::allow_community_plugins`], ADR-0033) and start on with
    /// it. The `Sources` slice shows the result.
    InstallPlugin {
        path: PathBuf,
    },
    /// Remove a plugin with its settings, data, sign-in and secrets.
    UninstallPlugin {
        id: String,
    },
    /// Turn a plugin on or off. A community plugin turns on only while
    /// Allow Unofficial Plugins is on (ADR-0033).
    SetPluginEnabled {
        id: String,
        enabled: bool,
    },
    /// The plugin's settings as JSON matching its settings schema.
    SetPluginSettings {
        id: String,
        settings_json: String,
    },
    /// Turn on Allow Unofficial Plugins (ADR-0033): the person accepted its
    /// one warning, now or once before ([`SourcesSnapshot::community_warning`]
    /// says whether the app shows it first). The acceptance is remembered for
    /// good in `<data>/plugins/consent.json`; the switch
    /// ([`Settings::allow_community_plugins`]) turns on, and with it every
    /// community plugin, bundled or installed from a file, with no question
    /// per plugin, downloads included. Turning the switch off is `SetSettings`
    /// with it off. Refused in store builds.
    AllowCommunityPlugins,
    /// Start signing in to a source; steps arrive as `Event::Auth`. The
    /// flow's number, which the other login commands take, is this
    /// command's id, so an app follows (and can cancel) its flow from the
    /// moment it sends the command, before the first step arrives. A new
    /// login to the same source cancels the one in progress.
    BeginLogin {
        plugin: String,
        method: AuthMethod,
    },
    /// Connect to a service from [`SourcesSnapshot::presets`]: sets the
    /// server's address when the service asks for one, turns its plugin on
    /// and starts signing in with `method`, as `BeginLogin` does (the flow
    /// is numbered with this command's id).
    ConnectSource {
        preset: String,
        address: Option<String>,
        method: AuthMethod,
    },
    /// Answer an `AuthStep::AskFields` step (field name → value). Secrets
    /// pass through once and are never stored (ADR-0015).
    SubmitLogin {
        plugin: String,
        flow: u64,
        fields: Vec<(String, String)>,
    },
    /// Stop a login; a `Failed` step follows.
    CancelLogin {
        plugin: String,
        flow: u64,
    },
    /// Sign out of the source's active account: its secrets, cookies and
    /// storage are deleted (even when the plugin is off), and the plugin may
    /// revoke its tokens. The first account left becomes active (ADR-0029).
    Logout {
        plugin: String,
    },
    /// Start a login that adds an account to a source (ADR-0029 §1). Steps
    /// arrive as `Event::Auth`, as for `BeginLogin` (the flow is numbered
    /// with this command's id); the source's active account stays usable
    /// meanwhile, and on `Done` the new account becomes active. Signing in
    /// to an account already listed replaces it.
    AddAccount {
        plugin: String,
        method: AuthMethod,
    },
    /// Make another of a source's accounts ([`PluginSummary::accounts`])
    /// the active one. Its likes and playlists are refreshed.
    SwitchAccount {
        plugin: String,
        account: String,
    },
    /// Sign out of one of a source's accounts, as `Logout` does for the
    /// active one.
    SignOutAccount {
        plugin: String,
        account: String,
    },
    /// Search the library and every enabled source; results arrive as
    /// `Event::SearchResults` (see [`SearchUpdate`]): the library at once,
    /// then one message per source as it answers, merged and de-duplicated
    /// across sources. A newer search supersedes older ones.
    Search {
        query: String,
        scope: SearchScope,
    },
    /// Browse a source's catalogue: `node` `None` is its root, otherwise
    /// the `id` of a [`SourceItem`] the core listed for this plugin. Pages
    /// count from 0; `BrowseUpdate::next_page` names the next one.
    Browse {
        plugin: String,
        node: Option<String>,
        page: u32,
    },
    /// The remote session (ADR-0018): what the transport commands cannot
    /// say. While a session runs, Play, Pause, TogglePlayPause, Stop, Next,
    /// Previous, Seek, SetShuffle and SetRepeat control the service's player
    /// instead of the engine.
    Remote {
        action: RemoteAction,
    },

    // ---- AI Lyrics (ADR-0019) ---------------------------------------------------------------
    /// Makes synced lyrics for a song with the AI Lyrics plugin. The job
    /// joins the `AiLyrics` slice's `jobs`; one runs at a time. Fails while
    /// the slice's `need` is not `Nothing` (Pro, sign-in, consent, a model).
    MakeLyrics {
        song: SongRef,
    },
    /// Stops a waiting or running job.
    CancelLyrics {
        job: u64,
    },
    /// Deletes the lyrics AI Lyrics made for a song.
    DeleteMadeLyrics {
        song: SongRef,
    },
    /// The person allowed sending songs' audio to `origin` for this plugin
    /// (the `Consent` need's origin).
    AllowAudioUpload {
        plugin: String,
        origin: String,
    },
    /// Stop Allowing: no more audio goes to `origin` for this plugin.
    RevokeAudioUpload {
        plugin: String,
        origin: String,
    },
    /// On-Device Models: lyrics are made with this speech model
    /// (`AiLyricsSnapshot::models`) from now on. One that is not here is
    /// downloaded first (ask first, `docs/models.md`), and the one in use is
    /// used until it is.
    ChooseSpeechModel {
        id: String,
    },
    /// Downloads an on-device speech model (`AiLyricsSnapshot::models`).
    DownloadSpeechModel {
        id: String,
    },
    /// Stops a model download; what came so far is kept for later.
    CancelSpeechModelDownload {
        id: String,
    },
    /// Deletes a downloaded model, or what an interrupted download left of
    /// it. When it was the one in use and another is here, that one is used.
    DeleteSpeechModel {
        id: String,
    },

    // ---- plugins, Pro and updates (ADR-0020, ADR-0021) ----------------------------------------
    /// Restores a plugin's settings to the schema's defaults (Reset to
    /// Defaults).
    ResetPluginSettings {
        plugin: String,
    },
    /// Enter Code (ADR-0032): reads the code list and keeps the code when it
    /// is listed (`ProSnapshot::entering` meanwhile). A refused code leaves
    /// `ProSnapshot::code_error` set and fails the command. While this device
    /// is signed in to an account, the code is joined to it; one that can't
    /// be is kept here if the account gives this device no Pro (ADR-0057).
    EnterCode {
        code: String,
    },
    /// Remove Code: forgets the code and what its checks said. An account stays
    /// signed in.
    RemoveCode,
    /// Check Again: checks the code now (while the controller's switch is
    /// off, only reads the switch), and the account (whatever the switch says:
    /// the owner may have turned its Pro on).
    CheckCode,
    /// Sign In This Device (ADR-0054): signs this device in with the
    /// Jellyfesh Pro server, with the code kept on it. The app has shown what
    /// that keeps (`ProSnapshot::sign_in`). A refusal leaves
    /// `ProSignIn::error` set and fails the command; the code goes on as it
    /// was.
    SignInDevice,
    /// Not Now: the person saw the offer to sign this device in. It is not
    /// shown by itself again, and stays in Settings.
    PutOffSignIn,

    // ---- Jellyfesh Pro accounts (ADR-0057, docs/accounts.md) ------------------
    // A refusal leaves `ProSnapshot::account_error` set and fails the command;
    // `ProSnapshot::account_task` says what runs meanwhile. Asking again for what
    // runs already changes nothing.
    /// Sign In… was opened: finds the Jellyfesh Pro server (reading the public
    /// code list when none is known) and asks it who makes accounts
    /// (`ProSnapshot::sign_up`). Nothing about the person is sent.
    LookForAccounts,
    /// Sign In: signs this device in to the account. `instead_of` is a device of
    /// `ProSnapshot::account_devices` to sign out first, after
    /// [`AccountError::Limit`]. A code kept on this device goes along, and goes
    /// once the account's own Pro works.
    SignInAccount {
        name: String,
        password: Password,
        instead_of: Option<String>,
    },
    /// Make an Account, and sign this device in to it, with the code that was
    /// typed or the one kept on this device. After [`AccountError::Limit`] the
    /// account was made all the same: `SignInAccount` with `instead_of` goes on.
    MakeAccount {
        name: String,
        password: Password,
        code: Option<String>,
    },
    /// Sign Out: this device leaves the account, at once and offline too.
    /// (`SignOutAccount` is for a source's accounts.)
    LeaveAccount,
    /// Change Password…; the account's other devices stay signed in.
    ChangeAccountPassword {
        current: Password,
        new: Password,
    },
    /// Loads `ProSnapshot::account_devices`.
    LoadAccountDevices,
    /// Signs another device out of the account (its `AccountDevice::id`), or all
    /// others (`None`).
    SignOutAccountDevices {
        device: Option<String>,
    },
    /// Delete Account…: the account, its devices and its history, at once.
    DeleteAccount {
        password: Password,
    },
    /// The person read `ProSnapshot::account_error`, or its sheet closed.
    ForgetAccountError,
    /// Checks for a newer release now (direct downloads only).
    CheckForUpdates,

    // ---- Discover, details and comments (ADR-0022) ----------------------------------------------
    /// A source's Discover page (`library` for the library's); answered by
    /// `Event::Discover`.
    Discover {
        source: String,
    },
    /// More about an item; answered by `Event::Details`.
    Details {
        item: ItemRef,
    },
    /// A page of comments on a source item (`page` `None` is the first,
    /// otherwise the `next` of the page before); answered by
    /// `Event::Comments`.
    Comments {
        item: ItemRef,
        page: Option<String>,
    },

    // ---- v0.0.8: quality, search by source, source libraries, downloads ------------------------
    /// The network the platform reports (ADR-0025 §3, ADR-0026 §1): send it
    /// at start and on every change. The core decides from it what `Auto`
    /// quality asks for (High while `metered`, else Lossless) and whether
    /// downloads run (not while offline, nor while metered with Wi-Fi Only
    /// on). Until an app says otherwise the core takes the network as online
    /// and not metered.
    SetNetworkState {
        online: bool,
        metered: bool,
    },
    /// More of one kind of a source's results for the newest search
    /// (ADR-0024 §4, Show More): `cursor` is the `next` of that source's
    /// [`SearchGroup`] (or of the last [`SearchPage`]). Answered by
    /// `Event::SearchPage`.
    SearchMore {
        plugin: String,
        kind: ItemKind,
        cursor: String,
    },
    /// Reloads a source's likes and playlists into the `SourceLibrary`
    /// slice (ADR-0024 §2), or every source's with `None`. Send it when
    /// Favourites or Playlists opens, or is returned to after ten minutes;
    /// the core never polls.
    RefreshSourceLibrary {
        plugin: Option<String>,
    },
    /// Loads For You (ADR-0031 §2): with `None`, what is stale (send it
    /// when the page, or the phone's Home section, appears); with a source,
    /// that source's shelf at once (Try Again). The core answers with the
    /// `ForYou` slice at once, then again as the sources answer; it never
    /// polls.
    RefreshForYou {
        plugin: Option<String>,
    },
    /// The next page of one of a source's lists (`cursor`: the list's
    /// `next`); answered by `Event::SourceLibraryPage`.
    SourceLibraryMore {
        plugin: String,
        part: SourceLibraryPart,
        cursor: String,
    },
    /// Save as Playlist…: a new Jellyfesh playlist named `name` with the
    /// songs of the source's playlist `id`, as the source's items (not kept
    /// up to date afterwards). Answered by `Event::PlaylistCreated`.
    SavePlaylistCopy {
        plugin: String,
        id: String,
        name: String,
    },
    /// Downloads a song, or every song of an album or playlist, from a
    /// source that offers downloads (ADR-0025); the `Downloads` slice shows
    /// it. `choices` are the Download sheet's (ADR-0041): that download uses
    /// their folder, quality, tags and files instead of Settings ›
    /// Downloads', which stay as they are unless the choices say to keep
    /// them. `None` (Ask Each Time off, or an app without the sheet) uses the
    /// settings as they are when the download starts. Boxed, so every
    /// command stays as small as before.
    Download {
        target: DownloadTarget,
        choices: Option<Box<DownloadChoices>>,
    },
    /// Stops a download that has not finished and forgets it.
    CancelDownload {
        id: u64,
    },
    /// Tries a failed download again.
    RetryDownload {
        id: u64,
    },
    /// Remove Download…: deletes a finished download's file (ask first).
    RemoveDownload {
        id: u64,
    },
    /// Remove All Downloads…: every download, finished or not (ask first).
    RemoveAllDownloads,

    // ---- AI Sorting (ADR-0030) ------------------------------------------
    /// Sort… › Group By: groups `collection`'s songs by `by`, on the device;
    /// the `AiSorting` slice shows the grouping. A new grouping replaces the
    /// running one. Refused without Jellyfesh Pro.
    GroupSongs {
        collection: Collection,
        by: GroupBy,
    },
    /// Stops the running grouping.
    CancelGrouping,
    /// Sort Playlist: puts the Jellyfesh playlist `id` in the order of its
    /// finished grouping. Refused without Pro, and when the playlist changed
    /// after it was grouped.
    SortPlaylistByGroups {
        id: i64,
    },
    /// Make a Playlist for Each Group: one Jellyfesh playlist per group of
    /// the finished grouping, named as the app words it ("{name} – {group}"),
    /// each answered by `PlaylistCreated`. Refused without Pro.
    MakeGroupPlaylists {
        names: Vec<GroupName>,
    },
    /// On-Device Models: songs are sorted with this text model
    /// (`AiSortingSnapshot::models`) from now on, as `ChooseSpeechModel` does.
    ChooseTextModel {
        id: String,
    },
    /// Downloads a text model (`AiSortingSnapshot::models`).
    DownloadTextModel {
        id: String,
    },
    CancelTextModelDownload {
        id: String,
    },
    DeleteTextModel {
        id: String,
    },
    /// Clear Sorting Results: forgets every remembered group.
    ClearSortingResults,

    // ---- Radio (ADR-0035) -------------------------------------------------
    /// Starts Radio: the queue becomes one of the liked songs (the library's
    /// favourites and the sources' liked songs Radio may mix), playing, and
    /// songs like them follow, a few at a time (the `Radio` slice's `on`).
    /// Shuffle and repeat go off. Fails without liked songs ("Like a few
    /// songs, then start Radio."), and offline when none of them plays
    /// without the network.
    StartRadio,
    /// Stop Radio: the songs Radio queued after the one playing go, and no
    /// more follow; the song playing plays on. Playing anything else ends
    /// Radio too, as do Clear Queue and a remote session.
    StopRadio,

    // ---- v0.1.1: Refresh and whole lists (ADR-0044) ------------------------
    /// A page's Refresh: reloads what the page shows from the library and
    /// the sources, past what the core keeps for it (the Discover page shown
    /// last, For You's shelves while they are new, the search answers kept
    /// for a minute). The answers come as the page's usual events (a
    /// Discover page, search sections and browse pages with this command's
    /// id as their `request`; the `ForYou` and `SourceLibrary` slices), then
    /// `Event::Refreshed` with this command's id once every part has
    /// answered. Library lists the apps read again themselves.
    Refresh {
        page: RefreshPage,
    },
    /// Stops gathering a list for a Shuffle (`request`: its `PlayCollection`
    /// command, ADR-0044): the queue stays as it was, and a last
    /// `Event::CollectionLoading` says it is `done`.
    CancelCollectionLoading {
        request: CommandId,
    },

    // ---- v0.1.1: trying looks (ADR-0046) -----------------------------------
    /// Tries the looks of a modified copy of the `Settings` slice (Settings ›
    /// Appearance): the whole app shows them at once, but nothing is saved.
    /// The looks are the theme, the accent colour, transparency, the glass
    /// style, the panel material, the Now Playing backdrop and its Fluid
    /// Motion, and the lyrics' size, alignment, translation, romanization and
    /// lyrics bar ([`TrialChange`]); the copy's other fields are ignored. A
    /// trial starts when none is on, and several tries make one trial. While
    /// it is on, the `Settings` slice shows the tried looks over the saved
    /// settings, the `Look` and `Theme` slices follow them, Pro looks
    /// included (a preview), and the `Trial` slice says what is tried. A try
    /// that brings every look back to the saved ones ends the trial.
    TrySettings {
        settings: Settings,
    },
    /// Tries an appearance plugin's settings (Customize's page), as JSON
    /// matching its settings schema, like [`Command::TrySettings`]: the look
    /// it gives with them shows at once, Pro or not, and nothing is stored.
    /// Fails for a plugin without the `appearance` capability, or settings
    /// that do not fit its schema. Its look shows while it is the appearance
    /// plugin in use (the first enabled one).
    TryPluginSettings {
        id: String,
        settings_json: String,
    },
    /// Keep: saves the trial (its looks into the settings, the plugin's
    /// settings into the plugin) and ends it. A trial that tries a Pro look
    /// while Pro is off is not saved: [`TrialSnapshot::keeping`] turns on, the
    /// app opens its Pro sheet, and the core keeps the trial as soon as Pro
    /// is active (a code entered on that sheet). Nothing happens without a
    /// trial.
    KeepTrial,
    /// Undo: ends the trial; the saved looks show again. Apps send it when
    /// the page that started it is left without Keep. Nothing happens
    /// without a trial.
    UndoTrial,
}

/// A page whose Refresh ([`Command::Refresh`], ADR-0044) reloads what it
/// shows. The library's own lists have nothing kept in the core: the apps
/// read them again, and the core reloads the sources' parts of the page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RefreshPage {
    /// Home: the library's lists, and For You where Home shows it
    /// (`for_you`: phones), as [`RefreshPage::ForYou`] reloads it.
    Home { for_you: bool },
    /// For You: every source's shelf and Because You Played, however new.
    ForYou,
    /// Songs: the library's songs.
    Songs,
    /// Albums: the library's albums, then the sources' liked albums.
    Albums,
    /// Artists: the library's artists, then the sources' followed artists.
    Artists,
    /// Playlists: Jellyfesh's playlists, then the sources' playlists.
    Playlists,
    /// Favourites: the songs with the heart, then the sources' likes.
    Favourites,
    /// A Jellyfesh playlist's page.
    Playlist { id: i64 },
    /// A library album's page.
    Album { id: i64 },
    /// A library artist's page.
    Artist { id: i64 },
    /// Search results: the search again, every source asked afresh rather
    /// than shown the answers kept for a minute.
    Search { query: String, scope: SearchScope },
    /// A source's Discover page (`library` for the library's), fetched
    /// afresh and sent once, even when it is the page shown last.
    Discover { source: String },
    /// A source's page: its top level (`node` `None`) or an album, artist,
    /// playlist or folder it listed (`item_kind` says which): its first
    /// page afresh, as `Browse` page 0.
    Source {
        plugin: String,
        node: Option<String>,
        item_kind: Option<ItemKind>,
    },
}

/// What [`Command::Download`] downloads.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DownloadTarget {
    /// One song: a `TrackRef::Source` (what a source item's `track` holds).
    Track { track: TrackRef },
    /// Every song of an album or playlist a source listed (its
    /// `SourceItem::source`, `id` and `kind`).
    Collection {
        plugin: String,
        id: String,
        item_kind: ItemKind,
    },
}

/// A song to make lyrics for.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SongRef {
    /// The song playing now (a library track, a file or a source track).
    Current,
    /// A library song.
    Library { id: i64 },
}

/// An item to show details or comments for.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ItemRef {
    /// A library track.
    Track { id: i64 },
    /// A library album.
    Album { id: i64 },
    /// A library artist.
    Artist { id: i64 },
    /// An audio file that is not in the library.
    File { path: PathBuf },
    /// An item a source listed: its `SourceItem::source`, `kind` and `id`.
    Source {
        plugin: String,
        item_kind: ItemKind,
        id: String,
    },
}

/// What [`Command::Remote`] asks of the remote session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RemoteAction {
    /// Asks the service for its devices and state now (when the device
    /// picker opens).
    Refresh,
    /// Moves playback to the device with this id, playing there.
    Transfer { device: String },
    /// The playing device's volume, 0–100.
    SetVolume { percent: u32 },
    /// Stops controlling the service. Its player carries on as it was.
    End,
}

/// A group of tracks that plays as a unit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Collection {
    Album {
        id: i64,
    },
    Artist {
        id: i64,
    },
    Playlist {
        id: i64,
    },
    Favorites,
    /// Every song in the library, in the Songs page's order (`sort`, and
    /// `descending` as `TrackQuery` takes them).
    Songs {
        sort: jf_library::TrackSort,
        descending: bool,
    },
    Tracks {
        tracks: Vec<TrackRef>,
    },
    /// An album, playlist or other container from an online source (the
    /// `source`, `id` and `kind` of a [`SourceItem`]), fetched through its
    /// plugin: playable tracks only (an artist plays its albums). The queue
    /// starts with the first page and grows as the rest arrives.
    Source {
        plugin: String,
        id: String,
        item_kind: ItemKind,
    },
    /// A source's liked songs (its `library.likes` of songs, ADR-0024 §2), as
    /// Favourites lists them: fetched through its plugin, every page, like
    /// [`Collection::Source`] (ADR-0044). Not a remote source's.
    LikedSongs {
        plugin: String,
    },
}

/// Where a search looks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SearchScope {
    /// The library and every enabled source.
    All,
    Library,
    Plugin {
        id: String,
    },
}

/// How a source signs in (ADR-0004).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AuthMethod {
    Qr,
    Oauth,
    CookieImport,
    PasswordExchange,
    ApiKey,
}

/// Light, dark, or following the system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppearancePref {
    #[default]
    System,
    Light,
    Dark,
}

/// The Now Playing backdrop: the baked artwork backdrop, or Misty's own
/// field (Step 0: both are built so you can compare).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackdropStyle {
    #[default]
    Artwork,
    Misty,
}

/// Where the theme hue comes from.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum HueSource {
    /// The current track's artwork (fallback hue when there is none).
    #[default]
    Artwork,
    /// One fixed hue in degrees.
    Fixed { hue: f32 },
}

/// How much the app moves (Settings › Appearance › Animations; ADR-0056). The
/// system's own setting for less movement and Reduce Motion and Transparency
/// leave short fades of Lively and Calm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Animations {
    /// Springs, and lists that come in one after another.
    #[default]
    Lively,
    /// Short, soft movements.
    Calm,
    /// Every change shows at once.
    Off,
}

/// The smallest and the largest lyrics (`Settings::lyrics_scale`), and the
/// steps between them.
pub const LYRICS_SCALE_MIN: f32 = 0.6;
pub const LYRICS_SCALE_MAX: f32 = 2.0;
pub const LYRICS_SCALE_STEP: f32 = 0.05;

/// Reads `lyrics_scale`: a number, or one of the three sizes of before v0.2.0.
fn lyrics_scale<'de, D: serde::Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Saved {
        Scale(f32),
        Size(String),
    }
    Ok(match Saved::deserialize(d)? {
        Saved::Scale(scale) => scale,
        Saved::Size(size) => match size.as_str() {
            "small" => jf_tokens::lyrics::SCALE_SMALL,
            "large" => jf_tokens::lyrics::SCALE_LARGE,
            _ => 1.0,
        },
    })
}

/// How lyrics lines line up on Now Playing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LyricsAlign {
    /// The start edge (left in left-to-right text).
    #[default]
    Start,
    Center,
}

/// Everything the person sets in Preferences. The core stores it, applies
/// the playback, library and source parts itself, and shells apply the
/// appearance parts (ADR-0001: shells own platform UI).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub appearance: AppearancePref,
    pub style: BackdropStyle,
    /// `automatic` (Ice in light, Steel in dark) or one of the ten icon
    /// names (ADR-0017).
    pub app_icon: String,
    pub hue_source: HueSource,
    /// Fewer translucent layers and shorter motion, beyond the OS setting.
    pub reduce_effects: bool,
    /// How see-through glass is, from 0 (solid) to 1 (clearest); 0.5 keeps
    /// the tokens' own alphas. Shells apply it with
    /// [`jf_palette::glass_alpha`] (or [`Theme::with_transparency`]). The
    /// core keeps it within 0..=1.
    pub transparency: f32,
    /// Lyrics Size (the lyrics' menu and Settings › Appearance › Lyrics;
    /// ADR-0059): Now Playing's line, translation and romanization sizes
    /// multiply by it. 0.6 to 2.0 in steps of 0.05; 1 by default. Until
    /// v0.1.2 there were three sizes (`lyrics_size`), which are read as 0.8, 1
    /// and 1.2.
    #[serde(alias = "lyrics_size", deserialize_with = "lyrics_scale")]
    pub lyrics_scale: f32,
    pub lyrics_align: LyricsAlign,
    pub show_translation: bool,
    pub show_romanization: bool,
    pub crossfade: CrossfadeSettings,
    pub replaygain_mode: ReplayGainMode,
    pub preamp_db: f32,
    pub eq: EqSettings,
    /// `None` follows the system default output.
    pub output_device: Option<String>,
    /// Start playing the restored queue on launch (otherwise it waits,
    /// paused).
    pub resume_on_launch: bool,
    /// Rescan folders when their files change.
    pub watch_folders: bool,
    /// Allow Unofficial Plugins (ADR-0033, amending ADR-0012): every
    /// community (unofficial) plugin may run, bundled or installed from a
    /// file. Off by default. It turns on with
    /// [`Command::AllowCommunityPlugins`] once the person accepted its one
    /// warning; `SetSettings` can turn it off, and on again only once that
    /// warning was accepted. Off again, every community plugin stops, and
    /// their accounts and settings stay. Store builds keep it off.
    pub allow_community_plugins: bool,
    /// Check for Updates Automatically (direct downloads only; ADR-0021 §5):
    /// at most once a day. On by default.
    pub check_for_updates: bool,
    /// Show Lyrics Bar (Settings › Appearance › Lyrics): the one-line
    /// lyrics bar under the player ([`crate::lyrics_bar`]). On by default.
    pub show_lyrics_bar: bool,
    /// Desktop Lyrics (Settings › Appearance › Lyrics): the current line in
    /// a window of its own above other apps, on desktops. Off by default.
    pub desktop_lyrics: bool,
    /// Streaming Quality (Settings › Playback › Streaming and the bar's
    /// quality menu; ADR-0026 §1). `Auto` by default.
    pub streaming_quality: StreamingQuality,
    /// Settings › Downloads (ADR-0025 §2).
    pub downloads: DownloadSettings,
    /// Settings › Appearance › Mini Player (ADR-0026 §4).
    pub mini_player: MiniPlayerSettings,
    /// Now Playing Background (Settings › Appearance; ADR-0029 §6): the
    /// baked artwork backdrop, the Blurred Cover or Misty's field. `style`
    /// is kept in step for apps that still read it.
    pub now_playing_background: NowPlayingBackground,
    /// Panel Material (Settings › Appearance; Misty 1.2 MAT-05): settings
    /// panels on solid Cloud or a 90% frosted fill
    /// (`jf_tokens::panel::FROSTED_ALPHA`). The apps apply it.
    pub panel_material: PanelMaterial,
    /// Explore (Settings › Playback › Radio; ADR-0040): how far Radio
    /// reaches from the liked songs, from Familiar to Adventurous; Balanced
    /// by default. A change applies from Radio's next refill.
    pub radio_explore: RadioExplore,
    /// Glass Style (Settings › Appearance › Transparency; ADR-0039, Jellyfesh
    /// Pro). The apps draw [`LookSnapshot::glass_style`], which is Standard
    /// while Pro is off; this keeps the person's choice.
    pub glass_style: GlassStyle,
    /// Fluid Motion (Settings › Appearance › Now Playing Backdrop, with the
    /// Fluid backdrop; ADR-0039): Calm, Flowing or Lively.
    pub fluid_motion: FluidMotion,
    /// Vinyl (Now Playing's vinyl button; ADR-0038 §4): the artwork as a
    /// record that turns while music plays. Part of Customize, so the apps
    /// draw it only while [`LookSnapshot::vinyl`] says so (Pro active). Off
    /// by default.
    pub vinyl: bool,
    /// The welcome guide has been seen (ADR-0042): every app shows it once,
    /// at the first launch after which this is still off, and turns it on
    /// when the person closes it; Settings › About › Welcome Guide… opens it
    /// again without changing this. Off by default, also for settings saved
    /// before v0.1.1. Once on, it stays on: a `SetSettings` copy made before
    /// the guide was closed cannot turn it off again.
    pub welcome_seen: bool,
    /// The plugin guide has been seen (ADR-0048): every app shows it once,
    /// after the welcome guide, and turns this on when the person closes it;
    /// Plugin Guide… opens it again without changing this. Off by default,
    /// also for settings saved before v0.1.2. It stays on as `welcome_seen`
    /// does.
    pub plugin_guide_seen: bool,
    /// Opening Animation (Settings › Appearance; ADR-0047): the app icon
    /// draws itself over the window at a cold start, while the app loads
    /// underneath (`jf_tokens::opening`). On by default. The window is up
    /// before the core, so the apps keep a copy of this (and of `app_icon`)
    /// of their own and read it at the next start.
    pub opening_animation: bool,
    /// Navigation (Settings › Appearance › Layout; ADR-0050): where the
    /// places are in a wide window. Phones and narrow windows keep their
    /// tabs. The places and their order are the look's
    /// ([`LookSnapshot::sidebar`]) in all three.
    pub navigation: Navigation,
    /// Home (Settings › Appearance › Layout; ADR-0050): how Home's sections
    /// are laid out; which they are is the look's ([`LookSnapshot::home`]).
    pub home_layout: HomeLayout,
    /// Gradual Change (Settings › Appearance › Lyrics; ADR-0051): lyric lines
    /// brighten and dim gradually, a word fills with a soft edge, and lines
    /// fade further at the pane's top and bottom (`jf_tokens::lyrics`, the
    /// `*_GRADUAL` values and `SWEEP_EDGE`). On by default.
    pub lyrics_gradual: bool,
    /// The lyrics' font (ADR-0059): `system`, `rounded`, `serif`, `mono` or the
    /// name of a family on the device, as Customize's Typeface has them; `None`
    /// is the app's own. The look says what to draw
    /// ([`LookSnapshot::lyrics_typeface`], [`LookSnapshot::lyrics_font_family`]).
    pub lyrics_font: Option<String>,
    /// How heavy the lyrics are (ADR-0059, Jellyfesh Pro); `None` leaves it to
    /// the look. Draw [`LookSnapshot::lyrics_weight`].
    pub lyrics_weight: Option<LyricsWeight>,
    /// The colour of the words already sung (ADR-0059, Jellyfesh Pro); `None`
    /// leaves it to the look. Draw [`LookSnapshot::lyrics_highlight`].
    pub lyrics_colour: Option<LyricsHighlight>,
    /// Word by Word (ADR-0059): a word lights as it is sung, where the lyrics
    /// have times for words; off, the whole line lights when it begins. On by
    /// default.
    pub word_by_word: bool,
    /// Words Rise: with Word by Word, a word goes up a little as it is sung. On
    /// by default.
    pub word_rise: bool,
    /// Long Notes Grow: with Word by Word, a word that is held
    /// (`LyricTimeline::word_held`) swells letter by letter. On by default.
    pub word_grow: bool,
    /// Estimate the Words: lyrics with times for lines only get words spread
    /// over each line ([`LyricsSnapshot::estimated`]). Off by default.
    pub word_estimate: bool,
    /// Animations (Settings › Appearance; ADR-0056). Lively by default. The apps
    /// keep a copy of their own with that of `opening_animation`, which does not
    /// play while this is Off.
    pub animations: Animations,
    /// Proxy (Settings › Sources; docs/proxy.md): how everything Jellyfesh
    /// fetches reaches the internet.
    pub proxy: ProxySettings,
}

/// Which proxy Jellyfesh goes through, for sources, streams, covers,
/// downloads, models, the update check and Jellyfesh Pro alike. An address on
/// the local network never goes through one, whatever this says.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ProxySettings {
    pub mode: ProxyMode,
    /// With [`ProxyMode::Custom`]: `http://…`, `https://…` or `socks5://…`
    /// (`127.0.0.1:7890` alone is an HTTP proxy), tidied by the core. A name
    /// and password written in it move to `name` and the keystore. While it is
    /// blank, the system's proxies count; while it is no address
    /// ([`crate::proxy_address_ok`]), nothing that needs the proxy goes out.
    pub address: String,
    /// The name the proxy wants; blank when it wants none. Its password is
    /// [`Command::SetProxyPassword`]'s.
    pub name: String,
    /// Whether the keystore has a password for this name and address: the
    /// core's to say, whatever `SetSettings` sends.
    pub has_password: bool,
}

/// Where the proxy comes from ([`ProxySettings`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProxyMode {
    /// What the system uses, address by address ([`crate::SystemProxies`]).
    #[default]
    System,
    /// None at all.
    None,
    /// [`ProxySettings::address`].
    Custom,
}

/// Where the places are in a wide window (ADR-0050).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Navigation {
    /// The panel at the side, with the places' names.
    #[default]
    Sidebar,
    /// A bar at the top: the places and the search field.
    TopBar,
    /// A narrow strip of icons at the side.
    Rail,
}

/// How Home is laid out (ADR-0050).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HomeLayout {
    /// Shelves of covers.
    #[default]
    Shelves,
    /// Every section as columns of small rows, so more of the library shows
    /// at once.
    Compact,
}

/// What Now Playing shows behind it (ADR-0029 §6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NowPlayingBackground {
    /// The baked artwork backdrop (`ThemeSnapshot::backdrop_light`/`dark`).
    #[default]
    Artwork,
    /// The cover blurred at 96 px under a scrim
    /// (`ThemeSnapshot::blurred_cover_light`/`dark`), scaled up smoothly.
    BlurredCover,
    /// Misty's field at the theme's hue.
    Misty,
    /// Soft glows in the artwork's colours drifting behind Now Playing
    /// (`ThemeSnapshot::fluid`, `jf_palette::fluid_spec`; ADR-0039). Jellyfesh
    /// Pro: while Pro is off, [`LookSnapshot::backdrop`] is Artwork.
    Fluid,
}

/// What settings panels are made of (Misty 1.2 MAT-05).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PanelMaterial {
    /// Solid Cloud.
    #[default]
    Solid,
    /// A 90% frosted fill over the toolbar's blur.
    Frosted,
}

impl Settings {
    /// The lyrics' settings as the core keeps them: the size on a step within
    /// its range, a font that can be one, a colour of 24 bits.
    pub(crate) fn lyrics_in_range(&mut self) {
        self.lyrics_scale = if self.lyrics_scale.is_finite() {
            let steps = (self.lyrics_scale / LYRICS_SCALE_STEP).round();
            // Through hundredths, so that a step reads 1.15 and not 1.1500001.
            ((steps * LYRICS_SCALE_STEP * 100.0).round() / 100.0).clamp(LYRICS_SCALE_MIN, LYRICS_SCALE_MAX)
        } else {
            1.0
        };
        self.lyrics_font = self
            .lyrics_font
            .as_deref()
            .and_then(jf_plugin_host::schema::font_name)
            .map(str::to_owned);
        if let Some(LyricsHighlight::Custom { rgb }) = &mut self.lyrics_colour {
            *rgb &= 0x00FF_FFFF;
        }
    }

    /// Keeps `style` and `now_playing_background` in step (ADR-0029 §6).
    /// Against the settings `before` a change, the one that changed wins;
    /// settings saved before `now_playing_background` existed (`None`) read
    /// `style` Misty as Misty.
    pub(crate) fn backdrop_in_step(&mut self, before: Option<&Settings>) {
        let style = |background| match background {
            NowPlayingBackground::Misty => BackdropStyle::Misty,
            NowPlayingBackground::Artwork
            | NowPlayingBackground::BlurredCover
            | NowPlayingBackground::Fluid => BackdropStyle::Artwork,
        };
        match before {
            Some(before) if self.now_playing_background != before.now_playing_background => {
                self.style = style(self.now_playing_background);
            }
            Some(before) if self.style != before.style => {
                self.now_playing_background = match self.style {
                    BackdropStyle::Misty => NowPlayingBackground::Misty,
                    BackdropStyle::Artwork => NowPlayingBackground::Artwork,
                };
            }
            Some(_) => {}
            None => {
                if self.style == BackdropStyle::Misty {
                    self.now_playing_background = NowPlayingBackground::Misty;
                }
                self.style = style(self.now_playing_background);
            }
        }
    }
}

/// The streaming level asked of sources (ADR-0026 §1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StreamingQuality {
    /// Lossless, or High on a connection the platform reports as metered.
    #[default]
    Auto,
    /// The service's best master, for example 24-bit studio masters (API
    /// 1.4, ADR-0029 §2).
    Master,
    /// Lossless above CD quality: more than 16-bit or 48 kHz (API 1.4).
    HiRes,
    /// The original file or lossless.
    Lossless,
    /// About 320 kbit/s.
    High,
    /// About 160–192 kbit/s.
    Normal,
    /// Data saver, about 96–128 kbit/s.
    Low,
}

/// The quality downloads are asked for (ADR-0025 §2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DownloadQuality {
    /// The file exactly as the server keeps it.
    #[default]
    Original,
    /// The server's conversion at about 320 kbit/s (Opus where it can,
    /// otherwise AAC or MP3).
    High,
    /// About 192 kbit/s.
    Normal,
    /// About 128 kbit/s.
    Low,
}

/// The tags Jellyfesh writes into downloaded files (Settings › Downloads ›
/// Tags; ADR-0034 §3): converted files get the checked ones (and lose the
/// others), originals with Add Missing Tags gain the checked ones they lack.
/// All on by default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct DownloadTags {
    pub title: bool,
    pub artist: bool,
    pub album: bool,
    pub album_artist: bool,
    pub track: bool,
    pub disc: bool,
    pub year: bool,
    pub genre: bool,
    pub cover: bool,
    pub lyrics: bool,
}

impl Default for DownloadTags {
    fn default() -> Self {
        DownloadTags {
            title: true,
            artist: true,
            album: true,
            album_artist: true,
            track: true,
            disc: true,
            year: true,
            genre: true,
            cover: true,
            lyrics: true,
        }
    }
}

/// Settings › Downloads (ADR-0025 §2, ADR-0034, ADR-0041). Saved before a
/// field existed, it reads with the field's default; settings saved before
/// v0.1.0 read their Add Missing Cover and Lyrics as Add Missing Tags, and
/// Lyrics off as the Lyrics tag off.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "StoredDownloadSettings")]
pub struct DownloadSettings {
    /// The folder the person chose; `None` uses the default
    /// ([`DownloadsSnapshot::folder`] says which folder is in use).
    pub folder: Option<PathBuf>,
    pub quality: DownloadQuality,
    /// File Names: a template of `{artist}`, `{album_artist}`, `{album}`,
    /// `{title}`, `{track}`, `{disc}`, `{year}` and `{source}`, `/` between
    /// folders. Default `{album_artist}/{album}/{track} {title}`; a blank one
    /// is saved as the default. [`crate::download_template`] shows it as the
    /// name picker does, with its preview.
    pub name_template: String,
    /// Add Missing Tags: original files gain the checked [`Self::tags`] they
    /// lack. Off by default: originals stay byte for byte as the server
    /// keeps them.
    pub add_missing_tags: bool,
    /// The tags Jellyfesh writes: converted files always, originals with Add
    /// Missing Tags.
    pub tags: DownloadTags,
    /// Save .lrc Files: synced lyrics also go in a `.lrc` file beside the
    /// song. Off by default.
    pub save_lrc_files: bool,
    /// Save Cover Image: the cover as `cover.<ext>` in the album's folder, or
    /// named after the song when albums share a folder (ADR-0034 §2). Off by
    /// default.
    pub save_cover_image: bool,
    /// Wi-Fi Only: downloads wait while the network is metered (as an app
    /// reports with `SetNetworkState`). On by default; apps that report a
    /// metered network show it (Android).
    pub wifi_only: bool,
    /// Downloads at Once: 1–4 (the core keeps it within them), 2 by default.
    pub at_once: u32,
    /// Ask Each Time (ADR-0041): Download opens the Download sheet, with
    /// these settings as its choices, before anything downloads. On by
    /// default (the owner chose "Choose at each download"); off, Download
    /// starts at once with these settings. The apps decide; the core keeps
    /// it.
    pub ask_each_time: bool,
}

impl Default for DownloadSettings {
    fn default() -> Self {
        DownloadSettings {
            folder: None,
            quality: DownloadQuality::Original,
            name_template: jf_plugin_host::filenames::DEFAULT_TEMPLATE.to_owned(),
            add_missing_tags: false,
            tags: DownloadTags::default(),
            save_lrc_files: false,
            save_cover_image: false,
            wifi_only: true,
            at_once: 2,
            ask_each_time: true,
        }
    }
}

/// What the Download sheet chose for one download (ADR-0041): the folder,
/// the quality and what to include. The sheet starts from Settings ›
/// Downloads ([`DownloadChoices::from_settings`]); its choices apply to that
/// download only, unless `use_next_time` or `dont_ask_again` keeps them as
/// the settings too.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DownloadChoices {
    /// The folder; `None` keeps the settings' (the folder
    /// [`DownloadsSnapshot::folder`] names). A folder that is not the
    /// downloads folder joins the library as that one does.
    pub folder: Option<PathBuf>,
    pub quality: DownloadQuality,
    /// Add Missing Tags, for this download's original files.
    pub add_missing_tags: bool,
    /// The tags written (converted files always, originals with Add Missing
    /// Tags).
    pub tags: DownloadTags,
    /// Save .lrc Files, for this download.
    pub save_lrc_files: bool,
    /// Save Cover Image, for this download.
    pub save_cover_image: bool,
    /// Use These Settings Next Time: the choices also become Settings ›
    /// Downloads (its folder, quality, Add Missing Tags, tags and files).
    pub use_next_time: bool,
    /// Don't Ask Again: Ask Each Time goes off, and the choices become
    /// Settings › Downloads as with `use_next_time` (later downloads use them
    /// without asking).
    pub dont_ask_again: bool,
}

impl Default for DownloadChoices {
    fn default() -> Self {
        DownloadChoices::from_settings(&DownloadSettings::default())
    }
}

impl DownloadChoices {
    /// The sheet's first choices: Settings › Downloads as they are, the
    /// folder left to them, nothing kept.
    pub fn from_settings(settings: &DownloadSettings) -> DownloadChoices {
        DownloadChoices {
            folder: None,
            quality: settings.quality,
            add_missing_tags: settings.add_missing_tags,
            tags: settings.tags,
            save_lrc_files: settings.save_lrc_files,
            save_cover_image: settings.save_cover_image,
            use_next_time: false,
            dont_ask_again: false,
        }
    }

    /// Whether the choices become Settings › Downloads: Use These Settings
    /// Next Time, or Don't Ask Again (later downloads use the settings
    /// without asking, so they must be what was chosen).
    pub fn kept(&self) -> bool {
        self.use_next_time || self.dont_ask_again
    }

    /// `settings` with these choices: what one download uses. The name
    /// template, the network settings and Downloads at Once stay the
    /// settings'.
    pub fn applied_to(&self, settings: &DownloadSettings) -> DownloadSettings {
        DownloadSettings {
            folder: self.folder.clone().or_else(|| settings.folder.clone()),
            quality: self.quality,
            add_missing_tags: self.add_missing_tags,
            tags: self.tags,
            save_lrc_files: self.save_lrc_files,
            save_cover_image: self.save_cover_image,
            ..settings.clone()
        }
    }

    /// The settings after this download, when the choices are kept
    /// ([`Self::kept`]): the choices, and Ask Each Time off with Don't Ask
    /// Again. `None` when they change nothing.
    pub fn settings_after(&self, settings: &DownloadSettings) -> Option<DownloadSettings> {
        if !self.kept() {
            return None;
        }
        let mut after = self.applied_to(settings);
        if self.dont_ask_again {
            after.ask_each_time = false;
        }
        (after != *settings).then_some(after)
    }
}

impl DownloadSettings {
    /// The settings as the core keeps them: Downloads at Once within 1–4, and
    /// a blank template as the default.
    pub(crate) fn normalized(mut self) -> Self {
        self.at_once = self.at_once.clamp(1, 4);
        if self.name_template.trim().is_empty() {
            self.name_template = jf_plugin_host::filenames::DEFAULT_TEMPLATE.to_owned();
        }
        self
    }
}

/// [`DownloadSettings`] as any version saved them.
#[derive(Debug, Deserialize)]
#[serde(default)]
struct StoredDownloadSettings {
    folder: Option<PathBuf>,
    quality: DownloadQuality,
    name_template: String,
    /// Add Missing Cover and Lyrics before v0.1.0.
    #[serde(alias = "add_missing_cover_and_lyrics")]
    add_missing_tags: bool,
    tags: Option<DownloadTags>,
    /// Lyrics (in the tags) before v0.1.0.
    lyrics_in_tags: Option<bool>,
    save_lrc_files: bool,
    save_cover_image: bool,
    wifi_only: bool,
    at_once: u32,
    /// Saved before v0.1.1: on, as for a new person (ADR-0041).
    ask_each_time: bool,
}

impl Default for StoredDownloadSettings {
    fn default() -> Self {
        let d = DownloadSettings::default();
        StoredDownloadSettings {
            folder: d.folder,
            quality: d.quality,
            name_template: d.name_template,
            add_missing_tags: d.add_missing_tags,
            tags: None,
            lyrics_in_tags: None,
            save_lrc_files: d.save_lrc_files,
            save_cover_image: d.save_cover_image,
            wifi_only: d.wifi_only,
            at_once: d.at_once,
            ask_each_time: d.ask_each_time,
        }
    }
}

impl From<StoredDownloadSettings> for DownloadSettings {
    fn from(stored: StoredDownloadSettings) -> Self {
        let tags = stored.tags.unwrap_or(DownloadTags {
            lyrics: stored.lyrics_in_tags.unwrap_or(true),
            ..DownloadTags::default()
        });
        DownloadSettings {
            folder: stored.folder,
            quality: stored.quality,
            name_template: stored.name_template,
            add_missing_tags: stored.add_missing_tags,
            tags,
            save_lrc_files: stored.save_lrc_files,
            save_cover_image: stored.save_cover_image,
            wifi_only: stored.wifi_only,
            at_once: stored.at_once,
            ask_each_time: stored.ask_each_time,
        }
    }
}

/// The parts of a File Names template, as the name picker shows them
/// (ADR-0034 §1; `jf_plugin_model::filenames::template`). A
/// [`DownloadTemplate`] is what the picker draws ([`crate::download_template`]):
/// the template's parts, what is wrong with it (errors first, then the
/// warning [`TemplateIssue::NoTitle`]), whether it can be saved (apps keep a
/// template that cannot as a draft, with its first issue under it), and the
/// live preview, empty while it has no part.
pub use jf_plugin_host::filenames::template::{
    Edit as TemplateEdit, Field as TemplateField, Issue as TemplateIssue, Part as TemplatePart,
    Separator as TemplateSeparator, Shown as DownloadTemplate,
};

/// The mini player's window (ADR-0049; `jf-window`): what the person chooses
/// ([`MiniPlayerLayout`], [`MiniPlayerShape`], [`MiniPlayerSize`]), the window
/// that comes of it with every length resolved ([`LookSnapshot::mini_window`]),
/// and the screen edge it hides at ([`dock_window`]).
pub use jf_window::{
    Close as MiniWindowClose, Dock as WindowDock, Edge as WindowEdge, Layout as MiniPlayerLayout,
    Limits as MiniWindowLimits, Lines as MiniWindowLines, MiniWindow, Progress as MiniWindowProgress,
    Rect as WindowRect, Screen as WindowScreen, Shape as MiniPlayerShape, Size as MiniPlayerSize,
    dock as dock_window, first_place as first_window_place, resized as resized_window,
};

/// Settings › Appearance › Mini Player (ADR-0026 §4, ADR-0049). The apps
/// apply them, the window's size from [`LookSnapshot::mini_window`]; the core
/// keeps them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MiniPlayerSettings {
    /// Keep on Top: the mini player stays above other windows. On by default.
    pub keep_on_top: bool,
    /// Open When the Window Is Closed: closing the main window while music
    /// plays leaves the mini player. Off by default.
    pub open_when_window_closed: bool,
    /// The lyrics bar's current line in the mini player. On by default.
    pub show_lyrics_line: bool,
    /// Android: Mini Player in Picture-in-Picture when leaving the app while
    /// music plays. Off by default.
    pub android_pip: bool,
    /// Layout: Card, Cover or Bar.
    pub layout: MiniPlayerLayout,
    /// Shape: Rounded, Square or Capsule (a circle with the Cover layout).
    pub shape: MiniPlayerShape,
    /// Size: Small, Medium, Large, or Custom once the person dragged the
    /// window's edge.
    pub size: MiniPlayerSize,
    /// The dragged size, logical pixels, read with Custom.
    pub width: u32,
    pub height: u32,
    /// Hide at the Screen's Edge (Jellyfesh Pro): at the left, right or top
    /// edge of the screen the window slides out of sight but for a tab. On by
    /// default; without Pro it does nothing ([`MiniWindow::hide_at_edge`]).
    pub hide_at_edge: bool,
}

impl Default for MiniPlayerSettings {
    fn default() -> Self {
        MiniPlayerSettings {
            keep_on_top: true,
            open_when_window_closed: false,
            show_lyrics_line: true,
            android_pip: false,
            layout: MiniPlayerLayout::Card,
            shape: MiniPlayerShape::Rounded,
            size: MiniPlayerSize::Medium,
            width: 340,
            height: 122,
            hide_at_edge: true,
        }
    }
}

impl MiniPlayerSettings {
    /// The settings as the core keeps them: the dragged size within what the
    /// layout can have.
    pub(crate) fn normalized(mut self) -> Self {
        let (width, height) = jf_window::fit(self.layout, self.width as f32, self.height as f32);
        // Another size keeps the dragged one for the layout it was made in.
        if self.size == MiniPlayerSize::Custom {
            (self.width, self.height) = (width as u32, height as u32);
        }
        self
    }

    /// The window they give, with the look's corners and text size.
    pub(crate) fn window(&self, corner_scale: f32, text_scale: f32, pro: bool) -> MiniWindow {
        jf_window::mini_window(&jf_window::MiniWindowInputs {
            layout: self.layout,
            shape: self.shape,
            size: self.size,
            width: self.width as f32,
            height: self.height as f32,
            lyrics: self.show_lyrics_line,
            hide_at_edge: self.hide_at_edge && pro,
            corner_scale,
            text_scale,
        })
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            appearance: AppearancePref::System,
            style: BackdropStyle::Artwork,
            app_icon: "automatic".into(),
            hue_source: HueSource::Artwork,
            reduce_effects: false,
            transparency: 0.5,
            lyrics_scale: 1.0,
            lyrics_align: LyricsAlign::Start,
            show_translation: true,
            show_romanization: true,
            crossfade: CrossfadeSettings::default(),
            replaygain_mode: ReplayGainMode::Off,
            preamp_db: 0.0,
            eq: EqSettings::flat(),
            output_device: None,
            resume_on_launch: false,
            watch_folders: true,
            allow_community_plugins: false,
            check_for_updates: true,
            show_lyrics_bar: true,
            desktop_lyrics: false,
            streaming_quality: StreamingQuality::Auto,
            downloads: DownloadSettings::default(),
            mini_player: MiniPlayerSettings::default(),
            now_playing_background: NowPlayingBackground::Artwork,
            panel_material: PanelMaterial::Solid,
            radio_explore: RadioExplore::Balanced,
            glass_style: GlassStyle::Standard,
            fluid_motion: FluidMotion::Flowing,
            vinyl: false,
            welcome_seen: false,
            plugin_guide_seen: false,
            opening_animation: true,
            navigation: Navigation::Sidebar,
            home_layout: HomeLayout::Shelves,
            lyrics_gradual: true,
            lyrics_font: None,
            lyrics_weight: None,
            lyrics_colour: None,
            word_by_word: true,
            word_rise: true,
            word_grow: true,
            word_estimate: false,
            animations: Animations::Lively,
            proxy: ProxySettings::default(),
        }
    }
}

/// An equalizer preset ([`crate::eq_presets`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EqPreset {
    /// Stable name: `flat`, `bass_boost`, `vocal`, `treble`. Apps show it translated ("Flat",
    /// "Bass Boost", "Vocal", "Treble").
    pub id: String,
    /// Its bands, switched on, with a 0 dB preamp.
    pub settings: EqSettings,
}

/// The `Devices` slice.
#[derive(Debug, Clone, PartialEq)]
pub struct DevicesSnapshot {
    pub version: u64,
    pub devices: Vec<DeviceInfo>,
    /// The chosen device; `None` follows the system default.
    pub selected: Option<String>,
}

/// The badge a source shows (ADR-0004, ADR-0012).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginBadge {
    /// Signed by a key in the app's trust list.
    Official,
    /// Anything else: community, unofficial, opt-in.
    Community,
}

/// One installed source.
#[derive(Debug, Clone, PartialEq)]
pub struct PluginSummary {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    /// One line from the manifest, if it has one.
    pub description: Option<String>,
    pub badge: PluginBadge,
    /// Community packages: the fingerprint of the key that signed it
    /// (`None` when unsigned, or official).
    pub signing_key: Option<String>,
    /// Vendor playback: the service plays it, so no EQ, crossfade or
    /// visualization.
    pub vendor_playback: bool,
    /// Remote playback (ADR-0018): the service plays on the person's own
    /// devices and Jellyfesh is its remote control. Playing its tracks
    /// starts a remote session (the `Remote` slice); they never join the
    /// queue.
    pub remote_playback: bool,
    /// Manifest names: `auth`, `search`, `browse`, `resolve_stream`,
    /// `lyrics`, `artwork`, `recommendations`, `remote`.
    pub capabilities: Vec<String>,
    pub auth_methods: Vec<AuthMethod>,
    /// Whether the plugin can be used now.
    pub enabled: bool,
    /// Why it cannot be used, when the host turned it off (after it broke
    /// its limits three times in a row) or, for a community plugin, Allow
    /// Unofficial Plugins is off ("Unofficial plugins are turned off").
    pub disabled_reason: Option<String>,
    /// The active account's display name.
    pub account: Option<String>,
    /// Every signed-in account, in the order they were added; one is
    /// active (ADR-0029 §1).
    pub accounts: Vec<SourceAccount>,
    /// Attribution its views must show (`[content_policy]`), if any.
    pub attribution: Option<String>,
    pub settings_schema_json: String,
    pub settings_json: String,
    /// The package's icon as a PNG file in the cache folder (named by its
    /// content, so an update gets a new path).
    pub icon: Option<PathBuf>,
    /// Source (Settings › Sources) or Extension (Settings › Extensions:
    /// plugins that make lyrics or change the look and offer no music).
    pub kind: PluginKind,
    /// It has a Jellyfesh Pro capability (`make_lyrics`, `appearance`); its
    /// calls answer "needs Jellyfesh Pro" while Pro is inactive.
    pub requires_pro: bool,
    /// The host imports the manifest declares (`audio`, `speech`), for the
    /// install screen.
    pub permissions: Vec<String>,
    /// It has a Discover page of its own (`discover`).
    pub discover: bool,
    /// It describes items (`details`): biography, notes, facts.
    pub details: bool,
    /// It shows comments (`comments`): offer a Comments pane.
    pub comments: bool,
    /// It lists the person's likes and playlists (`library`, ADR-0024): it
    /// joins the `SourceLibrary` slice while it is on and signed in.
    pub library: bool,
    /// It offers downloads (`download`, ADR-0025): offer Download.
    pub download: bool,
    /// The streaming levels it offers (`content_policy.qualities`), best
    /// first; empty when the quality is set in the service.
    pub qualities: Vec<StreamingQuality>,
    /// Its server's address (the one the person typed) is on the local
    /// network by Android's definition ([`crate::address_is_local`]): Android
    /// apps targeting SDK 37 ask for `ACCESS_LOCAL_NETWORK` before using it.
    pub local_network: bool,
    /// A search of everything asks it (ADR-0028 §2): it is switched on,
    /// allowed, has `search`, and is signed in when it needs a sign-in. The
    /// apps show a "Searching…" section for each of these.
    pub searchable: bool,
    /// What the source gives Jellyfesh, in this order (ADR-0029 §4): from
    /// its manifest, less the lists of likes and playlists it said it does
    /// not keep. For "What {Service} gives Jellyfesh".
    pub offers: Vec<SourceOffer>,
    /// A community plugin older than this build's copy: the newer version,
    /// which is in Jellyfesh's Community Plugins
    /// ([`SourcesSnapshot::community_plugins_url`]; ADR-0029 §5).
    pub update: Option<String>,
}

/// One thing a source gives Jellyfesh (ADR-0029 §4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceOffer {
    Search,
    LikedSongs,
    LikedAlbums,
    LikedArtists,
    Playlists,
    Recommendations,
    Discover,
    Lyrics,
    Comments,
    Details,
    Downloads,
    QualityLevels,
    RemotePlayback,
}

/// One of a source's signed-in accounts (ADR-0029 §1).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SourceAccount {
    /// The core's id for it (`a1`, `a2`, …), for `SwitchAccount` and
    /// `SignOutAccount`; stable while the plugin stays installed.
    pub id: String,
    /// The name the service gave at sign-in.
    pub name: String,
    /// The source's calls use this account.
    pub active: bool,
}

/// Where Settings lists a plugin (ADR-0020 §5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginKind {
    /// A music source: Settings › Sources.
    Source,
    /// AI Lyrics, Customize and the like: Settings › Extensions.
    Extension,
}

/// A music service the apps offer in Sources → Add a Source
/// (`jf_plugin_model::presets`), listed while its official plugin is
/// installed. [`Command::ConnectSource`] connects to it.
#[derive(Debug, Clone, PartialEq)]
pub struct SourcePreset {
    /// Stable name: `jellyfin`, `navidrome`, `subsonic`.
    pub id: String,
    /// The service's own name.
    pub name: String,
    /// The plugin that connects to it.
    pub plugin: String,
    /// The plugin's sign-in methods, in its order.
    pub auth_methods: Vec<AuthMethod>,
    /// Whether the person types the server's address (a self-hosted server).
    pub needs_address: bool,
    /// The address set now, to fill the field with.
    pub address: Option<String>,
    /// An address to show as an example in that field.
    pub address_example: Option<String>,
    /// The plugin's signed-in account, if any.
    pub account: Option<String>,
}

/// Where sign-ins are kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SecretStorage {
    /// The system keystore, or the store the app passed in.
    #[default]
    Keystore,
    /// No keystore could be reached: sign-ins last until the app quits.
    SessionOnly,
}

/// The `Sources` slice.
#[derive(Debug, Clone, PartialEq)]
pub struct SourcesSnapshot {
    pub version: u64,
    pub plugins: Vec<PluginSummary>,
    /// The services offered in Sources → Add a Source, in their order.
    pub presets: Vec<SourcePreset>,
    /// Allow Unofficial Plugins is on: community plugins may run
    /// ([`Settings::allow_community_plugins`], ADR-0033).
    pub allow_community: bool,
    /// Turning on Allow Unofficial Plugins shows its one warning first
    /// (ADR-0033: may break the services' terms, may stop working at any
    /// time, for personal use only, and what downloading from them means),
    /// then sends [`Command::AllowCommunityPlugins`]: true until the person
    /// accepts it once, false in store builds.
    pub community_warning: bool,
    /// Whether sign-ins outlive this run (ADR-0015).
    pub secret_storage: SecretStorage,
    /// Set when online sources cannot run at all (turned off in this
    /// build's configuration, or the plugin host failed to start).
    pub unavailable: Option<String>,
    /// Plugins may be installed from files and community plugins allowed:
    /// false in store builds (App Store, Microsoft Store, Google Play;
    /// ADR-0021 §4), where the apps hide Install from File… and Allow
    /// Unofficial Plugins and the core refuses both.
    pub can_install_plugins: bool,
    /// Where this release's Community Plugins download is
    /// (`…/Jellyfesh-{version}-Community-Plugins.zip` on its release page),
    /// for [`PluginSummary::update`]; `None` when the build checks for updates
    /// somewhere other than GitHub's releases (ADR-0029 §5).
    pub community_plugins_url: Option<String>,
}

/// How a sign-in field is entered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthFieldKind {
    #[default]
    Text,
    Email,
    Url,
    /// Digits only, such as a one-time code.
    Number,
    /// A `Cookie:` header copied from a browser (cookie-import logins).
    CookieHeader,
}

/// A field to ask for during sign-in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthField {
    pub name: String,
    pub label: String,
    pub kind: AuthFieldKind,
    /// Mask the input (passwords, keys).
    pub secret: bool,
    /// The person must fill it in.
    pub required: bool,
    pub placeholder: Option<String>,
    /// A sentence of help under the input.
    pub help: Option<String>,
}

/// One step of a sign-in flow.
#[derive(Debug, Clone, PartialEq)]
pub enum AuthStep {
    /// Show `data` (usually a URL) as a QR code for the service's app to
    /// scan; the core polls the plugin meanwhile. The UI draws the code.
    ShowQr {
        data: String,
        /// One sentence for the person ("Scan with the Example app").
        hint: Option<String>,
        expires_at_ms: Option<i64>,
    },
    /// Show `code` large, to be entered on another device (`hint` says
    /// where); the core polls the plugin meanwhile. `qr`, when there is one,
    /// is the page where the code goes with the code filled in (plugin API
    /// 1.5, ADR-0036): the UI draws it as a QR code beside the code, with
    /// the shared words "Scan with your phone, sign in to {service} there,
    /// then approve." and "Your phone must reach {service} at the same
    /// address as this device."
    ShowCode {
        code: String,
        hint: String,
        expires_at_ms: Option<i64>,
        qr: Option<String>,
    },
    /// Open `url` in the browser; the core captures the redirect.
    OpenUrl {
        url: String,
    },
    AskFields {
        fields: Vec<AuthField>,
    },
    Waiting {
        message: String,
    },
    Done {
        account: String,
    },
    Failed {
        message: String,
    },
}

/// A sign-in flow moved to a new step.
#[derive(Debug, Clone, PartialEq)]
pub struct AuthUpdate {
    pub plugin: String,
    /// The flow: the id of the command that started it (`BeginLogin`,
    /// `AddAccount` or `ConnectSource`). Steps of any other flow, such as
    /// the `cancelled` that ends a login a newer one replaced, carry
    /// another number.
    pub flow: u64,
    pub step: AuthStep,
}

/// What a list row is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemKind {
    Track,
    Album,
    Artist,
    Playlist,
    Folder,
}

/// Artwork a UI can load: a local file or a URL.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum ArtworkRef {
    File(PathBuf),
    Url(String),
}

/// A search or browse result from the library or a source.
#[derive(Debug, Clone, PartialEq)]
pub struct SourceItem {
    /// `library` or the plugin's id.
    pub source: String,
    pub kind: ItemKind,
    /// The library id (as text) or the plugin's id for the item.
    pub id: String,
    pub title: String,
    /// Artist, or album artist for albums.
    pub subtitle: Option<String>,
    pub album: Option<String>,
    pub duration_ms: Option<u64>,
    pub artwork: Option<ArtworkRef>,
    /// Library items: the cover's hash, for [`crate::Core::artwork_thumbnail`]
    /// (as `TrackRow` and `Album` have it). `None` for sources' items, which
    /// have `artwork`.
    pub artwork_hash: Option<String>,
    /// False for items the service will not play here (region, paywall);
    /// they are never bypassed.
    pub playable: bool,
    pub unplayable_reason: Option<String>,
    /// For playable tracks: what goes into the queue (or, for a remote
    /// source, what starts its remote session).
    pub track: Option<TrackRef>,
    /// Other sources that have the same item (unified search).
    pub also_in: Vec<String>,
    /// An `https` link that opens the item in its service ("Open in
    /// {Service}"), when the source's plugin declares one for its kind
    /// (ADR-0018). The main action for items that cannot play here.
    pub link: Option<String>,
    /// Go to Artist for a source track or album: the source's id of its
    /// artist (`Browse { plugin: source, node: artist_id }` lists the
    /// artist's albums; `Details` with `ItemRef::Source { item_kind: Artist }`
    /// describes the artist). `None` for library items and when the source
    /// does not say.
    pub artist_id: Option<String>,
    /// Go to Album for a source track: the source's id of its album, for
    /// `Browse` and `Details` the same way.
    pub album_id: Option<String>,
    /// A source track with a finished download: it plays the file (offline
    /// too); show the Downloaded mark.
    pub downloaded: bool,
}

/// Results from one source for one search: its section of the results.
///
/// The library answers at once, then each source as it answers (or fails,
/// or misses its deadline, with `error` set). Answers are merged and
/// de-duplicated across sources (same ISRC, or the same normalised title,
/// primary artist and duration within 2 s): an item several sources have
/// appears once, in the section of its first playable copy (the library's,
/// when the library has it), and lists the other sources in `also_in`. So
/// a source's `items` are what it adds to the sources before it, in its
/// own order.
///
/// When a source's answer changes an earlier section (a library track it
/// also has gains it in `also_in`; an item locked in an earlier source
/// moves to this one, which can play it), the earlier source's section is
/// sent again, right before this one. Show the latest update per `source`,
/// library first, the others in the order they first arrived. Sources whose
/// terms forbid unified search are only searched with
/// [`SearchScope::Plugin`].
#[derive(Debug, Clone, PartialEq)]
pub struct SearchUpdate {
    /// The `Search` command these results answer.
    pub request: CommandId,
    pub query: String,
    /// `library` or the plugin's id.
    pub source: String,
    /// The source's section for the All tab: with `merged`, its results less
    /// those an earlier section shows; otherwise all its results.
    pub items: Vec<SourceItem>,
    /// Whether the section is part of the merged results (the library and
    /// the sources whose terms allow merging: From Your Sources). A section
    /// with `merged` false (Spotify, QQ Music) is never de-duplicated against
    /// others and never shown beside their rows: the All tab links to its own
    /// tab ("Results from Spotify") instead (ADR-0024 §4).
    pub merged: bool,
    /// The source's own results, kind by kind (Songs, Albums, Artists,
    /// Playlists), for its tab: never de-duplicated, each with the cursor of
    /// its Show More (`SearchMore`).
    pub groups: Vec<SearchGroup>,
    /// Why the source has no results (failed, or did not answer in time).
    pub error: Option<String>,
    /// True on the last message for this request.
    pub done: bool,
}

/// One kind of a source's search results.
#[derive(Debug, Clone, PartialEq)]
pub struct SearchGroup {
    pub kind: ItemKind,
    pub items: Vec<SourceItem>,
    /// Send `SearchMore { plugin: source, kind, cursor: next }` for more;
    /// `None` when there are no more.
    pub next: Option<String>,
    /// How many there are in all, when the source says.
    pub total: Option<u32>,
}

/// More of one kind of a source's results (`Command::SearchMore`): add
/// `items` to that group and keep `next` as its cursor.
#[derive(Debug, Clone, PartialEq)]
pub struct SearchPage {
    /// The `SearchMore` command it answers.
    pub request: CommandId,
    pub query: String,
    pub source: String,
    pub kind: ItemKind,
    pub items: Vec<SourceItem>,
    pub next: Option<String>,
    pub error: Option<String>,
}

/// One page of a source's catalogue.
#[derive(Debug, Clone, PartialEq)]
pub struct BrowseUpdate {
    pub request: CommandId,
    pub plugin: String,
    pub node: Option<String>,
    pub items: Vec<SourceItem>,
    pub next_page: Option<u32>,
    pub error: Option<String>,
}

/// A row in a track list (playlist, favourites, history): the track and
/// what to show for it.
#[derive(Debug, Clone, PartialEq)]
pub struct TrackRow {
    /// What to queue to play the row: a library track, a file (one that is
    /// not in the catalogue) or a source track.
    pub track: TrackRef,
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub duration_ms: Option<u64>,
    /// A source track's image URL. Library rows have `artwork_hash` instead.
    pub artwork: Option<ArtworkRef>,
    /// Library rows: the artwork's hash, for [`crate::Core::artwork_thumbnail`].
    pub artwork_hash: Option<String>,
    pub favorite: bool,
    /// The file is gone; the row cannot play.
    pub missing: bool,
    /// A source track with a finished download (it plays the file): show the
    /// Downloaded mark.
    pub downloaded: bool,
    /// A source track: the source's id of its artist, for Go to Artist (as
    /// [`SourceItem::artist_id`]). `None` for library rows and files, and for
    /// songs stored before v0.0.9 until they are played or saved again.
    pub artist_id: Option<String>,
    /// A source track: the source's id of its album, for Go to Album (as
    /// [`SourceItem::album_id`]).
    pub album_id: Option<String>,
    /// A source track: the `https` link that opens it in its service ("Open
    /// in {Service}"), from its plugin's link templates as
    /// [`SourceItem::link`]. `None` when the plugin declares none.
    pub link: Option<String>,
}

/// A playlist in the library.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaylistSummary {
    pub id: i64,
    pub name: String,
    pub entry_count: u32,
    pub duration_ms: u64,
    pub updated_at_ms: i64,
    pub artwork_hash: Option<String>,
}

/// One entry of a playlist.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaylistEntry {
    pub entry_id: i64,
    pub position: u32,
    pub row: TrackRow,
}

/// Transport state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Nothing playing (never started, or stopped).
    Stopped,
    Playing,
    Paused,
    /// The queue played to its end.
    Ended,
}

/// The `Playback` slice.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaybackSnapshot {
    pub version: u64,
    pub status: Status,
    /// Time base for progress bars and lyrics: UIs extrapolate from it each
    /// frame instead of asking the core.
    pub anchor: PlaybackAnchor,
    pub volume: f32,
    pub eq: EqSettings,
    pub replaygain_mode: ReplayGainMode,
    pub preamp_db: f32,
}

/// Number of upcoming entries carried in a [`QueueSnapshot`]. Longer views
/// page through [`crate::Core::queue_window`].
pub const UP_NEXT_WINDOW: usize = 50;

/// One entry of the `Queue` slice (and of [`crate::Core::queue_window`]).
/// `uid` is unique within the queue for the entry's whole life, so the same
/// track can be queued twice and UIs can key rows (and animate moves) by it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueItem {
    pub uid: u64,
    pub track: TrackRef,
    /// Open in {Service} (ADR-0028 §3): a source song's page, from its
    /// plugin's link templates as for [`TrackRow::link`]. `None` for library
    /// songs and files, and when the plugin is gone or has no template.
    pub link: Option<String>,
}

/// The `Queue` slice.
#[derive(Debug, Clone, PartialEq)]
pub struct QueueSnapshot {
    pub version: u64,
    pub len: usize,
    pub position: Option<usize>,
    pub current: Option<QueueItem>,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    /// The next entries in playback order, at most [`UP_NEXT_WINDOW`].
    pub up_next: Vec<QueueItem>,
}

/// What is playing, with display metadata.
#[derive(Debug, Clone, PartialEq)]
pub struct NowPlaying {
    pub uid: u64,
    pub track: TrackRef,
    /// The audio file, for local tracks.
    pub path: Option<PathBuf>,
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub duration_ms: Option<u64>,
    /// Artwork: a cached file for local tracks, a URL for online ones.
    pub artwork: Option<ArtworkRef>,
    /// Stream format, once the engine has opened the file.
    pub format: Option<TrackInfo>,
    /// Opens the track in its service, for source tracks whose plugin
    /// declares links.
    pub link: Option<String>,
    /// `artist` in pieces, each artist's name with its page (ADR-0038 §3):
    /// see [`ArtistLink`]. Empty without an artist.
    pub artists: Vec<ArtistLink>,
    /// The album's page, which `album` opens (ADR-0038 §3): the library's
    /// album ([`ItemRef::Album`]) or the source's ([`ItemRef::Source`] with
    /// `item_kind: Album`, for `Browse` and `Details`, when the source gave
    /// the album's id). `None` for files and without an album.
    pub album_page: Option<ItemRef>,
    /// What is playing, as decoded (ADR-0022 §3): codec, sample rate, bit
    /// depth, channels, bitrate and the quality label, once the engine has
    /// opened it; `None` before. The facts of the quality menu's format line
    /// ("FLAC · 24-bit · 96 kHz", "AAC · 256 kbit/s"); for a source stream the
    /// plugin's codec and bitrate fill in what the decoder does not say.
    pub quality: Option<AudioFormat>,
    /// The levels the quality menu offers for what plays (ADR-0026 §2–3), in
    /// the menu's order: `Auto`, then the source's levels best first. Empty
    /// when there is no choice; `quality_note` says why.
    pub qualities: Vec<StreamingQuality>,
    /// Why `qualities` is empty.
    pub quality_note: Option<QualityNote>,
    /// The level the playing stream was asked for (`Auto` resolved: Lossless,
    /// or High on a metered network); `None` for files.
    pub quality_level: Option<StreamingQuality>,
}

/// A piece of the artist line Now Playing shows (ADR-0038 §3): an artist's
/// name and the page it opens, or the text between names. The pieces' texts,
/// joined, are the artist as shown ([`NowPlaying::artist`]); a piece with a
/// `page` is a link.
///
/// * A library song: each of its artists (`Library::artist_pieces`), linked
///   to the library's artist page ([`ItemRef::Artist`]).
/// * A source's song: its primary artist (the name before the first `,`,
///   `&`, `feat.`… as merging takes it) linked to the source's artist page
///   ([`ItemRef::Source`] with `item_kind: Artist`) when the source gave the
///   artist's id; plugins name only that one, so the others are plain text.
/// * A file: plain text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtistLink {
    pub text: String,
    /// The page the name opens; `None` for plain text.
    pub page: Option<ItemRef>,
}

/// Why the quality menu offers no levels; the apps word it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QualityNote {
    /// Library songs, files and downloads: "Files play as they are."
    FilesPlayAsTheyAre,
    /// Remote playback, or a source that offers no levels: "Quality is set
    /// in {service}."
    SetInService { service: String },
}

/// What a remote device is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RemoteDeviceKind {
    Computer,
    Smartphone,
    Speaker,
    Tv,
    Car,
    Other,
}

/// A device a remote source can play on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteDevice {
    pub id: String,
    pub name: String,
    pub kind: RemoteDeviceKind,
    /// The device playing (or last playing) for this account.
    pub active: bool,
    /// Its volume, 0–100, when it lets Jellyfesh change it.
    pub volume_percent: Option<u32>,
}

/// The `Remote` slice: the remote session, while Jellyfesh controls a
/// service's own player (ADR-0018). Apps show it as Now Playing instead of
/// the engine's track while `source` is set.
///
/// The core asks the service for its state every second while it plays and
/// every five seconds while it is paused (less often after errors), and
/// ends the session after ten minutes without playing, after
/// [`RemoteAction::End`], or when local playback starts.
#[derive(Debug, Clone, PartialEq)]
pub struct RemoteSnapshot {
    pub version: u64,
    /// The source in control; `None` when there is no remote session.
    pub source: Option<String>,
    /// That source's name, for "Playing on {device} · {source}".
    pub source_name: Option<String>,
    pub status: Status,
    /// The track playing, as the service reports it.
    pub item: Option<SourceItem>,
    /// `item`'s artist in pieces, as [`NowPlaying::artists`].
    pub artists: Vec<ArtistLink>,
    /// `item`'s album page in the source, as [`NowPlaying::album_page`].
    pub album_page: Option<ItemRef>,
    /// The album or playlist it plays from, when the service says.
    pub context: Option<SourceItem>,
    /// Time base for the progress bar, like the playback slice's.
    pub anchor: PlaybackAnchor,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    /// The device playing.
    pub device: Option<RemoteDevice>,
    /// Every device the service lists, for the device picker.
    pub devices: Vec<RemoteDevice>,
    /// What went wrong last talking to the service, until a call succeeds.
    pub error: Option<String>,
    /// The quality menu's note while a session runs: the service sets the
    /// quality (`SetInService`); `None` without a session.
    pub quality_note: Option<QualityNote>,
}

/// An item an [`ExternalPlayer`] plays or reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalItem {
    pub kind: ItemKind,
    /// The player's own id for it.
    pub id: String,
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub duration_ms: Option<u64>,
    pub artwork_url: Option<String>,
}

/// What an [`ExternalPlayer`] is doing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalState {
    pub item: Option<ExternalItem>,
    /// The album or playlist it plays from, when it knows.
    pub context: Option<ExternalItem>,
    pub playing: bool,
    pub position_ms: u64,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub device: Option<RemoteDevice>,
}

/// A player an app provides (ADR-0018 item 5), such as MusicKit's on macOS,
/// registered with [`crate::Core::register_external_player`] under a
/// reserved source id. The core drives it exactly like a remote source's
/// `remote` export: playing tracks whose `SourceTrack::plugin` is that id
/// starts a remote session, and the `Remote` slice follows it.
///
/// The core calls it from the remote session's own thread, never from the
/// actor or the app's main thread; each call may block until the player
/// answers (at most a few seconds). Errors are shown as the slice's `error`.
pub trait ExternalPlayer: Send + Sync {
    fn devices(&self) -> Result<Vec<RemoteDevice>, String>;
    /// `None` when nothing plays.
    fn state(&self) -> Result<Option<ExternalState>, String>;
    /// Plays `tracks` from `start`, or the album or playlist `context` from
    /// its track `start` (then `tracks` is empty).
    fn play(
        &self,
        context: Option<ExternalItem>,
        tracks: Vec<ExternalItem>,
        start: u32,
    ) -> Result<(), String>;
    fn resume(&self) -> Result<(), String>;
    fn pause(&self) -> Result<(), String>;
    fn next(&self) -> Result<(), String>;
    fn previous(&self) -> Result<(), String>;
    fn seek(&self, position_ms: u64) -> Result<(), String>;
    /// 0–100; players without a volume answer an error.
    fn set_volume(&self, percent: u32) -> Result<(), String>;
    fn set_shuffle(&self, on: bool) -> Result<(), String>;
    fn set_repeat(&self, mode: RepeatMode) -> Result<(), String>;
    fn transfer(&self, device: String) -> Result<(), String>;
}

/// Where lyrics came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LyricsSource {
    /// A `.ttml`, `.lrc` or `.vtt` file next to the audio file.
    Sidecar(PathBuf),
    /// Lyrics stored in the audio file's tags.
    Embedded,
    /// The plugin with this id (its attribution, if any, is in
    /// `LyricDoc::source.origin`).
    Plugin(String),
    /// Made by AI Lyrics (ADR-0019): the plugin and the engine, shown as
    /// "Made by AI Lyrics · {engine}".
    Made { plugin: String, engine: String },
}

/// The `Lyrics` slice for the current track.
#[derive(Debug, Clone, PartialEq)]
pub struct LyricsSnapshot {
    pub uid: u64,
    pub doc: Option<LyricDoc>,
    /// Flat arrays for the per-frame cursor lookup.
    pub timeline: Option<LyricTimeline>,
    pub source: Option<LyricsSource>,
    /// The words' times in `doc` and `timeline` are a guess
    /// (`Settings::word_estimate`; ADR-0059 §4): the lyrics have times for lines
    /// only, and Now Playing › Info still says so.
    pub estimated: bool,
}

/// The `Theme` slice: Misty colours from the artwork's hue, and baked Now
/// Playing backdrops.
#[derive(Debug, Clone, PartialEq)]
pub struct ThemeSnapshot {
    pub uid: Option<u64>,
    pub hue: f32,
    /// False when the hue is the fallback (no artwork, or artwork too grey).
    pub from_artwork: bool,
    pub light: Theme,
    pub dark: Theme,
    pub backdrop_light: Option<PathBuf>,
    pub backdrop_dark: Option<PathBuf>,
    /// The Blurred Cover (ADR-0029 §6), baked for every cover beside the
    /// backdrop: draw it scaled up smoothly when `now_playing_background` is
    /// `BlurredCover`.
    pub blurred_cover_light: Option<PathBuf>,
    pub blurred_cover_dark: Option<PathBuf>,
    /// The Fluid backdrop's four colours for each appearance (ADR-0039): from
    /// the artwork, or the field's colours at `hue` without one.
    pub fluid: FluidPalette,
}

/// Library scan progress.
#[derive(Debug, Clone)]
pub enum ScanStatus {
    Progress(ScanProgress),
    Finished(ScanReport),
    Failed(String),
}

/// Everything a UI mirrors. Each slice carries its own version.
#[derive(Debug, Clone)]
pub struct Snapshot {
    pub playback: PlaybackSnapshot,
    pub queue: QueueSnapshot,
    pub now_playing: Option<Arc<NowPlaying>>,
    pub lyrics: Option<Arc<LyricsSnapshot>>,
    pub theme: Option<Arc<ThemeSnapshot>>,
    pub library_revision: u64,
    pub scanning: bool,
    pub settings: Arc<Settings>,
    pub devices: Arc<DevicesSnapshot>,
    pub sources: Arc<SourcesSnapshot>,
    pub remote: Arc<RemoteSnapshot>,
    pub muted: bool,
    /// AI Lyrics (ADR-0019).
    pub ai_lyrics: Arc<AiLyricsSnapshot>,
    /// AI Sorting (ADR-0030).
    pub ai_sorting: Arc<AiSortingSnapshot>,
    /// The look, every value resolved (ADR-0020).
    pub look: Arc<LookSnapshot>,
    /// Jellyfesh Pro (ADR-0021).
    pub pro: Arc<ProSnapshot>,
    /// Update checks (ADR-0021 §5).
    pub update: Arc<UpdateSnapshot>,
    /// The sources' likes and playlists (ADR-0024 §2).
    pub source_library: Arc<SourceLibrarySnapshot>,
    /// Downloads (ADR-0025).
    pub downloads: Arc<DownloadsSnapshot>,
    /// Radio (ADR-0035).
    pub radio: Arc<RadioSnapshot>,
    /// Looks being tried (ADR-0046).
    pub trial: Arc<TrialSnapshot>,
}

/// What the core tells subscribers. Slices arrive whole whenever their
/// version changes.
#[derive(Debug, Clone)]
#[allow(
    clippy::large_enum_variant,
    reason = "the Queue slice stays inline, as the Linux app keeps it; an event is a few hundred bytes"
)]
pub enum Event {
    Playback(PlaybackSnapshot),
    Queue(QueueSnapshot),
    NowPlaying(Option<Arc<NowPlaying>>),
    Lyrics(Arc<LyricsSnapshot>),
    Theme(Arc<ThemeSnapshot>),
    Scan(ScanStatus),
    /// The catalogue, a playlist, a favourite or a play count changed: lists
    /// query again. `revision` only grows.
    LibraryChanged {
        revision: u64,
    },
    /// `CreatePlaylist` or `ImportPlaylist` (command `request`) made playlist `id`.
    PlaylistCreated {
        request: CommandId,
        id: i64,
    },
    Settings(Arc<Settings>),
    Devices(Arc<DevicesSnapshot>),
    Sources(Arc<SourcesSnapshot>),
    /// The remote session changed (see [`RemoteSnapshot`]).
    Remote(Arc<RemoteSnapshot>),
    Auth(AuthUpdate),
    SearchResults(Arc<SearchUpdate>),
    BrowsePage(Arc<BrowseUpdate>),
    /// A source is buffering the current track (rate-0 anchors meanwhile).
    Buffering {
        uid: u64,
        buffering: bool,
    },
    CommandFailed {
        id: CommandId,
        error: String,
    },
    /// A problem not tied to a command (an unreadable file during playback).
    Error {
        message: String,
    },
    /// The `AiLyrics` slice changed.
    AiLyrics(Arc<AiLyricsSnapshot>),
    /// The `AiSorting` slice changed (ADR-0030).
    AiSorting(Arc<AiSortingSnapshot>),
    /// The `Look` slice changed.
    Look(Arc<LookSnapshot>),
    /// The `Pro` slice changed.
    Pro(Arc<ProSnapshot>),
    /// The `Update` slice changed.
    Update(Arc<UpdateSnapshot>),
    /// A Discover page (`Command::Discover`).
    Discover(Arc<DiscoverPage>),
    /// An item's details (`Command::Details`).
    Details(Arc<DetailsPage>),
    /// A page of comments (`Command::Comments`).
    Comments(Arc<CommentsPage>),
    /// A source picture asked for with [`crate::Core::source_artwork`] is in
    /// the cache (`path`), or cannot be had (`None`: stop waiting).
    Artwork(Arc<ArtworkReady>),
    /// More of one kind of a source's search results (`Command::SearchMore`).
    SearchPage(Arc<SearchPage>),
    /// The `SourceLibrary` slice changed.
    SourceLibrary(Arc<SourceLibrarySnapshot>),
    /// More of a source's list (`Command::SourceLibraryMore`).
    SourceLibraryPage(Arc<SourceLibraryPage>),
    /// The `Downloads` slice changed.
    Downloads(Arc<DownloadsSnapshot>),
    /// How a CSV import goes, and how it ended (`ImportPlaylist`).
    PlaylistImport(Arc<PlaylistImportUpdate>),
    /// The `ForYou` slice changed.
    ForYou(Arc<ForYouSnapshot>),
    /// The `Radio` slice changed (ADR-0035).
    Radio(Arc<RadioSnapshot>),
    /// A page's Refresh ended (`request`: its `Command::Refresh`): every part
    /// it reloaded has answered. `error` is the first part that failed, in
    /// its words; what the page showed before stays (ADR-0044).
    Refreshed {
        request: CommandId,
        error: Option<String>,
    },
    /// How gathering a source's list for a Shuffle goes (ADR-0044).
    CollectionLoading(Arc<CollectionLoadingUpdate>),
    /// The `Trial` slice changed (ADR-0046).
    Trial(Arc<TrialSnapshot>),
}

/// How a source's long list loads. A Shuffle gathers every page first
/// (ADR-0044): sent as a page comes while more are to come, and once more
/// when the list is in (`done`), just before the queue changes, or when it
/// was cancelled, replaced or failed (the command's `CommandFailed` then says
/// why). Any other list says so only once its source keeps it waiting
/// (`notice`, ADR-0053), and from then on as a Shuffle does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectionLoadingUpdate {
    /// The command that loads the list (`PlayCollection`, `EnqueueCollection`…).
    pub request: CommandId,
    /// Songs loaded so far.
    pub loaded: usize,
    /// How many items the list has, when the source says.
    pub total: Option<usize>,
    /// The most songs of the list that are loaded (`jf_plugin_host::gather::SONGS`
    /// for a Shuffle).
    pub limit: usize,
    /// The list is in, or loading it stopped.
    pub done: bool,
    /// The list has more than `limit` songs: its first `limit` are shuffled
    /// ("Shuffling the first {limit} songs.").
    pub capped: bool,
    /// Why the list is not whole yet (v0.1.2, ADR-0053). While it loads
    /// (`done` is false): what it waits for; Jellyfesh asks again by itself.
    /// With `done`: why it ended early; the songs loaded are in the queue, and
    /// after `Busy` and `Unreachable` Jellyfesh asks for the rest with the
    /// next song. The person can ask for it too (Load the Rest): any
    /// [`Command::Refresh`] goes on with the list. Shown where the loading is
    /// shown, never as an alert: it is not a playback error.
    pub notice: Option<ListNotice>,
}

/// Why a source's list is not whole yet (v0.1.2, ADR-0053).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListNotice {
    /// The service (its display name) says that it is asked too often.
    Busy { service: String },
    /// The service cannot be reached.
    Unreachable { service: String },
    /// Something else, which waiting does not mend (a sign-in that ended),
    /// in the words of the core or the source.
    Failed { service: String, error: String },
}

// ---- AI Lyrics (ADR-0019) ------------------------------------------------------------------------

/// Where AI Lyrics recognises the words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiLyricsMode {
    /// Whisper in the app; nothing leaves the device.
    OnDevice,
    /// The person's own provider, with their API key, after consent.
    Online,
}

/// What making lyrics would do now (the plugin's plan).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiLyricsPlan {
    pub mode: AiLyricsMode,
    /// The engine, in the plugin's words: "Whisper Base on this device".
    pub engine: String,
    /// The origin the online mode sends audio to (`https://api.openai.com`).
    pub upload_to: Option<String>,
    /// Lyrics are made for each song that starts playing without synced
    /// lyrics.
    pub automatic: bool,
}

/// What must happen before lyrics can be made. Apps show the matching
/// prompt ("Download the Base model (142 MB) to make lyrics on this device.").
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AiLyricsNeed {
    /// Ready: `MakeLyrics` works.
    Nothing,
    /// Jellyfesh Pro is inactive: show the Pro sheet.
    Pro,
    /// The online mode needs the person's API key: open AI Lyrics settings
    /// (its Sign In).
    SignIn,
    /// Ask "Send This Song to {origin}?" and answer with
    /// `AllowAudioUpload { plugin, origin }`.
    Consent { origin: String },
    /// Download this model first (`DownloadSpeechModel { id }`).
    Model { id: String, name: String, bytes: u64 },
    /// Making lyrics cannot work as set up; the text says why.
    Unavailable { reason: String },
}

/// Where a lyrics job is.
#[derive(Debug, Clone, PartialEq)]
pub enum LyricsJobStage {
    /// Behind another job.
    Waiting,
    /// "Reading Audio…"
    ReadingAudio,
    /// "Sending to {origin}…"
    Sending {
        origin: String,
    },
    /// "Recognising… 42%" (`fraction` 0–1).
    Recognising {
        fraction: f32,
    },
    /// "Timing Words…"
    TimingWords,
    /// Finished: the song's lyrics show as made by AI Lyrics.
    Done,
    /// "Couldn't make lyrics: {message}" with Try Again.
    Failed {
        message: String,
    },
    Cancelled,
}

/// A lyrics job. Finished jobs stay listed (the newest 20) so the apps can
/// show how they ended.
#[derive(Debug, Clone, PartialEq)]
pub struct LyricsJob {
    pub id: u64,
    pub title: String,
    pub artist: Option<String>,
    /// The queue entry it is for, when it was made for the song playing.
    pub uid: Option<u64>,
    /// The library track it is for, when the song is in the library.
    pub library_id: Option<i64>,
    pub stage: LyricsJobStage,
}

/// Where an on-device speech model is.
#[derive(Debug, Clone, PartialEq)]
pub enum SpeechModelStatus {
    NotDownloaded,
    /// "Downloading… 35%" (`fraction` 0–1).
    Downloading {
        fraction: f32,
    },
    Ready,
    Failed {
        message: String,
    },
}

/// An on-device speech model ("Base · 148 MB"): a row of On-Device Models
/// (`docs/models.md`).
#[derive(Debug, Clone, PartialEq)]
pub struct SpeechModelState {
    /// `tiny`, `base`, `small-q5_1`, … (`jf_speech::catalogue`).
    pub id: String,
    /// The same in every language.
    pub name: String,
    /// What is downloaded.
    pub bytes: u64,
    pub state: SpeechModelStatus,
    /// What an interrupted download left: the next one goes on from there,
    /// and `DeleteSpeechModel` removes it.
    pub kept_bytes: u64,
    /// What it is good at: the line under its name.
    pub note: Option<ModelNote>,
    /// The memory it takes while it works, at its most.
    pub memory_bytes: u64,
    /// How many languages it understands.
    pub languages: u32,
    /// The language it understands, a BCP 47 tag, when it is one alone.
    pub language: Option<String>,
    /// The one that suits this computer or phone best.
    pub recommended: bool,
    /// Lyrics are made with it (its mark in the list): one of them, here or
    /// not, as the plugin's settings say.
    pub in_use: bool,
    /// Chosen, and used as soon as its download is done.
    pub next: bool,
}

impl SpeechModelState {
    /// A model of which nothing else is known, for stand-ins.
    pub fn new(id: &str, name: &str, bytes: u64, state: SpeechModelStatus) -> SpeechModelState {
        SpeechModelState {
            id: id.to_owned(),
            name: name.to_owned(),
            bytes,
            state,
            kept_bytes: 0,
            note: None,
            memory_bytes: 0,
            languages: 0,
            language: None,
            recommended: false,
            in_use: false,
            next: false,
        }
    }
}

/// An origin the person allowed a plugin to send audio to.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct AudioConsent {
    pub plugin: String,
    pub origin: String,
}

/// The `AiLyrics` slice.
#[derive(Debug, Clone, PartialEq)]
pub struct AiLyricsSnapshot {
    pub version: u64,
    /// Offer Create Synced Lyrics: an AI Lyrics plugin is installed and on
    /// (Pro may still be needed: see `need`).
    pub available: bool,
    /// The AI Lyrics plugin (the first enabled `make_lyrics` plugin).
    pub plugin: Option<String>,
    /// What it would do now; `None` until the plugin answered (or while Pro
    /// is inactive).
    pub plan: Option<AiLyricsPlan>,
    /// What is needed first.
    pub need: AiLyricsNeed,
    /// Waiting, running and the latest finished jobs, oldest first.
    pub jobs: Vec<LyricsJob>,
    /// On-Device Models: those this computer or phone can run, the quickest
    /// first and the most exact last. Empty when this build cannot recognise.
    pub models: Vec<SpeechModelState>,
    /// Where audio may go (Settings › AI Lyrics › Sending Audio).
    pub consents: Vec<AudioConsent>,
}

// ---- AI Sorting (ADR-0030) ---------------------------------------------------------------------

/// What songs are grouped by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GroupBy {
    Language,
    Singer,
    Style,
    Mood,
}

/// What decided a song's group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GroupBasis {
    /// The file's tags.
    Tag,
    /// What the song's source states.
    Source,
    Lyrics,
    Title,
    /// A guess of the text model (shown as a guess).
    Model,
    /// The same singer's other songs.
    Artist,
    /// The song's artist (Singer).
    Metadata,
}

/// One song of a group.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroupedSong {
    /// Its position in the collection.
    pub position: u32,
    pub track: TrackRef,
    /// Its playlist entry, for a Jellyfesh playlist.
    pub entry: Option<i64>,
    pub basis: GroupBasis,
    /// 0–1.
    pub confidence: f32,
}

/// One group. The apps word `key`: a BCP 47 language (`zxx` Instrumental,
/// `und` Unknown Language), a style key (`und` Unknown Style), a mood
/// (`calm`, `upbeat`, `sad`, `romantic`, `unclear`, `zxx`, `no-lyrics`), or a
/// singer (empty: Unknown Singer). Singers and tags as written come with
/// `name`. For any grouping, `not-sorted` (last) holds the songs whose source
/// keeps them out of AI (ADR-0035 §5), with the sources' names as `name`:
/// Not Sorted, "{name} doesn't allow its songs to be used with AI."
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SongGroup {
    pub key: String,
    pub name: Option<String>,
    pub songs: Vec<GroupedSong>,
}

/// Where a grouping is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum GroupingState {
    /// "Sorting… 42%".
    Running {
        progress: f32,
    },
    Done,
    Failed {
        message: String,
    },
    Cancelled,
}

/// The current grouping.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Grouping {
    pub id: u64,
    pub collection: Collection,
    pub by: GroupBy,
    pub state: GroupingState,
    /// Offer Sort Playlist (a Jellyfesh playlist, once done).
    pub can_sort_playlist: bool,
    /// Offer Make a Playlist for Each Group (once done; not for remote sources).
    pub can_make_playlists: bool,
    /// Largest first, the special groups last; they grow while it runs.
    pub groups: Vec<SongGroup>,
}

/// What grouping by one facet needs first.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum AiSortingNeed {
    Nothing,
    /// Jellyfesh Pro is inactive: show the Pro sheet.
    Pro,
    /// Download this text model first (`DownloadTextModel { id }`).
    Model {
        id: String,
        name: String,
        bytes: u64,
    },
    Unavailable {
        reason: String,
    },
}

/// One facet and what it needs.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AiSortingFacet {
    pub by: GroupBy,
    pub need: AiSortingNeed,
}

/// Where a text model is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum TextModelStatus {
    NotDownloaded,
    Downloading { fraction: f32 },
    Ready,
    Failed { message: String },
}

/// A text model ("Granite Multilingual · 70 MB"): a row of On-Device Models,
/// as [`SpeechModelState`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextModelState {
    pub id: String,
    pub name: String,
    pub bytes: u64,
    pub state: TextModelStatus,
    pub kept_bytes: u64,
    pub note: Option<ModelNote>,
    pub memory_bytes: u64,
    pub languages: u32,
    pub language: Option<String>,
    pub recommended: bool,
    /// Songs are sorted with it.
    pub in_use: bool,
    pub next: bool,
}

impl TextModelState {
    /// A model of which nothing else is known, for stand-ins.
    pub fn new(id: &str, name: &str, bytes: u64, state: TextModelStatus) -> TextModelState {
        TextModelState {
            id: id.to_owned(),
            name: name.to_owned(),
            bytes,
            state,
            kept_bytes: 0,
            note: None,
            memory_bytes: 0,
            languages: 0,
            language: None,
            recommended: false,
            in_use: false,
            next: false,
        }
    }
}

/// A name the app worded for one group's playlist.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct GroupName {
    pub group: String,
    pub name: String,
}

/// The `AiSorting` slice.
#[derive(Debug, Clone, PartialEq)]
pub struct AiSortingSnapshot {
    pub version: u64,
    /// Offer Sort…: the AI Sorting plugin is installed and on (Pro may still
    /// be needed: see `facets`).
    pub available: bool,
    pub plugin: Option<String>,
    /// "Granite Multilingual on this device".
    pub engine: Option<String>,
    /// Language, Singer, Style and Mood, each with what it needs.
    pub facets: Vec<AiSortingFacet>,
    /// On-Device Models, as AI Lyrics lists its own.
    pub models: Vec<TextModelState>,
    pub grouping: Option<Arc<Grouping>>,
}

// ---- the look (ADR-0020) ------------------------------------------------------------------------

/// The face text uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Typeface {
    System,
    Rounded,
    Serif,
    Mono,
}

/// Spacing: × 0.8, 1.0 or 1.2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Density {
    Compact,
    Standard,
    Roomy,
}

/// The weight of lyric lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LyricsWeight {
    Regular,
    Medium,
    Semibold,
    Bold,
    Heavy,
}

/// The colour of the sung part of lyrics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LyricsHighlight {
    /// The artwork's colour.
    Artwork,
    /// The accent colour from Appearance.
    Accent,
    /// This colour, `0xRRGGBB`.
    Custom { rgb: u32 },
}

/// A place in the sidebar (navigation pane, Library switcher).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    Home,
    Albums,
    Artists,
    Songs,
    Playlists,
    Favourites,
    Search,
    Sources,
}

/// A section of Home.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HomeSection {
    Summary,
    RecentlyAdded,
    RecentlyPlayed,
    MostPlayed,
    Favourites,
}

/// How Now Playing is laid out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NowPlayingLayout {
    /// The v0.0.6 stage.
    Stage,
    /// A large cover with the current line below.
    Artwork,
    /// Lyrics full width with a small cover in the corner.
    Lyrics,
}

/// The mini-player.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MiniPlayerStyle {
    Bar,
    Compact,
    Floating,
}

/// The app's shortcut keys (ADR-0052): the commands, the keys each has, a key
/// as an app reports it, and what comes of recording one. `jf-plugin-model`
/// works them out, which Jellyfesh Web shares.
pub use jf_plugin_host::shortcuts::{
    PressedKey, Shortcut, ShortcutAnswer, ShortcutChange, ShortcutChoice, ShortcutChord, ShortcutCommand,
    ShortcutGroup, ShortcutRefusal, ShortcutRow,
};

/// The `Look` slice: every value resolved, defaults filled in, so the apps
/// apply one thing (ADR-0020 §2). With `customized` false every value the
/// appearance plugin gives is the Luminous default. Reduce Transparency and the
/// Transparency setting still win over `glass`; Reduce Motion still wins over
/// motion. From v0.1.1 (ADR-0039) it also says the font family, the glass
/// style and the Now Playing backdrop to draw: those follow Jellyfesh Pro, not
/// `customized` (the glass style and the backdrop are settings of the app); so
/// does `vinyl` (ADR-0038 §4). Lyrics have no glow (ADR-0038 §1): a plugin's
/// `lyrics-glow` is ignored.
#[derive(Debug, Clone, PartialEq)]
pub struct LookSnapshot {
    pub version: u64,
    /// Radii × this (0–2).
    pub corner_scale: f32,
    /// Glass alpha and blur × this (0–1).
    pub glass: f32,
    /// The aurora field's strength (0–1).
    pub aurora: f32,
    pub typeface: Typeface,
    /// Every type size × this (0.85–1.30).
    pub text_scale: f32,
    pub density: Density,
    /// How heavy lyrics are: `Settings::lyrics_weight` while Pro is active or it
    /// is being tried, else what the appearance plugin says.
    pub lyrics_weight: LyricsWeight,
    /// The colour of the words already sung: `Settings::lyrics_colour`, the same
    /// way.
    pub lyrics_highlight: LyricsHighlight,
    /// The lyrics' typeface, and below their family: what
    /// `Settings::lyrics_font` names, else the interface's (`typeface`,
    /// `font_family`). For everyone, Pro or not.
    pub lyrics_typeface: Typeface,
    /// See `lyrics_typeface`; `None` draws that.
    pub lyrics_font_family: Option<String>,
    /// The places shown, in order (Settings is never listed, always shown).
    pub sidebar: Vec<Place>,
    /// Home's sections, in order.
    pub home: Vec<HomeSection>,
    pub now_playing: NowPlayingLayout,
    pub mini_player: MiniPlayerStyle,
    /// An appearance plugin sets the look (Pro active).
    pub customized: bool,
    /// That plugin.
    pub plugin: Option<String>,
    /// The font for the whole interface: a family the appearance plugin's font
    /// setting names (Customize's Typeface), or `None` for `typeface`. Apps
    /// fall back to the system font where the family is missing.
    pub font_family: Option<String>,
    /// The glass style to draw (`Settings::glass_style` while Pro is active,
    /// else Standard).
    pub glass_style: GlassStyle,
    /// How that style draws Misty's grades (`jf_palette::glass_recipe`): each
    /// grade's tint alpha and blur ×, the saturation behind it, its own tint
    /// and a thickness step for platform materials.
    pub glass_recipe: GlassRecipe,
    /// The Now Playing backdrop to draw: `Settings::now_playing_background`,
    /// with Fluid read as Artwork while Pro is off.
    pub backdrop: NowPlayingBackground,
    /// While `backdrop` is Fluid: how its glows move, for `Settings::fluid_motion`
    /// (`jf_palette::fluid_spec`); their colours are `ThemeSnapshot::fluid`.
    pub fluid: Option<FluidSpec>,
    /// Now Playing's artwork as a turning record (ADR-0038 §4):
    /// [`Settings::vinyl`] while Pro is active, false without Pro. With Pro
    /// off the vinyl button opens the Pro sheet.
    pub vinyl: bool,
    /// The mini player's window (ADR-0049): `Settings::mini_player`'s layout,
    /// shape and size with this look's corners and text size, every length
    /// resolved; it hides at the screen's edge only while Pro is active.
    pub mini_window: MiniWindow,
    /// The app's shortcut keys on this platform (ADR-0052): every command it
    /// has, in the order to list them, with the keys it has now. The
    /// platform's own, or the ones the appearance plugin's settings choose
    /// (Customize's Shortcut Keys). Empty on phones, whose app has none.
    pub shortcuts: Vec<Shortcut>,
}

impl LookSnapshot {
    /// The Luminous defaults.
    pub fn defaults(version: u64) -> LookSnapshot {
        LookSnapshot {
            version,
            corner_scale: 1.0,
            glass: 1.0,
            aurora: jf_tokens::field::AURORA_STRENGTH,
            typeface: Typeface::System,
            text_scale: 1.0,
            density: Density::Standard,
            lyrics_weight: LyricsWeight::Bold,
            lyrics_highlight: LyricsHighlight::Artwork,
            lyrics_typeface: Typeface::System,
            lyrics_font_family: None,
            sidebar: vec![
                Place::Home,
                Place::Albums,
                Place::Artists,
                Place::Songs,
                Place::Playlists,
                Place::Favourites,
                Place::Search,
                Place::Sources,
            ],
            home: vec![
                HomeSection::Summary,
                HomeSection::RecentlyAdded,
                HomeSection::RecentlyPlayed,
                HomeSection::MostPlayed,
            ],
            now_playing: NowPlayingLayout::Stage,
            mini_player: MiniPlayerStyle::Bar,
            customized: false,
            plugin: None,
            font_family: None,
            glass_style: GlassStyle::Standard,
            glass_recipe: jf_palette::glass_recipe(GlassStyle::Standard),
            backdrop: NowPlayingBackground::Artwork,
            fluid: None,
            vinyl: false,
            mini_window: MiniPlayerSettings::default().window(1.0, 1.0, false),
            shortcuts: crate::look::app_shortcuts(&jf_plugin_host::shortcuts::ChosenShortcuts::default()),
        }
    }
}

// ---- Jellyfesh Pro (ADR-0021, ADR-0032) -------------------------------------------------------------

/// Where Pro comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProSource {
    /// Pro is inactive.
    None,
    /// A Pro Preview build: "Pro features are free in this preview build."
    Preview,
    /// Bought in a store: "Jellyfesh Pro · Purchased".
    Store { store: Store },
    /// A code: "Pro is on · code …-ABCDE · checked today" (`ProSnapshot::code`).
    Code {
        /// The code's last group ("ABCDE").
        suffix: String,
    },
    /// The account this device is signed in to (`ProSnapshot::account`).
    Account { name: String },
}

/// What the apps show about the code kept on this device (ADR-0032 §5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CodeState {
    /// Listed at the last check, or the controller's switch is off: "Pro is
    /// on · code …-{suffix} · checked today" (or "checked {date}").
    On,
    /// A check is running and the code is not On: "Checking your code…".
    Checking,
    /// The last check failed: "Couldn't check your code; Pro stays on until
    /// {date}." (`until_ms`).
    Unchecked,
    /// Checks have failed for 14 days: Pro is paused, saying why (`problem`).
    /// Or this device must sign in with the Pro server first
    /// (`ProSignIn::needed`): "Pro is paused: sign in this device to use your
    /// code."
    Paused,
    /// No longer listed: "This code was removed, so Pro is off."
    Removed,
    /// Its expiry has passed (ADR-0043 §4): "This code expired on {date},
    /// so Pro is off." (`expires_ms`).
    Expired,
    /// The Pro server signed this device out (ADR-0043 §3): "This device was
    /// signed out of this code, so Pro is off." Enter Code signs it in again.
    SignedOut,
}

/// Why a check of the code could not answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CodeProblem {
    /// The list could not be reached: "connect to the internet so Jellyfesh
    /// can check your code".
    Offline,
    /// GitHub answered without the list: "Jellyfesh couldn't get the code
    /// list".
    Unavailable,
    /// The list did not verify: "the code list couldn't be verified. Update
    /// Jellyfesh".
    Invalid,
}

/// The code kept on this device, and what its checks said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProCodeStatus {
    /// The code's last group: "code …-ABCDE".
    pub suffix: String,
    pub state: CodeState,
    /// When the list last answered for it (the last successful check), ms
    /// since the Unix epoch: "checked today".
    pub checked_at_ms: i64,
    /// While Unchecked (or Checking after it): when Pro pauses.
    pub until_ms: Option<i64>,
    /// While Unchecked or Paused (or Checking after them): why.
    pub problem: Option<CodeProblem>,
    /// The controller's switch as the newest list said: codes are checked
    /// at every launch.
    pub check_at_launch: bool,
    /// When the code stops working, if it has an expiry (ADR-0043 §4): "This
    /// code works until {date}."
    pub expires_ms: Option<i64>,
    /// This device is signed in with the Pro server (ADR-0043): "Pro is on ·
    /// code …-{suffix} · signed in on this device · checked today".
    pub signed_in: bool,
}

/// Why Enter Code refused a code. The apps word them (ADR-0032 §5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CodeError {
    /// "That doesn't look like a Jellyfesh code."
    Malformed,
    /// "This code isn't valid. If you just got it, try again in a few
    /// minutes."
    NotListed,
    /// "Couldn't check the code: connect to the internet and try again."
    Offline,
    /// "Couldn't check the code: Jellyfesh couldn't get the code list. Try
    /// again later."
    Unavailable,
    /// "Couldn't check the code: the code list couldn't be verified. Update
    /// Jellyfesh, then try again."
    Invalid,
    /// The code is signed in on as many devices as it allows (ADR-0043 §3):
    /// "This code has reached its device limit ({count}). Remove it from one
    /// of its devices, or ask the seller to sign one out."
    /// (`ProSnapshot::devices_in_use`).
    Limit,
    /// The code's expiry has passed: "This code has expired."
    Expired,
    /// This device is signed in to an account whose Pro works, and the code
    /// belongs to another account (ADR-0057).
    Taken,
}

/// The offer to sign this device in with the Jellyfesh Pro server
/// (ADR-0054): there is one, and this device isn't signed in with it. Nothing
/// was sent to it, and nothing is before `Command::SignInDevice`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProSignIn {
    /// When Pro pauses unless this device signs in, in ms since the Unix
    /// epoch: "Pro stays on until {date}." Music never stops.
    pub until_ms: i64,
    /// Pro is paused until this device signs in: that day has come, or the
    /// code was entered when there was a server already.
    pub needed: bool,
    /// The person hasn't seen the offer: show it now, by itself, until Sign
    /// In This Device or Not Now.
    pub prompt: bool,
    /// The sign-in is running: Sign In This Device reads "Signing In…".
    pub signing_in: bool,
    /// Why the last try didn't sign this device in, worded as Enter Code's.
    pub error: Option<CodeError>,
    /// With `error` `Limit`: how many devices the code is signed in on.
    pub devices_in_use: Option<u32>,
    /// The code isn't in the keystore any more: open Enter Code, which signs
    /// this device in with the code typed there.
    pub code_needed: bool,
}

/// The `Pro` slice.
#[derive(Debug, Clone, PartialEq)]
pub struct ProSnapshot {
    pub version: u64,
    /// Pro features work.
    pub active: bool,
    pub source: ProSource,
    /// This build treats Pro as active (Pro Preview: pre-releases and test
    /// builds that ask for it, never a full release).
    pub preview: bool,
    /// The stores this build can sell Pro in (show Buy and Restore
    /// Purchases only for these).
    pub stores: Vec<Store>,
    /// Codes work in this build: show Enter Code…. False in App Store and
    /// Google Play builds, which sell Pro only through their store
    /// (`EnterCode` fails there).
    pub codes: bool,
    /// The code kept on this device, if one was entered.
    pub code: Option<ProCodeStatus>,
    /// Enter Code is reading the list: Activate reads "Checking…".
    pub entering: bool,
    /// Why the last code entered was refused, until a code is accepted or
    /// removed, or another is entered.
    pub code_error: Option<CodeError>,
    /// With `code_error` `Limit`: how many devices the code is signed in on.
    pub devices_in_use: Option<u32>,
    /// Entering a code signs this device in with the Jellyfesh Pro server
    /// (ADR-0043): Settings and Enter Code say what that sends. While it is
    /// false, no server is known; if the list read for Enter Code names one,
    /// the code waits for `sign_in`.
    pub signs_in: bool,
    /// The offer to sign this device in with the Jellyfesh Pro server
    /// (ADR-0054), while there is one.
    pub sign_in: Option<ProSignIn>,
    /// This build can sign in to accounts: show Sign In… before Enter Code…
    /// (ADR-0057). False where `codes` is.
    pub accounts: bool,
    /// The account this device is signed in to, or was until the server said
    /// otherwise. A code may be kept beside it: `source` says which one gives
    /// Pro.
    pub account: Option<ProAccount>,
    /// What is being done with accounts now.
    pub account_task: Option<AccountTask>,
    /// Why the last thing done with accounts failed, until the next try or
    /// `ForgetAccountError`.
    pub account_error: Option<AccountError>,
    /// With `account_error` `TooManyTries`: how long to wait, in ms.
    pub account_wait_ms: Option<i64>,
    /// The devices the account is signed in on, the last used first: after
    /// `LoadAccountDevices`, and with `account_error` `Limit`, when one of them
    /// has to go for this one.
    pub account_devices: Option<Vec<AccountDevice>>,
    /// Who makes accounts, once the server said it (`LookForAccounts`).
    pub sign_up: Option<SignUp>,
}

/// The account this device is signed in to (ADR-0057), and what its checks
/// said. The words are in docs/accounts.md.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProAccount {
    pub name: String,
    pub state: AccountState,
    /// When the server last answered for it, ms since the Unix epoch.
    pub checked_at_ms: i64,
    /// While Unchecked (or Checking after it): when Pro pauses.
    pub until_ms: Option<i64>,
    /// Why the last check failed, until one succeeds; `None` while On or
    /// SignedOut.
    pub problem: Option<CodeProblem>,
    /// When the account's Pro ends; while Expired, when it ended. `None`: it
    /// has no end.
    pub expires_ms: Option<i64>,
    /// How many devices are signed in, this one among them.
    pub devices: u32,
    /// How many may be; `None`: any number.
    pub limit: Option<u32>,
    /// Its Pro comes from a code that is joined to it.
    pub from_code: bool,
    /// The owner made its password: ask the person to choose their own.
    pub temporary_password: bool,
}

/// How the account this device is signed in to stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountState {
    /// Signed in, and its Pro works.
    On,
    /// Signed in, and the account has no Pro: the owner turns it on, or a code
    /// is joined.
    NoPro,
    /// A check is running and the account is not On.
    Checking,
    /// The last check failed; Pro stays on until `until_ms`.
    Unchecked,
    /// Checks have failed for 14 days: Pro is paused, saying why (`problem`).
    Paused,
    /// The account's Pro ended (`expires_ms`).
    Expired,
    /// This device was signed out of the account, which may be gone: the person
    /// signs in again.
    SignedOut,
}

/// A device that is signed in to the account, or with its code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountDevice {
    /// For `SignOutAccountDevices` and `SignInAccount`'s `instead_of`; never
    /// shown.
    pub id: String,
    /// `macos`, `windows`, `linux`, `android` or `web`.
    pub platform: String,
    /// "macOS 15.2"; may be empty.
    pub os: String,
    /// "Mac14,2", "Chrome 131"; may be empty.
    pub model: String,
    /// The Jellyfesh version it has; may be empty.
    pub app: String,
    /// When it first signed in, ms since the Unix epoch.
    pub first_ms: i64,
    /// When it was last used.
    pub last_ms: i64,
    /// It is this device.
    pub this_device: bool,
}

/// What is being done with accounts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountTask {
    LookingUp,
    SigningIn,
    Making,
    ChangingPassword,
    LoadingDevices,
    /// Other devices are being signed out.
    SigningOut,
    Deleting,
}

/// Why it wasn't done. The apps word them (docs/accounts.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountError {
    /// This can't be a name: 3 to 64 letters, digits and `. _ - @ +`, without
    /// spaces.
    Name,
    /// This can't be a password: it has fewer than 8 characters (or more than
    /// 128).
    Password,
    /// The name or the password is wrong: never which.
    Wrong,
    /// Another account has the name.
    Taken,
    /// Only the owner makes accounts.
    Closed,
    /// An account is made only with a code.
    CodeNeeded,
    /// The code isn't valid.
    CodeInvalid,
    /// The code belongs to another account.
    CodeTaken,
    /// The account is signed in on as many devices as it allows
    /// (`ProSnapshot::account_devices`).
    Limit,
    /// The owner blocked the account.
    Blocked,
    /// Too many tries (`ProSnapshot::account_wait_ms`).
    TooManyTries,
    /// The server takes no more accounts now.
    Full,
    /// No Jellyfesh Pro server is known that has accounts: a code still works.
    NoServer,
    /// The server could not be reached.
    Offline,
    /// The server gave no answer.
    Unavailable,
    /// The answer did not verify: an update may help.
    Invalid,
}

/// Who makes accounts, as the owner chose in the control panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SignUp {
    /// Anyone: Make an Account, with a code or without.
    Open,
    /// Whoever has a code: Make an Account asks for one, unless one is kept on
    /// this device.
    WithCode,
    /// Only the owner: no Make an Account.
    Closed,
}

// ---- updates (ADR-0021 §5) -------------------------------------------------------------------------

/// A newer release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateInfo {
    /// "0.0.8" (pre-release suffixes included: "0.0.8-beta.1").
    pub version: String,
    /// Its release page (View Release).
    pub url: String,
}

/// The `Update` slice. Only direct downloads check (`supported`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateSnapshot {
    pub version: u64,
    /// Show Check for Updates and its setting (direct downloads).
    pub supported: bool,
    /// A check is running.
    pub checking: bool,
    /// "Jellyfesh {version} Is Available", when a newer release exists.
    pub available: Option<UpdateInfo>,
    /// When the last check finished, in ms since the Unix epoch.
    pub last_checked_ms: Option<i64>,
    /// Checks run by themselves (supported and the setting is on).
    pub auto: bool,
    /// Why the last check failed, until one succeeds.
    pub error: Option<String>,
}

// ---- Discover (ADR-0022) ------------------------------------------------------------------------

/// How a shelf is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShelfStyle {
    /// One scrolling row of covers.
    Row,
    /// A grid of covers.
    Grid,
    /// A numbered list.
    Chart,
}

/// One shelf of a Discover page.
#[derive(Debug, Clone, PartialEq)]
pub struct Shelf {
    pub id: String,
    /// The heading. Shelves the core makes have stable ids instead of
    /// words the apps must translate: `for_you`, `recently_added`,
    /// `most_played`, `rediscover`; their titles are English ("For You").
    pub title: String,
    pub style: ShelfStyle,
    pub items: Vec<SourceItem>,
    /// A node to browse for See All (`Browse { plugin, node }`).
    pub more: Option<String>,
}

/// A Discover page.
#[derive(Debug, Clone, PartialEq)]
pub struct DiscoverPage {
    /// The `Discover` command it answers.
    pub request: CommandId,
    /// `library` or the plugin.
    pub source: String,
    pub shelves: Vec<Shelf>,
    /// Why there is no page.
    pub error: Option<String>,
}

// ---- details and comments (ADR-0022) ------------------------------------------------------------

/// What a fact is; the apps word the keys ("Released", "Composer").
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FactKey {
    /// A version or subtitle ("Live", "2011 Remaster").
    Version,
    Genre,
    Language,
    Released,
    Label,
    Composer,
    Lyricist,
    Arranger,
    Producer,
    Popularity,
    Quality,
    /// International Standard Recording Code.
    Isrc,
    /// "Disc 1 of 2".
    Disc,
    /// "Track 3 of 12".
    Track,
    /// The service's own label.
    Other {
        label: String,
    },
}

/// One fact about an item.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Fact {
    pub key: FactKey,
    pub value: String,
}

/// How good what plays is, as the core judges it (ADR-0022 §3): Hi-Res
/// Lossless (lossless above 16-bit or 48 kHz), Lossless, High (lossy at
/// 256 kbit/s or more), Standard. The apps word it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QualityLabel {
    HiResLossless,
    Lossless,
    High,
    Standard,
}

/// The format of what plays or of a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioFormat {
    /// Short lowercase codec name: `flac`, `mp3`, `aac`, `alac`, `vorbis`,
    /// `opus`, `pcm`.
    pub codec: Option<String>,
    pub sample_rate_hz: Option<u32>,
    pub bit_depth: Option<u32>,
    pub channels: Option<u32>,
    pub bitrate_kbps: Option<u32>,
    pub lossless: Option<bool>,
    pub quality: Option<QualityLabel>,
}

/// ReplayGain values (gains in dB, peaks as linear amplitude).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ReplayGainValues {
    pub track_gain_db: Option<f32>,
    pub track_peak: Option<f32>,
    pub album_gain_db: Option<f32>,
    pub album_peak: Option<f32>,
}

/// Technical information about a file or a stream.
#[derive(Debug, Clone, PartialEq)]
pub struct TechnicalInfo {
    pub format: AudioFormat,
    /// The container: `flac`, `mp3`, `mp4`, `ogg`, `wav`, …
    pub container: Option<String>,
    pub file_size_bytes: Option<u64>,
    pub duration_ms: Option<u64>,
    pub replaygain: Option<ReplayGainValues>,
    /// The file, for local items.
    pub path: Option<PathBuf>,
}

/// An item's details.
#[derive(Debug, Clone, PartialEq)]
pub struct DetailsPage {
    /// The `Details` command it answers.
    pub request: CommandId,
    pub item: ItemRef,
    pub title: String,
    /// The artist (or album artist).
    pub subtitle: Option<String>,
    /// Album notes, an artist's biography.
    pub description: Option<String>,
    /// A large cover or an artist photo: a cached file, or (for a source
    /// picture still to fetch) its URL for [`crate::Core::source_artwork`].
    pub image: Option<ArtworkRef>,
    pub facts: Vec<Fact>,
    /// For songs: the file's format, or the stream's once it played.
    pub technical: Option<TechnicalInfo>,
    /// How many comments the service has for it.
    pub comment_count: Option<u64>,
    /// The source's attribution, when its terms ask for one.
    pub attribution: Option<String>,
    /// Why there are no details (or only some).
    pub error: Option<String>,
}

/// A comment on a source item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommentEntry {
    pub id: String,
    pub author: String,
    pub avatar: Option<ArtworkRef>,
    pub text: String,
    pub likes: Option<u64>,
    /// When it was written, in ms since the Unix epoch.
    pub time_ms: Option<i64>,
    pub replies: Option<u64>,
}

/// A page of comments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommentsPage {
    /// The `Comments` command it answers.
    pub request: CommandId,
    pub item: ItemRef,
    /// The service's highlighted comments (first page only).
    pub hot: Vec<CommentEntry>,
    pub comments: Vec<CommentEntry>,
    pub total: Option<u64>,
    /// Ask for it with `Comments { page: next }`.
    pub next: Option<String>,
    /// Show it with the comments ("Comments from {attribution}").
    pub attribution: Option<String>,
    pub error: Option<String>,
}

/// A source picture fetched into the artwork cache.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtworkReady {
    /// The URL asked for (`ArtworkRef::Url`).
    pub url: String,
    /// The size asked for.
    pub size_px: u32,
    /// The cached file, or `None` when it cannot be had.
    pub path: Option<PathBuf>,
}

// ---- source libraries (ADR-0024) -----------------------------------------------------------------

/// One of a source's lists in the `SourceLibrary` slice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceLibraryPart {
    LikedSongs,
    LikedAlbums,
    LikedArtists,
    Playlists,
}

/// An entry of a source's list.
#[derive(Debug, Clone, PartialEq)]
pub struct SourceLibraryEntry {
    /// The song, album, artist or playlist (play and browse it as any source
    /// item; a playlist plays with `Collection::Source`).
    pub item: SourceItem,
    /// Playlists: the person's own (or one they collaborate on), not one they
    /// follow.
    pub owned: bool,
    /// Playlists: the source lists its songs here. When false (a Spotify
    /// playlist the person follows) its page says "{Service} lists this
    /// playlist's songs only in {Service}.", Play and Shuffle start it by
    /// context and Open in {Service} opens it. True for likes.
    pub songs_listed: bool,
}

/// One list of a source (its liked songs, albums or artists, or its
/// playlists): the first page, kept on disk with its age.
#[derive(Debug, Clone, PartialEq)]
pub struct SourceLibraryList {
    pub part: SourceLibraryPart,
    /// The first page, at most 100.
    pub entries: Vec<SourceLibraryEntry>,
    /// How many there are in all, when the source says.
    pub total: Option<u32>,
    /// `SourceLibraryMore { plugin, part, cursor: next }` loads more.
    pub next: Option<String>,
    /// When the list was last loaded, in ms since the Unix epoch ("Updated 5
    /// minutes ago"); `None` before the first load.
    pub refreshed_at_ms: Option<i64>,
    /// A refresh is running (the entries are the last ones meanwhile).
    pub loading: bool,
    /// Why the last refresh failed (the entries are the cached ones).
    pub error: Option<String>,
}

/// A source's likes and playlists. Lists the source does not keep (liked
/// artists, say) are left out once it has said so.
#[derive(Debug, Clone, PartialEq)]
pub struct SourceLibrary {
    pub plugin: String,
    /// The source's name.
    pub name: String,
    /// Attribution its views must show ("Content from Spotify"), if any.
    pub attribution: Option<String>,
    /// In the order Liked Songs, Liked Albums, Liked Artists, Playlists.
    pub lists: Vec<SourceLibraryList>,
}

/// The `SourceLibrary` slice: every enabled, signed-in source with the
/// `library` capability (ADR-0024 §2), in the `Sources` slice's order.
#[derive(Debug, Clone, PartialEq)]
pub struct SourceLibrarySnapshot {
    pub version: u64,
    pub sources: Vec<SourceLibrary>,
}

/// More of a source's list (`Command::SourceLibraryMore`): add `entries`
/// to the list and keep `next` as its cursor.
#[derive(Debug, Clone, PartialEq)]
pub struct SourceLibraryPage {
    /// The `SourceLibraryMore` command it answers.
    pub request: CommandId,
    pub plugin: String,
    pub part: SourceLibraryPart,
    pub entries: Vec<SourceLibraryEntry>,
    pub next: Option<String>,
    pub error: Option<String>,
}

// ---- CSV playlists and For You (ADR-0031) ---------------------------------------------------------

/// A song a CSV import did not find, as the file names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingSong {
    pub title: String,
    pub artist: Option<String>,
}

/// How a CSV import goes (`ImportPlaylist` of a `.csv` file).
#[derive(Debug, Clone, PartialEq)]
pub struct PlaylistImportUpdate {
    /// The `ImportPlaylist` command.
    pub request: CommandId,
    /// The new playlist's name: the file's.
    pub name: String,
    /// The songs the file lists.
    pub total: u32,
    /// The songs looked for so far, found or not.
    pub done: u32,
    /// The songs found so far.
    pub found: u32,
    /// The sources are being searched: "Finding Songs… {done} of {total}"
    /// with Cancel (`CancelPlaylistImport { request }`).
    pub searching: bool,
    /// Over: "{found} of {total} songs found", the songs in `missing`, and
    /// Done.
    pub finished: bool,
    /// The playlist made, once finished (`PlaylistCreated` named it too);
    /// `None` when no song was found.
    pub playlist: Option<i64>,
    /// Once finished: the songs not found, in the file's order.
    pub missing: Vec<MissingSong>,
}

/// A source's shelf on For You: its recommendations, titled with its name.
#[derive(Debug, Clone, PartialEq)]
pub struct ForYouSource {
    pub plugin: String,
    /// The source's name: the shelf's title.
    pub name: String,
    /// Attribution its views must show ("Content from Spotify"), if any.
    pub attribution: Option<String>,
    /// The first page of its recommendations (at most 20), in its order.
    pub items: Vec<SourceItem>,
    /// When they were loaded, in ms since the Unix epoch ("Updated {time}
    /// ago"); `None` before the first load.
    pub refreshed_at_ms: Option<i64>,
    /// They are being loaded: the items are the kept ones meanwhile (with
    /// none, the apps show a placeholder shelf).
    pub loading: bool,
    /// Why the last load failed, shown with Try Again
    /// (`RefreshForYou { plugin }`).
    pub error: Option<String>,
}

/// A "Because You Played {artist}" shelf.
#[derive(Debug, Clone, PartialEq)]
pub struct BecauseYouPlayed {
    /// The artist, as the song played names them.
    pub artist: String,
    /// The library's albums and songs by the artist, then the artist's page
    /// in the source the song came from.
    pub items: Vec<SourceItem>,
}

/// The `ForYou` slice (ADR-0031 §2): each ready source's recommendations,
/// then Because You Played shelves from the latest plays. Nothing else is
/// shown: with no items anywhere and nothing loading, the page says "Nothing
/// for You Yet".
#[derive(Debug, Clone, PartialEq)]
pub struct ForYouSnapshot {
    pub version: u64,
    /// One for each source that is ready and recommends, in the `Sources`
    /// slice's order.
    pub sources: Vec<ForYouSource>,
    /// Newest artist first; a shelf of fewer than three items is left out.
    pub because: Vec<BecauseYouPlayed>,
    /// Because You Played is being made (the shelves are the kept ones
    /// meanwhile; with none, the apps show two placeholder shelves).
    pub because_loading: bool,
    /// When Because You Played was made, in ms since the Unix epoch.
    pub because_refreshed_at_ms: Option<i64>,
}

// ---- Radio (ADR-0035) ------------------------------------------------------------------------------

/// The `Radio` slice (ADR-0035): songs like the person's liked songs, from
/// the library and the sources, a few queued at a time, until something else
/// plays or Stop Radio.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RadioSnapshot {
    pub version: u64,
    /// Radio is on: the queue plays from Radio. The player and the queue say
    /// "Playing from Radio" and offer Stop Radio.
    pub on: bool,
    /// The liked songs Radio starts from: the library's favourites and the
    /// liked songs of the signed-in sources whose terms let their songs play
    /// beside others' (never Spotify's). With none, Radio shows "Like a few
    /// songs, then start Radio." instead of its button.
    pub seeds: u32,
    /// Radio is finding the next songs (asking the sources).
    pub finding: bool,
}

// ---- v0.1.1: trying looks (ADR-0046) ---------------------------------------------------------------

/// What a trial changes (ADR-0046), in the order the pages show them: a look
/// of Settings › Appearance, or the appearance plugin's settings (`Plugin`,
/// Customize's page).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TrialChange {
    /// `Settings::appearance`.
    Theme,
    /// `Settings::hue_source`: Follow the Artwork, a swatch or a custom hue.
    Accent,
    /// `Settings::transparency`.
    Transparency,
    /// `Settings::glass_style` (a style other than Standard is Pro).
    GlassStyle,
    /// `Settings::panel_material`.
    PanelMaterial,
    /// `Settings::now_playing_background` (and `style`, kept in step; Fluid
    /// is Pro).
    Backdrop,
    /// `Settings::fluid_motion` (Pro with the Fluid backdrop).
    FluidMotion,
    /// `Settings::lyrics_scale`.
    LyricsSize,
    /// `Settings::lyrics_align`.
    LyricsAlign,
    /// `Settings::show_translation`.
    Translation,
    /// `Settings::show_romanization`.
    Romanization,
    /// `Settings::show_lyrics_bar`.
    LyricsBar,
    /// `Settings::lyrics_gradual`.
    LyricsGradual,
    /// `Settings::lyrics_font`.
    LyricsFont,
    /// `Settings::lyrics_weight` (Pro when one is chosen).
    LyricsWeight,
    /// `Settings::lyrics_colour` (Pro when one is chosen).
    LyricsColour,
    /// `Settings::word_by_word`, `word_rise`, `word_grow` and `word_estimate`.
    WordByWord,
    /// `Settings::navigation`.
    Navigation,
    /// `Settings::home_layout`.
    HomeLayout,
    /// The appearance plugin's settings (Customize's: Pro).
    Plugin,
}

/// The `Trial` slice (ADR-0046): looks tried on the whole app from Settings ›
/// Appearance or Customize's page, not saved until Keep. The page shows a bar
/// with Undo and Keep while `active`; its controls show the tried values (the
/// `Settings` slice, and `plugin_settings_json` for the plugin's form). The
/// trial lives in memory only: quitting or a crash leaves the saved look.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrialSnapshot {
    pub version: u64,
    /// A trial is on.
    pub active: bool,
    /// What it changes, in the pages' order.
    pub changes: Vec<TrialChange>,
    /// The appearance plugin whose settings it tries.
    pub plugin: Option<String>,
    /// Those settings (JSON, defaults filled in): the plugin's form shows
    /// them in place of `PluginSummary::settings_json` while they are tried.
    pub plugin_settings_json: Option<String>,
    /// It tries a Pro look (a glass style other than Standard, the Fluid
    /// backdrop or its motion, Customize) while Pro is off: Keep opens the
    /// Pro sheet, and the look is kept once Pro is active.
    pub needs_pro: bool,
    /// Keep was chosen and waits for Pro (`needs_pro`): the core keeps the
    /// trial as soon as Pro is active. Another try or Undo clears it.
    pub keeping: bool,
}

// ---- downloads (ADR-0025) -------------------------------------------------------------------------

/// Why downloads wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DownloadsPaused {
    /// The platform reports no network.
    Offline,
    /// The network is metered and Wi-Fi Only is on ("Waiting for Wi-Fi").
    Metered,
}

/// Why a download failed; the apps word it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DownloadError {
    /// The server does not let this account download: "Your {service}
    /// server doesn't allow downloads for this account."
    NotAllowed { service: String },
    /// The source offers no downloads, or its terms keep no audio.
    NotOffered { service: String },
    /// The connection failed after the retries.
    Network { message: String },
    /// The file could not be written (a full disk, a folder that cannot be
    /// written to).
    Storage { message: String },
    /// Anything else.
    Other { message: String },
    /// A community source sent only a preview: "{service} only lets your
    /// account play a preview of this song." (ADR-0029 §3).
    Preview { service: String },
    /// A community source sent a protected (encrypted) file, which Jellyfesh
    /// never decrypts: "{service} sent a protected file." (ADR-0029 §3).
    Protected { service: String },
}

/// Where a download is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DownloadState {
    /// Waiting for its turn, or for the network
    /// ([`DownloadsSnapshot::paused`]).
    Queued,
    /// Fetching (`bytes_done` of `bytes_total`), then tagging.
    Downloading,
    /// In the downloads folder and the library.
    Done,
    /// Try Again sends `RetryDownload`.
    Failed { error: DownloadError },
}

/// One download.
#[derive(Debug, Clone, PartialEq)]
pub struct DownloadItem {
    pub id: u64,
    /// The song: its source, id, title, artist, album and picture.
    pub track: jf_session::SourceTrack,
    /// The source it came from, by name (kept with the download, so it
    /// shows after the plugin is gone; ADR-0029 §3).
    pub source: String,
    pub state: DownloadState,
    pub bytes_done: u64,
    pub bytes_total: Option<u64>,
    /// The file, once finished.
    pub path: Option<PathBuf>,
    /// Its library track, once finished.
    pub library_id: Option<i64>,
    /// The file is the server's original rather than a conversion.
    pub original: bool,
}

/// The `Downloads` slice (ADR-0025 §3–4).
#[derive(Debug, Clone, PartialEq)]
pub struct DownloadsSnapshot {
    pub version: u64,
    /// Where downloads go: the folder the person chose, or the default one.
    pub folder: PathBuf,
    /// Downloads in progress (in queue order), then the finished ones by
    /// album.
    pub items: Vec<DownloadItem>,
    /// The space the finished downloads take, in bytes.
    pub bytes_used: u64,
    /// Why queued downloads do not run now.
    pub paused: Option<DownloadsPaused>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn settings_saved_before_a_field_existed_take_its_default() {
        let mut saved = serde_json::to_value(Settings {
            check_for_updates: false,
            show_lyrics_bar: false,
            desktop_lyrics: true,
            ..Settings::default()
        })
        .unwrap();
        let fields = saved.as_object_mut().unwrap();
        fields.remove("show_lyrics_bar");
        fields.remove("desktop_lyrics");
        let read: Settings = serde_json::from_value(saved).unwrap();
        assert!(
            !read.check_for_updates,
            "fields that were saved keep their values"
        );
        assert!(read.show_lyrics_bar);
        assert!(!read.desktop_lyrics);
    }

    /// Until v0.1.2 the lyrics had three sizes (ADR-0059 §2).
    #[test]
    fn the_three_lyric_sizes_read_as_scales() {
        let read = |size: serde_json::Value| {
            let mut saved = serde_json::to_value(Settings::default()).unwrap();
            let fields = saved.as_object_mut().unwrap();
            for field in ["lyrics_scale", "word_by_word", "word_estimate", "animations"] {
                fields.remove(field);
            }
            fields.insert("lyrics_size".into(), size);
            serde_json::from_value::<Settings>(saved).unwrap()
        };
        assert_eq!(read("small".into()).lyrics_scale, 0.8);
        assert_eq!(read("medium".into()).lyrics_scale, 1.0);
        let large = read("large".into());
        assert_eq!(large.lyrics_scale, 1.2);
        assert!(large.word_by_word && !large.word_estimate);
        assert_eq!(large.animations, Animations::Lively);
        // Saved again it is a number, and is read back.
        let again = serde_json::to_value(&large).unwrap();
        assert!(again.get("lyrics_size").is_none());
        assert_eq!(serde_json::from_value::<Settings>(again).unwrap(), large);
    }

    #[test]
    fn the_lyrics_settings_stay_in_their_range() {
        let kept = |scale: f32, font: Option<&str>| {
            let mut settings = Settings {
                lyrics_scale: scale,
                lyrics_font: font.map(str::to_owned),
                lyrics_colour: Some(LyricsHighlight::Custom { rgb: 0xFF12_3456 }),
                ..Settings::default()
            };
            settings.lyrics_in_range();
            assert_eq!(
                settings.lyrics_colour,
                Some(LyricsHighlight::Custom { rgb: 0x12_3456 })
            );
            (settings.lyrics_scale, settings.lyrics_font)
        };
        assert_eq!(kept(1.163, None), (1.15, None));
        assert_eq!(kept(9.0, Some("  Inter ")), (2.0, Some("Inter".into())));
        assert_eq!(kept(0.1, Some(" ")), (0.6, None));
        assert_eq!(kept(f32::NAN, Some("a\nb")), (1.0, None));
    }

    #[test]
    fn v0_0_7_settings_read_with_the_v0_0_8_defaults() {
        let mut saved = serde_json::to_value(Settings::default()).unwrap();
        let fields = saved.as_object_mut().unwrap();
        for field in ["streaming_quality", "downloads", "mini_player"] {
            fields.remove(field);
        }
        let read: Settings = serde_json::from_value(saved).unwrap();
        assert_eq!(read.streaming_quality, StreamingQuality::Auto);
        assert_eq!(read.downloads, DownloadSettings::default());
        assert_eq!(
            read.downloads.name_template,
            "{album_artist}/{album}/{track} {title}"
        );
        assert_eq!(read.downloads.at_once, 2);
        assert!(read.downloads.wifi_only && read.downloads.tags.lyrics);
        assert!(!read.downloads.add_missing_tags && !read.downloads.save_lrc_files);
        assert_eq!(read.mini_player, MiniPlayerSettings::default());
        assert!(read.mini_player.keep_on_top && read.mini_player.show_lyrics_line);
        assert!(!read.mini_player.open_when_window_closed && !read.mini_player.android_pip);
        // A nested object saved with only some of its fields keeps them.
        let partial: Settings = serde_json::from_value(serde_json::json!({
            "streaming_quality": "high",
            "downloads": { "quality": "low", "at_once": 4 },
            "mini_player": { "keep_on_top": false }
        }))
        .unwrap();
        assert_eq!(partial.streaming_quality, StreamingQuality::High);
        assert_eq!(partial.downloads.quality, DownloadQuality::Low);
        assert_eq!(partial.downloads.at_once, 4);
        assert!(partial.downloads.wifi_only);
        assert!(!partial.mini_player.keep_on_top && partial.mini_player.show_lyrics_line);
    }

    #[test]
    fn v0_0_10_download_settings_read_into_the_tags() {
        // Add Missing Cover and Lyrics on, and Lyrics off, as v0.0.8–v0.0.10 saved them.
        let old: Settings = serde_json::from_value(serde_json::json!({
            "downloads": {
                "name_template": "{artist}/{title}",
                "add_missing_cover_and_lyrics": true,
                "lyrics_in_tags": false,
                "save_lrc_files": true,
            }
        }))
        .unwrap();
        let d = &old.downloads;
        assert!(
            d.add_missing_tags,
            "Add Missing Cover and Lyrics becomes Add Missing Tags"
        );
        assert_eq!(
            d.tags,
            DownloadTags {
                lyrics: false,
                ..DownloadTags::default()
            },
            "Lyrics off is the Lyrics tag off; the others are on"
        );
        assert!(d.save_lrc_files && !d.save_cover_image);
        assert_eq!(d.name_template, "{artist}/{title}");
        // Lyrics on (or never saved) keeps every tag.
        let on: DownloadSettings =
            serde_json::from_value(serde_json::json!({ "lyrics_in_tags": true })).unwrap();
        assert_eq!(on.tags, DownloadTags::default());
        // Today's settings round-trip, and keep their tags over an old field.
        let today = DownloadSettings {
            tags: DownloadTags {
                genre: false,
                cover: false,
                ..DownloadTags::default()
            },
            save_cover_image: true,
            add_missing_tags: true,
            ..DownloadSettings::default()
        };
        let json = serde_json::to_value(&today).unwrap();
        assert!(json.get("lyrics_in_tags").is_none() && json.get("add_missing_cover_and_lyrics").is_none());
        assert_eq!(serde_json::from_value::<DownloadSettings>(json).unwrap(), today);
        let both: DownloadSettings = serde_json::from_value(serde_json::json!({
            "tags": { "lyrics": true, "genre": false },
            "lyrics_in_tags": false,
        }))
        .unwrap();
        assert!(both.tags.lyrics && !both.tags.genre && both.tags.title);
        // A blank template is saved as the default; Downloads at Once stays within 1–4.
        let blank = DownloadSettings {
            name_template: "  ".into(),
            at_once: 9,
            ..DownloadSettings::default()
        }
        .normalized();
        assert_eq!(blank.name_template, "{album_artist}/{album}/{track} {title}");
        assert_eq!(blank.at_once, 4);
    }

    #[test]
    fn radios_explore_is_balanced_unless_chosen() {
        // Saved before v0.1.1: Balanced, the wider default.
        let saved: Settings = serde_json::from_value(serde_json::json!({ "style": "misty" })).unwrap();
        assert_eq!(saved.radio_explore, RadioExplore::Balanced);
        assert_eq!(Settings::default().radio_explore, RadioExplore::Balanced);
        let chosen = Settings {
            radio_explore: RadioExplore::Adventurous,
            ..Settings::default()
        };
        let json = serde_json::to_value(&chosen).unwrap();
        assert_eq!(json["radio_explore"], "adventurous");
        let back: Settings = serde_json::from_value(json).unwrap();
        assert_eq!(back.radio_explore, RadioExplore::Adventurous);
    }

    #[test]
    fn ask_each_time_is_on_for_settings_saved_before_it() {
        assert!(DownloadSettings::default().ask_each_time);
        // v0.1.0 saved no `ask_each_time`: it reads as on, as for a new person (ADR-0041).
        let mut saved = serde_json::to_value(DownloadSettings {
            ask_each_time: false,
            save_lrc_files: true,
            ..DownloadSettings::default()
        })
        .unwrap();
        assert_eq!(saved["ask_each_time"], false);
        saved.as_object_mut().unwrap().remove("ask_each_time");
        let read: DownloadSettings = serde_json::from_value(saved).unwrap();
        assert!(read.ask_each_time && read.save_lrc_files);
        let off: DownloadSettings =
            serde_json::from_value(serde_json::json!({ "ask_each_time": false })).unwrap();
        assert!(!off.ask_each_time);
    }

    #[test]
    fn download_choices_start_from_the_settings_and_apply_to_one_download() {
        let settings = DownloadSettings {
            folder: Some("/music/Jellyfesh".into()),
            quality: DownloadQuality::High,
            name_template: "{artist}/{title}".into(),
            save_lrc_files: true,
            wifi_only: false,
            at_once: 3,
            ..DownloadSettings::default()
        };
        let first = DownloadChoices::from_settings(&settings);
        assert_eq!(first.folder, None, "the settings' folder");
        assert_eq!(first.quality, DownloadQuality::High);
        assert!(first.save_lrc_files && !first.save_cover_image && !first.add_missing_tags);
        assert_eq!(first.tags, settings.tags);
        assert!(!first.kept());
        // Unchanged choices download as the settings say, and keep nothing.
        assert_eq!(first.applied_to(&settings), settings);
        assert_eq!(first.settings_after(&settings), None);

        let chosen = DownloadChoices {
            folder: Some("/elsewhere".into()),
            quality: DownloadQuality::Original,
            add_missing_tags: true,
            tags: DownloadTags {
                genre: false,
                ..DownloadTags::default()
            },
            save_lrc_files: false,
            save_cover_image: true,
            ..first.clone()
        };
        let used = chosen.applied_to(&settings);
        assert_eq!(used.folder.as_deref(), Some(Path::new("/elsewhere")));
        assert_eq!(used.quality, DownloadQuality::Original);
        assert!(used.add_missing_tags && !used.tags.genre && used.tags.title);
        assert!(!used.save_lrc_files && used.save_cover_image);
        // What the sheet does not show stays the settings'.
        assert_eq!(used.name_template, "{artist}/{title}");
        assert!(!used.wifi_only && used.at_once == 3 && used.ask_each_time);
        // For this download only: the settings stay.
        assert_eq!(chosen.settings_after(&settings), None);
        // No folder chosen keeps the settings' folder.
        let here = DownloadChoices {
            folder: None,
            ..chosen.clone()
        };
        assert_eq!(here.applied_to(&settings).folder, settings.folder);
    }

    #[test]
    fn kept_download_choices_become_the_settings() {
        let settings = DownloadSettings::default();
        let chosen = DownloadChoices {
            folder: Some("/elsewhere".into()),
            quality: DownloadQuality::Low,
            save_cover_image: true,
            use_next_time: true,
            ..DownloadChoices::from_settings(&settings)
        };
        let next = chosen.settings_after(&settings).expect("kept");
        assert_eq!(next.folder.as_deref(), Some(Path::new("/elsewhere")));
        assert_eq!(next.quality, DownloadQuality::Low);
        assert!(next.save_cover_image);
        assert!(next.ask_each_time, "Use These Settings Next Time still asks");
        // Don't Ask Again keeps the choices too, and stops asking.
        let quiet = DownloadChoices {
            use_next_time: false,
            dont_ask_again: true,
            ..chosen.clone()
        };
        assert!(quiet.kept());
        let next = quiet.settings_after(&settings).expect("kept");
        assert!(!next.ask_each_time);
        assert_eq!(next.quality, DownloadQuality::Low);
        // With the settings' own choices, Don't Ask Again only stops asking.
        let same = DownloadChoices {
            dont_ask_again: true,
            ..DownloadChoices::from_settings(&settings)
        };
        assert_eq!(
            same.settings_after(&settings),
            Some(DownloadSettings {
                ask_each_time: false,
                ..settings.clone()
            })
        );
        // The settings' folder stays when none was chosen.
        let mut chosen_before = settings.clone();
        chosen_before.folder = Some("/music".into());
        let kept = DownloadChoices {
            quality: DownloadQuality::High,
            use_next_time: true,
            ..DownloadChoices::from_settings(&chosen_before)
        };
        assert_eq!(
            kept.settings_after(&chosen_before).unwrap().folder.as_deref(),
            Some(Path::new("/music"))
        );
    }

    #[test]
    fn download_choices_saved_with_some_fields_take_the_defaults_for_the_rest() {
        let partial: DownloadChoices =
            serde_json::from_value(serde_json::json!({ "quality": "low" })).unwrap();
        assert_eq!(partial.quality, DownloadQuality::Low);
        assert_eq!(partial.tags, DownloadTags::default());
        assert!(!partial.kept() && partial.folder.is_none());
        let json = serde_json::to_value(DownloadChoices::default()).unwrap();
        assert_eq!(
            serde_json::from_value::<DownloadChoices>(json).unwrap(),
            DownloadChoices::default()
        );
    }

    #[test]
    fn the_now_playing_background_and_style_stay_in_step() {
        // Saved before the setting existed: style Misty reads as Misty.
        let saved: Settings = serde_json::from_value(serde_json::json!({ "style": "misty" })).unwrap();
        assert_eq!(saved.now_playing_background, NowPlayingBackground::Artwork);
        assert_eq!(saved.panel_material, PanelMaterial::Solid);
        let mut read = saved.clone();
        read.backdrop_in_step(None);
        assert_eq!(read.now_playing_background, NowPlayingBackground::Misty);

        // A new app chooses Blurred Cover: style follows (Artwork).
        let before = read.clone();
        let mut chosen = Settings {
            now_playing_background: NowPlayingBackground::BlurredCover,
            ..before.clone()
        };
        chosen.backdrop_in_step(Some(&before));
        assert_eq!(chosen.style, BackdropStyle::Artwork);
        assert_eq!(chosen.now_playing_background, NowPlayingBackground::BlurredCover);

        // An older app that only knows `style` turns Misty on: the background follows.
        let mut older = Settings {
            style: BackdropStyle::Misty,
            ..chosen.clone()
        };
        older.backdrop_in_step(Some(&chosen));
        assert_eq!(older.now_playing_background, NowPlayingBackground::Misty);
        // And off again: Artwork.
        let mut off = Settings {
            style: BackdropStyle::Artwork,
            ..older.clone()
        };
        off.backdrop_in_step(Some(&older));
        assert_eq!(off.now_playing_background, NowPlayingBackground::Artwork);
        assert_eq!(
            serde_json::to_value(NowPlayingBackground::BlurredCover).unwrap(),
            "blurred_cover"
        );
    }
}
