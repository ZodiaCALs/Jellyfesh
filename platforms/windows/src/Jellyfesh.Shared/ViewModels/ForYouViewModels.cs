using System.Collections.ObjectModel;
using CommunityToolkit.Mvvm.ComponentModel;
using Jellyfesh.Core;
using Jellyfesh.Formatting;

namespace Jellyfesh.ViewModels;

/// <summary>
/// One shelf of For You (docs/ui.md v0.0.10, "For You"; ADR-0031): a source's recommendations,
/// titled with its name, with its icon, attribution and "Updated {time} ago"; a placeholder while it
/// loads with nothing yet; its error with Try Again; or a "Because You Played {artist}" shelf. Its
/// items play and open as Discover's do.
/// </summary>
public sealed class ForYouShelf
{
    private ForYouShelf(string title, IReadOnlyList<SourceItem> items, ILocalizer l)
    {
        Title = title;
        Shelf = new ShelfViewModel(new Shelf(string.Empty, title, ShelfStyle.Row, items, null), l);
    }

    public string Title { get; }

    /// <summary>Its items, a row as on Discover (SourceEntryItem and TrackItem).</summary>
    public ShelfViewModel Shelf { get; }

    /// <summary>The source of a source's shelf (its icon, Try Again); null for Because You Played.</summary>
    public string? Plugin { get; private init; }

    /// <summary>The source's icon file, as the plugin ships it.</summary>
    public string? IconUri { get; private init; }

    /// <summary>"Content from {Service}", when its terms ask for credit.</summary>
    public string? Attribution { get; private init; }

    /// <summary>"Updated 5 minutes ago", for kept recommendations.</summary>
    public string UpdatedText { get; private init; } = string.Empty;

    /// <summary>Loading with nothing yet: placeholder covers stand in for the items.</summary>
    public bool IsPlaceholder { get; private init; }

    /// <summary>Why its last load failed (Try Again asks again).</summary>
    public string? Error { get; private init; }

    public bool HasItems => !Shelf.IsEmpty;

    public bool HasError => Error is not null;

    public bool HasIcon => IconUri is not null;

    public bool HasAttribution => Attribution is not null;

    public bool HasUpdated => UpdatedText.Length > 0;

    /// <summary>A source's shelf: its recommendations, a placeholder while they load, or why they failed.</summary>
    public static ForYouShelf ForSource(ForYouSource source, PluginInfo? plugin, long nowMs, ILocalizer l) =>
        new(source.Name, source.Items, l)
        {
            Plugin = source.Plugin,
            IconUri = plugin?.Icon is { Length: > 0 } icon ? FileUris.From(icon) : null,
            Attribution = source.Attribution is null ? null : l.Format("Source_Attribution", source.Name),
            UpdatedText = source.Items.Count > 0 && source.RefreshedAtMs is { } at ? SourceLibrarySection.Updated(at, nowMs, l) : string.Empty,
            IsPlaceholder = source.Items.Count == 0 && source.Loading && source.Error is null,
            Error = source.Error,
        };

    /// <summary>"Because You Played {artist}".</summary>
    public static ForYouShelf Because(BecauseYouPlayed shelf, ILocalizer l) =>
        new(l.Format("ForYou_BecauseYouPlayed", shelf.Artist), shelf.Items, l);

    /// <summary>A shelf being made: a placeholder title and covers.</summary>
    public static ForYouShelf Placeholder(ILocalizer l) => new(string.Empty, [], l) { IsPlaceholder = true };
}

/// <summary>
/// For You's shelves (docs/ui.md v0.0.10, "For You"; ADR-0031): one for each signed-in source that
/// recommends, titled with its name, in the core's order, then the Because You Played shelves. A
/// source loading with nothing yet shows a placeholder shelf, one that failed its reason and Try
/// Again; while Because You Played is being made with none yet, two placeholder shelves. Nothing
/// anywhere and nothing loading: "Nothing for You Yet". The page asks the core when it appears (the
/// core answers at once with what it keeps and refreshes what is stale); nothing polls. The desktop
/// page and the phones' Home section use it.
/// </summary>
public sealed partial class ForYouShelves : ObservableObject
{
    private readonly ShellServices _s;
    private readonly Func<long> _nowMs;
    private ulong _version;
    private bool _known;

    [ObservableProperty]
    private bool _isEmpty;

    [ObservableProperty]
    private bool _hasShelves;

    public ForYouShelves(ShellServices s, Func<long>? nowMs = null)
    {
        _s = s;
        _nowMs = nowMs ?? (() => DateTimeOffset.UtcNow.ToUnixTimeMilliseconds());
    }

    public ObservableCollection<ForYouShelf> Shelves { get; } = [];

    /// <summary>Raised when an album, artist or playlist should open its page (the view navigates).</summary>
    public event Action<SourceTarget>? OpenRequested;

    /// <summary>The page or section appeared: the kept shelves at once, then what was stale.</summary>
    public void Activate() => _s.Send(new CoreCommand.RefreshForYou(null));

    /// <summary>The core's answers (Event.ForYou).</summary>
    public void OnNotification(CoreEvent e)
    {
        if (e is CoreEvent.ForYou f && (!_known || f.Snapshot.Version >= _version))
        {
            _known = true;
            _version = f.Snapshot.Version;
            Update(f.Snapshot);
        }
    }

