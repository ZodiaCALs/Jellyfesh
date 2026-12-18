using System.Text.Json;
using Jellyfesh.Core;
using Jellyfesh.Drawing;
using Jellyfesh.Tests.Support;
using Xunit;

namespace Jellyfesh.Tests;

/// <summary>
/// Faster switching (ADR-0045): the switching tokens, what reduced motion makes of them, and the
/// Settings page kept between visits catching up on what changed while it was hidden.
/// </summary>
public class SwitchingTests
{
    [Fact]
    public void Switch_lengths_are_the_switching_tokens()
    {
        using var tokens = JsonDocument.Parse(File.ReadAllText(Contract.PathOf("design", "tokens.json")));
        double Ms(string group, string key) => tokens.RootElement.GetProperty(group).GetProperty(key).GetProperty("$value").GetProperty("value").GetDouble();
        Assert.Equal(SwitchMotion.PageInMs, Ms("switching", "page-in"));
        Assert.Equal(SwitchMotion.PageBackMs, Ms("switching", "page-back"));
        Assert.Equal(SwitchMotion.NowPlayingOpenMs, Ms("switching", "now-playing-open"));
        Assert.Equal(SwitchMotion.NowPlayingCloseMs, Ms("switching", "now-playing-close"));
        Assert.Equal(SwitchMotion.MorphMs, Ms("switching", "morph"));
        Assert.Equal(SwitchMotion.NowPlayingOpenMs, SwitchMotion.MorphMs); // the artwork lands as Now Playing does
        Assert.Equal(SwitchMotion.ReducedMaxMs, Ms("motion", "dur-1"));

        // Quicker than the Misty durations they replace: dur-2 for pages, Deeper's 320 ms.
        Assert.True(SwitchMotion.PageInMs < Ms("motion", "dur-2"));
        Assert.True(SwitchMotion.PageBackMs < Ms("motion", "dur-1"));
        Assert.True(SwitchMotion.NowPlayingOpenMs < 320);
        Assert.True(SwitchMotion.NowPlayingCloseMs < SwitchMotion.NowPlayingOpenMs);
        Assert.Equal($"Deeper {SwitchMotion.NowPlayingOpenMs} ms", tokens.RootElement.GetProperty("player").GetProperty("open-now-playing").GetProperty("$value").GetString());
        Assert.Equal($"Back {SwitchMotion.NowPlayingCloseMs} ms", tokens.RootElement.GetProperty("player").GetProperty("close-now-playing").GetProperty("$value").GetString());
    }

    [Fact]
    public void Pages_rise_and_now_playing_slides_only_with_full_motion()
    {
        Assert.Equal((TimeSpan.FromMilliseconds(180), 8.0), SwitchMotion.Page(back: false, reduceMotion: false));
        Assert.Equal((TimeSpan.FromMilliseconds(120), 0.0), SwitchMotion.Page(back: true, reduceMotion: false));
        Assert.Equal((TimeSpan.FromMilliseconds(240), 32.0), SwitchMotion.NowPlaying(opening: true, reduceMotion: false));
        Assert.Equal((TimeSpan.FromMilliseconds(200), 24.0), SwitchMotion.NowPlaying(opening: false, reduceMotion: false));

        // Reduced motion: a fade of the switch's own length, at most dur-1, and nothing moves.
        Assert.Equal((TimeSpan.FromMilliseconds(160), 0.0), SwitchMotion.Page(back: false, reduceMotion: true));
        Assert.Equal((TimeSpan.FromMilliseconds(120), 0.0), SwitchMotion.Page(back: true, reduceMotion: true));
        Assert.Equal((TimeSpan.FromMilliseconds(160), 0.0), SwitchMotion.NowPlaying(opening: true, reduceMotion: true));
        Assert.Equal((TimeSpan.FromMilliseconds(160), 0.0), SwitchMotion.NowPlaying(opening: false, reduceMotion: true));
    }

    [Fact]
    public async Task Settings_kept_between_visits_catches_up_on_what_changed_while_hidden()
    {
        using var h = new AppHarness(English.Instance).Started();
        var settings = h.App.CreateSettings(_ => null);
        settings.Activate();
        // Its first load done (it runs on its own), as when the page has been shown before.
        await settings.LoadAsync();
        Assert.Equal(RadioExplore.Balanced, settings.RadioExplore);
        Assert.False(settings.ReduceEffects);

        // Another place shows: the page stays built but hears nothing.
        settings.Deactivate();
        h.Emit(new CoreEvent.Settings(AppSettings.Default with { RadioExplore = RadioExplore.Familiar, ReduceEffects = true }));
        Assert.Equal(RadioExplore.Balanced, settings.RadioExplore);

        // Back on Settings: what the core has now.
        settings.Activate();
        Assert.Equal(RadioExplore.Familiar, settings.RadioExplore);
        Assert.True(settings.ReduceEffects);

        // Shown again with nothing new: nothing is sent back to the core.
        var sent = h.Core.Sent.Count;
        settings.Deactivate();
        settings.Activate();
        Assert.Equal(sent, h.Core.Sent.Count);
    }
}
