//! Mirror types: the `jf-core` surface in shapes every binding can carry.
//!
//! Each type has the name and fields of its `jf-core` original (`docs/core-api.md`), with these
//! changes, which `docs/ffi.md` lists:
//!
//! * Paths are `String`s. `Arc`s are flattened. `CommandId` is a `u64`.
//! * `usize` counts, indices and limits are `u32`.
//! * Tuple variants get named fields: slice events carry `snapshot`, the other events `status` or
//!   `update`; [`ArtworkRef`], [`LyricsSource`], [`ScanStatus`] and [`TrackRef`] name theirs.
//! * Tuples and ordered maps become records and hash maps: [`ScanError`], `SubmitLogin.fields`,
//!   [`ThemeColor`].
//!
//! Every type derives both UniFFI and serde: UniFFI carries them to Swift and Kotlin, and the same
//! types go to C# as JSON (`c_api`). In JSON, enums with data are objects tagged by `"type"` (the
//! variant name), plain enums are their variant name, and fields keep their Rust names.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

// ---- setup --------------------------------------------------------------------------------------

/// How the core is set up.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct CoreConfig {
    /// Holds `library.sqlite` and `session.sqlite`.
    pub data_dir: String,
    /// Holds artwork and baked backdrops; safe to delete.
    pub cache_dir: String,
    /// Where audio goes. The audio device is only opened when something is first played.
    pub output: OutputKind,
    /// Output buffer length in milliseconds.
    #[uniffi(default = 200)]
    pub buffer_ms: u32,
    /// Restore the saved queue, position and settings on start.
    #[uniffi(default = true)]
    pub restore_session: bool,
    /// Save the queue, position and settings as they change.
    #[uniffi(default = true)]
    pub persist_session: bool,
    /// Watch the library folders for changes while `Settings.watch_folders` is on. Short-lived
    /// tools turn it off.
    #[uniffi(default = true)]
    pub watch_folders: bool,
    /// Let `Settings.resume_on_launch` start playback when the core starts. Apps started
    /// without their window (a media button, a start by the system) pass false, so no audio
    /// starts before their media session exists, and send `Play` themselves later.
    #[uniffi(default = true)]
    #[serde(default = "yes")]
    pub resume_on_start: bool,
    /// `.jfpkg` plugin packages the app ships in its bundle: installed at start when missing,
    /// updated when the bundled version is newer, never reinstalled once the person uninstalled
    /// one (until they install it again).
    #[uniffi(default = [])]
    #[serde(default)]
    pub bundled_plugins: Vec<String>,
    /// How this build reached the person (ADR-0021 §4): which stores sell Jellyfesh Pro here,
    /// and whether the core checks for updates (`Direct` only). `Source` when left out of JSON.
    #[serde(default)]
    pub distribution: Distribution,
    /// The platform's default downloads folder (ADR-0025 §2): `Jellyfesh` in the person's Music
    /// folder (`~/Music/Jellyfesh`, `Music\Jellyfesh`, `Music/Jellyfesh` in Android's shared
    /// storage). `None` lets the core work one out. `Settings.downloads.folder` replaces it.
    #[uniffi(default = None)]
    #[serde(default)]
    pub downloads_dir: Option<String>,
    /// This device as the Jellyfesh Pro server is told it when a code signs it in (ADR-0043 §2):
    /// the platform, the system and its version, and the model. `None`: only the platform the
    /// core was built for. Builds without a Pro server send nothing.
    #[uniffi(default = None)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<DeviceDetails>,
}

/// This device, as the Jellyfesh Pro server sees it (ADR-0043 §2).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, uniffi::Record)]
pub struct DeviceDetails {
    /// `macos`, `windows`, `linux` or `android`; empty: the platform the core was built for.
    #[uniffi(default = "")]
    #[serde(default)]
    pub platform: String,
    /// The system and its version: "macOS 15.2", "Windows 11 (10.0.26100)", "Android 15".
    #[uniffi(default = "")]
    #[serde(default)]
    pub os: String,
    /// The device's model, never the name its owner gave it: "Mac14,2", "Pixel 9"; empty when
    /// unknown.
    #[uniffi(default = "")]
    #[serde(default)]
    pub model: String,
}

/// How this build of the app reached the person.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, uniffi::Enum)]
pub enum Distribution {
    /// A download from the project's release page: checks for updates itself.
    Direct,
    AppStore,
    MicrosoftStore,
    GooglePlay,
    /// Jellyfesh Web.
    Web,
    /// Built from source.
    #[default]
    Source,
}

/// A store that sells Jellyfesh Pro.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum Store {
    AppStore,
    MicrosoftStore,
    GooglePlay,
}

/// What a store says about Jellyfesh Pro, as the app's store glue verified it with the platform.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct StoreEntitlement {
    pub store: Store,
    /// The store's product id (`org.jellyfesh.pro`, or `pro` on Google Play).
    pub product: String,
    /// Whether the person owns it now (false after a refund or revocation).
    pub active: bool,
    /// The store's transaction or order id, if it gives one.
    pub transaction: Option<String>,
}

/// Where the engine sends audio.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
#[serde(tag = "type")]
pub enum OutputKind {
    /// An audio device by id or name (see `DeviceInfo`); `None` follows the system default.
    Device { name: Option<String> },
    /// A 32-bit float WAV file, rendered as fast as possible unless `realtime`.
    WavFile { path: String, realtime: bool },
    /// Discards the audio; paced like a device when `realtime`.
    Null { realtime: bool },
}

// ---- commands -----------------------------------------------------------------------------------

/// Everything a UI can ask the core to do. Failures come back as `Event::CommandFailed`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Enum)]
#[serde(tag = "type")]
pub enum Command {
    /// Replace the queue with `tracks` and play the one at `start`.
    PlayTracks {
        tracks: Vec<TrackRef>,
        start: u32,
    },
    /// Add to the queue: right after the current entry ("Play Next") or at the end ("Play Last").
    Enqueue {
        tracks: Vec<TrackRef>,
        play_next: bool,
    },
    RemoveFromQueue {
        uid: u64,
    },
    MoveInQueue {
        uid: u64,
        to: u32,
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
    /// Restarts the current track after its first three seconds, otherwise goes back one entry.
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
        path: String,
    },
    RemoveRoot {
        path: String,
    },
    /// Scan every library folder for changes.
    Rescan,
    /// Replace the queue with a whole collection in its natural order and play from `start`,
    /// shuffled when `shuffle` is set. With `shuffle` and `start` 0 (a Shuffle button: no song
    /// chosen) any song can come first. A source collection plays as soon as its first page is
    /// in; later pages join the queue as they arrive.
    PlayCollection {
        collection: Collection,
        start: u32,
        shuffle: bool,
    },
    /// Add a whole collection to the queue.
    EnqueueCollection {
        collection: Collection,
        play_next: bool,
    },
    /// Replace all settings: send back a modified copy of the `Settings` slice.
    SetSettings {
        settings: Settings,
    },
    /// The password of the Proxy setting's name, for the proxy it names now; blank forgets it. It
    /// goes to the keystore, never into the settings (`ProxySettings.has_password`).
    SetProxyPassword {
        password: Password,
    },
    SetMuted {
        muted: bool,
    },
    SetCrossfade {
        crossfade: CrossfadeSettings,
    },
    /// Output device by id (or name) from the `Devices` slice; `None` follows the system
    /// default.
    SetOutputDevice {
        name: Option<String>,
    },
    /// List output devices again (send on OS device notifications; the core never polls).
    RefreshDevices,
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
    /// Add to Playlist… on an album, artist or playlist card: appends the collection's songs to
    /// playlist `id`, in its natural order. A source's collection is fetched through its plugin,
    /// every page, and adds its playable songs; a remote source's is refused. The library's
    /// revision shows the change; a failure is the command's error.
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
        to: u32,
    },
    /// Import an M3U, M3U8 or CSV file as a new playlist (`Event::PlaylistCreated` names it). A
    /// CSV file is imported on a thread of its own: `Event::PlaylistImport` reports how it goes
    /// and how it ended. Export is the `export_playlist` query (CSV for a `.csv` path).
    ImportPlaylist {
        path: String,
    },
    /// Stops a CSV import's search of the sources (`request`: the id `send` returned for its
    /// `ImportPlaylist`); the songs found so far make the playlist.
    CancelPlaylistImport {
        request: u64,
    },
    SetFavorite {
        track: TrackRef,
        favorite: bool,
    },
    /// Install a `.jfpkg` plugin package.
    InstallPlugin {
        path: String,
    },
    UninstallPlugin {
        id: String,
    },
    SetPluginEnabled {
        id: String,
        enabled: bool,
    },
    /// The plugin's settings as JSON matching its settings schema.
    SetPluginSettings {
        id: String,
        settings_json: String,
    },
    /// Turn on Allow Unofficial Plugins: the person accepted its one warning, now or once before
    /// (`SourcesSnapshot::community_warning` says whether to show it first; ADR-0033). Remembered
    /// for good; every community plugin turns on, bundled or from a file, downloads included, with
    /// no question per plugin. Turn it off with `SetSettings`. Refused in store builds.
    AllowCommunityPlugins,
    /// Start signing in to a source; steps arrive as `Event::Auth`, numbered with this command's
    /// id (the `u64` `send` returned), which `SubmitLogin` and `CancelLogin` take.
    BeginLogin {
        plugin: String,
        method: AuthMethod,
    },
    /// Connect to a service from `SourcesSnapshot::presets`: sets the server's address when the
    /// service asks for one, turns its plugin on and starts signing in, as `BeginLogin` does (the
    /// flow is numbered with this command's id).
    ConnectSource {
        preset: String,
        address: Option<String>,
        method: AuthMethod,
    },
    /// Answer an `AuthStep::AskFields` step: field name to value. Secrets pass through once and
    /// are never stored.
    SubmitLogin {
        plugin: String,
        flow: u64,
        #[serde(serialize_with = "json_maps::sorted")]
        fields: HashMap<String, String>,
    },
    CancelLogin {
        plugin: String,
        flow: u64,
    },
    /// Sign out of the source's active account; the first account left becomes active.
    Logout {
        plugin: String,
    },
    /// Start a login that adds an account to a source (ADR-0029): `Event::Auth` steps as for
    /// `BeginLogin`, numbered with this command's id; on `Done` the new account becomes active.
    AddAccount {
        plugin: String,
        method: AuthMethod,
    },
    /// Make another of a source's accounts (`PluginSummary::accounts`) the active one; its likes
    /// and playlists are refreshed.
    SwitchAccount {
        plugin: String,
        account: String,
    },
    /// Sign out of one of a source's accounts.
    SignOutAccount {
        plugin: String,
        account: String,
    },
    /// Search the library and every enabled source; results arrive as `Event::SearchResults`.
    Search {
        query: String,
        scope: SearchScope,
    },
    /// Browse a source's catalogue: `node` `None` is its root.
    Browse {
        plugin: String,
        node: Option<String>,
        page: u32,
    },
    /// The remote session (ADR-0018): what the transport commands cannot say. While a session
    /// runs, Play, Pause, TogglePlayPause, Stop, Next, Previous, Seek, SetShuffle and SetRepeat
    /// control the service's player instead of the engine.
    Remote {
        action: RemoteAction,
    },
    /// Makes synced lyrics for a song with the AI Lyrics plugin (a job in the `AiLyrics` slice).
    MakeLyrics {
        song: SongRef,
    },
    /// Stops a waiting or running lyrics job.
    CancelLyrics {
        job: u64,
    },
    /// Deletes the lyrics AI Lyrics made for a song.
    DeleteMadeLyrics {
        song: SongRef,
    },
    /// The person allowed sending songs' audio to `origin` for this plugin.
    AllowAudioUpload {
        plugin: String,
        origin: String,
    },
    /// Stop Allowing: no more audio goes to `origin` for this plugin.
    RevokeAudioUpload {
        plugin: String,
        origin: String,
    },
    /// On-Device Models (docs/models.md): lyrics are made with this speech model from now on. One
    /// that is not here is downloaded first (ask first), and the one in use is used until it is.
    ChooseSpeechModel {
        id: String,
    },
    /// Downloads an on-device speech model.
    DownloadSpeechModel {
        id: String,
    },
    /// Stops a model download (what came so far is kept).
    CancelSpeechModelDownload {
        id: String,
    },
    /// Deletes a downloaded speech model, or what an interrupted download left of it. When it was
    /// the one in use and another is here, that one is used.
    DeleteSpeechModel {
        id: String,
    },
    /// Restores a plugin's settings to the schema's defaults (Reset to Defaults).
    ResetPluginSettings {
        plugin: String,
    },
    /// Enter Code (ADR-0032): reads the code list and keeps the code when it is listed
    /// (`ProSnapshot.entering` meanwhile); a refused code sets `code_error` and fails the command.
    /// While this device is signed in to an account, the code is joined to it (ADR-0057).
    EnterCode {
        code: String,
    },
    /// Remove Code: forgets the code and what its checks said. An account stays signed in.
    RemoveCode,
    /// Check Again: checks the code now (only reads the controller's switch while it is off), and
    /// the account.
    CheckCode,
    /// Sign In This Device (ADR-0054): signs this device in with the Jellyfesh Pro server, with the
    /// code kept on it, once the app has shown what that keeps (`ProSnapshot.sign_in`). A refusal
    /// sets `ProSignIn.error` and fails the command.
    SignInDevice,
    /// Not Now: the person saw the offer to sign this device in; it isn't shown by itself again.
    PutOffSignIn,
    /// Sign In… was opened (ADR-0057, docs/accounts.md): finds the Jellyfesh Pro server and asks it
    /// who makes accounts (`ProSnapshot.sign_up`). Nothing about the person is sent.
    LookForAccounts,
    /// Sign In: signs this device in to the account. `instead_of` is a device of
    /// `ProSnapshot.account_devices` to sign out first, after `AccountError::Limit`. A refusal sets
    /// `ProSnapshot.account_error` and fails the command, as for all of these.
    SignInAccount {
        name: String,
        password: Password,
        #[uniffi(default = None)]
        #[serde(default)]
        instead_of: Option<String>,
    },
    /// Make an Account, and sign this device in to it, with the code that was typed or the one kept
    /// on this device. After `AccountError::Limit` the account was made all the same:
    /// `SignInAccount` with `instead_of` goes on.
    MakeAccount {
        name: String,
        password: Password,
        #[uniffi(default = None)]
        #[serde(default)]
        code: Option<String>,
    },
    /// Sign Out: this device leaves its Jellyfesh Pro account, at once and offline too
    /// (`SignOutAccount` is for a source's accounts).
    LeaveAccount,
    /// Change Password…; the account's other devices stay signed in.
    ChangeAccountPassword {
        current: Password,
        new: Password,
    },
    /// Loads `ProSnapshot.account_devices`.
    LoadAccountDevices,
    /// Signs another device out of the account (its `AccountDevice.id`), or all others (`None`).
    SignOutAccountDevices {
        #[uniffi(default = None)]
        #[serde(default)]
        device: Option<String>,
    },
    /// Delete Account…: the account, its devices and its history, at once.
    DeleteAccount {
        password: Password,
    },
    /// The person read `ProSnapshot.account_error`, or its sheet closed.
    ForgetAccountError,
    /// Checks for a newer release now (direct downloads only).
    CheckForUpdates,
    /// A source's Discover page (`library` for the library's); answered by `Event::Discover`.
    Discover {
        source: String,
    },
    /// More about an item; answered by `Event::Details`.
    Details {
        item: ItemRef,
    },
    /// A page of comments (`page` `None` is the first, else the previous page's `next`);
    /// answered by `Event::Comments`.
    Comments {
        item: ItemRef,
        page: Option<String>,
    },
    /// The network the platform reports (send at start and on every change): the core decides
    /// Auto quality (High while metered) and whether downloads run (not offline, not metered with
    /// Wi-Fi Only on).
    SetNetworkState {
        online: bool,
        metered: bool,
    },
    /// Show More: more of one kind of a source's results for the newest search (`cursor`: the
    /// group's `next`); answered by `Event::SearchPage`.
    SearchMore {
        plugin: String,
        kind: ItemKind,
        cursor: String,
    },
    /// Reloads a source's likes and playlists (`None`: every source); send when Favourites or
    /// Playlists opens, or is returned to after ten minutes.
    RefreshSourceLibrary {
        plugin: Option<String>,
    },
    /// Loads For You: with `None`, what is stale (send it when the page, or the phone's Home
    /// section, appears); with a source, that source's shelf at once (Try Again). Answered by
    /// `Event::ForYou` at once, then again as the sources answer.
    RefreshForYou {
        plugin: Option<String>,
    },
    /// The next page of a source's list; answered by `Event::SourceLibraryPage`.
    SourceLibraryMore {
        plugin: String,
        part: SourceLibraryPart,
        cursor: String,
    },
    /// Save as Playlist…: a Jellyfesh playlist of a source playlist's songs; answered by
    /// `Event::PlaylistCreated`.
    SavePlaylistCopy {
        plugin: String,
        id: String,
        name: String,
    },
    /// Downloads a song, or every song of an album or playlist (ADR-0025). `choices` are the
    /// Download sheet's (ADR-0041): that download uses them instead of Settings › Downloads,
    /// which stay as they are unless the choices keep them. `None` (Ask Each Time off) uses the
    /// settings.
    Download {
        target: DownloadTarget,
        #[serde(default)]
        #[uniffi(default)]
        choices: Option<DownloadChoices>,
    },
    /// Stops an unfinished download and forgets it.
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
    /// Remove All Downloads… (ask first).
    RemoveAllDownloads,

    // ---- AI Sorting (ADR-0030) ------------------------------------------
    /// Sort… › Group By: groups a collection's songs on the device (the
    /// `AiSorting` slice shows it). Refused without Jellyfesh Pro.
    GroupSongs {
        collection: Collection,
        by: GroupBy,
    },
    /// Stops the running grouping.
    CancelGrouping,
    /// Sort Playlist: the Jellyfesh playlist in the finished grouping's order.
    SortPlaylistByGroups {
        id: i64,
    },
    /// Make a Playlist for Each Group, named as the app words them
    /// ("{name} – {group}"); each answered by `PlaylistCreated`.
    MakeGroupPlaylists {
        names: Vec<GroupName>,
    },
    /// On-Device Models: songs are sorted with this text model from now on, as `ChooseSpeechModel`
    /// does.
    ChooseTextModel {
        id: String,
    },
    /// Downloads a text model.
    DownloadTextModel {
        id: String,
    },
    /// Stops a text model download.
    CancelTextModelDownload {
        id: String,
    },
    /// Deletes a downloaded text model.
    DeleteTextModel {
        id: String,
    },
    /// Clear Sorting Results.
    ClearSortingResults,

    // ---- Radio (ADR-0035) -------------------------------------------------
    /// Starts Radio: the queue becomes one of the liked songs, playing, and songs like them
    /// follow a few at a time (the `Radio` slice's `on`). Fails without liked songs ("Like a few
    /// songs, then start Radio.").
    StartRadio,
    /// Stop Radio: the songs Radio queued after the one playing go; the one playing plays on.
    StopRadio,

    // ---- v0.1.1: Refresh and whole lists (ADR-0044) -------------------------------------------
    /// A page's Refresh: reloads what the page shows past what the core keeps for it; the
    /// page's usual events answer (a Discover page, search sections and browse pages carry this
    /// command's id as their `request`), then `Event::Refreshed` with this command's id.
    Refresh {
        page: RefreshPage,
    },
    /// Stops gathering a list for a Shuffle (`request`: its `PlayCollection` command).
    CancelCollectionLoading {
        request: u64,
    },

    // ---- v0.1.1: trying looks (ADR-0046) ------------------------------------------------------
    /// Tries the looks of a modified copy of the `Settings` slice (Settings › Appearance): the
    /// whole app shows them, nothing is saved. Its other fields are ignored. Several tries make
    /// one trial; the `Trial` slice says what is tried, and the `Settings`, `Look` and `Theme`
    /// slices show it, Pro looks included (a preview).
    TrySettings {
        settings: Settings,
    },
    /// Tries an appearance plugin's settings (Customize's page), JSON matching its schema: its
    /// look shows, Pro or not, and nothing is stored.
    TryPluginSettings {
        id: String,
        settings_json: String,
    },
    /// Keep: saves the trial. One that tries a Pro look while Pro is off waits for Pro
    /// (`TrialSnapshot.keeping`): the app opens its Pro sheet, and the core keeps it once Pro is
    /// active.
    KeepTrial,
    /// Undo: the saved looks show again. Sent when the page is left without Keep.
    UndoTrial,
}

