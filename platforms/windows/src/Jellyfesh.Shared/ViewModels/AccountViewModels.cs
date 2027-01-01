using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Jellyfesh.Core;
using Jellyfesh.Formatting;
using Jellyfesh.Services;

namespace Jellyfesh.ViewModels;

/// <summary>The two forms of Sign In to Jellyfesh Pro.</summary>
public enum AccountForm
{
    SignIn,

    /// <summary>Make an Account.</summary>
    Make,
}

/// <summary>
/// Sign In to Jellyfesh Pro (ADR-0057; docs/accounts.md), with Make an Account as its second form, and the account's
/// devices when it is signed in on as many as it allows: one of them goes for this PC. Every rule is the core's: this sends
/// what was typed and says what the Pro slice answers. What was typed stays while the dialog is open, after an error too; a
/// password is in its field and in the command, and nowhere else. One for each time the dialog opens; it closes by itself
/// (<see cref="Finished"/>) once this PC is signed in.
/// </summary>
public sealed partial class AccountSignInViewModel : ObservableObject
{
    private readonly ShellServices _s;

    /// <summary>What the person asked for last, until the slice says something about it.</summary>
    private ulong? _asked;

    /// <summary>Something was asked for: an account that is there now is the answer.</summary>
    private bool _sent;
    private bool _over;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(IsMaking), nameof(Title), nameof(ActionLabel), nameof(NameNote), nameof(PasswordNote), nameof(AsksForCode), nameof(CodeJoins), nameof(OffersAccount), nameof(OffersCode))]
    [NotifyCanExecuteChangedFor(nameof(GoCommand))]
    private AccountForm _form;

    [ObservableProperty]
    [NotifyCanExecuteChangedFor(nameof(GoCommand))]
    private string _name = string.Empty;

    [ObservableProperty]
    [NotifyCanExecuteChangedFor(nameof(GoCommand))]
    private string _password = string.Empty;

    [ObservableProperty]
    [NotifyCanExecuteChangedFor(nameof(GoCommand))]
    private string _code = string.Empty;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(ActionLabel), nameof(CanChange))]
    [NotifyCanExecuteChangedFor(nameof(GoCommand), nameof(SignOutAndInCommand), nameof(MakeInsteadCommand), nameof(BackCommand), nameof(EnterCodeInsteadCommand))]
    private bool _isWorking;

    /// <summary>Why it was not done, or null.</summary>
    [ObservableProperty]
    private string? _error;

    /// <summary>With too many devices: those of the account, of which one is to go.</summary>
    [ObservableProperty]
    private IReadOnlyList<AccountDeviceRow> _devices = [];

    /// <summary>The Pro slice as it was last.</summary>
    private ProState _pro;
    private ulong _forgotten;

    public AccountSignInViewModel(ShellServices services)
    {
        ArgumentNullException.ThrowIfNull(services);
        _s = services;
        _pro = services.Hub.State.Pro;
        _name = _pro.Account?.Name ?? string.Empty; // signed out from elsewhere: the same account again
        _s.Hub.Changed += OnChanged;
        _s.Hub.Notification += OnNotification;
    }

    /// <summary>Raised when the dialog closes by itself: signed in, or the code instead.</summary>
    public event Action? Finished;

    /// <summary>The person chose Enter Code Instead…: it opens once the dialog has closed.</summary>
    public bool WantsCode { get; private set; }

    public bool IsMaking => Form == AccountForm.Make;

    public string Title => _s.L.Get(IsMaking ? "Account_Make" : "Account_SignInTitle");

    /// <summary>"Sign In" and "Make an Account", or what runs.</summary>
    public string ActionLabel => _s.L.Get((IsMaking, IsWorking) switch
    {
        (true, true) => "Account_Making",
        (true, false) => "Account_Make",
        (false, true) => "SignInDevice_SigningIn",
        _ => "SignIn_Submit",
    });

    /// <summary>What a name may be, where one is chosen.</summary>
    public string? NameNote => IsMaking ? _s.L.Get("Account_NameNote") : null;

    public string? PasswordNote => IsMaking ? _s.L.Get("Account_PasswordNote") : null;

    /// <summary>A code can be typed: none is kept here, which would go along by itself.</summary>
    public bool AsksForCode => IsMaking && _pro.Code is null;

    /// <summary>The code that is kept here goes along.</summary>
    public bool CodeJoins => IsMaking && _pro.Code is not null;

    public string CodeJoinsText => _s.L.Get("Account_CodeJoins");

    private bool NeedsCode => _pro.SignUp == SignUp.WithCode;

    public string CodeLabel => _s.L.Get(NeedsCode ? "Code_Label" : "Account_CodeOptional");

    public string CodeNote => _s.L.Get(NeedsCode ? "Account_CodeJoins" : "Account_CodeOptionalNote");

    /// <summary>Make an Account…, unless only the seller makes them.</summary>
    public bool OffersAccount => !IsMaking && _pro.SignUp != SignUp.Closed;

    /// <summary>Enter Code Instead….</summary>
    public bool OffersCode => !IsMaking && _pro.Codes;

    /// <summary>The other form and the code can be chosen: nothing runs.</summary>
    public bool CanChange => !IsWorking;

    public bool CanGo => !IsWorking && !string.IsNullOrWhiteSpace(Name) && Password.Length > 0 && !(AsksForCode && NeedsCode && string.IsNullOrWhiteSpace(Code));

    /// <summary>The dialog opens: the core finds the Pro server and asks it who makes accounts. Nothing waits for it, and nothing about the person is sent.</summary>
    public void Look() => _s.SendHandled(new CoreCommand.LookForAccounts());

    /// <summary>Sign In, or Make an Account.</summary>
    [RelayCommand(CanExecute = nameof(CanGo))]
    private void Go() => Send(IsMaking
        ? new CoreCommand.MakeAccount(Name, Password, AsksForCode && Code.Trim() is { Length: > 0 } code ? code : null)
        : new CoreCommand.SignInAccount(Name, Password));

    /// <summary>Sign Out and Sign In Here: the device goes, and this PC comes in its place.</summary>
    [RelayCommand(CanExecute = nameof(CanChange))]
    private void SignOutAndIn(AccountDeviceRow? device)
    {
        if (device is not null)
        {
            Send(new CoreCommand.SignInAccount(Name, Password, device.Id));
        }
    }

    [RelayCommand(CanExecute = nameof(CanChange))]
    private void MakeInstead() => Show(AccountForm.Make);

    [RelayCommand(CanExecute = nameof(CanChange))]
    private void Back() => Show(AccountForm.SignIn);

    [RelayCommand(CanExecute = nameof(CanChange))]
    private void EnterCodeInstead()
    {
        WantsCode = true;
        Finish();
    }

    /// <summary>The dialog has closed: the next one does not show what went wrong in this one.</summary>
    public void Closed()
    {
        _over = true;
        _s.Hub.Changed -= OnChanged;
        _s.Hub.Notification -= OnNotification;
        ForgetError();
    }

    /// <summary>What the slice says now.</summary>
    public void Follow(ProState pro)
    {
        if (_over)
        {
            return;
        }

        _pro = pro;
        var runs = pro.AccountTask is AccountTask.SigningIn or AccountTask.Making;
        var isIn = _sent && !runs && pro is { AccountError: null, Account.State: not AccountState.SignedOut };
        if (runs || isIn || pro.AccountError is not null)
        {
            _asked = null; // the slice says it from here on
        }

        IsWorking = runs || _asked is not null;
        Error = IsWorking ? null : ProWords.AccountErrorText(pro, _s.L);
        var full = !IsWorking && pro.AccountError == AccountError.Limit;
        Devices = full ? ProWords.DeviceRows(pro.AccountDevices, _s.L, DateTimeOffset.Now) : [];
        if (full)
        {
            Form = AccountForm.SignIn; // the account was made; what goes on is signing in to it
        }

        OnPropertyChanged(nameof(CodeLabel));
        OnPropertyChanged(nameof(CodeNote));
        OnPropertyChanged(nameof(AsksForCode));
        OnPropertyChanged(nameof(CodeJoins));
        OnPropertyChanged(nameof(OffersAccount));
        OnPropertyChanged(nameof(OffersCode));
        GoCommand.NotifyCanExecuteChanged();
        if (isIn && pro.Account is { } account)
        {
            if (pro.Active)
            {
                _s.Notifications.Success(_s.L.Get("Pro_IsOn"), string.Empty);
            }
            else
            {
                _s.Notifications.Info(ProWords.AccountLine(account, _s.L, DateTimeOffset.Now, TimeZoneInfo.Local), string.Empty);
            }

            Finish();
        }
    }

    partial void OnNameChanged(string value) => ForgetError();

    partial void OnPasswordChanged(string value) => ForgetError();

    partial void OnCodeChanged(string value) => ForgetError();

    private void Show(AccountForm form)
    {
        ForgetError();
        Form = form;
    }

    private void Send(CoreCommand command)
    {
        _sent = true;
        Error = null;
        IsWorking = true;
        _asked = _s.SendHandled(command);
    }

    /// <summary>The person types again, or goes elsewhere: what went wrong is no longer said.</summary>
    private void ForgetError()
    {
        AccountErrors.Forget(_s, _pro, ref _forgotten);
        if (!IsWorking)
        {
            (Error, Devices) = (null, []);
        }
    }

    private void Finish()
    {
        if (!_over)
        {
            _over = true;
            Finished?.Invoke();
        }
    }

    private void OnChanged(SliceChange changes)
    {
        if (changes.HasFlag(SliceChange.Pro))
        {
            Follow(_s.Hub.State.Pro);
        }
    }

    private void OnNotification(CoreEvent e)
    {
        // The slice words why, and comes first. What it has no word for the command says.
        if (e is CoreEvent.CommandFailed failed && failed.Id == _asked && !_over)
        {
            _asked = null;
            Follow(_s.Hub.State.Pro);
            Error ??= failed.Message;
        }
    }
}

