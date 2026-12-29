using Jellyfesh.Core;
using Jellyfesh.Tests.Support;
using Jellyfesh.ViewModels;
using Xunit;

namespace Jellyfesh.Tests;

/// <summary>
/// v0.1.2: Sign In This Device (ADR-0054, docs/sign-in-this-device.md): when the offer opens by itself,
/// what it says, that closing it is Not Now, where it is offered again, and that "Jellyfesh Pro is on."
/// shows only when it is. The rules, the 14 days and what is sent are the core's (its own tests).
/// </summary>
public sealed class SignInDeviceTests
{
    private const long Until = 1_800_000_000_000; // 15 January 2027

    private static readonly ProSignIn Offer = new(Until, Needed: false, Prompt: true, SigningIn: false, Error: null, DevicesInUse: null, CodeNeeded: false);

    private static ProState Pro(ulong version, ProSignIn? offer, bool active = true, CodeState state = CodeState.On) =>
        ProState.Initial with
        {
            Version = version,
            Active = active,
            Source = active ? new ProSource.Code("7K2Q") : new ProSource.None(),
            Code = new ProCodeStatus("7K2Q", state, Until - 86_400_000, null, null, false),
            SignIn = offer,
        };

    /// <summary>An app whose guides have been seen, with a code and the offer.</summary>
    private static (AppHarness H, List<SignInDeviceViewModel> Shown) App(ProSignIn? offer, bool active = true)
    {
        var h = new AppHarness(English.Instance);
        h.Core.State = CoreSnapshot.Initial with { Settings = AppSettings.Default with { WelcomeSeen = true, PluginGuideSeen = true } };
        h.Started();
        var shown = new List<SignInDeviceViewModel>();
        h.App.Pro.SignInRequested += shown.Add;
        h.Emit(new CoreEvent.Pro(Pro(1, offer, active)));
        return (h, shown);
    }

    [Fact]
    public void The_offer_opens_by_itself_once_after_the_guides()
    {
        using var h = new AppHarness(English.Instance).Started();
        List<string> shown = [];
        h.App.Welcome.Requested += () => shown.Add("welcome");
        h.App.Pro.SignInRequested += offer => shown.Add($"sign in, by itself {offer.OpenedByItself}");
        h.Emit(new CoreEvent.Pro(Pro(1, Offer)));

        Assert.Equal(OwnDialog.WelcomeGuide, h.App.ByItself.Next);
        Assert.True(h.App.ByItself.Open());

        // The core's answer to a guide that closed comes a moment later: it does not open again meanwhile.
        while (h.App.ByItself.Open())
        {
        }

        Assert.Equal(("welcome", "sign in, by itself True"), (shown[0], shown[^1]));
        Assert.Equal(OwnDialog.None, h.App.ByItself.Next);

        // Put off: the core stops prompting. Should it ever prompt again, that is a new offer.
        h.Emit(new CoreEvent.Pro(Pro(2, Offer with { Prompt = false })));
        Assert.Equal(OwnDialog.None, h.App.ByItself.Next);
        h.Emit(new CoreEvent.Pro(Pro(3, Offer)));
        Assert.Equal(OwnDialog.SignInDevice, h.App.ByItself.Next);
    }

    [Fact]
    public void Nothing_opens_by_itself_in_a_tests_run_or_without_a_prompt()
    {
        using var h = new AppHarness(English.Instance).Started();
        h.Emit(new CoreEvent.Pro(Pro(1, Offer)));
        Assert.Equal(OwnDialog.None, new ByItself(h.S, automated: true).Next);
        Assert.Equal(OwnDialog.WelcomeGuide, new ByItself(h.S, automated: false).Next);
        h.Emit(new CoreEvent.Settings(AppSettings.Default with { WelcomeSeen = true, PluginGuideSeen = true }));
        Assert.Equal(OwnDialog.SignInDevice, h.App.ByItself.Next);

        // Seen already, or the code is gone: Settings offers it, nothing opens.
        h.Emit(new CoreEvent.Pro(Pro(2, Offer with { Prompt = false })));
        Assert.Equal(OwnDialog.None, h.App.ByItself.Next);
        h.Emit(new CoreEvent.Pro(Pro(3, Offer with { CodeNeeded = true })));
        Assert.Equal(OwnDialog.None, h.App.ByItself.Next);
    }

    [Fact]
    public void It_says_until_when_pro_stays_on_and_sends_nothing_before_the_person_agrees()
    {
        var (h, shown) = App(Offer);
        using var _ = h;
        Assert.True(h.App.ByItself.Open());
        var dialog = Assert.Single(shown);
        var day = TimeZoneInfo.ConvertTime(DateTimeOffset.FromUnixTimeMilliseconds(Until), TimeZoneInfo.Local).ToString("d", English.Instance.Culture);
        Assert.Equal($"Jellyfesh Pro stays on until {day} without it, then pauses until you sign in. Your music and everything else go on as before.", dialog.UntilText);
        Assert.Equal(("Sign In This Device", "Sign In This Device", null), (dialog.Title, dialog.ActionLabel, dialog.ErrorText));
        Assert.StartsWith("If you sign in, the Jellyfesh Pro server keeps", dialog.KeptText, StringComparison.Ordinal);
        Assert.Empty(h.Core.Sent);

        dialog.SignInCommand.Execute(null);
        Assert.Equal([new CoreCommand.SignInDevice()], h.Core.Sent);
        h.Emit(new CoreEvent.Pro(Pro(2, Offer with { SigningIn = true })));
        Assert.Equal("Signing In…", dialog.ActionLabel);
        Assert.False(dialog.SignInCommand.CanExecute(null));

        // It failed: the dialog says why, in Enter Code's words, and offers it again.
        h.Emit(new CoreEvent.Pro(Pro(3, Offer with { Error = CodeError.Limit, DevicesInUse = 3 })));
        Assert.Contains("3", dialog.ErrorText, StringComparison.Ordinal);
        Assert.True(dialog.CanSignIn);
    }

