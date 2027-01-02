using System.Collections.ObjectModel;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Jellyfesh.Collections;
using Jellyfesh.Core;
using Jellyfesh.Formatting;

namespace Jellyfesh.ViewModels;

/// <summary>A queue entry with what to show for it.</summary>
public sealed partial class QueueEntryItem : ArtworkItem
{
    [ObservableProperty]
    private string _title = string.Empty;

    [ObservableProperty]
    private string _subtitle = string.Empty;

    [ObservableProperty]
    private string _duration = string.Empty;

    public QueueEntryItem(QueueItem item, ILocalizer? l = null)
    {
        Uid = item.Uid;
        Ref = item.Track;
        Link = item.Link;
        Song = new TrackItem(0) { Localizer = l };
        Song.Load(SongRow(item.Track, null, item.Link));
    }

    public ulong Uid { get; }

    public TrackRef Ref { get; }

    /// <summary>A source song's page in its service (Open in {Service}), as the core sent it with the entry.</summary>
    public string? Link { get; }

    /// <summary>
    /// The entry's song, as the song menu reads it (docs/ui.md, "Song menu", "Rows and cards"): a
    /// source's song keeps the album and artist it was queued with (SourceTrack's ids, ADR-0027 §2)
    /// and its link; a library song finds its album, artist and file through the core.
    /// </summary>
    public TrackItem Song { get; }

    internal bool Resolved { get; private set; }

    internal void Show(string title, string? subtitle, ulong? durationMs, string? artworkHash, string? artworkUrl)
    {
        Title = title;
        Subtitle = subtitle ?? string.Empty;
        Duration = TimeFormat.Duration(durationMs);
        ArtworkHash = artworkHash;
        if (artworkHash is null && artworkUrl is not null)
        {
            SourceArtworkUrl = artworkUrl; // the core fetches it when the row is shown
        }

        Resolved = true;
        OnPropertyChanged(nameof(AccessibleName));
    }

    public string AccessibleName => AlbumItem.Join(Title, Subtitle, Duration);

    public override string ToString() => AccessibleName;

    /// <summary>The song of a queue entry: what its track carries and its link, with a library track's facts once they are read.</summary>
    internal static TrackRow SongRow(TrackRef track, Track? library, string? link) => track switch
    {
        TrackRef.Source s => new TrackRow(track, s.Track.Title, s.Track.Artist, s.Track.Album, s.Track.DurationMs, null, null, false, false, Link: link),
        TrackRef.File f => new TrackRow(track, Path.GetFileNameWithoutExtension(f.Path), null, null, null, null, null, false, false, Link: link),
        _ => new TrackRow(track, library?.Title ?? string.Empty, library?.Artist, library?.Album, library?.DurationMs, null, library?.ArtworkHash, false, false, Link: link),
    };
}

/// <summary>
/// The play queue: the current entry and what follows, in playback order. The slice carries the
/// next 50 entries; longer queues page in through QueueWindow as the list scrolls, and stay while the
/// queue goes on: whoever has scrolled down it keeps their place when the next song begins. Reordering by
/// drag sends MoveInQueue; the next Queue slice is the truth.
/// </summary>
public sealed partial class QueueViewModel : ObservableObject
{
    private const uint PageSize = 100;

    private readonly ShellServices _s;
    private readonly Dictionary<long, Track?> _tracks = [];
    private QueueState _queue = QueueState.Initial;
    private bool _loadingMore;

    [ObservableProperty]
    private QueueEntryItem? _current;

    [ObservableProperty]
    private bool _isEmpty = true;

    [ObservableProperty]
    private string _summary = string.Empty;

    public QueueViewModel(ShellServices services) => _s = services;

    /// <summary>The entries after the current one.</summary>
    public ObservableCollection<QueueEntryItem> UpNext { get; } = [];

    /// <summary>More entries exist than are loaded.</summary>
    public bool HasMore => UpNext.Count < RemainingCount;

    private uint RemainingCount => _queue.Position is { } p ? _queue.Length - p - 1 : _queue.Length;

