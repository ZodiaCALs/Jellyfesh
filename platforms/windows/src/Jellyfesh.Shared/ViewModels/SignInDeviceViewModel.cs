using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Jellyfesh.Core;
using Jellyfesh.Formatting;

namespace Jellyfesh.ViewModels;

/// <summary>
/// Sign In This Device (ADR-0054, docs/sign-in-this-device.md): why the code signs this PC in, what the
/// server keeps, and until when Pro stays on without it; nothing is sent before the person agrees. The
/// rules and the 14 days are the core's: this words what its offer says and sends the answer. One for each
/// time the dialog opens; it closes by itself (<see cref="Finished"/>) once the offer is gone.
/// </summary>
public sealed partial class SignInDeviceViewModel : ObservableObject
{
    private readonly ShellServices _s;
    private bool _wasOn;
    private bool _over;

    /// <summary>The offer, the last one there was: the dialog keeps its words while it closes.</summary>
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(UntilText), nameof(ErrorText), nameof(IsSigningIn), nameof(ActionLabel))]
    [NotifyCanExecuteChangedFor(nameof(SignInCommand))]
    private ProSignIn _offer;

    /// <param name="offer">The core's offer.</param>
    /// <param name="byItself">The dialog opens by itself, not from a button.</param>
    public SignInDeviceViewModel(ShellServices services, ProSignIn offer, bool byItself)
    {
        ArgumentNullException.ThrowIfNull(services);
        _s = services;
        _offer = offer;
        _wasOn = services.Hub.State.Pro.Active;
        OpenedByItself = byItself;
        _s.Hub.Changed += OnChanged;
    }

    /// <summary>
    /// It opened by itself: a key meant for something else must not answer it, so the dialog takes none in
    /// its first moment.
    /// </summary>
    public bool OpenedByItself { get; }

    /// <summary>Raised when the dialog closes by itself: signed in, or nothing is left to offer.</summary>
    public event Action? Finished;

    /// <summary>The code is not in the credential store any more: Enter Code follows, which signs this PC in.</summary>
    public bool NeedsCode { get; private set; }

    public string Title => _s.L.Get("SignInDevice_Title");

    public string WhyText => _s.L.Get("SignInDevice_Why");

    public string KeptText => _s.L.Get("SignInDevice_Kept");

    /// <summary>Until when Pro stays on without it, or that it is paused.</summary>
    public string UntilText => Offer.Needed ? _s.L.Get("SignInDevice_Needed") : _s.L.Format("SignInDevice_Until", ProWords.Day(Offer.UntilMs, _s.L, TimeZoneInfo.Local));

    /// <summary>Why the last try failed, in Enter Code's words; null while another runs.</summary>
    public string? ErrorText => IsSigningIn ? null : ProWords.CodeErrorText(Offer.Error, _s.L, Offer.DevicesInUse);

    public bool IsSigningIn => Offer.SigningIn;

    /// <summary>"Sign In This Device", or "Signing In…" while it runs.</summary>
    public string ActionLabel => _s.L.Get(IsSigningIn ? "SignInDevice_SigningIn" : "SignInDevice_Title");

    public bool CanSignIn => !IsSigningIn;

    /// <summary>The person agreed. The command fails with the reason the offer has: said once, in the dialog.</summary>
    [RelayCommand(CanExecute = nameof(CanSignIn))]
    private void SignIn() => _s.SendHandled(new CoreCommand.SignInDevice());

    /// <summary>The dialog has closed: Not Now, Esc and closing it any other way are all Not Now.</summary>
    public void Closed()
    {
        _s.Hub.Changed -= OnChanged;
        if (!_over || NeedsCode)
        {
            _s.SendHandled(new CoreCommand.PutOffSignIn());
        }
    }

    private void OnChanged(SliceChange changes)
    {
        if (_over || !changes.HasFlag(SliceChange.Pro))
        {
            return;
        }

        var pro = _s.Hub.State.Pro;
        if (pro.SignIn is { } offer)
        {
            Offer = offer;
            NeedsCode = offer.CodeNeeded;
        }

        if (NeedsCode || pro.SignIn is null)
        {
            _over = true;
            if (pro.Active && !_wasOn)
            {
                _s.Notifications.Success(_s.L.Get("Pro_IsOn"), string.Empty);
            }

            Finished?.Invoke();
        }

        _wasOn = pro.Active;
    }
}