    [Fact]
    public void Closing_it_is_not_now_and_signed_in_it_closes_by_itself()
    {
        var (h, shown) = App(Offer);
        using var _ = h;
        h.App.ByItself.Open();
        shown[0].Closed(); // Not Now, Esc
        Assert.Equal([new CoreCommand.PutOffSignIn()], h.Core.Sent);

        // Again, from Settings › Extensions: this time it is taken.
        h.Emit(new CoreEvent.Pro(Pro(2, Offer with { Needed = true, Prompt = false }, active: false, CodeState.Paused)));
        h.App.Pro.ShowSignInCommand.Execute(null);
        var dialog = shown[^1];
        Assert.False(dialog.OpenedByItself);
        Assert.Equal("Jellyfesh Pro is paused until you sign in. Your music and everything else go on as before.", dialog.UntilText);
        var finished = 0;
        dialog.Finished += () => finished++;
        h.Emit(new CoreEvent.Pro(Pro(3, null)));
        Assert.Equal(1, finished);
        dialog.Closed();
        Assert.Single(h.Core.Sent); // nothing to put off any more
        Assert.Equal("Jellyfesh Pro is on.", Assert.Single(h.App.Notifications.Items).Title);

        // The offer it had stays readable while it fades.
        Assert.Equal("Jellyfesh Pro is paused until you sign in. Your music and everything else go on as before.", dialog.UntilText);
    }

    [Fact]
    public void Without_the_code_enter_code_opens_instead()
    {
        var (h, shown) = App(Offer);
        using var _ = h;
        var codes = 0;
        h.App.Pro.CodeEntryRequested += _ => codes++;
        h.App.ByItself.Open();
        h.Emit(new CoreEvent.Pro(Pro(2, Offer with { CodeNeeded = true })));
        Assert.True(shown[0].NeedsCode);
        shown[0].Closed();
        Assert.Equal([new CoreCommand.PutOffSignIn()], h.Core.Sent);

        h.App.Pro.ShowSignInCommand.Execute(null);
        Assert.Equal((1, 1), (codes, shown.Count));
    }

    [Fact]
    public void Settings_and_the_pro_sheet_offer_it_again()
    {
        var (h, _) = App(null);
        using var __ = h;
        var pro = h.App.Pro;
        Assert.False(pro.OffersSignIn || pro.HasSignInBy);

        pro.Update(Pro(2, Offer with { Prompt = false }));
        Assert.True(pro is { OffersSignIn: true, NeedsSignIn: false, HasSignInBy: true });
        Assert.StartsWith("Pro is on", pro.Status, StringComparison.Ordinal);
        Assert.Matches("^Sign in this device by .+ to keep Pro on.$", pro.SignInByText);

        // Paused for it: the line says so, whatever the last check said.
        var paused = Pro(3, Offer with { Needed = true }, active: false, CodeState.Paused);
        pro.Update(paused with { Code = paused.Code! with { Problem = CodeProblem.Offline } });
        Assert.True(pro is { OffersSignIn: true, NeedsSignIn: true, HasSignInBy: false });
        Assert.Equal("Pro is paused: sign in this device to use your code.", pro.Status);
    }

    [Theory]
    [InlineData(true)]
    [InlineData(false)]
    public void Enter_code_says_that_pro_is_on_only_when_it_is(bool active)
    {
        var (h, _) = App(null);
        using var __ = h;
        var entry = new CodeEntryViewModel(h.S) { Code = "AAAAA-BBBBB-CCCCC-DDDDD" };
        Assert.EndsWith("If the code signs devices in, Jellyfesh asks you first.", entry.SentText, StringComparison.Ordinal);
        var closed = 0;
        entry.Activated += () => closed++;
        entry.ActivateCommand.Execute(null);
        h.Emit(new CoreEvent.Pro(Pro(2, active ? null : Offer with { Needed = true }, active, active ? CodeState.On : CodeState.Paused) with { SignsIn = !active }));
        Assert.Equal(1, closed);
        Assert.Equal(active ? ["Jellyfesh Pro is on."] : [], h.App.Notifications.Items.Select(n => n.Title));
        Assert.Equal(active ? OwnDialog.None : OwnDialog.SignInDevice, h.App.ByItself.Next); // it opens once Enter Code is gone
        if (!active)
        {
            Assert.StartsWith("Entering a code signs this device in", entry.SentText, StringComparison.Ordinal);
        }
    }
}
