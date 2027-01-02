using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Jellyfesh.Core;
using Jellyfesh.Formatting;
using Jellyfesh.Services;

namespace Jellyfesh.ViewModels;

/// <summary>How a purchase in the Store ended.</summary>
public enum ProPurchase
{
    /// <summary>Bought now (the Store's licence follows to the core).</summary>
    Bought,

    /// <summary>The person owned it already.</summary>
    AlreadyOwned,

    /// <summary>The person closed the Store's dialog.</summary>
    Cancelled,

    /// <summary>The Store could not be reached or failed.</summary>
    Failed,
}

/// <summary>
/// The Microsoft Store glue of a Store build (ADR-0021 §4): it reads the Pro add-on's price and
/// licence and reports the licence to the core with SetStoreEntitlement. Other builds have none.
/// </summary>
public interface IProStore
{
    /// <summary>The price to show ("4,99 €"), or null when the Store did not say.</summary>
    Task<string?> PriceAsync();

    /// <summary>Opens the Store's purchase dialog for Jellyfesh Pro.</summary>
    Task<ProPurchase> BuyAsync();

    /// <summary>Reads the Store's licences again and reports them to the core (Restore Purchases).</summary>
    Task RestoreAsync();
}

/// <summary>
/// Pro's words (docs/ui.md "Settings"; ADR-0032 §5): the status line for the Pro slice, and why Enter
/// Code refused a code. "Today" is the calendar day of <c>now</c> in <c>zone</c>; dates are the
/// localizer's culture's short date.
/// </summary>
public static partial class ProWords
{
    public static string Status(ProState state, ILocalizer l, DateTimeOffset now, TimeZoneInfo zone)
    {
        switch (state.Source)
        {
            case ProSource.Preview:
                return l.Get("Pro_Preview");
            case ProSource.Purchased:
                return l.Get("Pro_Purchased");
        }

        if (state.Preview)
        {
            return l.Get("Pro_Preview");
        }

        // Who is signed in comes first (ADR-0057); a code beside the account has its own line (CodeLine).
        return state.Account is { } account ? AccountLine(account, l, now, zone) : CodeLine(state, l, now, zone) ?? l.Get("Pro_Inactive");
    }

    /// <summary>What the checks said of the code that is kept; null without one.</summary>
    public static string? CodeLine(ProState state, ILocalizer l, DateTimeOffset now, TimeZoneInfo zone)
    {
        if (state.Code is not { } code)
        {
            return null;
        }

        // Whatever the last check said: signing in is what turns Pro on again (ADR-0054).
        if (state.SignIn is { Needed: true })
        {
            return l.Get("Pro_PausedSignIn");
        }

        return code.State switch
        {
            CodeState.On when code.SignedIn && SameDay(code.CheckedAtMs, now, zone) => l.Format("Pro_CodeSignedInToday", code.Suffix),
            CodeState.On when code.SignedIn => l.Format("Pro_CodeSignedIn", code.Suffix, Date(code.CheckedAtMs, l, zone)),
            CodeState.On when SameDay(code.CheckedAtMs, now, zone) => l.Format("Pro_CodeOnToday", code.Suffix),
            CodeState.On => l.Format("Pro_CodeOn", code.Suffix, Date(code.CheckedAtMs, l, zone)),
            CodeState.Checking => l.Get("Pro_CodeChecking"),
            CodeState.Unchecked => l.Format("Pro_CodeUnchecked", Date(code.UntilMs ?? code.CheckedAtMs, l, zone)),
            CodeState.Paused => code.Problem switch
            {
                CodeProblem.Unavailable => l.Get("Pro_PausedUnavailable"),
                CodeProblem.Invalid => l.Get("Pro_PausedInvalid"),
                _ => l.Get("Pro_PausedOffline"),
            },
            CodeState.Expired => l.Format("Pro_CodeExpired", Date((code.ExpiresMs ?? code.CheckedAtMs + 1) - 1, l, zone)),
            CodeState.SignedOut => l.Get("Pro_CodeSignedOut"),
            _ => l.Get("Pro_CodeRemoved"),
        };
    }