/// <summary>
/// Your Account (ADR-0057): who is signed in and how the account's Pro stands, its devices, another password, a code for an
/// account without Pro, and the account's end, which asks with the password (<see cref="DeleteAccountViewModel"/>). One for
/// each time the dialog opens; it closes by itself when nobody is signed in any longer.
/// </summary>
public sealed partial class AccountViewModel : ObservableObject
{
    private readonly ShellServices _s;
    private ProState _pro;

    /// <summary>A new password was sent from here: what came of it is said beside its fields.</summary>
    private bool _sent;
    private bool _over;
    private ulong _forgotten;

    /// <summary>The fields of Change Password show.</summary>
    [ObservableProperty]
    private bool _isChanging;

    [ObservableProperty]
    [NotifyCanExecuteChangedFor(nameof(ChangeCommand))]
    private string _current = string.Empty;

    [ObservableProperty]
    [NotifyCanExecuteChangedFor(nameof(ChangeCommand))]
    private string _new = string.Empty;

    /// <summary>"Your password is changed.", until the fields open again.</summary>
    [ObservableProperty]
    private bool _isChanged;

    /// <param name="newPassword">It opens with the fields of Change Password.</param>
    public AccountViewModel(ShellServices services, bool newPassword = false)
    {
        ArgumentNullException.ThrowIfNull(services);
        _s = services;
        _pro = services.Hub.State.Pro;
        _isChanging = newPassword;
        _s.Hub.Changed += OnChanged;
    }

