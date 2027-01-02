using Jellyfesh.Core;
using Jellyfesh.Formatting;
using Jellyfesh.Tests.Support;
using Jellyfesh.ViewModels;
using Xunit;

namespace Jellyfesh.Tests;

/// <summary>
/// v0.2.0: Jellyfesh Pro accounts (ADR-0057; docs/accounts.md): what the sheets send and when they close, that a device goes
/// for this PC in both forms, what the app says of each state and of each thing that failed, and what Settings offers. The
/// rules are the core's (its own tests).
/// </summary>
public sealed class AccountTests
{
    private const long Now = 1_800_000_000_000; // 15 January 2027
    private const long Day = 86_400_000;

    private static readonly ProAccount Mika = new("mika.sato", AccountState.On, Now - Day, null, null, null, Devices: 2, Limit: 3, FromCode: false, TemporaryPassword: false);

    private static readonly AccountDevice[] Devices =
    [
        new("b", "windows", "Windows 11", "Surface Laptop 5", "0.2.0", Now - (9 * Day), Now - (3 * 3_600_000), ThisDevice: false),
        new("a", "windows", "Windows 11", "ThinkPad X1", "0.2.0", Now - (2 * Day), Now - (5 * 3_600_000), ThisDevice: true),
        new("c", "android", "", "", "", Now - (90 * Day), Now - (40 * Day), ThisDevice: false),
    ];

    private static ProState Pro(ulong version, ProAccount? account = null, AccountTask? task = null, AccountError? error = null, IReadOnlyList<AccountDevice>? devices = null) =>
        ProState.Initial with
        {
            Version = version,
            Accounts = true,
            Account = account,
            Active = account?.State is AccountState.On or AccountState.Unchecked,
            Source = account?.State is AccountState.On or AccountState.Unchecked ? new ProSource.Account(account.Name) : new ProSource.None(),
            AccountTask = task,
            AccountError = error,
            AccountDevices = devices,
        };

    private static (AppHarness H, List<AccountSignInViewModel> Sheets) App(ProState state)
    {
        var h = new AppHarness(English.Instance).Started();
        h.Emit(new CoreEvent.Pro(state));
        var sheets = new List<AccountSignInViewModel>();
        h.App.Pro.AccountSignInRequested += sheets.Add;
        return (h, sheets);
    }

    private static string Short(long ms) => TimeZoneInfo.ConvertTime(DateTimeOffset.FromUnixTimeMilliseconds(ms), TimeZoneInfo.Local).ToString("d", English.Instance.Culture);

    // ---- signing in ----

    [Fact]
    public void The_sheet_looks_for_the_server_keeps_what_was_typed_and_closes_once_signed_in()
    {
        var (h, sheets) = App(Pro(1));
        using var _ = h;
        h.App.Pro.SignInAccountCommand.Execute(null);
        var sheet = Assert.Single(sheets);
        var closed = 0;
        sheet.Finished += () => closed++;
        Assert.Equal([new CoreCommand.LookForAccounts()], h.Core.Sent); // nothing about the person
        Assert.Equal(("Sign In to Jellyfesh Pro", "Sign In", false), (sheet.Title, sheet.ActionLabel, sheet.CanGo));

        sheet.Name = " mika.sato ";
        Assert.False(sheet.CanGo);
        sheet.Password = "correct horse";
        sheet.GoCommand.Execute(null);
        Assert.Equal(new CoreCommand.SignInAccount(" mika.sato ", "correct horse"), h.Core.Sent[^1]);
        Assert.Equal(("Signing In…", false), (sheet.ActionLabel, sheet.CanGo)); // also before the core has begun

        h.Emit(new CoreEvent.Pro(Pro(2, task: AccountTask.SigningIn)));
        Assert.True(sheet.IsWorking);
        h.Emit(new CoreEvent.Pro(Pro(3, error: AccountError.Wrong)));
        Assert.Equal(("That name or password isn’t right.", "correct horse", 0), (sheet.Error, sheet.Password, closed));

        // Typing takes the error away, once: the core is asked to forget it.
        sheet.Password = "correct horse battery";
        sheet.Password = "correct horse battery staple";
        Assert.Null(sheet.Error);
        Assert.Single(h.Core.Sent, c => c is CoreCommand.ForgetAccountError);
        h.Emit(new CoreEvent.Pro(Pro(4)));

        sheet.GoCommand.Execute(null);
        h.Emit(new CoreEvent.Pro(Pro(5, task: AccountTask.SigningIn)));
        h.Emit(new CoreEvent.Pro(Pro(6, Mika)));
        Assert.Equal(1, closed);
        Assert.Equal("Jellyfesh Pro is on.", Assert.Single(h.App.Notifications.Items).Title);
        sheet.Closed();
        Assert.Single(h.Core.Sent, c => c is CoreCommand.ForgetAccountError); // nothing went wrong last
    }

