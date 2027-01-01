// Mirrors of jf-ffi's types (core/jf-ffi/src/types.rs), carried as JSON over the C ABI.
// Hand-written: keep in step with types.rs. tests/contract/ffi-types.json checks every shape.
//
// Names: records and members are the Rust names in PascalCase (the JSON names are snake_case).
// Enums with data are abstract records with one nested record per variant (TrackRef.Library,
// Command.PlayCollection, ...), tagged by "type" in JSON. C# forbids a member named like its
// type, so four fields are called Value: Collection.Tracks.Value, ArtworkRef.Url.Value,
// ScanStatus.Progress.Value and Event.Buffering.Value; and Event.CommandFailed's and
// Event.Refreshed's error is Message, since Event.Error is a member of every Event record. For
// the same reason RefreshPage.Home's for_you is WithForYou and RefreshPage.Discover's source is
// SourceId.

using System.Collections.Generic;
using System.Text.Json.Serialization;

namespace Jellyfesh.Ffi;

// ---- setup ----------------------------------------------------------------------------------

/// <summary>How the core is set up.</summary>
/// <param name="DataDir">Holds library.sqlite and session.sqlite.</param>
/// <param name="CacheDir">Holds artwork and baked backdrops; safe to delete.</param>
/// <param name="Output">Where audio goes; the device opens on first playback.</param>
/// <param name="BufferMs">Output buffer length in milliseconds.</param>
/// <param name="RestoreSession">Restore the saved queue, position and settings on start.</param>
/// <param name="PersistSession">Save the queue, position and settings as they change.</param>
/// <param name="WatchFolders">Watch library folders while Settings.WatchFolders is on.</param>
/// <param name="BundledPlugins">.jfpkg packages the app ships: installed at start when missing,
/// updated when newer, never reinstalled once the person uninstalled one. Null means none.</param>
/// <param name="Distribution">How this build reached the person (ADR-0021 §4): which stores sell
/// Jellyfesh Pro here, and whether the core checks for updates (Direct only).</param>
/// <param name="Device">This device as the Jellyfesh Pro server is told it when a code signs it in
/// (ADR-0043 §2); null: only the platform the core was built for.</param>
public sealed record CoreConfig(
    string DataDir,
    string CacheDir,
    OutputKind Output,
    uint BufferMs = 200,
    bool RestoreSession = true,
    bool PersistSession = true,
    bool WatchFolders = true,
    [property: JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    IReadOnlyList<string>? BundledPlugins = null,
    Distribution Distribution = Distribution.Source,
    bool ResumeOnStart = true,
    string? DownloadsDir = null,
    [property: JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    DeviceDetails? Device = null);

/// <summary>This device, as the Jellyfesh Pro server sees it (ADR-0043 §2).</summary>
/// <param name="Platform">windows (or empty: the platform the core was built for).</param>
/// <param name="Os">The system and its version: "Windows 11 (10.0.26100)".</param>
/// <param name="Model">The device's model, never the name its owner gave it; empty when unknown.</param>
public sealed record DeviceDetails(string Platform = "", string Os = "", string Model = "");

/// <summary>How this build of the app reached the person.</summary>
[JsonConverter(typeof(JsonStringEnumConverter<Distribution>))]
public enum Distribution
{
    /// <summary>A download from the project's release page: checks for updates itself.</summary>
    Direct,
    AppStore,
    MicrosoftStore,
    GooglePlay,
    /// <summary>Jellyfesh Web.</summary>
    Web,
    /// <summary>Built from source.</summary>
    Source,
}

/// <summary>A store that sells Jellyfesh Pro.</summary>
[JsonConverter(typeof(JsonStringEnumConverter<Store>))]
public enum Store
{
    AppStore,
    MicrosoftStore,
    GooglePlay,
}

/// <summary>What a store says about Jellyfesh Pro, as the app's store glue verified it
/// (JellyfeshCore.SetStoreEntitlement).</summary>
/// <param name="Product">The store's product id (org.jellyfesh.pro).</param>
/// <param name="Active">Whether the person owns it now (false after a refund).</param>
/// <param name="Transaction">The store's transaction or order id, if it gives one.</param>
public sealed record StoreEntitlement(Store Store, string Product, bool Active, string? Transaction);

/// <summary>Where the engine sends audio.</summary>
[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(OutputKind.Device), "Device")]
[JsonDerivedType(typeof(OutputKind.WavFile), "WavFile")]
[JsonDerivedType(typeof(OutputKind.Null), "Null")]
public abstract record OutputKind
{
    private OutputKind() { }

    /// <summary>An audio device; null follows the system default output.</summary>
    public sealed record Device(string? Name) : OutputKind;

    /// <summary>A 32-bit float WAV file, rendered as fast as possible unless Realtime.</summary>
    public sealed record WavFile(string Path, bool Realtime) : OutputKind;

    /// <summary>Discards the audio; paced like a device when Realtime.</summary>
    public sealed record Null(bool Realtime) : OutputKind;
}

// ---- commands -------------------------------------------------------------------------------

/// <summary>Everything a UI can ask the core to do. Failures come back as Event.CommandFailed.</summary>
[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(Command.PlayTracks), "PlayTracks")]
[JsonDerivedType(typeof(Command.Enqueue), "Enqueue")]
[JsonDerivedType(typeof(Command.RemoveFromQueue), "RemoveFromQueue")]
[JsonDerivedType(typeof(Command.MoveInQueue), "MoveInQueue")]
[JsonDerivedType(typeof(Command.JumpTo), "JumpTo")]
[JsonDerivedType(typeof(Command.ClearQueue), "ClearQueue")]
[JsonDerivedType(typeof(Command.SetShuffle), "SetShuffle")]
[JsonDerivedType(typeof(Command.SetRepeat), "SetRepeat")]
[JsonDerivedType(typeof(Command.Play), "Play")]
[JsonDerivedType(typeof(Command.Pause), "Pause")]
[JsonDerivedType(typeof(Command.TogglePlayPause), "TogglePlayPause")]
[JsonDerivedType(typeof(Command.Stop), "Stop")]
[JsonDerivedType(typeof(Command.Next), "Next")]
[JsonDerivedType(typeof(Command.Previous), "Previous")]
[JsonDerivedType(typeof(Command.Seek), "Seek")]
[JsonDerivedType(typeof(Command.SetVolume), "SetVolume")]
[JsonDerivedType(typeof(Command.SetEq), "SetEq")]
[JsonDerivedType(typeof(Command.SetReplayGain), "SetReplayGain")]
[JsonDerivedType(typeof(Command.AddRoot), "AddRoot")]
[JsonDerivedType(typeof(Command.RemoveRoot), "RemoveRoot")]
[JsonDerivedType(typeof(Command.Rescan), "Rescan")]
[JsonDerivedType(typeof(Command.PlayCollection), "PlayCollection")]
[JsonDerivedType(typeof(Command.EnqueueCollection), "EnqueueCollection")]
[JsonDerivedType(typeof(Command.SetSettings), "SetSettings")]
[JsonDerivedType(typeof(Command.SetMuted), "SetMuted")]
[JsonDerivedType(typeof(Command.SetCrossfade), "SetCrossfade")]
[JsonDerivedType(typeof(Command.SetOutputDevice), "SetOutputDevice")]
[JsonDerivedType(typeof(Command.RefreshDevices), "RefreshDevices")]
[JsonDerivedType(typeof(Command.CreatePlaylist), "CreatePlaylist")]
[JsonDerivedType(typeof(Command.RenamePlaylist), "RenamePlaylist")]
[JsonDerivedType(typeof(Command.DeletePlaylist), "DeletePlaylist")]
[JsonDerivedType(typeof(Command.AddToPlaylist), "AddToPlaylist")]
[JsonDerivedType(typeof(Command.AddCollectionToPlaylist), "AddCollectionToPlaylist")]
[JsonDerivedType(typeof(Command.RemoveFromPlaylist), "RemoveFromPlaylist")]
[JsonDerivedType(typeof(Command.MovePlaylistEntry), "MovePlaylistEntry")]
[JsonDerivedType(typeof(Command.ImportPlaylist), "ImportPlaylist")]
[JsonDerivedType(typeof(Command.CancelPlaylistImport), "CancelPlaylistImport")]
[JsonDerivedType(typeof(Command.SetFavorite), "SetFavorite")]
[JsonDerivedType(typeof(Command.InstallPlugin), "InstallPlugin")]
[JsonDerivedType(typeof(Command.UninstallPlugin), "UninstallPlugin")]
[JsonDerivedType(typeof(Command.SetPluginEnabled), "SetPluginEnabled")]
[JsonDerivedType(typeof(Command.SetPluginSettings), "SetPluginSettings")]
[JsonDerivedType(typeof(Command.AllowCommunityPlugins), "AllowCommunityPlugins")]
[JsonDerivedType(typeof(Command.BeginLogin), "BeginLogin")]
[JsonDerivedType(typeof(Command.ConnectSource), "ConnectSource")]
[JsonDerivedType(typeof(Command.SubmitLogin), "SubmitLogin")]
[JsonDerivedType(typeof(Command.CancelLogin), "CancelLogin")]
[JsonDerivedType(typeof(Command.Logout), "Logout")]
[JsonDerivedType(typeof(Command.AddAccount), "AddAccount")]
[JsonDerivedType(typeof(Command.SwitchAccount), "SwitchAccount")]
[JsonDerivedType(typeof(Command.SignOutAccount), "SignOutAccount")]
[JsonDerivedType(typeof(Command.Search), "Search")]
[JsonDerivedType(typeof(Command.Browse), "Browse")]
[JsonDerivedType(typeof(Command.Remote), "Remote")]
[JsonDerivedType(typeof(Command.MakeLyrics), "MakeLyrics")]
[JsonDerivedType(typeof(Command.CancelLyrics), "CancelLyrics")]
[JsonDerivedType(typeof(Command.DeleteMadeLyrics), "DeleteMadeLyrics")]
[JsonDerivedType(typeof(Command.AllowAudioUpload), "AllowAudioUpload")]
[JsonDerivedType(typeof(Command.RevokeAudioUpload), "RevokeAudioUpload")]
[JsonDerivedType(typeof(Command.ChooseSpeechModel), "ChooseSpeechModel")]
[JsonDerivedType(typeof(Command.DownloadSpeechModel), "DownloadSpeechModel")]
[JsonDerivedType(typeof(Command.CancelSpeechModelDownload), "CancelSpeechModelDownload")]
[JsonDerivedType(typeof(Command.DeleteSpeechModel), "DeleteSpeechModel")]
[JsonDerivedType(typeof(Command.ResetPluginSettings), "ResetPluginSettings")]
[JsonDerivedType(typeof(Command.EnterCode), "EnterCode")]
[JsonDerivedType(typeof(Command.RemoveCode), "RemoveCode")]
[JsonDerivedType(typeof(Command.CheckCode), "CheckCode")]
[JsonDerivedType(typeof(Command.SignInDevice), "SignInDevice")]
[JsonDerivedType(typeof(Command.PutOffSignIn), "PutOffSignIn")]
[JsonDerivedType(typeof(Command.LookForAccounts), "LookForAccounts")]
[JsonDerivedType(typeof(Command.SignInAccount), "SignInAccount")]
[JsonDerivedType(typeof(Command.MakeAccount), "MakeAccount")]
[JsonDerivedType(typeof(Command.LeaveAccount), "LeaveAccount")]
[JsonDerivedType(typeof(Command.ChangeAccountPassword), "ChangeAccountPassword")]
[JsonDerivedType(typeof(Command.LoadAccountDevices), "LoadAccountDevices")]
[JsonDerivedType(typeof(Command.SignOutAccountDevices), "SignOutAccountDevices")]
[JsonDerivedType(typeof(Command.DeleteAccount), "DeleteAccount")]
[JsonDerivedType(typeof(Command.ForgetAccountError), "ForgetAccountError")]
[JsonDerivedType(typeof(Command.CheckForUpdates), "CheckForUpdates")]
[JsonDerivedType(typeof(Command.Discover), "Discover")]
[JsonDerivedType(typeof(Command.Details), "Details")]
[JsonDerivedType(typeof(Command.Comments), "Comments")]
[JsonDerivedType(typeof(Command.SetNetworkState), "SetNetworkState")]
[JsonDerivedType(typeof(Command.SetProxyPassword), "SetProxyPassword")]
[JsonDerivedType(typeof(Command.SearchMore), "SearchMore")]
[JsonDerivedType(typeof(Command.RefreshSourceLibrary), "RefreshSourceLibrary")]
[JsonDerivedType(typeof(Command.RefreshForYou), "RefreshForYou")]
[JsonDerivedType(typeof(Command.SourceLibraryMore), "SourceLibraryMore")]
[JsonDerivedType(typeof(Command.SavePlaylistCopy), "SavePlaylistCopy")]
[JsonDerivedType(typeof(Command.Download), "Download")]
[JsonDerivedType(typeof(Command.CancelDownload), "CancelDownload")]
[JsonDerivedType(typeof(Command.RetryDownload), "RetryDownload")]
[JsonDerivedType(typeof(Command.RemoveDownload), "RemoveDownload")]
[JsonDerivedType(typeof(Command.RemoveAllDownloads), "RemoveAllDownloads")]
[JsonDerivedType(typeof(Command.GroupSongs), "GroupSongs")]
[JsonDerivedType(typeof(Command.CancelGrouping), "CancelGrouping")]
[JsonDerivedType(typeof(Command.SortPlaylistByGroups), "SortPlaylistByGroups")]
[JsonDerivedType(typeof(Command.MakeGroupPlaylists), "MakeGroupPlaylists")]
[JsonDerivedType(typeof(Command.ChooseTextModel), "ChooseTextModel")]
[JsonDerivedType(typeof(Command.DownloadTextModel), "DownloadTextModel")]
[JsonDerivedType(typeof(Command.CancelTextModelDownload), "CancelTextModelDownload")]
[JsonDerivedType(typeof(Command.DeleteTextModel), "DeleteTextModel")]
[JsonDerivedType(typeof(Command.ClearSortingResults), "ClearSortingResults")]
[JsonDerivedType(typeof(Command.StartRadio), "StartRadio")]
[JsonDerivedType(typeof(Command.StopRadio), "StopRadio")]
[JsonDerivedType(typeof(Command.Refresh), "Refresh")]
[JsonDerivedType(typeof(Command.CancelCollectionLoading), "CancelCollectionLoading")]
[JsonDerivedType(typeof(Command.TrySettings), "TrySettings")]
[JsonDerivedType(typeof(Command.TryPluginSettings), "TryPluginSettings")]
[JsonDerivedType(typeof(Command.KeepTrial), "KeepTrial")]
[JsonDerivedType(typeof(Command.UndoTrial), "UndoTrial")]
public abstract record Command
{
    private Command() { }

    /// <summary>Replace the queue with Tracks and play the one at Start.</summary>
    public sealed record PlayTracks(IReadOnlyList<TrackRef> Tracks, uint Start) : Command;

    /// <summary>Add to the queue: after the current entry (Play Next) or at the end (Play Last).</summary>
    public sealed record Enqueue(IReadOnlyList<TrackRef> Tracks, bool PlayNext) : Command;

    public sealed record RemoveFromQueue(ulong Uid) : Command;

    public sealed record MoveInQueue(ulong Uid, uint To) : Command;

    /// <summary>Play the queue entry with this uid.</summary>
    public sealed record JumpTo(ulong Uid) : Command;

    public sealed record ClearQueue : Command;

    public sealed record SetShuffle(bool On) : Command;

    public sealed record SetRepeat(RepeatMode Mode) : Command;

    /// <summary>Resume, or start the current entry when stopped.</summary>
    public sealed record Play : Command;

    public sealed record Pause : Command;

    public sealed record TogglePlayPause : Command;

    public sealed record Stop : Command;

    public sealed record Next : Command;

    /// <summary>Restarts the track after its first three seconds, else goes back one entry.</summary>
    public sealed record Previous : Command;

    public sealed record Seek(ulong PositionMs) : Command;

    /// <summary>Linear volume, 0.0 to 1.0.</summary>
    public sealed record SetVolume(float Volume) : Command;

    public sealed record SetEq(EqSettings Eq) : Command;

    public sealed record SetReplayGain(ReplayGainMode Mode, float PreampDb) : Command;

    /// <summary>Add a library folder; the core scans it.</summary>
    public sealed record AddRoot(string Path) : Command;

    public sealed record RemoveRoot(string Path) : Command;

    /// <summary>Scan every library folder for changes.</summary>
    public sealed record Rescan : Command;

    /// <summary>Replace the queue with a collection in its natural order and play from Start.</summary>
    public sealed record PlayCollection(Collection Collection, uint Start, bool Shuffle) : Command;

    public sealed record EnqueueCollection(Collection Collection, bool PlayNext) : Command;

    /// <summary>Replace all settings: send back a modified copy of the Settings slice.</summary>
    public sealed record SetSettings(Settings Settings) : Command;

    public sealed record SetMuted(bool Muted) : Command;

    public sealed record SetCrossfade(CrossfadeSettings Crossfade) : Command;

    /// <summary>Output device by id (or name) from the Devices slice; null follows the system default.</summary>
    public sealed record SetOutputDevice(string? Name) : Command;

    /// <summary>List output devices again (send on OS device notifications).</summary>
    public sealed record RefreshDevices : Command;

    /// <summary>A new playlist, optionally with tracks; Event.PlaylistCreated names it.</summary>
    public sealed record CreatePlaylist(string Name, IReadOnlyList<TrackRef> Tracks) : Command;

    public sealed record RenamePlaylist(long Id, string Name) : Command;

    public sealed record DeletePlaylist(long Id) : Command;

    public sealed record AddToPlaylist(long Id, IReadOnlyList<TrackRef> Tracks) : Command;

    /// <summary>Add to Playlist… on an album, artist or playlist card: appends the collection's
    /// songs to playlist Id, in its natural order. A source's collection is fetched through its
    /// plugin, every page, and adds its playable songs; a remote source's is refused. The
    /// library's revision shows the change; a failure is Event.CommandFailed.</summary>
    public sealed record AddCollectionToPlaylist(long Id, Collection Collection) : Command;

    public sealed record RemoveFromPlaylist(long Id, IReadOnlyList<long> Entries) : Command;

    public sealed record MovePlaylistEntry(long Id, long Entry, uint To) : Command;

    /// <summary>Import an M3U/M3U8 file as a new playlist (export is JellyfeshCore.ExportPlaylist).</summary>
    public sealed record ImportPlaylist(string Path) : Command;

    /// <summary>Stops a CSV import's search of the sources (Request: the id Send returned for its
    /// ImportPlaylist); the songs found so far make the playlist.</summary>
    public sealed record CancelPlaylistImport(ulong Request) : Command;

    public sealed record SetFavorite(TrackRef Track, bool Favorite) : Command;

    public sealed record InstallPlugin(string Path) : Command;

    public sealed record UninstallPlugin(string Id) : Command;

    public sealed record SetPluginEnabled(string Id, bool Enabled) : Command;

    public sealed record SetPluginSettings(string Id, string SettingsJson) : Command;

    /// <summary>Turn on Allow Unofficial Plugins: the person accepted its one warning, now or once
    /// before (SourcesSnapshot.CommunityWarning says whether to show it first; ADR-0033). Every
    /// community plugin turns on with it; turn it off with SetSettings.</summary>
    public sealed record AllowCommunityPlugins : Command;

