using System.Globalization;
using System.Text.Json;
using Jellyfesh.Core;
using Jellyfesh.Formatting;
using Jellyfesh.Interop;
using Jellyfesh.Tests.Support;
using Jellyfesh.ViewModels;
using Xunit;
using F = Jellyfesh.Ffi;

namespace Jellyfesh.Tests;

/// <summary>
/// Sign-in steps and fields as the plugin describes them (docs/parity.md N10, N11): Jellyfin's
/// Quick Connect code, the plugin's sentence under a QR code, optional fields, help, kinds, and a
/// failure that says the plugin's message alone.
/// </summary>
public class SignInTests
{
    private static readonly Dictionary<string, string> English = new(StringComparer.Ordinal)
    {
        ["SignIn_ScanQr"] = "Scan the code with the {0} app on your phone.",
        ["SignIn_CodeSpoken"] = "Code {0}",
        ["SignIn_Optional"] = "Optional",
        ["SignIn_FailedNoReason"] = "Signing in did not work.",
        ["SignIn_CodeQrScan"] = "Scan with your phone, sign in to {0} there, then approve.",
        ["SignIn_CodeQrReach"] = "Your phone must reach {0} at the same address as this device.",
    };

    [Fact]
    public void Quick_connect_shows_the_code_with_the_plugins_words()
    {
        var (h, flow) = Begin();

        h.Emit(Step(h, new AuthStep.ShowCode("482 913", "In Jellyfin, open Quick Connect and enter this code.", null)));

        Assert.Equal(SignInStage.ShowCode, flow.Stage);
        Assert.Equal("482 913", flow.Code);
        Assert.Equal("In Jellyfin, open Quick Connect and enter this code.", flow.CodeHint);
        Assert.Equal("Code 4 8 2 9 1 3", flow.CodeSpoken);
        Assert.False(flow.IsFinished);
        Assert.False(flow.CanSubmit);

        // The core polls the plugin; approval on the server ends the flow.
        h.Emit(Step(h, new AuthStep.Done("ana")));
        Assert.Equal(SignInStage.Done, flow.Stage);
    }

    [Fact]
    public void A_code_shows_the_qr_code_of_its_page_with_the_shared_words()
    {
        var (h, flow) = Begin();
        const string page = "http://192.168.1.20:8096/web/#/quickconnect?code=482913";

        h.Emit(Step(h, new AuthStep.ShowCode("482 913", "In Jellyfin, open Quick Connect and enter this code.", null, page)));
        Assert.Equal(SignInStage.ShowCode, flow.Stage);
        Assert.True(flow.HasCodeQr);
        Assert.Equal(page, flow.CodeQrData);
        Assert.Equal("Scan with your phone, sign in to Sub there, then approve.", flow.CodeQrScan);
        Assert.Equal("Your phone must reach Sub at the same address as this device.", flow.CodeQrReach);
        var drawn = flow.CodeQr;

        // Each poll repeats the step: the same page is not drawn again.
        h.Emit(Step(h, new AuthStep.ShowCode("482 913", "In Jellyfin, open Quick Connect and enter this code.", null, page)));
        Assert.Same(drawn, flow.CodeQr);

        // A code without a page has no QR code and no words for one.
        h.Emit(Step(h, new AuthStep.ShowCode("105 377", "In Jellyfin, open Quick Connect and enter this code.", null)));
        Assert.False(flow.HasCodeQr);
        Assert.Null(flow.CodeQrData);
        Assert.Equal(string.Empty, flow.CodeQrScan);
        Assert.Equal("105 377", flow.Code);
    }

    [Fact]
    public void A_qr_code_carries_the_plugins_sentence_or_the_shared_one()
    {
        var (h, flow) = Begin();

        h.Emit(Step(h, new AuthStep.ShowQr("https://login.example/q", null, "Open the Example app and scan this.")));
        Assert.Equal("Open the Example app and scan this.", flow.QrHint);

        h.Emit(Step(h, new AuthStep.ShowQr("https://login.example/q2", null)));
        Assert.Equal("Scan the code with the Sub app on your phone.", flow.QrHint);
        Assert.NotNull(flow.Qr);
    }

    [Fact]
    public void Sign_in_waits_for_the_required_fields_only()
    {
        var (h, flow) = Begin();
        h.Emit(Step(h, new AuthStep.AskFields(
        [
            new AuthField("user", "User Name", false, null),
            new AuthField("password", "Password", true, null),
            new AuthField("otp", "One-Time Code", false, null, AuthFieldKind.Number, Required: false),
        ])));

        Assert.False(flow.CanSubmit);
        Assert.False(flow.SubmitCommand.CanExecute(null));
        flow.Fields[0].Value = "ana";
        flow.Fields[1].Value = "   ";
        Assert.False(flow.CanSubmit); // spaces are not a password
        flow.Fields[1].Value = "secret";
        Assert.True(flow.CanSubmit); // the optional code may stay empty
        Assert.True(flow.SubmitCommand.CanExecute(null));

        flow.SubmitCommand.Execute(null);
        var submit = h.Core.LastSent<CoreCommand.SubmitLogin>();
        Assert.Contains(new KeyValuePair<string, string>("otp", string.Empty), submit.Fields);
        Assert.Equal(SignInStage.Waiting, flow.Stage);
        Assert.False(flow.CanSubmit);
    }