/// A page whose Refresh (`Command::Refresh`) reloads what it shows (ADR-0044).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
#[serde(tag = "type")]
pub enum RefreshPage {
    /// Home; with `for_you` (phones) For You too.
    Home { for_you: bool },
    /// For You: every shelf and Because You Played, however new.
    ForYou,
    /// Songs: the library's (the app reads them again).
    Songs,
    /// Albums: the library's, then the sources' liked albums.
    Albums,
    /// Artists: the library's, then the sources' followed artists.
    Artists,
    /// Playlists: Jellyfesh's, then the sources' playlists.
    Playlists,
    /// Favourites: the hearts, then the sources' likes.
    Favourites,
    /// A Jellyfesh playlist's page.
    Playlist { id: i64 },
    /// A library album's page.
    Album { id: i64 },
    /// A library artist's page.
    Artist { id: i64 },
    /// Search results: every source asked afresh.
    Search { query: String, scope: SearchScope },
    /// A source's Discover page (`library` for the library's), fetched afresh and sent once.
    Discover { source: String },
    /// A source's page: its top level (`node` none) or an item it listed; its first page afresh.
    Source {
        plugin: String,
        node: Option<String>,
        item_kind: Option<ItemKind>,
    },
}

/// What `Command::Download` downloads.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Enum)]
#[serde(tag = "type")]
pub enum DownloadTarget {
    /// One song: a `TrackRef::Source`.
    Track { track: TrackRef },
    /// Every song of an album or playlist a source listed.
    Collection {
        plugin: String,
        id: String,
        item_kind: ItemKind,
    },
}

/// A song to make lyrics for.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
#[serde(tag = "type")]
pub enum SongRef {
    /// The song playing now.
    Current,
    /// A library song.
    Library { id: i64 },
}

/// An item to show details or comments for.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
#[serde(tag = "type")]
pub enum ItemRef {
    /// A library track.
    Track { id: i64 },
    /// A library album.
    Album { id: i64 },
    /// A library artist.
    Artist { id: i64 },
    /// An audio file that is not in the library.
    File { path: String },
    /// An item a source listed: its `SourceItem.source`, `kind` and `id`.
    Source {
        plugin: String,
        item_kind: ItemKind,
        id: String,
    },
}

/// What `Command::Remote` asks of the remote session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
#[serde(tag = "type")]
pub enum RemoteAction {
    /// Asks the service for its devices and state now (when the device picker opens).
    Refresh,
    /// Moves playback to the device with this id, playing there.
    Transfer { device: String },
    /// The playing device's volume, 0–100.
    SetVolume { percent: u32 },
    /// Stops controlling the service; its player carries on as it was.
    End,
}

/// What a queue entry plays.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
#[serde(tag = "type")]
#[allow(
    clippy::large_enum_variant,
    reason = "UniFFI enums cannot hold boxes; source tracks are common in queues and lists"
)]
pub enum TrackRef {
    /// A track in the library, by its library id.
    Library { id: i64 },
    /// A file played directly, outside the library.
    File { path: String },
    /// A track from an online source (a plugin).
    Source { track: SourceTrack },
}

/// A track from an online source, with the display data the source gave when it was listed.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Record)]
pub struct SourceTrack {
    /// The plugin's id, e.g. `org.jellyfesh.subsonic`.
    pub plugin: String,
    /// The plugin's own id for the track.
    pub id: String,
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub duration_ms: Option<u64>,
    /// Artwork URL as the source gave it.
    pub artwork_url: Option<String>,
    pub isrc: Option<String>,
    /// The source's id of the track's artist, for Go to Artist (from v0.0.9). `None` when the
    /// source gave none, and in entries stored before.
    #[serde(default)]
    #[uniffi(default = None)]
    pub artist_id: Option<String>,
    /// The source's id of the track's album, for Go to Album (from v0.0.9).
    #[serde(default)]
    #[uniffi(default = None)]
    pub album_id: Option<String>,
}

/// A group of tracks that plays as a unit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Enum)]
#[serde(tag = "type")]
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
    /// Every song in the library, in the Songs page's order.
    Songs {
        sort: TrackSort,
        descending: bool,
    },
    Tracks {
        tracks: Vec<TrackRef>,
    },
    /// An album, playlist or other container from an online source: a `SourceItem`'s `source`,
    /// `id` and `kind`.
    Source {
        plugin: String,
        id: String,
        item_kind: ItemKind,
    },
    /// A source's liked songs (as Favourites lists them), every page (ADR-0044).
    LikedSongs {
        plugin: String,
    },
}

/// Where a search looks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
#[serde(tag = "type")]
pub enum SearchScope {
    /// The library and every enabled source.
    All,
    Library,
    Plugin {
        id: String,
    },
}

/// How a source signs in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum AuthMethod {
    Qr,
    Oauth,
    CookieImport,
    PasswordExchange,
    ApiKey,
}

/// Repeat mode of the queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum RepeatMode {
    /// Stop after the last entry.
    Off,
    /// Start again from the first entry (reshuffled when shuffle is on).
    All,
    /// Replay the current entry when it ends; Next and Previous still move.
    One,
}

// ---- settings -----------------------------------------------------------------------------------

/// Crossfade between tracks. With album continuity, tracks of the same album join gaplessly.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct CrossfadeSettings {
    pub enabled: bool,
    /// 1 000 to 12 000 ms.
    pub duration_ms: u32,
    pub album_continuity: bool,
}

/// Light, dark, or following the system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum AppearancePref {
    System,
    Light,
    Dark,
}

/// The Now Playing backdrop: the baked artwork backdrop, or Misty's own field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum BackdropStyle {
    Artwork,
    Misty,
}

/// How much the app moves (Settings › Appearance › Animations; ADR-0056).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, uniffi::Enum)]
pub enum Animations {
    /// Springs, and lists that come in one after another.
    #[default]
    Lively,
    /// Short, soft movements.
    Calm,
    /// Every change shows at once.
    Off,
}

/// How lyrics lines line up on Now Playing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum LyricsAlign {
    /// The start edge (left in left-to-right text).
    Start,
    Center,
}

/// Where the theme hue comes from.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, uniffi::Enum)]
#[serde(tag = "type")]
pub enum HueSource {
    /// The current track's artwork (the fallback hue when there is none).
    Artwork,
    /// One fixed hue in degrees.
    Fixed { hue: f32 },
}

/// Everything the person sets in Preferences. The core applies the playback, library and source
/// parts; shells apply the appearance parts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct Settings {
    pub appearance: AppearancePref,
    pub style: BackdropStyle,
    /// `automatic` (Ice in light, Steel in dark) or one of the ten icon names.
    pub app_icon: String,
    pub hue_source: HueSource,
    /// Fewer translucent layers and shorter motion, beyond the OS setting.
    pub reduce_effects: bool,
    /// How see-through glass is, from 0 (solid) to 1 (clearest); 0.5 keeps the tokens' own
    /// alphas. Apply it with the glass-alpha function (`tests/contract/glass-alpha.json`).
    pub transparency: f32,
    /// Lyrics Size (ADR-0059): Now Playing's line, translation and romanization sizes multiply
    /// by it. 0.6 to 2.0 in steps of 0.05; 1 by default.
    #[uniffi(default = 1.0)]
    #[serde(default = "one")]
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
    /// Start playing the restored queue on launch (otherwise it waits, paused).
    pub resume_on_launch: bool,
    /// Rescan folders when their files change.
    pub watch_folders: bool,
    /// Allow Unofficial Plugins (ADR-0033): every community plugin may run. Off by default; on
    /// with `Command::AllowCommunityPlugins`, and with `SetSettings` only once its warning was
    /// accepted; off again, they all stop and keep their accounts and settings.
    pub allow_community_plugins: bool,
    /// Check for Updates Automatically (direct downloads only): at most once a day. On by
    /// default.
    #[uniffi(default = true)]
    #[serde(default = "yes")]
    pub check_for_updates: bool,
    /// Show Lyrics Bar (Settings › Appearance › Lyrics): the one-line lyrics bar under the
    /// player (`lyrics_bar`). On by default.
    #[uniffi(default = true)]
    #[serde(default = "yes")]
    pub show_lyrics_bar: bool,
    /// Desktop Lyrics (Settings › Appearance › Lyrics): the current line in a window of its own
    /// above other apps, on desktops. Off by default.
    #[uniffi(default = false)]
    #[serde(default)]
    pub desktop_lyrics: bool,
    /// Streaming Quality (ADR-0026 §1). `Auto` by default.
    #[serde(default)]
    pub streaming_quality: StreamingQuality,
    /// Settings › Downloads (ADR-0025 §2).
    #[serde(default)]
    pub downloads: DownloadSettings,
    /// Settings › Appearance › Mini Player (ADR-0026 §4).
    #[serde(default)]
    pub mini_player: MiniPlayerSettings,
    /// Now Playing Background (ADR-0029): Artwork (the backdrop, by default), Blurred Cover or
    /// Misty. `style` is kept in step for apps that still read it.
    #[serde(default)]
    pub now_playing_background: NowPlayingBackground,
    /// Panel Material (Misty 1.2 MAT-05): settings panels on solid Cloud (by default) or a 90%
    /// frosted fill (`Tokens.Panel.frostedAlpha`).
    #[serde(default)]
    pub panel_material: PanelMaterial,
    /// Explore (Settings › Playback › Radio; ADR-0040): how far Radio reaches from the liked
    /// songs. Balanced by default; a change applies from Radio's next refill.
    #[serde(default)]
    pub radio_explore: RadioExplore,
    /// Glass Style (Settings › Appearance › Transparency; ADR-0039, Jellyfesh Pro). Draw
    /// `LookSnapshot.glass_recipe`, which is Standard's while Pro is off.
    #[serde(default)]
    pub glass_style: GlassStyle,
    /// Fluid Motion (with the Fluid backdrop; ADR-0039): Calm, Flowing (by default) or Lively.
    #[serde(default)]
    pub fluid_motion: FluidMotion,
    /// Vinyl (Now Playing's vinyl button; ADR-0038 §4): the artwork as a turning record. Part of
    /// Customize: draw it only while `LookSnapshot.vinyl` says so (Pro active). Off by default.
    #[uniffi(default = false)]
    #[serde(default)]
    pub vinyl: bool,
    /// The welcome guide has been seen (ADR-0042): show it at launch while this is off, and send
    /// it on when the person closes the guide; Settings › About › Welcome Guide… opens it again
    /// without changing this. Off by default; once on, the core keeps it on.
    #[uniffi(default = false)]
    #[serde(default)]
    pub welcome_seen: bool,
    /// The plugin guide has been seen (ADR-0048): show it at launch, after the welcome guide,
    /// while this is off, and send it on when the person closes it; Plugin Guide… opens it again
    /// without changing this. Off by default; once on, the core keeps it on.
    #[uniffi(default = false)]
    #[serde(default)]
    pub plugin_guide_seen: bool,
    /// Opening Animation (Settings › Appearance; ADR-0047): the app icon draws itself over the
    /// window at a cold start (`Tokens.Opening`). On by default. The window is up before the
    /// core: keep a copy of this and of `app_icon`, and read that at the next start.
    #[uniffi(default = true)]
    #[serde(default = "yes")]
    pub opening_animation: bool,
    /// Navigation (Settings › Appearance › Layout; ADR-0050): where the places are in a wide
    /// window. `Sidebar` by default.
    #[serde(default)]
    pub navigation: Navigation,
    /// Home (Settings › Appearance › Layout; ADR-0050): shelves of covers (by default), or
    /// columns of small rows.
    #[serde(default)]
    pub home_layout: HomeLayout,
    /// Gradual Change (Settings › Appearance › Lyrics; ADR-0051): lines brighten and dim
    /// gradually, a word fills with a soft edge, lines fade further at the pane's top and bottom
    /// (`Tokens.Lyrics`). On by default.
    #[uniffi(default = true)]
    #[serde(default = "yes")]
    pub lyrics_gradual: bool,
    /// The lyrics' font (ADR-0059): `system`, `rounded`, `serif`, `mono` or a family on the device;
    /// none is the app's own. Draw `LookSnapshot.lyrics_typeface` and `lyrics_font_family`.
    #[uniffi(default = None)]
    #[serde(default)]
    pub lyrics_font: Option<String>,
    /// How heavy the lyrics are (Jellyfesh Pro); none leaves it to the look. Draw
    /// `LookSnapshot.lyrics_weight`.
    #[uniffi(default = None)]
    #[serde(default)]
    pub lyrics_weight: Option<LyricsWeight>,
    /// The colour of the words already sung (Jellyfesh Pro); none leaves it to the look. Draw
    /// `LookSnapshot.lyrics_highlight`.
    #[uniffi(default = None)]
    #[serde(default)]
    pub lyrics_colour: Option<LyricsHighlight>,
    /// Word by Word (ADR-0059): a word lights as it is sung, where the lyrics have times for
    /// words; off, the whole line lights when it begins. On by default.
    #[uniffi(default = true)]
    #[serde(default = "yes")]
    pub word_by_word: bool,
    /// Words Rise: with Word by Word, a word goes up a little as it is sung. On by default.
    #[uniffi(default = true)]
    #[serde(default = "yes")]
    pub word_rise: bool,
    /// Long Notes Grow: with Word by Word, a word that is held (`LyricTimeline.word_held`) swells
    /// letter by letter. On by default.
    #[uniffi(default = true)]
    #[serde(default = "yes")]
    pub word_grow: bool,
    /// Estimate the Words: lyrics with times for lines only get words spread over each line
    /// (`LyricsSnapshot.estimated`). Off by default.
    #[uniffi(default = false)]
    #[serde(default)]
    pub word_estimate: bool,
    /// Animations (ADR-0056). Lively by default. Keep a copy beside that of `opening_animation`,
    /// which does not play while this is Off.
    #[serde(default)]
    pub animations: Animations,
    /// Proxy (Settings › Sources; docs/proxy.md): how everything Jellyfesh fetches reaches the
    /// internet. The core always sends it; settings sent back without it leave it as it is.
    #[uniffi(default = None)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proxy: Option<ProxySettings>,
}

