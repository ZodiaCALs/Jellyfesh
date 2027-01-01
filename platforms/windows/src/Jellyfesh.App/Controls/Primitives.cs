using Jellyfesh.Collections;
using Jellyfesh.Drawing;
using Jellyfesh.Qr;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Microsoft.UI.Xaml.Shapes;
using Windows.Foundation;
using Path = Microsoft.UI.Xaml.Shapes.Path;

namespace Jellyfesh.App.Controls;

/// <summary>
/// Lays its children out along a line and goes on in the next one when they no longer fit: the parts of
/// a file's name, and the buttons under a heading, which a narrow window or a longer language would cut.
/// </summary>
public sealed partial class WrapPanel : Panel
{
    public static readonly DependencyProperty SpacingProperty =
        DependencyProperty.Register(nameof(Spacing), typeof(double), typeof(WrapPanel), new PropertyMetadata(0.0, (d, _) => ((WrapPanel)d).InvalidateMeasure()));

    public static readonly DependencyProperty LineSpacingProperty =
        DependencyProperty.Register(nameof(LineSpacing), typeof(double), typeof(WrapPanel), new PropertyMetadata(double.NaN, (d, _) => ((WrapPanel)d).InvalidateMeasure()));

    /// <summary>Between two children, across and down (epx).</summary>
    public double Spacing
    {
        get => (double)GetValue(SpacingProperty);
        set => SetValue(SpacingProperty, value);
    }

    /// <summary>Between two lines, where that is not <see cref="Spacing"/> (epx).</summary>
    public double LineSpacing
    {
        get => (double)GetValue(LineSpacingProperty);
        set => SetValue(LineSpacingProperty, value);
    }

    protected override Size MeasureOverride(Size availableSize)
    {
        foreach (var child in Children)
        {
            child.Measure(new Size(availableSize.Width, double.PositiveInfinity));
        }

        return Place(availableSize.Width, null);
    }

    protected override Size ArrangeOverride(Size finalSize)
    {
        Place(finalSize.Width, (child, at) => child.Arrange(at));
        return finalSize;
    }

    /// <summary>Goes through the children's places in <paramref name="width"/>; what is collapsed takes neither room nor a gap.</summary>
    private Size Place(double width, Action<UIElement, Rect>? arrange)
    {
        double x = 0, y = 0, line = 0, used = 0;
        foreach (var child in Children)
        {
            var size = child.DesiredSize;
            if (child.Visibility == Visibility.Collapsed)
            {
                arrange?.Invoke(child, new Rect(x, y, 0, 0));
                continue;
            }

            if (x > 0 && x + size.Width > width + 0.5)
            {
                y += line + (double.IsNaN(LineSpacing) ? Spacing : LineSpacing);
                x = 0;
                line = 0;
            }

            arrange?.Invoke(child, new Rect(x, y, size.Width, size.Height));
            used = Math.Max(used, x + size.Width);
            x += size.Width + Spacing;
            line = Math.Max(line, size.Height);
        }

        return new Size(double.IsInfinity(width) ? used : Math.Min(used, width), y + line);
    }
}

/// <summary>
/// A setting whose control is wide: the words first, then the control at the row's end. Where that would
/// leave the words too little room (a narrow window, a longer language), the control stands under them, at
/// the start.
/// </summary>
public sealed partial class SettingRow : Panel
{
    /// <summary>Between the words and a control beside them, and above a control under them (epx).</summary>
    private const double Beside = 16;
    private const double Under = 10;

    /// <summary>The least the words keep beside a control; shorter words need only their own width.</summary>
    private const double LeastWords = 200;

    private bool _under;