    [Theory]
    [InlineData("123456", "123456")]
    [InlineData("12 34-56", "123456")]
    [InlineData("１２３", "123")]
    [InlineData("abc", "")]
    public void A_number_field_keeps_its_digits(string typed, string kept)
    {
        var field = new SignInField(new AuthField("otp", "Code", false, null, AuthFieldKind.Number), Localizer());
        field.Value = typed;
        Assert.Equal(kept, field.Value);
        Assert.Equal("a b", SignInField.Accepted("a b", AuthFieldKind.Text));
    }

    [Fact]
    public void Fields_show_optional_and_the_plugins_help_under_their_label()
    {
        var l = Localizer();
        var email = new SignInField(new AuthField("user", "Email", false, "you@example.com", AuthFieldKind.Email, true, " The address you signed up with "), l);
        var code = new SignInField(new AuthField("otp", "Code", false, null, AuthFieldKind.Number, false, "From your authenticator app"), l);
        var server = new SignInField(new AuthField("server", "Server", false, null, AuthFieldKind.Url, false), l);
        var plain = new SignInField(new AuthField("user", "User Name", false, null), l);
        var cookies = new SignInField(new AuthField("cookies", "Cookies", false, null, AuthFieldKind.CookieHeader), l);

        Assert.Equal("The address you signed up with", email.Note);
        Assert.Equal("you@example.com", email.Placeholder);
        Assert.Equal("Optional · From your authenticator app", code.Note);
        Assert.Equal("Optional", server.Note);
        Assert.Null(plain.Note);
        Assert.True(cookies.IsMultiline);
        Assert.False(plain.IsMultiline);
    }

    [Fact]
    public void A_failed_sign_in_shows_the_message_alone()
    {
        var (h, flow) = Begin();

        h.Emit(Step(h, new AuthStep.Failed("The code has expired. Try again.")));
        Assert.Equal(SignInStage.Failed, flow.Stage);
        Assert.Equal("The code has expired. Try again.", flow.FailureText);

        var (h2, other) = Begin();
        h2.Emit(Step(h2, new AuthStep.Failed(" ")));
        Assert.Equal("Signing in did not work.", other.FailureText);
    }

    [Fact]
    public void A_failure_after_the_wait_ends_the_wait()
    {
        var (h, flow) = Begin();
        h.Emit(Step(h, new AuthStep.ShowQr("https://music.163.com/login?codekey=k&chainId=c", null)));
        h.Emit(Step(h, new AuthStep.Waiting("Scanned. Confirm the sign-in on your phone.")));
        Assert.Equal(SignInStage.Waiting, flow.Stage);
        Assert.False(flow.IsFinished);

        const string why = "NetEase Cloud Music turned the sign-in away with a security check that Jellyfesh cannot show (code 8821).";
        h.Emit(Step(h, new AuthStep.Failed(why)));
        Assert.Equal(SignInStage.Failed, flow.Stage);
        Assert.True(flow.IsFinished);
        Assert.Equal(why, flow.FailureText);

        // A step of another flow (an earlier one, cancelled) changes nothing.
        h.Emit(new CoreEvent.Auth(new AuthUpdate("org.sub", h.Core.LastSentId<CoreCommand.BeginLogin>() + 1, new AuthStep.Waiting("old"))));
        Assert.Equal(SignInStage.Failed, flow.Stage);
    }

    /// <summary>
    /// The dialog that said only "cancelled" (v0.1.1, QQ Music): cancelled while the core prepared
    /// its first step, a dialog could not stop its flow, which went on unseen, and the next dialog
    /// for the source took that flow's last step, the "cancelled" that ends a login a newer one
    /// replaces, for its own; its own QR code never showed. A dialog follows the flow its command
    /// started from the start.
    /// </summary>
    [Fact]
    public void A_dialog_cancelled_before_its_first_step_stops_its_flow_and_the_next_one_ignores_it()
    {
        var (h, closed) = Begin();
        var first = h.Core.LastSentId<CoreCommand.BeginLogin>();
        Assert.Equal(SignInStage.Starting, closed.Stage);
        closed.CancelCommand.Execute(null);
        Assert.Equal(new CoreCommand.CancelLogin("org.sub", first), h.Core.Sent[^1]);
        closed.Dispose();

        var reopened = new SignInViewModel(h.S, closed.Plugin, AuthMethod.Qr);
        reopened.Begin();
        var second = h.Core.LastSentId<CoreCommand.BeginLogin>();
        Assert.NotEqual(first, second);
        // The cancelled flow's steps come late, its last one after the new dialog opened.
        h.Emit(new CoreEvent.Auth(new AuthUpdate("org.sub", first, new AuthStep.ShowQr("https://login.example/old", null))));
        h.Emit(new CoreEvent.Auth(new AuthUpdate("org.sub", first, new AuthStep.Failed("cancelled"))));
        Assert.Equal(SignInStage.Starting, reopened.Stage);
        Assert.False(reopened.IsFinished);

        h.Emit(new CoreEvent.Auth(new AuthUpdate("org.sub", second, new AuthStep.ShowQr("https://login.example/new", null))));
        Assert.Equal(SignInStage.ShowQr, reopened.Stage);
        Assert.Equal("https://login.example/new", reopened.QrData);
    }

