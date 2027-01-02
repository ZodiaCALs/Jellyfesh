using System.ComponentModel;
using Jellyfesh.App.Controls;
using Jellyfesh.App.Platform;
using Jellyfesh.App.Shell;
using Jellyfesh.Drawing;
using Jellyfesh.ViewModels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using VirtualKey = Windows.System.VirtualKey;

namespace Jellyfesh.App.Views;

/// <summary>Your Account (AccountDialog.xaml).</summary>
public sealed partial class AccountDialog : ContentDialog
{
    private const double Widest = 432;

    private readonly ProViewModel _pro;

    public AccountDialog(AccountViewModel account, ProViewModel pro)
    {
        Account = account;
        _pro = pro;
        InitializeComponent();
        var l = AppHost.L;
        Title = l.Get("Account_Title");
        CloseButtonText = l.Get("PlaylistImport_Done");
        Temporary.Text = account.TemporaryText;
        Changed.Text = l.Get("Account_PasswordChanged");
        PasswordButton.Content = l.Get("Account_ChangePasswordLabel");
        AddCodeButton.Content = l.Get("Account_AddCode");
        DeleteButton.Content = l.Get("Account_DeleteLabel");
        OthersButton.Content = l.Get("Account_SignOutOthers");
        ChangeButton.Content = l.Get("Account_ChangePasswordAction");
        KeepButton.Content = l.Get("Action_Cancel");
        CurrentPart.Label = l.Get("Account_CurrentPassword");
        NewPart.Label = l.Get("Account_NewPassword");
        NewPart.Note = l.Get("Account_PasswordNote");
        Devices.Does = l.Get("Menu_SignOut");
        Devices.Chosen += device => account.SignOutDeviceCommand.Execute(device);
        OthersButton.Command = account.SignOutOthersCommand;
        PasswordButton.Command = account.OpenChangeCommand;
        ChangeButton.Command = account.ChangeCommand;
        KeepButton.Command = account.CancelChangeCommand;
        DeleteButton.Command = account.DeleteCommand;
        AddCodeButton.Command = pro.EnterCodeCommand;
        CurrentBox.Changed += typed => account.Current = typed;
        NewBox.Changed += typed => account.New = typed;
        CurrentBox.KeyDown += (_, e) => OnReturn(e, () => NewBox.Box.Focus(FocusState.Keyboard));
        NewBox.KeyDown += (_, e) => OnReturn(e, () => account.ChangeCommand.Execute(null));
        account.PropertyChanged += OnChanged;
        account.Finished += Hide;
        account.DeletionAsked += OnDeletionAsked;
        DialogParts.FollowWindow(this, Body, window => Body.Width = DialogParts.WidthIn(window, Widest));
        DialogParts.BeginAt(this, () => account.IsChanging ? CurrentBox.Box : PasswordButton);
        Refresh();
    }

    /// <summary>The dialog while it is open, for the smoke test to picture and close.</summary>
    internal static AccountDialog? Current { get; private set; }

    public AccountViewModel Account { get; }

    /// <summary>Shows it until the person closes it or nobody is signed in any longer, whatever is opened from it meanwhile.</summary>
    internal static async Task ShowAsync(ShellPlatform platform, AccountViewModel account, ProViewModel pro)
    {
        var dialog = new AccountDialog(account, pro);
        Current = dialog;
        try
        {
            await platform.ShowGuideAsync(dialog, () => account.IsOver);
        }
        finally
        {
            Current = null;
            account.PropertyChanged -= dialog.OnChanged;
            account.Finished -= dialog.Hide;
            account.DeletionAsked -= dialog.OnDeletionAsked;
            account.Closed();
            (dialog.CurrentBox.Password, dialog.NewBox.Password) = (string.Empty, string.Empty);
        }
    }

    private void OnChanged(object? sender, PropertyChangedEventArgs e) => Refresh();

    private void Refresh()
    {
        Line.Text = Account.Line;
        More.Text = Account.More;
        More.Visibility = Bind.Visible(Account.HasMore);
        DevicesTitle.Text = Account.DevicesTitle;
        Devices.Rows = Account.Devices;
        Devices.IsEnabled = OthersButton.IsEnabled = Account.CanSignOutDevices;
        OthersButton.Visibility = Bind.Visible(Account.CanSignOutOthers);
        Listing.IsActive = Account.IsListing;
        Listing.Visibility = Bind.Visible(Account.IsListing);
        Problem.Text = Account.Error ?? string.Empty;
        Problem.Visibility = Bind.VisibleIf(Account.Error);
        Temporary.Visibility = Bind.Visible(Account.IsTemporary);
        AddCodeButton.Visibility = Bind.Visible(Account.CanAddCode);
        Changed.Visibility = Bind.Visible(Account.IsChanged);
        CurrentBox.Password = Account.Current;
        NewBox.Password = Account.New;
        PasswordProblem.Text = Account.PasswordError ?? string.Empty;
        PasswordProblem.Visibility = Bind.VisibleIf(Account.PasswordError);
        Working.IsActive = Account.IsWorking;
        Working.Visibility = Bind.Visible(Account.IsWorking);
        Actions.Visibility = Bind.Collapsed(Account.IsChanging); // the fields take the place of all of them
        var (fields, changing) = (Bind.Visible(Account.IsChanging), PasswordPanel.Visibility == Visibility.Visible);
        PasswordPanel.Visibility = fields;
        if (Account.IsChanging == changing || !IsLoaded)
        {
            return;
        }

        if (Account.IsChanging)
        {
            Motion.Come(PasswordPanel, Movement.SectionComes(Motion.Moving, further: true));
            CurrentBox.Box.Focus(FocusState.Programmatic);
            PasswordPanel.StartBringIntoView();
        }
        else
        {
            PasswordButton.Focus(FocusState.Programmatic);
        }
    }

    /// <summary>Return in a field goes on with the password. The dialog's own answer to it is Done, which would close it.</summary>
    private static void OnReturn(KeyRoutedEventArgs e, Action goOn)
    {
        if (e.Key == VirtualKey.Enter)
        {
            e.Handled = true;
            goOn();
        }
    }

    private void OnDeletionAsked(DeleteAccountViewModel question) => _ = ProDialogs.AskDeletionAsync(AppHost.Platform, question, AppHost.L);
}