    /// <summary>Where Up Next begins in the whole queue.</summary>
    private uint Start => _queue.Position is { } p ? p + 1 : 0;

    public void OnQueue(QueueState queue)
    {
        _queue = queue;
        var known = UpNext.ToDictionary(i => i.Uid);
        if (Current is not null)
        {
            known[Current.Uid] = Current;
        }

        var before = Current;
        Current = queue.Current is { } c ? Reuse(known, c) : null;
        if (UpNext.Count > queue.UpNext.Count && GoesOn(queue.UpNext))
        {
            // The song that was playing may be among them again (Previous); what stands further down is another row.
            Rows.Follow(UpNext, 0, queue.UpNext, IsOf, item => before?.Uid == item.Uid ? before : new QueueEntryItem(item, _s.L));
            _ = RenewRestAsync();
        }
        else
        {
            Sync([.. queue.UpNext.Select(i => Reuse(known, i))]);
        }

        IsEmpty = queue.Length == 0;
        Summary = IsEmpty ? string.Empty : _s.L.Plural("Count_Songs", queue.Length);
        OnPropertyChanged(nameof(HasMore));
        _ = ResolveAsync([.. (Current is null ? [] : new[] { Current }), .. UpNext]);
    }

    private static bool IsOf(QueueEntryItem row, QueueItem item) => row.Uid == item.Uid;

    /// <summary>
    /// The queue is the one that shows, a few entries further or with one that came, went or moved, and not another or a shuffled
    /// one: most of what comes next stands among the first rows.
    /// </summary>
    private bool GoesOn(IReadOnlyList<QueueItem> next)
    {
        var first = UpNext.Take(next.Count * 2).Select(i => i.Uid).ToHashSet();
        return next.Count(i => first.Contains(i.Uid)) * 2 > next.Count;
    }

    /// <summary>The entries paged in after the slice's are read again in their places: what changed may have been among them.</summary>
    private async Task RenewRestAsync()
    {
        var (version, from) = (_queue.Version, _queue.UpNext.Count);
        var (offset, count) = (Start + (uint)from, (uint)Math.Max(0, UpNext.Count - from));
        var rest = await _s.QueryAsync(core => core.QueueWindow(offset, count));
        if (!rest.IsOk || version != _queue.Version)
        {
            return;
        }

        Rows.Follow(UpNext, from, rest.Value!, IsOf, item => new QueueEntryItem(item, _s.L));
        Cut(from + rest.Value!.Count);
        OnPropertyChanged(nameof(HasMore));
        await ResolveAsync([.. UpNext]);
    }

    /// <summary>The list showed a row near the end: page in the next entries.</summary>
    public async void LoadMoreIfNeeded(int realizedIndex)
    {
        if (_loadingMore || !HasMore || realizedIndex < UpNext.Count - 20)
        {
            return;
        }

        _loadingMore = true;
        try
        {
            var offset = Start + (uint)UpNext.Count;
            var version = _queue.Version;
            var page = await _s.QueryAsync(core => core.QueueWindow(offset, PageSize));
            if (!page.IsOk || version != _queue.Version)
            {
                return;
            }

            var added = new List<QueueEntryItem>();
            var listed = UpNext.Select(u => u.Uid).ToHashSet();
            foreach (var item in page.Value!)
            {
                if (listed.Add(item.Uid))
                {
                    var entry = new QueueEntryItem(item, _s.L);
                    UpNext.Add(entry);
                    added.Add(entry);
                }
            }

            OnPropertyChanged(nameof(HasMore));
            await ResolveAsync(added);
        }
        finally
        {
            _loadingMore = false;
        }
    }

    [RelayCommand]
    private void JumpTo(QueueEntryItem? item)
    {
        if (item is not null)
        {
            _s.Send(new CoreCommand.JumpTo(item.Uid));
        }
    }

    [RelayCommand]
    private void Remove(QueueEntryItem? item)
    {
        if (item is not null)
        {
            _s.Send(new CoreCommand.RemoveFromQueue(item.Uid));
        }
    }

