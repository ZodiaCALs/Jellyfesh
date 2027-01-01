using System.ComponentModel;
using Jellyfesh.App.Shell;
using Jellyfesh.Drawing;
using Jellyfesh.ViewModels;
using Microsoft.UI.Input;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Windows.Foundation;
using Windows.UI.Text;

namespace Jellyfesh.App.Controls;

/// <summary>
/// A song's row (Styles/Templates.xaml; docs/ui.md v0.0.10, "Song rows"): the artwork, or the number in an album
/// (<see cref="IsNumbered"/>), the title over the artist, the album, then the heart (32), the length (48, end-aligned) and
/// More, 4 apart, so they line up down the list. SongRowColumns says what shows at its width: the album in a column of its
/// own from 720 epx (the title 1.4 parts, the album 1) and after the artist when narrower, no length and plain names in
/// the phones' layout. The artist and the album open their pages as Go to Album and Go to Artist do (Shell.SongPlaces):
/// underlined while the mouse is over them, no Tab stops (the song menu has both), and not on touch screens, where a
/// tap is the row's. While the row is pointed at or has keyboard focus its play button shows over the artwork or in the
/// number's place, and More at its end.
/// </summary>
/// <remarks>
/// A list of thousands is scrolled past at a few rows a frame, so a row is this one panel, which puts its few texts where
/// they go: no grids and stacks in one another, nothing bound part by part, and what shows only under the pointer, on a few
/// rows, or on the one that plays is made when it first does (docs/windows.md, "Long lists").
/// </remarks>
public sealed partial class SongRow : Grid
{
    public static readonly DependencyProperty ItemProperty =
        DependencyProperty.Register(nameof(Item), typeof(TrackItem), typeof(SongRow), new PropertyMetadata(null, (d, e) => ((SongRow)d).Follow((TrackItem?)e.OldValue, (TrackItem?)e.NewValue)));

    public static readonly DependencyProperty IsNumberedProperty =
        DependencyProperty.Register(nameof(IsNumbered), typeof(bool), typeof(SongRow), new PropertyMetadata(false));

    /// <summary>Between the row's columns, and the widths of the first one: an artwork's, a number's.</summary>
    private const double Gap = 12;
    private const double CoverSide = 40;
    private const double NumberWidth = 32;
    private const double MoreWidth = 28;

    private readonly Words _title = new("JfListTitleText");
    private readonly Words _artist = new("JfListSecondaryText");
    private readonly Words _length = new("JfRowTimeText");
    private readonly RowHeartButton _heart = new();
    private readonly RowHover _row;

    /// <summary>The first column: the artwork in its frame, or the number.</summary>
    private (Border Frame, Image Picture)? _cover;
    private Words? _number;

    // What only some rows have.
    private Words? _dot;
    private Words? _album;
    private Words? _note;
    private Words? _origin;
    private StrokeIcon? _downloaded;

    // What shows under the pointer, and on the row of the song that plays.
    private RowPlayGlyph? _play;
    private StrokeIcon? _playIcon;
    private RowMoreButton? _more;
    private LevelGlyph? _level;

    /// <summary>What holds the level glyph: itself in the number's place, the shade over an artwork.</summary>
    private FrameworkElement? _levelPlace;

    private SongRowColumns _columns;
    private double _tail;

    /// <summary>What only some songs say, from the left: why it cannot play, where it is from, that it is downloaded.</summary>
    private readonly List<FrameworkElement> _facts = [];
    private bool _current;
    private bool _dimmed;
    private bool _watching;
    private string? _name;
    private string? _picture;
    private Rect _artistAt;
    private Rect _albumAt;
    private Words? _over;
    private Words? _pressed;

    public SongRow()
    {
        Background = Clear;
        foreach (var part in new UIElement[] { _title.Block, _artist.Block, _length.Block, _heart })
        {
            Children.Add(part);
        }

        _length.Block.TextAlignment = TextAlignment.Right;
        _row = new RowHover(this, ShowPointed);
        Loaded += (_, _) => Watch(true);
        Unloaded += (_, _) => Watch(IsLoaded);
        PointerMoved += (_, e) => PointAt(NameAt(e));
        PointerExited += (_, _) => PointAt(null);
        PointerPressed += OnPressed;
        PointerReleased += OnReleased;
        PointerCaptureLost += (_, _) => _pressed = null;
    }

    public TrackItem? Item
    {
        get => (TrackItem?)GetValue(ItemProperty);
        set => SetValue(ItemProperty, value);
    }

