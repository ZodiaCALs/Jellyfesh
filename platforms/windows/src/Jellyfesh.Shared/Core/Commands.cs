namespace Jellyfesh.Core;

/// <summary>
/// Everything the shell can ask the core to do (jf-core <c>Command</c>). Commands are
/// fire-and-forget; a failure comes back as <see cref="CoreEvent.CommandFailed"/> with the id
/// <see cref="ICoreClient.Send"/> returned.
/// </summary>
public abstract record CoreCommand
{
    private CoreCommand() { }

    // ---- transport ----
    public sealed record Play : CoreCommand;

    public sealed record Pause : CoreCommand;

    public sealed record TogglePlayPause : CoreCommand;

    public sealed record Stop : CoreCommand;

    public sealed record Next : CoreCommand;

    /// <summary>Restarts the track after its first three seconds, otherwise goes back.</summary>
    public sealed record Previous : CoreCommand;

    public sealed record Seek(ulong PositionMs) : CoreCommand;

    /// <summary>Linear volume, 0 to 1.</summary>
    public sealed record SetVolume(float Volume) : CoreCommand;

    public sealed record SetMuted(bool Muted) : CoreCommand;

    // ---- queue ----
    public sealed record PlayTracks(IReadOnlyList<TrackRef> Tracks, uint Start) : CoreCommand;

    public sealed record Enqueue(IReadOnlyList<TrackRef> Tracks, bool PlayNext) : CoreCommand;

    public sealed record PlayCollection(Collection Collection, uint Start, bool Shuffle) : CoreCommand;

    public sealed record EnqueueCollection(Collection Collection, bool PlayNext) : CoreCommand;

    public sealed record RemoveFromQueue(ulong Uid) : CoreCommand;

    /// <summary>Moves the entry to index <paramref name="To"/> of the whole queue in playback order.</summary>
    public sealed record MoveInQueue(ulong Uid, uint To) : CoreCommand;

    public sealed record JumpTo(ulong Uid) : CoreCommand;

    public sealed record ClearQueue : CoreCommand;

    public sealed record SetShuffle(bool On) : CoreCommand;

    public sealed record SetRepeat(RepeatMode Mode) : CoreCommand;

    // ---- settings and output ----
    public sealed record SetSettings(AppSettings Settings) : CoreCommand;

    public sealed record SetEq(EqSettings Eq) : CoreCommand;

    public sealed record SetReplayGain(ReplayGainMode Mode, float PreampDb) : CoreCommand;

    public sealed record SetCrossfade(CrossfadeSettings Crossfade) : CoreCommand;

    /// <summary>A device id (or name) from the Devices slice; null follows the system default.</summary>
    public sealed record SetOutputDevice(string? Name) : CoreCommand;

    /// <summary>Sent on OS device notifications; the core never polls.</summary>
    public sealed record RefreshDevices : CoreCommand;

    // ---- library ----
    public sealed record AddRoot(string Path) : CoreCommand;

    public sealed record RemoveRoot(string Path) : CoreCommand;

    public sealed record Rescan : CoreCommand;

    /// <summary>A new playlist; <see cref="CoreEvent.PlaylistCreated"/> names it.</summary>
    public sealed record CreatePlaylist(string Name, IReadOnlyList<TrackRef> Tracks) : CoreCommand;

    public sealed record RenamePlaylist(long Id, string Name) : CoreCommand;

    public sealed record DeletePlaylist(long Id) : CoreCommand;

    public sealed record AddToPlaylist(long Id, IReadOnlyList<TrackRef> Tracks) : CoreCommand;

    /// <summary>
    /// Add to Playlist… on an album, artist or playlist: the core appends the collection's songs to
    /// playlist <paramref name="Id"/> in its order, fetching a source's every page and adding what
    /// plays here; the library's revision shows it, and a failure is the command's error.
    /// </summary>
    public sealed record AddCollectionToPlaylist(long Id, Collection Collection) : CoreCommand;

