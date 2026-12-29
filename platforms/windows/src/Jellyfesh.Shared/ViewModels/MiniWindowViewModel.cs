using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Jellyfesh.Core;

namespace Jellyfesh.ViewModels;

/// <summary>
/// The mini player's window (ADR-0049): how large and of what shape it is (the core's
/// <see cref="Core.MiniWindow"/>, or while its edge is dragged the size asked for), what its lines say, and
/// its own menu, whose choices are Settings › Appearance › Mini Player's. Where it stands, and when it
/// hides, is the window's (Drawing.MiniDesktop, Drawing.EdgeHiding).
/// </summary>
public sealed partial class MiniWindowViewModel : ObservableObject
{
    private readonly ShellServices _s;
    private readonly ProViewModel _pro;
    private readonly PlayerViewModel _player;
    private MiniWindow? _dragged;
    private bool _dragging;

    internal MiniWindowViewModel(ShellServices services, ProViewModel pro, PlayerViewModel player)
    {
        _s = services;
        _pro = pro;
        _player = player;
        player.PropertyChanged += (_, e) =>
        {
            if (e.PropertyName is nameof(PlayerViewModel.Title) or nameof(PlayerViewModel.Artist) or nameof(PlayerViewModel.IsRemote) or nameof(PlayerViewModel.RemoteDeviceText))
            {
                LinesChanged();
            }
        };
    }

    /// <summary>The window as it is drawn now.</summary>
    public MiniWindow Window => _dragged ?? _s.Hub.State.Look.MiniWindow ?? MiniWindow.Default;

    private MiniPlayerSettings Settings => _s.Hub.State.Settings.MiniPlayer ?? MiniPlayerSettings.Default;

    public MiniPlayerLayout Layout => Settings.Layout;

    public MiniPlayerShape Shape => Settings.Shape;

    public MiniPlayerSize Size => Settings.Size;

    public bool KeepOnTop => Settings.KeepOnTop;

    public bool ShowLyricsLine => Settings.ShowLyricsLine;

    /// <summary>Hide at the Screen's Edge: on with the setting and Pro; without Pro it shows off, with the Pro badge.</summary>
    public bool HideAtEdge => Settings.HideAtEdge && _pro.IsActive;

    public bool HideAtEdgeNeedsPro => !_pro.IsActive;

    /// <summary>The first line: the title, with the artist on the same one where there is room for one only.</summary>
    public string FirstLine => Window.Lines == MiniWindowLines.One && SecondLine.Length > 0 ? $"{_player.Title} · {SecondLine}" : _player.Title;

    /// <summary>The artist, or where a remote session plays.</summary>
    public string SecondLine => _player.IsRemote ? _player.RemoteDeviceText ?? string.Empty : _player.Artist;

    /// <summary>The song's names in one, for screen readers.</summary>
    public string Song => SecondLine.Length > 0 ? $"{_player.Title}, {SecondLine}" : _player.Title;

    /// <summary>The core's window changed, or the settings of its menu.</summary>
    internal void Follow(SliceChange changes)
    {
        if ((changes & (SliceChange.Look | SliceChange.Settings | SliceChange.Pro)) == 0)
        {
            return;
        }

        if (!_dragging && (changes & SliceChange.Look) != 0)
        {
            _dragged = null; // the core's window has the size that was dragged
        }

        OnPropertyChanged(nameof(Window));
        OnPropertyChanged(nameof(Layout));
        OnPropertyChanged(nameof(Shape));
        OnPropertyChanged(nameof(Size));
        OnPropertyChanged(nameof(KeepOnTop));
        OnPropertyChanged(nameof(ShowLyricsLine));
        OnPropertyChanged(nameof(HideAtEdge));
        OnPropertyChanged(nameof(HideAtEdgeNeedsPro));
        LinesChanged();
    }

    private void LinesChanged()
    {
        OnPropertyChanged(nameof(FirstLine));
        OnPropertyChanged(nameof(SecondLine));
        OnPropertyChanged(nameof(Song));
    }

    // ---- its size, dragged ----

    /// <summary>The window's edge is dragged: it shows at the nearest size its layout can have, with every part of it.</summary>
    public MiniWindow Drag(double width, double height)
    {
        _dragging = true;
        _dragged = _s.Core.MiniWindowSized(Window, (float)width, (float)height);
        OnPropertyChanged(nameof(Window));
        LinesChanged();
        return _dragged;
    }

    /// <summary>
    /// The person let go: the size is kept as Custom. The window keeps what it shows until the core's comes, or it
    /// would have its old size again for a moment.
    /// </summary>
    public void EndDrag()
    {
        _dragging = false;
        if (_dragged is { } window && !Change(m => m with { Size = MiniPlayerSize.Custom, Width = (uint)Math.Round(window.Width), Height = (uint)Math.Round(window.Height) }))
        {
            _dragged = null; // back at the size it had: nothing comes
            OnPropertyChanged(nameof(Window));
        }
    }

    // ---- its menu, and Settings › Appearance › Mini Player ----

    [RelayCommand]
    private void ChooseLayout(MiniPlayerLayout layout) => Change(m => m with { Layout = layout });

    [RelayCommand]
    private void ChooseShape(MiniPlayerShape shape) => Change(m => m with { Shape = shape });

    [RelayCommand]
    private void ChooseSize(MiniPlayerSize size) => Change(m => m with { Size = size });

    [RelayCommand]
    private void ToggleKeepOnTop() => Change(m => m with { KeepOnTop = !m.KeepOnTop });

    [RelayCommand]
    private void ToggleLyricsLine() => Change(m => m with { ShowLyricsLine = !m.ShowLyricsLine });

    /// <summary>Hide at the Screen's Edge; without Pro the Pro sheet, after which it is on.</summary>
    public void SetHideAtEdge(bool hide)
    {
        if (_pro.IsActive)
        {
            Change(m => m with { HideAtEdge = hide });
        }
        else if (hide)
        {
            _pro.Require(() => Change(m => m with { HideAtEdge = true }));
        }
    }

    /// <summary>Changes the settings; false when they are so already.</summary>
    private bool Change(Func<MiniPlayerSettings, MiniPlayerSettings> edit)
    {
        var settings = _s.Hub.State.Settings;
        var wanted = edit(settings.MiniPlayer ?? MiniPlayerSettings.Default);
        if (wanted == settings.MiniPlayer)
        {
            return false;
        }

        _s.Send(new CoreCommand.SetSettings(settings with { MiniPlayer = wanted }));
        return true;
    }
}
