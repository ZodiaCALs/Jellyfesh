using CommunityToolkit.Mvvm.ComponentModel;
using Jellyfesh.Collections;
using Jellyfesh.Core;
using Jellyfesh.Formatting;
using Jellyfesh.Services;

namespace Jellyfesh.ViewModels;

/// <summary>
/// A row with artwork. The view asks for the artwork when it realises the row and cancels when
/// the row is recycled, so thumbnails load off the UI thread and only for what is on screen.
/// </summary>
public abstract partial class ArtworkItem : ObservableObject
{
    private CancellationTokenSource? _artwork;

    /// <summary>What the picture was last made of (<see cref="SetArtwork(ArtworkRef?, string?)"/>).</summary>
    private (ArtworkRef? Artwork, string? Hash)? _given;
    private (ThumbnailService Service, double Pixels)? _wanted;
    private string? _artworkHash;
    private string? _sourceUrl;

    [ObservableProperty]
    private string? _artworkUri;

    /// <summary>
    /// The library artwork hash (for thumbnails), when the row has one. A placeholder row that was
    /// realised before its page arrived loads its thumbnail as soon as the hash is known.
    /// </summary>
    public string? ArtworkHash
    {
        get => _artworkHash;
        protected set
        {
            _artworkHash = value;
            if (_wanted is { } wanted && value is not null && ArtworkUri is null)
            {
                RequestArtwork(wanted.Service, wanted.Pixels);
            }
        }
    }

    /// <summary>
    /// A source picture's URL, which only the core fetches (docs/core-api.md, "Covers"): the row
    /// shows its placeholder until the core has the file.
    /// </summary>
    public string? SourceArtworkUrl
    {
        get => _sourceUrl;
        protected set
        {
            _sourceUrl = value;
            if (_wanted is { } wanted && value is not null && ArtworkUri is null)
            {
                RequestArtwork(wanted.Service, wanted.Pixels);
            }
        }
    }

    /// <summary>
    /// Loads the picture at about <paramref name="pixels"/> device pixels (now, or once the hash or
    /// the source URL is known): a library thumbnail by hash, else a source picture by URL.
    /// </summary>
    public async void RequestArtwork(ThumbnailService thumbnails, double pixels)
    {
        _wanted = (thumbnails, pixels);
        if (ArtworkUri is not null || (ArtworkHash is null && SourceArtworkUrl is null) || _artwork is not null)
        {
            return;
        }

        var cts = new CancellationTokenSource();
        _artwork = cts;
        try
        {
            var size = ThumbnailService.SizeFor(pixels);
            var path = ArtworkHash is { } hash
                ? await thumbnails.GetAsync(hash, size, cts.Token)
                : await thumbnails.GetSourceAsync(SourceArtworkUrl, size, cts.Token);
            if (!cts.IsCancellationRequested && path is not null && FileUris.From(path) is { } uri)
            {
                ArtworkUri = uri;
            }
        }
        catch (OperationCanceledException)
        {
            // The row scrolled away.
        }
        catch (Exception e)
        {
            // async void: an exception would end the app. The row keeps its placeholder.
            System.Diagnostics.Debug.WriteLine($"artwork {ArtworkHash ?? SourceArtworkUrl}: {e.Message}");
        }
        finally
        {
            if (ReferenceEquals(_artwork, cts))
            {
                _artwork = null;
            }

            cts.Dispose();
        }
    }

    /// <summary>The row was recycled: stop waiting for its thumbnail.</summary>
    public void CancelArtwork()
    {
        _wanted = null;
        _artwork?.Cancel();
        _artwork = null;
    }

    /// <summary>
    /// The row's picture: a library hash (thumbnails), a file to show as it is, or a source URL the
    /// core fetches when the row is shown.
    /// </summary>
    protected void SetArtwork(ArtworkRef? artwork, string? hash)
    {
        if (_given == (artwork, hash))
        {
            return; // read again: the picture that shows is still its own
        }

        _given = (artwork, hash);
        _artwork?.Cancel(); // the picture of what the row showed before
        _artwork = null;
        ArtworkUri = artwork is ArtworkRef.File f ? FileUris.From(f.Path) : null;
        ArtworkHash = hash;
        SourceArtworkUrl = hash is null && artwork is ArtworkRef.Url u ? u.Address : null;
    }

