using System.Collections.ObjectModel;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Jellyfesh.Collections;
using Jellyfesh.Core;
using Jellyfesh.Drawing;
using Jellyfesh.Formatting;

namespace Jellyfesh.ViewModels;

/// <summary>Actions every track list offers (play from here, play next, add to a playlist, favourite).</summary>
public static class TrackActions
{
    /// <summary>How many tracks after the chosen one a flat list queues.</summary>
    public const uint FollowingTracks = 500;

    public static void PlayNext(ShellServices s, IEnumerable<TrackItem> items) =>
        Enqueue(s, items, playNext: true);

    public static void PlayLast(ShellServices s, IEnumerable<TrackItem> items) =>
        Enqueue(s, items, playNext: false);

    /// <summary>The song menu's Add to Favourites or Remove from Favourites, and the heart of its row (v0.0.10).</summary>
    public static void ToggleFavorite(ShellServices s, TrackItem item)
    {
        if (item.Ref is { } r)
        {
            s.Send(new CoreCommand.SetFavorite(r, !item.IsFavorite));
            item.TurnHeart();
        }
    }

    /// <summary>
    /// Whether Play Next, Play Last and Add to Playlist are offered for the song: not for a remote
    /// source's songs, which play on the person's own devices and never join the queue (ADR-0018).
    /// </summary>
    public static bool CanQueue(ShellServices s, TrackItem? item) =>
        item?.Ref is { } r && !ItemLinks.IsRemote(s.Hub.State.Sources, r);

    public static void AddToPlaylist(ShellServices s, long playlistId, IEnumerable<TrackItem> items)
    {
        var refs = items.Where(i => CanQueue(s, i)).Select(i => i.Ref).OfType<TrackRef>().ToArray();
        if (refs.Length > 0)
        {
            s.Send(new CoreCommand.AddToPlaylist(playlistId, refs));
        }
    }

    private static void Enqueue(ShellServices s, IEnumerable<TrackItem> items, bool playNext)
    {
        var refs = items.Where(i => i.IsPlayable && CanQueue(s, i)).Select(i => i.Ref).OfType<TrackRef>().ToArray();
        if (refs.Length > 0)
        {
            s.Send(new CoreCommand.Enqueue(refs, playNext));
        }
    }
}

/// <summary>Playing a whole album, artist, playlist or source container, now or after the current track.</summary>
public static class CollectionActions
{
    public static void Play(ShellServices s, Collection collection, bool shuffle = false) =>
        s.Send(new CoreCommand.PlayCollection(collection, 0, shuffle));

    public static void PlayNext(ShellServices s, Collection collection) =>
        s.Send(new CoreCommand.EnqueueCollection(collection, true));

    public static void PlayLast(ShellServices s, Collection collection) =>
        s.Send(new CoreCommand.EnqueueCollection(collection, false));
}

/// <summary>Add Music Folder… (Home, the empty library pages) and Add Folder… (Settings › Library).</summary>
public static class LibraryActions
{
    /// <summary>Asks for a folder and adds it to the library; false when the person cancelled.</summary>
    public static async Task<bool> AddFolderAsync(ShellServices s)
    {
        var folder = await s.Platform.PickFolderAsync();
        if (folder is null)
        {
            return false;
        }

        s.Send(new CoreCommand.AddRoot(folder));
        return true;
    }
}

/// <summary>New Playlist… (it asks for the name first) and Add to Playlist… for songs, albums, artists and playlists.</summary>
public static class PlaylistActions
{
    /// <summary>The most songs one Add to Playlist… takes from an artist or a playlist.</summary>
    public const uint MaxTracks = 100_000;

    /// <summary>
    /// The songs of a library album, artist or playlist in the core's order, for Add to Playlist… on a
    /// tile or a row (docs/parity.md N3); none for anything else (a source's album or playlist is
    /// added by the core, AddCollectionTo).
    /// </summary>
    public static async Task<IReadOnlyList<TrackRef>> TracksOfAsync(ShellServices s, Collection collection)
    {
        switch (collection)
        {
            case Collection.Album album:
                var albumTracks = await s.QueryAsync(c => c.AlbumTracks(album.Id));
                return albumTracks.Value?.Select(t => (TrackRef)new TrackRef.Library(t.Id)).ToArray() ?? [];
            case Collection.Artist artist:
                var artistTracks = await s.QueryAsync(c => c.Tracks(new TrackQuery(0, MaxTracks, TrackSort.Album, false, null, artist.Id)));
                return artistTracks.Value?.Select(t => (TrackRef)new TrackRef.Library(t.Id)).ToArray() ?? [];
            case Collection.Playlist playlist:
                var entries = await s.QueryAsync(c => c.PlaylistEntries(playlist.Id, 0, MaxTracks));
                return entries.Value?.Select(e => e.Row.Track).ToArray() ?? [];
            default:
                return [];
        }
    }

    /// <summary>How long New Playlist… for an album or a playlist waits for the core to name the new playlist.</summary>
    internal static TimeSpan CreateWait { get; set; } = TimeSpan.FromSeconds(30);

    /// <summary>
    /// Add to Playlist… on a source's album or playlist (docs/ui.md, "Rows and cards"): the core reads
    /// it, every page, and appends what plays here (AddCollectionToPlaylist). The library's revision
    /// shows the change; a failure is shown as other commands' are.
    /// </summary>
    public static void AddCollectionTo(ShellServices s, long playlistId, Collection collection) =>
        s.Send(new CoreCommand.AddCollectionToPlaylist(playlistId, collection));

    /// <summary>
    /// New Playlist… on a source's album or playlist: asks for a name, makes the playlist, and once
    /// the core names it, adds the collection to it (AddCollectionTo); nothing when cancelled.
    /// </summary>
    public static async Task CreateWithCollectionAsync(ShellServices s, Collection collection)
    {
        var name = await s.Platform.PromptTextAsync(s.L.Get("Playlist_NewTitle"), s.L.Get("Playlist_DefaultName"), s.L.Get("Action_Create"));
        if (!string.IsNullOrWhiteSpace(name) && await CreatedAsync(s, new CoreCommand.CreatePlaylist(name.Trim(), [])) is { } id)
        {
            AddCollectionTo(s, id, collection);
        }
    }

