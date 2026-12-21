using CommunityToolkit.Mvvm.ComponentModel;
using Jellyfesh.Core;

namespace Jellyfesh.ViewModels;

/// <summary>
/// A page's state. Pages subscribe to the hub while shown (<see cref="Activate"/>) and reload when
/// the library revision moves, so a page that is not on screen costs nothing. A page with a
/// <see cref="RefreshTarget"/> has a Refresh (ADR-0044): the title bar's button, Ctrl+R and F5.
/// </summary>
public abstract partial class PageViewModel : ObservableObject
{
    private readonly SemaphoreSlim _loading = new(1, 1);
    private ulong _revision;
    private bool _active;
    private ulong _refreshRequest;

    [ObservableProperty]
    private bool _isLoading;

    [ObservableProperty]
    private bool _isNotAvailable;

    [ObservableProperty]
    private bool _isEmpty;

    /// <summary>The page's Refresh runs: its button turns until the core says it ended.</summary>
    [ObservableProperty]
    private bool _isRefreshing;

    protected PageViewModel(ShellServices services) => S = services;

    protected ShellServices S { get; }

    /// <summary>The page became visible: load (again if the library changed while hidden).</summary>
    public void Activate()
    {
        if (_active)
        {
            return;
        }

        _active = true;
        S.Hub.Changed += OnChanged;
        S.Hub.Notification += Notified;
        var revision = S.Hub.State.LibraryRevision;
        if (!Loaded || revision != _revision)
        {
            _revision = revision;
            _ = LoadAsync();
        }
        else
        {
            OnActivated();
        }
    }

    /// <summary>Shown again with nothing to reload: a page catches up on what it missed while hidden.</summary>
    protected virtual void OnActivated()
    {
    }

    public void Deactivate()
    {
        if (!_active)
        {
            return;
        }

        _active = false;
        S.Hub.Changed -= OnChanged;
        S.Hub.Notification -= Notified;

        // Hidden, the page no longer hears when its Refresh ends; shown again, it can refresh again.
        _refreshRequest = 0;
        IsRefreshing = false;
    }

    // ---- Refresh (v0.1.1, ADR-0044) ----

    /// <summary>What the page's Refresh asks the core to reload; null for a page without one.</summary>
    protected virtual RefreshPage? RefreshTarget => null;

    /// <summary>
    /// Whether the page reads its lists again when its Refresh goes out (the library's pages); pages
    /// whose fresh answers come to the Refresh's id (a source's page, Discover, Search) say no.
    /// </summary>
    protected virtual bool RefreshReadsAgain => true;

    /// <summary>The page has a Refresh: the title bar shows its button, and Ctrl+R and F5 run it.</summary>
    public bool CanRefresh => RefreshTarget is not null;

    /// <summary>A page whose Refresh can change (Search, with its words) says so.</summary>
    protected void RefreshTargetChanged() => OnPropertyChanged(nameof(CanRefresh));

    /// <summary>
    /// The page's Refresh: the core reloads it from the library and the sources, past its caches (its
    /// usual events answer), and the page reads its lists again. It runs until the core says it ended;
    /// a part that could not be reloaded says why, and the page keeps what it showed.
    /// </summary>
    public void Refresh()
    {
        if (IsRefreshing || RefreshTarget is not { } target)
        {
            return;
        }

        var id = S.SendHandled(new CoreCommand.Refresh(target));
        if (id == 0)
        {
            return;
        }

        _refreshRequest = id;
        IsRefreshing = true;
        OnRefreshSent(id);
        if (RefreshReadsAgain)
        {
            _ = LoadAsync();
        }
    }

    /// <summary>The page's Refresh went out as <paramref name="request"/>: a page that takes its answers by that id notes it.</summary>
    protected virtual void OnRefreshSent(ulong request)
    {
    }

    private void Notified(CoreEvent e)
    {
        switch (e)
        {
            case CoreEvent.Refreshed r when r.Request == _refreshRequest && _refreshRequest != 0:
                RefreshEnded(r.Message);
                break;
            case CoreEvent.CommandFailed f when f.Id == _refreshRequest && _refreshRequest != 0:
                RefreshEnded(f.Message);
                break;
        }

        OnNotification(e);
    }

    private void RefreshEnded(string? problem)
    {
        _refreshRequest = 0;
        IsRefreshing = false;
        if (!string.IsNullOrEmpty(problem))
        {
            S.Notifications.Warning(S.L.Get("Error_Query"), problem);
        }
    }

    protected bool Loaded { get; private set; }

    /// <summary>The page has loaded its content at least once (the smoke test times it).</summary>
    public bool HasLoaded => Loaded;

    /// <summary>
    /// Loads the page's data; called on activation and after library changes. One load runs at a
    /// time: a load asked for while another runs waits for it, so two never fill the page's lists
    /// at once (without a UI thread, as in tests, their continuations could interleave).
    /// </summary>
    public async Task LoadAsync()
    {
        await _loading.WaitAsync();
        IsLoading = true;
        try
        {
            await LoadCoreAsync();
            Loaded = true;
        }
        finally
        {
            IsLoading = false;
            _loading.Release();
        }
    }

    protected abstract Task LoadCoreAsync();

    /// <summary>Records the outcome of a query in the page's flags; true when there is a value.</summary>
    protected bool Accept<T>(QueryResult<T> result)
    {
        IsNotAvailable = result.IsNotAvailable;
        return result.IsOk;
    }

    protected virtual void OnSlices(SliceChange changes, CoreSnapshot state)
    {
    }

    /// <summary>A core notification (search results, sign-in steps, failures) while the page is shown.</summary>
    protected virtual void OnNotification(CoreEvent e)
    {
    }

    private void OnChanged(SliceChange changes)
    {
        var state = S.Hub.State;
        OnSlices(changes, state);
        if (changes.HasFlag(SliceChange.Library) && state.LibraryRevision != _revision)
        {
            _revision = state.LibraryRevision;
            _ = LoadAsync();
        }
    }
}