    public sealed record BeginLogin(string Plugin, AuthMethod Method) : Command;

    /// <summary>Connect to a service from SourcesSnapshot.Presets: sets the server's address when the
    /// service asks for one, turns its plugin on and starts signing in, as BeginLogin does.</summary>
    public sealed record ConnectSource(string Preset, string? Address, AuthMethod Method) : Command;

    /// <summary>Answer an AuthStep.AskFields step: field name to value.</summary>
    public sealed record SubmitLogin(string Plugin, ulong Flow, IReadOnlyDictionary<string, string> Fields) : Command;

    public sealed record CancelLogin(string Plugin, ulong Flow) : Command;

    /// <summary>Sign out of the source's active account; the first account left becomes active.</summary>
    public sealed record Logout(string Plugin) : Command;

    /// <summary>Start a login that adds an account (ADR-0029): Event.Auth steps as for BeginLogin.</summary>
    public sealed record AddAccount(string Plugin, AuthMethod Method) : Command;

    /// <summary>Make another of a source's accounts (PluginSummary.Accounts) the active one.</summary>
    public sealed record SwitchAccount(string Plugin, string Account) : Command;

    /// <summary>Sign out of one of a source's accounts.</summary>
    public sealed record SignOutAccount(string Plugin, string Account) : Command;

    /// <summary>Search the library and sources; results arrive as Event.SearchResults.</summary>
    public sealed record Search(string Query, SearchScope Scope) : Command;

    /// <summary>Browse a source's catalogue: a null Node is its root.</summary>
    public sealed record Browse(string Plugin, string? Node, uint Page) : Command;

    /// <summary>
    /// The remote session (ADR-0018): what the transport commands cannot say. While a session
    /// runs, Play, Pause, TogglePlayPause, Stop, Next, Previous, Seek, SetShuffle and SetRepeat
    /// control the service's player instead of the engine.
    /// </summary>
    public sealed record Remote(RemoteAction Action) : Command;

    /// <summary>Makes synced lyrics for a song with the AI Lyrics plugin (a job in the AiLyrics slice).</summary>
    public sealed record MakeLyrics(SongRef Song) : Command;

    /// <summary>Stops a waiting or running lyrics job.</summary>
    public sealed record CancelLyrics(ulong Job) : Command;

    /// <summary>Deletes the lyrics AI Lyrics made for a song.</summary>
    public sealed record DeleteMadeLyrics(SongRef Song) : Command;

    /// <summary>The person allowed sending songs' audio to Origin for this plugin.</summary>
    public sealed record AllowAudioUpload(string Plugin, string Origin) : Command;

    /// <summary>Stop Allowing: no more audio goes to Origin for this plugin.</summary>
    public sealed record RevokeAudioUpload(string Plugin, string Origin) : Command;

    /// <summary>On-Device Models (docs/models.md): lyrics are made with this speech model from now on. One that is
    /// not here is downloaded first (ask first), and the one in use is used until it is.</summary>
    public sealed record ChooseSpeechModel(string Id) : Command;

    /// <summary>Downloads an on-device speech model.</summary>
    public sealed record DownloadSpeechModel(string Id) : Command;

    /// <summary>Stops a model download (what came so far is kept).</summary>
    public sealed record CancelSpeechModelDownload(string Id) : Command;

    /// <summary>Deletes a downloaded speech model, or what an interrupted download left of it. When it was the one in
    /// use and another is here, that one is used.</summary>
    public sealed record DeleteSpeechModel(string Id) : Command;

    /// <summary>Restores a plugin's settings to the schema's defaults (Reset to Defaults).</summary>
    public sealed record ResetPluginSettings(string Plugin) : Command;

    /// <summary>Enter Code (ADR-0032): reads the code list and keeps the code when it is listed
    /// (ProSnapshot.Entering meanwhile); a refused code sets CodeError and fails the command.</summary>
    public sealed record EnterCode(string Code) : Command;

    /// <summary>Remove Code: forgets the code and what its checks said.</summary>
    public sealed record RemoveCode : Command;

    /// <summary>Check Again: checks the code now (only reads the switch while it is off).</summary>
    public sealed record CheckCode : Command;

    /// <summary>Sign In This Device (ADR-0054): signs this device in with the Jellyfesh Pro server,
    /// with the code kept on it, once the app has shown what that keeps (ProSnapshot.SignIn). A
    /// refusal sets ProSignIn.Error and fails the command.</summary>
    public sealed record SignInDevice : Command;

    /// <summary>Not Now: the person saw the offer to sign this device in; it isn't shown by itself
    /// again.</summary>
    public sealed record PutOffSignIn : Command;

    /// <summary>Sign In… was opened (ADR-0057, docs/accounts.md): finds the Jellyfesh Pro server and
    /// asks it who makes accounts (ProSnapshot.SignUp). Nothing about the person is sent.</summary>
    public sealed record LookForAccounts : Command;

    /// <summary>Sign In: signs this device in to the account. InsteadOf is a device of
    /// ProSnapshot.AccountDevices to sign out first, after AccountError.Limit. A refusal sets
    /// ProSnapshot.AccountError and fails the command, as for all of these.</summary>
    public sealed record SignInAccount(string Name, string Password, string? InsteadOf = null) : Command
    {
        /// <summary>Never the password.</summary>
        public override string ToString() => $"SignInAccount {{ Name = {Name}, InsteadOf = {InsteadOf} }}";
    }

    /// <summary>Make an Account, and sign this device in to it, with the code that was typed or the
    /// one kept on this device. After AccountError.Limit the account was made all the same:
    /// SignInAccount with InsteadOf goes on.</summary>
    public sealed record MakeAccount(string Name, string Password, string? Code = null) : Command
    {
        /// <summary>Never the password, nor the code.</summary>
        public override string ToString() => $"MakeAccount {{ Name = {Name} }}";
    }

    /// <summary>Sign Out: this device leaves its Jellyfesh Pro account, at once and offline too
    /// (SignOutAccount is for a source's accounts).</summary>
    public sealed record LeaveAccount : Command;

    /// <summary>Change Password…; the account's other devices stay signed in.</summary>
    public sealed record ChangeAccountPassword(string Current, string New) : Command
    {
        /// <summary>Never the passwords.</summary>
        public override string ToString() => "ChangeAccountPassword";
    }

    /// <summary>Loads ProSnapshot.AccountDevices.</summary>
    public sealed record LoadAccountDevices : Command;

    /// <summary>Signs another device out of the account (its AccountDevice.Id), or all others
    /// (null).</summary>
    public sealed record SignOutAccountDevices(string? Device = null) : Command;

    /// <summary>Delete Account…: the account, its devices and its history, at once.</summary>
    public sealed record DeleteAccount(string Password) : Command
    {
        /// <summary>Never the password.</summary>
        public override string ToString() => "DeleteAccount";
    }

    /// <summary>The person read ProSnapshot.AccountError, or its sheet closed.</summary>
    public sealed record ForgetAccountError : Command;

    /// <summary>Checks for a newer release now (direct downloads only).</summary>
    public sealed record CheckForUpdates : Command;

    /// <summary>A source's Discover page ("library" for the library's); answered by Event.Discover.</summary>
    public sealed record Discover(string Source) : Command;

    /// <summary>More about an item; answered by Event.Details.</summary>
    public sealed record Details(ItemRef Item) : Command;

    /// <summary>A page of comments (null Page is the first); answered by Event.Comments.</summary>
    public sealed record Comments(ItemRef Item, string? Page) : Command;

    /// <summary>The network the platform reports (at start and on every change): Auto quality
    /// asks High while metered; downloads wait offline, and while metered with Wi-Fi Only on.</summary>
    public sealed record SetNetworkState(bool Online, bool Metered) : Command;

    /// <summary>The password of the Proxy setting's name, for the proxy it names now; blank forgets it.
    /// It goes to the keystore, never into the settings (ProxySettings.HasPassword).</summary>
    public sealed record SetProxyPassword(string Password) : Command;

    /// <summary>Show More: more of one kind of a source's results for the newest search
    /// (Cursor: the group's Next); answered by Event.SearchPage.</summary>
    public sealed record SearchMore(string Plugin, ItemKind Kind, string Cursor) : Command;

    /// <summary>Reloads a source's likes and playlists (null: every source), when Favourites or
    /// Playlists opens or is returned to after ten minutes.</summary>
    public sealed record RefreshSourceLibrary(string? Plugin) : Command;

    /// <summary>Loads For You: with no plugin, what is stale (send it when the page appears); with
    /// one, that source's shelf at once (Try Again). Answered by Event.ForYou.</summary>
    public sealed record RefreshForYou(string? Plugin) : Command;

    /// <summary>The next page of a source's list; answered by Event.SourceLibraryPage.</summary>
    public sealed record SourceLibraryMore(string Plugin, SourceLibraryPart Part, string Cursor) : Command;

    /// <summary>Save as Playlist…: a Jellyfesh playlist of a source playlist's songs; answered by
    /// Event.PlaylistCreated.</summary>
    public sealed record SavePlaylistCopy(string Plugin, string Id, string Name) : Command;

    /// <summary>Downloads a song, or every song of an album or playlist. Choices are the Download
    /// sheet's (ADR-0041): that download uses them instead of Settings › Downloads, which stay as
    /// they are unless the choices keep them; null (Ask Each Time off) uses the settings.</summary>
    public sealed record Download(DownloadTarget Target, DownloadChoices? Choices = null) : Command;

    /// <summary>Stops an unfinished download and forgets it.</summary>
    public sealed record CancelDownload(ulong Id) : Command;

    /// <summary>Tries a failed download again.</summary>
    public sealed record RetryDownload(ulong Id) : Command;

    /// <summary>Remove Download…: deletes a finished download's file (ask first).</summary>
    public sealed record RemoveDownload(ulong Id) : Command;

    /// <summary>Remove All Downloads… (ask first).</summary>
    public sealed record RemoveAllDownloads : Command;

    /// <summary>Sort… › Group By: groups a collection's songs on the device (the AiSorting slice shows it). Refused without Jellyfesh Pro.</summary>
    public sealed record GroupSongs(Collection Collection, GroupBy By) : Command;

    /// <summary>Stops the running grouping.</summary>
    public sealed record CancelGrouping : Command;

    /// <summary>Sort Playlist: the Jellyfesh playlist in the finished grouping's order.</summary>
    public sealed record SortPlaylistByGroups(long Id) : Command;

    /// <summary>Make a Playlist for Each Group, named as the app words them ("{name} – {group}"); each answered by PlaylistCreated.</summary>
    public sealed record MakeGroupPlaylists(IReadOnlyList<GroupName> Names) : Command;

    /// <summary>On-Device Models: songs are sorted with this text model from now on, as ChooseSpeechModel does.</summary>
    public sealed record ChooseTextModel(string Id) : Command;

    /// <summary>Downloads a text model.</summary>
    public sealed record DownloadTextModel(string Id) : Command;

    /// <summary>Stops a text model download.</summary>
    public sealed record CancelTextModelDownload(string Id) : Command;

    /// <summary>Deletes a downloaded text model.</summary>
    public sealed record DeleteTextModel(string Id) : Command;

    /// <summary>Clear Sorting Results.</summary>
    public sealed record ClearSortingResults : Command;

    /// <summary>Starts Radio (ADR-0035): the queue becomes one of the liked songs, playing, and
    /// songs like them follow. Fails without liked songs ("Like a few songs, then start
    /// Radio.").</summary>
    public sealed record StartRadio : Command;

    /// <summary>Stop Radio: the songs Radio queued after the one playing go.</summary>
    public sealed record StopRadio : Command;

    /// <summary>A page's Refresh (ADR-0044): reloads what the page shows past what the core keeps
    /// for it; the page's usual events answer, then Event.Refreshed with this command's id.</summary>
    public sealed record Refresh(RefreshPage Page) : Command;

    /// <summary>Stops gathering a list for a Shuffle (Request: its PlayCollection command).</summary>
    public sealed record CancelCollectionLoading(ulong Request) : Command;

    /// <summary>Tries the looks of a modified copy of the Settings slice (Settings › Appearance,
    /// ADR-0046): the whole app shows them, nothing is saved; its other fields are ignored.
    /// Several tries make one trial, which the Trial slice describes.</summary>
    public sealed record TrySettings(Settings Settings) : Command;

    /// <summary>Tries an appearance plugin's settings (Customize's page), JSON matching its
    /// schema: its look shows, Pro or not, and nothing is stored.</summary>
    public sealed record TryPluginSettings(string Id, string SettingsJson) : Command;

    /// <summary>Keep: saves the trial. One that tries a Pro look while Pro is off waits for Pro
    /// (TrialSnapshot.Keeping): the app opens its Pro sheet, and the core keeps it once Pro is
    /// active.</summary>
    public sealed record KeepTrial : Command;

    /// <summary>Undo: the saved looks show again. Sent when the page is left without Keep.</summary>
    public sealed record UndoTrial : Command;
}

/// <summary>A page whose Refresh (Command.Refresh) reloads what it shows (ADR-0044).</summary>
[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(RefreshPage.Home), "Home")]
[JsonDerivedType(typeof(RefreshPage.ForYou), "ForYou")]
[JsonDerivedType(typeof(RefreshPage.Songs), "Songs")]
[JsonDerivedType(typeof(RefreshPage.Albums), "Albums")]
[JsonDerivedType(typeof(RefreshPage.Artists), "Artists")]
[JsonDerivedType(typeof(RefreshPage.Playlists), "Playlists")]
[JsonDerivedType(typeof(RefreshPage.Favourites), "Favourites")]
[JsonDerivedType(typeof(RefreshPage.Playlist), "Playlist")]
[JsonDerivedType(typeof(RefreshPage.Album), "Album")]
[JsonDerivedType(typeof(RefreshPage.Artist), "Artist")]
[JsonDerivedType(typeof(RefreshPage.Search), "Search")]
[JsonDerivedType(typeof(RefreshPage.Discover), "Discover")]
[JsonDerivedType(typeof(RefreshPage.Source), "Source")]
public abstract record RefreshPage
{
    private RefreshPage() { }

    /// <summary>Home; with WithForYou (phones) For You too (the Rust field is `for_you`: the
    /// nested record ForYou takes the name).</summary>
    public sealed record Home([property: JsonPropertyName("for_you")] bool WithForYou) : RefreshPage;

    /// <summary>For You: every shelf and Because You Played, however new.</summary>
    public sealed record ForYou : RefreshPage;

    public sealed record Songs : RefreshPage;

    /// <summary>The library's albums, then the sources' liked albums.</summary>
    public sealed record Albums : RefreshPage;

    /// <summary>The library's artists, then the sources' followed artists.</summary>
    public sealed record Artists : RefreshPage;

    /// <summary>Jellyfesh's playlists, then the sources' playlists.</summary>
    public sealed record Playlists : RefreshPage;

    /// <summary>The hearts, then the sources' likes.</summary>
    public sealed record Favourites : RefreshPage;

    public sealed record Playlist(long Id) : RefreshPage;

    public sealed record Album(long Id) : RefreshPage;

    public sealed record Artist(long Id) : RefreshPage;

    /// <summary>Search results: every source asked afresh.</summary>
    public sealed record Search(string Query, SearchScope Scope) : RefreshPage;

    /// <summary>A source's Discover page ("library" for the library's), fetched afresh (the Rust
    /// field is `source`: the nested record Source takes the name).</summary>
    public sealed record Discover([property: JsonPropertyName("source")] string SourceId) : RefreshPage;

    /// <summary>A source's page: its top level (Node null) or an item it listed.</summary>
    public sealed record Source(string Plugin, string? Node, ItemKind? ItemKind) : RefreshPage;
}

/// <summary>What Command.Download downloads.</summary>
[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(DownloadTarget.Track), "Track")]
[JsonDerivedType(typeof(DownloadTarget.Collection), "Collection")]
public abstract record DownloadTarget
{
    private DownloadTarget() { }

    /// <summary>One song: a TrackRef.Source (the Rust field is `track`).</summary>
    public sealed record Track([property: JsonPropertyName("track")] TrackRef Value) : DownloadTarget;

    /// <summary>Every song of an album or playlist a source listed.</summary>
    public sealed record Collection(string Plugin, string Id, ItemKind ItemKind) : DownloadTarget;
}

/// <summary>A song to make lyrics for.</summary>
[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(SongRef.Current), "Current")]
[JsonDerivedType(typeof(SongRef.Library), "Library")]
public abstract record SongRef
{
    private SongRef() { }

    /// <summary>The song playing now.</summary>
    public sealed record Current : SongRef;

    /// <summary>A library song.</summary>
    public sealed record Library(long Id) : SongRef;
}

/// <summary>An item to show details or comments for.</summary>
[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(ItemRef.Track), "Track")]
[JsonDerivedType(typeof(ItemRef.Album), "Album")]
[JsonDerivedType(typeof(ItemRef.Artist), "Artist")]
[JsonDerivedType(typeof(ItemRef.File), "File")]
[JsonDerivedType(typeof(ItemRef.Source), "Source")]
public abstract record ItemRef
{
    private ItemRef() { }

    /// <summary>A library track.</summary>
    public sealed record Track(long Id) : ItemRef;

    /// <summary>A library album.</summary>
    public sealed record Album(long Id) : ItemRef;

    /// <summary>A library artist.</summary>
    public sealed record Artist(long Id) : ItemRef;

    /// <summary>An audio file that is not in the library.</summary>
    public sealed record File(string Path) : ItemRef;

    /// <summary>An item a source listed: its SourceItem.Source, Kind and Id.</summary>
    public sealed record Source(string Plugin, ItemKind ItemKind, string Id) : ItemRef;
}

/// <summary>What Command.Remote asks of the remote session.</summary>
[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(RemoteAction.Refresh), "Refresh")]
[JsonDerivedType(typeof(RemoteAction.Transfer), "Transfer")]
[JsonDerivedType(typeof(RemoteAction.SetVolume), "SetVolume")]
[JsonDerivedType(typeof(RemoteAction.End), "End")]
public abstract record RemoteAction
{
    private RemoteAction() { }

    /// <summary>Asks the service for its devices and state now (when the device picker opens).</summary>
    public sealed record Refresh : RemoteAction;

    /// <summary>Moves playback to the device with this id, playing there.</summary>
    public sealed record Transfer(string Device) : RemoteAction;

    /// <summary>The playing device's volume, 0–100.</summary>
    public sealed record SetVolume(uint Percent) : RemoteAction;

    /// <summary>Stops controlling the service; its player carries on as it was.</summary>
    public sealed record End : RemoteAction;
}

/// <summary>What a queue entry plays.</summary>
[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(TrackRef.Library), "Library")]
[JsonDerivedType(typeof(TrackRef.File), "File")]
[JsonDerivedType(typeof(TrackRef.Source), "Source")]
public abstract record TrackRef
{
    private TrackRef() { }

    /// <summary>A track in the library, by its library id.</summary>
    public sealed record Library(long Id) : TrackRef;

    /// <summary>A file played directly, outside the library.</summary>
    public sealed record File(string Path) : TrackRef;

    /// <summary>A track from an online source (a plugin).</summary>
    public sealed record Source(SourceTrack Track) : TrackRef;
}