    [Fact]
    public void An_account_without_pro_says_so()
    {
        var (h, sheets) = App(Pro(1));
        using var _ = h;
        h.App.Pro.SignInAccountCommand.Execute(null);
        (sheets[0].Name, sheets[0].Password) = ("mika.sato", "correct horse");
        sheets[0].GoCommand.Execute(null);
        h.Emit(new CoreEvent.Pro(Pro(2, Mika with { State = AccountState.NoPro })));
        Assert.Equal("Signed in as mika.sato. This account has no Pro yet.", Assert.Single(h.App.Notifications.Items).Title);
    }

    [Fact]
    public void What_the_look_up_finds_is_said_and_an_account_that_is_there_already_closes_nothing()
    {
        var (h, sheets) = App(Pro(1, Mika with { State = AccountState.SignedOut }));
        using var _ = h;
        h.App.Pro.SignInAccountCommand.Execute(null);
        var closed = 0;
        sheets[0].Finished += () => closed++;
        Assert.Equal("mika.sato", sheets[0].Name); // signed out from elsewhere: the same account again
        h.Emit(new CoreEvent.Pro(Pro(2, Mika with { State = AccountState.SignedOut }, error: AccountError.NoServer)));
        Assert.Equal(("Accounts aren’t set up yet. Enter a code instead.", 0), (sheets[0].Error, closed));
        sheets[0].Closed();
        Assert.Equal(new CoreCommand.ForgetAccountError(), h.Core.Sent[^1]);

        // Enter Code follows once the sheet has gone.
        h.App.Pro.SignInAccountCommand.Execute(null);
        sheets[1].Finished += () => closed++;
        Assert.True(sheets[1].OffersCode);
        sheets[1].EnterCodeInsteadCommand.Execute(null);
        Assert.Equal((true, 1), (sheets[1].WantsCode, closed));
    }

    [Fact]
    public void A_failure_the_slice_has_no_word_for_is_said_as_the_command_says_it()
    {
        var (h, sheets) = App(Pro(1));
        using var _ = h;
        h.App.Pro.SignInAccountCommand.Execute(null);
        (sheets[0].Name, sheets[0].Password) = ("mika.sato", "correct horse");
        sheets[0].GoCommand.Execute(null);
        h.Emit(new CoreEvent.CommandFailed(h.Core.LastSentId<CoreCommand.SignInAccount>(), "no"));
        Assert.Equal(("no", false), (sheets[0].Error, sheets[0].IsWorking));
        Assert.Empty(h.App.Notifications.Items); // it is said once
    }

    // ---- making an account, and too many devices ----