    /// <summary>
    /// The line under the status while a code with an expiry works (ADR-0043 §4): "This code works
    /// until {date}.", the day of the last moment it works; null otherwise.
    /// </summary>
    public static string? Expiry(ProState state, ILocalizer l, TimeZoneInfo zone)
    {
        if (state.Preview || state.Source is ProSource.Purchased || state.Code is not { ExpiresMs: { } expires } code)
        {
            return null;
        }

        return code.State is CodeState.On or CodeState.Checking or CodeState.Unchecked or CodeState.Paused
            ? l.Format("Pro_CodeWorksUntil", Date(expires - 1, l, zone))
            : null;
    }

    /// <summary>
    /// The line under the status while this PC should sign in and Pro is still on (ADR-0054): "Sign in this
    /// device by {date} to keep Pro on."; null otherwise.
    /// </summary>
    public static string? SignInBy(ProState state, ILocalizer l, TimeZoneInfo zone) =>
        state.SignIn is { Needed: false } offer ? l.Format("Pro_SignInBy", Date(offer.UntilMs, l, zone)) : null;

    /// <summary>What entering a code sends (ADR-0043 §7); null in Preview builds and builds that take no codes.</summary>
    public static string? Sent(ProState state, ILocalizer l) =>
        state.Preview || !state.Codes ? null : l.Get(state.SignsIn ? "Pro_SentServer" : "Pro_SentList");

    /// <summary>The words for why Enter Code refused a code (docs/ui.md); <paramref name="devices"/> is the count of a full code.</summary>
    public static string? CodeErrorText(CodeError? error, ILocalizer l, uint? devices = null) => error switch
    {
        CodeError.Malformed => l.Get("Code_Malformed"),
        CodeError.NotListed => l.Get("Code_NotListed"),
        CodeError.Taken => l.Get("Code_Taken"),
        CodeError.Offline => l.Get("Code_Offline"),
        CodeError.Unavailable => l.Get("Code_Unavailable"),
        CodeError.Invalid => l.Get("Code_Invalid"),
        CodeError.Limit => l.Format("Code_Limit", devices?.ToString(l.Culture) ?? "?"),
        CodeError.Expired => l.Get("Code_Expired"),
        _ => null,
    };

    /// <summary>Whether a moment falls on the calendar day of <paramref name="now"/> in <paramref name="zone"/>.</summary>
    public static bool SameDay(long ms, DateTimeOffset now, TimeZoneInfo zone) =>
        TimeZoneInfo.ConvertTime(DateTimeOffset.FromUnixTimeMilliseconds(ms), zone).Date == TimeZoneInfo.ConvertTime(now, zone).Date;

    /// <summary>A day in these lines and in Sign In This Device.</summary>
    internal static string Day(long ms, ILocalizer l, TimeZoneInfo zone) => Date(ms, l, zone);

    private static string Date(long ms, ILocalizer l, TimeZoneInfo zone) =>
        TimeZoneInfo.ConvertTime(DateTimeOffset.FromUnixTimeMilliseconds(ms), zone).ToString("d", l.Culture);
}

/// <summary>
/// Jellyfesh Pro as the Pro slice says (docs/ui.md, "AI Lyrics, Customize and Pro"; ADR-0032, ADR-0057):
/// the status line, Sign In… and what an account has (Your Account…, Sign Out…), Check Again and Remove
/// Code… (asks first) for a code, Enter Code… where codes are taken, Buy and Restore Purchases where this
/// build's store sells it, and the legal links. One per window: Settings › Extensions and the Pro sheet
/// show the same.
/// </summary>
public sealed partial class ProViewModel : ObservableObject
{
    private readonly ShellServices _s;
    private readonly IProStore? _store;
    private bool _priceAsked;

    [ObservableProperty]
    private ProState _state = ProState.Initial;

    [ObservableProperty]
    private string? _price;

    [ObservableProperty]
    private bool _isBuying;

