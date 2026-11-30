using Jellyfesh.Core;
using Jellyfesh.Tests.Support;
using Jellyfesh.ViewModels;
using Xunit;

namespace Jellyfesh.Tests;

/// <summary>Several accounts per source (ADR-0029 §1; docs/ui.md, "Accounts"): Settings › Sources lists them with their actions.</summary>
public class AccountsTests
{
    private static PluginInfo Plugin(IReadOnlyList<SourceAccount>? accounts, params AuthMethod[] methods) =>
        new("org.netease", "NetEase Cloud Music", "1.0.0", "Someone", PluginBadge.Community, false, ["search"], methods, true,
            accounts?.FirstOrDefault(a => a.Active)?.Name, false, "{}", "{}", null, Accounts: accounts);

    [Fact]
    public void A_source_lists_its_accounts_by_name_the_active_one_checked()
    {
        using var h = new AppHarness(English.Instance).Started();
        var settings = h.App.CreateSettings(_ => null);
        settings.Activate();
        h.Emit(new CoreEvent.Sources(new SourcesState(2, [Plugin([new("a1", "ana", false), new("a2", "ben", true)], AuthMethod.Qr)], [], true)));
        var plugin = Assert.Single(settings.Plugins);
        Assert.Equal([("ana", false), ("ben", true)], plugin.Accounts.Select(a => (a.Name, a.IsActive)));
        Assert.Equal("Sign Out of ana", plugin.Accounts[0].SignOutLabel);
        Assert.True(plugin.HasAccounts && plugin.CanAddAccount);
        Assert.False(plugin.ShowsSignOut); // each account has its own

        // Choosing another account switches to it; the active one sends nothing.
        plugin.Accounts[1].SwitchCommand.Execute(null);
        Assert.DoesNotContain(h.Core.Sent, c => c is CoreCommand.SwitchAccount);
        plugin.Accounts[0].SwitchCommand.Execute(null);
        Assert.Equal(new CoreCommand.SwitchAccount("org.netease", "a1"), h.Core.Sent[^1]);
        plugin.Accounts[1].SignOutCommand.Execute(null);
        Assert.Equal(new CoreCommand.SignOutAccount("org.netease", "a2"), h.Core.Sent[^1]);
    }

    [Fact]
    public void Add_account_runs_the_sources_sign_in_steps_for_a_new_account()
    {
        using var h = new AppHarness(English.Instance).Started();
        var settings = h.App.CreateSettings(_ => null);
        settings.Activate();
        SignInViewModel? flow = null;
        settings.SignInRequested += f => flow = f;
        h.Emit(new CoreEvent.Sources(new SourcesState(2, [Plugin([new("a1", "ana", true)], AuthMethod.Qr, AuthMethod.PasswordExchange)], [], true)));
        var plugin = Assert.Single(settings.Plugins);
        Assert.Equal(2, plugin.AddAccountActions.Count);

        plugin.AddAccountActions[1].Command.Execute(null);
        Assert.NotNull(flow);
        flow!.Begin();
        Assert.Contains(new CoreCommand.AddAccount("org.netease", AuthMethod.PasswordExchange), h.Core.Sent);
    }

    [Fact]
    public void A_sources_own_page_shows_the_active_account_and_its_accounts()
    {
        using var h = new AppHarness(English.Instance).Started();
        h.Emit(new CoreEvent.Sources(new SourcesState(2, [Plugin([new("a1", "ana", false), new("a2", "ben", true)], AuthMethod.Qr)], [], true)));
        var page = h.App.CreateSourceBrowse(new SourceTarget("org.netease", null, "NetEase Cloud Music", null));
        Assert.Equal("Signed in as ben", page.SignedInText);
        Assert.True(page.HasAccounts);
        Assert.Equal([("ana", false), ("ben", true)], page.Accounts.Select(a => (a.Name, a.IsActive)));
        page.Accounts[0].SwitchCommand.Execute(null);
        Assert.Equal(new CoreCommand.SwitchAccount("org.netease", "a1"), h.Core.Sent[^1]);

        SignInViewModel? flow = null;
        page.SignInRequested += f => flow = f;
        Assert.Single(page.AddAccountActions).Command.Execute(null);
        flow!.Begin();
        Assert.Contains(new CoreCommand.AddAccount("org.netease", AuthMethod.Qr), h.Core.Sent);

        // An album's page is not the source's own page.
        var album = h.App.CreateSourceBrowse(new SourceTarget("org.netease", "al1", "Night Swim", ItemKind.Album));
        Assert.False(album.HasAccounts);
        Assert.Equal(string.Empty, album.SignedInText);
    }

    [Fact]
    public void A_core_that_lists_no_accounts_keeps_the_one_sign_out()
    {
        using var h = new AppHarness(English.Instance).Started();
        var settings = h.App.CreateSettings(_ => null);
        settings.Activate();
        var signedIn = Plugin(null, AuthMethod.Qr) with { Account = "ana" };
        h.Emit(new CoreEvent.Sources(new SourcesState(2, [signedIn], [], true)));
        var plugin = Assert.Single(settings.Plugins);
        Assert.False(plugin.HasAccounts || plugin.CanAddAccount);
        Assert.True(plugin.ShowsSignOut);
    }
}