    protected override Size MeasureOverride(Size availableSize)
    {
        if (Children is not [var words, var control])
        {
            throw new InvalidOperationException("A SettingRow has its words and its control.");
        }

        var width = availableSize.Width;
        control.Measure(new Size(width, double.PositiveInfinity));
        words.Measure(new Size(double.PositiveInfinity, double.PositiveInfinity));
        var room = width - control.DesiredSize.Width - Beside;
        _under = room < Math.Min(words.DesiredSize.Width, LeastWords);
        words.Measure(new Size(_under ? width : room, double.PositiveInfinity));
        var (first, second) = (words.DesiredSize, control.DesiredSize);
        return _under
            ? new Size(Math.Max(first.Width, second.Width), first.Height + Under + second.Height)
            : new Size(double.IsInfinity(width) ? first.Width + Beside + second.Width : width, Math.Max(first.Height, second.Height));
    }

    protected override Size ArrangeOverride(Size finalSize)
    {
        var (words, control) = (Children[0], Children[1]);
        if (_under)
        {
            words.Arrange(new Rect(0, 0, finalSize.Width, words.DesiredSize.Height));
            control.Arrange(new Rect(new Point(0, words.DesiredSize.Height + Under), control.DesiredSize));
        }
        else
        {
            var at = Math.Max(0, finalSize.Width - control.DesiredSize.Width);
            words.Arrange(new Rect(0, 0, Math.Max(0, at - Beside), finalSize.Height));
            control.Arrange(new Rect(at, 0, control.DesiredSize.Width, finalSize.Height));
        }

        return finalSize;
    }
}

/// <summary>A QR code drawn as one vector path (crisp at any scale), with its quiet zone.</summary>
public sealed partial class QrCodeView : Grid
{
    public static readonly DependencyProperty CodeProperty =
        DependencyProperty.Register(nameof(Code), typeof(QrCode), typeof(QrCodeView), new PropertyMetadata(null, (d, _) => ((QrCodeView)d).Redraw()));

    private readonly Path _path = new() { Stretch = Stretch.Uniform };

    public QrCodeView()
    {
        // A QR code needs dark on light whatever the theme: white plate, black modules.
        Background = new SolidColorBrush(Windows.UI.Color.FromArgb(255, 255, 255, 255));
        _path.Fill = new SolidColorBrush(Windows.UI.Color.FromArgb(255, 0, 0, 0));
        Padding = new Thickness(16);
        Children.Add(_path);
    }

    public QrCode? Code
    {
        get => (QrCode?)GetValue(CodeProperty);
        set => SetValue(CodeProperty, value);
    }

    private void Redraw()
    {
        if (Code is not { } code)
        {
            _path.Data = null;
            return;
        }

        var group = new GeometryGroup { FillRule = FillRule.Nonzero };
        for (var y = 0; y < code.Size; y++)
        {
            for (var x = 0; x < code.Size; x++)
            {
                if (!code[x, y])
                {
                    continue;
                }

                var start = x;
                while (x + 1 < code.Size && code[x + 1, y])
                {
                    x++;
                }

                group.Children.Add(new RectangleGeometry { Rect = new Rect(start, y, x - start + 1, 1) });
            }
        }

        // Pin the full extent so Stretch keeps every module square.
        group.Children.Add(new RectangleGeometry { Rect = new Rect(0, 0, code.Size, 0.0001) });
        _path.Data = group;
    }
}

/// <summary>
/// Artwork for an Image: <c>controls:Artwork.Uri="{x:Bind Item.ArtworkUri}"</c>. Decodes at the
/// element's size (never the full JPEG), and clears the image when the row is recycled.
/// </summary>
public static class Artwork
{
    public static readonly DependencyProperty UriProperty =
        DependencyProperty.RegisterAttached("Uri", typeof(string), typeof(Artwork), new PropertyMetadata(null, OnUriChanged));

    public static readonly DependencyProperty DecodeSizeProperty =
        DependencyProperty.RegisterAttached("DecodeSize", typeof(int), typeof(Artwork), new PropertyMetadata(0));

    /// <summary>
    /// The picture fades in over its placeholder when it was not there at once (ADR-0056, "Content that was loading"). For the
    /// one large picture of a view; the covers of a list, which comes in as a whole and is scrolled, are simply there.
    /// </summary>
    public static readonly DependencyProperty ArrivesProperty =
        DependencyProperty.RegisterAttached("Arrives", typeof(bool), typeof(Artwork), new PropertyMetadata(false));

