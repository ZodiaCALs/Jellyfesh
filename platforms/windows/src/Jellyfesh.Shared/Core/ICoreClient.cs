namespace Jellyfesh.Core;

/// <summary>
/// The only way the Windows shell reaches the Rust core (ADR-0001). Jellyfesh.Interop implements
/// it over the Jellyfesh.Ffi binding; tests use a fake. Queries run synchronously on the caller's
/// thread, so view models call them off the UI thread. They throw <see cref="CoreQueryException"/>.
/// </summary>
public interface ICoreClient : IDisposable
{
    /// <summary>Queues a command and returns its id (0 after shutdown).</summary>
    ulong Send(CoreCommand command);

    /// <summary>The current state of every slice.</summary>
    CoreSnapshot Snapshot();

    /// <summary>
    /// Receives every event, in order, on the core's event thread. Set it before reading the
    /// snapshot and before sending commands whose events you need. Null stops delivery.
    /// </summary>
    void SetListener(Action<CoreEvent>? listener);

    IReadOnlyList<Album> Albums(uint offset, uint limit);

    IReadOnlyList<Album> AlbumsSorted(AlbumSort sort, bool descending, uint offset, uint limit);

    IReadOnlyList<Artist> Artists(uint offset, uint limit);

    IReadOnlyList<Track> Tracks(TrackQuery query);

    /// <summary>One library track, for rows that hold only a <see cref="TrackRef.Library"/> id.</summary>
    Track? Track(long id);

    IReadOnlyList<Track> AlbumTracks(long albumId);

    IReadOnlyList<Album> ArtistAlbums(long artistId);

    /// <summary>Library-only search, fast enough for search-as-you-type.</summary>
    SearchResults SearchLibrary(string text, uint limit);

    /// <summary>Library tracks to play for a search (an exact album or artist plays it whole).</summary>
    IReadOnlyList<TrackRef> TracksForQuery(string text, uint limit);

    IReadOnlyList<Track> RecentlyAdded(uint limit);

    IReadOnlyList<TrackRow> RecentlyPlayed(uint limit);

    IReadOnlyList<TrackRow> MostPlayed(uint limit);

    IReadOnlyList<PlaylistSummary> Playlists();

    PlaylistSummary? Playlist(long id);

    IReadOnlyList<PlaylistEntry> PlaylistEntries(long id, uint offset, uint limit);

    /// <summary>Writes the playlist to <paramref name="path"/> as M3U8.</summary>
    void ExportPlaylist(long id, string path);

    IReadOnlyList<TrackRow> Favorites(uint offset, uint limit);

    bool IsFavorite(TrackRef track);

    /// <summary>Which of these songs are favourites, in their order: one question for a page of a list.</summary>
    IReadOnlyList<bool> FavoritesAmong(IReadOnlyList<TrackRef> tracks);

    /// <summary>What a page's rows come from, each with a number that changes with it: a page whose numbers are the same has nothing to read again.</summary>
    LibraryRevisions LibraryRevisions();

    /// <summary>A square JPEG of the artwork with this hash at about <paramref name="sizePx"/>, made on first use.</summary>
    string? ArtworkThumbnail(string hash, uint sizePx);

    IReadOnlyList<QueueItem> QueueWindow(uint offset, uint limit);

    IReadOnlyList<HistoryEntry> History();

    IReadOnlyList<string> Roots();

    LibraryStats Stats();

    /// <summary>Audio output devices, for a device picker.</summary>
    IReadOnlyList<DeviceInfo> OutputDevices();

    /// <summary>
    /// The equalizer presets (the core's eq_presets()), in the order every app lists them. Applying
    /// one sends its settings as Settings.Eq; no app keeps a copy of the gains.
    /// </summary>
    IReadOnlyList<EqPreset> EqPresets();

    /// <summary>
    /// A source picture through the core (docs/core-api.md, "Covers"): the cached file's path, or
    /// null while the core fetches it; <see cref="CoreEvent.Artwork"/> follows for that URL.
    /// <paramref name="sizePx"/> is about the size drawn: 64, 128, 256, 512 or 1024.
    /// </summary>
    string? SourceArtwork(string url, uint sizePx);

    /// <summary>The row that wanted a source's picture has scrolled past: the core leaves it, unless it is on its way. Whether it did.</summary>
    bool ForgetSourceArtwork(string url, uint sizePx);

    /// <summary>The language the app is shown in (en, zh-Hans, zh-Hant or ja; ADR-0055): the plugins' names and what sources say come in it. At the start and after a change.</summary>
    void SetLanguage(string language);

    /// <summary>
    /// How the core asks which proxies the system has for an address, in the order to try them (docs/proxy.md): once, right
    /// after the core starts. Called from the core's threads, several at once; an exception counts as no proxy.
    /// </summary>
    void SetSystemProxies(Func<string, IReadOnlyList<string>> proxiesFor);

