using Jellyfesh.Core;

namespace Jellyfesh.Drawing;

/// <summary>
/// The Fluid backdrop's geometry (ADR-0039, Jellyfesh Pro): where each glow of the core's spec rests
/// in a view, how far it travels, and the formula it moves by. The app hands the formula to the
/// compositor as expression animations, one linear clock per glow, so it runs on the compositor
/// thread and nothing is computed per frame in the app; under reduced motion the glows rest. The
/// tests check <see cref="At"/> against the core's path.
/// </summary>
public static class FluidField
{
    /// <summary>The core's stops (jf_palette::FLUID_STOPS): each glow's colour alpha × the share, out to its edge.</summary>
    public static IReadOnlyList<(float Offset, float Alpha)> Stops { get; } = [(0f, 1f), (0.35f, 0.78f), (0.7f, 0.26f), (1f, 0f)];

    /// <summary>A glow in a <paramref name="width"/> × <paramref name="height"/> view: its resting centre and radius, and its travel, in pixels.</summary>
    public static (double X, double Y, double Radius, double TravelX, double TravelY) Place(FluidGlow glow, double width, double height)
    {
        var longer = Math.Max(Math.Max(width, height), 0);
        return (glow.X * width, glow.Y * height, glow.Radius * longer, glow.TravelX * longer, glow.TravelY * longer);
    }

    /// <summary>
    /// The core's formula at <paramref name="ms"/>: the offset from rest (shares of the longer side)
    /// and the scale. With u the share of the period gone (the compositor's clock), dx = TravelX ·
    /// cos(2πu + PhaseX), dy = TravelY · sin(4πu + PhaseY), scale = 1 + Pulse · sin(2πu + PhaseY).
    /// </summary>
    public static (double Dx, double Dy, double Scale) At(FluidGlow glow, double ms)
    {
        var period = Math.Max(glow.PeriodMs, 1u);
        var u = ms / period % 1;
        return (
            glow.TravelX * Math.Cos((2 * Math.PI * u) + glow.PhaseX),
            glow.TravelY * Math.Sin((4 * Math.PI * u) + glow.PhaseY),
            1 + (glow.Pulse * Math.Sin((2 * Math.PI * u) + glow.PhaseY)));
    }

    /// <summary>
    /// The Fluid backdrop's four colours for an appearance, the base first: the core's, or the
    /// field's sky and aurora from a core that has none.
    /// </summary>
    public static IReadOnlyList<Rgba> Colors(ThemeState? theme, ThemePalette palette, Core.Appearance appearance)
    {
        var colours = theme?.FluidFor(appearance) ?? [];
        if (colours.Count >= 4)
        {
            return colours;
        }

        var grey = new Rgba(128, 128, 128, 255);
        return [palette["field.sky"] ?? grey, palette["field.aurora-1"] ?? grey, palette["field.aurora-2"] ?? grey, palette["field.aurora-3"] ?? grey];
    }
}
