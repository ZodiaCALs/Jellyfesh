using Jellyfesh.Core;
using Jellyfesh.Tests.Support;
using Jellyfesh.ViewModels;
using Xunit;

namespace Jellyfesh.Tests;

/// <summary>Settings › Sources › Proxy (docs/proxy.md): what a field has goes to the core when it is left.</summary>
public class ProxyTests
{
    private static (AppHarness, ProxyViewModel) Page(ProxySettings? proxy = null)
    {
        var h = new AppHarness(English.Instance);
        h.Started();
        var settings = h.App.CreateSettings(_ => null);
        settings.Activate();
        h.Emit(new CoreEvent.Settings(AppSettings.Default with { Proxy = proxy ?? new ProxySettings() }));
        return (h, settings.Proxy);
    }

    private static ProxySettings Sent(AppHarness h) => h.Core.LastSent<CoreCommand.SetSettings>().Settings.Proxy!;

    [Fact]
    public void A_choice_is_sent_at_once_and_following_the_core_sends_nothing()
    {
        var (h, proxy) = Page(new ProxySettings(ProxyMode.None));
        Assert.Equal(1, proxy.ModeIndex);
        Assert.False(proxy.IsCustom);
        Assert.Empty(h.Core.Sent);

        proxy.ModeIndex = 2;
        Assert.True(proxy.IsCustom);
        Assert.Equal(new ProxySettings(ProxyMode.Custom), Sent(h));
    }

    [Fact]
    public void An_address_is_sent_when_the_field_is_left_and_comes_back_put_right()
    {
        var (h, proxy) = Page(new ProxySettings(ProxyMode.Custom));
        proxy.Address = "htt";
        Assert.True(proxy.AddressIsWrong);
        proxy.Address = " http://ada:word@127.0.0.1:7890 ";
        Assert.False(proxy.AddressIsWrong);
        Assert.Empty(h.Core.Sent); // not with each key

        proxy.CommitCommand.Execute(null);
        Assert.Equal("http://ada:word@127.0.0.1:7890", Sent(h).Address);

        h.Emit(new CoreEvent.Settings(AppSettings.Default with { Proxy = new(ProxyMode.Custom, "http://127.0.0.1:7890", "ada", HasPassword: true) }));
        Assert.Equal(("http://127.0.0.1:7890", "ada", true), (proxy.Address, proxy.Name, proxy.HasPassword));
        Assert.Equal("••••••••", proxy.PasswordHint);

        var sent = h.Core.Sent.Count;
        proxy.CommitCommand.Execute(null); // left again, with nothing typed
        Assert.Equal(sent, h.Core.Sent.Count);
    }

    /// <summary>A blank address counts as System: no message under it.</summary>
    [Fact]
    public void A_blank_address_is_not_called_wrong()
    {
        var (_, proxy) = Page(new ProxySettings(ProxyMode.Custom));
        proxy.Address = "  ";
        Assert.False(proxy.AddressIsWrong);
    }

    [Fact]
    public void What_is_being_typed_stays_when_the_settings_change_meanwhile()
    {
        var (h, proxy) = Page(new ProxySettings(ProxyMode.Custom, "http://127.0.0.1:1"));
        proxy.Address = "http://127.0.0.1:78";
        h.Emit(new CoreEvent.Settings(AppSettings.Default with { ShowLyricsBar = false, Proxy = new(ProxyMode.Custom, "http://127.0.0.1:1") }));
        Assert.Equal("http://127.0.0.1:78", proxy.Address);
    }

    [Fact]
    public void The_password_goes_on_its_own_after_the_name_it_is_for_and_is_never_shown()
    {
        var (h, proxy) = Page(new ProxySettings(ProxyMode.Custom, "http://127.0.0.1:7890"));
        Assert.Equal("Optional", proxy.PasswordHint);
        proxy.Password = "word";
        proxy.CommitCommand.Execute(null);
        Assert.Empty(h.Core.Sent); // without a name the core would keep none: it waits
        Assert.Equal("word", proxy.Password);

        proxy.Name = "ada";
        proxy.CommitCommand.Execute(null);
        Assert.Collection(
            h.Core.Sent,
            c => Assert.Equal("ada", Assert.IsType<CoreCommand.SetSettings>(c).Settings.Proxy!.Name),
            c => Assert.Equal("word", Assert.IsType<CoreCommand.SetProxyPassword>(c).Password));
        Assert.Equal((string.Empty, true), (proxy.Password, proxy.HasPassword));
    }

    [Fact]
    public void A_kept_password_is_forgotten_by_backspace_in_its_field()
    {
        var (h, proxy) = Page(new ProxySettings(ProxyMode.Custom, "http://127.0.0.1:7890", "ada", HasPassword: true));
        proxy.ForgetPasswordCommand.Execute(null);
        Assert.Equal(string.Empty, h.Core.LastSent<CoreCommand.SetProxyPassword>().Password);
        Assert.False(proxy.HasPassword);
        proxy.ForgetPasswordCommand.Execute(null);
        Assert.Single(h.Core.Sent);
    }
}