    /// <summary>
    /// A search or browse result's picture: a library item's cover by its hash, as library albums
    /// load theirs, before the item's own picture (a library song in merged search results can also
    /// carry a source's); without a hash, its own picture (docs/core-api.md, "Covers").
    /// </summary>
    protected void SetArtwork(SourceItem item) =>
        SetArtwork(item.ArtworkHash is null ? item.Artwork : null, item.ArtworkHash);
}

public sealed partial class AlbumItem : ArtworkItem, IPagedItem<Album>
{
    [ObservableProperty]
    private string _title = string.Empty;

    [ObservableProperty]
    private string _subtitle = string.Empty;

    [ObservableProperty]
    private bool _isLoaded;

    public AlbumItem(int index) => Index = index;

    public AlbumItem(Album album, ILocalizer l)
        : this(-1)
    {
        Load(album, l);
    }

    public int Index { get; set; }

    public long Id { get; private set; }

    public Album? Model { get; private set; }

    public ILocalizer? Localizer { get; set; }

    public void Load(Album model) => Load(model, Localizer ?? KeyLocalizer.Instance);

    public void Load(Album model, ILocalizer l)
    {
        Model = model;
        Id = model.Id;
        Title = model.Title;
        var artist = model.AlbumArtist ?? l.Get("Library_UnknownArtist");
        Subtitle = model.Year is { } year ? l.Format("Album_ArtistYear", artist, year) : artist;
        SetArtwork(null, model.ArtworkHash);
        IsLoaded = true;
        OnPropertyChanged(nameof(AccessibleName));
    }

    /// <summary>"Title, Artist · Year" for Narrator.</summary>
    public string AccessibleName => Join(Title, Subtitle);

    public override string ToString() => AccessibleName;

    internal static string Join(params string?[] parts) =>
        string.Join(", ", parts.Where(p => !string.IsNullOrEmpty(p)));
}

public sealed partial class ArtistItem : ObservableObject, IPagedItem<Artist>
{
    [ObservableProperty]
    private string _name = string.Empty;

    [ObservableProperty]
    private string _subtitle = string.Empty;

    [ObservableProperty]
    private bool _isLoaded;

    public ArtistItem(int index) => Index = index;

    public int Index { get; set; }

    public long Id { get; private set; }

    public Artist? Model { get; private set; }

    public ILocalizer? Localizer { get; set; }

    /// <summary>The first letter, for the round monogram that stands in for artist images.</summary>
    public string Monogram => Name.Length > 0 ? char.ToUpperInvariant(Name[0]).ToString() : string.Empty;

    public void Load(Artist model)
    {
        var l = Localizer ?? KeyLocalizer.Instance;
        Model = model;
        Id = model.Id;
        Name = model.Name;
        Subtitle = l.Plural("Count_Songs", model.TrackCount);
        OnPropertyChanged(nameof(Monogram));
        IsLoaded = true;
        OnPropertyChanged(nameof(AccessibleName));
    }

    public string AccessibleName => AlbumItem.Join(Name, Subtitle);

    public override string ToString() => AccessibleName;
}