    [RelayCommand]
    private void PlayNext(QueueEntryItem? item)
    {
        if (item is not null && UpNext.IndexOf(item) > 0)
        {
            MoveTo(item, 0);
        }
    }

    /// <summary>Clear Queue asks first: playback stops and every song leaves the queue.</summary>
    [RelayCommand]
    private async Task Clear()
    {
        if (!IsEmpty && await _s.Platform.ConfirmAsync(_s.L.Get("Queue_ClearTitle"), _s.L.Get("Queue_ClearBody"), _s.L.Get("Queue_ClearConfirm"), _s.L.Get("Action_Cancel")))
        {
            _s.Send(new CoreCommand.ClearQueue());
        }
    }

    /// <summary>
    /// The person dropped <paramref name="item"/> at <paramref name="upNextIndex"/> in the up-next
    /// list (the list has already moved it). Converts that to the whole queue's playback order.
    /// </summary>
    public void MoveTo(QueueEntryItem item, int upNextIndex)
    {
        var to = (uint)Math.Clamp((int)Start + upNextIndex, 0, Math.Max(0, (int)_queue.Length - 1));
        _s.Send(new CoreCommand.MoveInQueue(item.Uid, to));
    }

    /// <summary>After a drag in the list: finds where the item landed and sends the move.</summary>
    public void CommitDrag(QueueEntryItem item)
    {
        var index = UpNext.IndexOf(item);
        if (index >= 0)
        {
            MoveTo(item, index);
        }
    }

    private QueueEntryItem Reuse(Dictionary<ulong, QueueEntryItem> known, QueueItem item) =>
        known.TryGetValue(item.Uid, out var existing) ? existing : new QueueEntryItem(item, _s.L);

    /// <summary>
    /// Updates the list in place so a reorder or a skip moves rows instead of rebuilding them.
    /// Entries paged in beyond the slice's window are dropped: this is another queue or another order,
    /// and scrolling pages them in again.
    /// </summary>
    private void Sync(List<QueueEntryItem> next)
    {
        for (var i = 0; i < next.Count; i++)
        {
            var at = UpNext.IndexOf(next[i]);
            if (at == i)
            {
                continue;
            }

            if (at > i)
            {
                UpNext.Move(at, i);
            }
            else
            {
                UpNext.Insert(i, next[i]);
            }
        }

        Cut(next.Count);
    }

    private void Cut(int count)
    {
        while (UpNext.Count > count)
        {
            UpNext.RemoveAt(UpNext.Count - 1);
        }
    }

    private async Task ResolveAsync(IReadOnlyList<QueueEntryItem> items)
    {
        var missing = items
            .Where(i => !i.Resolved)
            .Select(i => i.Ref)
            .OfType<TrackRef.Library>()
            .Select(r => r.Id)
            .Where(id => !_tracks.ContainsKey(id))
            .Distinct()
            .ToArray();
        if (missing.Length > 0)
        {
            var found = await _s.QueryAsync(core => missing.Select(id => (id, track: core.Track(id))).ToArray());
            if (found.IsOk)
            {
                foreach (var (id, track) in found.Value!)
                {
                    _tracks[id] = track;
                }
            }
        }

        foreach (var item in items.Where(i => !i.Resolved))
        {
            switch (item.Ref)
            {
                case TrackRef.Library l when _tracks.GetValueOrDefault(l.Id) is { } t:
                    item.Show(t.Title, t.Artist ?? _s.L.Get("Library_UnknownArtist"), t.DurationMs, t.ArtworkHash, null);
                    item.Song.Load(QueueEntryItem.SongRow(item.Ref, t, item.Link));
                    break;
                case TrackRef.Library:
                    item.Show(_s.L.Get("Library_MissingTrack"), null, null, null, null);
                    break;
                case TrackRef.File f:
                    item.Show(Path.GetFileNameWithoutExtension(f.Path), Path.GetDirectoryName(f.Path), null, null, null);
                    break;
                case TrackRef.Source s:
                    item.Show(s.Track.Title, s.Track.Artist, s.Track.DurationMs, null, s.Track.ArtworkUrl);
                    break;
            }
        }
    }
}