    /// <summary>The playlist <paramref name="create"/> makes, once the core names it; null when it failed or no answer came.</summary>
    private static async Task<long?> CreatedAsync(ShellServices s, CoreCommand.CreatePlaylist create)
    {
        var answer = new TaskCompletionSource<long?>(TaskCreationOptions.RunContinuationsAsynchronously);
        ulong request = 0;
        void OnNotification(CoreEvent e)
        {
            // Its answer, by its request once known (an answer may come before Send returns).
            if (e is CoreEvent.PlaylistCreated created && (request == 0 || created.Request == request))
            {
                answer.TrySetResult(created.Id);
            }
            else if (e is CoreEvent.CommandFailed f && request != 0 && f.Id == request)
            {
                answer.TrySetResult(null); // shown as other commands' failures are
            }
        }

        s.Hub.Notification += OnNotification;
        try
        {
            request = s.Send(create);
            return await answer.Task.WaitAsync(CreateWait);
        }
        catch (TimeoutException)
        {
            return null;
        }
        finally
        {
            s.Hub.Notification -= OnNotification;
        }
    }

    /// <summary>Asks for a name, then makes the playlist with <paramref name="tracks"/> (none for an empty one); nothing when cancelled.</summary>
    public static async Task CreateAsync(ShellServices s, IReadOnlyList<TrackRef> tracks)
    {
        var name = await s.Platform.PromptTextAsync(s.L.Get("Playlist_NewTitle"), s.L.Get("Playlist_DefaultName"), s.L.Get("Action_Create"));
        if (!string.IsNullOrWhiteSpace(name))
        {
            s.Send(new CoreCommand.CreatePlaylist(name.Trim(), tracks));
        }
    }

    public static void AddTo(ShellServices s, long playlistId, IReadOnlyList<TrackRef> tracks)
    {
        if (tracks.Count > 0)
        {
            s.Send(new CoreCommand.AddToPlaylist(playlistId, tracks));
        }
    }
}

/// <summary>Where a song lives, for the song menu's Go to Album, Go to Artist and Show in Explorer.</summary>
public static class TrackPlaces
{
    private const uint SearchLimit = 50;

    /// <summary>Library songs have an album and an artist page; a source's songs when the source names them.</summary>
    public static bool HasPages(TrackItem item) => item.Ref is TrackRef.Library || SourceAlbum(item) is not null || SourceArtist(item) is not null;

    /// <summary>
    /// A source song's album page (docs/core-api.md, "Artist and album pages for source items"): the
    /// album the source names, browsed, with its details.
    /// </summary>
    public static SourceTarget? SourceAlbum(TrackItem item) =>
        item is { SourceId: { } plugin, SourceAlbumId: { } album }
            ? new SourceTarget(plugin, album, item.SourceAlbum ?? item.Title, ItemKind.Album)
            : null;

    /// <summary>A source song's artist page: the artist the source names, browsed, with its details.</summary>
    public static SourceTarget? SourceArtist(TrackItem item) =>
        item is { SourceId: { } plugin, SourceArtistId: { } artist }
            ? new SourceTarget(plugin, artist, item.Subtitle.Length > 0 ? item.Subtitle : item.Title, ItemKind.Artist)
            : null;

    /// <summary>The album page of what plays, on its source, when the source names it (the player bar's link, More › Go to Album).</summary>
    public static SourceTarget? SourceAlbum(NowPlayingInfo now) =>
        now.Track is TrackRef.Source { Track: { AlbumId: { } album } song }
            ? new SourceTarget(song.Plugin, album, now.Album ?? song.Album ?? now.Title, ItemKind.Album)
            : null;

    /// <summary>The artist page of what plays, on its source, when the source names it.</summary>
    public static SourceTarget? SourceArtist(NowPlayingInfo now) =>
        now.Track is TrackRef.Source { Track: { ArtistId: { } artist } song }
            ? new SourceTarget(song.Plugin, artist, now.Artist ?? song.Artist ?? now.Title, ItemKind.Artist)
            : null;

    /// <summary>
    /// What plays has an album page: a library song with an album, or a source's song whose source
    /// names its album. Its name in the player bar is then a link.
    /// </summary>
    public static bool HasAlbumPage(NowPlayingInfo? now) =>
        now is not null && (now.Track is TrackRef.Library ? !string.IsNullOrEmpty(now.Album) : SourceAlbum(now) is not null);

    /// <summary>What plays has an artist page: a library song with an artist, or a source's song whose source names its artist.</summary>
    public static bool HasArtistPage(NowPlayingInfo? now) =>
        now is not null && (now.Track is TrackRef.Library ? !string.IsNullOrEmpty(now.Artist) : SourceArtist(now) is not null);

    /// <summary>Library songs and plain files have a file to show.</summary>
    public static bool HasFile(TrackItem item) => item.Ref is TrackRef.Library or TrackRef.File;

    /// <summary>The library album of a library song, or null.</summary>
    public static Task<Album?> AlbumAsync(ShellServices s, TrackItem item) => AlbumAsync(s, item.Ref);

    /// <summary>The library album of a library song (a row's, or what plays), or null.</summary>
    public static async Task<Album?> AlbumAsync(ShellServices s, TrackRef? track)
    {
        if (track is not TrackRef.Library song)
        {
            return null;
        }

        var found = await s.QueryAsync(c =>
        {
            var track = c.Track(song.Id);
            return track is { AlbumId: { } albumId, Album: { Length: > 0 } title }
                ? c.SearchLibrary(title, SearchLimit).Albums.FirstOrDefault(a => a.Id == albumId)
                : null;
        });
        return found.Value;
    }

    /// <summary>
    /// The library album with this id, found by its title, or null: Now Playing's album link names
    /// the album by id (ADR-0038 §3), and its page's header wants the album artist, year and cover.
    /// </summary>
    public static async Task<Album?> LibraryAlbumAsync(ShellServices s, long id, string title)
    {
        var found = await s.QueryAsync(c => c.SearchLibrary(title, SearchLimit).Albums.FirstOrDefault(a => a.Id == id));
        return found.Value;
    }

    /// <summary>The library artist of a library song (its artist, else its album artist), or null.</summary>
    public static Task<Artist?> ArtistAsync(ShellServices s, TrackItem item) => ArtistAsync(s, item.Ref);

    /// <summary>The library artist of a library song (a row's, or what plays), or null.</summary>
    public static async Task<Artist?> ArtistAsync(ShellServices s, TrackRef? track)
    {
        if (track is not TrackRef.Library song)
        {
            return null;
        }

        var found = await s.QueryAsync(c => c.Track(song.Id) is { } track ? FindArtist(c, track.Artist ?? track.AlbumArtist) : null);
        return found.Value;
    }