    public sealed record RemoveFromPlaylist(long Id, IReadOnlyList<long> Entries) : CoreCommand;

    public sealed record MovePlaylistEntry(long Id, long Entry, uint To) : CoreCommand;

    /// <summary>
    /// Imports an M3U/M3U8 or CSV file as a new playlist (export is <see cref="ICoreClient.ExportPlaylist"/>,
    /// CSV for a .csv path). A CSV import reports as <see cref="CoreEvent.PlaylistImport"/> under this command's id.
    /// </summary>
    public sealed record ImportPlaylist(string Path) : CoreCommand;

    /// <summary>Stops a CSV import (the ImportPlaylist command's id); the songs found so far are kept (ADR-0031).</summary>
    public sealed record CancelPlaylistImport(ulong Request) : CoreCommand;

    /// <summary>For You opened: the kept shelves at once, then what was stale (null), or one source's shelf again (Try Again).</summary>
    public sealed record RefreshForYou(string? Plugin) : CoreCommand;

    /// <summary>
    /// Start Radio (v0.1.0, ADR-0035): the queue becomes one of the liked songs, and songs like them
    /// follow a few at a time. Fails without liked songs ("Like a few songs, then start Radio.").
    /// </summary>
    public sealed record StartRadio : CoreCommand;

    /// <summary>Stop Radio: the songs Radio queued after the one playing go; the one playing plays on.</summary>
    public sealed record StopRadio : CoreCommand;

    /// <summary>Sort… › Group By: groups a collection's songs on the device (the AiSorting slice shows it); Pro only.</summary>
    public sealed record GroupSongs(Collection Collection, GroupBy By) : CoreCommand;

    /// <summary>Stops the grouping running.</summary>
    public sealed record CancelGrouping : CoreCommand;

    /// <summary>Sort Playlist: a Jellyfesh playlist's songs in the finished grouping's order.</summary>
    public sealed record SortPlaylistByGroups(long Id) : CoreCommand;

    /// <summary>Make a Playlist for Each Group, with the names the app worded; each arrives as PlaylistCreated.</summary>
    public sealed record MakeGroupPlaylists(IReadOnlyList<GroupName> Names) : CoreCommand;

    /// <summary>On-Device Models: songs are sorted with this text model from now on, as <see cref="ChooseSpeechModel"/> does.</summary>
    public sealed record ChooseTextModel(string Id) : CoreCommand;

    public sealed record DownloadTextModel(string Id) : CoreCommand;

    public sealed record CancelTextModelDownload(string Id) : CoreCommand;

    public sealed record DeleteTextModel(string Id) : CoreCommand;

    /// <summary>Settings › Extensions › AI Sorting › Clear Sorting Results.</summary>
    public sealed record ClearSortingResults : CoreCommand;

    public sealed record SetFavorite(TrackRef Track, bool Favorite) : CoreCommand;

    // ---- sources ----
    public sealed record InstallPlugin(string Path) : CoreCommand;

    public sealed record UninstallPlugin(string Id) : CoreCommand;

    public sealed record SetPluginEnabled(string Id, bool Enabled) : CoreCommand;

    public sealed record SetPluginSettings(string Id, string SettingsJson) : CoreCommand;

    /// <summary>
    /// Allow Unofficial Plugins, its one warning accepted now or before (ADR-0033): the core turns it on,
    /// and every unofficial plugin with it. Off is SetSettings with it off.
    /// </summary>
    public sealed record AllowCommunityPlugins : CoreCommand;

    public sealed record BeginLogin(string Plugin, AuthMethod Method) : CoreCommand;

    /// <summary>
    /// Connects to a service from <see cref="SourcesState.Presets"/>: sets its server's address when
    /// it needs one (null otherwise), turns its plugin on and signs in as BeginLogin does.
    /// </summary>
    public sealed record ConnectSource(string Preset, string? Address, AuthMethod Method) : CoreCommand;