/// Which proxy Jellyfesh goes through (`Settings.proxy`), for sources, streams, covers, downloads,
/// models, the update check and Jellyfesh Pro alike. An address on the local network never goes
/// through one.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, uniffi::Record)]
pub struct ProxySettings {
    #[serde(default)]
    pub mode: ProxyMode,
    /// With `Custom`: `http://…`, `https://…` or `socks5://…` (`127.0.0.1:7890` alone is an HTTP
    /// proxy). `proxy_address_ok` says whether it is one. While it is blank the system's proxies
    /// count; while it is no address, nothing that needs the proxy goes out.
    #[uniffi(default = "")]
    #[serde(default)]
    pub address: String,
    /// The name the proxy wants; blank when it wants none. A name and password written in the
    /// address move here and to the keystore.
    #[uniffi(default = "")]
    #[serde(default)]
    pub name: String,
    /// Whether the keystore has a password for this name and address (`SetProxyPassword`): the
    /// core's to say, whatever `SetSettings` sends.
    #[uniffi(default = false)]
    #[serde(default)]
    pub has_password: bool,
}

/// Where the proxy comes from: the system, address by address (by default); none at all; or
/// `ProxySettings.address`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, uniffi::Enum)]
pub enum ProxyMode {
    #[default]
    System,
    None,
    Custom,
}

/// Where the places are in a wide window (ADR-0050): the panel at the side, a bar at the top with
/// the places and the search field, or a narrow strip of icons at the side. Phones and narrow
/// windows keep their tabs; `LookSnapshot.sidebar` has the places and their order for all three.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, uniffi::Enum)]
pub enum Navigation {
    #[default]
    Sidebar,
    TopBar,
    Rail,
}

/// How Home is laid out (ADR-0050): shelves of covers, or every section as columns of small rows.
/// `LookSnapshot.home` has the sections and their order for both.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, uniffi::Enum)]
pub enum HomeLayout {
    #[default]
    Shelves,
    Compact,
}

/// How far Radio reaches from the liked songs (ADR-0040), from Familiar to Adventurous.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, uniffi::Enum)]
pub enum RadioExplore {
    /// Close to the liked songs: more of them and of their artists' other songs, no second hop.
    Familiar,
    /// Wider than v0.1.0's Radio: a second hop now and then, an artist's songs now and then.
    #[default]
    Balanced,
    /// Further: fewer liked songs, more second hops, other artists first.
    Adventurous,
}

/// A glass style (ADR-0039, Jellyfesh Pro): a recipe over Misty's grades
/// (`LookSnapshot.glass_recipe`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, uniffi::Enum)]
pub enum GlassStyle {
    /// Misty's grades as they are.
    #[default]
    Standard,
    /// A thin tint over a light blur.
    Clear,
    /// A heavy, cool blur under a fuller tint.
    Frosted,
    /// A grey tint that mutes the colours behind it.
    Smoked,
    /// A soft, nearly opaque fill.
    Milky,
    /// The deepest blur and the richest colour.
    Deep,
}

/// How the Fluid backdrop moves (ADR-0039).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, uniffi::Enum)]
pub enum FluidMotion {
    /// Slow and close.
    Calm,
    #[default]
    Flowing,
    /// Quicker, wider drifts.
    Lively,
}

/// How a glass style draws Misty's grades (`jf_palette::glass_recipe`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct GlassRecipe {
    /// Each grade's tint alpha × this, before the Transparency setting (the glass-alpha port).
    pub alpha: f32,
    /// Each grade's blur radius × this.
    pub blur: f32,
    /// The saturation behind the glass (1 leaves colours as they are; Misty's is 1.75).
    pub saturation: f32,
    /// The theme colour (`glass-styles.smoke`, `.milk`, `.deep`) whose colour tints every grade,
    /// or none for each grade's own tint.
    pub tint: Option<String>,
    /// For materials that come in thicknesses (macOS): steps thicker (+) or thinner (−).
    pub thickness: i8,
}

/// One keyframe of a Fluid glow's path: its offset from where it rests (shares of the window's
/// longer side) and its scale.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct FluidKeyframe {
    pub dx: f32,
    pub dy: f32,
    pub scale: f32,
}

/// One glow of the Fluid backdrop: a radial gradient of its colour (`ThemeSnapshot.fluid_*` at
/// `color`; 0 is the base) at `x`, `y` (shares of the width and height) with `radius` (a share
/// of the longer side). At `t` ms its centre moves by `dx = travel_x · cos(2π·t/period_ms +
/// phase_x)` and `dy = travel_y · sin(4π·t/period_ms + phase_y)` (shares of the longer side) and
/// it scales by `1 + pulse · sin(2π·t/period_ms + phase_y)`; `path` samples that curve.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct FluidGlow {
    pub color: u8,
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub period_ms: u32,
    pub travel_x: f32,
    pub travel_y: f32,
    pub pulse: f32,
    pub phase_x: f32,
    pub phase_y: f32,
    /// The curve at eight equal times through one period; after the last comes the first.
    pub path: Vec<FluidKeyframe>,
}

/// How the Fluid backdrop moves: fill with colour 0, then draw each glow in order
/// (`jf_palette::fluid_spec`; ADR-0039).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct FluidSpec {
    pub motion: FluidMotion,
    pub glows: Vec<FluidGlow>,
}

/// What Now Playing shows behind it (ADR-0029).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, uniffi::Enum)]
pub enum NowPlayingBackground {
    /// The baked artwork backdrop (`ThemeSnapshot::backdrop_light`/`backdrop_dark`).
    #[default]
    Artwork,
    /// The Blurred Cover (`ThemeSnapshot::blurred_cover_light`/`blurred_cover_dark`), scaled up
    /// smoothly.
    BlurredCover,
    /// Misty's field at the theme's hue.
    Misty,
    /// The Fluid backdrop (ADR-0039, Jellyfesh Pro): `LookSnapshot.fluid` moving in the
    /// colours of `ThemeSnapshot.fluid_light`/`fluid_dark`. Draw `LookSnapshot.backdrop`, which
    /// is Artwork while Pro is off.
    Fluid,
}

/// What settings panels are made of (Misty 1.2 MAT-05).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, uniffi::Enum)]
pub enum PanelMaterial {
    /// Solid Cloud.
    #[default]
    Solid,
    /// A 90% frosted fill over the toolbar's blur.
    Frosted,
}

fn yes() -> bool {
    true
}

fn one() -> f32 {
    1.0
}

/// The streaming level asked of sources (ADR-0026 §1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, uniffi::Enum)]
pub enum StreamingQuality {
    /// Lossless, or High on a connection the platform reports as metered.
    #[default]
    Auto,
    /// The service's best master (API 1.4, ADR-0029).
    Master,
    /// Lossless above CD quality (API 1.4).
    HiRes,
    Lossless,
    High,
    Normal,
    Low,
}

/// The quality downloads are asked for (ADR-0025 §2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, uniffi::Enum)]
pub enum DownloadQuality {
    /// The file exactly as the server keeps it.
    #[default]
    Original,
    High,
    Normal,
    Low,
}

/// The tags Jellyfesh writes into downloads (ADR-0034 §3): converted files get the checked ones,
/// originals with Add Missing Tags the checked ones they lack. All on by default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Record)]
#[serde(default)]
pub struct DownloadTags {
    #[uniffi(default = true)]
    pub title: bool,
    #[uniffi(default = true)]
    pub artist: bool,
    #[uniffi(default = true)]
    pub album: bool,
    #[uniffi(default = true)]
    pub album_artist: bool,
    #[uniffi(default = true)]
    pub track: bool,
    #[uniffi(default = true)]
    pub disc: bool,
    #[uniffi(default = true)]
    pub year: bool,
    #[uniffi(default = true)]
    pub genre: bool,
    #[uniffi(default = true)]
    pub cover: bool,
    #[uniffi(default = true)]
    pub lyrics: bool,
}

impl Default for DownloadTags {
    fn default() -> Self {
        jf_core::DownloadTags::default().into()
    }
}

/// Settings › Downloads (ADR-0025 §2, ADR-0034).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(default)]
pub struct DownloadSettings {
    /// The folder the person chose; `None` uses the default (`DownloadsSnapshot.folder`).
    pub folder: Option<String>,
    pub quality: DownloadQuality,
    /// File Names: `{artist}`, `{album_artist}`, `{album}`, `{title}`, `{track}`, `{disc}`,
    /// `{year}`, `{source}`, `/` between folders (`download_template` shows it as the name picker
    /// does, with its preview).
    pub name_template: String,
    /// Add Missing Tags (off: original files stay byte for byte; on: they gain the checked tags
    /// they lack).
    #[uniffi(default = false)]
    pub add_missing_tags: bool,
    /// The tags written: converted files always, originals with Add Missing Tags.
    #[uniffi(default)]
    pub tags: DownloadTags,
    /// Save .lrc Files beside the songs (off by default).
    pub save_lrc_files: bool,
    /// Save Cover Image: `cover.<ext>` in the album's folder, or named after the song (off by
    /// default).
    #[uniffi(default = false)]
    pub save_cover_image: bool,
    /// Wi-Fi Only: downloads wait while the network is metered (on by default).
    pub wifi_only: bool,
    /// Downloads at Once, 1–4 (2 by default).
    pub at_once: u32,
    /// Ask Each Time (ADR-0041): Download opens the Download sheet first (on by default; off,
    /// Download starts at once with these settings).
    #[uniffi(default = true)]
    pub ask_each_time: bool,
}

impl Default for DownloadSettings {
    fn default() -> Self {
        jf_core::DownloadSettings::default().into()
    }
}

/// What the Download sheet chose for one download (ADR-0041): the folder, the quality and what
/// to include, starting from Settings › Downloads. They apply to that download only, unless
/// `use_next_time` or `dont_ask_again` keeps them as the settings too.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(default)]
pub struct DownloadChoices {
    /// The folder; `None` keeps the settings' (`DownloadsSnapshot.folder`).
    #[uniffi(default)]
    pub folder: Option<String>,
    pub quality: DownloadQuality,
    /// Add Missing Tags, for this download's original files.
    pub add_missing_tags: bool,
    /// The tags written (converted files always, originals with Add Missing Tags).
    pub tags: DownloadTags,
    pub save_lrc_files: bool,
    pub save_cover_image: bool,
    /// Use These Settings Next Time: the choices also become Settings › Downloads.
    #[uniffi(default = false)]
    pub use_next_time: bool,
    /// Don't Ask Again: Ask Each Time goes off, and the choices become Settings › Downloads.
    #[uniffi(default = false)]
    pub dont_ask_again: bool,
}

impl Default for DownloadChoices {
    fn default() -> Self {
        jf_core::DownloadChoices::default().into()
    }
}

/// A field of a File Names template (ADR-0034 §1): `{artist}`, `{album_artist}`, … Show it as
/// "Artist", "Album Artist", "Album", "Title", "Track Number", "Disc Number", "Year", "Source".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum TemplateField {
    Artist,
    AlbumArtist,
    Album,
    Title,
    Track,
    Disc,
    Year,
    Source,
}

/// What the name picker puts between parts: a space, " - " or ".".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum TemplateSeparator {
    Space,
    Dash,
    Dot,
}

/// One part of a File Names template, as the name picker shows it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
#[serde(tag = "type")]
pub enum TemplatePart {
    Field {
        field: TemplateField,
    },
    /// `/`: what follows goes in a folder named by what comes before.
    Folder,
    Separator {
        separator: TemplateSeparator,
    },
    /// Text typed in the template's text field: shown, moved and removed as it is.
    Text {
        text: String,
    },
}

/// What is wrong with a File Names template. All but `NoTitle` are errors: keep such a template
/// as a draft and do not save it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
#[serde(tag = "type")]
pub enum TemplateIssue {
    /// "Add at least one part."
    Empty,
    /// "Jellyfesh doesn't know {name}." (`name` without its braces).
    UnknownField { name: String },
    /// "A { has no closing }."
    Unclosed,
    /// "A folder has no name: remove the extra /."
    EmptyFolder,
    /// "The name ends with a folder: add a part after the last /."
    EndsWithFolder,
    /// A warning: "Without the title, songs may get the same name."
    NoTitle,
}

/// One change the name picker makes (`edit_download_template`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
#[serde(tag = "type")]
pub enum TemplateEdit {
    /// Adds a part at the end.
    Add { part: TemplatePart },
    /// Removes the part at `index`.
    Remove { index: u32 },
    /// Moves the part at `from` to `to` (Move Left: `to = from - 1`; Move Right: `from + 1`).
    Move { from: u32, to: u32 },
}

/// File Names as the name picker shows it (`download_template`): the parts, what is wrong (errors
/// first, then the warning), whether it can be saved, and the live preview (empty while it has
/// no parts).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct DownloadTemplate {
    pub parts: Vec<TemplatePart>,
    pub issues: Vec<TemplateIssue>,
    pub valid: bool,
    pub preview: String,
}

/// Settings › Appearance › Mini Player (ADR-0026 §4, ADR-0049). Draw the window as
/// `LookSnapshot.mini_window` says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(default)]
pub struct MiniPlayerSettings {
    /// Keep on Top (on by default).
    pub keep_on_top: bool,
    /// Open When the Window Is Closed (off by default).
    pub open_when_window_closed: bool,
    /// The lyrics bar's current line in the mini player (on by default).
    pub show_lyrics_line: bool,
    /// Android: Mini Player in Picture-in-Picture (off by default).
    pub android_pip: bool,
    /// Layout: Card (by default), Cover or Bar.
    pub layout: MiniPlayerLayout,
    /// Shape: Rounded (by default), Square or Capsule.
    pub shape: MiniPlayerShape,
    /// Size: Small, Medium (by default), Large, or Custom once the person dragged the window's
    /// edge.
    pub size: MiniPlayerSize,
    /// The dragged size in logical pixels, read with `Custom` (340 × 122 by default).
    #[uniffi(default = 340)]
    pub width: u32,
    #[uniffi(default = 122)]
    pub height: u32,
    /// Hide at the Screen's Edge (Jellyfesh Pro; on by default): follow
    /// `LookSnapshot.mini_window.hide_at_edge`, which is off without Pro.
    #[uniffi(default = true)]
    pub hide_at_edge: bool,
}

impl Default for MiniPlayerSettings {
    fn default() -> Self {
        jf_core::MiniPlayerSettings::default().into()
    }
}

/// What the mini player shows (ADR-0049).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, uniffi::Enum)]
pub enum MiniPlayerLayout {
    /// The cover, with the lines and the buttons beside it.
    #[default]
    Card,
    /// The cover alone; the lines and the buttons show over it while the pointer is on the window
    /// or it has the keyboard's focus.
    Cover,
    /// One thin row: a small cover, the lines, the buttons.
    Bar,
}

/// The mini player's outline (ADR-0049).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, uniffi::Enum)]
pub enum MiniPlayerShape {
    /// Corners as the app's panels have them.
    #[default]
    Rounded,
    /// Straight corners.
    Square,
    /// Round ends; the Cover layout is a circle.
    Capsule,
}

/// How large the mini player is (ADR-0049).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, uniffi::Enum)]
pub enum MiniPlayerSize {
    Small,
    #[default]
    Medium,
    Large,
    /// As the person dragged it (`MiniPlayerSettings.width` and `height`).
    Custom,
}

/// How small and large a layout's window can be dragged.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct MiniWindowLimits {
    pub min_width: f32,
    pub min_height: f32,
    pub max_width: f32,
    pub max_height: f32,
    /// Its width and height stay equal (the Cover layout).
    pub square: bool,
}

/// How many lines of text have room beside the cover.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum MiniWindowLines {
    /// "Title · Artist" on one line.
    One,
    /// The title over the artist; the line being sung takes the artist's place while there is
    /// one.
    Two,
    /// The title, the artist, and the line being sung on its own.
    Three,
}

/// Where Close Mini Player is: the top corner at the end, the end of the row in the middle of the
/// height, or the top in the middle of the width (a circle has no corner).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum MiniWindowClose {
    Corner,
    End,
    Top,
}

/// How the song's progress is drawn: a straight line along the bottom edge, or a ring along the
/// circle's edge, from the top, clockwise.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum MiniWindowProgress {
    Line,
    Ring,
}