/// <summary>A track from an online source, with the display data the source gave.</summary>
/// <param name="ArtistId">The source's id of the track's artist, for Go to Artist (from v0.0.9;
/// null when the source gave none, and in entries stored before).</param>
/// <param name="AlbumId">The source's id of the track's album, for Go to Album (from v0.0.9).</param>
public sealed record SourceTrack(
    string Plugin,
    string Id,
    string Title,
    string? Artist,
    string? Album,
    ulong? DurationMs,
    string? ArtworkUrl,
    string? Isrc,
    string? ArtistId = null,
    string? AlbumId = null);

/// <summary>A group of tracks that plays as a unit.</summary>
[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(Collection.Album), "Album")]
[JsonDerivedType(typeof(Collection.Artist), "Artist")]
[JsonDerivedType(typeof(Collection.Playlist), "Playlist")]
[JsonDerivedType(typeof(Collection.Favorites), "Favorites")]
[JsonDerivedType(typeof(Collection.Songs), "Songs")]
[JsonDerivedType(typeof(Collection.Tracks), "Tracks")]
[JsonDerivedType(typeof(Collection.Source), "Source")]
[JsonDerivedType(typeof(Collection.LikedSongs), "LikedSongs")]
public abstract record Collection
{
    private Collection() { }

    public sealed record Album(long Id) : Collection;

    public sealed record Artist(long Id) : Collection;

    public sealed record Playlist(long Id) : Collection;

    public sealed record Favorites : Collection;

    /// <summary>Every song in the library, in the Songs page's order.</summary>
    public sealed record Songs(TrackSort Sort, bool Descending) : Collection;

    /// <summary>A list of tracks (the Rust field is `tracks`).</summary>
    public sealed record Tracks([property: JsonPropertyName("tracks")] IReadOnlyList<TrackRef> Value) : Collection;

    /// <summary>An album, playlist or other container from an online source: a SourceItem's
    /// Source, Id and Kind.</summary>
    public sealed record Source(string Plugin, string Id, ItemKind ItemKind) : Collection;

    /// <summary>A source's liked songs, as Favourites lists them: every page (ADR-0044).</summary>
    public sealed record LikedSongs(string Plugin) : Collection;
}

/// <summary>Where a search looks.</summary>
[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(SearchScope.All), "All")]
[JsonDerivedType(typeof(SearchScope.Library), "Library")]
[JsonDerivedType(typeof(SearchScope.Plugin), "Plugin")]
public abstract record SearchScope
{
    private SearchScope() { }

    /// <summary>The library and every enabled source.</summary>
    public sealed record All : SearchScope;

    public sealed record Library : SearchScope;

    public sealed record Plugin(string Id) : SearchScope;
}

/// <summary>How a source signs in.</summary>
[JsonConverter(typeof(JsonStringEnumConverter<AuthMethod>))]
public enum AuthMethod
{
    Qr,
    Oauth,
    CookieImport,
    PasswordExchange,
    ApiKey,
}

/// <summary>Repeat mode of the queue.</summary>
[JsonConverter(typeof(JsonStringEnumConverter<RepeatMode>))]
public enum RepeatMode
{
    Off,
    All,
    One,
}

// ---- settings -------------------------------------------------------------------------------

/// <summary>Crossfade between tracks; with album continuity, an album's tracks join gaplessly.</summary>
public sealed record CrossfadeSettings(bool Enabled, uint DurationMs, bool AlbumContinuity);

[JsonConverter(typeof(JsonStringEnumConverter<AppearancePref>))]
public enum AppearancePref
{
    System,
    Light,
    Dark,
}

[JsonConverter(typeof(JsonStringEnumConverter<BackdropStyle>))]
public enum BackdropStyle
{
    Artwork,
    Misty,
}

/// <summary>How much the app moves (Settings › Appearance › Animations; ADR-0056): springs, short and
/// soft movements, or every change at once.</summary>
[JsonConverter(typeof(JsonStringEnumConverter<Animations>))]
public enum Animations
{
    Lively,
    Calm,
    Off,
}

/// <summary>How lyrics lines line up on Now Playing.</summary>
[JsonConverter(typeof(JsonStringEnumConverter<LyricsAlign>))]
public enum LyricsAlign
{
    /// <summary>The start edge (left in left-to-right text).</summary>
    Start,
    Center,
}

/// <summary>Where the theme hue comes from.</summary>
[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(HueSource.Artwork), "Artwork")]
[JsonDerivedType(typeof(HueSource.Fixed), "Fixed")]
public abstract record HueSource
{
    private HueSource() { }

    /// <summary>The current track's artwork (the fallback hue when there is none).</summary>
    public sealed record Artwork : HueSource;

    /// <summary>One fixed hue in degrees.</summary>
    public sealed record Fixed(float Hue) : HueSource;
}

/// <summary>Everything the person sets in Preferences.</summary>
/// <param name="LyricsScale">Lyrics Size (ADR-0059): Now Playing's line, translation and romanization sizes
/// multiply by it. 0.6 to 2.0 in steps of 0.05.</param>
/// <param name="LyricsFont">The lyrics' font: system, rounded, serif, mono or a family on the device; null is the
/// app's own. Draw LookSnapshot.LyricsTypeface and LyricsFontFamily.</param>
/// <param name="LyricsWeight">How heavy the lyrics are (Jellyfesh Pro); null leaves it to the look. Draw
/// LookSnapshot.LyricsWeight.</param>
/// <param name="LyricsColour">The colour of the words already sung (Jellyfesh Pro); null leaves it to the look. Draw
/// LookSnapshot.LyricsHighlight.</param>
/// <param name="WordByWord">A word lights as it is sung, where the lyrics have times for words; off, the whole line
/// lights when it begins.</param>
/// <param name="WordRise">With WordByWord, a word goes up a little as it is sung.</param>
/// <param name="WordGrow">With WordByWord, a word that is held (LyricTimeline.WordHeld) swells letter by
/// letter.</param>
/// <param name="WordEstimate">Lyrics with times for lines only get words spread over each line
/// (LyricsSnapshot.Estimated).</param>
/// <param name="Animations">How much the app moves (ADR-0056). Keep a copy beside that of OpeningAnimation, which does
/// not play while this is Off.</param>
public sealed record Settings(
    AppearancePref Appearance,
    BackdropStyle Style,
    string AppIcon,
    HueSource HueSource,
    bool ReduceEffects,
    float Transparency,
    float LyricsScale,
    LyricsAlign LyricsAlign,
    bool ShowTranslation,
    bool ShowRomanization,
    CrossfadeSettings Crossfade,
    ReplayGainMode ReplaygainMode,
    float PreampDb,
    EqSettings Eq,
    string? OutputDevice,
    bool ResumeOnLaunch,
    bool WatchFolders,
    bool AllowCommunityPlugins,
    bool CheckForUpdates = true,
    bool ShowLyricsBar = true,
    bool DesktopLyrics = false,
    StreamingQuality StreamingQuality = StreamingQuality.Auto,
    DownloadSettings? Downloads = null,
    MiniPlayerSettings? MiniPlayer = null,
    NowPlayingBackground NowPlayingBackground = NowPlayingBackground.Artwork,
    PanelMaterial PanelMaterial = PanelMaterial.Solid,
    RadioExplore RadioExplore = RadioExplore.Balanced,
    GlassStyle GlassStyle = GlassStyle.Standard,
    FluidMotion FluidMotion = FluidMotion.Flowing,
    bool Vinyl = false,
    bool WelcomeSeen = false,
    bool PluginGuideSeen = false,
    bool OpeningAnimation = true,
    Navigation Navigation = Navigation.Sidebar,
    HomeLayout HomeLayout = HomeLayout.Shelves,
    bool LyricsGradual = true,
    string? LyricsFont = null,
    LyricsWeight? LyricsWeight = null,
    LyricsHighlight? LyricsColour = null,
    bool WordByWord = true,
    bool WordRise = true,
    bool WordGrow = true,
    bool WordEstimate = false,
    Animations Animations = Animations.Lively,
    [property: JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] ProxySettings? Proxy = null);

/// <summary>Which proxy Jellyfesh goes through (Settings.Proxy; docs/proxy.md), for sources, streams,
/// covers, downloads, models, the update check and Jellyfesh Pro alike; an address on the local
/// network never goes through one. The core always sends it; settings sent back without it leave it
/// as it is. Address: with Custom, http://, https:// or socks5:// (JellyfeshMethods.ProxyAddressOk
/// says whether it is one); while it is blank the system's proxies count. Name: the one the proxy
/// wants, blank when it wants none. HasPassword: the core's to say
/// (Command.SetProxyPassword).</summary>
public sealed record ProxySettings(
    ProxyMode Mode = ProxyMode.System,
    string Address = "",
    string Name = "",
    bool HasPassword = false);

/// <summary>Where the proxy comes from: the system, address by address (by default); none at all; or
/// ProxySettings.Address.</summary>
[JsonConverter(typeof(JsonStringEnumConverter<ProxyMode>))]
public enum ProxyMode
{
    System,
    None,
    Custom,
}

/// <summary>Where the places are in a wide window (Settings › Appearance › Layout; ADR-0050): the
/// panel at the side, a bar at the top with the places and the search field, or a narrow strip of
/// icons at the side. Narrow windows keep their tabs; LookSnapshot.Sidebar has the places and
/// their order for all three.</summary>
[JsonConverter(typeof(JsonStringEnumConverter<Navigation>))]
public enum Navigation
{
    Sidebar,
    TopBar,
    Rail,
}

/// <summary>How Home is laid out (ADR-0050): shelves of covers, or every section as columns of
/// small rows. LookSnapshot.Home has the sections and their order for both.</summary>
[JsonConverter(typeof(JsonStringEnumConverter<HomeLayout>))]
public enum HomeLayout
{
    Shelves,
    Compact,
}

/// <summary>How far Radio reaches from the liked songs (ADR-0040), from Familiar to Adventurous; Balanced by default.</summary>
[JsonConverter(typeof(JsonStringEnumConverter<RadioExplore>))]
public enum RadioExplore
{
    Familiar,
    Balanced,
    Adventurous,
}

/// <summary>What Now Playing shows behind it (ADR-0029): the backdrop, the Blurred Cover or Misty's field;
/// from v0.1.1 the Fluid backdrop (ADR-0039, Jellyfesh Pro).</summary>
[JsonConverter(typeof(JsonStringEnumConverter<NowPlayingBackground>))]
public enum NowPlayingBackground
{
    Artwork,
    BlurredCover,
    Misty,
    Fluid,
}

/// <summary>A glass style (ADR-0039, Jellyfesh Pro): a recipe over Misty's grades.</summary>
[JsonConverter(typeof(JsonStringEnumConverter<GlassStyle>))]
public enum GlassStyle
{
    Standard,
    Clear,
    Frosted,
    Smoked,
    Milky,
    Deep,
}

/// <summary>How the Fluid backdrop moves (ADR-0039).</summary>
[JsonConverter(typeof(JsonStringEnumConverter<FluidMotion>))]
public enum FluidMotion
{
    Calm,
    Flowing,
    Lively,
}

/// <summary>How a glass style draws the grades: tint alpha and blur ×, the saturation behind the glass,
/// a theme colour tinting every grade (or null for each grade's own) and a thickness step.</summary>
public sealed record GlassRecipe(float Alpha, float Blur, float Saturation, string? Tint, sbyte Thickness);

/// <summary>One keyframe of a Fluid glow's path (shares of the window's longer side).</summary>
public sealed record FluidKeyframe(float Dx, float Dy, float Scale);

/// <summary>One glow of the Fluid backdrop: dx = TravelX·cos(2π·t/PeriodMs + PhaseX), dy = TravelY·sin(4π·t/PeriodMs
/// + PhaseY), scale = 1 + Pulse·sin(2π·t/PeriodMs + PhaseY); Path samples that curve.</summary>
public sealed record FluidGlow(
    byte Color,
    float X,
    float Y,
    float Radius,
    uint PeriodMs,
    float TravelX,
    float TravelY,
    float Pulse,
    float PhaseX,
    float PhaseY,
    IReadOnlyList<FluidKeyframe> Path);

/// <summary>How the Fluid backdrop moves: fill with colour 0, then draw each glow in order.</summary>
public sealed record FluidSpec(FluidMotion Motion, IReadOnlyList<FluidGlow> Glows);

/// <summary>What settings panels are made of (Misty 1.2 MAT-05): solid Cloud or a 90% frosted fill.</summary>
[JsonConverter(typeof(JsonStringEnumConverter<PanelMaterial>))]
public enum PanelMaterial
{
    Solid,
    Frosted,
}

/// <summary>The streaming level asked of sources (ADR-0026 §1).</summary>
[JsonConverter(typeof(JsonStringEnumConverter<StreamingQuality>))]
public enum StreamingQuality
{
    /// <summary>Lossless, or High on a connection the platform reports as metered.</summary>
    Auto,
    /// <summary>The service's best master (API 1.4, ADR-0029).</summary>
    Master,
    /// <summary>Lossless above CD quality (API 1.4).</summary>
    HiRes,
    Lossless,
    High,
    Normal,
    Low,
}

/// <summary>The quality downloads are asked for (ADR-0025 §2).</summary>
[JsonConverter(typeof(JsonStringEnumConverter<DownloadQuality>))]
public enum DownloadQuality
{
    /// <summary>The file exactly as the server keeps it.</summary>
    Original,
    High,
    Normal,
    Low,
}

/// <summary>The tags Jellyfesh writes into downloads (ADR-0034 §3): converted files get the
/// checked ones, originals with AddMissingTags the checked ones they lack. All on by
/// default.</summary>
public sealed record DownloadTags(
    bool Title = true,
    bool Artist = true,
    bool Album = true,
    bool AlbumArtist = true,
    bool Track = true,
    bool Disc = true,
    bool Year = true,
    bool Genre = true,
    bool Cover = true,
    bool Lyrics = true);

/// <summary>Settings › Downloads (ADR-0025 §2, ADR-0034). Null Folder uses the default
/// (DownloadsSnapshot.Folder); JellyfeshMethods.DownloadTemplate shows NameTemplate as the name
/// picker does. AddMissingTags off keeps original files byte for byte. Null Tags are all
/// on.</summary>
public sealed record DownloadSettings(
    string? Folder = null,
    DownloadQuality Quality = DownloadQuality.Original,
    string NameTemplate = "{album_artist}/{album}/{track} {title}",
    bool AddMissingTags = false,
    [property: JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    DownloadTags? Tags = null,
    bool SaveLrcFiles = false,
    bool SaveCoverImage = false,
    bool WifiOnly = true,
    uint AtOnce = 2,
    bool AskEachTime = true);

/// <summary>What the Download sheet chose for one download (ADR-0041): the folder (null keeps the
/// settings', DownloadsSnapshot.Folder), the quality and what to include, starting from Settings ›
/// Downloads. They apply to that download only, unless UseNextTime (Use These Settings Next Time)
/// or DontAskAgain (Don't Ask Again, which also turns Ask Each Time off) keeps them as the
/// settings. Null Tags are all on.</summary>
public sealed record DownloadChoices(
    string? Folder = null,
    DownloadQuality Quality = DownloadQuality.Original,
    bool AddMissingTags = false,
    [property: JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    DownloadTags? Tags = null,
    bool SaveLrcFiles = false,
    bool SaveCoverImage = false,
    bool UseNextTime = false,
    bool DontAskAgain = false);

/// <summary>A field of a File Names template (ADR-0034 §1): show it as "Artist", "Album Artist",
/// "Album", "Title", "Track Number", "Disc Number", "Year", "Source".</summary>
[JsonConverter(typeof(JsonStringEnumConverter<TemplateField>))]
public enum TemplateField
{
    Artist,
    AlbumArtist,
    Album,
    Title,
    Track,
    Disc,
    Year,
    Source,
}

/// <summary>What the name picker puts between parts: a space, " - " or ".".</summary>
[JsonConverter(typeof(JsonStringEnumConverter<TemplateSeparator>))]
public enum TemplateSeparator
{
    Space,
    Dash,
    Dot,
}

/// <summary>One part of a File Names template, as the name picker shows it.</summary>
[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(TemplatePart.Field), "Field")]
[JsonDerivedType(typeof(TemplatePart.Folder), "Folder")]
[JsonDerivedType(typeof(TemplatePart.Separator), "Separator")]
[JsonDerivedType(typeof(TemplatePart.Text), "Text")]
public abstract record TemplatePart
{
    private TemplatePart() { }

    public sealed record Field([property: JsonPropertyName("field")] TemplateField Value) : TemplatePart;

    /// <summary>"/": what follows goes in a folder named by what comes before.</summary>
    public sealed record Folder : TemplatePart;

    public sealed record Separator([property: JsonPropertyName("separator")] TemplateSeparator Value) : TemplatePart;

    /// <summary>Text typed in the template's text field: shown, moved and removed as it is.</summary>
    public sealed record Text([property: JsonPropertyName("text")] string Value) : TemplatePart;
}

/// <summary>What is wrong with a File Names template. All but NoTitle are errors: such a template
/// stays a draft and is not saved.</summary>
[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(TemplateIssue.Empty), "Empty")]
[JsonDerivedType(typeof(TemplateIssue.UnknownField), "UnknownField")]
[JsonDerivedType(typeof(TemplateIssue.Unclosed), "Unclosed")]
[JsonDerivedType(typeof(TemplateIssue.EmptyFolder), "EmptyFolder")]
[JsonDerivedType(typeof(TemplateIssue.EndsWithFolder), "EndsWithFolder")]
[JsonDerivedType(typeof(TemplateIssue.NoTitle), "NoTitle")]
public abstract record TemplateIssue
{
    private TemplateIssue() { }

    public sealed record Empty : TemplateIssue;

    /// <summary>Name is the unknown field without its braces.</summary>
    public sealed record UnknownField(string Name) : TemplateIssue;

    public sealed record Unclosed : TemplateIssue;

    public sealed record EmptyFolder : TemplateIssue;

    public sealed record EndsWithFolder : TemplateIssue;

    /// <summary>A warning: the template can be saved.</summary>
    public sealed record NoTitle : TemplateIssue;
}

/// <summary>One change the name picker makes (JellyfeshMethods.EditDownloadTemplate).</summary>
[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(TemplateEdit.Add), "Add")]
[JsonDerivedType(typeof(TemplateEdit.Remove), "Remove")]
[JsonDerivedType(typeof(TemplateEdit.Move), "Move")]
public abstract record TemplateEdit
{
    private TemplateEdit() { }

    /// <summary>Adds a part at the end.</summary>
    public sealed record Add(TemplatePart Part) : TemplateEdit;

    public sealed record Remove(uint Index) : TemplateEdit;

    /// <summary>Move Left: To = From - 1; Move Right: From + 1.</summary>
    public sealed record Move(uint From, uint To) : TemplateEdit;
}

/// <summary>File Names as the name picker shows it (JellyfeshMethods.DownloadTemplate): the parts,
/// what is wrong (errors first, then the warning), whether it can be saved, and the live preview
/// (empty while it has no parts).</summary>
public sealed record DownloadTemplate(
    IReadOnlyList<TemplatePart> Parts,
    IReadOnlyList<TemplateIssue> Issues,
    bool Valid,
    string Preview);