    public static string? GetUri(DependencyObject d) => (string?)d.GetValue(UriProperty);

    public static void SetUri(DependencyObject d, string? value) => d.SetValue(UriProperty, value);

    public static int GetDecodeSize(DependencyObject d) => (int)d.GetValue(DecodeSizeProperty);

    public static void SetDecodeSize(DependencyObject d, int value) => d.SetValue(DecodeSizeProperty, value);

    public static bool GetArrives(DependencyObject d) => (bool)d.GetValue(ArrivesProperty);

    public static void SetArrives(DependencyObject d, bool value) => d.SetValue(ArrivesProperty, value);

    /// <summary>
    /// The small covers of lists, as large as they were asked for last: one that comes back into view, or that a whole album's
    /// songs have, is the same picture again and not another file to open and to decode.
    /// </summary>
    private static readonly Recent<(string Uri, int Size), BitmapImage> Kept = new(300);

    /// <summary>The largest a kept picture is, in pixels across.</summary>
    private const int LargestKept = 96;

    /// <summary>A picture decoded within this (ms) was there already: kept by WinUI, or a small file on this computer.</summary>
    private const int AtOnce = 50;

    /// <summary>Pictures not yet decoded, each with its number in <see cref="Requested"/>; kept only in a smoke test, which times the covers (UI thread).</summary>
    private static readonly Dictionary<BitmapImage, int> Pending = [];

    /// <summary>Pictures asked for since the process started (smoke tests only).</summary>
    internal static int Requested { get; private set; }

    /// <summary>Pictures that did not load (smoke tests only).</summary>
    internal static int Failed { get; private set; }

    /// <summary>Whether every picture asked for after the <paramref name="mark"/>th has been decoded, failed, or been replaced.</summary>
    internal static bool SettledSince(int mark) => !Pending.Values.Any(n => n > mark);

    private static void Settle(BitmapImage bitmap) => Pending.Remove(bitmap);

    private static void OnUriChanged(DependencyObject d, DependencyPropertyChangedEventArgs e)
    {
        if (d is not Image image)
        {
            return;
        }

        if (image.Source is BitmapImage replaced)
        {
            Settle(replaced);
        }

        if (e.NewValue is not string uri || !Uri.TryCreate(uri, UriKind.Absolute, out var parsed))
        {
            image.Source = null;
            return;
        }

        var size = GetDecodeSize(image);
        if (size <= 0)
        {
            size = (int)Math.Ceiling((double.IsNaN(image.Width) ? 256 : image.Width) * (image.XamlRoot?.RasterizationScale ?? 1.0));
        }

        if (size <= LargestKept && Kept.TryGet((uri, size), out var kept))
        {
            image.Source = kept;
            return;
        }

        var bitmap = new BitmapImage
        {
            UriSource = parsed,
            DecodePixelWidth = size,
            DecodePixelType = DecodePixelType.Physical,
        };
        if (size <= LargestKept)
        {
            Kept.Keep((uri, size), bitmap);
            bitmap.ImageFailed += (_, _) => Kept.Forget((uri, size)); // it is tried again the next time
        }

        if (Shell.Startup.SmokeTest)
        {
            Pending[bitmap] = ++Requested;
            bitmap.ImageOpened += (_, _) => Settle(bitmap);
            bitmap.ImageFailed += (_, failed) =>
            {
                Settle(bitmap);
                Failed++;
                Shell.AppLog.Write($"a picture did not load: {uri}: {failed.ErrorMessage}");
            };
        }

        if (GetArrives(image))
        {
            var asked = Environment.TickCount64;
            bitmap.ImageOpened += (_, _) =>
            {
                if (ReferenceEquals(image.Source, bitmap) && Environment.TickCount64 - asked > AtOnce)
                {
                    Motion.Come(image, Movement.Arrives(Motion.Moving));
                }
            };
        }

        image.Source = bitmap;
    }
}