    /// <summary>The song's file, or null for a song from a source.</summary>
    public static async Task<string?> FileAsync(ShellServices s, TrackItem item) => item.Ref switch
    {
        TrackRef.File file => file.Path,
        TrackRef.Library song => (await s.QueryAsync(c => c.Track(song.Id)?.Path)).Value,
        _ => null,
    };

    /// <summary>Show in Explorer: the song's file, selected in its folder.</summary>
    public static async Task ShowInExplorerAsync(ShellServices s, TrackItem item)
    {
        if (await FileAsync(s, item) is { } path)
        {
            s.Platform.ShowInExplorer(path);
        }
    }

    /// <summary>The library artist named <paramref name="name"/> (exactly, else ignoring case), through the core's search.</summary>
    internal static Artist? FindArtist(ICoreClient core, string? name)
    {
        if (string.IsNullOrEmpty(name))
        {
            return null;
        }

        var artists = core.SearchLibrary(name, SearchLimit).Artists;
        return artists.FirstOrDefault(a => string.Equals(a.Name, name, StringComparison.Ordinal))
            ?? artists.FirstOrDefault(a => string.Equals(a.Name, name, StringComparison.OrdinalIgnoreCase));
    }
}

/// <summary>
/// Home: the library's size, then Recently Added (albums), Recently Played and Most Played (songs);
/// with nothing in the library and no source signed in, the welcome instead.
/// </summary>
public sealed partial class HomeViewModel(ShellServices services) : PageViewModel(services)
{
    /// <summary>How many albums or songs a shelf has; the Compact layout shows as many as its columns hold.</summary>
    private uint SectionSize => IsCompact ? CompactGrid.Most : 12;

    private ulong? _songs;

    /// <summary>Settings › Appearance › Layout › Home: Compact (ADR-0050), every section as columns of small rows.</summary>
    public bool IsCompact => S.Hub.State.Settings.HomeLayout == HomeLayout.Compact;

    /// <summary>The layout the sections were read for.</summary>
    private bool _readCompact;

    /// <summary>Refresh (ADR-0044): the sections read again; on phones, where Home shows For You, its shelves too.</summary>
    protected override RefreshPage? RefreshTarget => new RefreshPage.Home(ShowsForYou);

    [ObservableProperty]
    private bool _playStatsAvailable = true;

    /// <summary>"1,204 songs · 96 albums · 41 artists"; empty while the library is empty.</summary>
    [ObservableProperty]
    private string _librarySize = string.Empty;

    /// <summary>The welcome instead of the shelves: nothing in the library and no source signed in.</summary>
    [ObservableProperty]
    private bool _showWelcome;

    /// <summary>Phones (v0.0.10): For You is a section of Home, after the library size; the page says when it shows.</summary>
    [ObservableProperty]
    private bool _showsForYou;

    /// <summary>For You's shelves, while Home shows them.</summary>
    public ForYouShelves ForYou { get; } = new(services);

    protected override void OnActivated()
    {
        FollowLayout();
        if (ShowsForYou)
        {
            ForYou.Activate();
        }
    }

    protected override void OnNotification(CoreEvent e) => ForYou.OnNotification(e);

    /// <summary>The other layout was chosen: its columns hold more than a shelf, so the sections are read again.</summary>
    private void FollowLayout()
    {
        if (IsCompact != _readCompact)
        {
            _ = LoadAsync();
        }
    }

    partial void OnShowsForYouChanged(bool value)
    {
        if (value)
        {
            ForYou.Activate();
        }
    }

    public ObservableCollection<AlbumItem> RecentlyAdded { get; } = [];

    public ObservableCollection<TrackItem> RecentlyPlayed { get; } = [];

    public ObservableCollection<TrackItem> MostPlayed { get; } = [];

    /// <summary>The songs with the heart, newest first: a section a customized look can list (ADR-0020), as on macOS.</summary>
    public ObservableCollection<TrackItem> Favourites { get; } = [];

    /// <summary>Home's sections in the Look slice's order (ADR-0020); a section not listed is not shown.</summary>
    public IReadOnlyList<HomeSection> Sections => S.Hub.State.Look.Home;

    public bool ShowsSummary => Sections.Contains(HomeSection.Summary);

    public bool ShowsRecentlyAdded => Sections.Contains(HomeSection.RecentlyAdded);

    public bool ShowsRecentlyPlayed => Sections.Contains(HomeSection.RecentlyPlayed);

    public bool ShowsMostPlayed => Sections.Contains(HomeSection.MostPlayed);

    public bool ShowsFavourites => Sections.Contains(HomeSection.Favourites);

    /// <summary>Raised when the sections' order changed (the view moves them).</summary>
    public event Action? SectionsChanged;

    /// <summary>
    /// A song chosen in Recently Played, Most Played or Favourites plays that section from it, as on
    /// macOS (v0.1.1 played the one song); the section's songs that cannot play here are left out.
    /// </summary>
    [RelayCommand]
    private void Play(TrackItem? item)
    {
        if (item?.Ref is null)
        {
            return;
        }

        var section = new[] { RecentlyPlayed, MostPlayed, Favourites }.FirstOrDefault(list => list.Contains(item));
        var rows = section?.Where(t => t.Ref is not null && (t.IsPlayable || ReferenceEquals(t, item))).ToList() ?? [item];
        S.Send(new CoreCommand.PlayTracks(rows.Select(t => t.Ref!).ToArray(), (uint)Math.Max(0, rows.IndexOf(item))));
    }

    /// <summary>The welcome's Add Music Folder….</summary>
    [RelayCommand]
    private Task AddFolder() => LibraryActions.AddFolderAsync(S);