/// The mini player's window, every length resolved (ADR-0049). Lengths are logical pixels; text
/// sizes come before the look's text scale, which the apps apply to all their text.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct MiniWindow {
    pub layout: MiniPlayerLayout,
    pub shape: MiniPlayerShape,
    pub width: f32,
    pub height: f32,
    pub limits: MiniWindowLimits,
    /// The window's corner radius; half its height for a capsule or a circle.
    pub corner: f32,
    /// From the window's edges to the cover (0 in the Cover layout).
    pub padding: f32,
    /// From the end edge to the lines and the buttons: Close has its room there.
    pub end_padding: f32,
    /// The Cover layout: from the edges to the lines and the buttons over the cover.
    pub inset: f32,
    /// The cover's side and corner radius.
    pub cover: f32,
    pub cover_corner: f32,
    /// Between the cover and the lines, and the lines and the buttons.
    pub gap: f32,
    pub lines: MiniWindowLines,
    /// Show the line being sung: Show Lyrics Line is on (`lyrics_line`) and the layout has room
    /// for it.
    pub lyrics: bool,
    pub lyrics_line: bool,
    pub title: f32,
    pub second: f32,
    pub lyric: f32,
    /// Diameters of play, of previous and next, and of Close; `glyph` is the size of the drawing
    /// in the first three.
    pub play: f32,
    pub skip: f32,
    pub glyph: f32,
    pub close: f32,
    pub close_at: MiniWindowClose,
    pub progress: MiniWindowProgress,
    /// The line's thickness, or the ring's.
    pub progress_width: f32,
    /// From the window's sides to the line's ends.
    pub progress_inset: f32,
    /// It hides at the screen's edge (`mini_window_dock`): the setting is on and Pro is active.
    pub hide_at_edge: bool,
    /// What it was made with, for `mini_window_sized`.
    pub corner_scale: f32,
    pub text_scale: f32,
}

/// A rectangle on the desktop, y downwards (the Mac app turns its screens over first).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize, uniffi::Record)]
pub struct WindowRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// A display: all of it, and the part windows may use (without the menu bar, the Dock or the
/// taskbar).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize, uniffi::Record)]
pub struct WindowScreen {
    pub bounds: WindowRect,
    pub work: WindowRect,
}

/// An edge the mini player can hide at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum WindowEdge {
    Left,
    Right,
    Top,
}

/// Where the mini player is while it is kept at an edge (`mini_window_dock`): where it shows,
/// where it is hidden (wholly past the edge), and the tab that brings it back.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct WindowDock {
    pub edge: WindowEdge,
    pub shown: WindowRect,
    pub hidden: WindowRect,
    pub tab: WindowRect,
}

/// Which ReplayGain value to apply.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum ReplayGainMode {
    Off,
    /// Track gain (album gain when the track has none).
    Track,
    /// Album gain (track gain when the album has none).
    Album,
}

/// Equalizer settings: a preamp and up to ten bands.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct EqSettings {
    pub enabled: bool,
    pub preamp_db: f32,
    pub bands: Vec<EqBand>,
}

/// One EQ band.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct EqBand {
    pub kind: BandKind,
    pub freq_hz: f32,
    pub gain_db: f32,
    pub q: f32,
    pub enabled: bool,
}

/// Filter shape of an EQ band.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum BandKind {
    Peaking,
    LowShelf,
    HighShelf,
}

// ---- devices and sources ------------------------------------------------------------------------

/// An equalizer preset: every app offers the same ones, in this order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct EqPreset {
    /// Stable name: `flat`, `bass_boost`, `vocal`, `treble`. Show it translated ("Flat", "Bass
    /// Boost", "Vocal", "Treble").
    pub id: String,
    /// Its bands, switched on, with a 0 dB preamp.
    pub settings: EqSettings,
}

/// A sound output device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct DeviceInfo {
    /// Stable identifier, unique per device (for example `alsa:default`). `OutputKind::Device`
    /// and `SetOutputDevice` accept it as the name.
    pub id: String,
    /// Human-readable name. Several devices can share one.
    pub name: String,
    pub is_default: bool,
    /// Common sample rates the device accepts, ascending.
    pub sample_rates: Vec<u32>,
}

/// The `Devices` slice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct DevicesSnapshot {
    pub version: u64,
    pub devices: Vec<DeviceInfo>,
    /// The chosen device; `None` follows the system default.
    pub selected: Option<String>,
}

/// The badge a source shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum PluginBadge {
    /// Signed by a key in the app's trust list.
    Official,
    /// Anything else: community, unofficial, opt-in.
    Community,
}

/// One installed source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct PluginSummary {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    /// One line from the manifest, if it has one.
    pub description: Option<String>,
    pub badge: PluginBadge,
    /// Community packages: the fingerprint of the key that signed it, to show with the
    /// disclosure (`None` when unsigned, or official).
    pub signing_key: Option<String>,
    /// Vendor playback: the service plays it, so no EQ, crossfade or visualization.
    pub vendor_playback: bool,
    /// Remote playback: the service plays on the person's own devices and Jellyfesh is its
    /// remote control. Playing its tracks starts a remote session; they never join the queue.
    pub remote_playback: bool,
    /// Manifest names: `auth`, `search`, `browse`, `resolve_stream`, `lyrics`, `artwork`,
    /// `recommendations`, `remote`.
    pub capabilities: Vec<String>,
    pub auth_methods: Vec<AuthMethod>,
    /// Whether the plugin can be used now.
    pub enabled: bool,
    /// Why it cannot be used, when the host turned it off (after it broke its limits three
    /// times in a row) or, for a community plugin, Allow Unofficial Plugins is off.
    pub disabled_reason: Option<String>,
    /// The signed-in account's display name.
    pub account: Option<String>,
    /// Attribution its views must show, if any.
    pub attribution: Option<String>,
    pub settings_schema_json: String,
    pub settings_json: String,
    /// The package's icon as a PNG file in the cache folder (named by its content).
    pub icon: Option<String>,
    /// Source (Settings › Sources) or Extension (Settings › Extensions).
    #[serde(default = "source_kind")]
    pub kind: PluginKind,
    /// It has a Jellyfesh Pro capability (`make_lyrics`, `appearance`).
    #[serde(default)]
    pub requires_pro: bool,
    /// The host imports the manifest declares (`audio`, `speech`), for the install screen.
    #[serde(default)]
    pub permissions: Vec<String>,
    /// It has a Discover page of its own.
    #[serde(default)]
    pub discover: bool,
    /// It describes items (biography, notes, facts).
    #[serde(default)]
    pub details: bool,
    /// It shows comments: offer a Comments pane.
    #[serde(default)]
    pub comments: bool,
    /// It lists the person's likes and playlists (`library`): it joins the `SourceLibrary`
    /// slice while on and signed in.
    #[serde(default)]
    pub library: bool,
    /// It offers downloads (`download`).
    #[serde(default)]
    pub download: bool,
    /// The streaming levels it offers, best first; empty when the service sets the quality.
    #[serde(default)]
    pub qualities: Vec<StreamingQuality>,
    /// Its server's address is on the local network (Android's definition, `address_is_local`):
    /// Android apps targeting SDK 37 ask for ACCESS_LOCAL_NETWORK before using it.
    #[serde(default)]
    pub local_network: bool,
    /// A search of everything asks it: it is on, allowed, has `search`, and is signed in when it
    /// needs a sign-in. Show a "Searching…" section for each of these.
    #[uniffi(default = false)]
    #[serde(default)]
    pub searchable: bool,
    /// Every signed-in account, in the order they were added; one is active (ADR-0029). `account`
    /// is the active one's name.
    #[uniffi(default = [])]
    #[serde(default)]
    pub accounts: Vec<SourceAccount>,
    /// What the source gives Jellyfesh, in this order: "What {Service} gives Jellyfesh"
    /// (ADR-0029).
    #[uniffi(default = [])]
    #[serde(default)]
    pub offers: Vec<SourceOffer>,
    /// A community plugin older than this build's copy: the newer version, in Jellyfesh's
    /// Community Plugins (`SourcesSnapshot::community_plugins_url`).
    #[uniffi(default = None)]
    #[serde(default)]
    pub update: Option<String>,
}

/// One thing a source gives Jellyfesh.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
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

/// One of a source's signed-in accounts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct SourceAccount {
    /// The core's id for it (`a1`, `a2`, …), for `SwitchAccount` and `SignOutAccount`.
    pub id: String,
    /// The name the service gave at sign-in.
    pub name: String,
    /// The source's calls use this account.
    pub active: bool,
}

/// Where Settings lists a plugin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum PluginKind {
    /// A music source: Settings › Sources.
    Source,
    /// AI Lyrics, Customize and the like: Settings › Extensions.
    Extension,
}

fn source_kind() -> PluginKind {
    PluginKind::Source
}

/// A music service the apps offer in Sources → Add a Source, listed while its official plugin
/// is installed. `CoreCommand::ConnectSource` connects to it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum SecretStorage {
    /// The system keystore, or the store the app passed in.
    Keystore,
    /// No keystore could be reached: sign-ins last until the app quits.
    SessionOnly,
}

/// The `Sources` slice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct SourcesSnapshot {
    pub version: u64,
    pub plugins: Vec<PluginSummary>,
    /// The services offered in Sources → Add a Source, in their order.
    pub presets: Vec<SourcePreset>,
    /// Allow Unofficial Plugins is on: community plugins may run (ADR-0033).
    pub allow_community: bool,
    /// Whether sign-ins outlive this run.
    pub secret_storage: SecretStorage,
    /// Set when online sources cannot run at all.
    pub unavailable: Option<String>,
    /// Plugins may be installed from files and community plugins allowed (false in store
    /// builds: hide Install from File… and Allow Unofficial Plugins).
    #[serde(default = "yes")]
    pub can_install_plugins: bool,
    /// This release's Community Plugins download, for `PluginSummary::update` (ADR-0029).
    #[uniffi(default = None)]
    #[serde(default)]
    pub community_plugins_url: Option<String>,
    /// Turning on Allow Unofficial Plugins shows its one warning first, then sends
    /// `Command::AllowCommunityPlugins` (ADR-0033): true until the person accepts it once, false
    /// in store builds.
    #[uniffi(default = false)]
    #[serde(default)]
    pub community_warning: bool,
}

/// How a sign-in field is entered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum AuthFieldKind {
    Text,
    Email,
    Url,
    /// Digits only, such as a one-time code.
    Number,
    /// A `Cookie:` header copied from a browser (cookie-import logins).
    CookieHeader,
}

/// A field to ask for during sign-in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
#[serde(tag = "type")]
pub enum AuthStep {
    /// Show `data` (usually a URL) as a QR code for the service's app to scan; the core polls
    /// meanwhile. The UI draws the code.
    ShowQr {
        data: String,
        /// One sentence for the person ("Scan with the Example app").
        hint: Option<String>,
        expires_at_ms: Option<i64>,
    },
    /// Show `code` large, to be entered on another device (`hint` says where); the core polls
    /// meanwhile. `qr`: the page where the code goes, with the code filled in (plugin API 1.5,
    /// ADR-0036), drawn as a QR code beside the code with the shared words "Scan with your phone,
    /// sign in to {service} there, then approve." and "Your phone must reach {service} at the same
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct AuthUpdate {
    pub plugin: String,
    /// The id of the command that started the flow (`BeginLogin`, `AddAccount` or
    /// `ConnectSource`): a sign-in sheet follows the steps of its own command's flow only.
    pub flow: u64,
    pub step: AuthStep,
}

// ---- search, browse and lists -------------------------------------------------------------------

/// What a list row is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum ItemKind {
    Track,
    Album,
    Artist,
    Playlist,
    Folder,
}

/// Artwork a UI can load: a local file or a URL.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
#[serde(tag = "type")]
pub enum ArtworkRef {
    File { path: String },
    Url { url: String },
}

/// A search or browse result from the library or a source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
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
    /// False for items the service will not play here (region, paywall).
    pub playable: bool,
    pub unplayable_reason: Option<String>,
    /// For playable tracks: what goes into the queue (or, for a remote source, what starts its
    /// remote session).
    pub track: Option<TrackRef>,
    /// Other sources that have the same item (unified search).
    pub also_in: Vec<String>,
    /// An `https` link that opens the item in its service ("Open in {Service}"), when its
    /// source declares one. The main action for items that cannot play here.
    pub link: Option<String>,
    /// Go to Artist for a source track or album: the source's id of its artist (for `Browse`
    /// and `Details`).
    #[serde(default)]
    pub artist_id: Option<String>,
    /// Go to Album for a source track: the source's id of its album.
    #[serde(default)]
    pub album_id: Option<String>,
    /// A source track with a finished download (it plays the file): the Downloaded mark.
    #[serde(default)]
    pub downloaded: bool,
    /// Library items: the cover's hash, for `artwork_thumbnail`, as `TrackRow` and `Album`
    /// have it (from v0.0.10). `None` for sources' items, which have `artwork`.
    #[serde(default)]
    #[uniffi(default = None)]
    pub artwork_hash: Option<String>,
}

/// Results from one source for one search.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct SearchUpdate {
    /// The id `send` returned for the `Search` command these results answer.
    pub request: u64,
    pub query: String,
    /// `library` or the plugin's id.
    pub source: String,
    /// The section for the All tab: with `merged`, its results less those an earlier section
    /// shows; otherwise all its results.
    pub items: Vec<SourceItem>,
    /// Part of the merged results (the library, From Your Sources). False for sources whose
    /// terms forbid merging (Spotify, QQ Music): never de-duplicated, never shown beside other
    /// rows; the All tab links to the source's own tab.
    #[serde(default)]
    pub merged: bool,
    /// The source's own results kind by kind, for its tab, each with Show More's cursor.
    #[serde(default)]
    pub groups: Vec<SearchGroup>,
    pub error: Option<String>,
    /// True on the last message for this request.
    pub done: bool,
}

/// One kind of a source's search results.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct SearchGroup {
    pub kind: ItemKind,
    pub items: Vec<SourceItem>,
    /// `SearchMore { plugin: source, kind, cursor: next }` loads more; `None` when there is no
    /// more.
    pub next: Option<String>,
    pub total: Option<u32>,
}

/// More of one kind of a source's results (`Command::SearchMore`): add `items` to that group
/// and keep `next` as its cursor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct SearchPage {
    /// The id `send` returned for the `SearchMore` command.
    pub request: u64,
    pub query: String,
    pub source: String,
    pub kind: ItemKind,
    pub items: Vec<SourceItem>,
    pub next: Option<String>,
    pub error: Option<String>,
}

/// One page of a source's catalogue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct BrowseUpdate {
    /// The id `send` returned for the `Browse` command.
    pub request: u64,
    pub plugin: String,
    pub node: Option<String>,
    pub items: Vec<SourceItem>,
    pub next_page: Option<u32>,
    pub error: Option<String>,
}

/// A row in a track list (playlist, favourites, history): the track and what to show for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct TrackRow {
    /// What to queue to play the row: a library track, a file (one that is not in the
    /// catalogue) or a source track.
    pub track: TrackRef,
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub duration_ms: Option<u64>,
    /// A source track's image URL. Library rows have `artwork_hash` instead.
    pub artwork: Option<ArtworkRef>,
    /// Library rows: the artwork's hash, for `artwork_thumbnail`.
    pub artwork_hash: Option<String>,
    pub favorite: bool,
    /// The file is gone; the row cannot play.
    pub missing: bool,
    /// A source track with a finished download (it plays the file): the Downloaded mark.
    #[serde(default)]
    pub downloaded: bool,
    /// A source track: the source's id of its artist, for Go to Artist (as
    /// `SourceItem::artist_id`; from v0.0.9). `None` for library rows and files.
    #[serde(default)]
    #[uniffi(default = None)]
    pub artist_id: Option<String>,
    /// A source track: the source's id of its album, for Go to Album (from v0.0.9).
    #[serde(default)]
    #[uniffi(default = None)]
    pub album_id: Option<String>,
    /// A source track: the `https` link that opens it in its service ("Open in {Service}"),
    /// from its plugin's link templates as `SourceItem::link` (from v0.0.9).
    #[serde(default)]
    #[uniffi(default = None)]
    pub link: Option<String>,
}

/// A playlist in the library.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct PlaylistSummary {
    pub id: i64,
    pub name: String,
    pub entry_count: u32,
    pub duration_ms: u64,
    pub updated_at_ms: i64,
    pub artwork_hash: Option<String>,
}

/// One entry of a playlist.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct PlaylistEntry {
    pub entry_id: i64,
    pub position: u32,
    pub row: TrackRow,
}

// ---- library ------------------------------------------------------------------------------------

/// One audio file in the library. Missing tags are `None`; only the title falls back, to the
/// file name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct Track {
    pub id: i64,
    pub path: String,
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    /// The album this track is grouped into; `None` without an album tag.
    pub album_id: Option<i64>,
    pub track_no: Option<u32>,
    pub disc_no: Option<u32>,
    pub year: Option<i32>,
    pub genre: Option<String>,
    pub duration_ms: Option<u64>,
    pub sample_rate: Option<u32>,
    pub channels: Option<u8>,
    pub bit_depth: Option<u8>,
    /// Short lowercase codec name: "mp3", "flac", "aac", "alac", "vorbis", "opus", "pcm", …
    pub codec: Option<String>,
    pub replaygain: ReplayGain,
    pub isrc: Option<String>,
    pub has_embedded_lyrics: bool,
    /// Content hash of the embedded front cover, for `artwork_thumbnail`.
    pub artwork_hash: Option<String>,
    pub file_size: u64,
    pub mtime_ns: i64,
}

