using System.Globalization;

namespace Jellyfesh.Drawing;

/// <summary>When a part of the opening animation starts and how long it takes, in milliseconds.</summary>
public readonly record struct OpeningPart(int Start, int Length)
{
    public int End => Start + Length;
}

/// <summary>
/// What is worked out of the opening animation's tokens (ADR-0047; the token group opening): which tentacle
/// starts when, and the colours of an App Icon. Controls/OpeningCover draws it.
/// </summary>
public static class Opening
{
    /// <summary>How far a tentacle is from the middle one: 0, 1 or 2 places.</summary>
    public static int Place(int tentacle, int count) => Math.Abs(tentacle - (count / 2));

    /// <summary>A tentacle's part: the middle one starts at <paramref name="start"/>, each pair further out <paramref name="step"/> later.</summary>
    public static OpeningPart Tentacle(int tentacle, int count, int start, int step, int length) =>
        new(start + (Place(tentacle, count) * step), length);
}

/// <summary>An App Icon's colours in the opening animation, each 0xAARRGGBB.</summary>
/// <param name="TileTop">The tile runs from this…</param>
/// <param name="TileBottom">… to this.</param>
/// <param name="GlyphTop">The jellyfish runs from this…</param>
/// <param name="GlyphBottom">… to this.</param>
/// <param name="Light">The light on the tile, with its opacity.</param>
public sealed record OpeningPalette(uint TileTop, uint TileBottom, uint GlyphTop, uint GlyphBottom, uint Light)
{
    /// <summary>A token such as "#e7f9fd #a4dcea #0058a3 #032e84 #ffffff99".</summary>
    public static OpeningPalette Parse(string token)
    {
        ArgumentNullException.ThrowIfNull(token);
        var colours = token.Split(' ', StringSplitOptions.RemoveEmptyEntries).Select(Colour).ToArray();
        return colours is [var top, var bottom, var from, var to, var light]
            ? new(top, bottom, from, to, light)
            : throw new FormatException($"no palette of an icon: {token}");
    }

    /// <summary>"#rrggbb" or "#rrggbbaa".</summary>
    private static uint Colour(string hex)
    {
        var digits = hex.TrimStart('#');
        var value = uint.Parse(digits, NumberStyles.HexNumber, CultureInfo.InvariantCulture);
        return digits.Length == 8 ? (value >> 8) | (value << 24) : value | 0xFF000000;
    }
}

/// <summary>
/// The name as its artwork has it (design/brand/wordmark, type-light.svg and type-dark.svg), whose mask
/// WinUI's SVG images do not draw: the letters' outlines as one path on the artwork's canvas. A test holds
/// it to the artwork.
/// </summary>
public static class Wordmark
{
    public const double Width = 889;
    public const double Height = 262;

    /// <summary>The colours run from the first to the second between these heights.</summary>
    public const double GradientTop = 38;
    public const double GradientBottom = 198;

    public const string Letters =
        "M93.96 190.11C123.35 190.11 142.08 173.6 142.08 143.91V38H115.4V143.6C115.4 159.01 106.95 167.36 93.66 167.36C80.47 167.36 72.01 159.01 72.01 143.6V13"
        + "4.04H46.44V143.5C46.44 173.5 64.97 190.11 93.96 190.11ZM208.02 190.42C232.89 190.42 252.62 176.02 256.65 155.18H232.89C229.97 164.24 221.41 170.38 208"
        + ".63 170.38C191.51 170.38 181.65 158.81 181.04 141.49H257.95V134.54C257.95 101.93 237.62 79.28 207.02 79.28C177.22 79.28 156.18 102.63 156.18 134.95C15"
        + "6.18 167.16 176.11 190.42 208.02 190.42ZM181.24 123.97C182.96 108.77 192.72 99.41 207.42 99.41C222.12 99.41 231.98 108.77 233.59 123.97ZM296.41 38H271"
        + ".05V188H296.41ZM340.21 38H314.84V188H340.21ZM361.96 230.08H378.57C393.97 230.08 404.44 222.13 410.78 205.52L458.3 81.69H431.72L412.29 137.06C409.58 14"
        + "4.91 407.06 152.77 404.64 160.62C402.23 152.77 399.61 144.91 396.99 137.06L377.46 81.69H350.58L391.56 187.4L387.63 197.66C384.61 206.02 381.39 209.44 "
        + "374.54 209.44H361.96ZM527.56 81.69H505.92V70.42C505.92 61.76 509.14 58.44 517.8 58.44H527.56V38H512.77C491.73 38 480.45 47.87 480.45 66.19V81.69H461.3"
        + "2V102.13H480.45V188H505.92V102.13H527.56ZM583.64 190.42C608.51 190.42 628.24 176.02 632.27 155.18H608.51C605.59 164.24 597.03 170.38 584.25 170.38C567"
        + ".13 170.38 557.27 158.81 556.66 141.49H633.57V134.54C633.57 101.93 613.24 79.28 582.64 79.28C552.84 79.28 531.8 102.63 531.8 134.95C531.8 167.16 551.7"
        + "3 190.42 583.64 190.42ZM556.86 123.97C558.58 108.77 568.34 99.41 583.04 99.41C597.74 99.41 607.6 108.77 609.21 123.97ZM688.34 190.52C714.62 190.52 733"
        + ".44 177.43 733.44 156.69C733.44 141.09 723.68 131.83 702.64 127.4L683.51 123.47C674.65 121.56 669.42 117.63 669.42 111.29C669.42 104.04 676.26 98.4 68"
        + "7.44 98.4C699.01 98.4 706.77 105.35 706.97 114.81H730.83C730.22 92.97 712.6 79.38 686.83 79.38C660.86 79.38 644.05 92.56 644.05 112.09C644.05 128.2 65"
        + "4.72 138.57 675.05 142.8L693.18 146.52C702.13 148.44 707.67 152.16 707.67 158.6C707.67 166.15 700.22 171.49 687.94 171.49C675.26 171.49 667.81 165.55 "
        + "666.7 155.18H641.63C643.24 178.03 662.47 190.52 688.34 190.52ZM772 127.9C772 109.78 781.97 101.83 795.26 101.83C808.85 101.83 816.7 109.98 816.7 125.5"
        + "8V188H842.17V121.56C842.17 94.28 826.47 79.58 804.22 79.58C789.92 79.58 779.25 85.72 772 97.3V38H746.63V188H772Z";

    /// <summary>The colours at the top and at the bottom, 0xAARRGGBB.</summary>
    public static (uint Top, uint Bottom) Colours(bool dark) => dark ? (0xFFD1F7FB, 0xFF13C0D4) : (0xFF007BC4, 0xFF0A2A81);
}
