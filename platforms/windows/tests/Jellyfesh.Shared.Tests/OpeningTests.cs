using System.Globalization;
using System.Text;
using System.Text.RegularExpressions;
using Jellyfesh.Core;
using Jellyfesh.Drawing;
using Jellyfesh.Tests.Support;
using Xunit;

namespace Jellyfesh.Tests;

/// <summary>
/// v0.1.2: the opening animation (ADR-0047): what is worked out of its tokens, that the name it draws is the
/// design's, and its switch in Settings. The smoke test plays it and pictures its parts.
/// </summary>
public sealed partial class OpeningTests
{
    [Fact]
    public void The_middle_tentacle_starts_and_each_pair_further_out_follows()
    {
        OpeningPart[] parts = [.. Enumerable.Range(0, 5).Select(i => Opening.Tentacle(i, 5, start: 460, step: 50, length: 380))];
        Assert.Equal([560, 510, 460, 510, 560], parts.Select(p => p.Start));
        Assert.Equal(940, parts[0].End);
    }

    [Fact]
    public void An_icons_token_has_its_five_colours()
    {
        var ice = OpeningPalette.Parse("#e7f9fd #a4dcea #0058a3 #032e84 #ffffff99");
        Assert.Equal(new OpeningPalette(0xFFE7F9FD, 0xFFA4DCEA, 0xFF0058A3, 0xFF032E84, 0x99FFFFFF), ice);
        Assert.Throws<FormatException>(() => OpeningPalette.Parse("#e7f9fd #a4dcea"));
    }

    [Fact]
    public void The_name_is_the_designs()
    {
        foreach (var (file, dark) in new[] { ("type-light.svg", false), ("type-dark.svg", true) })
        {
            var svg = File.ReadAllText(Contract.PathOf("design", "brand", "wordmark", file));
            Assert.Contains($"viewBox=\"0 0 {Wordmark.Width} {Wordmark.Height}\"", svg, StringComparison.Ordinal);
            Assert.Equal(Wordmark.Letters, Letters(svg));
            var (top, bottom) = Wordmark.Colours(dark);
            Assert.Equal([$"#{top & 0xFFFFFF:x6}", $"#{bottom & 0xFFFFFF:x6}"], Colour().Matches(svg).Select(m => m.Groups[1].Value));
            var heights = Regex.Match(svg, "y1=\"([\\d.]+)\" x2=\"0\" y2=\"([\\d.]+)\"");
            Assert.Equal(Wordmark.GradientTop, Number(heights.Groups[1].Value), 6);
            Assert.Equal(Wordmark.GradientBottom, Number(heights.Groups[2].Value), 6);
        }
    }

    [Fact]
    public void Turned_on_in_settings_it_plays_once_and_applies_at_once()
    {
        using var h = new AppHarness().Started();
        var page = h.App.CreateSettings(_ => null);
        page.Activate();
        var played = 0;
        page.OpeningRequested += () => played++;
        Assert.True(page.OpeningAnimation);
        page.OpeningAnimation = false;
        Assert.False(h.Core.LastSent<CoreCommand.SetSettings>().Settings.OpeningAnimation); // no look being tried
        Assert.Equal(0, played);
        h.Emit(new CoreEvent.Settings(AppSettings.Default with { OpeningAnimation = false }));
        page.OpeningAnimation = true;
        Assert.True(h.Core.LastSent<CoreCommand.SetSettings>().Settings.OpeningAnimation);
        Assert.Equal(1, played);

        // The core's own changes play nothing.
        h.Emit(new CoreEvent.Settings(AppSettings.Default with { OpeningAnimation = false }));
        h.Emit(new CoreEvent.Settings(AppSettings.Default));
        Assert.Equal(1, played);
    }

    /// <summary>The artwork's letters, moved from their own outlines (up is up there) onto its canvas.</summary>
    private static string Letters(string svg)
    {
        var place = Regex.Match(svg, @"<g transform=""translate\(([\d.]+),([\d.]+)\) scale\(([\d.]+)\)""");
        var (x0, y0, scale) = (Number(place.Groups[1].Value), Number(place.Groups[2].Value), Number(place.Groups[3].Value));
        var all = new StringBuilder();
        foreach (Match letter in Regex.Matches(svg, @"<path transform=""translate\(([\d.]+),0\) scale\(1,-1\)"" d=""([^""]+)"""))
        {
            var start = Number(letter.Groups[1].Value);
            string X(double x) => Short(x0 + (scale * (start + x)));
            string Y(double y) => Short(y0 - (scale * y));
            foreach (Match step in Regex.Matches(letter.Groups[2].Value, "([A-Z])([^A-Z]*)"))
            {
                double[] v = [.. Regex.Matches(step.Groups[2].Value, @"-?\d+(?:\.\d+)?").Select(m => Number(m.Value))];
                all.Append(step.Groups[1].Value switch
                {
                    "Z" => "Z",
                    "H" => string.Concat(v.Select(x => "H" + X(x))),
                    "V" => string.Concat(v.Select(y => "V" + Y(y))),
                    var command => command + string.Join(' ', Enumerable.Range(0, v.Length / 2).Select(i => $"{X(v[2 * i])} {Y(v[(2 * i) + 1])}")),
                });
            }
        }

        return all.ToString();
    }

    private static double Number(string text) => double.Parse(text, CultureInfo.InvariantCulture);

    private static string Short(double value)
    {
        var text = value.ToString("0.##", CultureInfo.InvariantCulture);
        return text == "-0" ? "0" : text;
    }

    [GeneratedRegex("stop-color=\"(#[0-9a-f]{6})\"")]
    private static partial Regex Colour();
}