    /// <summary>
    /// Reads every section at once, each a query of its own on the thread pool, so Home waits for the
    /// slowest rather than for all of them one after another (v0.1.1 asked the core four times in a
    /// row). A section whose query fails stays empty and says why in the notice bar; the others
    /// still show.
    /// </summary>
    protected override async Task LoadCoreAsync()
    {
        var l = S.L;
        _readCompact = IsCompact;
        OnPropertyChanged(nameof(IsCompact));
        var statsQuery = Section(c => c.Stats());
        var addedQuery = Section(c => c.AlbumsSorted(AlbumSort.Added, true, 0, SectionSize));
        var playedQuery = Section(c => c.RecentlyPlayed(SectionSize));
        var mostQuery = Section(c => c.MostPlayed(SectionSize));
        var favouritesQuery = ShowsFavourites ? Section(c => c.Favorites(0, SectionSize)) : null;

        var st = (await statsQuery).Value;
        _songs = st?.Tracks ?? 0;
        LibrarySize = st is { Tracks: > 0 }
            ? l.Format("Home_LibrarySize", l.Plural("Count_Songs", (long)st.Tracks), l.Plural("Count_Albums", (long)st.Albums), l.Plural("Count_Artists", (long)st.Artists))
            : string.Empty;
        var added = await addedQuery;
        Show(RecentlyAdded, added.Value ?? [], (row, album) => row.Id == album.Id, i => new AlbumItem(i) { Localizer = l });
        var played = await playedQuery;
        var most = await mostQuery;
        PlayStatsAvailable = !played.IsNotAvailable && !most.IsNotAvailable;
        ShowSongs(RecentlyPlayed, played.Value);
        ShowSongs(MostPlayed, most.Value);
        var favourites = favouritesQuery is null ? QueryResult<IReadOnlyList<TrackRow>>.Failed : await favouritesQuery;
        ShowSongs(Favourites, favourites.Value);
        IsEmpty = RecentlyAdded.Count == 0 && RecentlyPlayed.Count == 0 && MostPlayed.Count == 0 && Favourites.Count == 0;
        UpdateWelcome(S.Hub.State.Sources);

        void ShowSongs(ObservableCollection<TrackItem> section, IReadOnlyList<TrackRow>? read) =>
            Show(section, read ?? [], TrackItem.IsSame, i => new TrackItem(i) { Localizer = l });
    }

    /// <summary>One section's query: whatever goes wrong with it is that section's alone, said in the notice bar.</summary>
    private async Task<QueryResult<T>> Section<T>(Func<ICoreClient, T> query)
    {
        try
        {
            return await S.QueryAsync(query);
        }
        catch (Exception e) when (e is not OperationCanceledException)
        {
            S.Notifications.Error(S.L.Get("Error_Query"), e.Message);
            return QueryResult<T>.Failed;
        }
    }

    protected override void OnSlices(SliceChange changes, CoreSnapshot state)
    {
        if (changes.HasFlag(SliceChange.Sources))
        {
            UpdateWelcome(state.Sources); // signing in to a source ends the welcome
        }

        if (changes.HasFlag(SliceChange.Settings))
        {
            FollowLayout();
        }

        if (changes.HasFlag(SliceChange.Look))
        {
            var hadFavourites = Favourites.Count > 0;
            OnPropertyChanged(nameof(Sections));
            OnPropertyChanged(nameof(ShowsSummary));
            OnPropertyChanged(nameof(ShowsRecentlyAdded));
            OnPropertyChanged(nameof(ShowsRecentlyPlayed));
            OnPropertyChanged(nameof(ShowsMostPlayed));
            OnPropertyChanged(nameof(ShowsFavourites));
            SectionsChanged?.Invoke();
            if (ShowsFavourites && !hadFavourites && Loaded)
            {
                _ = LoadAsync(); // a look that newly lists Favourites: read them
            }
        }
    }

    private void UpdateWelcome(SourcesState sources) =>
        ShowWelcome = _songs == 0 && !sources.Plugins.Any(p => p.Account is not null);

    /// <summary>A section in step with what was read: a card that stays is the same card, so a song played only moves the others along.</summary>
    private static void Show<TItem, TModel>(ObservableCollection<TItem> section, IReadOnlyList<TModel> read, Func<TItem, TModel, bool> same, Func<int, TItem> make)
        where TItem : class, IPagedItem<TModel>
    {
        Rows.Renew(section, 0, read, same, make);
        Rows.Fit(section, read.Count, make);
    }
}

/// <summary>The album grid: every album as a placeholder at once, pages filled as they scroll in.</summary>
public sealed partial class AlbumsViewModel(ShellServices services) : PageViewModel(services)
{
    /// <summary>Refresh (ADR-0044): the albums read again, and the sources' liked albums asked for again.</summary>
    protected override RefreshPage? RefreshTarget => new RefreshPage.Albums();

    /// <summary>After the library's albums, the sources' liked albums (v0.0.10), as Favourites shows their likes.</summary>
    public SourceLibrarySections Sources { get; } = new(services, SourceLibraryPage.Albums);

    protected override void OnActivated() => Sources.Activate();

    protected override void OnSlices(SliceChange changes, CoreSnapshot state)
    {
        if (changes.HasFlag(SliceChange.SourceLibrary))
        {
            Sources.Update(state.SourceLibrary);
        }
    }

    protected override void OnNotification(CoreEvent e) => Sources.OnNotification(e);

    protected override LibraryParts Shows => LibraryParts.Songs;

    private bool _choosing;
    private (AlbumSort Sort, bool Descending)? _order;

    [ObservableProperty]
    private PagedList<AlbumItem, Album>? _albums;

    [ObservableProperty]
    private AlbumSort _sort = AlbumSort.Title;

    /// <summary>The sort menu's Descending; each order starts in its own direction (newest first for Year and Recently Added).</summary>
    [ObservableProperty]
    private bool _descending;

    /// <summary>The sort menu, in the order every app lists it: Title, Artist, Year, Recently Added.</summary>
    public IReadOnlyList<AlbumSort> Sorts { get; } = [AlbumSort.Title, AlbumSort.Artist, AlbumSort.Year, AlbumSort.Added];

    /// <summary>Whether an order starts descending: newest first for Year and Recently Added, A to Z otherwise.</summary>
    public static bool DescendsFirst(AlbumSort sort) => sort is AlbumSort.Year or AlbumSort.Added;

    partial void OnSortChanged(AlbumSort value)
    {
        _choosing = true;
        Descending = DescendsFirst(value);
        _choosing = false;
        _ = LoadAsync();
    }

    partial void OnDescendingChanged(bool value)
    {
        if (!_choosing)
        {
            _ = LoadAsync();
        }
    }

    /// <summary>The empty page's Add Music Folder….</summary>
    [RelayCommand]
    private Task AddFolder() => LibraryActions.AddFolderAsync(S);

    protected override async Task LoadCoreAsync()
    {
        var stats = await S.QueryAsync(c => c.Stats());
        if (!Accept(stats))
        {
            return;
        }

        var (sort, descending) = (Sort, Descending);
        var count = (long)stats.Value!.Albums;
        if (_order == (sort, descending) && Albums?.Renew(count) == true)
        {
            return;
        }

        _order = (sort, descending);
        var list = new PagedList<AlbumItem, Album>(
            count,
            i => new AlbumItem(i) { Localizer = S.L },
            (offset, limit) => S.Core.AlbumsSorted(sort, descending, (uint)offset, (uint)limit),
            S.Ui,
            same: (row, album) => row.Id == album.Id);
        list.Start();
        Albums?.Invalidate();
        Albums = list;
        IsEmpty = list.Items.Count == 0;
    }

