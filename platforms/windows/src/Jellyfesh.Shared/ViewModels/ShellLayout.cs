using Jellyfesh.Core;
using Jellyfesh.Drawing;

namespace Jellyfesh.ViewModels;

/// <summary>Where the window has its places (docs/ui.md, "Navigation").</summary>
public enum ShellPlaces
{
    /// <summary>The phone tabs under the pages: up to 760 epx, whatever Settings says.</summary>
    Tabs,

    /// <summary>The floating sidebar panel beside them.</summary>
    Sidebar,

    /// <summary>The panel narrowed to icons (Icon Rail).</summary>
    Rail,

    /// <summary>The floating bar above them, with the search field, in the title bar's place.</summary>
    TopBar,
}

/// <summary>
/// The one layout of every app (ADR-0023, docs/ui.md "Navigation"), with Jellyfesh Web's measures
/// (platforms/web/src/App.svelte): from 761 epx wide the places where Settings › Appearance › Layout has
/// them (ADR-0050), and the phone tabs below; the player bar from 900 epx (for the look's Bar style) and the capsule below; how far the
/// floating capsules reach up from the window's bottom, so that a page's last row scrolls clear of
/// them and the content fades out just above them; and the content's gutters and title size. Pure:
/// the window gives it its width and draws what it says.
/// </summary>
/// <param name="Places">Where the places are.</param>
/// <param name="Bar">The full player bar; otherwise the capsule.</param>
/// <param name="VolumeLine">The bar's volume line; narrower bars keep only the mute button (Ctrl+Up and Ctrl+Down still work).</param>
/// <param name="Gutter">The content's side padding (layout.gutter-fluid wide, s4 on phones).</param>
/// <param name="Top">The content's top padding below the title bar, or below the top bar.</param>
/// <param name="Floor">How far the floating capsules (the player, the phone tabs) reach up from the bottom.</param>
/// <param name="TitleSize">The page titles: type.text-h1 from 900 epx, type.text-h2 below, in the look's text size.</param>
/// <param name="TextSize">The look's text size, for what is as wide as its words need.</param>
/// <param name="Spacing">The look's density (ADR-0020): the pages' margins are this many times theirs. The panels' and the player's stay.</param>
public sealed record ShellLayout(ShellPlaces Places, bool Bar, bool VolumeLine, double Gutter, double Top, double Floor, double TitleSize, double Spacing = 1, double TextSize = 1)
{
    /// <summary>The wide layouts from this window width (effective pixels); the phone tabs below it.</summary>
    public const double WideMinWidth = 761;

    /// <summary>The narrowest and the lowest window: the phone layout and Now Playing still fit.</summary>
    public const double LeastWidth = 400;

    /// <inheritdoc cref="LeastWidth"/>
    public const double LeastHeight = 540;

    /// <summary>The sidebar's column: the panel, 12 epx (s3) from the window's edge.</summary>
    public const double SidebarColumn = 248;

    /// <summary>The icon rail's column: the same panel, 68 wide.</summary>
    public const double RailColumn = 80;

    /// <summary>The title bar's row, as high as the top bar: its round buttons are as far from the window's edges as the panels.</summary>
    public const double TitleBar = 56;

    /// <summary>The top bar, 12 epx (s3) from the window's edges.</summary>
    public const double TopBarHeight = 56;

    /// <summary>The pages come out from under what is above them in a fade this high (the web's 16 px).</summary>
    public const double TopFade = 16;

    /// <summary>The bar keeps its volume line in windows wider than this (the web's 1040 px).</summary>
    public const double VolumeLineMinWidth = 1041;

    /// <summary>space.s3: the panel's distance from the window's edges, and the capsule's above the tabs.</summary>
    public const double S3 = 12;

    /// <summary>space.s4: the player's distance from the bottom, and the phones' gutter.</summary>
    public const double S4 = 16;

    /// <summary>space.s6: the phone tab bar's distance from the bottom.</summary>
    public const double S6 = 24;

    /// <summary>space.s7: the room below a page's last row on wide windows.</summary>
    public const double S7 = 32;

    /// <summary>The phone tab bar's height (the web's 68 px).</summary>
    public const double TabsHeight = 68;