    /// <summary>An album's track: its number instead of the artwork that the whole page already shows.</summary>
    public bool IsNumbered
    {
        get => (bool)GetValue(IsNumberedProperty);
        set => SetValue(IsNumberedProperty, value);
    }

    private static Brush Clear { get; } = new SolidColorBrush(Microsoft.UI.Colors.Transparent);

    private static PlayerViewModel Player => AppHost.App.Player;

    /// <summary>A text of the row, and what it says: the same words again cost nothing.</summary>
    private sealed class Words(string style)
    {
        private string _text = string.Empty;

        public TextBlock Block { get; } = new() { Style = (Style)Application.Current.Resources[style] };

        public bool IsShown => _text.Length > 0;

        public Size Size => Block.DesiredSize;

        /// <summary>True when it said something else before.</summary>
        public bool Say(string? text)
        {
            if (_text == (text ?? string.Empty))
            {
                return false;
            }

            Block.Text = _text = text ?? string.Empty;
            return true;
        }
    }

    // ---- the song ----

    private void Follow(TrackItem? old, TrackItem? item)
    {
        if (old is not null)
        {
            old.PropertyChanged -= OnItemChanged;
        }

        if (item is not null)
        {
            item.PropertyChanged += OnItemChanged;
        }

        _heart.Item = item;
        ShowPicture();
        Read();
    }

    private void OnItemChanged(object? sender, PropertyChangedEventArgs e)
    {
        switch (e.PropertyName)
        {
            case nameof(TrackItem.ArtworkUri):
                ShowPicture();
                break;

            // A song that loads has all of its facts when it says that it has; what it says before and after is no news.
            case nameof(TrackItem.IsLoaded) or nameof(TrackItem.AlbumName):
            case nameof(TrackItem.Title) or nameof(TrackItem.Subtitle) or nameof(TrackItem.Duration) or nameof(TrackItem.Number) or nameof(TrackItem.Origin) when Item?.IsLoaded == true:
            case nameof(TrackItem.IsPlayable) or nameof(TrackItem.IsMissing) or nameof(TrackItem.IsDownloaded) or nameof(TrackItem.IsCurrent) when Item?.IsLoaded == true:
                Read();
                break;
        }
    }

    private void ShowPicture()
    {
        if (!IsNumbered && Item?.ArtworkUri is var uri && uri != _picture)
        {
            _picture = uri;
            Artwork.SetUri(Cover().Picture, uri);
        }
    }

    private (Border Frame, Image Picture) Cover()
    {
        if (_cover is { } made)
        {
            return made;
        }

        var resources = Application.Current.Resources;
        var picture = new Image { Stretch = Stretch.UniformToFill };
        Artwork.SetDecodeSize(picture, (int)CoverSide * 2);
        var frame = new Border { Style = (Style)resources["JfRowCoverStyle"], Child = picture };
        Children.Insert(0, frame);
        _cover = (frame, picture);
        return (frame, picture);
    }

    /// <summary>The row says what the song is now. What is the same as before costs nothing, and the rest is laid out once, by the row.</summary>
    private void Read()
    {
        var item = Item;
        var news = false;
        if (IsNumbered)
        {
            _number ??= Add(new Words("JfRowTimeText") { Block = { TextAlignment = TextAlignment.Right } });
            news |= _number.Say(item?.Number);
        }
        else
        {
            Cover();
        }

        news |= _title.Say(item?.Title);
        news |= _artist.Say(item?.Subtitle);
        news |= _length.Say(item?.Duration);
        news |= Some(ref _album, "JfListSecondaryText", item?.AlbumShown == true ? item.AlbumName : null);
        news |= Some(ref _note, "JfCaptionText", item?.UnplayableNote);
        news |= Some(ref _origin, "JfCaptionText", item?.Origin);
        var downloaded = item?.IsDownloaded == true;
        if (downloaded && _downloaded is null)
        {
            _downloaded = new StrokeIcon { Data = Bind.Glyph("IconDownload"), Size = 14, Foreground = (Brush)Application.Current.Resources["JfInk70"] };
            ToolTipService.SetToolTip(_downloaded, AppHost.L.Get("Track_Downloaded"));
            Children.Add(_downloaded);
            news = true;
        }

        news |= _downloaded is not null && _downloaded.Visibility == Visibility.Visible != downloaded;
        if (news)
        {
            _facts.Clear();
            Fact(_note?.Block, _note?.IsShown == true);
            Fact(_origin?.Block, _origin?.IsShown == true);
            Fact(_downloaded, downloaded);
            InvalidateMeasure();
        }

        if (item?.IsMissing == true != _dimmed)
        {
            _dimmed = !_dimmed;
            Opacity = Bind.Dim(_dimmed);
        }

        if (item?.AccessibleName is var name && name != _name)
        {
            _name = name;
            AutomationProperties.SetName(this, name ?? string.Empty);
        }

        ShowCurrent();

        void Fact(FrameworkElement? fact, bool shown)
        {
            if (fact is not null)
            {
                fact.Visibility = Bind.Visible(shown);
                if (shown)
                {
                    _facts.Add(fact);
                }
            }
        }
    }