    [RelayCommand]
    private void Play(AlbumItem? item)
    {
        if (item is { IsLoaded: true })
        {
            S.Send(new CoreCommand.PlayCollection(new Collection.Album(item.Id), 0, false));
        }
    }
}

public sealed partial class AlbumDetailViewModel : PageViewModel
{
    /// <summary>Refresh (ADR-0044): the album's songs read again.</summary>
    protected override RefreshPage? RefreshTarget => new RefreshPage.Album(Album.Id);

    [ObservableProperty]
    private string _summary = string.Empty;

    /// <summary>Genre, year and song count under the title ("Ambient · 2024 · 12 songs").</summary>
    [ObservableProperty]
    private string _details = string.Empty;

    /// <summary>"12 songs, 48 minutes" under the last track.</summary>
    [ObservableProperty]
    private string _footer = string.Empty;

    public AlbumDetailViewModel(ShellServices services, Album album)
        : base(services)
    {
        Album = album;
        Header = new AlbumItem(album, services.L);
    }

    public Album Album { get; }

    public AlbumItem Header { get; }

    /// <summary>The album artist, shown in accent text; empty when unknown.</summary>
    public string ArtistName => Album.AlbumArtist ?? string.Empty;

    /// <summary>"Album", over its title, as a source's page says what it is.</summary>
    public string KindLabel => S.L.Get("Kind_Album");

    /// <summary>Raised when the artist link resolved to a library artist (the view opens its page).</summary>
    public event Action<Artist>? ArtistRequested;

    public ObservableCollection<TrackItem> Tracks { get; } = [];

    protected override LibraryParts Shows => LibraryParts.Songs;

    protected override IEnumerable<TrackItem> Hearted => Tracks;

    /// <summary>Discs, when the album has more than one: the view shows a heading per disc.</summary>
    public bool IsMultiDisc { get; private set; }

    protected override async Task LoadCoreAsync()
    {
        var tracks = await S.QueryAsync(c => c.AlbumTracks(Album.Id));
        if (!Accept(tracks))
        {
            return;
        }

        Tracks.Clear();
        var index = 0;
        foreach (var t in tracks.Value!)
        {
            // An album's own page leaves the album out of its rows (v0.0.10).
            var item = new TrackItem(index++) { Localizer = S.L, OnAlbumPage = true };
            item.Load(t);
            Tracks.Add(item);
        }

        IsMultiDisc = tracks.Value!.Select(t => t.DiscNo).Distinct().Count() > 1;
        var total = tracks.Value!.Aggregate(0UL, (sum, t) => sum + (t.DurationMs ?? 0));
        var songs = S.L.Plural("Count_Songs", Tracks.Count);
        Summary = S.L.Format("Album_Summary", songs, TimeFormat.Total(total, S.L));
        Footer = S.L.Format("Album_Summary", songs, TimeFormat.LongTotal(total, S.L));
        var genre = tracks.Value!.Select(t => t.Genre).FirstOrDefault(g => !string.IsNullOrWhiteSpace(g));
        var year = Album.Year?.ToString(S.L.Culture);
        Details = string.Join(" · ", new[] { genre, year, songs }.Where(p => !string.IsNullOrEmpty(p)));
        IsEmpty = Tracks.Count == 0;
        MarkCurrent(S.Hub.State.NowPlaying);
    }

    protected override void OnSlices(SliceChange changes, CoreSnapshot state)
    {
        if (changes.HasFlag(SliceChange.NowPlaying))
        {
            MarkCurrent(state.NowPlaying);
        }
    }

    /// <summary>The row of the song playing shows the level glyph.</summary>
    private void MarkCurrent(NowPlayingInfo? now)
    {
        foreach (var item in Tracks)
        {
            item.IsCurrent = now is not null && item.Ref is { } r && r == now.Track;
        }
    }

    /// <summary>Opens the album artist: the library's artist of that name, found through the core's search.</summary>
    [RelayCommand]
    private async Task OpenArtist()
    {
        if (string.IsNullOrEmpty(ArtistName))
        {
            return;
        }

        var name = ArtistName;
        var artist = await S.QueryAsync(c => TrackPlaces.FindArtist(c, name));
        if (artist.Value is { } found)
        {
            ArtistRequested?.Invoke(found);
        }
    }

    /// <summary>The album's songs, for More › Add to Playlist….</summary>
    public async Task<IReadOnlyList<TrackRef>> TracksAsync()
    {
        if (Tracks.Count > 0)
        {
            return Tracks.Select(t => t.Ref).OfType<TrackRef>().ToArray();
        }

        var id = Album.Id;
        var tracks = await S.QueryAsync(c => c.AlbumTracks(id));
        return tracks.Value?.Select(t => (TrackRef)new TrackRef.Library(t.Id)).ToArray() ?? [];
    }

    [RelayCommand]
    private void Play() => S.Send(new CoreCommand.PlayCollection(new Collection.Album(Album.Id), 0, false));

    [RelayCommand]
    private void Shuffle() => S.Send(new CoreCommand.PlayCollection(new Collection.Album(Album.Id), 0, true));

    [RelayCommand]
    private void PlayNext() => S.Send(new CoreCommand.EnqueueCollection(new Collection.Album(Album.Id), true));

    [RelayCommand]
    private void PlayLast() => S.Send(new CoreCommand.EnqueueCollection(new Collection.Album(Album.Id), false));

    [RelayCommand]
    private void PlayTrack(TrackItem? item)
    {
        if (item is not null)
        {
            S.Send(new CoreCommand.PlayCollection(new Collection.Album(Album.Id), (uint)Math.Max(0, Tracks.IndexOf(item)), false));
        }
    }
}

public sealed partial class ArtistsViewModel(ShellServices services) : PageViewModel(services)
{
    /// <summary>Refresh (ADR-0044): the artists read again, and the sources' followed artists asked for again.</summary>
    protected override RefreshPage? RefreshTarget => new RefreshPage.Artists();

    /// <summary>After the library's artists, the sources' followed artists (v0.0.10), as Favourites shows their likes.</summary>
    public SourceLibrarySections Sources { get; } = new(services, SourceLibraryPage.Artists);

    protected override void OnActivated() => Sources.Activate();

    protected override void OnSlices(SliceChange changes, CoreSnapshot state)
    {
        if (changes.HasFlag(SliceChange.SourceLibrary))
        {
            Sources.Update(state.SourceLibrary);
        }
    }

    protected override void OnNotification(CoreEvent e) => Sources.OnNotification(e);