    [Fact]
    public void A_form_the_core_could_not_take_ends_the_wait()
    {
        var (h, flow) = Begin();
        h.Emit(Step(h, new AuthStep.AskFields([new AuthField("app-id", "App ID", false, null), new AuthField("private-key", "Private Key", true, null)])));
        flow.Fields[0].Value = "1001";
        flow.Fields[1].Value = "key";
        flow.SubmitCommand.Execute(null);
        Assert.Equal(SignInStage.Waiting, flow.Stage);

        // The flow had ended in the core meanwhile: SubmitLogin fails, and the sheet says so.
        h.Emit(new CoreEvent.CommandFailed(h.Core.LastSentId<CoreCommand.SubmitLogin>(), "there is no login 7 to org.sub in progress"));
        Assert.Equal(SignInStage.Failed, flow.Stage);
        Assert.True(flow.IsFinished);
        Assert.Equal("there is no login 7 to org.sub in progress", flow.FailureText);

        // Another command's failure is not the flow's.
        var (h2, other) = Begin();
        h2.Emit(Step(h2, new AuthStep.Waiting("Signing in…")));
        h2.Emit(new CoreEvent.CommandFailed(999, "something else"));
        Assert.Equal(SignInStage.Waiting, other.Stage);
    }

    [Fact]
    public void Sign_in_steps_map_with_the_code_the_hints_and_the_fields_details()
    {
        using var contract = Contract.Read("ffi-types.json");
        var steps = contract.RootElement.GetProperty("samples").EnumerateArray()
            .Where(s => s.GetProperty("name").GetString() == "Event")
            .Select(s => s.GetProperty("json"))
            .Where(j => j.GetProperty("type").GetString() == "Auth")
            .Select(j => Assert.IsType<CoreEvent.Auth>(FfiMapping.ToModel(j.Deserialize(F.JellyfeshJsonContext.Default.Event)!)).Update.Step)
            .ToList();

        var qr = Assert.Single(steps.OfType<AuthStep.ShowQr>());
        Assert.Equal(("otpauth://x", "Scan with the Example app", 1_700_000_000_000L), (qr.Data, qr.Hint, qr.ExpiresAtMs!.Value));
        var code = Assert.Single(steps.OfType<AuthStep.ShowCode>());
        Assert.Equal(("482 913", "In Example, open Quick Connect"), (code.Code, code.Hint));
        Assert.Null(code.ExpiresAtMs);
        Assert.Equal("http://192.168.1.20:8096/web/#/quickconnect?code=482913", code.Qr);
        var fields = Assert.Single(steps.OfType<AuthStep.AskFields>()).Fields;
        Assert.Equal(
            new AuthField("username", "User name", false, null, AuthFieldKind.Email, true, "The e-mail address you signed up with"),
            fields[0]);
        Assert.Equal(new AuthField("password", "Password", true, "••••", AuthFieldKind.Text, true, null), fields[1]);
        Assert.DoesNotContain(steps, s => s is AuthStep.Failed f && f.Message.Contains("unknown", StringComparison.Ordinal));
    }

    private static (AppHarness Harness, SignInViewModel Flow) Begin()
    {
        var h = new AppHarness(Localizer()).Started();
        var plugin = new PluginInfo(
            "org.sub", "Sub", "1.0.0", "Someone", PluginBadge.Official, false, ["search"],
            [AuthMethod.Qr, AuthMethod.PasswordExchange], true, null, "{}", "{}", null);
        var flow = new SignInViewModel(h.S, plugin, AuthMethod.Qr);
        flow.Begin();
        return (h, flow);
    }

    /// <summary>A step of the flow the last BeginLogin started: the core numbers a flow with its command's id.</summary>
    private static CoreEvent Step(AppHarness h, AuthStep step) =>
        new CoreEvent.Auth(new AuthUpdate("org.sub", h.Core.LastSentId<CoreCommand.BeginLogin>(), step));

    private static TableLocalizer Localizer() => new(English);

    private sealed class TableLocalizer(Dictionary<string, string> table) : ILocalizer
    {
        public CultureInfo Culture => CultureInfo.InvariantCulture;

        public string Get(string key) => table.TryGetValue(key, out var value) ? value : key;
    }
}