    [Fact]
    public void Making_an_account_asks_for_a_code_as_the_server_wants_it()
    {
        var (h, sheets) = App(Pro(1));
        using var _ = h;
        h.App.Pro.SignInAccountCommand.Execute(null);
        var sheet = sheets[0];
        (sheet.Name, sheet.Password) = ("mika.sato", "correct horse");
        Assert.True(sheet.OffersAccount); // while the server has not said who makes them
        sheet.MakeInsteadCommand.Execute(null);
        Assert.Equal(("Make an Account", "Make an Account", "Code (Optional)"), (sheet.Title, sheet.ActionLabel, sheet.CodeLabel));
        Assert.Equal(("3 to 64 letters, numbers and . _ - @ +, without spaces.", "At least 8 characters."), (sheet.NameNote, sheet.PasswordNote));
        Assert.True(sheet is { CanGo: true, AsksForCode: true, CodeJoins: false, OffersAccount: false, OffersCode: false });

        h.Emit(new CoreEvent.Pro(Pro(2) with { SignUp = SignUp.WithCode }));
        Assert.Equal(("Code", false), (sheet.CodeLabel, sheet.CanGo));
        sheet.Code = " ABCDE-FGHJK ";
        sheet.GoCommand.Execute(null);
        Assert.Equal(new CoreCommand.MakeAccount("mika.sato", "correct horse", "ABCDE-FGHJK"), h.Core.Sent[^1]);
        h.Emit(new CoreEvent.Pro(Pro(3, task: AccountTask.Making) with { SignUp = SignUp.WithCode }));
        Assert.Equal("Making the Account…", sheet.ActionLabel);
        Assert.False(sheet.BackCommand.CanExecute(null));

        // A code that is kept here goes along by itself.
        h.Emit(new CoreEvent.Pro(Pro(4) with { SignUp = SignUp.WithCode, Code = new ProCodeStatus("7K2Q", CodeState.On, Now, null, null, false) }));
        Assert.True(sheet is { AsksForCode: false, CodeJoins: true, CanGo: true });
        sheet.GoCommand.Execute(null);
        Assert.Equal(new CoreCommand.MakeAccount("mika.sato", "correct horse"), h.Core.Sent[^1]);

        sheet.BackCommand.Execute(null);
        h.Emit(new CoreEvent.Pro(Pro(5) with { SignUp = SignUp.Closed }));
        Assert.False(sheet.OffersAccount); // only the seller makes them
    }

    [Fact]
    public void Another_device_goes_for_this_one_after_making_the_account_too()
    {
        var (h, sheets) = App(Pro(1));
        using var _ = h;
        h.App.Pro.SignInAccountCommand.Execute(null);
        var sheet = sheets[0];
        (sheet.Name, sheet.Password) = ("mika.sato", "correct horse");
        sheet.MakeInsteadCommand.Execute(null);
        sheet.GoCommand.Execute(null);
        h.Emit(new CoreEvent.Pro(Pro(2, task: AccountTask.Making)));
        h.Emit(new CoreEvent.Pro(Pro(3, error: AccountError.Limit, devices: [Devices[0], Devices[2]])));

        // The account was made: what goes on is signing in to it, never making it again.
        Assert.Equal(AccountForm.SignIn, sheet.Form);
        Assert.Equal("This account is signed in on as many devices as it allows (2). Choose one to sign out:", sheet.Error);
        Assert.Equal(["b", "c"], sheet.Devices.Select(d => d.Id));
        sheet.SignOutAndInCommand.Execute(sheet.Devices[1]);
        Assert.Equal(new CoreCommand.SignInAccount("mika.sato", "correct horse", "c"), h.Core.Sent[^1]);
        Assert.Equal((true, 0), (sheet.IsWorking, sheet.Devices.Count(d => d.IsThisDevice)));
    }

    [Fact]
    public void A_password_is_in_no_text_of_a_command()
    {
        foreach (var command in new CoreCommand[]
        {
            new CoreCommand.SignInAccount("mika", "horse"), new CoreCommand.MakeAccount("mika", "horse", "stable"), new CoreCommand.ChangeAccountPassword("horse", "stable"), new CoreCommand.DeleteAccount("horse"),
        })
        {
            Assert.DoesNotContain("horse", command.ToString(), StringComparison.Ordinal);
            Assert.DoesNotContain("stable", command.ToString(), StringComparison.Ordinal);
        }
    }

    // ---- Your Account ----