    public void Update(ForYouSnapshot snapshot)
    {
        var now = _nowMs();
        var sources = _s.Hub.State.Sources;
        var shelves = new List<ForYouShelf>();
        foreach (var source in snapshot.Sources)
        {
            if (source.Items.Count > 0 || source.Loading || source.Error is not null)
            {
                shelves.Add(ForYouShelf.ForSource(source, sources.Find(source.Plugin), now, _s.L));
            }
        }

        foreach (var because in snapshot.Because.Where(b => b.Items.Count > 0))
        {
            shelves.Add(ForYouShelf.Because(because, _s.L));
        }

        if (snapshot.BecauseLoading && !snapshot.Because.Any(b => b.Items.Count > 0))
        {
            shelves.Add(ForYouShelf.Placeholder(_s.L));
            shelves.Add(ForYouShelf.Placeholder(_s.L));
        }

        Shelves.Clear();
        foreach (var shelf in shelves)
        {
            Shelves.Add(shelf);
        }

        HasShelves = Shelves.Count > 0;
        IsEmpty = Shelves.Count == 0;
    }

    /// <summary>Try Again on a source's shelf: that source's recommendations again.</summary>
    public void TryAgain(ForYouShelf? shelf)
    {
        if (shelf?.Plugin is { } plugin)
        {
            _s.Send(new CoreCommand.RefreshForYou(plugin));
        }
    }

    /// <summary>An item of a shelf: a song plays with the shelf's songs after it; an album, artist or playlist opens; else its link.</summary>
    public void Open(ForYouShelf shelf, object? row)
    {
        switch (row)
        {
            case SourceEntryItem entry when entry.OpensPage:
                OpenRequested?.Invoke(SourceTarget.Of(entry.Item));
                break;
            case SourceEntryItem entry when entry.Link is not null:
                ItemLinks.Open(_s, entry.Link);
                break;
            case TrackItem { IsPlayable: true, Ref: not null } track:
                var tracks = shelf.Shelf.Items.OfType<TrackItem>().Where(t => t.IsPlayable && t.Ref is not null).ToList();
                _s.Send(new CoreCommand.PlayTracks(tracks.Select(t => t.Ref!).ToArray(), (uint)Math.Max(0, tracks.IndexOf(track))));
                break;
            case TrackItem { Link: { } link }:
                ItemLinks.Open(_s, link);
                break;
        }
    }
}

/// <summary>For You, the desktop page after Home in the sidebar.</summary>
public sealed partial class ForYouViewModel(ShellServices services) : PageViewModel(services)
{
    public ForYouShelves ForYou { get; } = new(services);

    /// <summary>Refresh (ADR-0044): every shelf and Because You Played, however new.</summary>
    protected override RefreshPage? RefreshTarget => new RefreshPage.ForYou();

    /// <summary>It is asked for when the page shows, and is not to change under somebody's eyes because a song was played.</summary>
    protected override LibraryParts Shows => LibraryParts.None;

    protected override IEnumerable<TrackItem> Hearted => ForYou.Shelves.SelectMany(shelf => shelf.Shelf.Items).OfType<TrackItem>();

    protected override void OnActivated() => ForYou.Activate();

    protected override void OnNotification(CoreEvent e) => ForYou.OnNotification(e);

    protected override Task LoadCoreAsync()
    {
        ForYou.Activate();
        return Task.CompletedTask;
    }
}

/// <summary>
/// A CSV playlist import (docs/ui.md v0.0.10, "CSV playlists"; ADR-0031), from the core's
/// PlaylistImport updates for its ImportPlaylist command: while it searches, "Finding Songs… {done}
/// of {total}" and Cancel (the songs found so far are kept); then "{found} of {total} songs found",
/// the songs not found by title and artist, and Done.
/// </summary>
public sealed partial class PlaylistImportViewModel(ShellServices s, ulong request) : ObservableObject
{
    [ObservableProperty]
    private string _name = string.Empty;

    [ObservableProperty]
    private string _progressText = string.Empty;

    /// <summary>0 to 100, for the progress bar.</summary>
    [ObservableProperty]
    private double _percent;

    [ObservableProperty]
    private bool _isFinished;

    [ObservableProperty]
    private string _resultText = string.Empty;

    [ObservableProperty]
    private bool _isCancelling;

    /// <summary>The ImportPlaylist command's id.</summary>
    public ulong Request { get; } = request;

    /// <summary>The songs not found, "Title — Artist", in the file's order.</summary>
    public ObservableCollection<string> Missing { get; } = [];

    public bool HasMissing => Missing.Count > 0;

    /// <summary>The playlist made; null when nothing was found (no empty playlist is made).</summary>
    public long? Playlist { get; private set; }

    /// <summary>The import's state changed (the sheet follows it).</summary>
    public void Apply(PlaylistImportUpdate update)
    {
        if (update.Request != Request)
        {
            return;
        }

        Name = update.Name;
        ProgressText = s.L.Format("PlaylistImport_Finding", update.Done, update.Total);
        Percent = update.Total == 0 ? 0 : Math.Min(100, update.Done * 100.0 / update.Total);
        ResultText = s.L.Format("PlaylistImport_Found", update.Found, update.Total);
        Playlist = update.Playlist;
        if (update.Finished && !IsFinished)
        {
            Missing.Clear();
            foreach (var song in update.Missing)
            {
                Missing.Add(string.IsNullOrWhiteSpace(song.Artist) ? song.Title : s.L.Format("PlaylistImport_Missing", song.Title, song.Artist));
            }

            OnPropertyChanged(nameof(HasMissing));
        }

        IsFinished = update.Finished;
    }

    /// <summary>The import ended without a result (the core refused the file and says why): the sheet can close.</summary>
    public void Abort()
    {
        ResultText = string.Empty;
        IsFinished = true;
    }

    /// <summary>Cancel: the core stops searching, keeps what it found and goes on to the result.</summary>
    public void Cancel()
    {
        if (!IsFinished && !IsCancelling)
        {
            IsCancelling = true;
            s.Send(new CoreCommand.CancelPlaylistImport(Request));
        }
    }
}