/// ReplayGain values from the tags (gains in dB, peaks as linear amplitude).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct ReplayGain {
    pub track_gain_db: Option<f32>,
    pub track_peak: Option<f32>,
    pub album_gain_db: Option<f32>,
    pub album_peak: Option<f32>,
}

/// Tracks grouped by album title and album artist.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct Album {
    pub id: i64,
    pub title: String,
    pub album_artist: Option<String>,
    /// Earliest year among the album's tracks.
    pub year: Option<i32>,
    pub track_count: u32,
    /// Artwork of the first track that has some.
    pub artwork_hash: Option<String>,
}

/// One artist, after splitting multi-artist tags.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct Artist {
    pub id: i64,
    pub name: String,
    pub track_count: u32,
}

/// Sort order for `tracks`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum TrackSort {
    /// Artist, then album, disc, track number and title. Unknown artists last.
    Artist,
    Title,
    /// Album, then disc, track number and title. Unknown albums last.
    Album,
    Year,
    Duration,
    Path,
    /// When the file was first scanned.
    Added,
}

/// Sort order for `albums_sorted`. Unknown artists and years sort last in both directions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum AlbumSort {
    /// Title, then album artist.
    Title,
    /// Album artist (or the primary track artist without one), then year and title.
    Artist,
    /// Earliest year among the album's tracks, then title.
    Year,
    /// When the album's first track was first scanned.
    Added,
}

/// A page of tracks for `tracks`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct TrackQuery {
    #[uniffi(default = 0)]
    pub offset: u32,
    /// Maximum number of tracks returned.
    #[uniffi(default = 100)]
    pub limit: u32,
    pub sort: TrackSort,
    #[uniffi(default = false)]
    pub descending: bool,
    /// Only tracks of this album.
    #[uniffi(default = None)]
    pub album_id: Option<i64>,
    /// Only tracks credited to this artist.
    #[uniffi(default = None)]
    pub artist_id: Option<i64>,
}

/// When each part of the library last changed, as the library revision that change made: what a
/// list reads again after a `LibraryChanged` event, and what it need not. A song played changes
/// `plays` alone, a heart `favorites` alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct LibraryRevisions {
    /// The newest change of any part.
    pub all: u64,
    /// Songs, albums, artists, covers and the folders.
    pub songs: u64,
    /// Playlists and their entries.
    pub playlists: u64,
    pub favorites: u64,
    /// Play and skip counts.
    pub plays: u64,
}

/// Library search results, each list ranked best first.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct SearchResults {
    pub tracks: Vec<Track>,
    pub albums: Vec<Album>,
    pub artists: Vec<Artist>,
}

/// Counts for a status line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct LibraryStats {
    pub roots: u64,
    pub tracks: u64,
    pub albums: u64,
    pub artists: u64,
    /// Distinct cached artwork images.
    pub artwork: u64,
    pub total_duration_ms: u64,
    pub total_bytes: u64,
}

/// Reported while a scan runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ScanProgress {
    /// Audio files visited so far.
    pub files_seen: u64,
    /// Of those, files that were new or changed and had their tags read.
    pub files_changed: u64,
    pub current: String,
}

/// What a scan did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ScanReport {
    pub added: u64,
    pub updated: u64,
    pub removed: u64,
    pub unchanged: u64,
    /// Files (or, for walk errors, roots) that could not be read.
    pub errors: Vec<ScanError>,
}

/// A file a scan could not read, and why (a `(path, message)` pair in `jf-core`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ScanError {
    pub path: String,
    pub message: String,
}

/// Library scan progress.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
#[serde(tag = "type")]
pub enum ScanStatus {
    Progress { progress: ScanProgress },
    Finished { report: ScanReport },
    Failed { message: String },
}

// ---- playback and queue -------------------------------------------------------------------------

/// Transport state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum Status {
    /// Nothing playing (never started, or stopped).
    Stopped,
    Playing,
    Paused,
    /// The queue played to its end.
    Ended,
}

/// A point on the playback timeline that UIs extrapolate from:
/// `position(now) = position_us + (now - anchor_mono_ns) * rate / 1000`, on the clock of
/// `monotonic_now_ns()`. Feed it to a `DisplayClock` rather than computing this by hand.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct PlaybackAnchor {
    /// Changes on every track change and seek; extrapolations across generations are invalid.
    pub track_generation: u64,
    /// Audible position in the current track at `anchor_mono_ns`, in microseconds.
    pub position_us: i64,
    /// When the position was measured, on `monotonic_now_ns()`'s clock.
    pub anchor_mono_ns: u64,
    /// 1.0 while playing, 0.0 while paused, stopped or ended.
    pub rate: f32,
    /// Duration of the current track, when known.
    pub duration_us: Option<i64>,
}

/// The `Playback` slice.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct PlaybackSnapshot {
    pub version: u64,
    pub status: Status,
    /// Time base for progress bars and lyrics.
    pub anchor: PlaybackAnchor,
    pub volume: f32,
    pub eq: EqSettings,
    pub replaygain_mode: ReplayGainMode,
    pub preamp_db: f32,
}

/// One entry in the queue; `uid` is unique for the queue's whole life.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct QueueItem {
    pub uid: u64,
    pub track: TrackRef,
    /// Open in {Service}: a source song's page, from its plugin's link templates as for
    /// `TrackRow.link`. `None` for library songs and files, and when the plugin has no template.
    #[serde(default)]
    #[uniffi(default = None)]
    pub link: Option<String>,
}

/// The `Queue` slice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct QueueSnapshot {
    pub version: u64,
    pub len: u32,
    pub position: Option<u32>,
    pub current: Option<QueueItem>,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    /// The next entries in playback order, at most 50; `queue_window` pages the rest.
    pub up_next: Vec<QueueItem>,
}

/// A track that started playing, for the history list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct HistoryEntry {
    pub track: TrackRef,
    /// Wall-clock time in milliseconds since the Unix epoch.
    pub played_at_ms: i64,
}

/// Facts about an opened track.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct TrackInfo {
    /// Short codec name, for example `flac`, `mp3`, `aac`, `opus`, `vorbis` or `pcm_s16le`.
    pub codec: String,
    /// Sample rate of the source, in Hz.
    pub sample_rate: u32,
    /// Channel count of the source.
    pub channels: u16,
    /// Playable duration, when the container states it.
    pub duration_us: Option<i64>,
    /// Whether joins into and out of this track are sample-exact.
    pub gapless: bool,
    /// Bit rate in bits per second, when known (the file's average for compressed formats).
    pub bitrate: Option<u32>,
    /// Bits per sample of the source (PCM, FLAC, ALAC); none for lossy codecs.
    #[serde(default)]
    pub bits_per_sample: Option<u32>,
}

/// What is playing, with display metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct NowPlaying {
    pub uid: u64,
    pub track: TrackRef,
    /// The audio file, for local tracks.
    pub path: Option<String>,
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub duration_ms: Option<u64>,
    /// A cached file for local tracks, a URL for online ones.
    pub artwork: Option<ArtworkRef>,
    /// Stream format, once the engine has opened the file.
    pub format: Option<TrackInfo>,
    /// Opens the track in its service, for source tracks whose plugin declares links.
    pub link: Option<String>,
    /// `artist` in pieces, each artist's name with the page it opens (ADR-0038 §3): a library
    /// song's artists open the library's artist pages, a source song's primary artist the
    /// source's (when the plugin gave its id); the rest is plain text. Joined, the pieces'
    /// texts are the artist line. Empty without an artist.
    #[uniffi(default = [])]
    #[serde(default)]
    pub artists: Vec<ArtistLink>,
    /// The page `album` opens: `ItemRef::Album` (the library's) or `ItemRef::Source` with
    /// `item_kind: Album` (the source's, when the plugin gave its id). `None` for files.
    #[uniffi(default = None)]
    #[serde(default)]
    pub album_page: Option<ItemRef>,
    /// What is playing, as decoded: codec, sample rate, bit depth, channels, bitrate and the
    /// quality label, once the engine has opened it. The facts of the quality menu's format line.
    #[serde(default)]
    pub quality: Option<AudioFormat>,
    /// The levels the quality menu offers, in its order: `Auto`, then the source's levels best
    /// first. Empty when there is no choice (`quality_note` says why).
    #[serde(default)]
    pub qualities: Vec<StreamingQuality>,
    /// Why `qualities` is empty.
    #[serde(default)]
    pub quality_note: Option<QualityNote>,
    /// The level the stream was asked for (`Auto` resolved); `None` for files.
    #[serde(default)]
    pub quality_level: Option<StreamingQuality>,
}

/// A piece of Now Playing's artist line (ADR-0038 §3): an artist's name and the page it opens
/// (`ItemRef::Artist`, or `ItemRef::Source` with `item_kind: Artist`), or plain text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ArtistLink {
    pub text: String,
    /// The page the name opens; `None` for plain text.
    pub page: Option<ItemRef>,
}

/// Why the quality menu offers no levels; the apps word it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
#[serde(tag = "type")]
pub enum QualityNote {
    /// "Files play as they are." (library songs, files, downloads)
    FilesPlayAsTheyAre,
    /// "Quality is set in {service}." (remote playback, sources that offer no levels)
    SetInService { service: String },
}

// ---- lyrics -------------------------------------------------------------------------------------

/// One lyric document, whatever format it came from. Times are milliseconds from the start of
/// the audio with any source offset already applied.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct LyricDoc {
    /// BCP 47 language of the lyrics when the source declares it.
    pub language: Option<String>,
    /// The best timing precision present in the document.
    pub timing: Timing,
    /// The offset the source declared, already applied to every time.
    pub offset_ms: i32,
    /// Singers and voices referenced by `Line.agent`.
    pub agents: Vec<Agent>,
    /// Lines in display order: sorted by start time when the document is synced.
    pub lines: Vec<Line>,
    /// Translation and romanization tracks, aligned to `Line.id`.
    pub tracks: Vec<AuxTrack>,
    /// Where the document came from.
    pub source: SourceInfo,
    /// Source metadata such as LRC `ti`/`ar`/`al` tags, keys lowercased.
    #[serde(serialize_with = "json_maps::sorted")]
    pub metadata: HashMap<String, String>,
}

/// Timing precision of a document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum Timing {
    /// No times: static text.
    Unsynced,
    /// Each line has a start (and usually an end).
    Line,
    /// At least one line has word (or syllable) times.
    Word,
}

/// A singer or voice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct Agent {
    /// Identifier referenced by `Line.agent` (for example `v1`).
    pub id: String,
    pub name: Option<String>,
    pub kind: AgentKind,
}

/// Kind of agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum AgentKind {
    Person,
    Group,
    Other,
}

/// One lyric line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct Line {
    /// Position of the line in `LyricDoc.lines`; auxiliary tracks are keyed by it.
    pub id: u32,
    /// Start time; `None` only in unsynced documents.
    pub start_ms: Option<u32>,
    /// End time; the last line of a document may have none.
    pub end_ms: Option<u32>,
    /// The singer's agent id, for duets.
    pub agent: Option<String>,
    /// Display text. Empty for instrumental gaps.
    pub text: String,
    /// Word (or syllable) times; empty when the line only has line timing.
    pub words: Vec<Word>,
    /// Background vocals, shown smaller.
    pub background: Vec<Word>,
    /// Writing direction, from the first strong character.
    pub direction: Direction,
}

/// A timed word or syllable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct Word {
    pub start_ms: u32,
    /// Never before `start_ms`; equal to it for zero-length words.
    pub end_ms: u32,
    pub text: String,
    /// True when no space separates this word from the next one (CJK, syllables).
    pub joins_next: bool,
}

/// Writing direction of a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum Direction {
    Ltr,
    Rtl,
    /// No strong character: the shell decides.
    Auto,
}

/// A translation or romanization track, aligned line by line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct AuxTrack {
    pub kind: AuxKind,
    /// BCP 47 language of the track when known.
    pub language: Option<String>,
    /// Lines of the track keyed by `Line.id`. Lines without an entry have no counterpart.
    #[serde(
        serialize_with = "json_maps::sorted",
        deserialize_with = "json_maps::u32_keys"
    )]
    pub lines: HashMap<u32, AuxLine>,
}

/// Kind of auxiliary lyric track.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum AuxKind {
    /// The meaning in another language.
    Translation,
    /// The same words in another script (for example romaji).
    Romanization,
}

/// One line of an auxiliary track.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct AuxLine {
    pub text: String,
    /// Word times when the source provides them.
    pub words: Vec<Word>,
}

/// Where a lyric document came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct SourceInfo {
    pub format: Format,
    /// Free-form origin set by the core (file path, tag name, plugin id).
    pub origin: Option<String>,
}

/// Lyric source formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum Format {
    Lrc,
    EnhancedLrc,
    Ttml,
    WebVtt,
    Plain,
}

/// What a line of synced lyrics is to the views.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum LyricLineKind {
    /// A line with words, or with background vocals alone.
    Words,
    /// An instrumental the lyrics mark, shown as dots ("• • •").
    Dots,
    /// Only the end of the line before it: not shown.
    End,
}

/// Flat lookup arrays for the per-frame lyric cursor and the current line (ported to every shell
/// as `LyricTimeline.cursor`, `nextChange` and `place`). `segment_lines`, `place_lines` and
/// `line_ends` use `u32::MAX` (4294967295) for "no line" and "no end".
///
/// The cursor says what is being sung. The place says where the lyrics stay and which line is
/// bright, in the pauses too: the line just sung stays the current one until the next begins; in
/// a pause of 8 s or more it dims; an instrumental the lyrics mark shows as dots. It changes only
/// at the cursor's own breakpoints, so a view needs no timer for it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct LyricTimeline {
    /// Start of each line, ascending.
    pub line_starts: Vec<u32>,
    /// End of each line; `u32::MAX` when the line never ends.
    pub line_ends: Vec<u32>,
    /// Breakpoints of the active-line step function, strictly ascending.
    pub segment_starts: Vec<u32>,
    /// Active line from the matching breakpoint until the next one, or `u32::MAX` for none.
    pub segment_lines: Vec<u32>,
    /// Words of line `i` are at `word_offsets[i]..word_offsets[i + 1]` in the word arrays.
    pub word_offsets: Vec<u32>,
    /// Word starts, ascending within each line.
    pub word_starts: Vec<u32>,
    /// Word ends, never before the word's start.
    pub word_ends: Vec<u32>,
    /// Whether the word is a long note (ADR-0059): held for 900 ms or more and short enough to
    /// swell letter by letter while it is sung.
    #[serde(default)]
    #[uniffi(default = [])]
    pub word_held: Vec<bool>,
    /// What each line is to the views, by its index.
    #[serde(default)]
    #[uniffi(default = [])]
    pub line_kinds: Vec<LyricLineKind>,
    /// Breakpoints of the places, strictly ascending.
    #[serde(default)]
    #[uniffi(default = [])]
    pub place_starts: Vec<u32>,
    /// The line the lyrics stay at from the matching breakpoint, or `u32::MAX` before the first.
    #[serde(default)]
    #[uniffi(default = [])]
    pub place_lines: Vec<u32>,
    /// Whether that line is the current one, the bright one; false once it has dimmed.
    #[serde(default)]
    #[uniffi(default = [])]
    pub place_current: Vec<bool>,
}

/// Where lyrics came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
#[serde(tag = "type")]
pub enum LyricsSource {
    /// A `.ttml`, `.lrc` or `.vtt` file next to the audio file.
    Sidecar { path: String },
    /// Lyrics stored in the audio file's tags.
    Embedded,
    /// The plugin with this id (its attribution, if any, is in `LyricDoc.source.origin`).
    Plugin { id: String },
    /// Made by AI Lyrics: "Made by AI Lyrics · {engine}".
    Made { plugin: String, engine: String },
}

/// The `Lyrics` slice for the current track.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct LyricsSnapshot {
    pub uid: u64,
    pub doc: Option<LyricDoc>,
    /// Flat arrays for the per-frame cursor lookup.
    pub timeline: Option<LyricTimeline>,
    pub source: Option<LyricsSource>,
    /// The words' times are a guess (`Settings.word_estimate`; ADR-0059): the lyrics have times
    /// for lines only, and Now Playing › Info still says so.
    #[uniffi(default = false)]
    #[serde(default)]
    pub estimated: bool,
}

// ---- theme --------------------------------------------------------------------------------------

/// Light or dark appearance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum Appearance {
    Light,
    Dark,
}

/// One theme colour.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ThemeColor {
    /// The token name, `group.token` (for example `ink.ink-90`).
    pub name: String,
    /// 8-bit sRGB with alpha, packed as `0xRRGGBBAA`.
    pub rgba: u32,
}

/// Every theme colour resolved for one hue and appearance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct Theme {
    /// The theme hue in degrees, 0 to 360.
    pub hue: f32,
    pub appearance: Appearance,
    /// Every colour, sorted by name.
    pub colors: Vec<ThemeColor>,
}