    public ProViewModel(ShellServices services, IProStore? store, AboutInfo.Links? links)
    {
        _s = services;
        _store = store;
        Links = links;
    }

    /// <summary>The website's legal pages, when the build knows the website.</summary>
    public AboutInfo.Links? Links { get; }

    public bool HasLinks => Links is not null;

    /// <summary>Raised when the Pro sheet should open (the app shows it as a dialog).</summary>
    public event Action? SheetRequested;

    /// <summary>Raised when Enter Code should open, with its dialog's model.</summary>
    public event Action<CodeEntryViewModel>? CodeEntryRequested;

    /// <summary>Raised when Sign In This Device should open, with its dialog's model (ADR-0054).</summary>
    public event Action<SignInDeviceViewModel>? SignInRequested;

    /// <summary>Raised when Sign In to Jellyfesh Pro should open, with its dialog's model (ADR-0057).</summary>
    public event Action<AccountSignInViewModel>? AccountSignInRequested;

    /// <summary>Raised when Your Account should open, with its dialog's model (ADR-0057).</summary>
    public event Action<AccountViewModel>? AccountRequested;

    public bool IsActive => State.Active;

    /// <summary>The status line (ProWords.Status), for today in this PC's time zone.</summary>
    public string Status => ProWords.Status(State, _s.L, DateTimeOffset.Now, TimeZoneInfo.Local);

    /// <summary>The code's expiry under the status, or empty (ADR-0043).</summary>
    public string ExpiryText => ProWords.Expiry(State, _s.L, TimeZoneInfo.Local) ?? string.Empty;

    public bool HasExpiry => ExpiryText.Length > 0;

    /// <summary>There is a Pro server to sign this PC in with: Sign In This Device… shows (ADR-0054).</summary>
    public bool OffersSignIn => State.SignIn is not null;

    /// <summary>Pro is paused until this PC signs in: the Pro sheet offers it before Enter Code….</summary>
    public bool NeedsSignIn => State.SignIn is { Needed: true };

    /// <summary>"Sign in this device by {date} to keep Pro on.", or empty.</summary>
    public string SignInByText => ProWords.SignInBy(State, _s.L, TimeZoneInfo.Local) ?? string.Empty;

    public bool HasSignInBy => SignInByText.Length > 0;

    /// <summary>Sign In…: this build has accounts, and nobody is signed in, or was signed out from elsewhere (ADR-0057).</summary>
    public bool CanSignInAccount => State is { Accounts: true, Preview: false, Source: not ProSource.Purchased }
        && (State.Account is { } account ? account.State == AccountState.SignedOut : !State.Active);

    /// <summary>An account is kept here: Sign Out….</summary>
    public bool HasAccount => State.Account is not null;

    /// <summary>Your Account…, while this PC is signed in to one.</summary>
    public bool CanOpenAccount => State.Account is { State: not AccountState.SignedOut };

    /// <summary>"Pro of this account works until {date}.", or why Check Again brought nothing for an account without Pro; empty otherwise.</summary>
    public string AccountText => State.Account is { } account
        ? ProWords.AccountEnd(account, _s.L, TimeZoneInfo.Local) ?? ProWords.AccountProblem(account, _s.L) ?? string.Empty
        : string.Empty;

    public bool HasAccountText => AccountText.Length > 0;

    /// <summary>"Your password was made for you. Choose your own.", with Change Password….</summary>
    public bool HasTemporaryPassword => State.Account is { TemporaryPassword: true, State: not AccountState.SignedOut };

    /// <summary>The line of a code that is kept beside an account, or empty.</summary>
    public string CodeText => HasAccount ? ProWords.CodeLine(State, _s.L, DateTimeOffset.Now, TimeZoneInfo.Local) ?? string.Empty : string.Empty;

    public bool HasCodeText => CodeText.Length > 0;

    /// <summary>What entering a code sends, where one can be entered or is kept; else empty (ADR-0043).</summary>
    public string SentText => CanEnterCode || State.Code is not null ? ProWords.Sent(State, _s.L) ?? string.Empty : string.Empty;