/// <summary>Settings › Appearance › Mini Player (ADR-0026 §4, ADR-0049). Draw the window as
/// LookSnapshot.MiniWindow says.</summary>
/// <param name="Size">Custom once the person dragged the window's edge.</param>
/// <param name="Width">The dragged size in logical pixels, with Height; read with Custom.</param>
/// <param name="HideAtEdge">Hide at the Screen's Edge (Jellyfesh Pro): follow
/// LookSnapshot.MiniWindow.HideAtEdge, which is off without Pro.</param>
public sealed record MiniPlayerSettings(
    bool KeepOnTop = true,
    bool OpenWhenWindowClosed = false,
    bool ShowLyricsLine = true,
    bool AndroidPip = false,
    MiniPlayerLayout Layout = MiniPlayerLayout.Card,
    MiniPlayerShape Shape = MiniPlayerShape.Rounded,
    MiniPlayerSize Size = MiniPlayerSize.Medium,
    uint Width = 340,
    uint Height = 122,
    bool HideAtEdge = true);

/// <summary>What the mini player shows (ADR-0049).</summary>
[JsonConverter(typeof(JsonStringEnumConverter<MiniPlayerLayout>))]
public enum MiniPlayerLayout
{
    /// <summary>The cover, with the lines and the buttons beside it.</summary>
    Card,

    /// <summary>The cover alone; the lines and the buttons show over it while the pointer is on
    /// the window or it has the keyboard's focus.</summary>
    Cover,

    /// <summary>One thin row: a small cover, the lines, the buttons.</summary>
    Bar,
}

/// <summary>The mini player's outline (ADR-0049); with the Cover layout a Capsule is a circle.</summary>
[JsonConverter(typeof(JsonStringEnumConverter<MiniPlayerShape>))]
public enum MiniPlayerShape
{
    Rounded,
    Square,
    Capsule,
}

/// <summary>How large the mini player is (ADR-0049); Custom as the person dragged it.</summary>
[JsonConverter(typeof(JsonStringEnumConverter<MiniPlayerSize>))]
public enum MiniPlayerSize
{
    Small,
    Medium,
    Large,
    Custom,
}

/// <summary>How small and large a layout's window can be dragged.</summary>
/// <param name="Square">Its width and height stay equal (the Cover layout).</param>
public sealed record MiniWindowLimits(float MinWidth, float MinHeight, float MaxWidth, float MaxHeight, bool Square);

/// <summary>How many lines of text have room beside the cover.</summary>
[JsonConverter(typeof(JsonStringEnumConverter<MiniWindowLines>))]
public enum MiniWindowLines
{
    /// <summary>"Title · Artist" on one line.</summary>
    One,

    /// <summary>The title over the artist; the line being sung takes the artist's place while
    /// there is one.</summary>
    Two,

    /// <summary>The title, the artist, and the line being sung on its own.</summary>
    Three,
}

/// <summary>Where Close Mini Player is: the top corner at the end, the end of the row in the
/// middle of the height, or the top in the middle of the width (a circle has no corner).</summary>
[JsonConverter(typeof(JsonStringEnumConverter<MiniWindowClose>))]
public enum MiniWindowClose
{
    Corner,
    End,
    Top,
}

/// <summary>How the song's progress is drawn: a straight line along the bottom edge, or a ring
/// along the circle's edge, from the top, clockwise.</summary>
[JsonConverter(typeof(JsonStringEnumConverter<MiniWindowProgress>))]
public enum MiniWindowProgress
{
    Line,
    Ring,
}

/// <summary>The mini player's window, every length resolved (ADR-0049). Lengths are epx; text
/// sizes come before the look's text scale, which the app applies to all its text.</summary>
/// <param name="Corner">The window's corner radius; half its height for a capsule or a circle.</param>
/// <param name="Padding">From the window's edges to the cover (0 in the Cover layout).</param>
/// <param name="EndPadding">From the end edge to the lines and the buttons: Close has its room
/// there.</param>
/// <param name="Inset">The Cover layout: from the edges to the lines and the buttons over the
/// cover.</param>
/// <param name="Cover">The cover's side.</param>
/// <param name="Gap">Between the cover and the lines, and the lines and the buttons.</param>
/// <param name="Lyrics">Show the line being sung: Show Lyrics Line is on (LyricsLine) and the
/// layout has room for it.</param>
/// <param name="Play">The play button's diameter; Skip is previous' and next's, Close the close
/// button's, Glyph the size of the drawing in the first three.</param>
/// <param name="ProgressWidth">The line's thickness, or the ring's.</param>
/// <param name="ProgressInset">From the window's sides to the line's ends.</param>
/// <param name="HideAtEdge">It hides at the screen's edge (JellyfeshMethods.MiniWindowDock): the
/// setting is on and Pro is active.</param>
/// <param name="CornerScale">What it was made with, with TextScale, for
/// JellyfeshMethods.MiniWindowSized.</param>
public sealed record MiniWindow(
    MiniPlayerLayout Layout,
    MiniPlayerShape Shape,
    float Width,
    float Height,
    MiniWindowLimits Limits,
    float Corner,
    float Padding,
    float EndPadding,
    float Inset,
    float Cover,
    float CoverCorner,
    float Gap,
    MiniWindowLines Lines,
    bool Lyrics,
    bool LyricsLine,
    float Title,
    float Second,
    float Lyric,
    float Play,
    float Skip,
    float Glyph,
    float Close,
    MiniWindowClose CloseAt,
    MiniWindowProgress Progress,
    float ProgressWidth,
    float ProgressInset,
    bool HideAtEdge,
    float CornerScale,
    float TextScale);

/// <summary>A rectangle on the desktop, y downwards.</summary>
public sealed record WindowRect(float X, float Y, float Width, float Height);

/// <summary>A display: all of it, and the part windows may use (without the taskbar).</summary>
public sealed record WindowScreen(WindowRect Bounds, WindowRect Work);

/// <summary>An edge the mini player can hide at.</summary>
[JsonConverter(typeof(JsonStringEnumConverter<WindowEdge>))]
public enum WindowEdge
{
    Left,
    Right,
    Top,
}

/// <summary>Where the mini player is while it is kept at an edge
/// (JellyfeshMethods.MiniWindowDock).</summary>
/// <param name="Shown">Where it shows.</param>
/// <param name="Hidden">Where it is hidden, wholly past the edge.</param>
/// <param name="Tab">The tab at the edge that brings it back.</param>
public sealed record WindowDock(WindowEdge Edge, WindowRect Shown, WindowRect Hidden, WindowRect Tab);

[JsonConverter(typeof(JsonStringEnumConverter<ReplayGainMode>))]
public enum ReplayGainMode
{
    Off,
    Track,
    Album,
}

/// <summary>Equalizer settings: a preamp and up to ten bands.</summary>
public sealed record EqSettings(bool Enabled, float PreampDb, IReadOnlyList<EqBand> Bands);

public sealed record EqBand(BandKind Kind, float FreqHz, float GainDb, float Q, bool Enabled);

/// <summary>An equalizer preset (JellyfeshMethods.EqPresets). Id is flat, bass_boost, vocal or treble: show it
/// translated ("Flat", "Bass Boost", "Vocal", "Treble").</summary>
public sealed record EqPreset(string Id, EqSettings Settings);

[JsonConverter(typeof(JsonStringEnumConverter<BandKind>))]
public enum BandKind
{
    Peaking,
    LowShelf,
    HighShelf,
}

// ---- devices and sources --------------------------------------------------------------------

/// <summary>A sound output device. Id is stable and unique; OutputKind.Device and SetOutputDevice accept it.</summary>
public sealed record DeviceInfo(string Id, string Name, bool IsDefault, IReadOnlyList<uint> SampleRates);

/// <summary>The Devices slice. A null Selected follows the system default.</summary>
public sealed record DevicesSnapshot(ulong Version, IReadOnlyList<DeviceInfo> Devices, string? Selected);

[JsonConverter(typeof(JsonStringEnumConverter<PluginBadge>))]
public enum PluginBadge
{
    Official,
    Community,
}

/// <summary>One installed source.</summary>
/// <param name="Description">One line from the manifest, if it has one.</param>
/// <param name="SigningKey">Community packages: the fingerprint of the key that signed it.</param>
/// <param name="DisabledReason">Why it cannot be used, when the host turned it off or, for a
/// community plugin, Allow Unofficial Plugins is off.</param>
/// <param name="Attribution">Attribution its views must show, if any.</param>
/// <param name="Icon">The package's icon as a PNG file in the cache folder.</param>
/// <param name="RemotePlayback">Remote playback: the service plays on the person's own devices
/// and Jellyfesh is its remote control; its tracks start a remote session and never join the
/// queue.</param>
/// <param name="Searchable">A search of everything asks it: on, allowed, has search, and signed in
/// when it needs a sign-in. Show a "Searching…" section for each of these.</param>
public sealed record PluginSummary(
    string Id,
    string Name,
    string Version,
    string Author,
    string? Description,
    PluginBadge Badge,
    string? SigningKey,
    bool VendorPlayback,
    IReadOnlyList<string> Capabilities,
    IReadOnlyList<AuthMethod> AuthMethods,
    bool Enabled,
    string? DisabledReason,
    string? Account,
    string? Attribution,
    string SettingsSchemaJson,
    string SettingsJson,
    string? Icon,
    bool RemotePlayback = false,
    PluginKind Kind = PluginKind.Source,
    bool RequiresPro = false,
    IReadOnlyList<string>? Permissions = null,
    bool Discover = false,
    bool Details = false,
    bool Comments = false,
    bool Library = false,
    bool Download = false,
    IReadOnlyList<StreamingQuality>? Qualities = null,
    bool LocalNetwork = false,
    bool Searchable = false,
    IReadOnlyList<SourceAccount>? Accounts = null,
    IReadOnlyList<SourceOffer>? Offers = null,
    string? Update = null);

/// <summary>One thing a source gives Jellyfesh (ADR-0029): for "What {Service} gives Jellyfesh".</summary>
[JsonConverter(typeof(JsonStringEnumConverter<SourceOffer>))]
public enum SourceOffer
{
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

/// <summary>One of a source's signed-in accounts (ADR-0029): Id for SwitchAccount and SignOutAccount.</summary>
public sealed record SourceAccount(string Id, string Name, bool Active);

/// <summary>Where Settings lists a plugin: Sources, or Extensions (AI Lyrics, Customize).</summary>
[JsonConverter(typeof(JsonStringEnumConverter<PluginKind>))]
public enum PluginKind
{
    Source,
    Extension,
}

/// <summary>Where sign-ins are kept.</summary>
[JsonConverter(typeof(JsonStringEnumConverter<SecretStorage>))]
public enum SecretStorage
{
    /// <summary>The system keystore, or the store the app passed in.</summary>
    Keystore,
    /// <summary>No keystore could be reached: sign-ins last until the app quits.</summary>
    SessionOnly,
}

/// <summary>A music service the apps offer in Sources → Add a Source, listed while its official
/// plugin is installed. Command.ConnectSource connects to it.</summary>
/// <param name="Id">Stable name: jellyfin, navidrome, subsonic.</param>
/// <param name="NeedsAddress">Whether the person types the server's address (a self-hosted server).</param>
/// <param name="Address">The address set now, to fill the field with.</param>
/// <param name="AddressExample">An address to show as an example in that field.</param>
public sealed record SourcePreset(
    string Id,
    string Name,
    string Plugin,
    IReadOnlyList<AuthMethod> AuthMethods,
    bool NeedsAddress,
    string? Address,
    string? AddressExample,
    string? Account);

/// <summary>The Sources slice.</summary>
/// <param name="Presets">The services offered in Sources → Add a Source, in their order.</param>
/// <param name="SecretStorage">Whether sign-ins outlive this run.</param>
/// <param name="Unavailable">Set when online sources cannot run at all.</param>
/// <param name="AllowCommunity">Allow Unofficial Plugins is on: community plugins may run (ADR-0033).</param>
/// <param name="CommunityWarning">Turning on Allow Unofficial Plugins shows its one warning first,
/// then sends Command.AllowCommunityPlugins: true until the person accepts it once (ADR-0033).</param>
public sealed record SourcesSnapshot(
    ulong Version,
    IReadOnlyList<PluginSummary> Plugins,
    IReadOnlyList<SourcePreset> Presets,
    bool AllowCommunity,
    SecretStorage SecretStorage,
    string? Unavailable,
    bool CanInstallPlugins = true,
    string? CommunityPluginsUrl = null,
    bool CommunityWarning = false);

/// <summary>How a sign-in field is entered.</summary>
[JsonConverter(typeof(JsonStringEnumConverter<AuthFieldKind>))]
public enum AuthFieldKind
{
    Text,
    Email,
    Url,
    Number,
    CookieHeader,
}

public sealed record AuthField(
    string Name,
    string Label,
    AuthFieldKind Kind,
    bool Secret,
    bool Required,
    string? Placeholder,
    string? Help);

/// <summary>One step of a sign-in flow.</summary>
[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(AuthStep.ShowQr), "ShowQr")]
[JsonDerivedType(typeof(AuthStep.ShowCode), "ShowCode")]
[JsonDerivedType(typeof(AuthStep.OpenUrl), "OpenUrl")]
[JsonDerivedType(typeof(AuthStep.AskFields), "AskFields")]
[JsonDerivedType(typeof(AuthStep.Waiting), "Waiting")]
[JsonDerivedType(typeof(AuthStep.Done), "Done")]
[JsonDerivedType(typeof(AuthStep.Failed), "Failed")]
public abstract record AuthStep
{
    private AuthStep() { }

    /// <summary>Show Data (usually a URL) as a QR code; the core polls meanwhile.</summary>
    public sealed record ShowQr(string Data, string? Hint, long? ExpiresAtMs) : AuthStep;

    /// <summary>Show Code large, to be entered on another device (Hint says where). Qr, when set, is
    /// the page where the code goes with the code filled in (plugin API 1.5, ADR-0036): drawn as a QR
    /// code beside the code.</summary>
    public sealed record ShowCode(string Code, string Hint, long? ExpiresAtMs, string? Qr = null) : AuthStep;

    public sealed record OpenUrl(string Url) : AuthStep;

    public sealed record AskFields(IReadOnlyList<AuthField> Fields) : AuthStep;

    public sealed record Waiting(string Message) : AuthStep;

    public sealed record Done(string Account) : AuthStep;

    public sealed record Failed(string Message) : AuthStep;
}

public sealed record AuthUpdate(string Plugin, ulong Flow, AuthStep Step);

// ---- search, browse and lists ---------------------------------------------------------------

[JsonConverter(typeof(JsonStringEnumConverter<ItemKind>))]
public enum ItemKind
{
    Track,
    Album,
    Artist,
    Playlist,
    Folder,
}

/// <summary>Artwork a UI can load: a local file or a URL.</summary>
[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(ArtworkRef.File), "File")]
[JsonDerivedType(typeof(ArtworkRef.Url), "Url")]
public abstract record ArtworkRef
{
    private ArtworkRef() { }

    public sealed record File(string Path) : ArtworkRef;

    /// <summary>A URL (the Rust field is `url`).</summary>
    public sealed record Url([property: JsonPropertyName("url")] string Value) : ArtworkRef;
}

/// <summary>A search or browse result from the library or a source.</summary>
/// <param name="Link">An https link that opens the item in its service ("Open in {Service}"),
/// when its source declares one; the main action for items that cannot play here.</param>
/// <param name="ArtworkHash">Library items: the cover's hash, for ArtworkThumbnail, as TrackRow
/// and Album have it (from v0.0.10); null for sources' items, which have Artwork.</param>
public sealed record SourceItem(
    string Source,
    ItemKind Kind,
    string Id,
    string Title,
    string? Subtitle,
    string? Album,
    ulong? DurationMs,
    ArtworkRef? Artwork,
    bool Playable,
    string? UnplayableReason,
    TrackRef? Track,
    IReadOnlyList<string> AlsoIn,
    string? Link = null,
    string? ArtistId = null,
    string? AlbumId = null,
    bool Downloaded = false,
    string? ArtworkHash = null);

/// <summary>Results from one source for one search; Done on the last.</summary>
/// <param name="Items">The section for the All tab: with Merged, less what earlier sections show;
/// otherwise all its results.</param>
/// <param name="Merged">Part of the merged results; false for sources whose terms forbid merging
/// (never de-duplicated, never shown beside other rows: the All tab links to their tab).</param>
/// <param name="Groups">The source's own results kind by kind, for its tab, with Show More.</param>
public sealed record SearchUpdate(
    ulong Request,
    string Query,
    string Source,
    IReadOnlyList<SourceItem> Items,
    string? Error,
    bool Done,
    bool Merged = true,
    IReadOnlyList<SearchGroup>? Groups = null);

/// <summary>One kind of a source's search results; Next is Show More's cursor.</summary>
public sealed record SearchGroup(ItemKind Kind, IReadOnlyList<SourceItem> Items, string? Next, uint? Total);

/// <summary>More of one kind of a source's results (Command.SearchMore).</summary>
public sealed record SearchPage(
    ulong Request,
    string Query,
    string Source,
    ItemKind Kind,
    IReadOnlyList<SourceItem> Items,
    string? Next,
    string? Error);

/// <summary>One page of a source's catalogue.</summary>
public sealed record BrowseUpdate(
    ulong Request,
    string Plugin,
    string? Node,
    IReadOnlyList<SourceItem> Items,
    uint? NextPage,
    string? Error);

/// <summary>A row in a track list: what to show, and the TrackRef to queue.</summary>
/// <param name="Artwork">A source track's image URL; library rows have ArtworkHash.</param>
/// <param name="ArtworkHash">Library rows: the artwork's hash, for ArtworkThumbnail.</param>
/// <param name="Missing">The file is gone; the row cannot play.</param>
/// <param name="ArtistId">A source track: the source's id of its artist, for Go to Artist (as
/// SourceItem.ArtistId; from v0.0.9). Null for library rows and files.</param>
/// <param name="AlbumId">A source track: the source's id of its album, for Go to Album.</param>
/// <param name="Link">A source track: the https link that opens it in its service ("Open in
/// {Service}"), from its plugin's link templates as SourceItem.Link.</param>
public sealed record TrackRow(
    TrackRef Track,
    string Title,
    string? Artist,
    string? Album,
    ulong? DurationMs,
    ArtworkRef? Artwork,
    string? ArtworkHash,
    bool Favorite,
    bool Missing,
    bool Downloaded = false,
    string? ArtistId = null,
    string? AlbumId = null,
    string? Link = null);

public sealed record PlaylistSummary(
    long Id,
    string Name,
    uint EntryCount,
    ulong DurationMs,
    long UpdatedAtMs,
    string? ArtworkHash);

public sealed record PlaylistEntry(long EntryId, uint Position, TrackRow Row);

// ---- library --------------------------------------------------------------------------------

/// <summary>One audio file in the library. Missing tags are null.</summary>
public sealed record Track(
    long Id,
    string Path,
    string Title,
    string? Artist,
    string? Album,
    string? AlbumArtist,
    long? AlbumId,
    uint? TrackNo,
    uint? DiscNo,
    int? Year,
    string? Genre,
    ulong? DurationMs,
    uint? SampleRate,
    byte? Channels,
    byte? BitDepth,
    string? Codec,
    ReplayGain Replaygain,
    string? Isrc,
    bool HasEmbeddedLyrics,
    string? ArtworkHash,
    ulong FileSize,
    long MtimeNs);

public sealed record ReplayGain(float? TrackGainDb, float? TrackPeak, float? AlbumGainDb, float? AlbumPeak);

public sealed record Album(
    long Id,
    string Title,
    string? AlbumArtist,
    int? Year,
    uint TrackCount,
    string? ArtworkHash);

