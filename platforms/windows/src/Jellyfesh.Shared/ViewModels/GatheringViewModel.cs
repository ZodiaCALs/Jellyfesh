using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Jellyfesh.Core;
using Jellyfesh.Formatting;

namespace Jellyfesh.ViewModels;

/// <summary>
/// A Shuffle gathering a source's whole list (v0.1.1, ADR-0044): while more pages are to come, the
/// window's notice says how far it got ("Loading Songs… 400 of 1,200") with Cancel; when the list had
/// more songs than a Shuffle takes, "Shuffling the first 5,000 songs.".
/// </summary>
public sealed partial class GatheringViewModel(ShellServices s) : ObservableObject
{
    private ulong _request;

    /// <summary>The notice shows: a gathering is under way.</summary>
    [ObservableProperty]
    private bool _isShown;

    /// <summary>"Loading Songs… {loaded}", or "… {loaded} of {total}" when the source says how many.</summary>
    [ObservableProperty]
    private string _text = string.Empty;

    /// <summary>The core's updates of the gathering.</summary>
    public void OnNotification(CoreEvent e)
    {
        if (e is CoreEvent.CollectionLoading { Update: var update })
        {
            Apply(update);
        }
    }

    public void Apply(CollectionLoadingUpdate update)
    {
        if (!update.Done)
        {
            _request = update.Request;
            Text = Describe(update, s.L);
            IsShown = true;
            return;
        }

        // A later gathering's notice stays when an earlier one's end comes after it.
        if (update.Request == _request)
        {
            _request = 0;
            IsShown = false;
        }

        if (update.Capped)
        {
            s.Notifications.Info(s.L.Get("Menu_Shuffle"), s.L.Format("Gather_Capped", update.Limit.ToString("N0", s.L.Culture)));
        }
    }

    /// <summary>Cancel: the queue stays as it was.</summary>
    [RelayCommand]
    private void Cancel()
    {
        if (_request == 0)
        {
            return;
        }

        s.Send(new CoreCommand.CancelCollectionLoading(_request));
        _request = 0;
        IsShown = false;
    }

    /// <summary>What the notice says for <paramref name="update"/>: the total counts up to the limit a Shuffle takes.</summary>
    public static string Describe(CollectionLoadingUpdate update, ILocalizer l)
    {
        var loaded = update.Loaded.ToString("N0", l.Culture);
        return update.Total is { } total && total >= update.Loaded
            ? l.Format("Gather_LoadingOf", loaded, Math.Min(total, update.Limit).ToString("N0", l.Culture))
            : l.Format("Gather_Loading", loaded);
    }
}
