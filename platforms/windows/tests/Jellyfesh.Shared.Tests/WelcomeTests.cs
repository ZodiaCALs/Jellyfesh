using Jellyfesh.Core;
using Jellyfesh.Tests.Support;
using Jellyfesh.ViewModels;
using Xunit;

namespace Jellyfesh.Tests;

/// <summary>
/// v0.1.1: the welcome guide (ADR-0042; docs/ui.md "Welcome Guide"): it opens at launch while the
/// core's WelcomeSeen is off (not in a smoke test), says how this build unlocks Pro in the app's
/// words, and closing it sends the settings with it seen, once.
/// </summary>
public sealed class WelcomeTests
{
    [Fact]
    public void Pro_is_unlocked_as_the_build_allows()
    {
        // The direct download (Setup): a code, and the app stores' copies sell Pro there.
        Assert.Equal([WelcomeProLine.Code, WelcomeProLine.StoreCopies], WelcomeViewModel.Lines(ProState.Initial));
        // The Microsoft Store build takes codes and sells Pro.
        Assert.Equal([WelcomeProLine.Code, WelcomeProLine.Store], WelcomeViewModel.Lines(ProState.Initial with { Stores = [ProStore.MicrosoftStore] }));
        Assert.Equal([WelcomeProLine.Store], WelcomeViewModel.Lines(ProState.Initial with { Codes = false, Stores = [ProStore.AppStore] }));
        Assert.Equal([WelcomeProLine.Preview], WelcomeViewModel.Lines(ProState.Initial with { Preview = true }));
    }

    [Fact]
    public void The_guide_opens_at_launch_until_it_is_seen_and_not_in_a_smoke_test()
    {
        Assert.True(WelcomeViewModel.OpensAtLaunch(seen: false, automated: false));
        Assert.False(WelcomeViewModel.OpensAtLaunch(seen: true, automated: false));
        Assert.False(WelcomeViewModel.OpensAtLaunch(seen: false, automated: true));

        using var h = new AppHarness(English.Instance).Started();
        var opened = 0;
        h.App.Welcome.Requested += () => opened++;
        h.App.Welcome.StartIfDue(automated: true);
        Assert.Equal(0, opened);
        h.App.Welcome.StartIfDue(automated: false);
        Assert.Equal(1, opened);

        h.Emit(new CoreEvent.Settings(AppSettings.Default with { WelcomeSeen = true }));
        h.App.Welcome.StartIfDue(automated: false);
        Assert.Equal(1, opened);
        h.App.Welcome.Show(); // Settings › About › Welcome Guide…
        Assert.Equal(2, opened);
    }

    [Fact]
    public void Closing_the_guide_sends_it_seen_once_and_the_lines_have_words()
    {
        using var h = new AppHarness(English.Instance).Started();
        var welcome = h.App.Welcome;
        Assert.False(string.IsNullOrEmpty(welcome.InstallPath));
        Assert.False(welcome.InstallPath.EndsWith(Path.DirectorySeparatorChar));

        welcome.Closed();
        var set = Assert.Single(h.Core.Sent.OfType<CoreCommand.SetSettings>());
        Assert.True(set.Settings.WelcomeSeen);

        h.Emit(new CoreEvent.Settings(AppSettings.Default with { WelcomeSeen = true }));
        welcome.Closed();
        Assert.Single(h.Core.Sent.OfType<CoreCommand.SetSettings>());

        Assert.Equal("Unlock it with a code: Settings › Extensions › Jellyfesh Pro › Enter Code…", welcome.Text(WelcomeProLine.Code));
        Assert.Equal("Pro features are free in this preview build.", welcome.Text(WelcomeProLine.Preview));
        Assert.Equal("App Store and Google Play copies of Jellyfesh sell Pro in their store and take no code.", welcome.Text(WelcomeProLine.StoreCopies));
        Assert.Equal("Buy it in Settings › Extensions › Jellyfesh Pro.", welcome.Text(WelcomeProLine.Store));
    }
}
