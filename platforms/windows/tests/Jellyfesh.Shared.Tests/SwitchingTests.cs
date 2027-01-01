using Jellyfesh.Core;
using Jellyfesh.Tests.Support;
using Xunit;

namespace Jellyfesh.Tests;

/// <summary>
/// Faster switching (ADR-0045): the Settings page kept between visits catches up on what changed while it was
/// hidden. How long each switch takes is in <see cref="MovementTests"/>.
/// </summary>
public class SwitchingTests
{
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