    /// <summary>Answers an ask-fields step. Secrets pass through once and are never stored (ADR-0015).</summary>
    public sealed record SubmitLogin(string Plugin, ulong Flow, IReadOnlyList<KeyValuePair<string, string>> Fields) : CoreCommand;

    public sealed record CancelLogin(string Plugin, ulong Flow) : CoreCommand;

    public sealed record Logout(string Plugin) : CoreCommand;

    /// <summary>
    /// Signs in to another account of a source (ADR-0029 §1): the steps arrive as the plugin's Auth
    /// events, as for BeginLogin (SubmitLogin and CancelLogin take its flow); once done the new
    /// account is added and becomes the active one. Signing in again with the same name replaces the
    /// older entry.
    /// </summary>
    public sealed record AddAccount(string Plugin, AuthMethod Method) : CoreCommand;

    /// <summary>Makes one of a source's accounts the active one (<see cref="SourceAccount.Id"/>); its lists show, then refresh.</summary>
    public sealed record SwitchAccount(string Plugin, string Account) : CoreCommand;

    /// <summary>Signs out of one of a source's accounts (<see cref="SourceAccount.Id"/>).</summary>
    public sealed record SignOutAccount(string Plugin, string Account) : CoreCommand;

    public sealed record Search(string Query, SearchScope Scope) : CoreCommand;

    public sealed record Browse(string Plugin, string? Node, uint Page) : CoreCommand;

    // ---- remote sessions ----

    /// <summary>
    /// What the transport commands cannot say to a remote session (ADR-0018). While a session runs,
    /// Play, Pause, TogglePlayPause, Stop, Next, Previous, Seek, SetShuffle and SetRepeat control the
    /// service's player instead of the engine.
    /// </summary>
    public sealed record Remote(RemoteAction Action) : CoreCommand;

    /// <summary>Restores a plugin's settings to its schema's defaults (Reset to Defaults).</summary>
    public sealed record ResetPluginSettings(string Plugin) : CoreCommand;

    // ---- AI Lyrics (ADR-0019) ----

    /// <summary>Makes synced lyrics for a song: a job in the AiLyrics slice.</summary>
    public sealed record MakeLyrics(SongRef Song) : CoreCommand;

    /// <summary>Stops a waiting or running lyrics job.</summary>
    public sealed record CancelLyrics(ulong Job) : CoreCommand;

    /// <summary>Deletes the lyrics AI Lyrics made for a song (asks first).</summary>
    public sealed record DeleteMadeLyrics(SongRef Song) : CoreCommand;

    /// <summary>The person allowed sending songs' audio to <paramref name="Origin"/> for this plugin.</summary>
    public sealed record AllowAudioUpload(string Plugin, string Origin) : CoreCommand;

    /// <summary>Stop Allowing: no more audio goes to <paramref name="Origin"/>.</summary>
    public sealed record RevokeAudioUpload(string Plugin, string Origin) : CoreCommand;

    /// <summary>On-Device Models: lyrics are made with this speech model from now on. One that is not here is
    /// downloaded first (ask first), and the one in use is used until it is.</summary>
    public sealed record ChooseSpeechModel(string Id) : CoreCommand;

    public sealed record DownloadSpeechModel(string Id) : CoreCommand;

    /// <summary>Stops a model download; what came so far is kept to resume.</summary>
    public sealed record CancelSpeechModelDownload(string Id) : CoreCommand;

    public sealed record DeleteSpeechModel(string Id) : CoreCommand;

    // ---- Pro and updates (ADR-0021, ADR-0032) ----

    /// <summary>Enter Code: the core reads the code list and keeps the code when it is listed; a refused
    /// one leaves Pro.CodeError.</summary>
    public sealed record EnterCode(string Code) : CoreCommand;

    /// <summary>Remove Code: forgets the code and what its checks said.</summary>
    public sealed record RemoveCode : CoreCommand;

    /// <summary>Check Again: the core checks the code now.</summary>
    public sealed record CheckCode : CoreCommand;

    /// <summary>Sign In This Device (ADR-0054): signs this PC in with the code kept on it; a refusal is
    /// ProSignIn.Error.</summary>
    public sealed record SignInDevice : CoreCommand;