    [Fact]
    public void Your_account_lists_its_devices_this_one_first_and_signs_them_out()
    {
        var (h, _) = App(Pro(1, Mika));
        using var __ = h;
        AccountViewModel? account = null;
        h.App.Pro.AccountRequested += a => account = a;
        h.App.Pro.OpenAccountCommand.Execute(null);
        Assert.Equal([new CoreCommand.LoadAccountDevices()], h.Core.Sent);
        Assert.Equal("Devices (2 of 3)", account!.DevicesTitle); // as the last check said, until they are listed
        h.Emit(new CoreEvent.Pro(Pro(2, Mika, AccountTask.LoadingDevices)));
        Assert.True(account.IsListing);
        h.Emit(new CoreEvent.Pro(Pro(3, Mika, devices: Devices)));
        Assert.Equal(("Devices (3 of 3)", false), (account.DevicesTitle, account.IsListing));
        Assert.Equal(["a", "b", "c"], account.Devices.Select(d => d.Id));
        Assert.Equal(("ThinkPad X1 · Windows 11", "This Device", true), (account.Devices[0].Name, account.Devices[0].Detail, account.Devices[0].IsThisDevice));

        account.SignOutDeviceCommand.Execute(account.Devices[0]);
        Assert.Single(h.Core.Sent); // this one leaves with Sign Out… in Settings
        account.SignOutDeviceCommand.Execute(account.Devices[1]);
        Assert.Equal(new CoreCommand.SignOutAccountDevices("b"), h.Core.Sent[^1]);
        account.SignOutOthersCommand.Execute(null);
        Assert.Equal(new CoreCommand.SignOutAccountDevices(), h.Core.Sent[^1]);
        h.Emit(new CoreEvent.Pro(Pro(4, Mika, error: AccountError.Offline, devices: Devices)));
        Assert.Equal("Couldn’t sign in: connect to the internet and try again.", account.Error);

        // Signed out from elsewhere meanwhile: Settings says it.
        var closed = 0;
        account.Finished += () => closed++;
        h.Emit(new CoreEvent.Pro(Pro(5, Mika with { State = AccountState.SignedOut })));
        Assert.Equal((1, true), (closed, account.IsOver));
        Assert.Equal("Devices (3 of 3)", account.DevicesTitle); // it keeps its words while it closes
    }

    [Fact]
    public void Another_password_is_said_beside_its_fields()
    {
        var made = Mika with { TemporaryPassword = true };
        var (h, _) = App(Pro(1, made));
        using var __ = h;
        AccountViewModel? account = null;
        h.App.Pro.AccountRequested += a => account = a;
        Assert.True(h.App.Pro.HasTemporaryPassword);
        h.App.Pro.ChangePasswordCommand.Execute(null);
        Assert.True(account!.IsChanging);
        Assert.False(account.IsTemporary || account.CanChange);
        (account.Current, account.New) = ("made for you", "short");
        account.ChangeCommand.Execute(null);
        Assert.Equal(new CoreCommand.ChangeAccountPassword("made for you", "short"), h.Core.Sent[^1]);
        h.Emit(new CoreEvent.Pro(Pro(2, made, error: AccountError.Password)));
        Assert.Equal(("Use at least 8 characters for the password.", null, true), (account.PasswordError, account.Error, account.IsChanging));

        account.New = "long enough";
        h.Emit(new CoreEvent.Pro(Pro(3, made)));
        account.ChangeCommand.Execute(null);
        h.Emit(new CoreEvent.Pro(Pro(4, made, AccountTask.ChangingPassword)));
        Assert.True(account.IsWorking);
        h.Emit(new CoreEvent.Pro(Pro(5, Mika)));
        Assert.Equal((false, true, "", ""), (account.IsChanging, account.IsChanged, account.Current, account.New));
    }

    [Fact]
    public void The_account_ends_with_its_password_and_the_question_stays_until_it_is_gone()
    {
        var (h, _) = App(Pro(1, Mika));
        using var __ = h;
        AccountViewModel? account = null;
        h.App.Pro.AccountRequested += a => account = a;
        h.App.Pro.OpenAccountCommand.Execute(null);
        DeleteAccountViewModel? question = null;
        account!.DeletionAsked += q => question = q;
        account.DeleteCommand.Execute(null);
        Assert.Equal(("Delete the Account “mika.sato”?", false), (question!.Title, question.CanDelete));
        question.Password = "correct horse";
        question.DeleteCommand.Execute(null);
        Assert.Equal(new CoreCommand.DeleteAccount("correct horse"), h.Core.Sent[^1]);
        h.Emit(new CoreEvent.Pro(Pro(2, Mika, AccountTask.Deleting)));
        h.Emit(new CoreEvent.Pro(Pro(3, Mika, error: AccountError.Wrong)));
        Assert.Equal(("That name or password isn’t right.", true), (question.Error, question.CanDelete));

        var closed = 0;
        question.Finished += () => closed++;
        question.DeleteCommand.Execute(null);
        h.Emit(new CoreEvent.Pro(Pro(4)));
        Assert.Equal((1, true), (closed, account.IsOver)); // and Your Account does not come back
    }