/// The `Theme` slice: Misty colours from the artwork's hue, and baked Now Playing backdrops.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct ThemeSnapshot {
    pub uid: Option<u64>,
    pub hue: f32,
    /// False when the hue is the fallback (no artwork, or artwork too grey).
    pub from_artwork: bool,
    pub light: Theme,
    pub dark: Theme,
    pub backdrop_light: Option<String>,
    pub backdrop_dark: Option<String>,
    /// The Blurred Cover (ADR-0029), baked for every cover: draw it scaled up smoothly when
    /// `Settings::now_playing_background` is `BlurredCover`.
    #[uniffi(default = None)]
    #[serde(default)]
    pub blurred_cover_light: Option<String>,
    #[uniffi(default = None)]
    #[serde(default)]
    pub blurred_cover_dark: Option<String>,
    /// The Fluid backdrop's four colours (ADR-0039), `0xRRGGBBAA`, the base first: from the
    /// artwork, or the field's colours at `hue`.
    #[uniffi(default = [])]
    #[serde(default)]
    pub fluid_light: Vec<u32>,
    #[uniffi(default = [])]
    #[serde(default)]
    pub fluid_dark: Vec<u32>,
}

// ---- remote sessions ----------------------------------------------------------------------------

/// What a remote device is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum RemoteDeviceKind {
    Computer,
    Smartphone,
    Speaker,
    Tv,
    Car,
    Other,
}

/// A device a remote source can play on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct RemoteDevice {
    pub id: String,
    pub name: String,
    pub kind: RemoteDeviceKind,
    /// The device playing (or last playing) for this account.
    pub active: bool,
    /// Its volume, 0–100, when it lets Jellyfesh change it.
    pub volume_percent: Option<u32>,
}

/// The `Remote` slice: the remote session, while Jellyfesh controls a service's own player.
/// Apps show it as Now Playing instead of the engine's track while `source` is set.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct RemoteSnapshot {
    pub version: u64,
    /// The source in control; `None` when there is no remote session.
    pub source: Option<String>,
    /// That source's name, for "Playing on {device} · {source}".
    pub source_name: Option<String>,
    pub status: Status,
    /// The track playing, as the service reports it.
    pub item: Option<SourceItem>,
    /// `item`'s artist line in pieces, as `NowPlaying.artists` (ADR-0038 §3).
    #[uniffi(default = [])]
    #[serde(default)]
    pub artists: Vec<ArtistLink>,
    /// `item`'s album page in the source, as `NowPlaying.album_page`.
    #[uniffi(default = None)]
    #[serde(default)]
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
    /// The quality menu's note while a session runs ("Quality is set in {service}.").
    #[serde(default)]
    pub quality_note: Option<QualityNote>,
}

// ---- snapshot and events ------------------------------------------------------------------------

/// Everything a UI mirrors. Each slice carries its own version.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct Snapshot {
    pub playback: PlaybackSnapshot,
    pub queue: QueueSnapshot,
    pub now_playing: Option<NowPlaying>,
    pub lyrics: Option<LyricsSnapshot>,
    pub theme: Option<ThemeSnapshot>,
    pub library_revision: u64,
    pub scanning: bool,
    pub settings: Settings,
    pub devices: DevicesSnapshot,
    pub sources: SourcesSnapshot,
    pub remote: RemoteSnapshot,
    pub muted: bool,
    pub ai_lyrics: AiLyricsSnapshot,
    pub ai_sorting: AiSortingSnapshot,
    pub look: LookSnapshot,
    pub pro: ProSnapshot,
    pub update: UpdateSnapshot,
    /// The sources' likes and playlists (ADR-0024).
    pub source_library: SourceLibrarySnapshot,
    /// Downloads (ADR-0025).
    pub downloads: DownloadsSnapshot,
    /// Radio (ADR-0035).
    pub radio: RadioSnapshot,
    /// Looks being tried (ADR-0046).
    #[serde(default)]
    pub trial: TrialSnapshot,
}

/// What the core tells the listener. Slices arrive whole whenever their version changes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Enum)]
#[serde(tag = "type")]
#[allow(
    clippy::large_enum_variant,
    reason = "UniFFI enums cannot hold boxes; each event is built once and handed to the listener"
)]
pub enum Event {
    Playback {
        snapshot: PlaybackSnapshot,
    },
    Queue {
        snapshot: QueueSnapshot,
    },
    NowPlaying {
        snapshot: Option<NowPlaying>,
    },
    Lyrics {
        snapshot: LyricsSnapshot,
    },
    Theme {
        snapshot: ThemeSnapshot,
    },
    Scan {
        status: ScanStatus,
    },
    /// The catalogue, a playlist, a favourite or a play count changed: lists query again.
    /// `revision` only grows.
    LibraryChanged {
        revision: u64,
    },
    /// `CreatePlaylist` or `ImportPlaylist` (the command `send` returned `request` for) made
    /// playlist `id`.
    PlaylistCreated {
        request: u64,
        id: i64,
    },
    Settings {
        snapshot: Settings,
    },
    Devices {
        snapshot: DevicesSnapshot,
    },
    Sources {
        snapshot: SourcesSnapshot,
    },
    /// The remote session changed.
    Remote {
        snapshot: RemoteSnapshot,
    },
    Auth {
        update: AuthUpdate,
    },
    SearchResults {
        update: SearchUpdate,
    },
    BrowsePage {
        update: BrowseUpdate,
    },
    /// A source is buffering the current track (rate-0 anchors meanwhile).
    Buffering {
        uid: u64,
        buffering: bool,
    },
    /// The command with this id (as returned by `send`) failed.
    CommandFailed {
        id: u64,
        error: String,
    },
    /// A problem not tied to a command (an unreadable file during playback).
    Error {
        message: String,
    },
    AiLyrics {
        snapshot: AiLyricsSnapshot,
    },
    /// The `AiSorting` slice changed (ADR-0030).
    AiSorting {
        snapshot: AiSortingSnapshot,
    },
    Look {
        snapshot: LookSnapshot,
    },
    Pro {
        snapshot: ProSnapshot,
    },
    Update {
        snapshot: UpdateSnapshot,
    },
    /// A Discover page (`Command::Discover`).
    Discover {
        page: DiscoverPage,
    },
    /// An item's details (`Command::Details`).
    Details {
        page: DetailsPage,
    },
    /// A page of comments (`Command::Comments`).
    Comments {
        page: CommentsPage,
    },
    /// A source picture asked for with `source_artwork` is cached (`path`), or cannot be had.
    Artwork {
        ready: ArtworkReady,
    },
    /// More of one kind of a source's search results (`Command::SearchMore`).
    SearchPage {
        page: SearchPage,
    },
    /// The `SourceLibrary` slice changed.
    SourceLibrary {
        snapshot: SourceLibrarySnapshot,
    },
    /// More of a source's list (`Command::SourceLibraryMore`).
    SourceLibraryPage {
        page: SourceLibraryPage,
    },
    /// The `Downloads` slice changed.
    Downloads {
        snapshot: DownloadsSnapshot,
    },
    /// How a CSV import goes, and how it ended (`Command::ImportPlaylist`).
    PlaylistImport {
        update: PlaylistImportUpdate,
    },
    /// The `ForYou` slice changed.
    ForYou {
        snapshot: ForYouSnapshot,
    },
    /// The `Radio` slice changed (ADR-0035).
    Radio {
        snapshot: RadioSnapshot,
    },
    /// A page's Refresh ended (`request`: its `Command::Refresh`); `error` is the first part that
    /// failed (ADR-0044).
    Refreshed {
        request: u64,
        error: Option<String>,
    },
    /// How gathering a source's list for a Shuffle goes (ADR-0044).
    CollectionLoading {
        update: CollectionLoadingUpdate,
    },
    /// The `Trial` slice changed (ADR-0046).
    Trial {
        snapshot: TrialSnapshot,
    },
}

// ---- v0.1.1: trying looks (ADR-0046) --------------------------------------------------------------

/// What a trial changes, in the pages' order: a look of Settings › Appearance, or the appearance
/// plugin's settings (`Plugin`, Customize's page).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum TrialChange {
    /// `Settings.appearance`.
    Theme,
    /// `Settings.hue_source`.
    Accent,
    /// `Settings.transparency`.
    Transparency,
    /// `Settings.glass_style` (other than Standard: Pro).
    GlassStyle,
    /// `Settings.panel_material`.
    PanelMaterial,
    /// `Settings.now_playing_background` (Fluid: Pro).
    Backdrop,
    /// `Settings.fluid_motion` (Pro with Fluid).
    FluidMotion,
    /// `Settings.lyrics_scale`.
    LyricsSize,
    /// `Settings.lyrics_align`.
    LyricsAlign,
    /// `Settings.show_translation`.
    Translation,
    /// `Settings.show_romanization`.
    Romanization,
    /// `Settings.show_lyrics_bar`.
    LyricsBar,
    /// `Settings.lyrics_gradual`.
    LyricsGradual,
    /// `Settings.lyrics_font`.
    LyricsFont,
    /// `Settings.lyrics_weight` (Pro when one is chosen).
    LyricsWeight,
    /// `Settings.lyrics_colour` (Pro when one is chosen).
    LyricsColour,
    /// `Settings.word_by_word`, `word_rise`, `word_grow` and `word_estimate`.
    WordByWord,
    /// `Settings.navigation`.
    Navigation,
    /// `Settings.home_layout`.
    HomeLayout,
    /// The appearance plugin's settings (Customize: Pro).
    Plugin,
}

/// The `Trial` slice (ADR-0046): looks tried on the whole app from Settings › Appearance or
/// Customize's page, not saved until Keep. While `active` the page shows a bar with Undo and Keep,
/// and its controls show the tried values (the `Settings` slice; `plugin_settings_json` for the
/// plugin's form). Never saved: quitting or a crash leaves the saved look.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct TrialSnapshot {
    pub version: u64,
    /// A trial is on.
    pub active: bool,
    /// What it changes, in the pages' order.
    pub changes: Vec<TrialChange>,
    /// The appearance plugin whose settings it tries.
    pub plugin: Option<String>,
    /// Those settings (JSON, defaults filled in): the plugin's form shows them in place of
    /// `PluginSummary.settings_json` while they are tried.
    pub plugin_settings_json: Option<String>,
    /// It tries a Pro look while Pro is off: Keep opens the Pro sheet.
    pub needs_pro: bool,
    /// Keep was chosen and waits for Pro: the core keeps the trial once Pro is active.
    pub keeping: bool,
}

// ---- v0.1.1: whole lists (ADR-0044) ---------------------------------------------------------------

/// How a source's long list loads. A Shuffle gathers every page first: sent while more pages are
/// to come, and once more when the list is in or loading it stopped (`done`). Any other list says
/// so only once its source keeps it waiting (`notice`, ADR-0053), and from then on as a Shuffle
/// does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct CollectionLoadingUpdate {
    /// The command that loads the list (`PlayCollection`, `EnqueueCollection`…), as
    /// `CancelCollectionLoading` takes it.
    pub request: u64,
    /// Songs loaded so far.
    pub loaded: u32,
    /// How many items the list has, when the source says.
    pub total: Option<u32>,
    /// The most songs of the list that are loaded (5,000 for a Shuffle).
    pub limit: u32,
    /// The list is in, or loading it stopped.
    pub done: bool,
    /// The list has more than `limit` songs: its first `limit` are shuffled.
    pub capped: bool,
    /// Why the list is not whole yet (v0.1.2, ADR-0053). While `done` is false: what it waits
    /// for; Jellyfesh asks again by itself. With `done`: why it ended early; the songs loaded are
    /// in the queue, and after `Busy` and `Unreachable` Jellyfesh asks for the rest with the next
    /// song. Load the Rest is a `Refresh` (of any page). Show it where the loading is shown, never
    /// as an alert (docs/busy-sources.md).
    #[uniffi(default = None)]
    #[serde(default)]
    pub notice: Option<ListNotice>,
}

/// Why a source's list is not whole yet (v0.1.2, ADR-0053); the apps word it. `service` is the
/// source's display name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
#[serde(tag = "type")]
pub enum ListNotice {
    /// "{Service} is busy.": it says that it is asked too often.
    Busy { service: String },
    /// "{Service} can't be reached."
    Unreachable { service: String },
    /// Something that waiting does not mend: "{Service}: {error}".
    Failed { service: String, error: String },
}

// ---- v0.0.10: CSV playlists and For You (ADR-0031) ----------------------------------------------

/// A song a CSV import did not find, as the file names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct MissingSong {
    pub title: String,
    pub artist: Option<String>,
}

/// How a CSV import goes. While `searching`: "Finding Songs… {done} of {total}" with Cancel
/// (`Command::CancelPlaylistImport`). Once `finished`: "{found} of {total} songs found", the songs
/// in `missing`, and Done.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct PlaylistImportUpdate {
    /// The id `send` returned for the `ImportPlaylist` command.
    pub request: u64,
    /// The new playlist's name: the file's.
    pub name: String,
    pub total: u32,
    pub done: u32,
    pub found: u32,
    pub searching: bool,
    pub finished: bool,
    /// The playlist made, once finished; `None` when no song was found.
    pub playlist: Option<i64>,
    /// Once finished: the songs not found, in the file's order.
    pub missing: Vec<MissingSong>,
}

/// A source's shelf on For You: its recommendations (at most 20), titled with its name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct ForYouSource {
    pub plugin: String,
    pub name: String,
    /// Attribution its views must show, if any.
    pub attribution: Option<String>,
    pub items: Vec<SourceItem>,
    /// When they were loaded, ms since the Unix epoch ("Updated {time} ago").
    pub refreshed_at_ms: Option<i64>,
    /// Being loaded (with no items: a placeholder shelf).
    pub loading: bool,
    /// Why the last load failed, with Try Again (`Command::RefreshForYou { plugin }`).
    pub error: Option<String>,
}

/// A "Because You Played {artist}" shelf.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct BecauseYouPlayed {
    pub artist: String,
    pub items: Vec<SourceItem>,
}

/// The `ForYou` slice: each ready source's recommendations, then Because You Played shelves.
/// No items anywhere and nothing loading: "Nothing for You Yet".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct ForYouSnapshot {
    pub version: u64,
    pub sources: Vec<ForYouSource>,
    pub because: Vec<BecauseYouPlayed>,
    /// Being made (with no shelves: two placeholder shelves).
    pub because_loading: bool,
    pub because_refreshed_at_ms: Option<i64>,
}

// ---- v0.1.0: Radio (ADR-0035) ----------------------------------------------------------------------

/// The `Radio` slice: songs like the person's liked songs, from the library and the sources, a
/// few queued at a time, until something else plays or Stop Radio.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct RadioSnapshot {
    pub version: u64,
    /// Radio is on: the player and the queue say "Playing from Radio" and offer Stop Radio.
    pub on: bool,
    /// The liked songs Radio starts from (the library's favourites and the liked songs of the
    /// signed-in sources whose terms let them play beside others'). With none, Radio shows "Like a
    /// few songs, then start Radio." instead of its button.
    pub seeds: u32,
    /// Radio is finding the next songs (asking the sources).
    pub finding: bool,
}

// ---- v0.0.8: source libraries and downloads -----------------------------------------------------

/// One of a source's lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum SourceLibraryPart {
    LikedSongs,
    LikedAlbums,
    LikedArtists,
    Playlists,
}

/// An entry of a source's list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct SourceLibraryEntry {
    pub item: SourceItem,
    /// Playlists: the person's own (or collaborative), not followed.
    pub owned: bool,
    /// Playlists: the source lists its songs here; when false its page says "{Service} lists this
    /// playlist's songs only in {Service}." and Play starts it by context. True for likes.
    pub songs_listed: bool,
}

/// One list of a source: the first page (at most 100), kept on disk with its age.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct SourceLibraryList {
    pub part: SourceLibraryPart,
    pub entries: Vec<SourceLibraryEntry>,
    pub total: Option<u32>,
    /// `SourceLibraryMore { plugin, part, cursor: next }` loads more.
    pub next: Option<String>,
    /// When it was last loaded, ms since the Unix epoch ("Updated 5 minutes ago").
    pub refreshed_at_ms: Option<i64>,
    pub loading: bool,
    pub error: Option<String>,
}

/// A source's likes and playlists; lists it does not keep are left out.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct SourceLibrary {
    pub plugin: String,
    pub name: String,
    /// Attribution its views must show, if any.
    pub attribution: Option<String>,
    /// Liked Songs, Liked Albums, Liked Artists, Playlists, in that order.
    pub lists: Vec<SourceLibraryList>,
}

/// The `SourceLibrary` slice: every enabled, signed-in source with the `library` capability.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct SourceLibrarySnapshot {
    pub version: u64,
    pub sources: Vec<SourceLibrary>,
}

/// More of a source's list (`Command::SourceLibraryMore`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct SourceLibraryPage {
    /// The id `send` returned for the `SourceLibraryMore` command.
    pub request: u64,
    pub plugin: String,
    pub part: SourceLibraryPart,
    pub entries: Vec<SourceLibraryEntry>,
    pub next: Option<String>,
    pub error: Option<String>,
}

/// Why downloads wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum DownloadsPaused {
    /// No network.
    Offline,
    /// Metered network with Wi-Fi Only on ("Waiting for Wi-Fi").
    Metered,
}

