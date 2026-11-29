using Jellyfesh.Core;

namespace Jellyfesh.ViewModels;

/// <summary>
/// Which of the song menu's entries a list's rows offer, beyond what each song allows (docs/ui.md,
/// "Song menu"). A row that does not know whether its song is a favourite, or already on this
/// device, leaves that entry out rather than guess.
/// </summary>
/// <param name="QueueActions">Play Next and Play Last, which queue the song.</param>
/// <param name="Favourite">Add to Favourites or Remove from Favourites.</param>
/// <param name="Download">Download, for a source's song not yet on this device (ADR-0025).</param>
public sealed record SongMenuOptions(bool QueueActions = true, bool Favourite = true, bool Download = true)
{
    /// <summary>The lists of songs: Songs, albums, artists, playlists, Favourites, Home, search and browse.</summary>
    public static SongMenuOptions Default { get; } = new();

    /// <summary>
    /// The queue's rows: the song is queued already (the queue's own Play Next moves it to the top of
    /// Up Next, and Remove from Queue takes it out), and an entry knows neither its heart nor whether
    /// it is downloaded.
    /// </summary>
    public static SongMenuOptions Queue { get; } = new(QueueActions: false, Favourite: false, Download: false);

    /// <summary>The Downloads page's songs: on this device already, and the page does not know their hearts.</summary>
    public static SongMenuOptions Downloaded { get; } = new(Favourite: false, Download: false);
}

/// <summary>
/// What the song menu shows for one row (docs/ui.md, "Song menu", "Rows and cards"); TrackMenu only
/// draws it. A remote source's songs never join the queue or a playlist (ADR-0018); a source's song
/// goes to its album and artist on the source when it names them, wherever it shows (ADR-0027 §2);
/// Open in {Service} needs a link, Show in Explorer a file, and Create Synced Lyrics a library song
/// while AI Lyrics is offered.
/// </summary>
/// <param name="QueueActions">Play Next and Play Last are shown.</param>
/// <param name="CanPlay">Play Next and Play Last are enabled: the song can play here.</param>
/// <param name="AddToPlaylist">Add to Playlist… is shown.</param>
/// <param name="CanAddToPlaylist">Add to Playlist… is enabled.</param>
/// <param name="Favourite">Add to Favourites or Remove from Favourites is shown.</param>
/// <param name="CanFavourite">That entry is enabled.</param>
/// <param name="IsFavourite">It reads Remove from Favourites.</param>
/// <param name="Download">Download is shown.</param>
/// <param name="GoToAlbum">Go to Album is enabled.</param>
/// <param name="GoToArtist">Go to Artist is enabled.</param>
/// <param name="CreateSyncedLyrics">Create Synced Lyrics is shown.</param>
/// <param name="OpenInService">Open in {Service} is shown.</param>
/// <param name="ShowInExplorer">Show in Explorer is enabled.</param>
/// <param name="GetInfo">Get Info is enabled.</param>
/// <param name="CanRemove">The list's removal (from a playlist, Favourites, the queue or Downloads) is enabled.</param>
public sealed record SongMenuState(
    bool QueueActions,
    bool CanPlay,
    bool AddToPlaylist,
    bool CanAddToPlaylist,
    bool Favourite,
    bool CanFavourite,
    bool IsFavourite,
    bool Download,
    bool GoToAlbum,
    bool GoToArtist,
    bool CreateSyncedLyrics,
    bool OpenInService,
    bool ShowInExplorer,
    bool GetInfo,
    bool CanRemove)
{
    /// <summary>The menu for <paramref name="item"/> (null while the row is not known), in a list offering <paramref name="options"/>.</summary>
    public static SongMenuState For(TrackItem? item, SourcesState sources, SongMenuOptions options, bool lyricsOffered)
    {
        var loaded = item is { IsLoaded: true };
        var queues = item is null || (item.Ref is { } track && !ItemLinks.IsRemote(sources, track));
        var library = item?.Ref is TrackRef.Library;
        return new SongMenuState(
            QueueActions: options.QueueActions && queues,
            CanPlay: item is { IsLoaded: true, IsPlayable: true },
            AddToPlaylist: queues,
            CanAddToPlaylist: item is { IsLoaded: true, Ref: not null },
            Favourite: options.Favourite,
            CanFavourite: loaded && item?.Ref is TrackRef.Library or TrackRef.Source,
            IsFavourite: item?.IsFavorite == true,
            Download: options.Download && loaded && DownloadActions.For(sources, item) is not null,
            GoToAlbum: item is { IsLoaded: true } && (library || TrackPlaces.SourceAlbum(item) is not null),
            GoToArtist: item is { IsLoaded: true } && (library || TrackPlaces.SourceArtist(item) is not null),
            CreateSyncedLyrics: library && lyricsOffered,
            OpenInService: item?.Link is not null,
            ShowInExplorer: item is { IsLoaded: true } && TrackPlaces.HasFile(item),
            GetInfo: loaded && item?.Ref is not null,
            CanRemove: loaded);
    }
}
