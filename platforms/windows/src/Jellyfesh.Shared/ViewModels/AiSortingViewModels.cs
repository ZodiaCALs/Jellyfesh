using System.Collections.ObjectModel;
using System.Globalization;
using CommunityToolkit.Mvvm.ComponentModel;
using Jellyfesh.Core;
using Jellyfesh.Formatting;

namespace Jellyfesh.ViewModels;

/// <summary>
/// The words for AI Sorting's groups (docs/ui.md, "AI Sorting"; ADR-0030): a language by the
/// platform's name for its tag (Cantonese apart, Instrumental, Unknown Language), a singer by name
/// (Unknown Singer), a style or a mood by the app's word for its key, a plugin's own tag by its name.
/// </summary>
public static class GroupWords
{
    /// <summary>The group of songs whose source keeps them out of AI, for any grouping (ADR-0035).</summary>
    public const string NotSorted = "not-sorted";

    public static string Name(GroupBy by, SongGroup group, ILocalizer l) => group.Key == NotSorted ? l.Get("Sorting_NotSorted") : by switch
    {
        GroupBy.Language => Language(group, l),
        GroupBy.Singer => string.IsNullOrWhiteSpace(group.Key) ? l.Get("Sorting_UnknownSinger") : group.Name ?? group.Key,
        GroupBy.Style => Style(group, l),
        _ => Mood(group, l),
    };

    /// <summary>Why a group's songs were not sorted ("{name} doesn't allow its songs to be used with AI."); null for other groups.</summary>
    public static string? Reason(SongGroup group, ILocalizer l) =>
        group.Key == NotSorted ? l.Format("Sorting_NotSortedReason", group.Name ?? string.Empty) : null;

    /// <summary>Group By's choices.</summary>
    public static string Facet(GroupBy by, ILocalizer l) => by switch
    {
        GroupBy.Singer => l.Get("Sorting_BySinger"),
        GroupBy.Style => l.Get("Sorting_ByStyle"),
        GroupBy.Mood => l.Get("Sorting_ByMood"),
        _ => l.Get("Sorting_ByLanguage"),
    };

    private static string Language(SongGroup group, ILocalizer l)
    {
        switch (group.Key)
        {
            case "yue":
                return l.Get("Sorting_Cantonese");
            case "zxx":
                return l.Get("Sorting_Instrumental");
            case "und" or "":
                return l.Get("Sorting_UnknownLanguage");
        }

        try
        {
            var name = CultureInfo.GetCultureInfo(group.Key).DisplayName;
            return string.IsNullOrWhiteSpace(name) || name == group.Key ? group.Name ?? group.Key : name;
        }
        catch (CultureNotFoundException)
        {
            return group.Name ?? group.Key;
        }
    }

    private static string Style(SongGroup group, ILocalizer l) => group.Key switch
    {
        "pop" => l.Get("Style_Pop"),
        "rock" => l.Get("Style_Rock"),
        "metal" => l.Get("Style_Metal"),
        "hip-hop" => l.Get("Style_HipHop"),
        "rnb" => l.Get("Style_RnB"),
        "electronic" => l.Get("Style_Electronic"),
        "jazz" => l.Get("Style_Jazz"),
        "blues" => l.Get("Style_Blues"),
        "classical" => l.Get("Style_Classical"),
        "folk" => l.Get("Style_Folk"),
        "country" => l.Get("Style_Country"),
        "latin" => l.Get("Style_Latin"),
        "reggae" => l.Get("Style_Reggae"),
        "soundtrack" => l.Get("Style_Soundtrack"),
        "world" => l.Get("Style_World"),
        "easy-listening" => l.Get("Style_EasyListening"),
        "und" or "" => l.Get("Sorting_UnknownStyle"),
        var key when key.StartsWith("tag:", StringComparison.Ordinal) => group.Name ?? key["tag:".Length..],
        var key => group.Name ?? key,
    };

    private static string Mood(SongGroup group, ILocalizer l) => group.Key switch
    {
        "calm" => l.Get("Mood_Calm"),
        "upbeat" => l.Get("Mood_Upbeat"),
        "sad" => l.Get("Mood_Sad"),
        "romantic" => l.Get("Mood_Romantic"),
        "unclear" => l.Get("Mood_Unclear"),
        "zxx" => l.Get("Sorting_Instrumental"),
        "no-lyrics" => l.Get("Mood_NoLyrics"),
        var key => group.Name ?? key,
    };
}