/// Why a download failed; the apps word it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
#[serde(tag = "type")]
pub enum DownloadError {
    /// "Your {service} server doesn't allow downloads for this account."
    NotAllowed {
        service: String,
    },
    /// The source offers no downloads.
    NotOffered {
        service: String,
    },
    /// The connection failed after the retries.
    Network {
        message: String,
    },
    /// The file could not be written.
    Storage {
        message: String,
    },
    Other {
        message: String,
    },
    /// A community source sent only a preview: "{service} only lets your account play a preview
    /// of this song."
    Preview {
        service: String,
    },
    /// A community source sent a protected (encrypted) file, which Jellyfesh never decrypts.
    Protected {
        service: String,
    },
}

/// Where a download is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
#[serde(tag = "type")]
pub enum DownloadState {
    /// Waiting for its turn, or for the network (`DownloadsSnapshot.paused`).
    Queued,
    Downloading,
    Done,
    /// Try Again sends `RetryDownload`.
    Failed {
        error: DownloadError,
    },
}

/// One download.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct DownloadItem {
    pub id: u64,
    pub track: SourceTrack,
    /// The source it came from, by name (ADR-0029).
    #[uniffi(default = "")]
    #[serde(default)]
    pub source: String,
    pub state: DownloadState,
    pub bytes_done: u64,
    pub bytes_total: Option<u64>,
    /// The file, once finished.
    pub path: Option<String>,
    /// Its library track, once finished.
    pub library_id: Option<i64>,
    /// The server's original rather than a conversion.
    pub original: bool,
}

/// The `Downloads` slice.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct DownloadsSnapshot {
    pub version: u64,
    /// Where downloads go: the person's folder, or the default one.
    pub folder: String,
    /// In progress (queue order), then finished by album.
    pub items: Vec<DownloadItem>,
    /// Space the finished downloads take, in bytes.
    pub bytes_used: u64,
    pub paused: Option<DownloadsPaused>,
}

// ---- AI Lyrics (ADR-0019) -----------------------------------------------------------------------

/// Where AI Lyrics recognises the words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum AiLyricsMode {
    /// Whisper in the app; nothing leaves the device.
    OnDevice,
    /// The person's own provider, with their API key, after consent.
    Online,
}

/// What making lyrics would do now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct AiLyricsPlan {
    pub mode: AiLyricsMode,
    /// The engine, in the plugin's words: "Whisper Base on this device".
    pub engine: String,
    /// The origin the online mode sends audio to.
    pub upload_to: Option<String>,
    /// Lyrics are made for each song that starts playing without synced lyrics.
    pub automatic: bool,
}

/// What must happen before lyrics can be made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
#[serde(tag = "type")]
pub enum AiLyricsNeed {
    /// Ready: `MakeLyrics` works.
    Nothing,
    /// Jellyfesh Pro is inactive: show the Pro sheet.
    Pro,
    /// The online mode needs the person's API key: open AI Lyrics settings.
    SignIn,
    /// Ask "Send This Song to {origin}?" and answer with `AllowAudioUpload`.
    Consent { origin: String },
    /// Download this model first.
    Model { id: String, name: String, bytes: u64 },
    /// Making lyrics cannot work as set up.
    Unavailable { reason: String },
}

/// Where a lyrics job is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Enum)]
#[serde(tag = "type")]
pub enum LyricsJobStage {
    Waiting,
    ReadingAudio,
    Sending {
        origin: String,
    },
    /// `fraction` 0–1.
    Recognising {
        fraction: f32,
    },
    TimingWords,
    Done,
    Failed {
        message: String,
    },
    Cancelled,
}

/// A lyrics job.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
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
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Enum)]
#[serde(tag = "type")]
pub enum SpeechModelStatus {
    NotDownloaded,
    /// `fraction` 0–1.
    Downloading {
        fraction: f32,
    },
    Ready,
    Failed {
        message: String,
    },
}

/// What an on-device model is good at: the apps have a line for each (docs/models.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum ModelNote {
    Quickest,
    Quick,
    QuickEnglish,
    Light,
    Balanced,
    Exact,
    ExactQuick,
    ExactFull,
    MostExactLight,
    MostExact,
    Texts,
}

/// An on-device speech model: a row of On-Device Models (docs/models.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct SpeechModelState {
    pub id: String,
    /// The same in every language.
    pub name: String,
    /// What is downloaded.
    pub bytes: u64,
    pub state: SpeechModelStatus,
    /// What an interrupted download left: the next one goes on from there, and `DeleteSpeechModel`
    /// removes it.
    #[uniffi(default = 0)]
    #[serde(default)]
    pub kept_bytes: u64,
    /// What it is good at: the line under its name.
    #[uniffi(default = None)]
    #[serde(default)]
    pub note: Option<ModelNote>,
    /// The memory it takes while it works, at its most.
    #[uniffi(default = 0)]
    #[serde(default)]
    pub memory_bytes: u64,
    /// How many languages it understands.
    #[uniffi(default = 0)]
    #[serde(default)]
    pub languages: u32,
    /// The language it understands, a BCP 47 tag, when it is one alone.
    #[uniffi(default = None)]
    #[serde(default)]
    pub language: Option<String>,
    /// The one that suits this computer or phone best ("Recommended for this device").
    #[uniffi(default = false)]
    #[serde(default)]
    pub recommended: bool,
    /// Lyrics are made with it: the round mark. One of them has it, here or not.
    #[uniffi(default = false)]
    #[serde(default)]
    pub in_use: bool,
    /// Chosen, and used as soon as its download is done.
    #[uniffi(default = false)]
    #[serde(default)]
    pub next: bool,
}

/// An origin the person allowed a plugin to send audio to.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Record)]
pub struct AudioConsent {
    pub plugin: String,
    pub origin: String,
}

/// The `AiLyrics` slice.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct AiLyricsSnapshot {
    pub version: u64,
    /// Offer Create Synced Lyrics (Pro may still be needed: see `need`).
    pub available: bool,
    pub plugin: Option<String>,
    pub plan: Option<AiLyricsPlan>,
    pub need: AiLyricsNeed,
    pub jobs: Vec<LyricsJob>,
    pub models: Vec<SpeechModelState>,
    pub consents: Vec<AudioConsent>,
}

// ---- AI Sorting (ADR-0030) ---------------------------------------------------------------------

/// What songs are grouped by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum GroupBy {
    Language,
    Singer,
    Style,
    Mood,
}

/// What decided a song's group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum GroupBasis {
    /// The file's tags.
    Tag,
    /// What the song's source states.
    Source,
    Lyrics,
    Title,
    /// A guess of the text model: show it as a guess.
    Model,
    /// The same singer's other songs.
    Artist,
    /// The song's artist (Singer).
    Metadata,
}

/// One song of a group.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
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
/// singer (empty: Unknown Singer); `name` for singers and tags as written.
/// For any grouping, `not-sorted` (last): songs whose source keeps them out
/// of AI, `name` the sources' names (Not Sorted, "{name} doesn't allow its
/// songs to be used with AI.").
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct SongGroup {
    pub key: String,
    pub name: Option<String>,
    pub songs: Vec<GroupedSong>,
}

/// Where a grouping is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Enum)]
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
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct Grouping {
    pub id: u64,
    pub collection: Collection,
    pub by: GroupBy,
    pub state: GroupingState,
    /// Offer Sort Playlist.
    pub can_sort_playlist: bool,
    /// Offer Make a Playlist for Each Group.
    pub can_make_playlists: bool,
    /// Largest first, the special groups last.
    pub groups: Vec<SongGroup>,
}

/// What grouping by one facet needs first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
#[serde(tag = "type")]
pub enum AiSortingNeed {
    Nothing,
    /// Jellyfesh Pro is inactive: show the Pro sheet.
    Pro,
    /// Download this text model first (`DownloadTextModel`).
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct AiSortingFacet {
    pub by: GroupBy,
    pub need: AiSortingNeed,
}

/// Where a text model is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Enum)]
#[serde(tag = "type")]
pub enum TextModelStatus {
    NotDownloaded,
    Downloading { fraction: f32 },
    Ready,
    Failed { message: String },
}

/// A text model ("Granite Multilingual · 70 MB"): a row of On-Device Models, as
/// `SpeechModelState`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct TextModelState {
    pub id: String,
    pub name: String,
    pub bytes: u64,
    pub state: TextModelStatus,
    #[uniffi(default = 0)]
    #[serde(default)]
    pub kept_bytes: u64,
    #[uniffi(default = None)]
    #[serde(default)]
    pub note: Option<ModelNote>,
    #[uniffi(default = 0)]
    #[serde(default)]
    pub memory_bytes: u64,
    #[uniffi(default = 0)]
    #[serde(default)]
    pub languages: u32,
    #[uniffi(default = None)]
    #[serde(default)]
    pub language: Option<String>,
    #[uniffi(default = false)]
    #[serde(default)]
    pub recommended: bool,
    /// Songs are sorted with it.
    #[uniffi(default = false)]
    #[serde(default)]
    pub in_use: bool,
    #[uniffi(default = false)]
    #[serde(default)]
    pub next: bool,
}

/// The name the app worded for one group's playlist.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Record)]
pub struct GroupName {
    pub group: String,
    pub name: String,
}

/// The `AiSorting` slice.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct AiSortingSnapshot {
    pub version: u64,
    /// Offer Sort… (Pro may still be needed: see `facets`).
    pub available: bool,
    pub plugin: Option<String>,
    /// "Granite Multilingual on this device".
    pub engine: Option<String>,
    /// Language, Singer, Style and Mood, each with what it needs.
    pub facets: Vec<AiSortingFacet>,
    pub models: Vec<TextModelState>,
    pub grouping: Option<Grouping>,
}

// ---- the look (ADR-0020) ------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum Typeface {
    System,
    Rounded,
    Serif,
    Mono,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum Density {
    Compact,
    Standard,
    Roomy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum LyricsWeight {
    Regular,
    Medium,
    Semibold,
    Bold,
    Heavy,
}

/// The colour of the sung part of lyrics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
#[serde(tag = "type")]
pub enum LyricsHighlight {
    Artwork,
    Accent,
    /// `0xRRGGBB`.
    Custom {
        rgb: u32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum HomeSection {
    Summary,
    RecentlyAdded,
    RecentlyPlayed,
    MostPlayed,
    Favourites,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum NowPlayingLayout {
    Stage,
    Artwork,
    Lyrics,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum MiniPlayerStyle {
    Bar,
    Compact,
    Floating,
}

/// The `Look` slice: every value resolved (ADR-0020 §2). Lyrics have no glow (ADR-0038 §1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct LookSnapshot {
    pub version: u64,
    pub corner_scale: f32,
    pub glass: f32,
    pub aurora: f32,
    pub typeface: Typeface,
    pub text_scale: f32,
    pub density: Density,
    pub lyrics_weight: LyricsWeight,
    pub lyrics_highlight: LyricsHighlight,
    pub sidebar: Vec<Place>,
    pub home: Vec<HomeSection>,
    pub now_playing: NowPlayingLayout,
    pub mini_player: MiniPlayerStyle,
    /// An appearance plugin sets the look; false: every value it gives is the Luminous default.
    pub customized: bool,
    pub plugin: Option<String>,
    /// The font for the whole interface: a family the appearance plugin's font setting names
    /// (Customize's Typeface; ADR-0039), or none for `typeface`. Fall back to the system font
    /// where it is missing.
    #[uniffi(default = None)]
    #[serde(default)]
    pub font_family: Option<String>,
    /// The glass style to draw: `Settings.glass_style` while Pro is active, else Standard.
    #[serde(default)]
    pub glass_style: GlassStyle,
    /// How that style draws the grades.
    #[serde(default = "standard_recipe")]
    pub glass_recipe: GlassRecipe,
    /// The Now Playing backdrop to draw: `Settings.now_playing_background`, with Fluid read as
    /// Artwork while Pro is off.
    #[serde(default)]
    pub backdrop: NowPlayingBackground,
    /// While `backdrop` is Fluid: how its glows move.
    #[uniffi(default = None)]
    #[serde(default)]
    pub fluid: Option<FluidSpec>,
    /// Now Playing's artwork as a turning record (ADR-0038 §4): `Settings.vinyl` while Pro is
    /// active, false without Pro (the vinyl button then opens the Pro sheet). Needs no appearance
    /// plugin, so it may be true while `customized` is false.
    #[uniffi(default = false)]
    #[serde(default)]
    pub vinyl: bool,
    /// The mini player's window (ADR-0049): `Settings.mini_player`'s layout, shape and size with
    /// this look's corners and text size. Needs no appearance plugin; it hides at the screen's
    /// edge only while Pro is active.
    #[serde(default = "default_mini_window")]
    pub mini_window: MiniWindow,
    /// The app's shortcut keys on this platform (ADR-0052): every command it has, in the order to
    /// list them, with the keys it has now. Always filled (Customize's Shortcut Keys change them
    /// while Pro is active), and empty on phones.
    #[uniffi(default = [])]
    #[serde(default)]
    pub shortcuts: Vec<Shortcut>,
    /// The lyrics' typeface (ADR-0059): what `Settings.lyrics_font` names, else the interface's.
    /// For everyone, Pro or not.
    #[serde(default = "system_typeface")]
    pub lyrics_typeface: Typeface,
    /// The lyrics' font family, the same way; none draws `lyrics_typeface`.
    #[uniffi(default = None)]
    #[serde(default)]
    pub lyrics_font_family: Option<String>,
}

fn system_typeface() -> Typeface {
    Typeface::System
}

fn standard_recipe() -> GlassRecipe {
    jf_core::glass_recipe(jf_core::GlassStyle::Standard).into()
}

fn default_mini_window() -> MiniWindow {
    jf_core::LookSnapshot::defaults(0).mini_window.into()
}

// ---- v0.1.2: shortcut keys (ADR-0052) -------------------------------------------------------------

/// Something a key can do, in the order lists and settings show them. The app does it and names it
/// in its own words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum ShortcutCommand {
    PlayPause,
    Stop,
    Next,
    Previous,
    /// 5 seconds on.
    SkipForward,
    /// 5 seconds back.
    SkipBack,
    VolumeUp,
    VolumeDown,
    Mute,
    Shuffle,
    /// The next repeat mode.
    Repeat,
    /// The heart of the song playing: add it to Favourites, or take it out.
    Like,
    /// Show Now Playing, or hide it.
    NowPlaying,
    /// Now Playing's lyrics.
    Lyrics,
    /// Now Playing's queue (Up Next).
    Queue,
    /// Show Translations.
    Translations,
    DesktopLyrics,
    MiniPlayer,
    /// Refresh the page shown.
    Refresh,
    Home,
    ForYou,
    Albums,
    Artists,
    Songs,
    Playlists,
    Favourites,
    Downloads,
    Search,
    Sources,
    Settings,
    Back,
}

/// Where a command belongs in a list of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum ShortcutGroup {
    Playback,
    View,
    Go,
}

/// A key, with the modifiers held, as the app shows it and makes its own accelerators of it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Record)]
pub struct ShortcutChord {
    /// The text that is stored (`Ctrl+Shift+K`), the same on every platform.
    pub text: String,
    /// The key caps to show, in order (`⇧` `⌘` `K`, or `Ctrl` `Shift` `K`). Only `Space` is a word
    /// to translate.
    pub caps: Vec<String>,
    pub ctrl: bool,
    /// ⌘ on a Mac.
    pub cmd: bool,
    /// ⌥ on a Mac.
    pub alt: bool,
    pub shift: bool,
    /// The key without its modifiers: the character it types (a capital letter, `,`), or its name
    /// (`Space`, `Left`, `F5`).
    pub key: String,
    /// The app acts on it while a text field has the focus too.
    pub while_typing: bool,
}

/// A command and the keys it has now.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Record)]
pub struct Shortcut {
    pub command: ShortcutCommand,
    pub group: ShortcutGroup,
    /// The keys, the one to show first; empty when it has none. No key is in two commands.
    pub chords: Vec<ShortcutChord>,
    /// They are not the platform's own.
    pub changed: bool,
}

/// A key press as the app reports it (`shortcut_for`, `ShortcutChoice.Press`): what the key is, not
/// what it means. `docs/shortcut-keys.md` says how to read one in each toolkit.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Record)]
#[serde(default)]
pub struct PressedKey {
    #[uniffi(default = false)]
    pub ctrl: bool,
    /// ⌘, or the Windows or Super key.
    #[uniffi(default = false)]
    pub cmd: bool,
    /// ⌥ on a Mac.
    #[uniffi(default = false)]
    pub alt: bool,
    #[uniffi(default = false)]
    pub shift: bool,
    /// The key: the character it types on the person's layout without any modifier (`k`, `ö`,
    /// `,`), or its name (`Space`, `Left`, `F5`, `Escape`; also a modifier's, `Shift`).
    #[uniffi(default = "")]
    pub key: String,
    /// The character it types with Shift, or empty when the app cannot tell.
    #[uniffi(default = "")]
    pub shifted: String,
    /// The character it types on a layout with Latin letters, or empty.
    #[uniffi(default = "")]
    pub latin: String,
}

/// A shortcut setting's row in a plugin's settings form (`plugin_shortcuts`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Record)]
pub struct ShortcutRow {
    /// The setting's name in the plugin's schema.
    pub setting: String,
    /// Its command, with the keys it has with the form's settings.
    pub shortcut: Shortcut,
}

/// What the person does with a command's key in that form (`choose_shortcut`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
#[serde(tag = "type")]
pub enum ShortcutChoice {
    /// They pressed a key while its recorder listens. Every press goes to the core, Esc and
    /// Backspace too.
    Press { key: PressedKey },
    /// No key.
    NoKey,
    /// The platform's keys again.
    Reset,
}

/// A setting to change: its name in the plugin's schema and its new value.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Record)]
pub struct ShortcutChange {
    pub setting: String,
    pub value: String,
}

/// What comes of a `ShortcutChoice`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
#[serde(tag = "type")]
pub enum ShortcutAnswer {
    /// Only modifier keys are down: go on listening.
    Waiting,
    /// Esc: stop listening and change nothing.
    Cancelled,
    /// Fine: stop listening and make these changes (none when it was so already).
    Done { changes: Vec<ShortcutChange> },
    /// Another command has the key: stop listening and offer Replace, which makes these changes.
    InUse {
        chord: ShortcutChord,
        by: ShortcutCommand,
        changes: Vec<ShortcutChange>,
    },
    /// The command cannot have the key: say why and go on listening. No chord for an unknown key.
    Refused {
        chord: Option<ShortcutChord>,
        reason: ShortcutRefusal,
    },
}

/// Why a command cannot have a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum ShortcutRefusal {
    /// Not a key that can be told from others.
    UnknownKey,
    /// Text fields copy, paste, select, undo or delete with it.
    TextEditing,
    /// It moves around in the app: Tab, Enter, Esc, the arrows and the page keys alone.
    Navigation,
    /// The system uses it: ⌘Q, Alt+F4, screenshots.
    System,
    /// The browser uses it (Jellyfesh Web only).
    Browser,
    /// The app has it for something that keeps its key.
    App,
}

// ---- Jellyfesh Pro (ADR-0021, ADR-0032) -------------------------------------------------------

/// Where Pro comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
#[serde(tag = "type")]
pub enum ProSource {
    None,
    /// "Pro features are free in this preview build."
    Preview,
    /// "Jellyfesh Pro · Purchased".
    Store {
        store: Store,
    },
    /// A code (`ProSnapshot.code` has its status).
    Code {
        /// The code's last group ("ABCDE").
        suffix: String,
    },
    /// The account this device is signed in to (`ProSnapshot.account` has its status).
    Account {
        name: String,
    },
}

/// What the apps show about the code kept on this device (ADR-0032 §5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum CodeState {
    /// "Pro is on · code …-{suffix} · checked today" (or "checked {date}").
    On,
    /// "Checking your code…".
    Checking,
    /// "Couldn't check your code; Pro stays on until {date}." (`until_ms`).
    Unchecked,
    /// Pro is paused, saying why (`problem`), or until this device signs in (`ProSignIn.needed`).
    Paused,
    /// "This code was removed, so Pro is off."
    Removed,
    /// "This code expired on {date}, so Pro is off." (`expires_ms`, ADR-0043 §4).
    Expired,
    /// "This device was signed out of this code, so Pro is off." (ADR-0043 §3).
    SignedOut,
}

