using System.Runtime.InteropServices.WindowsRuntime;
using Jellyfesh.App.Shell;
using Jellyfesh.Design;
using Jellyfesh.Drawing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Windows.Foundation;
using Windows.UI.ViewManagement;

namespace Jellyfesh.App.Controls;

/// <summary>
/// A glass surface's one shadow (Misty 1.2: shadow-1 under the Mist sidebar, shadow-2 under the
/// Veil bars), placed behind the surface in the same cell: the theme's elevation layers drawn once
/// into a nine-grid image (Drawing.BoxShadowImage), as the web's box-shadow draws them, stretched to
/// the surface and reaching past it by the shadow's extent. Nothing is drawn under the glass itself.
/// It stands in for a projected ThemeShadow, which an in-app acrylic surface does not take safely
/// (the v0.0.10 start-up crash). It draws again when the theme changes (the appearance, the hue);
/// high contrast shows none. It takes no room and no input.
/// </summary>
public sealed partial class GlassShadow : Panel
{
    public static readonly DependencyProperty LevelProperty =
        DependencyProperty.Register(nameof(Level), typeof(int), typeof(GlassShadow), new PropertyMetadata(1, (d, _) => ((GlassShadow)d).Draw()));

    public static readonly DependencyProperty RadiusProperty =
        DependencyProperty.Register(nameof(Radius), typeof(double), typeof(GlassShadow), new PropertyMetadata(0.0, (d, _) => ((GlassShadow)d).Draw()));

    /// <summary>Shadows already drawn, shared by the surfaces that look alike (the theme changes with each song's hue).</summary>
    private static readonly Dictionary<string, (WriteableBitmap Bitmap, int Inset, int Extent)> Drawn = [];

    private readonly Image _image = new() { Stretch = Stretch.Fill };
    private string? _drawn;
    private int _extent;

    public GlassShadow()
    {
        IsHitTestVisible = false;
        AutomationProperties.SetAccessibilityView(this, AccessibilityView.Raw);
        Children.Add(_image);
        Loaded += (_, _) =>
        {
            AppHost.App.ThemeChanged += Draw;
            Draw();
        };
        Unloaded += (_, _) => AppHost.App.ThemeChanged -= Draw;
        SizeChanged += (_, _) =>
        {
            Fit();
            Draw();
        };
    }

    /// <summary>1 for shadow-1 (the sidebar), 2 for shadow-2 (the Veil bars).</summary>
    public int Level
    {
        get => (int)GetValue(LevelProperty);
        set => SetValue(LevelProperty, value);
    }

    /// <summary>The surface's corner radius (epx); a pill's is half its height at most.</summary>
    public double Radius
    {
        get => (double)GetValue(RadiusProperty);
        set => SetValue(RadiusProperty, value);
    }

    protected override Size MeasureOverride(Size availableSize)
    {
        _image.Measure(new Size(double.PositiveInfinity, double.PositiveInfinity)); // Fit gives it its size
        return new Size(0, 0);
    }

    protected override Size ArrangeOverride(Size finalSize)
    {
        _image.Arrange(new Rect(new Point(-_extent, -_extent), _image.DesiredSize));
        return finalSize;
    }

    /// <summary>
    /// The picture as large as the surface turned out, and the shadow's reach more on every side. Measured for the
    /// room a surface might have taken (a notice in the middle of the window) it came out larger than its place
    /// and was cut there, its far corners missing.
    /// </summary>
    private void Fit()
    {
        _image.Width = ActualWidth + (2 * _extent);
        _image.Height = ActualHeight + (2 * _extent);
    }

    private void Draw()
    {
        if (!IsLoaded || ActualHeight <= 0)
        {
            return;
        }

        try
        {
            if (new AccessibilitySettings().HighContrast)
            {
                _image.Source = null;
                _drawn = null;
                return;
            }

            var app = AppHost.App;
            var shadow = Level >= 2 ? Tokens.Elevation.Shadow2 : Tokens.Elevation.Shadow1;
            var layers = (app.Appearance == Core.Appearance.Dark ? shadow.Dark : shadow.Light)
                .Select(l => new BoxShadowLayer(l.X, l.Y, l.Blur, l.Spread, app.Palette[l.Color.Name] ?? default))
                .ToArray();
            var radius = Math.Min(Radius, ActualHeight / 2);
            var key = $"{string.Join(";", layers)}|{Math.Round(radius)}";
            if (key == _drawn)
            {
                return;
            }

            _drawn = key;
            if (!Drawn.TryGetValue(key, out var drawn))
            {
                var image = BoxShadowImage.Render(layers, radius);
                var bitmap = new WriteableBitmap(image.Size, image.Size);
                using (var stream = bitmap.PixelBuffer.AsStream())
                {
                    stream.Write(image.Pixels, 0, image.Pixels.Length);
                }

                bitmap.Invalidate();
                if (Drawn.Count >= 16)
                {
                    Drawn.Clear();
                }

                drawn = (bitmap, image.Inset, image.Extent);
                Drawn[key] = drawn;
            }

            _image.Source = drawn.Bitmap;
            _image.NineGrid = new Thickness(drawn.Inset);
            _extent = drawn.Extent;
            Fit();
            InvalidateArrange();
        }
        catch (Exception e)
        {
            // A shadow the surface can do without.
            _image.Source = null;
            AppLog.Write("a glass shadow could not be drawn", e);
        }
    }
}