public sealed record Artist(long Id, string Name, uint TrackCount);

[JsonConverter(typeof(JsonStringEnumConverter<TrackSort>))]
public enum TrackSort
{
    Artist,
    Title,
    Album,
    Year,
    Duration,
    Path,
    Added,
}

/// <summary>Sort order for AlbumsSorted; unknown artists and years sort last.</summary>
[JsonConverter(typeof(JsonStringEnumConverter<AlbumSort>))]
public enum AlbumSort
{
    Title,
    Artist,
    Year,
    Added,
}

/// <summary>A page of tracks for Tracks.</summary>
public sealed record TrackQuery(
    uint Offset = 0,
    uint Limit = 100,
    TrackSort Sort = TrackSort.Artist,
    bool Descending = false,
    long? AlbumId = null,
    long? ArtistId = null);

public sealed record SearchResults(IReadOnlyList<Track> Tracks, IReadOnlyList<Album> Albums, IReadOnlyList<Artist> Artists);

public sealed record LibraryStats(
    ulong Roots,
    ulong Tracks,
    ulong Albums,
    ulong Artists,
    ulong Artwork,
    ulong TotalDurationMs,
    ulong TotalBytes);

/// <summary>When each part of the library last changed, as the library revision that change made: what
/// a list reads again after a LibraryChanged event, and what it need not. A song played changes
/// <c>Plays</c> alone, a heart <c>Favorites</c> alone.</summary>
public sealed record LibraryRevisions(
    ulong All,
    ulong Songs,
    ulong Playlists,
    ulong Favorites,
    ulong Plays);

public sealed record ScanProgress(ulong FilesSeen, ulong FilesChanged, string Current);

public sealed record ScanReport(ulong Added, ulong Updated, ulong Removed, ulong Unchanged, IReadOnlyList<ScanError> Errors);

/// <summary>A file a scan could not read, and why.</summary>
public sealed record ScanError(string Path, string Message);

/// <summary>Library scan progress.</summary>
[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(ScanStatus.Progress), "Progress")]
[JsonDerivedType(typeof(ScanStatus.Finished), "Finished")]
[JsonDerivedType(typeof(ScanStatus.Failed), "Failed")]
public abstract record ScanStatus
{
    private ScanStatus() { }

    /// <summary>Progress (the Rust field is `progress`).</summary>
    public sealed record Progress([property: JsonPropertyName("progress")] ScanProgress Value) : ScanStatus;

    public sealed record Finished(ScanReport Report) : ScanStatus;

    public sealed record Failed(string Message) : ScanStatus;
}

// ---- playback and queue ---------------------------------------------------------------------

[JsonConverter(typeof(JsonStringEnumConverter<Status>))]
public enum Status
{
    Stopped,
    Playing,
    Paused,
    Ended,
}

/// <summary>
/// A point on the playback timeline: position(now) = PositionUs + (now - AnchorMonoNs) * Rate / 1000,
/// on the clock of JellyfeshMethods.MonotonicNowNs(). Feed it to a DisplayClock.
/// </summary>
public sealed record PlaybackAnchor(
    ulong TrackGeneration,
    long PositionUs,
    ulong AnchorMonoNs,
    float Rate,
    long? DurationUs);

/// <summary>The Playback slice.</summary>
public sealed record PlaybackSnapshot(
    ulong Version,
    Status Status,
    PlaybackAnchor Anchor,
    float Volume,
    EqSettings Eq,
    ReplayGainMode ReplaygainMode,
    float PreampDb);

/// <summary>One entry in the queue; Uid is unique for the queue's whole life.</summary>
/// <param name="Link">Open in {Service}: a source song's page, from its plugin's link templates as
/// for TrackRow.Link; null for library songs and files.</param>
public sealed record QueueItem(ulong Uid, TrackRef Track, string? Link = null);

/// <summary>The Queue slice; UpNext holds at most 50 entries (QueueWindow pages the rest).</summary>
public sealed record QueueSnapshot(
    ulong Version,
    uint Len,
    uint? Position,
    QueueItem? Current,
    bool Shuffle,
    RepeatMode Repeat,
    IReadOnlyList<QueueItem> UpNext);

public sealed record HistoryEntry(TrackRef Track, long PlayedAtMs);

/// <summary>Facts about an opened track; Bitrate in bits per second when known.</summary>
public sealed record TrackInfo(string Codec, uint SampleRate, ushort Channels, long? DurationUs, bool Gapless, uint? Bitrate, uint? BitsPerSample = null);

/// <summary>What is playing, with display metadata.</summary>
/// <param name="Link">Opens the track in its service, for source tracks whose plugin declares
/// links.</param>
/// <param name="Artists">The artist line in pieces, each artist's name with the page it opens
/// (ADR-0038 §3); joined, the pieces' texts are the artist line.</param>
/// <param name="AlbumPage">The page the album opens: ItemRef.Album or ItemRef.Source (Album).</param>
public sealed record NowPlaying(
    ulong Uid,
    TrackRef Track,
    string? Path,
    string Title,
    string? Artist,
    string? Album,
    ulong? DurationMs,
    ArtworkRef? Artwork,
    TrackInfo? Format,
    string? Link = null,
    AudioFormat? Quality = null,
    IReadOnlyList<StreamingQuality>? Qualities = null,
    QualityNote? QualityNote = null,
    StreamingQuality? QualityLevel = null,
    IReadOnlyList<ArtistLink>? Artists = null,
    ItemRef? AlbumPage = null);

/// <summary>A piece of Now Playing's artist line (ADR-0038 §3): an artist's name and the page it
/// opens (ItemRef.Artist, or ItemRef.Source with ItemKind.Artist), or plain text (Page null).</summary>
public sealed record ArtistLink(string Text, ItemRef? Page);

/// <summary>Why the quality menu offers no levels; the apps word it.</summary>
[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(QualityNote.FilesPlayAsTheyAre), "FilesPlayAsTheyAre")]
[JsonDerivedType(typeof(QualityNote.SetInService), "SetInService")]
public abstract record QualityNote
{
    private QualityNote() { }

    /// <summary>"Files play as they are."</summary>
    public sealed record FilesPlayAsTheyAre : QualityNote;

    /// <summary>"Quality is set in {Service}."</summary>
    public sealed record SetInService(string Service) : QualityNote;
}

// ---- remote sessions ------------------------------------------------------------------------

[JsonConverter(typeof(JsonStringEnumConverter<RemoteDeviceKind>))]
public enum RemoteDeviceKind
{
    Computer,
    Smartphone,
    Speaker,
    Tv,
    Car,
    Other,
}

/// <summary>A device a remote source can play on.</summary>
/// <param name="Active">The device playing (or last playing) for this account.</param>
/// <param name="VolumePercent">Its volume, 0–100, when it lets Jellyfesh change it.</param>
public sealed record RemoteDevice(string Id, string Name, RemoteDeviceKind Kind, bool Active, uint? VolumePercent);

/// <summary>
/// The Remote slice: the remote session, while Jellyfesh controls a service's own player. Apps
/// show it as Now Playing instead of the engine's track while Source is set.
/// </summary>
/// <param name="Source">The source in control; null when there is no remote session.</param>
/// <param name="SourceName">That source's name, for "Playing on {device} · {source}".</param>
/// <param name="Item">The track playing, as the service reports it.</param>
/// <param name="Context">The album or playlist it plays from, when the service says.</param>
/// <param name="Anchor">Time base for the progress bar, like the playback slice's.</param>
/// <param name="Device">The device playing.</param>
/// <param name="Devices">Every device the service lists, for the device picker.</param>
/// <param name="Error">What went wrong last talking to the service, until a call succeeds.</param>
public sealed record RemoteSnapshot(
    ulong Version,
    string? Source,
    string? SourceName,
    Status Status,
    SourceItem? Item,
    SourceItem? Context,
    PlaybackAnchor Anchor,
    bool Shuffle,
    RepeatMode Repeat,
    RemoteDevice? Device,
    IReadOnlyList<RemoteDevice> Devices,
    string? Error,
    QualityNote? QualityNote = null,
    IReadOnlyList<ArtistLink>? Artists = null,
    ItemRef? AlbumPage = null);

// ---- lyrics ---------------------------------------------------------------------------------

/// <summary>One lyric document; times are milliseconds with the source offset applied.</summary>
public sealed record LyricDoc(
    string? Language,
    Timing Timing,
    int OffsetMs,
    IReadOnlyList<Agent> Agents,
    IReadOnlyList<Line> Lines,
    IReadOnlyList<AuxTrack> Tracks,
    SourceInfo Source,
    IReadOnlyDictionary<string, string> Metadata);

[JsonConverter(typeof(JsonStringEnumConverter<Timing>))]
public enum Timing
{
    Unsynced,
    Line,
    Word,
}

public sealed record Agent(string Id, string? Name, AgentKind Kind);

[JsonConverter(typeof(JsonStringEnumConverter<AgentKind>))]
public enum AgentKind
{
    Person,
    Group,
    Other,
}

public sealed record Line(
    uint Id,
    uint? StartMs,
    uint? EndMs,
    string? Agent,
    string Text,
    IReadOnlyList<Word> Words,
    IReadOnlyList<Word> Background,
    Direction Direction);

public sealed record Word(uint StartMs, uint EndMs, string Text, bool JoinsNext);

[JsonConverter(typeof(JsonStringEnumConverter<Direction>))]
public enum Direction
{
    Ltr,
    Rtl,
    Auto,
}

public sealed record AuxTrack(AuxKind Kind, string? Language, IReadOnlyDictionary<uint, AuxLine> Lines);

[JsonConverter(typeof(JsonStringEnumConverter<AuxKind>))]
public enum AuxKind
{
    Translation,
    Romanization,
}

public sealed record AuxLine(string Text, IReadOnlyList<Word> Words);

public sealed record SourceInfo(Format Format, string? Origin);

[JsonConverter(typeof(JsonStringEnumConverter<Format>))]
public enum Format
{
    Lrc,
    EnhancedLrc,
    Ttml,
    WebVtt,
    Plain,
}

/// <summary>What a line of synced lyrics is to the views: one with words, an instrumental the
/// lyrics mark (shown as dots), or only the end of the line before it (not shown).</summary>
[JsonConverter(typeof(JsonStringEnumConverter<LyricLineKind>))]
public enum LyricLineKind
{
    Words,
    Dots,
    End,
}

/// <summary>
/// Flat lookup arrays for the per-frame lyric cursor and the current line (see
/// LyricTimeline.Cursor and Place in platforms/shared/csharp). SegmentLines, PlaceLines and
/// LineEnds use uint.MaxValue for "no line" and "no end".
/// </summary>
/// <param name="LineKinds">What each line is to the views, by its index.</param>
/// <param name="PlaceStarts">Breakpoints of the places: where the lyrics stay, in the pauses too.</param>
/// <param name="PlaceLines">The line the lyrics stay at from the matching breakpoint.</param>
/// <param name="PlaceCurrent">Whether that line is the current one; false once it has dimmed.</param>
public sealed record LyricTimeline(
    IReadOnlyList<uint> LineStarts,
    IReadOnlyList<uint> LineEnds,
    IReadOnlyList<uint> SegmentStarts,
    IReadOnlyList<uint> SegmentLines,
    IReadOnlyList<uint> WordOffsets,
    IReadOnlyList<uint> WordStarts,
    IReadOnlyList<uint> WordEnds,
    IReadOnlyList<LyricLineKind> LineKinds,
    IReadOnlyList<uint> PlaceStarts,
    IReadOnlyList<uint> PlaceLines,
    IReadOnlyList<bool> PlaceCurrent,
    IReadOnlyList<bool>? WordHeld = null);

/// <summary>Where lyrics came from.</summary>
[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(LyricsSource.Sidecar), "Sidecar")]
[JsonDerivedType(typeof(LyricsSource.Embedded), "Embedded")]
[JsonDerivedType(typeof(LyricsSource.Plugin), "Plugin")]
[JsonDerivedType(typeof(LyricsSource.Made), "Made")]
public abstract record LyricsSource
{
    private LyricsSource() { }

    /// <summary>A .ttml, .lrc or .vtt file next to the audio file.</summary>
    public sealed record Sidecar(string Path) : LyricsSource;

    /// <summary>Lyrics stored in the audio file's tags.</summary>
    public sealed record Embedded : LyricsSource;

    /// <summary>The plugin with this id (its attribution is in LyricDoc.Source.Origin).</summary>
    public sealed record Plugin(string Id) : LyricsSource;

    /// <summary>Made by AI Lyrics: "Made by AI Lyrics · {Engine}". The Rust field `plugin` is
    /// PluginId here, since LyricsSource.Plugin is a sibling record.</summary>
    public sealed record Made([property: JsonPropertyName("plugin")] string PluginId, string Engine) : LyricsSource;
}

/// <summary>The Lyrics slice for the current track.</summary>
/// <param name="Estimated">The words' times are a guess (Settings.WordEstimate; ADR-0059): the lyrics have times for
/// lines only, and Now Playing › Info still says so.</param>
public sealed record LyricsSnapshot(ulong Uid, LyricDoc? Doc, LyricTimeline? Timeline, LyricsSource? Source, bool Estimated = false);

// ---- theme ----------------------------------------------------------------------------------

[JsonConverter(typeof(JsonStringEnumConverter<Appearance>))]
public enum Appearance
{
    Light,
    Dark,
}

/// <summary>One theme colour: its token name (ink.ink-90) and 8-bit sRGB with alpha as 0xRRGGBBAA.</summary>
public sealed record ThemeColor(string Name, uint Rgba);

/// <summary>Every theme colour for one hue and appearance, sorted by name.</summary>
public sealed record Theme(float Hue, Appearance Appearance, IReadOnlyList<ThemeColor> Colors);

/// <summary>The Theme slice: Misty colours from the artwork's hue, and baked backdrops.</summary>
public sealed record ThemeSnapshot(
    ulong? Uid,
    float Hue,
    bool FromArtwork,
    Theme Light,
    Theme Dark,
    string? BackdropLight,
    string? BackdropDark,
    string? BlurredCoverLight = null,
    string? BlurredCoverDark = null,
    IReadOnlyList<uint>? FluidLight = null,
    IReadOnlyList<uint>? FluidDark = null);

// ---- snapshot and events --------------------------------------------------------------------

/// <summary>Everything a UI mirrors. Each slice carries its own version.</summary>
public sealed record Snapshot(
    PlaybackSnapshot Playback,
    QueueSnapshot Queue,
    NowPlaying? NowPlaying,
    LyricsSnapshot? Lyrics,
    ThemeSnapshot? Theme,
    ulong LibraryRevision,
    bool Scanning,
    Settings Settings,
    DevicesSnapshot Devices,
    SourcesSnapshot Sources,
    bool Muted,
    RemoteSnapshot? Remote = null,
    AiLyricsSnapshot? AiLyrics = null,
    AiSortingSnapshot? AiSorting = null,
    LookSnapshot? Look = null,
    ProSnapshot? Pro = null,
    UpdateSnapshot? Update = null,
    SourceLibrarySnapshot? SourceLibrary = null,
    DownloadsSnapshot? Downloads = null,
    RadioSnapshot? Radio = null,
    TrialSnapshot? Trial = null);

/// <summary>What the core tells the listener. Slice events carry the slice as Snapshot.</summary>
[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(Event.Playback), "Playback")]
[JsonDerivedType(typeof(Event.Queue), "Queue")]
[JsonDerivedType(typeof(Event.NowPlaying), "NowPlaying")]
[JsonDerivedType(typeof(Event.Lyrics), "Lyrics")]
[JsonDerivedType(typeof(Event.Theme), "Theme")]
[JsonDerivedType(typeof(Event.Scan), "Scan")]
[JsonDerivedType(typeof(Event.LibraryChanged), "LibraryChanged")]
[JsonDerivedType(typeof(Event.PlaylistCreated), "PlaylistCreated")]
[JsonDerivedType(typeof(Event.Settings), "Settings")]
[JsonDerivedType(typeof(Event.Devices), "Devices")]
[JsonDerivedType(typeof(Event.Sources), "Sources")]
[JsonDerivedType(typeof(Event.Remote), "Remote")]
[JsonDerivedType(typeof(Event.Auth), "Auth")]
[JsonDerivedType(typeof(Event.SearchResults), "SearchResults")]
[JsonDerivedType(typeof(Event.BrowsePage), "BrowsePage")]
[JsonDerivedType(typeof(Event.Buffering), "Buffering")]
[JsonDerivedType(typeof(Event.CommandFailed), "CommandFailed")]
[JsonDerivedType(typeof(Event.Error), "Error")]
[JsonDerivedType(typeof(Event.AiLyrics), "AiLyrics")]
[JsonDerivedType(typeof(Event.AiSorting), "AiSorting")]
[JsonDerivedType(typeof(Event.Look), "Look")]
[JsonDerivedType(typeof(Event.Pro), "Pro")]
[JsonDerivedType(typeof(Event.UpdateStatus), "Update")]
[JsonDerivedType(typeof(Event.Discover), "Discover")]
[JsonDerivedType(typeof(Event.Details), "Details")]
[JsonDerivedType(typeof(Event.Comments), "Comments")]
[JsonDerivedType(typeof(Event.Artwork), "Artwork")]
[JsonDerivedType(typeof(Event.SearchPage), "SearchPage")]
[JsonDerivedType(typeof(Event.SourceLibrary), "SourceLibrary")]
[JsonDerivedType(typeof(Event.SourceLibraryPage), "SourceLibraryPage")]
[JsonDerivedType(typeof(Event.Downloads), "Downloads")]
[JsonDerivedType(typeof(Event.PlaylistImport), "PlaylistImport")]
[JsonDerivedType(typeof(Event.ForYou), "ForYou")]
[JsonDerivedType(typeof(Event.Radio), "Radio")]
[JsonDerivedType(typeof(Event.Refreshed), "Refreshed")]
[JsonDerivedType(typeof(Event.CollectionLoading), "CollectionLoading")]
[JsonDerivedType(typeof(Event.Trial), "Trial")]
public abstract record Event
{
    private Event() { }

    public sealed record Playback(PlaybackSnapshot Snapshot) : Event;

    public sealed record Queue(QueueSnapshot Snapshot) : Event;

    public sealed record NowPlaying(global::Jellyfesh.Ffi.NowPlaying? Snapshot) : Event;

    public sealed record Lyrics(LyricsSnapshot Snapshot) : Event;

    public sealed record Theme(ThemeSnapshot Snapshot) : Event;

    public sealed record Scan(ScanStatus Status) : Event;

    /// <summary>The catalogue, a playlist, a favourite or a play count changed: query lists again.</summary>
    public sealed record LibraryChanged(ulong Revision) : Event;

    /// <summary>CreatePlaylist or ImportPlaylist (the command Send returned Request for) made playlist Id.</summary>
    public sealed record PlaylistCreated(ulong Request, long Id) : Event;

    public sealed record Settings(global::Jellyfesh.Ffi.Settings Snapshot) : Event;

    public sealed record Devices(DevicesSnapshot Snapshot) : Event;

    public sealed record Sources(SourcesSnapshot Snapshot) : Event;

    /// <summary>The remote session changed.</summary>
    public sealed record Remote(RemoteSnapshot Snapshot) : Event;

    public sealed record Auth(AuthUpdate Update) : Event;

    public sealed record SearchResults(SearchUpdate Update) : Event;