    protected override LibraryParts Shows => LibraryParts.Songs;

    [ObservableProperty]
    private PagedList<ArtistItem, Artist>? _artists;

    /// <summary>The empty page's Add Music Folder….</summary>
    [RelayCommand]
    private Task AddFolder() => LibraryActions.AddFolderAsync(S);

    protected override async Task LoadCoreAsync()
    {
        var stats = await S.QueryAsync(c => c.Stats());
        if (!Accept(stats))
        {
            return;
        }

        var count = (long)stats.Value!.Artists;
        if (Artists?.Renew(count) == true)
        {
            return;
        }

        var list = new PagedList<ArtistItem, Artist>(
            count,
            i => new ArtistItem(i) { Localizer = S.L },
            (offset, limit) => S.Core.Artists((uint)offset, (uint)limit),
            S.Ui,
            same: (row, artist) => row.Id == artist.Id);
        list.Start();
        Artists?.Invalidate();
        Artists = list;
        IsEmpty = list.Items.Count == 0;
    }
}

public sealed partial class ArtistDetailViewModel(ShellServices services, Artist artist) : PageViewModel(services)
{
    private const uint TopSongs = 20;

    /// <summary>Refresh (ADR-0044): the artist's albums and songs read again.</summary>
    protected override RefreshPage? RefreshTarget => new RefreshPage.Artist(Artist.Id);

    public Artist Artist { get; } = artist;

    public string Name => Artist.Name;

    public ObservableCollection<AlbumItem> Albums { get; } = [];

    public ObservableCollection<TrackItem> Songs { get; } = [];

    protected override LibraryParts Shows => LibraryParts.Songs;

    protected override IEnumerable<TrackItem> Hearted => Songs;

    protected override async Task LoadCoreAsync()
    {
        var albums = await S.QueryAsync(c => c.ArtistAlbums(Artist.Id));
        Accept(albums);
        Albums.Clear();
        foreach (var a in albums.Value ?? [])
        {
            Albums.Add(new AlbumItem(a, S.L));
        }

        var songs = await S.QueryAsync(c => c.Tracks(new TrackQuery(0, TopSongs, TrackSort.Album, false, null, Artist.Id)));
        Songs.Clear();
        var index = 0;
        foreach (var t in songs.Value ?? [])
        {
            var item = new TrackItem(index++) { Localizer = S.L };
            item.Load(t);
            Songs.Add(item);
        }

        IsEmpty = Albums.Count == 0 && Songs.Count == 0;
    }

    [RelayCommand]
    private void Play() => S.Send(new CoreCommand.PlayCollection(new Collection.Artist(Artist.Id), 0, false));

    [RelayCommand]
    private void Shuffle() => S.Send(new CoreCommand.PlayCollection(new Collection.Artist(Artist.Id), 0, true));

    [RelayCommand]
    private void PlayNext() => CollectionActions.PlayNext(S, new Collection.Artist(Artist.Id));

    [RelayCommand]
    private void PlayLast() => CollectionActions.PlayLast(S, new Collection.Artist(Artist.Id));

    /// <summary>All of the artist's songs, for More › Add to Playlist….</summary>
    public async Task<IReadOnlyList<TrackRef>> TracksAsync()
    {
        var id = Artist.Id;
        var limit = Math.Max(Artist.TrackCount, TopSongs);
        var tracks = await S.QueryAsync(c => c.Tracks(new TrackQuery(0, limit, TrackSort.Album, false, null, id)));
        return tracks.Value?.Select(t => (TrackRef)new TrackRef.Library(t.Id)).ToArray() ?? [];
    }

    [RelayCommand]
    private void PlayTrack(TrackItem? item)
    {
        if (item?.Ref is not null)
        {
            S.Send(new CoreCommand.PlayTracks(Songs.Select(s => s.Ref).OfType<TrackRef>().ToArray(), (uint)Math.Max(0, Songs.IndexOf(item))));
        }
    }
}

/// <summary>
/// Every song, virtualised and sorted by the core: Play and Shuffle, then the list. Playing sends
/// the whole library in the page's order as Collection::Songs, so no song is left out and nothing
/// is paged in first (docs/core-api.md, "Commands").
/// </summary>
public sealed partial class SongsViewModel(ShellServices services) : PageViewModel(services)
{
    private bool _choosing;
    private (TrackSort Sort, bool Descending)? _order;

    protected override LibraryParts Shows => LibraryParts.Songs;

    protected override IEnumerable<TrackItem> Hearted => Songs?.Items.Where(song => song.IsLoaded) ?? [];

    /// <summary>Refresh (ADR-0044): the songs read again.</summary>
    protected override RefreshPage? RefreshTarget => new RefreshPage.Songs();

    [ObservableProperty]
    private PagedList<TrackItem, Track>? _songs;

    [ObservableProperty]
    // Artist first, as in the macOS and Android apps and the web (docs/parity.md V6).
    private TrackSort _sort = TrackSort.Artist;

    /// <summary>The sort menu's Descending; each order starts in its own direction (newest first for Year and Recently Added).</summary>
    [ObservableProperty]
    private bool _descending;

    /// <summary>The sort menu, in the order every app lists it: Title, Artist, Album, Year, Recently Added.</summary>
    public IReadOnlyList<TrackSort> Sorts { get; } = [TrackSort.Title, TrackSort.Artist, TrackSort.Album, TrackSort.Year, TrackSort.Added];

    /// <summary>Whether an order starts descending: newest first for Year and Recently Added, A to Z otherwise.</summary>
    public static bool DescendsFirst(TrackSort sort) => sort is TrackSort.Year or TrackSort.Added;

    partial void OnSortChanged(TrackSort value)
    {
        _choosing = true;
        Descending = DescendsFirst(value);
        _choosing = false;
        _ = LoadAsync();
    }

    partial void OnDescendingChanged(bool value)
    {
        if (!_choosing)
        {
            _ = LoadAsync();
        }
    }

    protected override async Task LoadCoreAsync()
    {
        var stats = await S.QueryAsync(c => c.Stats());
        if (!Accept(stats))
        {
            return;
        }

        var (sort, descending) = (Sort, Descending);
        var count = (long)stats.Value!.Tracks;
        if (_order == (sort, descending) && Songs?.Renew(count) == true)
        {
            return;
        }

        _order = (sort, descending);
        var list = new PagedList<TrackItem, Track>(
            count,
            i => new TrackItem(i) { Localizer = S.L },
            (offset, limit) => S.Core.Tracks(new TrackQuery((uint)offset, (uint)limit, sort, descending)),
            S.Ui,
            same: (row, song) => row.Ref is TrackRef.Library { Id: var id } && id == song.Id);
        list.RowsLoaded += S.Hearts.Ask; // a page's in one question, before its rows come into view
        list.Start();
        Songs?.Invalidate();
        Songs = list;
        IsEmpty = list.Items.Count == 0;
    }