    /// <summary>Raised when nobody is signed in any longer: the dialog closes, and Settings says what happened.</summary>
    public event Action? Finished;

    /// <summary>Raised for Delete Account…, which asks in the dialog's place.</summary>
    public event Action<DeleteAccountViewModel>? DeletionAsked;

    public string Line => _pro.Account is { } account ? ProWords.AccountLine(account, _s.L, DateTimeOffset.Now, TimeZoneInfo.Local) : string.Empty;

    /// <summary>Until when the account's Pro works, or why Check Again brought nothing; empty otherwise.</summary>
    public string More => _pro.Account is { } account
        ? ProWords.AccountEnd(account, _s.L, TimeZoneInfo.Local) ?? ProWords.AccountProblem(account, _s.L) ?? string.Empty
        : string.Empty;

    public bool HasMore => More.Length > 0;

    public string DevicesTitle => _pro.Account is { } account ? ProWords.DevicesTitle(account, _pro.AccountDevices?.Count, _s.L) : string.Empty;

    public IReadOnlyList<AccountDeviceRow> Devices => ProWords.DeviceRows(_pro.AccountDevices, _s.L, DateTimeOffset.Now);

    /// <summary>The devices are being listed, or one is being signed out.</summary>
    public bool IsListing => _pro.AccountTask is AccountTask.LoadingDevices or AccountTask.SigningOut;