    // ---- Settings ----

    [Theory]
    [InlineData(AccountState.On, false)]
    [InlineData(AccountState.NoPro, true)]
    [InlineData(AccountState.Checking, true)]
    [InlineData(AccountState.Unchecked, true)]
    [InlineData(AccountState.Paused, true)]
    [InlineData(AccountState.Expired, true)]
    [InlineData(AccountState.SignedOut, false)]
    public void Settings_offers_what_an_account_can_have(AccountState state, bool checksAgain)
    {
        var (h, _) = App(Pro(1, Mika with { State = state }));
        using var __ = h;
        var pro = h.App.Pro;
        Assert.Equal(checksAgain, pro.CanCheckAgain);
        Assert.Equal(state == AccountState.Checking, pro.IsChecking);
        Assert.Equal(state == AccountState.SignedOut, pro.CanSignInAccount); // again
        Assert.Equal(state != AccountState.SignedOut, pro.CanOpenAccount);
        Assert.True(pro.HasAccount);
        Assert.Equal(state is not (AccountState.On or AccountState.Unchecked), pro.CanEnterCode); // it joins the account
        Assert.Equal(pro.CanEnterCode, pro.HasSentText);
    }

    [Fact]
    public void Without_an_account_signing_in_is_offered_where_the_build_has_accounts()
    {
        var (h, _) = App(Pro(1));
        using var __ = h;
        Assert.True(h.App.Pro is { CanSignInAccount: true, CanEnterCode: true, HasAccount: false, CanOpenAccount: false });
        Assert.Equal("AI Lyrics, AI Sorting and Customize are part of Jellyfesh Pro.", h.App.Pro.Status);
        foreach (var other in new[] { Pro(2) with { Accounts = false }, Pro(3) with { Preview = true }, Pro(4) with { Active = true, Source = new ProSource.Purchased(ProStore.MicrosoftStore) }, Pro(5) with { Active = true } })
        {
            h.App.Pro.Update(other);
            Assert.False(h.App.Pro.CanSignInAccount);
        }
    }

    [Fact]
    public void A_code_beside_an_account_has_its_own_line()
    {
        var code = new ProCodeStatus("7K2Q", CodeState.On, Now - Day, null, null, false);
        var (h, _) = App(Pro(1, Mika with { State = AccountState.NoPro }) with { Code = code, Active = true, Source = new ProSource.Code("7K2Q") });
        using var __ = h;
        var pro = h.App.Pro;
        Assert.Equal("Signed in as mika.sato. This account has no Pro yet.", pro.Status);
        Assert.StartsWith("Pro is on · code …-7K2Q", pro.CodeText, StringComparison.Ordinal);
        Assert.True(pro is { CanRemoveCode: true, CanEnterCode: false });
    }

    [Theory]
    [InlineData(true)]
    [InlineData(false)]
    public async Task Sign_out_asks_first(bool agrees)
    {
        var (h, _) = App(Pro(1, Mika));
        using var __ = h;
        h.Platform.Confirm = agrees;
        await h.App.Pro.SignOutAccountCommand.ExecuteAsync(null);
        Assert.Equal(("Sign Out of “mika.sato”?", "Pro features stop on this device until you sign in again. Your music stays.", "Sign Out"), Assert.Single(h.Platform.Asked));
        Assert.Equal(agrees ? [new CoreCommand.LeaveAccount()] : [], h.Core.Sent);
    }

    // ---- the words ----