    /// <summary>The whole library in this page's order.</summary>
    public Collection AllSongs => new Collection.Songs(Sort, Descending);

    /// <summary>Plays every song in this order, from the one chosen.</summary>
    [RelayCommand]
    private void PlayFrom(TrackItem? item)
    {
        if (item is not null && item.Index >= 0)
        {
            S.Send(new CoreCommand.PlayCollection(AllSongs, (uint)item.Index, false));
        }
    }

    /// <summary>Play: every song from the top, in this order.</summary>
    [RelayCommand]
    private void Play() => S.Send(new CoreCommand.PlayCollection(AllSongs, 0, false));

    /// <summary>Shuffle: every song in random order.</summary>
    [RelayCommand]
    private void Shuffle() => S.Send(new CoreCommand.PlayCollection(AllSongs, 0, true));

    /// <summary>The empty page's Add Music Folder….</summary>
    [RelayCommand]
    private Task AddFolder() => LibraryActions.AddFolderAsync(S);
}

public sealed partial class PlaylistsViewModel(ShellServices services) : PageViewModel(services)
{
    /// <summary>Refresh (ADR-0044): the playlists read again, and the sources' playlists asked for again.</summary>
    protected override RefreshPage? RefreshTarget => new RefreshPage.Playlists();

    public ObservableCollection<PlaylistItem> Playlists { get; } = [];

    /// <summary>A playlist's length and covers are its songs'.</summary>
    protected override LibraryParts Shows => LibraryParts.Playlists | LibraryParts.Songs;

    /// <summary>After the Jellyfesh playlists, the sources' playlists (ADR-0024 §3).</summary>
    public SourceLibrarySections Sources { get; } = new(services, SourceLibraryPage.Playlists);

    protected override void OnActivated() => Sources.Activate();

    protected override void OnSlices(SliceChange changes, CoreSnapshot state)
    {
        if (changes.HasFlag(SliceChange.SourceLibrary))
        {
            Sources.Update(state.SourceLibrary);
        }
    }

    /// <summary>The CSV import running, while its sheet shows (v0.0.10).</summary>
    private PlaylistImportViewModel? _import;
    private ulong _importRequest;

    /// <summary>A CSV import began: the page shows its sheet (progress, then the result).</summary>
    public event Action<PlaylistImportViewModel>? ImportStarted;

    protected override void OnNotification(CoreEvent e)
    {
        Sources.OnNotification(e);
        switch (e)
        {
            case CoreEvent.PlaylistImport pi when _importRequest != 0 && pi.Update.Request == _importRequest:
                if (_import is null)
                {
                    _import = new PlaylistImportViewModel(S, _importRequest);
                    _import.Apply(pi.Update);
                    ImportStarted?.Invoke(_import);
                }
                else
                {
                    _import.Apply(pi.Update);
                }

                if (pi.Update.Finished)
                {
                    _importRequest = 0;
                }

                break;
            case CoreEvent.CommandFailed f when _importRequest != 0 && f.Id == _importRequest:
                _importRequest = 0; // the app's notification says why
                _import?.Abort();
                break;
        }
    }

    protected override async Task LoadCoreAsync()
    {
        Sources.Activate();
        var result = await S.QueryAsync(c => c.Playlists());
        Accept(result);
        Playlists.Clear();
        foreach (var p in result.Value ?? [])
        {
            Playlists.Add(new PlaylistItem(p, S.L));
        }

        IsEmpty = Playlists.Count == 0 && !IsNotAvailable;
    }

    /// <summary>New Playlist… asks for the name before it makes anything.</summary>
    [RelayCommand]
    private Task Create() => PlaylistActions.CreateAsync(S, []);

    /// <summary>Import Playlist…: an M3U8 or a CSV file (v0.0.10); a CSV one reports in a sheet as it finds the songs.</summary>
    [RelayCommand]
    private async Task Import()
    {
        var path = await S.Platform.PickFileAsync([".m3u", ".m3u8", ".csv"]);
        if (path is not null)
        {
            _import = null;
            _importRequest = S.Send(new CoreCommand.ImportPlaylist(path));
        }
    }

    [RelayCommand]
    private void Play(PlaylistItem? item)
    {
        if (item is not null)
        {
            S.Send(new CoreCommand.PlayCollection(new Collection.Playlist(item.Id), 0, false));
        }
    }

    [RelayCommand]
    private async Task Delete(PlaylistItem? item)
    {
        if (item is not null && await S.Platform.ConfirmAsync(
                S.L.Format("Playlist_DeleteTitle", item.Name), S.L.Get("Playlist_DeleteBody"), S.L.Get("Playlist_DeleteConfirm"), S.L.Get("Action_Cancel")))
        {
            S.Send(new CoreCommand.DeletePlaylist(item.Id));
        }
    }
}

public sealed partial class PlaylistDetailViewModel : PageViewModel
{
    /// <summary>Refresh (ADR-0044): the playlist and its songs read again.</summary>
    protected override RefreshPage? RefreshTarget => new RefreshPage.Playlist(Playlist.Id);

    [ObservableProperty]
    private string _name;

    [ObservableProperty]
    private string _summary = string.Empty;

    [ObservableProperty]
    private PagedList<TrackItem, PlaylistEntry>? _entries;

    protected override LibraryParts Shows => LibraryParts.Playlists | LibraryParts.Songs;

    protected override IEnumerable<TrackItem> Hearted => Entries?.Items.Where(song => song.IsLoaded) ?? [];

    public PlaylistDetailViewModel(ShellServices services, PlaylistSummary playlist)
        : base(services)
    {
        Playlist = playlist;
        _name = playlist.Name;
    }

    public PlaylistSummary Playlist { get; private set; }

    /// <summary>Raised after Delete Playlist… removed this playlist (the page goes back).</summary>
    public event Action? Deleted;