    public bool HasSentText => SentText.Length > 0;

    /// <summary>Remove Code…, while a code is kept.</summary>
    public bool CanRemoveCode => State.Codes && State.Code is not null;

    /// <summary>
    /// Check Again: the last check of the account or the code failed, or it expired (an extension brings it back),
    /// or the account has no Pro yet, which it may have got meanwhile.
    /// </summary>
    public bool CanCheckAgain =>
        (State.Codes || State.Accounts) && !State.Preview && State.Source is not ProSource.Purchased
        && (State.Account is { State: not (AccountState.On or AccountState.SignedOut) }
            || State.Code?.State is CodeState.Unchecked or CodeState.Paused or CodeState.Checking or CodeState.Expired);

    /// <summary>A check is running: Check Again reads "Checking…" and is dimmed.</summary>
    public bool IsChecking => CanCheckAgain && (State.Account?.State == AccountState.Checking || State.Code?.State == CodeState.Checking);

    /// <summary>"Check Again", or "Checking…" while one runs.</summary>
    public string CheckAgainLabel => IsChecking ? _s.L.Get("Pro_Checking") : _s.L.Get("Pro_CheckAgain");

    /// <summary>Buy and Restore Purchases: this build's store sells Pro and Pro is not active.</summary>
    public bool CanBuy => !State.Active && _store is not null && State.Stores.Contains(ProStore.MicrosoftStore);

    /// <summary>Enter Code…, where this build takes codes and Pro is not active.</summary>
    public bool CanEnterCode => !State.Active && State.Codes;

    /// <summary>"Buy Jellyfesh Pro – 4,99 €", or without a price from the Store "Buy Jellyfesh Pro".</summary>
    public string BuyLabel => Price is { Length: > 0 } price ? _s.L.Format("Pro_Buy", price) : _s.L.Get("Pro_BuyNoPrice");

    public void Update(ProState state)
    {
        State = state;
        OnPropertyChanged(string.Empty);
        if (CanBuy && !_priceAsked)
        {
            _priceAsked = true;
            _ = LoadPriceAsync();
        }
    }

    /// <summary>
    /// Runs <paramref name="action"/> when Pro is active, else opens the Pro sheet: what every Pro
    /// action does while Pro is inactive. True when the action ran.
    /// </summary>
    public bool Require(Action action)
    {
        if (State.Active)
        {
            action();
            return true;
        }

        SheetRequested?.Invoke();
        return false;
    }

    [RelayCommand]
    private void OpenSheet() => SheetRequested?.Invoke();

    /// <summary>Remove Code… asks "Remove the Code?" first.</summary>
    [RelayCommand]
    private async Task RemoveCode()
    {
        if (await _s.Platform.ConfirmAsync(_s.L.Get("Pro_RemoveTitle"), _s.L.Get("Pro_RemoveBody"), _s.L.Get("Pro_RemoveAction"), _s.L.Get("Action_Cancel")))
        {
            _s.Send(new CoreCommand.RemoveCode());
        }
    }

    /// <summary>Check Again.</summary>
    [RelayCommand]
    private void CheckAgain()
    {
        if (!IsChecking)
        {
            _s.Send(new CoreCommand.CheckCode());
        }
    }

    [RelayCommand]
    private void EnterCode() => CodeEntryRequested?.Invoke(new CodeEntryViewModel(_s));

    /// <summary>Sign In…, with an account (ADR-0057).</summary>
    [RelayCommand]
    private void SignInAccount()
    {
        var sheet = new AccountSignInViewModel(_s);
        sheet.Look();
        AccountSignInRequested?.Invoke(sheet);
    }

    /// <summary>Your Account….</summary>
    [RelayCommand]
    private void OpenAccount() => ShowAccount(newPassword: false);

    /// <summary>Change Password…, while the password is one that was made for the person: Your Account opens at it.</summary>
    [RelayCommand]
    private void ChangePassword() => ShowAccount(newPassword: true);