    [Fact]
    public void The_line_says_how_the_account_stands()
    {
        var l = English.Instance;
        string Line(ProAccount account) => ProWords.AccountLine(account, l, DateTimeOffset.FromUnixTimeMilliseconds(Now), TimeZoneInfo.Local);
        Assert.Equal("Signed in as mika.sato · Pro is on · checked today", Line(Mika with { CheckedAtMs = Now }));
        Assert.Equal($"Signed in as mika.sato · Pro is on · checked {Short(Now - Day)}", Line(Mika));
        Assert.Equal("Signed in as mika.sato. This account has no Pro yet.", Line(Mika with { State = AccountState.NoPro }));
        Assert.Equal("Checking your account…", Line(Mika with { State = AccountState.Checking }));
        Assert.Equal($"Couldn’t check your account; Pro stays on until {Short(Now + Day)}.", Line(Mika with { State = AccountState.Unchecked, UntilMs = Now + Day }));
        var paused = Mika with { State = AccountState.Paused };
        Assert.Equal("Pro is paused: connect to the internet so Jellyfesh can check your account.", Line(paused with { Problem = CodeProblem.Offline }));
        Assert.Equal("Pro is paused: the Jellyfesh Pro server didn’t answer. Try again later.", Line(paused with { Problem = CodeProblem.Unavailable }));
        Assert.Equal("Pro is paused: the server’s answer couldn’t be verified. Update Jellyfesh, then try again.", Line(paused with { Problem = CodeProblem.Invalid }));
        Assert.Equal($"Signed in as mika.sato. Pro of this account ended on {Short(Now - 1)}.", Line(Mika with { State = AccountState.Expired, ExpiresMs = Now }));
        Assert.Equal("This device was signed out of mika.sato, so Pro is off. Sign in again to use it here.", Line(Mika with { State = AccountState.SignedOut }));

        // The day of the last moment it works, while it works; and why Check Again brought nothing.
        Assert.Equal($"Pro of this account works until {Short(Now - 1)}.", ProWords.AccountEnd(Mika with { ExpiresMs = Now }, l, TimeZoneInfo.Local));
        Assert.Null(ProWords.AccountEnd(Mika with { State = AccountState.Expired, ExpiresMs = Now }, l, TimeZoneInfo.Local));
        Assert.Equal("Couldn’t sign in: connect to the internet and try again.", ProWords.AccountProblem(Mika with { State = AccountState.NoPro, Problem = CodeProblem.Offline }, l));
        Assert.Null(ProWords.AccountProblem(paused with { Problem = CodeProblem.Offline }, l));
    }

    [Fact]
    public void Everything_that_can_fail_has_its_words()
    {
        var l = English.Instance;
        var all = Enum.GetValues<AccountError>();
        Assert.Equal(all.Length, all.Select(e => ProWords.AccountErrorText(e, l)).Distinct().Count());
        Assert.Equal("Too many tries. Try again in 9 minutes.", ProWords.AccountErrorText(AccountError.TooManyTries, l, waitMs: 8 * 60_000 + 1)); // rounded up
        Assert.Equal("Too many tries. Try again in a minute.", ProWords.AccountErrorText(AccountError.TooManyTries, l, waitMs: 1));
        Assert.Equal("This code belongs to another account. Sign in to that one.", ProWords.CodeErrorText(CodeError.Taken, l));
    }

    [Fact]
    public void A_device_is_named_by_what_is_known_of_it()
    {
        var rows = ProWords.DeviceRows(Devices, English.Instance, DateTimeOffset.FromUnixTimeMilliseconds(Now));
        Assert.Equal(new AccountDeviceRow("b", "IconDeviceComputer", "Surface Laptop 5 · Windows 11", "Jellyfesh 0.2.0 · last used 3 hours ago", false), rows[1]);
        Assert.Equal(new AccountDeviceRow("c", "IconDevicePhone", "Android", "Jellyfesh · last used 40 days ago", false), rows[2]);
        var now = ProWords.DeviceRows([Devices[0] with { LastMs = Now + 5000 }], English.Instance, DateTimeOffset.FromUnixTimeMilliseconds(Now)); // its clock is ahead
        Assert.Equal("Jellyfesh 0.2.0 · last used just now", now[0].Detail);
        Assert.Equal("Devices", ProWords.DevicesTitle(Mika with { Limit = null }, 2, English.Instance));
    }
}