    /// <summary>A text that few songs have: made for the first that does. True when it says something else than before.</summary>
    private bool Some(ref Words? words, string style, string? text)
    {
        if (words is null && string.IsNullOrEmpty(text))
        {
            return false;
        }

        words ??= Add(new Words(style));
        return words.Say(text);
    }

    private Words Add(Words words)
    {
        Children.Add(words.Block);
        return words;
    }

    // ---- where it all stands ----

    protected override Size MeasureOverride(Size availableSize)
    {
        var height = double.IsNaN(Height) ? availableSize.Height : Height;
        var inner = Math.Max(0, (double.IsInfinity(availableSize.Width) ? 0 : availableSize.Width) - Padding.Left - Padding.Right);
        _columns = SongRowColumns.For(inner, Item?.AlbumShown == true, AppHost.Metrics.Layout.Phone);
        if (_columns.AlbumInline || _dot is not null)
        {
            _dot ??= Add(new Words("JfListSecondaryText"));
            _dot.Say(_columns.AlbumInline ? Bind.NameSeparator : null);
        }

        // From the row's end: More's room, the length, the heart; then what only some songs say.
        _tail = MoreWidth + SongRowColumns.TrailingGap + SongRowColumns.HeartWidth
            + (_columns.Length ? SongRowColumns.LengthWidth + SongRowColumns.TrailingGap : 0);
        _heart.Measure(new Size(SongRowColumns.HeartWidth, height));
        _length.Block.Visibility = Bind.Visible(_columns.Length);
        _length.Block.Measure(new Size(SongRowColumns.LengthWidth, height));
        _more?.Measure(new Size(MoreWidth, height));
        foreach (var fact in _facts)
        {
            fact.Measure(new Size(inner / 3, height));
        }

        if (_cover is { } cover)
        {
            cover.Frame.Measure(new Size(CoverSide, CoverSide));
        }

        _number?.Block.Measure(new Size(NumberWidth, height));
        _play?.Measure(new Size(CoverSide, CoverSide));
        _playIcon?.Measure(new Size(NumberWidth, height));
        _levelPlace?.Measure(new Size(CoverSide, CoverSide));

        // The names have what is left.
        var (title, album) = Names(inner);
        _title.Block.Measure(new Size(title, height));
        if (_columns.AlbumInline && _album is not null && _dot is not null)
        {
            var parts = new[] { _artist, _dot, _album };
            foreach (var part in parts)
            {
                part.Block.Measure(new Size(double.PositiveInfinity, height));
            }

            var rooms = InlineParts.Fit(title, [(_artist.Size.Width, false), (_dot.Size.Width, true), (_album.Size.Width, false)]);
            for (var i = 0; i < parts.Length; i++)
            {
                if (rooms[i] < parts[i].Size.Width)
                {
                    parts[i].Block.Measure(new Size(rooms[i], height));
                }
            }
        }
        else
        {
            _artist.Block.Measure(new Size(title, height));
            _dot?.Block.Measure(default);
            _album?.Block.Measure(new Size(album, height));
        }

        return new Size(double.IsInfinity(availableSize.Width) ? 0 : availableSize.Width, double.IsInfinity(height) ? CoverSide : height);
    }

