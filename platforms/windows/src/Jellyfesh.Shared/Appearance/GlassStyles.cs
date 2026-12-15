using Jellyfesh.Core;

namespace Jellyfesh.Appearance;

/// <summary>
/// Glass styles (ADR-0039, Jellyfesh Pro): Settings › Appearance › Transparency › Glass Style. The
/// core resolves the recipe into the look (Standard while Pro is off); Windows draws it on in-app
/// acrylic, whose blur and saturation are the system's own: the style's alpha scales each grade's
/// tint, and Smoked, Milky and Deep tint every grade with a colour of their own (only its colour; the
/// alpha stays the grade's, scaled). The Transparency setting and Customize's Glass still apply
/// after it, and solid glass stays solid.
/// </summary>
public static class GlassStyles
{
    /// <summary>The styles in the order Settings lists them.</summary>
    public static IReadOnlyList<GlassStyle> All { get; } =
        [GlassStyle.Standard, GlassStyle.Clear, GlassStyle.Frosted, GlassStyle.Smoked, GlassStyle.Milky, GlassStyle.Deep];

    /// <summary>Every style but Standard needs Jellyfesh Pro: without it, choosing one opens the Pro sheet.</summary>
    public static bool NeedsPro(GlassStyle style) => style != GlassStyle.Standard;

    /// <summary>The string key of a style's name.</summary>
    public static string NameKey(GlassStyle style) => style switch
    {
        GlassStyle.Clear => "Glass_Clear",
        GlassStyle.Frosted => "Glass_Frosted",
        GlassStyle.Smoked => "Glass_Smoked",
        GlassStyle.Milky => "Glass_Milky",
        GlassStyle.Deep => "Glass_Deep",
        _ => "Glass_Standard",
    };

    /// <summary>
    /// A grade's tint alpha in a style, before the Transparency setting: the grade's × the style's,
    /// at most opaque; NaN reads as clear (jf_palette::styled_alpha).
    /// </summary>
    public static float StyledAlpha(float gradeAlpha, GlassRecipe recipe)
    {
        var alpha = float.IsFinite(gradeAlpha) ? Math.Clamp(gradeAlpha, 0f, 1f) : 0f;
        var times = float.IsFinite(recipe.Alpha) ? Math.Max(recipe.Alpha, 0f) : 1f;
        return Math.Clamp(alpha * times, 0f, 1f);
    }

    /// <summary>
    /// A grade's tint in a style: the style's own colour (its theme colour, when the palette has it)
    /// with the grade's alpha, else the grade's tint; the alpha then scaled by the style.
    /// </summary>
    public static Rgba Tint(Rgba grade, GlassRecipe recipe, ThemePalette palette)
    {
        var alpha = (byte)Math.Round(StyledAlpha(grade.A / 255f, recipe) * 255);
        var colour = recipe.Tint is { } name && palette[name] is { } own ? own : grade;
        return new Rgba(colour.R, colour.G, colour.B, alpha);
    }
}

/// <summary>The Fluid backdrop's motions (ADR-0039), slowest first, with their names.</summary>
public static class FluidMotions
{
    public static IReadOnlyList<FluidMotion> All { get; } = [FluidMotion.Calm, FluidMotion.Flowing, FluidMotion.Lively];

    /// <summary>The string key of a motion's name.</summary>
    public static string NameKey(FluidMotion motion) => motion switch
    {
        FluidMotion.Calm => "Fluid_Calm",
        FluidMotion.Lively => "Fluid_Lively",
        _ => "Fluid_Flowing",
    };
}