/// <summary>
/// A track row from the library, a playlist, favourites, history or a source. Song rows (docs/ui.md,
/// "Rows, glass and Misty 1.2", v0.0.10) show the heart, and the artist and the album as links to
/// their pages: <see cref="ShowsHeart"/>, <see cref="HeartLabel"/>, <see cref="HasArtistPage"/>,
/// <see cref="AlbumShown"/> and <see cref="HasAlbumPage"/> say what each row has.
/// </summary>
public sealed partial class TrackItem : ArtworkItem, IPagedItem<Track>, IPagedItem<TrackRow>, IPagedItem<PlaylistEntry>
{
    private bool _askingHeart;
    private bool _libraryAlbum;
    private bool _libraryArtist;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(HeartLabel))]
    private string _title = string.Empty;

    [ObservableProperty]
    private string _subtitle = string.Empty;

    [ObservableProperty]
    private string _duration = string.Empty;

    [ObservableProperty]
    private string _number = string.Empty;

    [ObservableProperty]
    private bool _isLoaded;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(HeartLabel))]
    [NotifyPropertyChangedFor(nameof(HeartHint))]
    private bool _isFavorite;

    /// <summary>
    /// <see cref="IsFavorite"/> is known: the row's list says (Favourites, a playlist, Recently
    /// Played), or the core answered <see cref="Hearts"/>. The heart shows only then, so a
    /// row never shows a guess.
    /// </summary>
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(ShowsHeart))]
    private bool _heartKnown;

    [ObservableProperty]
    private bool _isMissing;

    /// <summary>The Downloaded mark (ADR-0025): the song's file is on this device.</summary>
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(AccessibleName))]
    private bool _isDownloaded;

    [ObservableProperty]
    private bool _isCurrent;

    [ObservableProperty]
    private bool _isPlayable = true;

    [ObservableProperty]
    private string _origin = string.Empty;

    public TrackItem(int index) => Index = index;

    public int Index { get; set; }

    public TrackRef? Ref { get; private set; }

    /// <summary>How often the person has given or taken its heart here: an answer from before says what was.</summary>
    internal int HeartTurn { get; private set; }

    /// <summary>The playlist entry id, for rows of a playlist.</summary>
    public long? EntryId { get; private set; }

    /// <summary>Why a source item cannot play here (region, paywall); never bypassed.</summary>
    public string? UnplayableReason { get; private set; }

    /// <summary>The reason shown on the row, beside its other facts: only while it cannot play.</summary>
    public string UnplayableNote => IsPlayable ? string.Empty : UnplayableReason ?? string.Empty;

    /// <summary>The source the row comes from (its plugin id), for Open in {Service}; null for library rows.</summary>
    public string? SourceId { get; private set; }

    /// <summary>Opens the song in its service (Open in {Service}), when its source declares links.</summary>
    public string? Link { get; private set; }

    /// <summary>Its length, for a page's total ("12 songs, 48 minutes").</summary>
    public ulong? DurationMs { get; private set; }

    /// <summary>Its place among everything its source listed for the page (songs or not), for PlayCollection's start.</summary>
    public int? SourceIndex { get; init; }

    /// <summary>It cannot play here but has a link: choosing the row opens the link (docs/ui.md).</summary>
    public bool OpensLink => !IsPlayable && Link is not null;

    public ILocalizer? Localizer { get; set; }

    /// <summary>"Title, Artist, Album, 3:52" for Narrator (and the source, for search results; why it cannot play).</summary>
    public string AccessibleName => string.Join(", ", new[] { Title, Subtitle, AlbumShown ? AlbumName : null, Duration, Origin, UnplayableNote, IsDownloaded ? DownloadedWord : null }.Where(s => !string.IsNullOrEmpty(s)));

    /// <summary>The song's album, as the row shows it; null when unknown.</summary>
    public string? AlbumName { get; private set; }

    /// <summary>The row is on its album's own page, which leaves the album out of its rows.</summary>
    public bool OnAlbumPage { get; init; }

    /// <summary>The row shows its album: it knows it, off the album's own page (its own column from 720 epx, else after the artist).</summary>
    public bool AlbumShown => !OnAlbumPage && !string.IsNullOrEmpty(AlbumName);

    /// <summary>
    /// The album's name opens its page, as Go to Album does: a library song's album, or the album its
    /// source names. A name without a page is plain text.
    /// </summary>
    public bool HasAlbumPage => IsLoaded && (Ref is TrackRef.Library ? _libraryAlbum : TrackPlaces.SourceAlbum(this) is not null);

    /// <summary>The artist's name opens its page, as Go to Artist does: a library song's named artist, or the artist its source names.</summary>
    public bool HasArtistPage => IsLoaded && (Ref is TrackRef.Library ? _libraryArtist : TrackPlaces.SourceArtist(this) is not null);

    /// <summary>The song can be a favourite: a library or source song (Jellyfesh's favourites; a source's likes stay read-only).</summary>
    public bool CanHeart => IsLoaded && Ref is TrackRef.Library or TrackRef.Source;

    /// <summary>The row shows its heart: on every song row, the playing one too, once its state is known.</summary>
    public bool ShowsHeart => CanHeart && HeartKnown;

    /// <summary>The heart's name for Narrator, naming the song: "Add {title} to Favourites" or "Remove {title} from Favourites".</summary>
    public string HeartLabel => (Localizer ?? KeyLocalizer.Instance).Format(IsFavorite ? "Row_RemoveFromFavourites" : "Row_AddToFavourites", Title);

    /// <summary>The heart's tooltip, the song menu's words: Add to Favourites or Remove from Favourites.</summary>
    public string HeartHint => (Localizer ?? KeyLocalizer.Instance).Get(IsFavorite ? "Menu_Unfavorite" : "Menu_Favorite");

    /// <summary>"Downloaded", for Narrator.</summary>
    private string DownloadedWord => (Localizer ?? KeyLocalizer.Instance).Get("Track_Downloaded");

    public void Load(Track model)
    {
        var l = Localizer ?? KeyLocalizer.Instance;
        Is(new TrackRef.Library(model.Id));
        Title = model.Title;
        Subtitle = model.Artist ?? l.Get("Library_UnknownArtist");
        Duration = TimeFormat.Duration(model.DurationMs);
        DurationMs = model.DurationMs;
        Number = model.TrackNo?.ToString(l.Culture) ?? string.Empty;
        AlbumName = model.Album;
        _libraryAlbum = model.AlbumId is not null && !string.IsNullOrEmpty(model.Album);
        _libraryArtist = !string.IsNullOrEmpty(model.Artist ?? model.AlbumArtist);
        SetArtwork(null, model.ArtworkHash);
        Done();
    }

    public void Load(TrackRow row)
    {
        var l = Localizer ?? KeyLocalizer.Instance;
        Is(row.Track);
        Title = row.Title;
        Subtitle = row.Artist ?? l.Get("Library_UnknownArtist");
        Duration = TimeFormat.Duration(row.DurationMs);
        DurationMs = row.DurationMs;
        IsFavorite = row.Favorite;
        HeartKnown = true;
        IsMissing = row.Missing;
        IsDownloaded = row.Downloaded;
        IsPlayable = !row.Missing;

        // A source's song keeps its album, artist and link wherever it shows (v0.0.9, ADR-0027 §2),
        // for Go to Album, Go to Artist and Open in {Service}; rows stored before have none.
        var source = (row.Track as TrackRef.Source)?.Track;
        SourceId = source?.Plugin;
        Link = ItemLinks.Usable(row.Link);
        SourceAlbumId = row.AlbumId ?? source?.AlbumId;
        SourceArtistId = row.ArtistId ?? source?.ArtistId;
        SourceAlbum = row.Album ?? source?.Album;
        AlbumName = SourceAlbum;
        _libraryAlbum = !string.IsNullOrEmpty(row.Album);
        _libraryArtist = !string.IsNullOrEmpty(row.Artist);
        SetArtwork(row.Artwork, row.ArtworkHash);
        Done();
    }

    /// <summary>The row shows this song already.</summary>
    internal static bool IsSame(TrackItem item, TrackRow row) => item.Ref == row.Track;

    public void Load(PlaylistEntry entry)
    {
        EntryId = entry.EntryId;
        Load(entry.Row);
    }

    public void Load(SourceItem item)
    {
        var l = Localizer ?? KeyLocalizer.Instance;
        Is(item.Track);
        Title = item.Title;
        Subtitle = item.Subtitle ?? string.Empty;
        Duration = TimeFormat.Duration(item.DurationMs);
        DurationMs = item.DurationMs;
        IsPlayable = item.Playable && item.Track is not null;
        UnplayableReason = item.UnplayableReason ?? (item.Playable ? null : l.Get("Track_Unplayable"));
        SourceId = item.Source;
        Link = ItemLinks.Usable(item.Link);
        SourceAlbumId = item.AlbumId;
        SourceArtistId = item.ArtistId;
        SourceAlbum = item.Album;
        AlbumName = item.Album;
        IsDownloaded = item.Downloaded;
        SetArtwork(item);
        Done();
    }

    /// <summary>A source song's album on its source (Go to Album), with its title.</summary>
    public string? SourceAlbumId { get; private set; }

    public string? SourceAlbum { get; private set; }

    /// <summary>A source song's artist on its source (Go to Artist).</summary>
    public string? SourceArtistId { get; private set; }

    partial void OnOriginChanged(string value) => OnPropertyChanged(nameof(AccessibleName));

    /// <summary>
    /// Whether the core is to be asked if the song is a favourite: once, for a row whose list does not say
    /// (<see cref="Hearts"/>). The answer comes to <see cref="TakeHeart"/>.
    /// </summary>
    internal bool AsksHeart([System.Diagnostics.CodeAnalysis.NotNullWhen(true)] out TrackRef? track)
    {
        track = Ref;
        if (HeartKnown || _askingHeart || !CanHeart || track is null)
        {
            return false;
        }

        _askingHeart = true;
        return true;
    }

    /// <summary>
    /// The core's answer about <paramref name="track"/>; null when it could not say. The row may show another song by now, or the
    /// person has given or taken its heart since it was asked about (<see cref="HeartTurn"/>).
    /// </summary>
    internal void TakeHeart(TrackRef track, bool? favourite, int turn)
    {
        _askingHeart = false;
        if (favourite is { } known && Ref == track && turn == HeartTurn)
        {
            IsFavorite = known;
            HeartKnown = true;
        }
    }

    /// <summary>The person gives its heart, or takes it: it shows at once.</summary>
    internal void TurnHeart()
    {
        HeartTurn++;
        IsFavorite = !IsFavorite;
        HeartKnown = true;
    }

    /// <summary>The row is this song's now; of another one's heart nothing is known.</summary>
    private void Is(TrackRef? track)
    {
        if (Ref is not null && Ref != track)
        {
            HeartTurn++;
            (HeartKnown, IsFavorite, _askingHeart) = (false, false, false);
        }

        Ref = track;
    }

    public override string ToString() => AccessibleName;

    private void Done()
    {
        IsLoaded = true;
        OnPropertyChanged(nameof(UnplayableNote));
        OnPropertyChanged(nameof(AccessibleName));
        OnPropertyChanged(nameof(AlbumName));
        OnPropertyChanged(nameof(AlbumShown));
        OnPropertyChanged(nameof(HasAlbumPage));
        OnPropertyChanged(nameof(HasArtistPage));
        OnPropertyChanged(nameof(CanHeart));
        OnPropertyChanged(nameof(ShowsHeart));
    }
}

