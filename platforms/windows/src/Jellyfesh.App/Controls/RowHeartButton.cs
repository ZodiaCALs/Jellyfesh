using System.ComponentModel;
using Jellyfesh.App.Shell;
using Jellyfesh.ViewModels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;

namespace Jellyfesh.App.Controls;

/// <summary>
/// A song row's heart (docs/ui.md v0.0.10, "Song rows"): on every song row all the time, the playing
/// one too, once the row knows whether its song is a favourite (TrackItem.ShowsHeart; until then
/// its 32 epx stay empty rather than show a guess). An outline until the song is a favourite, then
/// filled in accent-text. It does what the song menu's Add to Favourites and Remove from Favourites
/// do, in Jellyfesh's favourites; its name says which, naming the song, and its tooltip uses the
/// menu's words. It reads its row from its data context, which lists change as they recycle rows.
/// </summary>
public sealed partial class RowHeartButton : Button
{
    private readonly StrokeIcon _icon = new() { Data = Bind.Glyph("IconHeart"), Size = 18 };
    private TrackItem? _item;

    public RowHeartButton()
    {
        Style = (Style)Application.Current.Resources["JfIconButtonStyle"];
        Width = SongRowColumns.HeartWidth;
        Height = SongRowColumns.HeartWidth;
        VerticalAlignment = VerticalAlignment.Center;
        Content = _icon;
        DataContextChanged += (_, _) => Watch(DataContext as TrackItem);
        Unloaded += (_, _) => Watch(null);
        Loaded += (_, _) => Watch(DataContext as TrackItem);
        Click += OnClick;
        Update();
    }

    private void Watch(TrackItem? item)
    {
        if (ReferenceEquals(item, _item))
        {
            return;
        }

        if (_item is not null)
        {
            _item.PropertyChanged -= OnItemChanged;
        }

        _item = item;
        if (_item is not null)
        {
            _item.PropertyChanged += OnItemChanged;
        }

        Update();
    }

    private void OnItemChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName is nameof(TrackItem.IsFavorite) or nameof(TrackItem.ShowsHeart) or nameof(TrackItem.HeartLabel) or nameof(TrackItem.IsLoaded) or null or "")
        {
            Update();
        }
    }

    private void Update()
    {
        var shown = _item is { ShowsHeart: true };
        Opacity = shown ? 1 : 0;
        IsHitTestVisible = shown;
        IsTabStop = shown;
        AutomationProperties.SetAccessibilityView(this, shown ? Microsoft.UI.Xaml.Automation.Peers.AccessibilityView.Content : Microsoft.UI.Xaml.Automation.Peers.AccessibilityView.Raw);
        var on = _item?.IsFavorite == true;
        _icon.Filled = on;
        _icon.Foreground = (Brush)Application.Current.Resources[on ? "JfAccentText" : "JfInk70"];
        AutomationProperties.SetName(this, _item?.HeartLabel ?? string.Empty);
        ToolTipService.SetToolTip(this, shown ? _item!.HeartHint : null);
    }

    private void OnClick(object sender, RoutedEventArgs e)
    {
        if (_item is { ShowsHeart: true } item)
        {
            TrackActions.ToggleFavorite(AppHost.Services, item);
        }
    }
}