    public bool CanSignOutOthers => Devices.Any(d => !d.IsThisDevice);

    public bool CanSignOutDevices => _pro.AccountTask != AccountTask.SigningOut;

    /// <summary>Why the devices could not be listed, or one not signed out.</summary>
    public string? Error => _sent || _pro.AccountTask is not null ? null : ProWords.AccountErrorText(_pro, _s.L);

    /// <summary>Why the password was not changed.</summary>
    public string? PasswordError => _sent && !IsWorking ? ProWords.AccountErrorText(_pro, _s.L) : null;

    /// <summary>"Your password was made for you. Choose your own."</summary>
    public bool IsTemporary => !IsChanging && _pro.Account?.TemporaryPassword == true;

    public string TemporaryText => _s.L.Get("Account_Temporary");

    /// <summary>The password is being changed.</summary>
    public bool IsWorking => _pro.AccountTask == AccountTask.ChangingPassword;

    public bool CanChange => Current.Length > 0 && New.Length > 0 && !IsWorking;

    /// <summary>Add a Code…, while the account has no Pro.</summary>
    public bool CanAddCode => _pro is { Codes: true, Active: false };

    /// <summary>The dialog opens: the devices as the server has them now.</summary>
    public void Load() => _s.SendHandled(new CoreCommand.LoadAccountDevices());

    /// <summary>Signs another device out.</summary>
    [RelayCommand]
    private void SignOutDevice(AccountDeviceRow? device)
    {
        if (device is { IsThisDevice: false } && CanSignOutDevices)
        {
            _sent = false;
            _s.SendHandled(new CoreCommand.SignOutAccountDevices(device.Id));
        }
    }

    /// <summary>Sign Out All Others.</summary>
    [RelayCommand]
    private void SignOutOthers()
    {
        _sent = false;
        _s.SendHandled(new CoreCommand.SignOutAccountDevices());
    }

    /// <summary>Change Password…: its fields open.</summary>
    [RelayCommand]
    private void OpenChange()
    {
        IsChanged = false;
        IsChanging = true;
    }

    /// <summary>Change Password.</summary>
    [RelayCommand(CanExecute = nameof(CanChange))]
    private void Change()
    {
        _sent = true;
        _s.SendHandled(new CoreCommand.ChangeAccountPassword(Current, New));
    }

    [RelayCommand]
    private void CancelChange()
    {
        ForgetError();
        CloseChange(changed: false);
    }

    /// <summary>Delete Account….</summary>
    [RelayCommand]
    private void Delete()
    {
        ForgetError(); // the question says only what went wrong with it
        DeletionAsked?.Invoke(new DeleteAccountViewModel(_s, _pro));
    }

    /// <summary>Nobody is signed in any longer.</summary>
    public bool IsOver => _over;

    /// <summary>The dialog has closed.</summary>
    public void Closed()
    {
        _over = true;
        _s.Hub.Changed -= OnChanged;
        ForgetError();
    }

    /// <summary>What the slice says now.</summary>
    public void Follow(ProState pro)
    {
        if (_over)
        {
            return;
        }

        var changed = _sent && _pro.AccountTask == AccountTask.ChangingPassword && pro is { AccountTask: not AccountTask.ChangingPassword, AccountError: null };
        if (pro.Account is null or { State: AccountState.SignedOut })
        {
            _over = true; // the dialog keeps its words while it closes
            Finished?.Invoke();
            return;
        }

        _pro = pro;
        if (changed)
        {
            CloseChange(changed: true);
        }

        OnPropertyChanged(string.Empty);
        ChangeCommand.NotifyCanExecuteChanged();
    }