/// Why a check of the code could not answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum CodeProblem {
    /// "Pro is paused: connect to the internet so Jellyfesh can check your code."
    Offline,
    /// "Pro is paused: Jellyfesh couldn't get the code list. Try again later."
    Unavailable,
    /// "Pro is paused: the code list couldn't be verified. Update Jellyfesh, then try again."
    Invalid,
}

/// The code kept on this device, and what its checks said.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ProCodeStatus {
    /// The code's last group: "code …-ABCDE".
    pub suffix: String,
    pub state: CodeState,
    /// The last successful check, ms since the Unix epoch.
    pub checked_at_ms: i64,
    /// While Unchecked (or Checking after it): when Pro pauses.
    pub until_ms: Option<i64>,
    /// While Unchecked or Paused (or Checking after them): why.
    pub problem: Option<CodeProblem>,
    /// The controller's switch: codes are checked at every launch.
    pub check_at_launch: bool,
    /// When the code stops working, if it has an expiry: "This code works until {date}."
    #[uniffi(default = None)]
    #[serde(default)]
    pub expires_ms: Option<i64>,
    /// This device is signed in with the Pro server: "… · signed in on this device · …".
    #[uniffi(default = false)]
    #[serde(default)]
    pub signed_in: bool,
}

/// Why Enter Code refused a code (the apps word them).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum CodeError {
    Malformed,
    NotListed,
    Offline,
    Unavailable,
    Invalid,
    /// The code is signed in on as many devices as it allows (`ProSnapshot.devices_in_use`).
    Limit,
    /// The code's expiry has passed.
    Expired,
    /// This device is signed in to an account whose Pro works, and the code belongs to another
    /// account (ADR-0057).
    Taken,
}

/// The offer to sign this device in with the Jellyfesh Pro server (ADR-0054): there is one, and
/// this device isn't signed in with it. Nothing is sent to it before `Command::SignInDevice`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ProSignIn {
    /// When Pro pauses unless this device signs in, ms since the Unix epoch.
    pub until_ms: i64,
    /// Pro is paused until this device signs in: "Pro is paused: sign in this device to use your
    /// code."
    pub needed: bool,
    /// The person hasn't seen the offer: show it now, by itself, until Sign In This Device or Not
    /// Now (`Command::PutOffSignIn`).
    pub prompt: bool,
    /// The sign-in is running: Sign In This Device reads "Signing In…".
    pub signing_in: bool,
    /// Why the last try didn't sign this device in, worded as Enter Code's.
    pub error: Option<CodeError>,
    /// With `error` `Limit`: how many devices the code is signed in on.
    pub devices_in_use: Option<u32>,
    /// The code isn't in the keystore any more: open Enter Code, which signs this device in.
    pub code_needed: bool,
}

/// The `Pro` slice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ProSnapshot {
    pub version: u64,
    pub active: bool,
    pub source: ProSource,
    pub preview: bool,
    /// The stores this build can sell Pro in.
    pub stores: Vec<Store>,
    /// Codes work in this build: show Enter Code… (false in App Store and Google Play builds).
    pub codes: bool,
    /// The code kept on this device, if one was entered.
    pub code: Option<ProCodeStatus>,
    /// Enter Code is reading the list: Activate reads "Checking…".
    pub entering: bool,
    /// Why the last code entered was refused.
    pub code_error: Option<CodeError>,
    /// With `code_error` `Limit`: how many devices the code is signed in on.
    #[uniffi(default = None)]
    #[serde(default)]
    pub devices_in_use: Option<u32>,
    /// Entering a code signs this device in with the Jellyfesh Pro server (ADR-0043): Settings and
    /// Enter Code say what that sends.
    #[uniffi(default = false)]
    #[serde(default)]
    pub signs_in: bool,
    /// The offer to sign this device in with the Jellyfesh Pro server (ADR-0054), while there is
    /// one.
    #[uniffi(default = None)]
    #[serde(default)]
    pub sign_in: Option<ProSignIn>,
    /// This build can sign in to accounts (ADR-0057): show Sign In… before Enter Code….
    #[uniffi(default = false)]
    #[serde(default)]
    pub accounts: bool,
    /// The account this device is signed in to, or was until the server said otherwise. A code may
    /// be kept beside it: `source` says which one gives Pro.
    #[uniffi(default = None)]
    #[serde(default)]
    pub account: Option<ProAccount>,
    /// What is being done with accounts now.
    #[uniffi(default = None)]
    #[serde(default)]
    pub account_task: Option<AccountTask>,
    /// Why the last thing done with accounts failed, until the next try or
    /// `Command::ForgetAccountError`.
    #[uniffi(default = None)]
    #[serde(default)]
    pub account_error: Option<AccountError>,
    /// With `account_error` `TooManyTries`: how long to wait, in ms.
    #[uniffi(default = None)]
    #[serde(default)]
    pub account_wait_ms: Option<i64>,
    /// The devices the account is signed in on, the last used first: after
    /// `Command::LoadAccountDevices`, and with `account_error` `Limit`, when one of them has to go
    /// for this one.
    #[uniffi(default = None)]
    #[serde(default)]
    pub account_devices: Option<Vec<AccountDevice>>,
    /// Who makes accounts, once the server said it (`Command::LookForAccounts`).
    #[uniffi(default = None)]
    #[serde(default)]
    pub sign_up: Option<SignUp>,
}

/// A password the person typed: text in every language and in JSON. The core wipes it when it is
/// done with it, and `Debug` never shows it.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub struct Password(jf_core::Password);

uniffi::custom_type!(Password, String, {
    lower: |password| password.into(),
    try_lift: |text| Ok(text.into()),
});

impl std::fmt::Debug for Password {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl From<String> for Password {
    fn from(text: String) -> Password {
        Password(text.into())
    }
}

impl From<Password> for String {
    fn from(password: Password) -> String {
        password.0.as_str().to_owned()
    }
}

impl From<jf_core::Password> for Password {
    fn from(password: jf_core::Password) -> Password {
        Password(password)
    }
}

impl From<Password> for jf_core::Password {
    fn from(password: Password) -> jf_core::Password {
        password.0
    }
}

/// The account this device is signed in to (ADR-0057), and what its checks said. The words are in
/// docs/accounts.md.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ProAccount {
    pub name: String,
    pub state: AccountState,
    /// When the server last answered for it, ms since the Unix epoch.
    pub checked_at_ms: i64,
    /// While Unchecked (or Checking after it): when Pro pauses.
    pub until_ms: Option<i64>,
    /// Why the last check failed, until one succeeds; `None` while On or SignedOut.
    pub problem: Option<CodeProblem>,
    /// When the account's Pro ends; while Expired, when it ended. `None`: it has no end.
    pub expires_ms: Option<i64>,
    /// How many devices are signed in, this one among them.
    pub devices: u32,
    /// How many may be; `None`: any number.
    pub limit: Option<u32>,
    /// Its Pro comes from a code that is joined to it.
    pub from_code: bool,
    /// The seller made its password: ask the person to choose their own.
    pub temporary_password: bool,
}

/// How the account this device is signed in to stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum AccountState {
    /// Signed in, and its Pro works.
    On,
    /// Signed in, and the account has no Pro.
    NoPro,
    /// A check is running and the account is not On.
    Checking,
    /// The last check failed; Pro stays on until `until_ms`.
    Unchecked,
    /// Checks have failed for 14 days: Pro is paused, saying why (`problem`).
    Paused,
    /// The account's Pro ended (`expires_ms`).
    Expired,
    /// This device was signed out of the account, which may be gone: the person signs in again.
    SignedOut,
}

/// A device that is signed in to the account, or with its code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct AccountDevice {
    /// For `SignOutAccountDevices` and `SignInAccount.instead_of`; never shown.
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum AccountError {
    /// This can't be a name: 3 to 64 letters, digits and `. _ - @ +`, without spaces.
    Name,
    /// This can't be a password: it has fewer than 8 characters (or more than 128).
    Password,
    /// The name or the password is wrong: never which.
    Wrong,
    /// Another account has the name.
    Taken,
    /// Only the seller makes accounts.
    Closed,
    /// An account is made only with a code.
    CodeNeeded,
    /// The code can't be used for an account.
    CodeInvalid,
    /// The code belongs to another account.
    CodeTaken,
    /// The account is signed in on as many devices as it allows (`ProSnapshot.account_devices`).
    Limit,
    /// The seller blocked the account.
    Blocked,
    /// Too many tries (`ProSnapshot.account_wait_ms`).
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

/// Who makes accounts, as the seller chose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum SignUp {
    /// Anyone: Make an Account, with a code or without.
    Open,
    /// Whoever has a code: Make an Account asks for one, unless one is kept on this device.
    WithCode,
    /// Only the seller: no Make an Account.
    Closed,
}

// ---- updates (ADR-0021 §5) ----------------------------------------------------------------------

/// A newer release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct UpdateInfo {
    pub version: String,
    /// Its release page.
    pub url: String,
}

/// The `Update` slice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct UpdateSnapshot {
    pub version: u64,
    /// Show Check for Updates and its setting (direct downloads).
    pub supported: bool,
    pub checking: bool,
    pub available: Option<UpdateInfo>,
    pub last_checked_ms: Option<i64>,
    pub auto: bool,
    pub error: Option<String>,
}

// ---- Discover, details and comments (ADR-0022) --------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum ShelfStyle {
    Row,
    Grid,
    Chart,
}

/// One shelf of a Discover page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct Shelf {
    pub id: String,
    pub title: String,
    pub style: ShelfStyle,
    pub items: Vec<SourceItem>,
    /// A node to browse for See All.
    pub more: Option<String>,
}

/// A Discover page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct DiscoverPage {
    pub request: u64,
    pub source: String,
    pub shelves: Vec<Shelf>,
    pub error: Option<String>,
}

/// What a fact is.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
#[serde(tag = "type")]
pub enum FactKey {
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
    Isrc,
    Disc,
    Track,
    Other { label: String },
}

/// One fact about an item.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Record)]
pub struct Fact {
    pub key: FactKey,
    pub value: String,
}

/// How good what plays is, as the core judges it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum QualityLabel {
    HiResLossless,
    Lossless,
    High,
    Standard,
}

/// The format of what plays or of a file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct AudioFormat {
    pub codec: Option<String>,
    pub sample_rate_hz: Option<u32>,
    pub bit_depth: Option<u32>,
    pub channels: Option<u32>,
    pub bitrate_kbps: Option<u32>,
    pub lossless: Option<bool>,
    pub quality: Option<QualityLabel>,
}

/// ReplayGain values (gains in dB, peaks as linear amplitude).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct ReplayGainValues {
    pub track_gain_db: Option<f32>,
    pub track_peak: Option<f32>,
    pub album_gain_db: Option<f32>,
    pub album_peak: Option<f32>,
}

/// Technical information about a file or a stream.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct TechnicalInfo {
    pub format: AudioFormat,
    pub container: Option<String>,
    pub file_size_bytes: Option<u64>,
    pub duration_ms: Option<u64>,
    pub replaygain: Option<ReplayGainValues>,
    pub path: Option<String>,
}

/// An item's details.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct DetailsPage {
    pub request: u64,
    pub item: ItemRef,
    pub title: String,
    pub subtitle: Option<String>,
    pub description: Option<String>,
    pub image: Option<ArtworkRef>,
    pub facts: Vec<Fact>,
    pub technical: Option<TechnicalInfo>,
    pub comment_count: Option<u64>,
    pub attribution: Option<String>,
    pub error: Option<String>,
}

/// A comment on a source item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct CommentEntry {
    pub id: String,
    pub author: String,
    pub avatar: Option<ArtworkRef>,
    pub text: String,
    pub likes: Option<u64>,
    pub time_ms: Option<i64>,
    pub replies: Option<u64>,
}

/// A page of comments.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct CommentsPage {
    pub request: u64,
    pub item: ItemRef,
    pub hot: Vec<CommentEntry>,
    pub comments: Vec<CommentEntry>,
    pub total: Option<u64>,
    pub next: Option<String>,
    pub attribution: Option<String>,
    pub error: Option<String>,
}

/// A source picture fetched into the artwork cache.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ArtworkReady {
    pub url: String,
    pub size_px: u32,
    pub path: Option<String>,
}

/// What the lyrics bar shows at a time (`lyrics_bar`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct LyricsBar {
    /// Where the lyrics stay: the line being sung, and in a pause the one sung last.
    pub line: Option<u32>,
    /// The next line with words.
    pub next: Option<u32>,
    pub words: Vec<f32>,
    /// For lines without word timing; 1 once the line is over.
    pub line_progress: f32,
    /// Whether `line` is the current one: false once it has dimmed in a long pause.
    #[serde(default)]
    pub current: bool,
    /// Whether `line` is an instrumental the lyrics mark, shown as dots.
    #[serde(default)]
    pub dots: bool,
}

/// JSON for the map fields: keys sorted, so the same value always gives the same text, and
/// integer keys read back from their string form, which serde cannot do on its own inside an
/// internally tagged enum such as [`Event`].
mod json_maps {
    use std::collections::{BTreeMap, HashMap};

    use serde::de::Error as _;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn sorted<S: Serializer, K: Ord + Serialize, V: Serialize>(
        map: &HashMap<K, V>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        map.iter().collect::<BTreeMap<_, _>>().serialize(serializer)
    }

    pub fn u32_keys<'de, D: Deserializer<'de>, V: Deserialize<'de>>(
        deserializer: D,
    ) -> Result<HashMap<u32, V>, D::Error> {
        HashMap::<String, V>::deserialize(deserializer)?
            .into_iter()
            .map(|(key, value)| match key.parse() {
                Ok(key) => Ok((key, value)),
                Err(_) => Err(D::Error::custom(format!("{key:?} is not a line id"))),
            })
            .collect()
    }
}