    /// <summary>Not Now: the offer to sign this PC in was seen, and isn't shown by itself again.</summary>
    public sealed record PutOffSignIn : CoreCommand;

    // ---- Jellyfesh Pro accounts (ADR-0057; docs/accounts.md). A refusal is ProState.AccountError. ----

    /// <summary>Sign In… was opened: the core finds the Pro server and asks it who makes accounts
    /// (ProState.SignUp). Nothing about the person is sent.</summary>
    public sealed record LookForAccounts : CoreCommand;

    /// <summary>Sign In. InsteadOf is a device of ProState.AccountDevices to sign out first, after
    /// AccountError.Limit.</summary>
    public sealed record SignInAccount(string Name, string Password, string? InsteadOf = null) : CoreCommand
    {
        /// <summary>Never the password.</summary>
        public override string ToString() => $"SignInAccount {{ Name = {Name}, InsteadOf = {InsteadOf} }}";
    }

    /// <summary>Make an Account, and sign this PC in to it, with the code that was typed or the one kept
    /// here. After AccountError.Limit the account was made all the same: SignInAccount with InsteadOf
    /// goes on.</summary>
    public sealed record MakeAccount(string Name, string Password, string? Code = null) : CoreCommand
    {
        /// <summary>Never the password, nor the code.</summary>
        public override string ToString() => $"MakeAccount {{ Name = {Name} }}";
    }

    /// <summary>Sign Out: this PC leaves its Jellyfesh Pro account, at once and offline too
    /// (SignOutAccount is for a source's accounts).</summary>
    public sealed record LeaveAccount : CoreCommand;

    /// <summary>Change Password…; the account's other devices stay signed in.</summary>
    public sealed record ChangeAccountPassword(string Current, string New) : CoreCommand
    {
        /// <summary>Never the passwords.</summary>
        public override string ToString() => "ChangeAccountPassword";
    }

    /// <summary>Loads ProState.AccountDevices.</summary>
    public sealed record LoadAccountDevices : CoreCommand;

    /// <summary>Signs another device out of the account (its AccountDevice.Id), or all others (null).</summary>
    public sealed record SignOutAccountDevices(string? Device = null) : CoreCommand;

    /// <summary>Delete Account…: the account, its devices and its history, at once.</summary>
    public sealed record DeleteAccount(string Password) : CoreCommand
    {
        /// <summary>Never the password.</summary>
        public override string ToString() => "DeleteAccount";
    }

    /// <summary>ProState.AccountError was read, or its sheet closed.</summary>
    public sealed record ForgetAccountError : CoreCommand;

    /// <summary>Checks for a newer release now (direct downloads only).</summary>
    public sealed record CheckForUpdates : CoreCommand;

    // ---- Discover, details and comments (ADR-0022) ----

    /// <summary>A source's Discover page ("library" for the library's), answered by <see cref="CoreEvent.Discover"/>.</summary>
    public sealed record Discover(string Source) : CoreCommand;

    /// <summary>More about an item, answered by <see cref="CoreEvent.Details"/>.</summary>
    public sealed record Details(ItemRef Item) : CoreCommand;

    /// <summary>A page of comments (null <paramref name="Page"/> is the first), answered by <see cref="CoreEvent.Comments"/>.</summary>
    public sealed record Comments(ItemRef Item, string? Page) : CoreCommand;

    // ---- v0.0.8 (ADR-0024 to ADR-0026) ----

    /// <summary>The network the platform reports, at start and on every change: Auto quality asks High while metered; downloads wait offline.</summary>
    public sealed record SetNetworkState(bool Online, bool Metered) : CoreCommand;

    /// <summary>The password of the Proxy setting's name (docs/proxy.md), for the keystore; blank forgets it.</summary>
    public sealed record SetProxyPassword(string Password) : CoreCommand
    {
        /// <summary>Never the password.</summary>
        public override string ToString() => "SetProxyPassword";
    }

