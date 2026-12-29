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

    /// <summary>Between two children, across and down (epx).</summary>
    public double Spacing
    {
        get => (double)GetValue(SpacingProperty);
        set => SetValue(SpacingProperty, value);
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
                y += line + Spacing;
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

    public static string? GetUri(DependencyObject d) => (string?)d.GetValue(UriProperty);

    public static void SetUri(DependencyObject d, string? value) => d.SetValue(UriProperty, value);

    public static int GetDecodeSize(DependencyObject d) => (int)d.GetValue(DecodeSizeProperty);

    public static void SetDecodeSize(DependencyObject d, int value) => d.SetValue(DecodeSizeProperty, value);

    /// <summary>Pictures not yet decoded, each with its number in <see cref="Requested"/>; kept only in a smoke test, which times the covers (UI thread).</summary>
    private static readonly Dictionary<BitmapImage, int> Pending = [];

    /// <summary>Pictures asked for since the process started (smoke tests only).</summary>
    internal static int Requested { get; private set; }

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

        var bitmap = new BitmapImage
        {
            UriSource = parsed,
            DecodePixelWidth = size,
            DecodePixelType = DecodePixelType.Physical,
        };
        if (Shell.Startup.SmokeTest)
        {
            Pending[bitmap] = ++Requested;
            bitmap.ImageOpened += (_, _) => Settle(bitmap);
            bitmap.ImageFailed += (_, _) => Settle(bitmap);
        }

        image.Source = bitmap;
    }
}