    /// <summary>Sign Out… asks first. It works without the internet too.</summary>
    [RelayCommand]
    private async Task SignOutAccount()
    {
        if (State.Account is { } account
            && await _s.Platform.ConfirmAsync(_s.L.Format("Account_SignOutTitle", account.Name), _s.L.Get("Account_SignOutBody"), _s.L.Get("Menu_SignOut"), _s.L.Get("Action_Cancel")))
        {
            _s.Send(new CoreCommand.LeaveAccount());
        }
    }

    private void ShowAccount(bool newPassword)
    {
        if (CanOpenAccount)
        {
            var account = new AccountViewModel(_s, newPassword);
            account.Load();
            AccountRequested?.Invoke(account);
        }
    }

    /// <summary>Sign In This Device…, in Settings and the Pro sheet.</summary>
    [RelayCommand]
    private void ShowSignIn() => OfferSignIn(byItself: false);

    /// <summary>Opens the offer, by itself or for the person; Enter Code instead once the code is gone from the credential store.</summary>
    internal void OfferSignIn(bool byItself)
    {
        if (State.SignIn is { CodeNeeded: true })
        {
            EnterCode();
        }
        else if (State.SignIn is { } offer)
        {
            SignInRequested?.Invoke(new SignInDeviceViewModel(_s, offer, byItself));
        }
    }

    [RelayCommand]
    private async Task Buy()
    {
        if (_store is null || IsBuying)
        {
            return;
        }

        IsBuying = true;
        try
        {
            var result = await _store.BuyAsync();
            if (result == ProPurchase.Failed)
            {
                _s.Notifications.Error(_s.L.Get("Pro_Title"), _s.L.Get("Pro_StoreFailed"));
            }
        }
        finally
        {
            IsBuying = false;
        }
    }

    [RelayCommand]
    private async Task Restore()
    {
        if (_store is not null)
        {
            await _store.RestoreAsync();
        }
    }

    [RelayCommand]
    private void OpenLicenceAgreement() => Open(Links?.LicenceAgreement);

    [RelayCommand]
    private void OpenPrivacyPolicy() => Open(Links?.PrivacyPolicy);

    [RelayCommand]
    private void OpenTermsOfSale() => Open(Links?.TermsOfSale);

    private void Open(Uri? uri)
    {
        if (uri is not null)
        {
            _s.Platform.OpenUrl(uri.AbsoluteUri);
        }
    }

    private async Task LoadPriceAsync()
    {
        try
        {
            Price = await _store!.PriceAsync();
            OnPropertyChanged(nameof(BuyLabel));
        }
        catch (Exception e) when (e is not OutOfMemoryException)
        {
            // No price: Buy Jellyfesh Pro without one.
            System.Diagnostics.Debug.WriteLine($"store price: {e.Message}");
        }
    }
}

/// <summary>
/// Enter Code: the code, what entering it sends, Activate (which reads "Checking…" while the core reads
/// the code list), and why the core refused it in the app's words. The dialog closes once the Pro slice
/// says the code was kept; the core decides everything. A code that is kept no longer means that Pro is on:
/// "Jellyfesh Pro is on." only when it is, else Sign In This Device opens by itself (ADR-0054).
/// </summary>
public sealed partial class CodeEntryViewModel : ObservableObject
{
    private readonly ShellServices _s;
    private ulong? _sentAt;
    private ulong _request;

    [ObservableProperty]
    [NotifyCanExecuteChangedFor(nameof(ActivateCommand))]
    private string _code = string.Empty;

    [ObservableProperty]
    private string? _error;

    [ObservableProperty]
    [NotifyCanExecuteChangedFor(nameof(ActivateCommand))]
    [NotifyPropertyChangedFor(nameof(ActivateLabel))]
    private bool _isWorking;

    public CodeEntryViewModel(ShellServices services)
    {
        _s = services;
        _s.Hub.Changed += OnChanged;
        _s.Hub.Notification += OnNotification;
    }

    /// <summary>Raised when the code was kept: the dialog closes.</summary>
    public event Action? Activated;

