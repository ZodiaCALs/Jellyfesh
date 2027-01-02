using Jellyfesh.Core;
using Jellyfesh.Drawing;
using Microsoft.UI.Xaml;

namespace Jellyfesh.App.Theming;

/// <summary>
/// The look's measures (ADR-0020 §2; Customize's Corners, Text Size and Density) as the application's
/// resources: the corner radii, type sizes and row heights the interface is drawn with. XAML names them as
/// theme resources (<c>CornerRadius="{ThemeResource JfRadiusLg}"</c>, <c>FontSize="{ThemeResource JfType13}"</c>):
/// WinUI looks those up again when an element's theme changes and when it comes into a window, so another
/// look reaches everything there is by having the window's theme change and change back (<see cref="Refresh"/>).
/// Nobody sees that: both happen before the next frame, and the colours are the same brushes in either. A full
/// radius stays full and a circle a circle, whatever the look. What is made in code takes its measures by a
/// style (Styles/Controls.xaml), or works them out of the look again when that changes.
/// </summary>
internal static class LookResources
{
    /// <summary>The radii, by the tokens they come from; the last ones are WinUI's own, for its controls.</summary>
    private static readonly (string Key, string Token)[] Radii =
    [
        ("JfRadiusXs", "Radius.Xs"), ("JfRadiusSm", "Radius.Sm"), ("JfRadiusMd", "Radius.Md"), ("JfRadiusLg", "Radius.Lg"),
        ("JfRadiusXl", "Radius.Xl"), ("JfRadius2xl", "Radius.2xl"),
        ("JfRadiusList", "Artwork.RadiusList"), ("JfRadiusGrid", "Artwork.RadiusGrid"), ("JfRadiusHero", "Artwork.RadiusHero"),
        // Fields to type in and tooltips; menus and popovers; the fill under a list's row; the focus ring around a cover.
        ("ControlCornerRadius", "Radius.Md"), ("OverlayCornerRadius", "Radius.Lg"), ("ListViewItemCornerRadius", "Radius.Md"), ("GridViewItemCornerRadius", "Artwork.RadiusGrid"),
    ];

    /// <summary>The type sizes the interface has besides the roles, each as JfType and its size (JfType13); 14.5, the sidebar's, is JfTypePlace.</summary>
    private static readonly double[] Sizes = [10, 11, 12, 13, 14, 15, 16, 22, 40, 52];

    /// <summary>The type roles, by their tokens; the last ones are WinUI's own.</summary>
    private static readonly (string Key, double Size)[] Roles =
    [
        ("JfTypeListTitle", TokenValues.Number("Type.ListTitle")), ("JfTypeListSecondary", TokenValues.Number("Type.ListSecondary")),
        ("JfTypeSection", TokenValues.Number("Type.Section")), ("JfTypeNowPlayingTitle", TokenValues.Number("Type.NowPlayingTitle")),
        ("JfTypeNowPlayingArtist", TokenValues.Number("Type.NowPlayingArtist")), ("JfTypeH1", TokenValues.Number("Type.H1")),
        ("JfTypeH2", TokenValues.Number("Type.H2")), ("JfTypeH3", TokenValues.Number("Type.H3")), ("JfTypePlace", 14.5),
        ("ControlContentThemeFontSize", 14), ("ContentControlFontSize", 14), ("ToolTipContentThemeFontSize", 12),
    ];

    private static ResourceDictionary? _resources;

    /// <summary>Radii are this many times the tokens' (0 to 2).</summary>
    public static double Corners { get; private set; } = 1;

    /// <summary>Type is this many times its size (0.85 to 1.30), before Windows' own text size.</summary>
    public static double TextSize { get; private set; } = 1;

    /// <summary>Spacing is this many times its size (0.8, 1 or 1.2).</summary>
    public static double Spacing { get; private set; } = 1;

    /// <summary>Adds the measures to the application's resources (before any XAML that names them loads).</summary>
    public static void Install(ResourceDictionary resources)
    {
        _resources = resources;
        Write();
    }

    /// <summary>The look's measures from now on. True when one of them is another than before: then <see cref="Refresh"/> each window.</summary>
    public static bool Set(LookState look)
    {
        if ((look.Corners, look.TextSize, look.Spacing) == (Corners, TextSize, Spacing))
        {
            return false;
        }

        (Corners, TextSize, Spacing) = (look.Corners, look.TextSize, look.Spacing);
        Write();
        return true;
    }

    /// <summary>Has everything under <paramref name="root"/>, which has a theme of its own, look its resources up again.</summary>
    public static void Refresh(FrameworkElement root)
    {
        var theme = root.RequestedTheme;
        root.RequestedTheme = theme == ElementTheme.Dark ? ElementTheme.Light : ElementTheme.Dark;
        root.RequestedTheme = theme;
    }

    /// <summary>A token's radius in this look, for what is drawn in code.</summary>
    public static double Radius(string token) => TokenValues.Number(token) * Corners;

    /// <summary>A type size in this look, for text that is measured in code.</summary>
    public static double Type(double size) => size * TextSize;

    private static void Write()
    {
        if (_resources is not { } resources)
        {
            return;
        }

        foreach (var (key, token) in Radii)
        {
            resources[key] = new CornerRadius(Radius(token));
        }

        // A panel's shadow follows its corners (Controls/GlassShadow); Now Playing's cover stands 12 inside its frame.
        resources["JfPanelRadius"] = Radius("Radius.2xl");
        resources["JfRadiusHeroFrame"] = new CornerRadius(WindowOutline.Radius(Radius("Artwork.RadiusHero")));
        foreach (var size in Sizes)
        {
            resources[$"JfType{size:0}"] = Type(size);
        }

        foreach (var (key, size) in Roles)
        {
            resources[key] = Type(size);
        }

        // A row that fills its card to 8 from the card's edges; and a row is never lower than its artwork with a little room.
        resources["JfRadiusInCard"] = new CornerRadius(Math.Max(0, Radius("Radius.2xl") - 8));
        resources["JfRowHeight"] = Math.Max(44, TokenValues.Number("Player.RowHeight") * Spacing);
        resources["JfCompactRowHeight"] = CompactGrid.Row(Spacing);
    }
}