/// <summary>A group in the Sort sheet: its worded name, "12 songs", and "Guessed" when the text model placed its songs.</summary>
public sealed record SortGroupItem(string Key, string Name, string CountText, bool Guessed);

/// <summary>
/// The Sort sheet, "Sort “{name}”" (docs/ui.md, "AI Sorting"; ADR-0030), for a Jellyfesh playlist
/// or a source playlist: Group By (Language, Singer, Style, Mood); the text model's download the
/// first time a grouping needs it ("Download the {Model} text model ({size}) to sort on this
/// device.", then "Downloading {Model}… 35%" and Cancel), after which the grouping starts; while the
/// plugin works, "Sorting… 42%" and Cancel; then the groups with their names and song counts, and
/// Sort Playlist (a Jellyfesh playlist) and Make a Playlist for Each Group ("{name} – {group}"). It
/// follows the core's AiSorting slice while it is open and only sends commands.
/// </summary>
public sealed partial class SortSheetViewModel : ObservableObject, IDisposable
{
    private readonly ShellServices _s;
    private bool _waitingForModel;

    [ObservableProperty]
    private GroupBy? _by;

    [ObservableProperty]
    private string _stepText = string.Empty;

    [ObservableProperty]
    private bool _showsDownload;

    [ObservableProperty]
    private bool _isDownloading;

    [ObservableProperty]
    private bool _isRunning;

    /// <summary>The download's or the grouping's progress, 0 to 100.</summary>
    [ObservableProperty]
    private double _percent;

    [ObservableProperty]
    private bool _hasFailed;

    [ObservableProperty]
    private bool _isDone;

    [ObservableProperty]
    private bool _canSortPlaylist;

    [ObservableProperty]
    private bool _canMakePlaylists;

    public SortSheetViewModel(ShellServices s, Collection collection, string name)
    {
        _s = s;
        Collection = collection;
        Name = name;
        Title = s.L.Format("Sorting_Title", name);
        _s.Hub.Changed += OnChanged;
        Update(_s.Hub.State.AiSorting);
    }

    /// <summary>A facet needs Jellyfesh Pro: the app opens the Pro sheet.</summary>
    public event Action? ProNeeded;

    public Collection Collection { get; }

    public string Name { get; }

    /// <summary>"Sort “Road Trip”".</summary>
    public string Title { get; }

    public IReadOnlyList<GroupBy> Facets { get; } = [GroupBy.Language, GroupBy.Singer, GroupBy.Style, GroupBy.Mood];

    public ObservableCollection<SortGroupItem> Groups { get; } = [];

    /// <summary>The groups as the sheet lists them: "Calm · 12 songs", "· Guessed" when the text model placed them.</summary>
    public ObservableCollection<string> GroupLines { get; } = [];

    /// <summary>Group By: groups by <paramref name="by"/>, or first asks for what it needs (Pro, the text model).</summary>
    public void Choose(GroupBy by)
    {
        By = by;
        _waitingForModel = false;
        switch (NeedOf(by))
        {
            case AiSortingNeed.Pro:
                ProNeeded?.Invoke();
                break;
            case AiSortingNeed.Model:
                _waitingForModel = true;
                Update(_s.Hub.State.AiSorting);
                break;
            case AiSortingNeed.Unavailable:
                Update(_s.Hub.State.AiSorting);
                break;
            default:
                _s.Send(new CoreCommand.GroupSongs(Collection, by));
                break;
        }
    }

    /// <summary>Download (the text model); the grouping starts once it is ready.</summary>
    public void Download()
    {
        if (By is { } by && NeedOf(by) is AiSortingNeed.Model model)
        {
            _waitingForModel = true;
            _s.Send(new CoreCommand.DownloadTextModel(model.Id));
        }
    }

    /// <summary>Cancel: the download, or the grouping.</summary>
    public void Cancel()
    {
        if (IsDownloading && By is { } by && NeedOf(by) is AiSortingNeed.Model model)
        {
            _waitingForModel = false;
            _s.Send(new CoreCommand.CancelTextModelDownload(model.Id));
        }
        else if (IsRunning)
        {
            _s.Send(new CoreCommand.CancelGrouping());
        }
    }

    public void TryAgain()
    {
        if (By is { } by)
        {
            Choose(by);
        }
    }