    /// <summary>Show More: more of one kind of a source's results for the newest search, answered by <see cref="CoreEvent.SearchPage"/>.</summary>
    public sealed record SearchMore(string Plugin, ItemKind Kind, string Cursor) : CoreCommand;

    /// <summary>Reloads a source's likes and playlists (null: every source), when Favourites or Playlists opens.</summary>
    public sealed record RefreshSourceLibrary(string? Plugin) : CoreCommand;

    /// <summary>The next page of a source's list, answered by <see cref="CoreEvent.SourceLibraryPage"/>.</summary>
    public sealed record SourceLibraryMore(string Plugin, SourceLibraryPart Part, string Cursor) : CoreCommand;

    /// <summary>Save as Playlist…: a Jellyfesh playlist of a source playlist's songs, answered by <see cref="CoreEvent.PlaylistCreated"/>.</summary>
    public sealed record SavePlaylistCopy(string Plugin, string Id, string Name) : CoreCommand;

    /// <summary>Downloads a song, or every song of an album or playlist, with the Download sheet's choices or, null,
    /// with Settings › Downloads (ADR-0041).</summary>
    public sealed record Download(DownloadTarget Target, DownloadChoices? Choices = null) : CoreCommand;

    /// <summary>Stops an unfinished download and forgets it.</summary>
    public sealed record CancelDownload(ulong Id) : CoreCommand;

    /// <summary>Tries a failed download again.</summary>
    public sealed record RetryDownload(ulong Id) : CoreCommand;

    /// <summary>Remove Download…: deletes a finished download's file (asks first).</summary>
    public sealed record RemoveDownload(ulong Id) : CoreCommand;

    /// <summary>Remove All Downloads… (asks first).</summary>
    public sealed record RemoveAllDownloads : CoreCommand;

    // ---- v0.1.1: Refresh and whole lists (ADR-0044) ----

    /// <summary>A page's Refresh: the core reloads it from the library and the sources, past its caches; the page's
    /// usual events answer, then <see cref="CoreEvent.Refreshed"/> with this command's id.</summary>
    public sealed record Refresh(RefreshPage Page) : CoreCommand;

    /// <summary>Cancel on a Shuffle's "Loading Songs…" (<paramref name="Request"/>: its PlayCollection): the queue stays.</summary>
    public sealed record CancelCollectionLoading(ulong Request) : CoreCommand;

    // ---- trying looks (ADR-0046) ----

    /// <summary>
    /// Tries the looks of a modified copy of the settings (Settings › Appearance): the whole app shows them
    /// and nothing is saved; its other fields are ignored. Several tries make one trial (<see cref="TrialState"/>).
    /// </summary>
    public sealed record TrySettings(AppSettings Settings) : CoreCommand;

    /// <summary>Tries an appearance plugin's settings (Customize): its look shows, Pro or not, and nothing is stored.</summary>
    public sealed record TryPluginSettings(string Id, string SettingsJson) : CoreCommand;

    /// <summary>Keep: saves the trial. One with a Pro look while Pro is off waits for Pro (the app opens its Pro sheet).</summary>
    public sealed record KeepTrial : CoreCommand;

    /// <summary>Undo: the saved looks again. Sent too when the page is left without Keep.</summary>
    public sealed record UndoTrial : CoreCommand;
}

/// <summary>What <see cref="CoreCommand.Remote"/> asks of the remote session.</summary>
public abstract record RemoteAction
{
    private RemoteAction() { }

    /// <summary>Asks the service for its devices and state now (when Devices opens).</summary>
    public sealed record Refresh : RemoteAction;

    /// <summary>Moves playback to the device with this id, playing there.</summary>
    public sealed record Transfer(string Device) : RemoteAction;

    /// <summary>The playing device's volume, 0–100.</summary>
    public sealed record SetVolume(uint Percent) : RemoteAction;

    /// <summary>Stop Controlling: the service's player carries on as it was.</summary>
    public sealed record End : RemoteAction;
}