    public sealed record BrowsePage(BrowseUpdate Update) : Event;

    /// <summary>A source is buffering the current track (the Rust field is `buffering`).</summary>
    public sealed record Buffering(ulong Uid, [property: JsonPropertyName("buffering")] bool Value) : Event;

    /// <summary>
    /// The command with this id (as returned by Send) failed. The Rust field is `error`; C# calls
    /// it Message because Event.Error is a member of every Event record.
    /// </summary>
    public sealed record CommandFailed(ulong Id, [property: JsonPropertyName("error")] string Message) : Event;

    /// <summary>A problem not tied to a command.</summary>
    public sealed record Error(string Message) : Event;

    public sealed record AiLyrics(AiLyricsSnapshot Snapshot) : Event;

    /// <summary>The AiSorting slice changed (ADR-0030).</summary>
    public sealed record AiSorting(AiSortingSnapshot Snapshot) : Event;

    public sealed record Look(LookSnapshot Snapshot) : Event;

    public sealed record Pro(ProSnapshot Snapshot) : Event;

    /// <summary>The Update slice changed. The Rust variant is `Update`; C# calls it UpdateStatus
    /// because Update is a member of Event.Auth, SearchResults and BrowsePage.</summary>
    public sealed record UpdateStatus(UpdateSnapshot Snapshot) : Event;

    /// <summary>A Discover page (Command.Discover).</summary>
    public sealed record Discover(DiscoverPage Page) : Event;

    /// <summary>An item's details (Command.Details).</summary>
    public sealed record Details(DetailsPage Page) : Event;

    /// <summary>A page of comments (Command.Comments).</summary>
    public sealed record Comments(CommentsPage Page) : Event;

    /// <summary>A picture asked for with SourceArtwork is cached (Ready.Path), or cannot be had (null).</summary>
    public sealed record Artwork(ArtworkReady Ready) : Event;

    /// <summary>More of one kind of a source's search results (Command.SearchMore).</summary>
    public sealed record SearchPage(global::Jellyfesh.Ffi.SearchPage Page) : Event;

    /// <summary>The SourceLibrary slice changed.</summary>
    public sealed record SourceLibrary(SourceLibrarySnapshot Snapshot) : Event;

    /// <summary>More of a source's list (Command.SourceLibraryMore).</summary>
    public sealed record SourceLibraryPage(global::Jellyfesh.Ffi.SourceLibraryPage Page) : Event;

    /// <summary>The Downloads slice changed.</summary>
    public sealed record Downloads(DownloadsSnapshot Snapshot) : Event;

    /// <summary>How a CSV import goes, and how it ended (Command.ImportPlaylist).</summary>
    public sealed record PlaylistImport(PlaylistImportUpdate Update) : Event;

    /// <summary>The ForYou slice changed.</summary>
    public sealed record ForYou(ForYouSnapshot Snapshot) : Event;

    /// <summary>The Radio slice changed (ADR-0035).</summary>
    public sealed record Radio(RadioSnapshot Snapshot) : Event;

    /// <summary>A page's Refresh ended (Request: its Command.Refresh); Message is the first part
    /// that failed (the Rust field is `error`; ADR-0044).</summary>
    public sealed record Refreshed(ulong Request, [property: JsonPropertyName("error")] string? Message) : Event;

    /// <summary>How gathering a source's list for a Shuffle goes (ADR-0044).</summary>
    public sealed record CollectionLoading(CollectionLoadingUpdate Update) : Event;

    /// <summary>The Trial slice changed (ADR-0046).</summary>
    public sealed record Trial(TrialSnapshot Snapshot) : Event;
}

/// <summary>How a source's long list loads. A Shuffle gathers every page first (ADR-0044): sent while
/// more pages are to come, and once more when the list is in or loading it stopped (Done). Any other
/// list says so only once its source keeps it waiting (Notice, ADR-0053), and from then on as a Shuffle
/// does.</summary>
/// <param name="Request">The command that loads the list (PlayCollection, EnqueueCollection…), as
/// CancelCollectionLoading takes it.</param>
/// <param name="Loaded">Songs loaded so far.</param>
/// <param name="Total">How many items the list has, when the source says.</param>
/// <param name="Limit">The most songs of the list that are loaded (5,000 for a Shuffle).</param>
/// <param name="Done">The list is in, or loading it stopped.</param>
/// <param name="Capped">The list has more than Limit songs: its first Limit are shuffled.</param>
/// <param name="Notice">Why the list is not whole yet (v0.1.2, ADR-0053). While Done is false: what it
/// waits for; Jellyfesh asks again by itself. With Done: why it ended early; the songs loaded are in the
/// queue, and after Busy and Unreachable Jellyfesh asks for the rest with the next song. Load the Rest is a
/// Refresh (of any page). Show it where the loading is shown, never as an alert (docs/busy-sources.md).</param>
public sealed record CollectionLoadingUpdate(
    ulong Request,
    uint Loaded,
    uint? Total,
    uint Limit,
    bool Done,
    bool Capped,
    ListNotice? Notice = null);

/// <summary>Why a source's list is not whole yet (v0.1.2, ADR-0053); the apps word it. Service is the
/// source's display name.</summary>
[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(ListNotice.Busy), "Busy")]
[JsonDerivedType(typeof(ListNotice.Unreachable), "Unreachable")]
[JsonDerivedType(typeof(ListNotice.Failed), "Failed")]
public abstract record ListNotice
{
    private ListNotice() { }

    /// <summary>"{Service} is busy.": it says that it is asked too often.</summary>
    public sealed record Busy(string Service) : ListNotice;

    /// <summary>"{Service} can't be reached."</summary>
    public sealed record Unreachable(string Service) : ListNotice;

    /// <summary>Something that waiting does not mend: "{Service}: {Error}".</summary>
    public sealed record Failed(string Service, string Error) : ListNotice;
}

// ---- AI Lyrics (ADR-0019) -------------------------------------------------------------------

[JsonConverter(typeof(JsonStringEnumConverter<AiLyricsMode>))]
public enum AiLyricsMode
{
    /// <summary>Whisper in the app; nothing leaves the device.</summary>
    OnDevice,
    /// <summary>The person's own provider, with their API key, after consent.</summary>
    Online,
}

/// <summary>What making lyrics would do now.</summary>
/// <param name="Engine">The engine, in the plugin's words: "Whisper Base on this device".</param>
/// <param name="UploadTo">The origin the online mode sends audio to.</param>
/// <param name="Automatic">Lyrics are made for each song that starts without synced lyrics.</param>
public sealed record AiLyricsPlan(AiLyricsMode Mode, string Engine, string? UploadTo, bool Automatic);

/// <summary>What must happen before lyrics can be made.</summary>
[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(AiLyricsNeed.Nothing), "Nothing")]
[JsonDerivedType(typeof(AiLyricsNeed.Pro), "Pro")]
[JsonDerivedType(typeof(AiLyricsNeed.SignIn), "SignIn")]
[JsonDerivedType(typeof(AiLyricsNeed.Consent), "Consent")]
[JsonDerivedType(typeof(AiLyricsNeed.Model), "Model")]
[JsonDerivedType(typeof(AiLyricsNeed.Unavailable), "Unavailable")]
public abstract record AiLyricsNeed
{
    private AiLyricsNeed() { }

    /// <summary>Ready: MakeLyrics works.</summary>
    public sealed record Nothing : AiLyricsNeed;

    /// <summary>Jellyfesh Pro is inactive: show the Pro sheet.</summary>
    public sealed record Pro : AiLyricsNeed;

    /// <summary>The online mode needs the person's API key: open AI Lyrics settings.</summary>
    public sealed record SignIn : AiLyricsNeed;

    /// <summary>Ask "Send This Song to {Origin}?" and answer with AllowAudioUpload.</summary>
    public sealed record Consent(string Origin) : AiLyricsNeed;

    /// <summary>Download this model first.</summary>
    public sealed record Model(string Id, string Name, ulong Bytes) : AiLyricsNeed;

    /// <summary>Making lyrics cannot work as set up.</summary>
    public sealed record Unavailable(string Reason) : AiLyricsNeed;
}

/// <summary>Where a lyrics job is.</summary>
[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(LyricsJobStage.Waiting), "Waiting")]
[JsonDerivedType(typeof(LyricsJobStage.ReadingAudio), "ReadingAudio")]
[JsonDerivedType(typeof(LyricsJobStage.Sending), "Sending")]
[JsonDerivedType(typeof(LyricsJobStage.Recognising), "Recognising")]
[JsonDerivedType(typeof(LyricsJobStage.TimingWords), "TimingWords")]
[JsonDerivedType(typeof(LyricsJobStage.Done), "Done")]
[JsonDerivedType(typeof(LyricsJobStage.Failed), "Failed")]
[JsonDerivedType(typeof(LyricsJobStage.Cancelled), "Cancelled")]
public abstract record LyricsJobStage
{
    private LyricsJobStage() { }

    public sealed record Waiting : LyricsJobStage;

    public sealed record ReadingAudio : LyricsJobStage;

    public sealed record Sending(string Origin) : LyricsJobStage;

    /// <summary>Fraction 0–1.</summary>
    public sealed record Recognising(float Fraction) : LyricsJobStage;

    public sealed record TimingWords : LyricsJobStage;

    public sealed record Done : LyricsJobStage;

    public sealed record Failed(string Message) : LyricsJobStage;

    public sealed record Cancelled : LyricsJobStage;
}

/// <summary>A lyrics job: Uid when made for the song playing, LibraryId when the song is in the library.</summary>
public sealed record LyricsJob(ulong Id, string Title, string? Artist, ulong? Uid, long? LibraryId, LyricsJobStage Stage);

/// <summary>Where an on-device speech model is.</summary>
[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(SpeechModelStatus.NotDownloaded), "NotDownloaded")]
[JsonDerivedType(typeof(SpeechModelStatus.Downloading), "Downloading")]
[JsonDerivedType(typeof(SpeechModelStatus.Ready), "Ready")]
[JsonDerivedType(typeof(SpeechModelStatus.Failed), "Failed")]
public abstract record SpeechModelStatus
{
    private SpeechModelStatus() { }

    public sealed record NotDownloaded : SpeechModelStatus;

    /// <summary>Fraction 0–1.</summary>
    public sealed record Downloading(float Fraction) : SpeechModelStatus;

    public sealed record Ready : SpeechModelStatus;

    public sealed record Failed(string Message) : SpeechModelStatus;
}

/// <summary>What an on-device model is good at: the apps have a line for each (docs/models.md).</summary>
[JsonConverter(typeof(JsonStringEnumConverter<ModelNote>))]
public enum ModelNote
{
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

/// <summary>An on-device speech model ("Base · 148 MB"): a row of On-Device Models (docs/models.md).</summary>
/// <param name="Name">The same in every language.</param>
/// <param name="KeptBytes">What an interrupted download left: the next one goes on from there, and DeleteSpeechModel removes it.</param>
/// <param name="Note">What it is good at: the line under its name.</param>
/// <param name="MemoryBytes">The memory it takes while it works, at its most.</param>
/// <param name="Languages">How many languages it understands.</param>
/// <param name="Language">The language it understands, a BCP 47 tag, when it is one alone.</param>
/// <param name="Recommended">The one that suits this computer or phone best ("Recommended for this device").</param>
/// <param name="InUse">Lyrics are made with it: the round mark. One of them has it, here or not.</param>
/// <param name="Next">Chosen, and used as soon as its download is done.</param>
public sealed record SpeechModelState(
    string Id,
    string Name,
    ulong Bytes,
    SpeechModelStatus State,
    ulong KeptBytes = 0,
    ModelNote? Note = null,
    ulong MemoryBytes = 0,
    uint Languages = 0,
    string? Language = null,
    bool Recommended = false,
    bool InUse = false,
    bool Next = false);

/// <summary>An origin the person allowed a plugin to send audio to.</summary>
public sealed record AudioConsent(string Plugin, string Origin);

/// <summary>The AiLyrics slice.</summary>
/// <param name="Available">Offer Create Synced Lyrics (Pro may still be needed: see Need).</param>
public sealed record AiLyricsSnapshot(
    ulong Version,
    bool Available,
    string? Plugin,
    AiLyricsPlan? Plan,
    AiLyricsNeed Need,
    IReadOnlyList<LyricsJob> Jobs,
    IReadOnlyList<SpeechModelState> Models,
    IReadOnlyList<AudioConsent> Consents);

// ---- AI Sorting (ADR-0030) ------------------------------------------------------------------

/// <summary>What songs are grouped by.</summary>
[JsonConverter(typeof(JsonStringEnumConverter<GroupBy>))]
public enum GroupBy
{
    Language,
    Singer,
    Style,
    Mood,
}

/// <summary>What decided a song's group.</summary>
[JsonConverter(typeof(JsonStringEnumConverter<GroupBasis>))]
public enum GroupBasis
{
    /// <summary>The file's tags.</summary>
    Tag,
    /// <summary>What the song's source states.</summary>
    Source,
    Lyrics,
    Title,
    /// <summary>A guess of the text model: show it as a guess.</summary>
    Model,
    /// <summary>The same singer's other songs.</summary>
    Artist,
    /// <summary>The song's artist (Singer).</summary>
    Metadata,
}

/// <summary>One song of a group.</summary>
/// <param name="Position">Its position in the collection.</param>
/// <param name="Entry">Its playlist entry, for a Jellyfesh playlist.</param>
/// <param name="Confidence">0–1.</param>
public sealed record GroupedSong(uint Position, TrackRef Track, long? Entry, GroupBasis Basis, float Confidence);

/// <summary>One group. The apps word Key: a BCP 47 language (zxx Instrumental, und Unknown Language), a style key (und Unknown Style), a mood (calm, upbeat, sad, romantic, unclear, zxx, no-lyrics), or a singer (empty: Unknown Singer); Name for singers and tags as written. For any grouping, not-sorted (last): songs whose source keeps them out of AI, Name the sources' names (Not Sorted, "{name} doesn't allow its songs to be used with AI.").</summary>
public sealed record SongGroup(string Key, string? Name, IReadOnlyList<GroupedSong> Songs);

/// <summary>Where a grouping is.</summary>
[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(GroupingState.Running), "Running")]
[JsonDerivedType(typeof(GroupingState.Done), "Done")]
[JsonDerivedType(typeof(GroupingState.Failed), "Failed")]
[JsonDerivedType(typeof(GroupingState.Cancelled), "Cancelled")]
public abstract record GroupingState
{
    private GroupingState() { }

    /// <summary>"Sorting… 42%".</summary>
    public sealed record Running(float Progress) : GroupingState;

    public sealed record Done : GroupingState;

    public sealed record Failed(string Message) : GroupingState;

    public sealed record Cancelled : GroupingState;
}

/// <summary>The current grouping.</summary>
/// <param name="CanSortPlaylist">Offer Sort Playlist.</param>
/// <param name="CanMakePlaylists">Offer Make a Playlist for Each Group.</param>
/// <param name="Groups">Largest first, the special groups last.</param>
public sealed record Grouping(
    ulong Id,
    Collection Collection,
    GroupBy By,
    GroupingState State,
    bool CanSortPlaylist,
    bool CanMakePlaylists,
    IReadOnlyList<SongGroup> Groups);

/// <summary>What grouping by one facet needs first.</summary>
[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(AiSortingNeed.Nothing), "Nothing")]
[JsonDerivedType(typeof(AiSortingNeed.Pro), "Pro")]
[JsonDerivedType(typeof(AiSortingNeed.Model), "Model")]
[JsonDerivedType(typeof(AiSortingNeed.Unavailable), "Unavailable")]
public abstract record AiSortingNeed
{
    private AiSortingNeed() { }

    public sealed record Nothing : AiSortingNeed;

    /// <summary>Jellyfesh Pro is inactive: show the Pro sheet.</summary>
    public sealed record Pro : AiSortingNeed;

    /// <summary>Download this text model first (DownloadTextModel).</summary>
    public sealed record Model(string Id, string Name, ulong Bytes) : AiSortingNeed;

    public sealed record Unavailable(string Reason) : AiSortingNeed;
}

/// <summary>One facet and what it needs.</summary>
public sealed record AiSortingFacet(GroupBy By, AiSortingNeed Need);

/// <summary>Where a text model is.</summary>
[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(TextModelStatus.NotDownloaded), "NotDownloaded")]
[JsonDerivedType(typeof(TextModelStatus.Downloading), "Downloading")]
[JsonDerivedType(typeof(TextModelStatus.Ready), "Ready")]
[JsonDerivedType(typeof(TextModelStatus.Failed), "Failed")]
public abstract record TextModelStatus
{
    private TextModelStatus() { }

    public sealed record NotDownloaded : TextModelStatus;

    public sealed record Downloading(float Fraction) : TextModelStatus;

    public sealed record Ready : TextModelStatus;

    public sealed record Failed(string Message) : TextModelStatus;
}

/// <summary>A text model ("Granite Multilingual · 70 MB"): a row of On-Device Models, as <see cref="SpeechModelState"/>.</summary>
/// <param name="InUse">Songs are sorted with it.</param>
public sealed record TextModelState(
    string Id,
    string Name,
    ulong Bytes,
    TextModelStatus State,
    ulong KeptBytes = 0,
    ModelNote? Note = null,
    ulong MemoryBytes = 0,
    uint Languages = 0,
    string? Language = null,
    bool Recommended = false,
    bool InUse = false,
    bool Next = false);

/// <summary>The name the app worded for one group's playlist.</summary>
public sealed record GroupName(string Group, string Name);

/// <summary>The AiSorting slice.</summary>
/// <param name="Available">Offer Sort… (Pro may still be needed: see Facets).</param>
/// <param name="Engine">"Granite Multilingual on this device".</param>
/// <param name="Facets">Language, Singer, Style and Mood, each with what it needs.</param>
public sealed record AiSortingSnapshot(
    ulong Version,
    bool Available,
    string? Plugin,
    string? Engine,
    IReadOnlyList<AiSortingFacet> Facets,
    IReadOnlyList<TextModelState> Models,
    Grouping? Grouping);

// ---- the look (ADR-0020) --------------------------------------------------------------------

[JsonConverter(typeof(JsonStringEnumConverter<Typeface>))]
public enum Typeface
{
    System,
    Rounded,
    Serif,
    Mono,
}

[JsonConverter(typeof(JsonStringEnumConverter<Density>))]
public enum Density
{
    Compact,
    Standard,
    Roomy,
}

[JsonConverter(typeof(JsonStringEnumConverter<LyricsWeight>))]
public enum LyricsWeight
{
    Regular,
    Medium,
    Semibold,
    Bold,
    Heavy,
}

/// <summary>The colour of the sung part of lyrics.</summary>
[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(LyricsHighlight.Artwork), "Artwork")]
[JsonDerivedType(typeof(LyricsHighlight.Accent), "Accent")]
[JsonDerivedType(typeof(LyricsHighlight.Custom), "Custom")]
public abstract record LyricsHighlight
{
    private LyricsHighlight() { }

    public sealed record Artwork : LyricsHighlight;

    public sealed record Accent : LyricsHighlight;

    /// <summary>0xRRGGBB.</summary>
    public sealed record Custom(uint Rgb) : LyricsHighlight;
}

[JsonConverter(typeof(JsonStringEnumConverter<Place>))]
public enum Place
{
    Home,
    Albums,
    Artists,
    Songs,
    Playlists,
    Favourites,
    Search,
    Sources,
}

