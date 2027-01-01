using System.ComponentModel;
using Jellyfesh.App.Shell;
using Jellyfesh.ViewModels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace Jellyfesh.App.Controls;

/// <summary>The parts of a song row that change with its width (SongRow.Part).</summary>
public enum SongRowPart
{
    None,

    /// <summary>The artist's name under the title: opens the artist's page.</summary>
    ArtistLink,

    /// <summary>" · Album" after the artist, while the album has no column of its own; a NameLink here opens the album.</summary>
    AlbumInline,

    /// <summary>The album's own column (from 720 epx); a NameLink here opens the album.</summary>
    AlbumColumn,

    /// <summary>The length (not in the phones' layout).</summary>
    Length,
}

/// <summary>
/// A song row's grid (Styles/Templates.xaml; docs/ui.md v0.0.10, "Song rows"): it shows the columns
/// SongRowColumns gives for its width and the layout, the album in a column of its own from 720
/// epx (the title 1.4 parts, the album 1; columns 1 and 2) and after the artist when narrower, no
/// length and plain names in the phones' layout. Its names open their pages as Go to Album and Go
/// to Artist do (Shell.SongPlaces). Its parts carry SongRow.Part.
/// </summary>
public sealed partial class SongRow : Grid
{
    public static readonly DependencyProperty ShowsAlbumProperty =
        DependencyProperty.Register(nameof(ShowsAlbum), typeof(bool), typeof(SongRow), new PropertyMetadata(false, (d, _) => ((SongRow)d).Update(force: false)));

    public static readonly DependencyProperty PartProperty =
        DependencyProperty.RegisterAttached("Part", typeof(SongRowPart), typeof(SongRow), new PropertyMetadata(SongRowPart.None));

    private const int TitleColumn = 1;
    private const int AlbumColumnIndex = 2;

    private List<(FrameworkElement Element, SongRowPart Part)>? _parts;
    private SongRowColumns? _shown;
    private bool _watching;

    public SongRow()
    {
        SizeChanged += (_, _) => Update(force: false);
        Loaded += (_, _) =>
        {
            if (!_watching)
            {
                AppHost.Metrics.PropertyChanged += OnMetricsChanged;
                _watching = true;
            }

            Update(force: true);
        };
        Unloaded += (_, _) =>
        {
            if (_watching && !IsLoaded)
            {
                AppHost.Metrics.PropertyChanged -= OnMetricsChanged;
                _watching = false;
            }
        };
    }

    /// <summary>The row's song has an album to show (TrackItem.AlbumShown: not on the album's own page).</summary>
    public bool ShowsAlbum
    {
        get => (bool)GetValue(ShowsAlbumProperty);
        set => SetValue(ShowsAlbumProperty, value);
    }

    public static SongRowPart GetPart(DependencyObject element) => (SongRowPart)element.GetValue(PartProperty);

    public static void SetPart(DependencyObject element, SongRowPart value) => element.SetValue(PartProperty, value);

    private void OnMetricsChanged(object? sender, PropertyChangedEventArgs e) => Update(force: false);

    private void Update(bool force)
    {
        var width = ActualWidth - Padding.Left - Padding.Right;
        if (width <= 0)
        {
            return;
        }

        var columns = SongRowColumns.For(width, ShowsAlbum, phone: AppHost.Metrics.Layout.Phone);
        if (!force && columns == _shown)
        {
            return;
        }

        _shown = columns;
        if (ColumnDefinitions.Count > AlbumColumnIndex)
        {
            ColumnDefinitions[TitleColumn].Width = new GridLength(columns.AlbumColumn ? SongRowColumns.TitleShare : 1, GridUnitType.Star);
            ColumnDefinitions[AlbumColumnIndex].Width = columns.AlbumColumn ? new GridLength(SongRowColumns.AlbumShare, GridUnitType.Star) : new GridLength(0);
        }

        foreach (var (element, part) in Parts())
        {
            element.Visibility = part switch
            {
                SongRowPart.AlbumColumn => Shown(columns.AlbumColumn),
                SongRowPart.AlbumInline => Shown(columns.AlbumInline),
                SongRowPart.Length => Shown(columns.Length),
                _ => element.Visibility,
            };
            if (element is NameLink link)
            {
                link.LinksShown = columns.Links;
            }
        }
    }

    private static Visibility Shown(bool shown) => shown ? Visibility.Visible : Visibility.Collapsed;

    /// <summary>The marked parts, found once in the template's panels; names get their pages here.</summary>
    private List<(FrameworkElement Element, SongRowPart Part)> Parts()
    {
        if (_parts is not null)
        {
            return _parts;
        }

        _parts = [];
        Collect(this, _parts);
        foreach (var (element, part) in _parts)
        {
            if (element is NameLink link)
            {
                link.Click += part == SongRowPart.ArtistLink ? OnArtistClick : OnAlbumClick;
            }
        }

        return _parts;
    }

    private static void Collect(Panel panel, List<(FrameworkElement Element, SongRowPart Part)> into)
    {
        foreach (var child in panel.Children)
        {
            if (child is FrameworkElement element && GetPart(element) is var part and not SongRowPart.None)
            {
                into.Add((element, part));
            }

            switch (child)
            {
                case Panel inner:
                    Collect(inner, into);
                    break;
                case Border { Child: Panel inner }:
                    Collect(inner, into);
                    break;
            }
        }
    }

    private void OnArtistClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is TrackItem item)
        {
            Lists.FocusRowOf(this); // going back focuses this row (PRI-06)
            SongPlaces.GoToArtist(AppHost.Services, item);
        }
    }

    private void OnAlbumClick(object sender, RoutedEventArgs e)
    {
        if (DataContext is TrackItem item)
        {
            Lists.FocusRowOf(this);
            SongPlaces.GoToAlbum(AppHost.Services, item);
        }
    }
}