    protected override async Task LoadCoreAsync()
    {
        var fresh = await S.QueryAsync(c => c.Playlist(Playlist.Id));
        if (!Accept(fresh))
        {
            return;
        }

        if (fresh.Value is null)
        {
            IsEmpty = true; // deleted
            return;
        }

        Playlist = fresh.Value;
        Name = Playlist.Name;
        Summary = S.L.Format("Playlist_Summary", S.L.Plural("Count_Songs", Playlist.EntryCount), TimeFormat.Total(Playlist.DurationMs, S.L));
        IsEmpty = Playlist.EntryCount == 0;
        if (Entries?.Renew(Playlist.EntryCount) == true)
        {
            return;
        }

        var id = Playlist.Id;
        var list = new PagedList<TrackItem, PlaylistEntry>(
            Playlist.EntryCount,
            i => new TrackItem(i) { Localizer = S.L },
            (offset, limit) => S.Core.PlaylistEntries(id, (uint)offset, (uint)limit),
            S.Ui,
            same: (row, entry) => row.EntryId == entry.EntryId);
        list.Start();
        Entries?.Invalidate();
        Entries = list;
    }

    [RelayCommand]
    private void Play() => S.Send(new CoreCommand.PlayCollection(new Collection.Playlist(Playlist.Id), 0, false));

    [RelayCommand]
    private void Shuffle() => S.Send(new CoreCommand.PlayCollection(new Collection.Playlist(Playlist.Id), 0, true));

    [RelayCommand]
    private void PlayNext() => CollectionActions.PlayNext(S, new Collection.Playlist(Playlist.Id));

    [RelayCommand]
    private void PlayLast() => CollectionActions.PlayLast(S, new Collection.Playlist(Playlist.Id));

    [RelayCommand]
    private void PlayTrack(TrackItem? item)
    {
        if (item is { Index: >= 0 })
        {
            S.Send(new CoreCommand.PlayCollection(new Collection.Playlist(Playlist.Id), (uint)item.Index, false));
        }
    }

    /// <summary>The playlist's songs, for More › Add to Playlist….</summary>
    public async Task<IReadOnlyList<TrackRef>> TracksAsync()
    {
        var (id, count) = (Playlist.Id, Playlist.EntryCount);
        var entries = await S.QueryAsync(c => c.PlaylistEntries(id, 0, count));
        return entries.Value?.Select(e => e.Row.Track).ToArray() ?? [];
    }

    /// <summary>Delete Playlist… asks first; the songs stay in the library.</summary>
    [RelayCommand]
    private async Task Delete()
    {
        if (await S.Platform.ConfirmAsync(
                S.L.Format("Playlist_DeleteTitle", Name), S.L.Get("Playlist_DeleteBody"), S.L.Get("Playlist_DeleteConfirm"), S.L.Get("Action_Cancel")))
        {
            S.Send(new CoreCommand.DeletePlaylist(Playlist.Id));
            Deleted?.Invoke();
        }
    }

    [RelayCommand]
    private void RemoveEntry(TrackItem? item)
    {
        if (item?.EntryId is { } entry)
        {
            S.Send(new CoreCommand.RemoveFromPlaylist(Playlist.Id, [entry]));
        }
    }

    /// <summary>The list dropped an entry at <paramref name="newIndex"/>.</summary>
    public void MoveEntry(TrackItem item, int newIndex)
    {
        if (item.EntryId is { } entry && newIndex >= 0)
        {
            S.Send(new CoreCommand.MovePlaylistEntry(Playlist.Id, entry, (uint)newIndex));
        }
    }

    [RelayCommand]
    private async Task Rename()
    {
        var name = await S.Platform.PromptTextAsync(S.L.Get("Playlist_RenameTitle"), Name, S.L.Get("Action_Rename"));
        if (!string.IsNullOrWhiteSpace(name) && name.Trim() != Name)
        {
            S.Send(new CoreCommand.RenamePlaylist(Playlist.Id, name.Trim()));
        }
    }

    [RelayCommand]
    private async Task Export()
    {
        // M3U8 or CSV, as the save dialog's file type says (the core writes CSV for a .csv path).
        var path = await S.Platform.PickSaveFileAsync(Name, [".m3u8", ".csv"]);
        if (path is null)
        {
            return;
        }

        var id = Playlist.Id;
        var done = await S.QueryAsync(c =>
        {
            c.ExportPlaylist(id, path);
            return true;
        });
        if (done.IsOk)
        {
            S.Notifications.Success(S.L.Get("Playlist_Exported"), path);
        }
    }
}

public sealed partial class FavoritesViewModel(ShellServices services) : PageViewModel(services)
{
    /// <summary>Refresh (ADR-0044): the hearts read again, and the sources' likes asked for again.</summary>
    protected override RefreshPage? RefreshTarget => new RefreshPage.Favourites();

    [ObservableProperty]
    private PagedList<TrackItem, TrackRow>? _favorites;

    protected override LibraryParts Shows => LibraryParts.Favorites | LibraryParts.Songs;

    /// <summary>After the songs marked with the heart, the sources' likes (ADR-0024 §3).</summary>
    public SourceLibrarySections Sources { get; } = new(services, SourceLibraryPage.Favourites);

    protected override void OnActivated() => Sources.Activate();

    protected override void OnSlices(SliceChange changes, CoreSnapshot state)
    {
        if (changes.HasFlag(SliceChange.SourceLibrary))
        {
            Sources.Update(state.SourceLibrary);
        }
    }

    protected override void OnNotification(CoreEvent e) => Sources.OnNotification(e);

    protected override Task LoadCoreAsync()
    {
        Sources.Activate();
        if (Favorites?.Renew(null) == true)
        {
            return Task.CompletedTask;
        }

        var list = new PagedList<TrackItem, TrackRow>(
            null,
            i => new TrackItem(i) { Localizer = S.L },
            (offset, limit) => S.Core.Favorites((uint)offset, (uint)limit),
            S.Ui,
            same: TrackItem.IsSame);
        list.Failed += e => IsNotAvailable = e.IsNotYetAvailable;
        list.PageLoaded += () => IsEmpty = list.Items.Count == 0;
        list.Start();
        Favorites?.Invalidate();
        Favorites = list;
        return Task.CompletedTask;
    }

    [RelayCommand]
    private void Play() => S.Send(new CoreCommand.PlayCollection(new Collection.Favorites(), 0, false));

    [RelayCommand]
    private void Shuffle() => S.Send(new CoreCommand.PlayCollection(new Collection.Favorites(), 0, true));

    [RelayCommand]
    private void PlayTrack(TrackItem? item)
    {
        if (item is { Index: >= 0 })
        {
            S.Send(new CoreCommand.PlayCollection(new Collection.Favorites(), (uint)item.Index, false));
        }
    }

    [RelayCommand]
    private void Unfavorite(TrackItem? item)
    {
        if (item?.Ref is { } r)
        {
            S.Send(new CoreCommand.SetFavorite(r, false));
        }
    }
}
