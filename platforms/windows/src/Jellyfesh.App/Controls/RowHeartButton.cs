using System.ComponentModel;
using Jellyfesh.App.Shell;
using Jellyfesh.ViewModels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;

namespace Jellyfesh.App.Controls;

/// <summary>
/// A song row's heart (docs/ui.md v0.0.10, "Song rows"): on every song row all the time, the playing
/// one too, once the row knows whether its song is a favourite (TrackItem.ShowsHeart; until then
/// its 32 epx stay empty rather than show a guess). An outline until the song is a favourite, then
/// filled in accent-text. It does what the song menu's Add to Favourites and Remove from Favourites
/// do, in Jellyfesh's favourites; its name says which, naming the song, and its tooltip uses the
/// menu's words. Its row (Controls/SongRow) gives it the song, another one as the list recycles rows.
/// </summary>
public sealed partial class RowHeartButton : Button
{
    private readonly StrokeIcon _icon = new() { Data = Bind.Glyph("IconHeart") };
    private TrackItem? _item;

    /// <summary>What it looks like now: whether it shows, and whether it is filled.</summary>
    private (bool Shown, bool On)? _look;

    public RowHeartButton()
    {
        Style = (Style)Application.Current.Resources[TouchReach.HasTouch ? "JfHeartCircleStyle" : "JfRowHeartStyle"]; // a finger reaches past the shape
        Content = _icon;
        Click += OnClick;
        Update();
    }

    public TrackItem? Item
    {
        get => _item;
        set
        {
            if (ReferenceEquals(value, _item))
            {
                return;
            }

            if (_item is not null)
            {
                _item.PropertyChanged -= OnItemChanged;
            }

            _item = value;
            if (_item is not null)
            {
                _item.PropertyChanged += OnItemChanged;
            }

            Update();
        }
    }

    /// <summary>Narrator asks for the heart's name, which names the song, when it comes to it: no row has to have one ready.</summary>
    protected override AutomationPeer OnCreateAutomationPeer() => new Peer(this);

    private void OnItemChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName is nameof(TrackItem.IsFavorite) or nameof(TrackItem.ShowsHeart) or nameof(TrackItem.IsLoaded) or null or "")
        {
            Update();
        }
    }

    private void Update()
    {
        var look = (Shown: _item is { ShowsHeart: true }, On: _item?.IsFavorite == true);
        if (look == _look)
        {
            return; // most rows look like the one the list showed here before
        }

        _look = look;
        Opacity = look.Shown ? 1 : 0;
        IsHitTestVisible = look.Shown;
        IsTabStop = look.Shown;
        AutomationProperties.SetAccessibilityView(this, look.Shown ? AccessibilityView.Content : AccessibilityView.Raw);
        _icon.Filled = look.On;
        _icon.Foreground = (Brush)Application.Current.Resources[look.On ? "JfAccentText" : "JfInk70"];
        ToolTipService.SetToolTip(this, look.Shown ? _item!.HeartHint : null);
    }

    private void OnClick(object sender, RoutedEventArgs e)
    {
        if (_item is { ShowsHeart: true } item)
        {
            TrackActions.ToggleFavorite(AppHost.Services, item);
            Pop.Play(_icon, item.IsFavorite);
        }
    }

    private sealed partial class Peer(RowHeartButton owner) : ButtonAutomationPeer(owner)
    {
        protected override string GetNameCore() => owner._item?.HeartLabel ?? string.Empty;
    }
}