    protected override Size ArrangeOverride(Size finalSize)
    {
        var (left, right, height) = (Padding.Left, finalSize.Width - Padding.Right, finalSize.Height);
        void Put(UIElement? part, double x, double width, double? tall = null)
        {
            if (part is not null)
            {
                var high = Math.Min(height, tall ?? part.DesiredSize.Height);
                part.Arrange(new Rect(x, (height - high) / 2, Math.Max(0, width), high));
            }
        }

        var first = IsNumbered ? NumberWidth : CoverSide;
        Put(_cover?.Frame, left, CoverSide, CoverSide);
        Put(_play, left, CoverSide, CoverSide);
        Put(_number?.Block, left, NumberWidth);
        Put(_playIcon, left + NumberWidth - 14, 14, 14);
        if (_levelPlace is not null)
        {
            var wide = IsNumbered ? _levelPlace.DesiredSize.Width : CoverSide;
            Put(_levelPlace, IsNumbered ? left + NumberWidth - wide : left, wide, IsNumbered ? null : CoverSide);
        }

        var x = right - MoreWidth;
        Put(_more, x, MoreWidth);
        if (_columns.Length)
        {
            x -= SongRowColumns.TrailingGap + SongRowColumns.LengthWidth;
            Put(_length.Block, x, SongRowColumns.LengthWidth);
        }

        x -= SongRowColumns.TrailingGap + SongRowColumns.HeartWidth;
        Put(_heart, x, SongRowColumns.HeartWidth);
        x -= Gap;
        for (var i = _facts.Count - 1; i >= 0; i--)
        {
            x -= _facts[i].DesiredSize.Width;
            Put(_facts[i], x, _facts[i].DesiredSize.Width);
            x -= Gap;
        }

        // The title over the artist (and the album, where it has no column), as one block in the row's middle.
        var (title, album) = Names(Math.Max(0, right - left));
        var at = left + first + Gap;
        var under = Math.Max(_artist.Size.Height, _dot?.Size.Height ?? 0);
        var top = (height - _title.Size.Height - 2 - under) / 2;
        _title.Block.Arrange(new Rect(at, top, title, _title.Size.Height));
        var line = top + _title.Size.Height + 2;
        _artistAt = new Rect(at, line, _artist.Size.Width, under);
        _artist.Block.Arrange(_artistAt);
        _albumAt = default;
        if (_columns.AlbumInline && _dot is not null && _album is not null)
        {
            var dot = at + _artistAt.Width;
            _dot.Block.Arrange(new Rect(dot, line, _dot.Size.Width, under));
            _albumAt = new Rect(dot + _dot.Size.Width, line, _album.Size.Width, under);
        }
        else if (_album is not null)
        {
            _dot?.Block.Arrange(default);
            if (_columns.AlbumColumn)
            {
                _albumAt = new Rect(at + title + Gap, (height - _album.Size.Height) / 2, Math.Min(album, _album.Size.Width), _album.Size.Height);
            }
        }

        _album?.Block.Arrange(_albumAt);
        return finalSize;
    }

    /// <summary>What the title and the album's column have of a row this wide.</summary>
    private (double Title, double Album) Names(double inner)
    {
        // A gap before the title, the album's column, the facts and the heart, also where one of them is empty.
        var facts = _facts.Count > 0 ? _facts.Sum(f => f.DesiredSize.Width) + (Gap * (_facts.Count - 1)) : 0;
        var room = Math.Max(0, inner - (IsNumbered ? NumberWidth : CoverSide) - _tail - facts - (4 * Gap));
        return _columns.AlbumColumn
            ? (room * SongRowColumns.TitleShare / (SongRowColumns.TitleShare + SongRowColumns.AlbumShare), room * SongRowColumns.AlbumShare / (SongRowColumns.TitleShare + SongRowColumns.AlbumShare))
            : (room, 0);
    }

    // ---- the song that plays, and the pointer ----

    private void Watch(bool watches)
    {
        if (watches == _watching)
        {
            return;
        }

        _watching = watches;
        if (watches)
        {
            AppHost.Metrics.PropertyChanged += OnMetricsChanged;
            Player.PropertyChanged += OnPlayerChanged;
            AppHost.App.PropertyChanged += OnPlayerChanged;
            InvalidateMeasure();
            ShowCurrent();
        }
        else
        {
            AppHost.Metrics.PropertyChanged -= OnMetricsChanged;
            Player.PropertyChanged -= OnPlayerChanged;
            AppHost.App.PropertyChanged -= OnPlayerChanged;
            PointAt(null);
        }
    }

    private void OnMetricsChanged(object? sender, PropertyChangedEventArgs e) => InvalidateMeasure();

    private void OnPlayerChanged(object? sender, PropertyChangedEventArgs e)
    {
        switch (e.PropertyName)
        {
            case nameof(PlayerViewModel.TrackKey):
                ShowCurrent();
                break;
            case nameof(PlayerViewModel.IsPlaying) or nameof(AppViewModel.ReduceMotion):
                ShowLevel();
                break;
        }
    }

    private void ShowCurrent()
    {
        var current = Item is { } item && (item.IsCurrent || Player.Plays(item.Ref));
        if (current != _current)
        {
            _current = current;
            Background = current ? Bind.CurrentRowFill(true) : Clear;
            _title.Block.Foreground = Bind.CurrentRowInk(current);
        }

        ShowLevel();
    }