    partial void OnIsChangingChanged(bool value) => OnPropertyChanged(nameof(IsTemporary));

    partial void OnCurrentChanged(string value) => ForgetError();

    partial void OnNewChanged(string value) => ForgetError();

    private void CloseChange(bool changed)
    {
        _sent = false;
        (Current, New) = (string.Empty, string.Empty);
        IsChanging = false;
        IsChanged = changed;
    }

    private void ForgetError() => AccountErrors.Forget(_s, _pro, ref _forgotten);

    private void OnChanged(SliceChange changes)
    {
        if (changes.HasFlag(SliceChange.Pro))
        {
            Follow(_s.Hub.State.Pro);
        }
    }
}

/// <summary>Delete the Account “{name}”?: asks for the password, and stays open until the account is gone, or says why it is not.</summary>
public sealed partial class DeleteAccountViewModel : ObservableObject
{
    private readonly ShellServices _s;
    private ProState _pro;
    private bool _over;
    private ulong _forgotten;

    [ObservableProperty]
    [NotifyCanExecuteChangedFor(nameof(DeleteCommand))]
    private string _password = string.Empty;

    [ObservableProperty]
    [NotifyCanExecuteChangedFor(nameof(DeleteCommand))]
    private bool _isWorking;

    [ObservableProperty]
    private string? _error;

    /// <param name="pro">The Pro slice with the account.</param>
    public DeleteAccountViewModel(ShellServices services, ProState pro)
    {
        ArgumentNullException.ThrowIfNull(services);
        ArgumentNullException.ThrowIfNull(pro);
        _s = services;
        _pro = pro;
        Title = _s.L.Format("Account_DeleteTitle", _pro.Account?.Name ?? string.Empty);
        _s.Hub.Changed += OnChanged;
    }

    /// <summary>Raised when the account is gone: the question closes.</summary>
    public event Action? Finished;

    public string Title { get; }

    public string Body => _s.L.Get("Account_DeleteBody");

    public bool CanDelete => Password.Length > 0 && !IsWorking;

    [RelayCommand(CanExecute = nameof(CanDelete))]
    private void Delete()
    {
        Error = null;
        IsWorking = true;
        _s.SendHandled(new CoreCommand.DeleteAccount(Password));
    }

    /// <summary>The question has closed.</summary>
    public void Closed()
    {
        _over = true;
        _s.Hub.Changed -= OnChanged;
        ForgetError();
    }

    /// <summary>What the slice says now.</summary>
    public void Follow(ProState pro)
    {
        if (_over)
        {
            return;
        }

        _pro = pro;
        if (pro.Account is null or { State: AccountState.SignedOut })
        {
            _over = true;
            Finished?.Invoke();
            return;
        }

        if (pro.AccountError is not null)
        {
            IsWorking = false;
        }
        else if (pro.AccountTask == AccountTask.Deleting)
        {
            IsWorking = true;
        }

        Error = IsWorking ? null : ProWords.AccountErrorText(pro, _s.L);
    }

    partial void OnPasswordChanged(string value) => ForgetError();

    private void ForgetError()
    {
        AccountErrors.Forget(_s, _pro, ref _forgotten);
        if (!IsWorking)
        {
            Error = null;
        }
    }

    private void OnChanged(SliceChange changes)
    {
        if (changes.HasFlag(SliceChange.Pro))
        {
            Follow(_s.Hub.State.Pro);
        }
    }
}

/// <summary>What went wrong with an account is forgotten once the person goes on.</summary>
internal static class AccountErrors
{
    /// <param name="forgotten">The version of the slice whose error was forgotten last: one is enough, however fast somebody types.</param>
    public static void Forget(ShellServices s, ProState pro, ref ulong forgotten)
    {
        if (pro.AccountError is not null && pro.Version != forgotten)
        {
            forgotten = pro.Version;
            s.SendHandled(new CoreCommand.ForgetAccountError());
        }
    }
}