    public bool CanActivate => Code.Trim().Length > 0 && !IsWorking;

    /// <summary>What entering a code sends, as under Enter Code… in Settings: the list may name a server while the app runs.</summary>
    public string SentText => ProWords.Sent(_s.Hub.State.Pro, _s.L) ?? string.Empty;

    /// <summary>"Activate", or "Checking…" while the core reads the list.</summary>
    public string ActivateLabel => IsWorking ? _s.L.Get("Code_Checking") : _s.L.Get("Code_Activate");

    /// <summary>Stops listening (the dialog closed).</summary>
    public void Close()
    {
        _s.Hub.Changed -= OnChanged;
        _s.Hub.Notification -= OnNotification;
    }

    [RelayCommand(CanExecute = nameof(CanActivate))]
    private void Activate()
    {
        Error = null;
        IsWorking = true;
        _sentAt = _s.Hub.State.Pro.Version;
        _request = _s.SendHandled(new CoreCommand.EnterCode(Code.Trim()));
    }

    private void OnChanged(SliceChange changes)
    {
        if (!changes.HasFlag(SliceChange.Pro) || _sentAt is not { } before)
        {
            return;
        }

        var pro = _s.Hub.State.Pro;
        OnPropertyChanged(nameof(SentText));
        if (pro.Version <= before || pro.Entering)
        {
            return;
        }

        if (ProWords.CodeErrorText(pro.CodeError, _s.L, pro.DevicesInUse) is { } text)
        {
            IsWorking = false;
            _sentAt = null;
            Error = text;
        }
        else if (pro.Code is not null)
        {
            IsWorking = false;
            _sentAt = null;
            if (pro.Active)
            {
                _s.Notifications.Success(_s.L.Get("Pro_IsOn"), string.Empty);
            }

            Activated?.Invoke();
        }
    }

    private void OnNotification(CoreEvent e)
    {
        if (e is CoreEvent.CommandFailed f && f.Id == _request && _sentAt is not null)
        {
            // The core could not take the code at all: say so (a refused code is worded from the
            // slice, which comes first).
            IsWorking = false;
            _sentAt = null;
            Error = f.Message;
        }
    }
}

/// <summary>
/// Settings › About's updates (direct downloads; docs/ui.md, "About"): Check for Updates, Check for
/// Updates Automatically, and "Jellyfesh {version} Is Available" with View Release. Hidden where the
/// Update slice is not supported (store builds, builds from source).
/// </summary>
public sealed partial class UpdatesViewModel(ShellServices s) : ObservableObject
{
    private bool _syncing;

    [ObservableProperty]
    private UpdateState _state = UpdateState.Initial;

    [ObservableProperty]
    private bool _checkAutomatically = true;

    public bool IsSupported => State.Supported;

    public bool IsChecking => State.Checking;

    public bool HasUpdate => State.Available is not null;

    /// <summary>"Jellyfesh 0.0.8 Is Available".</summary>
    public string AvailableText => State.Available is { } a ? s.L.Format("Update_Available", a.Version) : string.Empty;

    /// <summary>The last check's problem, in the core's words.</summary>
    public string ErrorText => State.Error ?? string.Empty;

    public void Update(UpdateState state, AppSettings settings)
    {
        State = state;
        _syncing = true;
        CheckAutomatically = settings.CheckForUpdates;
        _syncing = false;
        OnPropertyChanged(string.Empty);
    }

    partial void OnCheckAutomaticallyChanged(bool value)
    {
        if (!_syncing && s.Hub.State.Settings.CheckForUpdates != value)
        {
            s.Send(new CoreCommand.SetSettings(s.Hub.State.Settings with { CheckForUpdates = value }));
        }
    }

    [RelayCommand]
    private void Check() => s.Send(new CoreCommand.CheckForUpdates());

    [RelayCommand]
    private void ViewRelease()
    {
        if (State.Available is { } a && ItemLinks.Usable(a.Url) is { } url)
        {
            s.Platform.OpenUrl(url);
        }
    }
}