    /// <summary>Whether the core takes this for a proxy's address (Settings › Sources › Proxy, Custom). Cheap: for every letter typed.</summary>
    bool ProxyAddressOk(string address);

    /// <summary>
    /// The plugin's settings schema with its translations for a BCP 47 tag (zh-Hans, ja-JP;
    /// English where a word is missing), or null when the plugin has none.
    /// </summary>
    string? LocalizedSettingsSchema(string plugin, string language);

    /// <summary>
    /// What a download's file would be called with <paramref name="template"/> (Settings ›
    /// Downloads › File Names' live preview; the core's download_preview): "Album Artist/Album/01 Title.flac".
    /// </summary>
    string DownloadPreview(string template);

    /// <summary>
    /// File Names as the name picker shows it (the core's download_template, ADR-0034 §1): its parts, what is
    /// wrong with it, whether it can be saved, and the live preview. Cheap: no query of the running core.
    /// </summary>
    ShownTemplate DownloadTemplate(string template);

    /// <summary><paramref name="template"/> with one part added at the end, removed or moved (edit_download_template).</summary>
    string EditDownloadTemplate(string template, NameEdit edit);

    /// <summary>
    /// The mini player's window while the person drags its edge (ADR-0049): <paramref name="window"/> at this
    /// size, or the nearest its layout can have, with every part of it. When they let go, its size is saved
    /// as <see cref="MiniPlayerSize.Custom"/>.
    /// </summary>
    MiniWindow MiniWindowSized(MiniWindow window, float width, float height);

    /// <summary>
    /// Hide at the Screen's Edge: where a mini player dropped at <paramref name="window"/> shows, hides and
    /// leaves its tab, or null when it is clear of every edge it can hide at. Every display counts, in one
    /// space of effective pixels.
    /// </summary>
    WindowDock? MiniWindowDock(WindowRect window, IReadOnlyList<WindowScreen> screens);

    /// <summary>Where a mini player of this size opens the first time: the top corner at the end of the screen.</summary>
    WindowRect MiniWindowFirstPlace(float width, float height, WindowScreen screen);

    /// <summary>The mini player at <paramref name="window"/> with a new size: the sides nearest to the screen's stay, and all of it is on the screen.</summary>
    WindowRect MiniWindowResized(WindowRect window, float width, float height, IReadOnlyList<WindowScreen> screens);

    /// <summary>
    /// The command a key press is for with the keys in force (<see cref="LookState.Shortcuts"/>, ADR-0052), or
    /// null when it is for none. <paramref name="typing"/>: a text field has the focus. Cheap: meant for every press.
    /// </summary>
    ShortcutCommand? ShortcutFor(PressedKey press, bool typing);

    /// <summary>
    /// The shortcut settings ("format": "shortcut") of a plugin's settings form with the keys its settings
    /// give, as the form has them now, in the schema's order. The form shows one only when it is here.
    /// </summary>
    IReadOnlyList<ShortcutRow> PluginShortcuts(string plugin, string settingsJson);

    /// <summary>What comes of a key pressed in such a row, or of Use Default. It stores nothing.</summary>
    ShortcutAnswer ChooseShortcut(string plugin, string settingsJson, ShortcutCommand command, ShortcutChoice choice);

    /// <summary>Reports what the store says about Jellyfesh Pro (store builds, at start and on every change).</summary>
    void SetStoreEntitlement(StoreEntitlement entitlement);

    /// <summary>The clock anchors are stamped with, in nanoseconds. Not for per-frame use: see CoreClock.</summary>
    ulong MonotonicNowNs();

    /// <summary>Saves the session and stops the core.</summary>
    void Shutdown();
}

/// <summary>Why a query failed (jf-ffi's CoreFfiError kinds).</summary>
public enum CoreQueryError
{
    /// <summary>A library, session, audio or file error; the message says which.</summary>
    Core,

    /// <summary>The feature is still being integrated in this release.</summary>
    NotAvailable,

    /// <summary>The core was shut down.</summary>
    ShutDown,

    /// <summary>An argument could not be used.</summary>
    InvalidArgument,
}

/// <summary>A query the core could not answer.</summary>
public sealed class CoreQueryException : Exception
{
    public CoreQueryException()
    {
    }

    public CoreQueryException(string message)
        : base(message)
    {
    }

    public CoreQueryException(string message, Exception inner)
        : base(message, inner)
    {
    }

    public CoreQueryException(CoreQueryError kind, string message, Exception? inner = null)
        : base(message, inner)
    {
        Kind = kind;
    }

    public CoreQueryError Kind { get; }

    /// <summary>The feature is not in this build yet: show "coming soon", not an error.</summary>
    public bool IsNotYetAvailable => Kind == CoreQueryError.NotAvailable;
}