    /// <summary>
    /// The number or the artwork, its play button under the pointer, and on the row of the song that plays the level glyph, which
    /// moves only while music plays.
    /// </summary>
    private void ShowLevel()
    {
        var pointed = _row.IsActive && Item?.IsPlayable == true;
        var level = _current && !pointed;
        if (level && _level is null)
        {
            var resources = Application.Current.Resources;
            _level = IsNumbered ? new LevelGlyph() : new LevelGlyph((Brush)resources["JfOnAccent"]) { HorizontalAlignment = HorizontalAlignment.Center };
            _levelPlace = IsNumbered ? _level : new Grid { Style = (Style)resources["JfRowShadeStyle"], IsHitTestVisible = false, Children = { _level } };
            Children.Add(_levelPlace);
        }

        if (_level is not null && _levelPlace is not null)
        {
            _levelPlace.Visibility = Bind.Visible(level);
            _level.ReduceMotion = AppHost.App.ReduceMotion;
            _level.IsPlaying = level && Player.IsPlaying && IsLoaded;
        }

        if (_number is not null)
        {
            _number.Block.Visibility = Bind.Visible(!_current && !pointed);
            if (pointed && _playIcon is null)
            {
                _playIcon = new StrokeIcon { Data = Bind.Glyph("IconPlay"), Filled = true, Size = 14, Foreground = (Brush)Application.Current.Resources["JfInk90"] };
                Children.Add(_playIcon);
            }

            if (_playIcon is not null)
            {
                _playIcon.Visibility = Bind.Visible(pointed);
            }
        }
    }

    /// <summary>The row is pointed at or has keyboard focus, or no longer: its play button and More are made the first time.</summary>
    private void ShowPointed()
    {
        if (_row.IsActive)
        {
            if (_more is null)
            {
                _more = new RowMoreButton { PointedAtFirst = _row.IsPointed };
                Children.Add(_more);
            }

            if (!IsNumbered && _play is null)
            {
                _play = new RowPlayGlyph { PointedAtFirst = _row.IsPointed };
                Children.Add(_play);
            }
        }
        else
        {
            // The pointer only crossed the row, and was gone before they were there.
            if (_more is not null)
            {
                _more.PointedAtFirst = false;
            }

            if (_play is not null)
            {
                _play.PointedAtFirst = false;
            }
        }

        if (_play is not null)
        {
            _play.IsPlayable = Item?.IsPlayable == true;
        }

        ShowLevel();
    }

    // ---- the names, which open their pages ----

    /// <summary>The name the mouse is over, when it opens a page; a finger's tap is the row's.</summary>
    private Words? NameAt(PointerRoutedEventArgs e)
    {
        if (!_columns.Links || Item is not { } item || e.Pointer.PointerDeviceType == PointerDeviceType.Touch)
        {
            return null;
        }

        var at = e.GetCurrentPoint(this).Position;
        return item.HasArtistPage && _artistAt.Contains(at) ? _artist : item.HasAlbumPage && _albumAt.Contains(at) ? _album : null;
    }

    private void PointAt(Words? name)
    {
        if (ReferenceEquals(name, _over))
        {
            return;
        }

        foreach (var (words, lines) in new[] { (_over, TextDecorations.None), (name, TextDecorations.Underline) })
        {
            if (words is not null)
            {
                words.Block.TextDecorations = lines;
            }
        }

        _over = name;
        ProtectedCursor = name is null ? null : InputSystemCursor.Create(InputSystemCursorShape.Hand);
    }

    private void OnPressed(object sender, PointerRoutedEventArgs e)
    {
        if (e.GetCurrentPoint(this).Properties.IsLeftButtonPressed && NameAt(e) is { } name && CapturePointer(e.Pointer))
        {
            _pressed = name;
            e.Handled = true; // not the row's
        }
    }

    private void OnReleased(object sender, PointerRoutedEventArgs e)
    {
        if (_pressed is not { } name)
        {
            return;
        }

        _pressed = null;
        var chosen = ReferenceEquals(NameAt(e), name);
        ReleasePointerCapture(e.Pointer);
        e.Handled = true;
        if (chosen && Item is { } item)
        {
            Lists.FocusRowOf(this); // going back focuses this row (PRI-06)
            if (ReferenceEquals(name, _artist))
            {
                SongPlaces.GoToArtist(AppHost.Services, item);
            }
            else
            {
                SongPlaces.GoToAlbum(AppHost.Services, item);
            }
        }
    }
}
