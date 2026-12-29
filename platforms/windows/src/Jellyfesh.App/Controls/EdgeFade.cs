using System.Numerics;
using Jellyfesh.App.Shell;
using Microsoft.UI;
using Microsoft.UI.Composition;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Hosting;
using Windows.Foundation;

namespace Jellyfesh.App.Controls;

/// <summary>A band at an edge of a pane, in epx: from the edge, <paramref name="Gone"/> of it shows nothing of the pane, and over the next <paramref name="Fade"/> the pane comes out.</summary>
internal readonly record struct EdgeBand(double Gone, double Fade)
{
    public double Size => Gone + Fade;
}

/// <summary>
/// Fades what scrolls out of a pane at its top and bottom, instead of cutting it there. The backdrop the
/// pane stands on is drawn once more over the two bands, from fully there at the pane's edge to nothing at
/// the band's inner side, so what scrolls in between goes under it. The text itself is never drawn into a
/// picture, as a mask over it would: it stays crisp and scrolls as before, and the two bands are two
/// sprites the compositor blends. The copy is live (a backdrop that moves or crosses over moves in it too).
/// </summary>
internal sealed class EdgeFade
{
    /// <summary>How high the picture of the ramp is; it is stretched over the band.</summary>
    private const float Ramp = 256;

    private readonly UIElement _backdrop;
    private readonly FrameworkElement _host;
    private readonly (SpriteVisual Sprite, CompositionVisualSurface Picture, CompositionColorGradientStop Full)[] _bands;
    private (Rect Pane, EdgeBand Top, EdgeBand Bottom) _shown;

    /// <param name="host">An element over the pane, of its size, that takes no input: it holds the bands.</param>
    /// <param name="backdrop">What the pane stands on: one opaque element, not an ancestor of the pane.</param>
    public EdgeFade(FrameworkElement host, UIElement backdrop)
    {
        _host = host;
        _backdrop = backdrop;
        var behind = ElementCompositionPreview.GetElementVisual(backdrop);
        var compositor = behind.Compositor;
        var both = compositor.CreateContainerVisual();
        _bands = [Band(compositor, behind, atTop: true), Band(compositor, behind, atTop: false)];
        foreach (var (sprite, _, _) in _bands)
        {
            both.Children.InsertAtTop(sprite);
        }

        ElementCompositionPreview.SetElementChildVisual(host, both);
    }

    /// <summary>The bands for the pane where and as large as it is now, each this share of its height; 0 for none.</summary>
    public void Update(double share)
    {
        var band = new EdgeBand(0, _host.ActualHeight * share);
        Update(band, band);
    }

    /// <summary>The bands for the pane where and as large as it is now.</summary>
    public void Update(EdgeBand top, EdgeBand bottom)
    {
        if (!_host.IsLoaded || _host.ActualWidth <= 0 || _host.ActualHeight <= 0)
        {
            return;
        }

        var pane = _host.TransformToVisual(_backdrop).TransformBounds(new Rect(0, 0, _host.ActualWidth, _host.ActualHeight));
        if ((pane, top, bottom) == _shown)
        {
            return;
        }

        _shown = (pane, top, bottom);
        for (var i = 0; i < _bands.Length; i++)
        {
            var (sprite, picture, full) = _bands[i];
            var band = i == 0 ? top : bottom;
            var size = new Vector2((float)pane.Width, (float)band.Size);
            var at = i == 0 ? 0 : (float)(pane.Height - band.Size);
            sprite.IsVisible = band.Size > 0;
            sprite.Size = size;
            sprite.Offset = new Vector3(0, at, 0);
            picture.SourceSize = size;
            picture.SourceOffset = new Vector2((float)pane.X, (float)pane.Y + at);
            var gone = band.Size > 0 ? (float)(band.Gone / band.Size) : 0;
            full.Offset = i == 0 ? gone : 1 - gone;
        }
    }

    private static (SpriteVisual Sprite, CompositionVisualSurface Picture, CompositionColorGradientStop Full) Band(Compositor compositor, Visual behind, bool atTop)
    {
        var picture = compositor.CreateVisualSurface();
        picture.SourceVisual = behind;
        var source = compositor.CreateSurfaceBrush(picture);
        source.Stretch = CompositionStretch.Fill;

        // A mask brush takes its mask from a picture, so the gradient is one: a pixel wide, stretched over the band.
        var gradient = compositor.CreateLinearGradientBrush();
        gradient.StartPoint = Vector2.Zero;
        gradient.EndPoint = Vector2.UnitY;
        var full = compositor.CreateColorGradientStop(atTop ? 0 : 1, Colors.Black);
        gradient.ColorStops.Add(full);
        gradient.ColorStops.Add(compositor.CreateColorGradientStop(atTop ? 1 : 0, Windows.UI.Color.FromArgb(0, 0, 0, 0)));
        var strip = compositor.CreateSpriteVisual();
        strip.Size = new Vector2(1, Ramp);
        strip.Brush = gradient;
        var ramp = compositor.CreateVisualSurface();
        ramp.SourceVisual = strip;
        ramp.SourceSize = strip.Size;
        var mask = compositor.CreateSurfaceBrush(ramp);
        mask.Stretch = CompositionStretch.Fill;

        var brush = compositor.CreateMaskBrush();
        brush.Source = source;
        brush.Mask = mask;
        var sprite = compositor.CreateSpriteVisual();
        sprite.Brush = brush;
        return (sprite, picture, full);
    }

    /// <summary>The fade for <paramref name="host"/>, or null where it cannot be drawn: the pane then cuts what scrolls at the edge.</summary>
    public static EdgeFade? TryCreate(FrameworkElement host, UIElement backdrop)
    {
        try
        {
            return new EdgeFade(host, backdrop);
        }
        catch (Exception e)
        {
            AppLog.Write($"the edges of {host.Name} cannot fade on this PC", e);
            return null;
        }
    }
}