[JsonConverter(typeof(JsonStringEnumConverter<HomeSection>))]
public enum HomeSection
{
    Summary,
    RecentlyAdded,
    RecentlyPlayed,
    MostPlayed,
    Favourites,
}

[JsonConverter(typeof(JsonStringEnumConverter<NowPlayingLayout>))]
public enum NowPlayingLayout
{
    Stage,
    Artwork,
    Lyrics,
}

[JsonConverter(typeof(JsonStringEnumConverter<MiniPlayerStyle>))]
public enum MiniPlayerStyle
{
    Bar,
    Compact,
    Floating,
}

/// <summary>The Look slice: every value resolved (ADR-0020 §2); with Customized false, the
/// Luminous defaults, except Vinyl. Lyrics have no glow (ADR-0038 §1).</summary>
/// <param name="Vinyl">Now Playing's artwork as a turning record (ADR-0038 §4): Settings.Vinyl
/// while Pro is active; false without Pro, when the vinyl button opens the Pro sheet.</param>
/// <param name="MiniWindow">The mini player's window (ADR-0049): Settings.MiniPlayer's layout,
/// shape and size with this look's corners and text size.</param>
/// <param name="Shortcuts">The app's shortcut keys (ADR-0052): every command, in the order to list
/// them, with the keys it has now. Always filled; Customize's Shortcut Keys change them while Pro is
/// active.</param>
/// <param name="LyricsTypeface">The lyrics' typeface (ADR-0059): what Settings.LyricsFont names, else the
/// interface's. For everyone, Pro or not.</param>
/// <param name="LyricsFontFamily">The lyrics' font family, the same way; null draws LyricsTypeface.</param>
public sealed record LookSnapshot(
    ulong Version,
    float CornerScale,
    float Glass,
    float Aurora,
    Typeface Typeface,
    float TextScale,
    Density Density,
    LyricsWeight LyricsWeight,
    LyricsHighlight LyricsHighlight,
    IReadOnlyList<Place> Sidebar,
    IReadOnlyList<HomeSection> Home,
    NowPlayingLayout NowPlaying,
    MiniPlayerStyle MiniPlayer,
    bool Customized,
    string? Plugin,
    string? FontFamily = null,
    GlassStyle GlassStyle = GlassStyle.Standard,
    GlassRecipe? GlassRecipe = null,
    NowPlayingBackground Backdrop = NowPlayingBackground.Artwork,
    FluidSpec? Fluid = null,
    bool Vinyl = false,
    MiniWindow? MiniWindow = null,
    IReadOnlyList<Shortcut>? Shortcuts = null,
    Typeface LyricsTypeface = Typeface.System,
    string? LyricsFontFamily = null);

// ---- shortcut keys (ADR-0052) ---------------------------------------------------------------

/// <summary>Something a key can do, in the order lists and settings show them. The app does it and
/// names it in its own words.</summary>
[JsonConverter(typeof(JsonStringEnumConverter<ShortcutCommand>))]
public enum ShortcutCommand
{
    PlayPause,
    Stop,
    Next,
    Previous,

    /// <summary>5 seconds on.</summary>
    SkipForward,

    /// <summary>5 seconds back.</summary>
    SkipBack,
    VolumeUp,
    VolumeDown,
    Mute,
    Shuffle,

    /// <summary>The next repeat mode.</summary>
    Repeat,

    /// <summary>The heart of the song playing: add it to Favourites, or take it out.</summary>
    Like,

    /// <summary>Show Now Playing, or hide it.</summary>
    NowPlaying,

    /// <summary>Now Playing's lyrics.</summary>
    Lyrics,

    /// <summary>Now Playing's queue (Up Next).</summary>
    Queue,

    /// <summary>Show Translations.</summary>
    Translations,
    DesktopLyrics,
    MiniPlayer,

    /// <summary>Refresh the page shown.</summary>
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

/// <summary>Where a command belongs in a list of them.</summary>
[JsonConverter(typeof(JsonStringEnumConverter<ShortcutGroup>))]
public enum ShortcutGroup
{
    Playback,
    View,
    Go,
}

/// <summary>A key, with the modifiers held, as the app shows it.</summary>
/// <param name="Text">The text that is stored ("Ctrl+Shift+K"), the same on every platform.</param>
/// <param name="Caps">The key caps to show, in order ("Ctrl", "Shift", "K"). Only "Space" is a word
/// to translate.</param>
/// <param name="Cmd">The Windows key; no command has one with it here.</param>
/// <param name="Key">The key without its modifiers: the character it types (a capital letter, ","),
/// or its name ("Space", "Left", "F5").</param>
/// <param name="WhileTyping">The app acts on it while a text field has the focus too.</param>
public sealed record ShortcutChord(
    string Text,
    IReadOnlyList<string> Caps,
    bool Ctrl,
    bool Cmd,
    bool Alt,
    bool Shift,
    string Key,
    bool WhileTyping);

/// <summary>A command and the keys it has now.</summary>
/// <param name="Chords">The keys, the one to show first; empty when it has none. No key is in two
/// commands.</param>
/// <param name="Changed">They are not the platform's own.</param>
public sealed record Shortcut(
    ShortcutCommand Command,
    ShortcutGroup Group,
    IReadOnlyList<ShortcutChord> Chords,
    bool Changed);

/// <summary>A key press as the app reports it (JellyfeshCore.ShortcutFor, ShortcutChoice.Press):
/// what the key is, not what it means.</summary>
/// <param name="Key">The key: the character it types on the person's layout without any modifier
/// ("k", "ö", ","), or its name ("Space", "Left", "F5", "Escape"; also a modifier's,
/// "Shift").</param>
/// <param name="Cmd">The Windows key.</param>
/// <param name="Shifted">The character it types with Shift, or empty when the app cannot
/// tell.</param>
/// <param name="Latin">The character it types on a layout with Latin letters, or empty.</param>
public sealed record PressedKey(
    string Key,
    bool Ctrl = false,
    bool Cmd = false,
    bool Alt = false,
    bool Shift = false,
    string Shifted = "",
    string Latin = "");

/// <summary>A shortcut setting's row in a plugin's settings form
/// (JellyfeshCore.PluginShortcuts).</summary>
/// <param name="Setting">The setting's name in the plugin's schema.</param>
/// <param name="Shortcut">Its command, with the keys it has with the form's settings.</param>
public sealed record ShortcutRow(string Setting, Shortcut Shortcut);

/// <summary>What the person does with a command's key in that form
/// (JellyfeshCore.ChooseShortcut).</summary>
[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(ShortcutChoice.Press), "Press")]
[JsonDerivedType(typeof(ShortcutChoice.NoKey), "NoKey")]
[JsonDerivedType(typeof(ShortcutChoice.Reset), "Reset")]
public abstract record ShortcutChoice
{
    private ShortcutChoice() { }

    /// <summary>They pressed a key while its recorder listens. Every press goes to the core, Esc and
    /// Backspace too.</summary>
    public sealed record Press(PressedKey Key) : ShortcutChoice;

    /// <summary>No key.</summary>
    public sealed record NoKey : ShortcutChoice;

    /// <summary>The platform's keys again.</summary>
    public sealed record Reset : ShortcutChoice;
}

/// <summary>A setting to change: its name in the plugin's schema and its new value.</summary>
public sealed record ShortcutChange(string Setting, string Value);

/// <summary>What comes of a ShortcutChoice.</summary>
[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(ShortcutAnswer.Waiting), "Waiting")]
[JsonDerivedType(typeof(ShortcutAnswer.Cancelled), "Cancelled")]
[JsonDerivedType(typeof(ShortcutAnswer.Done), "Done")]
[JsonDerivedType(typeof(ShortcutAnswer.InUse), "InUse")]
[JsonDerivedType(typeof(ShortcutAnswer.Refused), "Refused")]
public abstract record ShortcutAnswer
{
    private ShortcutAnswer() { }

    /// <summary>Only modifier keys are down: go on listening.</summary>
    public sealed record Waiting : ShortcutAnswer;

    /// <summary>Esc: stop listening and change nothing.</summary>
    public sealed record Cancelled : ShortcutAnswer;

    /// <summary>Fine: stop listening and make these changes (none when it was so already).</summary>
    public sealed record Done(IReadOnlyList<ShortcutChange> Changes) : ShortcutAnswer;

    /// <summary>Another command has the key: stop listening and offer Replace, which makes these
    /// changes.</summary>
    public sealed record InUse(ShortcutChord Chord, ShortcutCommand By, IReadOnlyList<ShortcutChange> Changes)
        : ShortcutAnswer;

    /// <summary>The command cannot have the key: say why and go on listening. No chord for an
    /// unknown key.</summary>
    public sealed record Refused(ShortcutChord? Chord, ShortcutRefusal Reason) : ShortcutAnswer;
}

/// <summary>Why a command cannot have a key.</summary>
[JsonConverter(typeof(JsonStringEnumConverter<ShortcutRefusal>))]
public enum ShortcutRefusal
{
    /// <summary>Not a key that can be told from others.</summary>
    UnknownKey,

    /// <summary>Text fields copy, paste, select, undo or delete with it.</summary>
    TextEditing,

    /// <summary>It moves around in the app: Tab, Enter, Esc, the arrows and the page keys
    /// alone.</summary>
    Navigation,

    /// <summary>The system uses it: Alt+F4, the Windows key.</summary>
    System,

    /// <summary>The browser uses it (Jellyfesh Web only).</summary>
    Browser,

    /// <summary>The app has it for something that keeps its key.</summary>
    App,
}

// ---- Jellyfesh Pro (ADR-0021, ADR-0032) -----------------------------------------------------

/// <summary>Where Pro comes from.</summary>
[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(ProSource.None), "None")]
[JsonDerivedType(typeof(ProSource.Preview), "Preview")]
[JsonDerivedType(typeof(ProSource.Store), "Store")]
[JsonDerivedType(typeof(ProSource.Code), "Code")]
[JsonDerivedType(typeof(ProSource.Account), "Account")]
public abstract record ProSource
{
    private ProSource() { }

    public sealed record None : ProSource;

    /// <summary>"Pro features are free in this preview build."</summary>
    public sealed record Preview : ProSource;

    /// <summary>"Jellyfesh Pro · Purchased" (the Rust field is `store`).</summary>
    public sealed record Store([property: JsonPropertyName("store")] global::Jellyfesh.Ffi.Store Value) : ProSource;

    /// <summary>A code, whose last group is Suffix; ProSnapshot.Code has its status.</summary>
    public sealed record Code(string Suffix) : ProSource;

    /// <summary>The account this device is signed in to; ProSnapshot.Account has its status.</summary>
    public sealed record Account(string Name) : ProSource;
}

/// <summary>What the apps show about the code kept on this device (ADR-0032 §5).</summary>
[JsonConverter(typeof(JsonStringEnumConverter<CodeState>))]
public enum CodeState
{
    /// <summary>"Pro is on · code …-{suffix} · checked today" (or "checked {date}").</summary>
    On,

    /// <summary>"Checking your code…".</summary>
    Checking,

    /// <summary>"Couldn't check your code; Pro stays on until {date}." (UntilMs).</summary>
    Unchecked,

    /// <summary>Pro is paused, saying why (Problem).</summary>
    Paused,

    /// <summary>"This code was removed, so Pro is off."</summary>
    Removed,

    /// <summary>"This code expired on {date}, so Pro is off." (ExpiresMs, ADR-0043 §4).</summary>
    Expired,

    /// <summary>"This device was signed out of this code, so Pro is off." (ADR-0043 §3).</summary>
    SignedOut,
}

/// <summary>Why a check of the code could not answer.</summary>
[JsonConverter(typeof(JsonStringEnumConverter<CodeProblem>))]
public enum CodeProblem
{
    Offline,
    Unavailable,
    Invalid,
}

/// <summary>The code kept on this device and what its checks said.</summary>
/// <param name="Suffix">The code's last group: "code …-ABCDE".</param>
/// <param name="CheckedAtMs">The last successful check, ms since the epoch.</param>
/// <param name="UntilMs">While Unchecked (or Checking after it): when Pro pauses.</param>
/// <param name="Problem">While Unchecked or Paused (or Checking after them): why.</param>
/// <param name="CheckAtLaunch">The controller's switch: codes are checked at every launch.</param>
/// <param name="ExpiresMs">When the code stops working, if it has an expiry (ADR-0043 §4).</param>
/// <param name="SignedIn">This device is signed in with the Pro server (ADR-0043).</param>
public sealed record ProCodeStatus(
    string Suffix,
    CodeState State,
    long CheckedAtMs,
    long? UntilMs,
    CodeProblem? Problem,
    bool CheckAtLaunch,
    long? ExpiresMs = null,
    bool SignedIn = false);

/// <summary>Why Enter Code refused a code (the apps word it).</summary>
[JsonConverter(typeof(JsonStringEnumConverter<CodeError>))]
public enum CodeError
{
    Malformed,
    NotListed,
    Offline,
    Unavailable,
    Invalid,

    /// <summary>The code is signed in on as many devices as it allows (ProSnapshot.DevicesInUse).</summary>
    Limit,

    /// <summary>The code's expiry has passed.</summary>
    Expired,

    /// <summary>This device is signed in to an account whose Pro works, and the code belongs to
    /// another account (ADR-0057).</summary>
    Taken,
}

/// <summary>The offer to sign this device in with the Jellyfesh Pro server (ADR-0054): there is one,
/// and this device isn't signed in with it. Nothing is sent to it before
/// Command.SignInDevice.</summary>
/// <param name="UntilMs">When Pro pauses unless this device signs in, ms since the epoch.</param>
/// <param name="Needed">Pro is paused until this device signs in: "Pro is paused: sign in this
/// device to use your code."</param>
/// <param name="Prompt">The person hasn't seen the offer: show it now, by itself, until Sign In This
/// Device or Not Now (Command.PutOffSignIn).</param>
/// <param name="SigningIn">The sign-in is running: Sign In This Device reads "Signing In…".</param>
/// <param name="Error">Why the last try didn't sign this device in, worded as Enter Code's.</param>
/// <param name="DevicesInUse">With Error Limit: how many devices the code is signed in on.</param>
/// <param name="CodeNeeded">The code isn't in the keystore any more: open Enter Code, which signs
/// this device in.</param>
public sealed record ProSignIn(
    long UntilMs,
    bool Needed,
    bool Prompt,
    bool SigningIn,
    CodeError? Error,
    uint? DevicesInUse,
    bool CodeNeeded);

/// <summary>The Pro slice; Stores are the stores this build can sell Pro in.</summary>
/// <param name="Codes">Codes work in this build: show Enter Code… (false in App Store and Google
/// Play builds).</param>
/// <param name="Code">The code kept on this device, if one was entered.</param>
/// <param name="Entering">Enter Code is reading the list: Activate reads "Checking…".</param>
/// <param name="CodeError">Why the last code entered was refused.</param>
/// <param name="DevicesInUse">With CodeError Limit: how many devices the code is signed in on.</param>
/// <param name="SignsIn">Entering a code signs this device in with the Jellyfesh Pro server
/// (ADR-0043): Settings and Enter Code say what that sends.</param>
/// <param name="SignIn">The offer to sign this device in with it (ADR-0054), while there is
/// one.</param>
/// <param name="Accounts">This build can sign in to accounts (ADR-0057): show Sign In… before Enter
/// Code….</param>
/// <param name="Account">The account this device is signed in to, or was until the server said
/// otherwise. A code may be kept beside it: Source says which one gives Pro.</param>
/// <param name="AccountTask">What is being done with accounts now.</param>
/// <param name="AccountError">Why the last thing done with accounts failed, until the next try or
/// Command.ForgetAccountError.</param>
/// <param name="AccountWaitMs">With AccountError TooManyTries: how long to wait, in ms.</param>
/// <param name="AccountDevices">The devices the account is signed in on, the last used first: after
/// Command.LoadAccountDevices, and with AccountError Limit, when one of them has to go for this
/// one.</param>
/// <param name="SignUp">Who makes accounts, once the server said it (Command.LookForAccounts).</param>
public sealed record ProSnapshot(
    ulong Version,
    bool Active,
    ProSource Source,
    bool Preview,
    IReadOnlyList<Store> Stores,
    bool Codes,
    ProCodeStatus? Code,
    bool Entering,
    CodeError? CodeError,
    uint? DevicesInUse = null,
    bool SignsIn = false,
    ProSignIn? SignIn = null,
    bool Accounts = false,
    ProAccount? Account = null,
    AccountTask? AccountTask = null,
    AccountError? AccountError = null,
    long? AccountWaitMs = null,
    IReadOnlyList<AccountDevice>? AccountDevices = null,
    SignUp? SignUp = null);

/// <summary>The account this device is signed in to (ADR-0057), and what its checks said. The words
/// are in docs/accounts.md.</summary>
/// <param name="CheckedAtMs">When the server last answered for it, ms since the epoch.</param>
/// <param name="UntilMs">While Unchecked (or Checking after it): when Pro pauses.</param>
/// <param name="Problem">Why the last check failed, until one succeeds; null while On or
/// SignedOut.</param>
/// <param name="ExpiresMs">When the account's Pro ends; while Expired, when it ended. Null: it has no
/// end.</param>
/// <param name="Devices">How many devices are signed in, this one among them.</param>
/// <param name="Limit">How many may be; null: any number.</param>
/// <param name="FromCode">Its Pro comes from a code that is joined to it.</param>
/// <param name="TemporaryPassword">The seller made its password: ask the person to choose their
/// own.</param>
public sealed record ProAccount(
    string Name,
    AccountState State,
    long CheckedAtMs,
    long? UntilMs,
    CodeProblem? Problem,
    long? ExpiresMs,
    uint Devices,
    uint? Limit,
    bool FromCode,
    bool TemporaryPassword);

/// <summary>How the account this device is signed in to stands.</summary>
[JsonConverter(typeof(JsonStringEnumConverter<AccountState>))]
public enum AccountState
{
    /// <summary>Signed in, and its Pro works.</summary>
    On,

    /// <summary>Signed in, and the account has no Pro.</summary>
    NoPro,

    /// <summary>A check is running and the account is not On.</summary>
    Checking,

    /// <summary>The last check failed; Pro stays on until UntilMs.</summary>
    Unchecked,

    /// <summary>Checks have failed for 14 days: Pro is paused, saying why (Problem).</summary>
    Paused,

    /// <summary>The account's Pro ended (ExpiresMs).</summary>
    Expired,

    /// <summary>This device was signed out of the account, which may be gone: the person signs in
    /// again.</summary>
    SignedOut,
}

/// <summary>A device that is signed in to the account, or with its code.</summary>
/// <param name="Id">For SignOutAccountDevices and SignInAccount.InsteadOf; never shown.</param>
/// <param name="Platform">macos, windows, linux, android or web.</param>
/// <param name="Os">"macOS 15.2"; may be empty.</param>
/// <param name="Model">"Mac14,2", "Chrome 131"; may be empty.</param>
/// <param name="App">The Jellyfesh version it has; may be empty.</param>
/// <param name="FirstMs">When it first signed in, ms since the epoch.</param>
/// <param name="LastMs">When it was last used.</param>
/// <param name="ThisDevice">It is this device.</param>
public sealed record AccountDevice(
    string Id,
    string Platform,
    string Os,
    string Model,
    string App,
    long FirstMs,
    long LastMs,
    bool ThisDevice);