    /// <summary>The phone tabs' and the capsule's side margins (the web's 14 px).</summary>
    public const double PhoneMargin = 14;

    /// <summary>player.mini-height: the capsule.</summary>
    public const double CapsuleHeight = 64;

    /// <summary>edge-blur.bottom-height: the content fades out over this height, just above the floor.</summary>
    public const double Fade = 48;

    /// <summary>layout.gutter-fluid: clamp(18, 4 % of the window, 32).</summary>
    public const double GutterMin = 18;

    /// <inheritdoc cref="GutterMin"/>
    public const double GutterMax = 32;

    /// <summary>type.text-h1, the page titles from 900 epx.</summary>
    public const double TitleWide = 48;

    /// <summary>type.text-h2, the page titles below 900 epx.</summary>
    public const double TitleNarrow = 30.4;

    /// <summary>Before the window has a size: the wide layout without a player.</summary>
    public static ShellLayout Initial { get; } = For(1280, hasTrack: false, MiniPlayerStyle.Bar);

    /// <summary>The layout of a window <paramref name="width"/> epx wide.</summary>
    /// <param name="width">The window's width in effective pixels.</param>
    /// <param name="hasTrack">Something is playing or paused: the player floats at the bottom.</param>
    /// <param name="style">The look's style for the bottom player (ADR-0020).</param>
    /// <param name="navigation">Settings › Appearance › Layout › Navigation.</param>
    /// <param name="spacing">The look's density (<see cref="LookState.Spacing"/>).</param>
    /// <param name="text">The look's text size (<see cref="LookState.TextSize"/>).</param>
    public static ShellLayout For(double width, bool hasTrack, MiniPlayerStyle style, Navigation navigation = Navigation.Sidebar, double spacing = 1, double text = 1)
    {
        var wide = width >= WideMinWidth;
        var bar = LookRules.ShowsPlayerBar(style, SeekGeometry.UsesPlayerBar(width));
        var floor = wide
            ? (hasTrack ? SeekGeometry.BarHeight + S4 : 0)
            : TabsHeight + S6 + (hasTrack ? S3 + CapsuleHeight : 0);
        return new ShellLayout(
            !wide ? ShellPlaces.Tabs : navigation switch
            {
                Navigation.TopBar => ShellPlaces.TopBar,
                Navigation.Rail => ShellPlaces.Rail,
                _ => ShellPlaces.Sidebar,
            },
            bar,
            VolumeLine: width >= VolumeLineMinWidth,
            Gutter: wide ? Math.Clamp(width * 0.04, GutterMin, GutterMax) : S4,
            Top: wide ? 24 : S4,
            Floor: floor,
            TitleSize: (SeekGeometry.UsesPlayerBar(width) ? TitleWide : TitleNarrow) * text,
            Spacing: spacing,
            TextSize: text);
    }

    /// <summary>The phone layout: the tabs, one column, tighter margins.</summary>
    public bool Phone => Places == ShellPlaces.Tabs;

    /// <summary>What the panel beside the pages takes of the window's width.</summary>
    public double Column => Places switch
    {
        ShellPlaces.Sidebar => SidebarColumn,
        ShellPlaces.Rail => RailColumn,
        _ => 0,
    };

    /// <summary>What is above the pages: the title bar, or the top bar in its place.</summary>
    public double Strip => Places == ShellPlaces.TopBar ? S3 + TopBarHeight : TitleBar;

    /// <summary>The pages' side margins.</summary>
    public double PageGutter => Gutter * Spacing;

    /// <summary>The pages' top margin.</summary>
    public double PageTop => Top * Spacing;

    /// <summary>The room below a page's last row: the floor, the fade above it and a margin (s7 wide, s4 on phones).</summary>
    public double BottomPadding => Floor + Fade + (Phone ? S4 : S7);

    /// <summary>The bottom player's distance from the window's bottom: above the phone tabs on phones.</summary>
    public double DockBottom => Phone ? TabsHeight + S6 + S3 : S4;

    /// <summary>The bottom player's side margins: the content's gutters wide, the tabs' margins on phones.</summary>
    public double DockSide => Phone ? PhoneMargin : Gutter;
}
