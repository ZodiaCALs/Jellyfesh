using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Jellyfesh.Core;

namespace Jellyfesh.ViewModels;

/// <summary>
/// Settings › Sources › Proxy (docs/proxy.md): System, None, or Custom with an address and, where the proxy wants them, a
/// name and a password. What a field has goes to the core when the person leaves it, and the core's answer comes back
/// into it, put right (full-width characters, a name written into the address). The password is the keystore's: the page
/// shows that there is one, never which.
/// </summary>
public sealed partial class ProxyViewModel(ShellServices s) : ObservableObject
{
    /// <summary>What stands in the password's field while the keystore has one.</summary>
    private const string Dots = "••••••••";

    /// <summary>What the core has, or has been sent: a field that differs is being typed in.</summary>
    private ProxySettings _saved = new();
    private bool _syncing;

    /// <summary>System, None, Custom (<see cref="ProxyMode"/>).</summary>
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(IsCustom))]
    private int _modeIndex;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(AddressIsWrong))]
    private string _address = string.Empty;

    [ObservableProperty]
    private string _name = string.Empty;

    /// <summary>A password being typed; blank otherwise, also while the keystore has one.</summary>
    [ObservableProperty]
    private string _password = string.Empty;

    /// <summary>The keystore has the password for this address and this name.</summary>
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(PasswordHint))]
    private bool _hasPassword;

    public bool IsCustom => ModeIndex == (int)ProxyMode.Custom;

    /// <summary>What is typed is no proxy's address (the core's to say); a blank one counts as System.</summary>
    public bool AddressIsWrong => !string.IsNullOrWhiteSpace(Address) && !s.Core.ProxyAddressOk(Address);

    public string PasswordHint => HasPassword ? Dots : s.L.Get("Proxy_Optional");

    /// <summary>The core's setting as it is now; a field the person is typing in keeps what they typed.</summary>
    public void Apply(ProxySettings? proxy)
    {
        if (proxy is null)
        {
            return;
        }

        _syncing = true;
        try
        {
            var before = _saved;
            _saved = proxy;
            ModeIndex = (int)proxy.Mode;
            if (Address == before.Address)
            {
                Address = proxy.Address;
            }

            if (Name == before.Name)
            {
                Name = proxy.Name;
            }

            HasPassword = proxy.HasPassword;
        }
        finally
        {
            _syncing = false;
        }
    }

    /// <summary>A field was left, or Enter pressed in it: what changed goes to the core, the password after the address and the name it is for.</summary>
    [RelayCommand]
    private void Commit()
    {
        Address = Address.Trim();
        Name = Name.Trim();
        var now = _saved with { Mode = (ProxyMode)ModeIndex, Address = Address, Name = Name };
        if (now != _saved)
        {
            _saved = now;
            s.Send(new CoreCommand.SetSettings(s.Hub.State.Settings with { Proxy = now }));
        }

        if (Password.Length > 0 && Name.Length > 0)
        {
            // Without a name the core keeps no password: one typed first waits for it.
            s.Send(new CoreCommand.SetProxyPassword(Password));
            Password = string.Empty;
            HasPassword = true;
        }
    }

    /// <summary>Backspace in the field that shows a kept password: the keystore forgets it.</summary>
    [RelayCommand]
    private void ForgetPassword()
    {
        if (HasPassword)
        {
            s.Send(new CoreCommand.SetProxyPassword(string.Empty));
            HasPassword = false;
        }
    }

    partial void OnModeIndexChanged(int value)
    {
        if (!_syncing)
        {
            Commit();
        }
    }
}