    /// <summary>Sort Playlist: a Jellyfesh playlist's songs in group order.</summary>
    public void SortPlaylist()
    {
        if (CanSortPlaylist && Collection is Collection.Playlist playlist)
        {
            _s.Send(new CoreCommand.SortPlaylistByGroups(playlist.Id));
        }
    }

    /// <summary>Make a Playlist for Each Group: "{name} – {group}" each, the playlist left as it was.</summary>
    public void MakePlaylists()
    {
        if (CanMakePlaylists && Groups.Count > 0)
        {
            _s.Send(new CoreCommand.MakeGroupPlaylists(Groups.Select(g => new GroupName(g.Key, _s.L.Format("Sorting_GroupPlaylist", Name, g.Name))).ToArray()));
        }
    }

    /// <summary>
    /// The sheet closed (Done, Esc or its close button): a grouping still running is cancelled, as
    /// on macOS; the verdicts already made are kept per song.
    /// </summary>
    public void Close()
    {
        if (IsRunning)
        {
            _s.Send(new CoreCommand.CancelGrouping());
        }

        Dispose();
    }

    public void Dispose() => _s.Hub.Changed -= OnChanged;

    private void OnChanged(SliceChange changes)
    {
        if (changes.HasFlag(SliceChange.AiSorting))
        {
            Update(_s.Hub.State.AiSorting);
        }
    }

    private AiSortingNeed NeedOf(GroupBy by) =>
        _s.Hub.State.AiSorting.Facets.FirstOrDefault(f => f.By == by)?.Need ?? new AiSortingNeed.Nothing();

    /// <summary>The sheet follows the slice: the model's download, then this sheet's grouping.</summary>
    internal void Update(AiSortingState state)
    {
        var l = _s.L;
        ShowsDownload = false;
        IsDownloading = false;
        IsRunning = false;
        HasFailed = false;
        IsDone = false;
        CanSortPlaylist = false;
        CanMakePlaylists = false;
        StepText = string.Empty;
        if (By is not { } by)
        {
            return;
        }

        switch (NeedOf(by))
        {
            case AiSortingNeed.Model model:
                var status = state.Models.FirstOrDefault(m => m.Id == model.Id)?.State;
                if (status is TextModelStatus.Downloading downloading)
                {
                    IsDownloading = true;
                    Percent = Math.Round(Math.Clamp(downloading.Fraction, 0, 1) * 100);
                    StepText = l.Format("Sorting_Downloading", model.Name, (int)Percent);
                }
                else
                {
                    ShowsDownload = true;
                    StepText = status is TextModelStatus.Failed failed ? failed.Message : l.Format("Sorting_NeedsModel", model.Name, Sizes.Bytes(model.Bytes, l));
                }

                return;
            case AiSortingNeed.Unavailable unavailable:
                HasFailed = true;
                StepText = unavailable.Reason;
                return;
            case AiSortingNeed.Nothing when _waitingForModel:
                // The model just became ready: the grouping starts.
                _waitingForModel = false;
                _s.Send(new CoreCommand.GroupSongs(Collection, by));
                break;
        }

        Groups.Clear();
        GroupLines.Clear();
        if (state.Grouping is not { } grouping || grouping.Collection != Collection || grouping.By != by)
        {
            return;
        }

        foreach (var group in grouping.Groups)
        {
            var item = new SortGroupItem(group.Key, GroupWords.Name(by, group, l), l.Plural("Count_Songs", group.Songs.Count), group.Songs.Any(s => s.Basis == GroupBasis.Model));
            Groups.Add(item);
            GroupLines.Add(l.Format(item.Guessed ? "Sorting_GroupLineGuessed" : "Sorting_GroupLine", item.Name, item.CountText));
            if (GroupWords.Reason(group, l) is { } reason)
            {
                GroupLines.Add(reason);
            }
        }

        switch (grouping.State)
        {
            case GroupingState.Running running:
                IsRunning = true;
                Percent = Math.Round(Math.Clamp(running.Progress, 0, 1) * 100);
                StepText = l.Format("Sorting_Running", (int)Percent);
                break;
            case GroupingState.Failed failed:
                HasFailed = true;
                StepText = l.Format("Sorting_Failed", failed.Message);
                break;
            case GroupingState.Done:
                IsDone = true;
                CanSortPlaylist = grouping.CanSortPlaylist && Collection is Collection.Playlist;
                CanMakePlaylists = grouping.CanMakePlaylists;
                break;
        }
    }
}
