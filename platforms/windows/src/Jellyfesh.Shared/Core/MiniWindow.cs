// The mini player's window (ADR-0049; docs/core-api.md, "The mini player's window"). The core resolves
// Settings › Appearance › Mini Player and the look to every length of it (LookState.MiniWindow), and does
// the geometry of its place on the screens (ICoreClient.MiniWindow…); the app draws and moves the window.

namespace Jellyfesh.Core;

/// <summary>What the mini player shows.</summary>
public enum MiniPlayerLayout
{
    /// <summary>The cover, with the lines and the buttons beside it.</summary>
    Card,

    /// <summary>The cover alone; the lines and the buttons show over it while the pointer is on the window or it has the keyboard's focus.</summary>
    Cover,

    /// <summary>One thin row: a small cover, the lines, the buttons.</summary>
    Bar,
}

/// <summary>The window's outline; with the Cover layout a Capsule is a circle.</summary>
public enum MiniPlayerShape
{
    Rounded,
    Square,
    Capsule,
}

/// <summary>How large the window is; Custom as the person dragged it.</summary>
public enum MiniPlayerSize
{
    Small,
    Medium,
    Large,
    Custom,
}

/// <summary>Settings › Appearance › Mini Player (ADR-0026 §4, ADR-0049).</summary>
/// <param name="Width">The dragged size, with <paramref name="Height"/>: read with <see cref="MiniPlayerSize.Custom"/>.</param>
/// <param name="HideAtEdge">Hide at the Screen's Edge (Jellyfesh Pro). Follow <see cref="MiniWindow.HideAtEdge"/>, which is off without Pro.</param>
public sealed record MiniPlayerSettings(
    bool KeepOnTop,
    bool OpenWhenWindowClosed,
    bool ShowLyricsLine,
    bool AndroidPip,
    MiniPlayerLayout Layout = MiniPlayerLayout.Card,
    MiniPlayerShape Shape = MiniPlayerShape.Rounded,
    MiniPlayerSize Size = MiniPlayerSize.Medium,
    uint Width = 340,
    uint Height = 122,
    bool HideAtEdge = true)
{
    /// <summary>The core's defaults, which settings saved before v0.0.8 read as.</summary>
    public static MiniPlayerSettings Default { get; } = new(KeepOnTop: true, OpenWhenWindowClosed: false, ShowLyricsLine: true, AndroidPip: false);
}

/// <summary>How small and large the window can be dragged; its sides stay equal with <paramref name="Square"/> (Cover).</summary>
public sealed record MiniWindowLimits(float MinWidth, float MinHeight, float MaxWidth, float MaxHeight, bool Square);

/// <summary>How many lines of text have room beside the cover.</summary>
public enum MiniWindowLines
{
    /// <summary>"Title · Artist" on one line.</summary>
    One,

    /// <summary>The title over the artist; the line being sung takes the artist's place while there is one.</summary>
    Two,

    /// <summary>The title, the artist, and the line being sung on its own.</summary>
    Three,
}

/// <summary>Where Close Mini Player is.</summary>
public enum MiniWindowClose
{
    /// <summary>In the top corner at the end.</summary>
    Corner,

    /// <summary>At the end of the row, in the middle of the height.</summary>
    End,

    /// <summary>At the top, in the middle of the width (a circle has no corner).</summary>
    Top,
}

/// <summary>How the song's progress is drawn.</summary>
public enum MiniWindowProgress
{
    /// <summary>A straight line along the bottom edge.</summary>
    Line,

    /// <summary>A ring along the circle's edge, from the top, clockwise.</summary>
    Ring,
}

/// <summary>
/// The mini player's window, every length resolved, in effective pixels (one is a pixel at 100 %). Text
/// sizes come before the look's text scale, which the app applies to all its text.
/// </summary>
/// <param name="Corner">The window's corner radius; half its height for a capsule or a circle.</param>
/// <param name="Padding">From the window's edges to the cover (0 with Cover).</param>
/// <param name="EndPadding">From the end edge to the lines and the buttons: Close has its room there.</param>
/// <param name="Inset">With Cover: from the edges to the lines and the buttons over the cover.</param>
/// <param name="Cover">The cover's side.</param>
/// <param name="Gap">Between the cover and the lines, and the lines and the buttons.</param>
/// <param name="Lyrics">The line being sung has a place: Show Lyrics Line is on (<paramref name="LyricsLine"/>) and the layout has room for it.</param>
/// <param name="Play">The play button's diameter; <paramref name="Skip"/> is previous' and next's, <paramref name="Close"/> the close button's, <paramref name="Glyph"/> the size of the drawing in the first three.</param>
/// <param name="ProgressWidth">The line's thickness, or the ring's.</param>
/// <param name="ProgressInset">From the window's sides to the line's ends.</param>
/// <param name="HideAtEdge">It hides at the screen's edge: the setting is on and Pro is active.</param>
/// <param name="CornerScale">What it was made with, as <paramref name="TextScale"/> is, for <see cref="ICoreClient.MiniWindowSized"/>.</param>
public sealed record MiniWindow(
    MiniPlayerLayout Layout,
    MiniPlayerShape Shape,
    float Width,
    float Height,
    MiniWindowLimits Limits,
    float Corner,
    float Padding,
    float EndPadding,
    float Inset,
    float Cover,
    float CoverCorner,
    float Gap,
    MiniWindowLines Lines,
    bool Lyrics,
    bool LyricsLine,
    float Title,
    float Second,
    float Lyric,
    float Play,
    float Skip,
    float Glyph,
    float Close,
    MiniWindowClose CloseAt,
    MiniWindowProgress Progress,
    float ProgressWidth,
    float ProgressInset,
    bool HideAtEdge,
    float CornerScale = 1,
    float TextScale = 1)
{
    /// <summary>The Card in Medium, the default (the core's own numbers): what a look sent without one reads as.</summary>
    public static MiniWindow Default { get; } = new(
        MiniPlayerLayout.Card,
        MiniPlayerShape.Rounded,
        Width: 340,
        Height: 122,
        new MiniWindowLimits(260, 92, 720, 220, Square: false),
        Corner: 16,
        Padding: 14,
        EndPadding: 14,
        Inset: 0,
        Cover: 84,
        CoverCorner: 12,
        Gap: 12,
        MiniWindowLines.Three,
        Lyrics: true,
        LyricsLine: true,
        Title: 14,
        Second: 12,
        Lyric: 13,
        Play: 31,
        Skip: 29,
        Glyph: 12,
        Close: 22,
        MiniWindowClose.Corner,
        MiniWindowProgress.Line,
        ProgressWidth: 2,
        ProgressInset: 16,
        HideAtEdge: false);
}

/// <summary>A rectangle on the desktop, y downwards, in the same pixels as <see cref="MiniWindow"/>.</summary>
public readonly record struct WindowRect(float X, float Y, float Width, float Height);

/// <summary>A display: all of it, and the part windows may use (without the taskbar).</summary>
public readonly record struct WindowScreen(WindowRect Bounds, WindowRect Work);

/// <summary>An edge of the screen the mini player can hide at.</summary>
public enum WindowEdge
{
    Left,
    Right,
    Top,
}

/// <summary>Where the mini player is while it is kept at an edge (<see cref="ICoreClient.MiniWindowDock"/>).</summary>
/// <param name="Shown">Where it shows.</param>
/// <param name="Hidden">Where it is hidden, wholly past the edge.</param>
/// <param name="Tab">The tab at the edge that brings it back.</param>
public sealed record WindowDock(WindowEdge Edge, WindowRect Shown, WindowRect Hidden, WindowRect Tab);