public sealed partial class PlaylistItem : ArtworkItem
{
    public PlaylistItem(PlaylistSummary model, ILocalizer l)
    {
        Model = model;
        Id = model.Id;
        Name = model.Name;
        Subtitle = l.Format("Playlist_Summary", l.Plural("Count_Songs", model.EntryCount), TimeFormat.Total(model.DurationMs, l));
        ArtworkHash = model.ArtworkHash;
        EntryCount = model.EntryCount;
    }

    public PlaylistSummary Model { get; }

    public long Id { get; }

    public string Name { get; }

    public string Subtitle { get; }

    public uint EntryCount { get; }

    public override string ToString() => AlbumItem.Join(Name, Subtitle);
}

/// <summary>A search or browse result that is not a track (album, artist, playlist, folder).</summary>
public sealed class SourceEntryItem : ArtworkItem
{
    public SourceEntryItem(SourceItem item, ILocalizer l)
    {
        Item = item;
        Title = item.Title;
        Subtitle = item.Subtitle ?? string.Empty;
        KindLabel = l.Get("Kind_" + item.Kind);
        Link = ItemLinks.Usable(item.Link);
        SetArtwork(item);
    }

    /// <summary>Opens the album, artist, playlist or folder in its service (Open in {Service}).</summary>
    public string? Link { get; }

    public bool HasLink => Link is not null;

    public SourceItem Item { get; }

    public string Title { get; }

    public string Subtitle { get; }

    public string KindLabel { get; }

    /// <summary>The sources that have this entry, for search results ("Jellyfin · Subsonic").</summary>
    public string Origin { get; init; } = string.Empty;

    /// <summary>A source playlist whose songs the service lists only in its own app is false (SourceLibraryEntry.songs_listed).</summary>
    public bool SongsListed { get; init; } = true;

    public bool CanPlay => Item.Playable && Item.Kind is ItemKind.Album or ItemKind.Playlist;

    /// <summary>
    /// Choosing it opens its page: a folder or an artist always, an album or a playlist unless it
    /// cannot play here and has a link, which it then opens instead (docs/ui.md).
    /// </summary>
    public bool OpensPage => Item.Kind is ItemKind.Folder or ItemKind.Artist || (Item.Kind is ItemKind.Album or ItemKind.Playlist && (Item.Playable || !HasLink));

    public string AccessibleName => AlbumItem.Join(Title, Subtitle, KindLabel, Origin);

    public override string ToString() => AccessibleName;
}