/// <summary>What is being done with accounts.</summary>
[JsonConverter(typeof(JsonStringEnumConverter<AccountTask>))]
public enum AccountTask
{
    LookingUp,
    SigningIn,
    Making,
    ChangingPassword,
    LoadingDevices,

    /// <summary>Other devices are being signed out.</summary>
    SigningOut,
    Deleting,
}

/// <summary>Why it wasn't done. The apps word them (docs/accounts.md).</summary>
[JsonConverter(typeof(JsonStringEnumConverter<AccountError>))]
public enum AccountError
{
    /// <summary>This can't be a name: 3 to 64 letters, digits and . _ - @ +, without spaces.</summary>
    Name,

    /// <summary>This can't be a password: it has fewer than 8 characters (or more than 128).</summary>
    Password,

    /// <summary>The name or the password is wrong: never which.</summary>
    Wrong,

    /// <summary>Another account has the name.</summary>
    Taken,

    /// <summary>Only the seller makes accounts.</summary>
    Closed,

    /// <summary>An account is made only with a code.</summary>
    CodeNeeded,

    /// <summary>The code can't be used for an account.</summary>
    CodeInvalid,

    /// <summary>The code belongs to another account.</summary>
    CodeTaken,

    /// <summary>The account is signed in on as many devices as it allows
    /// (ProSnapshot.AccountDevices).</summary>
    Limit,

    /// <summary>The seller blocked the account.</summary>
    Blocked,

    /// <summary>Too many tries (ProSnapshot.AccountWaitMs).</summary>
    TooManyTries,

    /// <summary>The server takes no more accounts now.</summary>
    Full,

    /// <summary>No Jellyfesh Pro server is known that has accounts: a code still works.</summary>
    NoServer,

    /// <summary>The server could not be reached.</summary>
    Offline,

    /// <summary>The server gave no answer.</summary>
    Unavailable,

    /// <summary>The answer did not verify: an update may help.</summary>
    Invalid,
}

/// <summary>Who makes accounts, as the seller chose.</summary>
[JsonConverter(typeof(JsonStringEnumConverter<SignUp>))]
public enum SignUp
{
    /// <summary>Anyone: Make an Account, with a code or without.</summary>
    Open,

    /// <summary>Whoever has a code: Make an Account asks for one, unless one is kept on this
    /// device.</summary>
    WithCode,

    /// <summary>Only the seller: no Make an Account.</summary>
    Closed,
}

// ---- updates (ADR-0021 §5) ------------------------------------------------------------------

/// <summary>A newer release and its page.</summary>
public sealed record UpdateInfo(string Version, string Url);

/// <summary>The Update slice: Supported for direct downloads.</summary>
public sealed record UpdateSnapshot(
    ulong Version,
    bool Supported,
    bool Checking,
    UpdateInfo? Available,
    long? LastCheckedMs,
    bool Auto,
    string? Error);

// ---- Discover, details and comments (ADR-0022) ----------------------------------------------

[JsonConverter(typeof(JsonStringEnumConverter<ShelfStyle>))]
public enum ShelfStyle
{
    Row,
    Grid,
    Chart,
}

/// <summary>One shelf of a Discover page; More is a node to browse for See All.</summary>
public sealed record Shelf(string Id, string Title, ShelfStyle Style, IReadOnlyList<SourceItem> Items, string? More);

/// <summary>A Discover page.</summary>
public sealed record DiscoverPage(ulong Request, string Source, IReadOnlyList<Shelf> Shelves, string? Error);

/// <summary>What a fact is; the apps word the keys.</summary>
[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(FactKey.Version), "Version")]
[JsonDerivedType(typeof(FactKey.Genre), "Genre")]
[JsonDerivedType(typeof(FactKey.Language), "Language")]
[JsonDerivedType(typeof(FactKey.Released), "Released")]
[JsonDerivedType(typeof(FactKey.Label), "Label")]
[JsonDerivedType(typeof(FactKey.Composer), "Composer")]
[JsonDerivedType(typeof(FactKey.Lyricist), "Lyricist")]
[JsonDerivedType(typeof(FactKey.Arranger), "Arranger")]
[JsonDerivedType(typeof(FactKey.Producer), "Producer")]
[JsonDerivedType(typeof(FactKey.Popularity), "Popularity")]
[JsonDerivedType(typeof(FactKey.Quality), "Quality")]
[JsonDerivedType(typeof(FactKey.Isrc), "Isrc")]
[JsonDerivedType(typeof(FactKey.Disc), "Disc")]
[JsonDerivedType(typeof(FactKey.Track), "Track")]
[JsonDerivedType(typeof(FactKey.Other), "Other")]
public abstract record FactKey
{
    private FactKey() { }

    public sealed record Version : FactKey;

    public sealed record Genre : FactKey;

    public sealed record Language : FactKey;

    public sealed record Released : FactKey;

    public sealed record Label : FactKey;

    public sealed record Composer : FactKey;

    public sealed record Lyricist : FactKey;

    public sealed record Arranger : FactKey;

    public sealed record Producer : FactKey;

    public sealed record Popularity : FactKey;

    public sealed record Quality : FactKey;

    public sealed record Isrc : FactKey;

    public sealed record Disc : FactKey;

    public sealed record Track : FactKey;

    /// <summary>The service's own label (the Rust field `label`; Text here, since FactKey.Label is
    /// a sibling record).</summary>
    public sealed record Other([property: JsonPropertyName("label")] string Text) : FactKey;
}

public sealed record Fact(FactKey Key, string Value);

/// <summary>How good what plays is, as the core judges it (the apps word it).</summary>
[JsonConverter(typeof(JsonStringEnumConverter<QualityLabel>))]
public enum QualityLabel
{
    HiResLossless,
    Lossless,
    High,
    Standard,
}

/// <summary>The format of what plays or of a file.</summary>
public sealed record AudioFormat(
    string? Codec,
    uint? SampleRateHz,
    uint? BitDepth,
    uint? Channels,
    uint? BitrateKbps,
    bool? Lossless,
    QualityLabel? Quality);

/// <summary>ReplayGain values: gains in dB, peaks as linear amplitude.</summary>
public sealed record ReplayGainValues(float? TrackGainDb, float? TrackPeak, float? AlbumGainDb, float? AlbumPeak);

/// <summary>Technical information about a file or a stream.</summary>
public sealed record TechnicalInfo(
    AudioFormat Format,
    string? Container,
    ulong? FileSizeBytes,
    ulong? DurationMs,
    ReplayGainValues? Replaygain,
    string? Path);

/// <summary>An item's details (Event.Details).</summary>
/// <param name="Image">A large cover or an artist photo: a cached file, or a URL for SourceArtwork.</param>
public sealed record DetailsPage(
    ulong Request,
    ItemRef Item,
    string Title,
    string? Subtitle,
    string? Description,
    ArtworkRef? Image,
    IReadOnlyList<Fact> Facts,
    TechnicalInfo? Technical,
    ulong? CommentCount,
    string? Attribution,
    string? Error);

/// <summary>A comment on a source item; TimeMs in ms since the epoch.</summary>
public sealed record CommentEntry(
    string Id,
    string Author,
    ArtworkRef? Avatar,
    string Text,
    ulong? Likes,
    long? TimeMs,
    ulong? Replies);

/// <summary>A page of comments; ask for Next with Command.Comments.</summary>
public sealed record CommentsPage(
    ulong Request,
    ItemRef Item,
    IReadOnlyList<CommentEntry> Hot,
    IReadOnlyList<CommentEntry> Comments,
    ulong? Total,
    string? Next,
    string? Attribution,
    string? Error);

/// <summary>A source picture fetched into the artwork cache; Path null when it cannot be had.</summary>
public sealed record ArtworkReady(string Url, uint SizePx, string? Path);

/// <summary>What the lyrics bar shows at a time (JellyfeshMethods.LyricsBar): the line, the next
/// line, each word's progress (0–1) and, for lines without word timing, the line's progress;
/// whether the line is the current one (false once it has dimmed in a long pause) and whether it
/// is an instrumental, shown as dots.</summary>
public sealed record LyricsBar(
    uint? Line,
    uint? Next,
    IReadOnlyList<float> Words,
    float LineProgress,
    bool Current,
    bool Dots);

// ---- v0.0.8: source libraries and downloads (ADR-0024, ADR-0025) ------------------------------

/// <summary>One of a source's lists.</summary>
[JsonConverter(typeof(JsonStringEnumConverter<SourceLibraryPart>))]
public enum SourceLibraryPart
{
    LikedSongs,
    LikedAlbums,
    LikedArtists,
    Playlists,
}

/// <summary>An entry of a source's list.</summary>
/// <param name="Owned">Playlists: the person's own (or collaborative), not followed.</param>
/// <param name="SongsListed">Playlists: the source lists its songs here; when false the page says
/// "{Service} lists this playlist's songs only in {Service}." and Play starts it by context.</param>
public sealed record SourceLibraryEntry(SourceItem Item, bool Owned, bool SongsListed);

/// <summary>One list of a source: the first page (at most 100), kept with its age.</summary>
/// <param name="Next">SourceLibraryMore's cursor.</param>
/// <param name="RefreshedAtMs">When it was last loaded ("Updated 5 minutes ago").</param>
public sealed record SourceLibraryList(
    SourceLibraryPart Part,
    IReadOnlyList<SourceLibraryEntry> Entries,
    uint? Total,
    string? Next,
    long? RefreshedAtMs,
    bool Loading,
    string? Error);

/// <summary>A source's likes and playlists, in the order Liked Songs, Liked Albums, Liked
/// Artists, Playlists; lists it does not keep are left out.</summary>
public sealed record SourceLibrary(string Plugin, string Name, string? Attribution, IReadOnlyList<SourceLibraryList> Lists);

/// <summary>The SourceLibrary slice: every enabled, signed-in source with the library
/// capability.</summary>
public sealed record SourceLibrarySnapshot(ulong Version, IReadOnlyList<SourceLibrary> Sources);

/// <summary>More of a source's list (Command.SourceLibraryMore).</summary>
public sealed record SourceLibraryPage(
    ulong Request,
    string Plugin,
    SourceLibraryPart Part,
    IReadOnlyList<SourceLibraryEntry> Entries,
    string? Next,
    string? Error);

// ---- v0.0.10: CSV playlists and For You (ADR-0031) -------------------------------------------

/// <summary>A song a CSV import did not find, as the file names it.</summary>
public sealed record MissingSong(string Title, string? Artist);

/// <summary>How a CSV import goes. While Searching: "Finding Songs… {Done} of {Total}" with Cancel
/// (Command.CancelPlaylistImport). Once Finished: "{Found} of {Total} songs found", the songs in
/// Missing, and Done.</summary>
/// <param name="Playlist">The playlist made, once finished; null when no song was found.</param>
public sealed record PlaylistImportUpdate(
    ulong Request,
    string Name,
    uint Total,
    uint Done,
    uint Found,
    bool Searching,
    bool Finished,
    long? Playlist,
    IReadOnlyList<MissingSong> Missing);

/// <summary>A source's shelf on For You: its recommendations (at most 20), titled with its
/// name.</summary>
/// <param name="RefreshedAtMs">When they were loaded ("Updated {time} ago").</param>
/// <param name="Loading">Being loaded (with no items: a placeholder shelf).</param>
/// <param name="Error">Why the last load failed, with Try Again (Command.RefreshForYou).</param>
public sealed record ForYouSource(
    string Plugin,
    string Name,
    string? Attribution,
    IReadOnlyList<SourceItem> Items,
    long? RefreshedAtMs,
    bool Loading,
    string? Error);

/// <summary>A "Because You Played {Artist}" shelf.</summary>
public sealed record BecauseYouPlayed(string Artist, IReadOnlyList<SourceItem> Items);

/// <summary>The ForYou slice: each ready source's recommendations, then Because You Played
/// shelves. No items anywhere and nothing loading: "Nothing for You Yet".</summary>
/// <param name="BecauseLoading">Being made (with no shelves: two placeholder shelves).</param>
public sealed record ForYouSnapshot(
    ulong Version,
    IReadOnlyList<ForYouSource> Sources,
    IReadOnlyList<BecauseYouPlayed> Because,
    bool BecauseLoading,
    long? BecauseRefreshedAtMs);

/// <summary>The Radio slice (ADR-0035): songs like the person's liked songs, from the library
/// and the sources, a few queued at a time, until something else plays or Stop Radio.</summary>
/// <param name="On">Radio is on: the player and the queue say "Playing from Radio" and offer
/// Stop Radio.</param>
/// <param name="Seeds">The liked songs Radio starts from. With none, Radio shows "Like a few
/// songs, then start Radio." instead of its button.</param>
/// <param name="Finding">Radio is finding the next songs (asking the sources).</param>
public sealed record RadioSnapshot(
    ulong Version,
    bool On,
    uint Seeds,
    bool Finding);

/// <summary>What a trial changes (ADR-0046), in the pages' order: a look of Settings ›
/// Appearance, or the appearance plugin's settings (Plugin, Customize's page).</summary>
[JsonConverter(typeof(JsonStringEnumConverter<TrialChange>))]
public enum TrialChange
{
    /// <summary>Settings.Appearance.</summary>
    Theme,
    /// <summary>Settings.HueSource.</summary>
    Accent,
    /// <summary>Settings.Transparency.</summary>
    Transparency,
    /// <summary>Settings.GlassStyle (other than Standard: Pro).</summary>
    GlassStyle,
    /// <summary>Settings.PanelMaterial.</summary>
    PanelMaterial,
    /// <summary>Settings.NowPlayingBackground (Fluid: Pro).</summary>
    Backdrop,
    /// <summary>Settings.FluidMotion (Pro with Fluid).</summary>
    FluidMotion,
    /// <summary>Settings.LyricsScale.</summary>
    LyricsSize,
    /// <summary>Settings.LyricsAlign.</summary>
    LyricsAlign,
    /// <summary>Settings.ShowTranslation.</summary>
    Translation,
    /// <summary>Settings.ShowRomanization.</summary>
    Romanization,
    /// <summary>Settings.ShowLyricsBar.</summary>
    LyricsBar,
    /// <summary>Settings.LyricsGradual.</summary>
    LyricsGradual,
    /// <summary>Settings.LyricsFont.</summary>
    LyricsFont,
    /// <summary>Settings.LyricsWeight (Pro when one is chosen).</summary>
    LyricsWeight,
    /// <summary>Settings.LyricsColour (Pro when one is chosen).</summary>
    LyricsColour,
    /// <summary>Settings.WordByWord, WordRise, WordGrow and WordEstimate.</summary>
    WordByWord,
    /// <summary>Settings.Navigation.</summary>
    Navigation,
    /// <summary>Settings.HomeLayout.</summary>
    HomeLayout,
    /// <summary>The appearance plugin's settings (Customize: Pro).</summary>
    Plugin,
}

/// <summary>The Trial slice (ADR-0046): looks tried on the whole app from Settings › Appearance
/// or Customize's page, not saved until Keep. While Active the page shows a bar with Undo and
/// Keep, and its controls show the tried values (the Settings slice; PluginSettingsJson for the
/// plugin's form). Never saved: quitting or a crash leaves the saved look.</summary>
/// <param name="Active">A trial is on.</param>
/// <param name="Changes">What it changes, in the pages' order.</param>
/// <param name="Plugin">The appearance plugin whose settings it tries.</param>
/// <param name="PluginSettingsJson">Those settings (JSON, defaults filled in): the plugin's form
/// shows them in place of PluginSummary.SettingsJson while they are tried.</param>
/// <param name="NeedsPro">It tries a Pro look while Pro is off: Keep opens the Pro sheet.</param>
/// <param name="Keeping">Keep was chosen and waits for Pro: the core keeps the trial once Pro is
/// active.</param>
public sealed record TrialSnapshot(
    ulong Version,
    bool Active,
    IReadOnlyList<TrialChange> Changes,
    string? Plugin,
    string? PluginSettingsJson,
    bool NeedsPro,
    bool Keeping);

/// <summary>Why downloads wait.</summary>
[JsonConverter(typeof(JsonStringEnumConverter<DownloadsPaused>))]
public enum DownloadsPaused
{
    /// <summary>No network.</summary>
    Offline,
    /// <summary>Metered with Wi-Fi Only on ("Waiting for Wi-Fi").</summary>
    Metered,
}

/// <summary>Why a download failed; the apps word it.</summary>
[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(DownloadError.NotAllowed), "NotAllowed")]
[JsonDerivedType(typeof(DownloadError.NotOffered), "NotOffered")]
[JsonDerivedType(typeof(DownloadError.Network), "Network")]
[JsonDerivedType(typeof(DownloadError.Storage), "Storage")]
[JsonDerivedType(typeof(DownloadError.Other), "Other")]
[JsonDerivedType(typeof(DownloadError.Preview), "Preview")]
[JsonDerivedType(typeof(DownloadError.Protected), "Protected")]
public abstract record DownloadError
{
    private DownloadError() { }

    /// <summary>"Your {Service} server doesn't allow downloads for this account."</summary>
    public sealed record NotAllowed(string Service) : DownloadError;

    /// <summary>The source offers no downloads.</summary>
    public sealed record NotOffered(string Service) : DownloadError;

    /// <summary>The connection failed after the retries.</summary>
    public sealed record Network(string Message) : DownloadError;

    /// <summary>The file could not be written.</summary>
    public sealed record Storage(string Message) : DownloadError;

    public sealed record Other(string Message) : DownloadError;

    /// <summary>A community source sent only a preview: "{Service} only lets your account play a preview of this song."</summary>
    public sealed record Preview(string Service) : DownloadError;

    /// <summary>A community source sent a protected (encrypted) file, which Jellyfesh never decrypts.</summary>
    public sealed record Protected(string Service) : DownloadError;
}

/// <summary>Where a download is.</summary>
[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(DownloadState.Queued), "Queued")]
[JsonDerivedType(typeof(DownloadState.Downloading), "Downloading")]
[JsonDerivedType(typeof(DownloadState.Done), "Done")]
[JsonDerivedType(typeof(DownloadState.Failed), "Failed")]
public abstract record DownloadState
{
    private DownloadState() { }

    /// <summary>Waiting for its turn, or for the network (DownloadsSnapshot.Paused).</summary>
    public sealed record Queued : DownloadState;

    public sealed record Downloading : DownloadState;

    public sealed record Done : DownloadState;

    /// <summary>Try Again sends RetryDownload.</summary>
    public sealed record Failed(DownloadError Error) : DownloadState;
}

/// <summary>One download.</summary>
/// <param name="Path">The file, once finished.</param>
/// <param name="LibraryId">Its library track, once finished.</param>
/// <param name="Original">The server's original rather than a conversion.</param>
public sealed record DownloadItem(
    ulong Id,
    SourceTrack Track,
    DownloadState State,
    ulong BytesDone,
    ulong? BytesTotal,
    string? Path,
    long? LibraryId,
    bool Original,
    string Source = "");

/// <summary>The Downloads slice.</summary>
/// <param name="Folder">Where downloads go: the person's folder, or the default one.</param>
/// <param name="Items">In progress (queue order), then finished by album.</param>
/// <param name="BytesUsed">Space the finished downloads take.</param>
public sealed record DownloadsSnapshot(
    ulong Version,
    string Folder,
    IReadOnlyList<DownloadItem> Items,
    ulong BytesUsed,
    DownloadsPaused? Paused);
