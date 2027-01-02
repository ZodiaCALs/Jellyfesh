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
/// Fades what scrolls out of a pane at its top and bottom, or a strip that scrolls sideways at its two ends, instead of
/// cutting it there. The backdrop the pane stands on is drawn once more over the two bands, from fully there at the
/// pane's edge to nothing at the band's inner side, so what scrolls in between goes under it. The text itself is never drawn into a
/// picture, as a mask over it would: it stays crisp and scrolls as before, and the two bands are two
/// sprites the compositor blends. The copy is live (a backdrop that moves or crosses over moves in it too).
/// </summary>
internal sealed class EdgeFade
{
    /// <summary>How high the picture of the ramp is; it is stretched over the band.</summary>
    private const float Ramp = 256;

    private readonly UIElement _backdrop;
    private readonly FrameworkElement _host;
    private readonly bool _sideways;
    private readonly (SpriteVisual Sprite, CompositionVisualSurface Picture, CompositionColorGradientStop Full)[] _bands;
    private (Rect Pane, EdgeBand Top, EdgeBand Bottom) _shown;

    /// <param name="host">An element over the pane, of its size, that takes no input: it holds the bands.</param>
    /// <param name="backdrop">What the pane stands on: one opaque element, not an ancestor of the pane.</param>
    /// <param name="sideways">The bands are at the strip's left and right, not at the pane's top and bottom.</param>
    public EdgeFade(FrameworkElement host, UIElement backdrop, bool sideways = false)
    {
        _host = host;
        _backdrop = backdrop;
        _sideways = sideways;
        var behind = ElementCompositionPreview.GetElementVisual(backdrop);
        var compositor = behind.Compositor;
        var both = compositor.CreateContainerVisual();
        _bands = [Band(compositor, behind, first: true, sideways), Band(compositor, behind, first: false, sideways)];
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

    /// <summary>The bands for the pane where and as large as it is now: the top one and the bottom one, or the left and the right.</summary>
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
            var size = _sideways ? new Vector2((float)band.Size, (float)pane.Height) : new Vector2((float)pane.Width, (float)band.Size);
            var far = i == 0 ? 0 : (float)((_sideways ? pane.Width : pane.Height) - band.Size);
            var at = _sideways ? new Vector2(far, 0) : new Vector2(0, far);
            sprite.IsVisible = band.Size > 0;
            sprite.Size = size;
            sprite.Offset = new Vector3(at, 0);
            picture.SourceSize = size;
            picture.SourceOffset = new Vector2((float)pane.X, (float)pane.Y) + at;
            var gone = band.Size > 0 ? (float)(band.Gone / band.Size) : 0;
            full.Offset = i == 0 ? gone : 1 - gone;
        }
    }

    private static (SpriteVisual Sprite, CompositionVisualSurface Picture, CompositionColorGradientStop Full) Band(Compositor compositor, Visual behind, bool first, bool sideways)
    {
        var picture = compositor.CreateVisualSurface();
        picture.SourceVisual = behind;
        var source = compositor.CreateSurfaceBrush(picture);
        source.Stretch = CompositionStretch.Fill;

        // A mask brush takes its mask from a picture, so the gradient is one: a pixel across, stretched over the band.
        var gradient = compositor.CreateLinearGradientBrush();
        gradient.StartPoint = Vector2.Zero;
        gradient.EndPoint = sideways ? Vector2.UnitX : Vector2.UnitY;
        var full = compositor.CreateColorGradientStop(first ? 0 : 1, Colors.Black);
        gradient.ColorStops.Add(full);
        gradient.ColorStops.Add(compositor.CreateColorGradientStop(first ? 1 : 0, Windows.UI.Color.FromArgb(0, 0, 0, 0)));
        var strip = compositor.CreateSpriteVisual();
        strip.Size = sideways ? new Vector2(Ramp, 1) : new Vector2(1, Ramp);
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
    public static EdgeFade? TryCreate(FrameworkElement host, UIElement backdrop, bool sideways = false)
    {
        try
        {
            return new EdgeFade(host, backdrop, sideways);
        }
        catch (Exception e)
        {
            AppLog.Write($"the edges of {host.Name} cannot fade on this PC", e);
            return null;
        }
    }
}
