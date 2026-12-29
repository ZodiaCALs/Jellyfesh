using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Jellyfesh.Core;
using Jellyfesh.Formatting;

namespace Jellyfesh.ViewModels;

/// <summary>
/// A source's whole list on its way (ADR-0044, ADR-0053; docs/busy-sources.md): while more pages are to
/// come, the window's notice says how far it got ("Loading Songs… 400 of 1,200") with Cancel, and under it
/// what a list waits for whose service is busy or can't be reached. A list that ended early says how many of
/// its songs are in the queue and why, with Load the Rest. When it had more songs than a Shuffle takes,
/// "Shuffling the first 5,000 songs.". The waits and the counting are the core's.
/// </summary>
public sealed partial class GatheringViewModel(ShellServices s) : ObservableObject
{
    private CollectionLoadingUpdate? _update;

    /// <summary>The notice shows.</summary>
    [ObservableProperty]
    private bool _isShown;

    /// <summary>More is to come: a ring, and Cancel. Otherwise the list ended early: Load the Rest, and a button that closes.</summary>
    [ObservableProperty]
    private bool _isLoading;

    /// <summary>"Loading Songs… {loaded} of {total}", or "{loaded} of {total} songs are in the queue."</summary>
    [ObservableProperty]
    private string _text = string.Empty;

    /// <summary>What it waits for, or why it ended early; none hides the line.</summary>
    [ObservableProperty]
    private string _detail = string.Empty;

    /// <summary>What a screen reader hears when it changes: the words, not every count.</summary>
    [ObservableProperty]
    private string _spoken = string.Empty;

    /// <summary>The core's updates of a list.</summary>
    public void OnNotification(CoreEvent e)
    {
        if (e is CoreEvent.CollectionLoading { Update: var update })
        {
            Apply(update);
        }
    }

    public void Apply(CollectionLoadingUpdate update)
    {
        if (!update.Done || update.Notice is not null)
        {
            Show(update);
            return;
        }

        // A later list's notice stays when an earlier one's end comes after it.
        if (update.Request == _update?.Request)
        {
            Close();
        }

        if (update.Capped)
        {
            s.Notifications.Info(s.L.Get("Menu_Shuffle"), s.L.Format("Gather_Capped", update.Limit.ToString("N0", s.L.Culture)));
        }
    }

    /// <summary>Cancel: the songs that came stay, for a Shuffle that has begun none the queue as it was.</summary>
    [RelayCommand]
    private void Cancel()
    {
        if (_update is { Done: false } update)
        {
            s.Send(new CoreCommand.CancelCollectionLoading(update.Request));
            Close();
        }
    }

    /// <summary>Load the Rest: the core goes on with the list and says so at once, for the same request.</summary>
    [RelayCommand]
    private void LoadRest()
    {
        if (_update is { Done: true } update)
        {
            Show(update with { Done = false, Notice = null });
            s.SendHandled(new CoreCommand.Refresh(new RefreshPage.Songs()));
        }
    }

    /// <summary>The notice of a list that ended early goes, by its button or by itself: the core asks for the rest with the next song.</summary>
    [RelayCommand]
    private void Close()
    {
        _update = null;
        IsShown = false;
    }

    private void Show(CollectionLoadingUpdate update)
    {
        _update = update;
        IsLoading = !update.Done;
        var why = Why(update, s.L);
        var counts = Describe(update, s.L);

        // While nothing came yet, what it waits for is all there is to say.
        (Text, Detail) = why.Length > 0 && update is { Loaded: 0, Done: false } ? (why, string.Empty) : (counts, why);
        Spoken = update.Done ? $"{Text} {Detail}" : why.Length > 0 ? why : s.L.Format("Gather_Loading", string.Empty).Trim();
        IsShown = true;
    }

    /// <summary>The first line for <paramref name="update"/>: the total counts up to the limit it takes.</summary>
    public static string Describe(CollectionLoadingUpdate update, ILocalizer l)
    {
        var loaded = update.Loaded.ToString("N0", l.Culture);
        var total = update.Total is { } all && all >= update.Loaded ? Math.Min(all, update.Limit).ToString("N0", l.Culture) : null;
        return (update.Done, total) switch
        {
            (false, null) => l.Format("Gather_Loading", loaded),
            (false, _) => l.Format("Gather_LoadingOf", loaded, total),
            (true, null) => update.Loaded == 1 ? l.Get("Gather_InQueueOne") : l.Format("Gather_InQueue", loaded),
            (true, _) => l.Format("Gather_InQueueOf", loaded, total),
        };
    }

    /// <summary>The second line: what a list waits for, that the rest comes with the next song, or what went wrong in the source's words.</summary>
    public static string Why(CollectionLoadingUpdate update, ILocalizer l) => update.Notice switch
    {
        ListNotice.Failed failed => $"{failed.Service}: {failed.Error}",
        ListNotice.Busy or ListNotice.Unreachable when update.Done => l.Get("Gather_RestLater"),
        ListNotice.Busy busy => l.Format("Gather_Busy", busy.Service),
        ListNotice.Unreachable away => l.Format("Gather_Unreachable", away.Service),
        _ => string.Empty,
    };
}
