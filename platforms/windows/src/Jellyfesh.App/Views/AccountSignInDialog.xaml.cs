using System.ComponentModel;
using Jellyfesh.App.Controls;
using Jellyfesh.App.Platform;
using Jellyfesh.App.Shell;
using Jellyfesh.Drawing;
using Jellyfesh.Formatting;
using Jellyfesh.ViewModels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace Jellyfesh.App.Views;

/// <summary>Sign In to Jellyfesh Pro (AccountSignInDialog.xaml), in its two forms.</summary>
public sealed partial class AccountSignInDialog : ContentDialog
{
    private const double Widest = 432;

    private AccountForm _form;

    public AccountSignInDialog(AccountSignInViewModel account)
    {
        Account = account;
        InitializeComponent();
        var l = AppHost.L;
        CloseButtonText = l.Get("Action_Cancel");
        Intro.Text = l.Get("Account_Intro");
        NamePart.Label = l.Get("Account_Name");
        PasswordPart.Label = l.Get("Account_Password");
        CodeBox.PlaceholderText = l.Get("Code_Placeholder");
        CodeJoins.Text = account.CodeJoinsText;
        Sent.Text = l.Get("Account_Sent");
        BackText.Text = l.Get("Shortcut_Back");
        MakeButton.Content = l.Get("Account_MakeLabel");
        CodeButton.Content = l.Get("Account_CodeInstead");
        BackButton.Command = account.BackCommand;
        MakeButton.Command = account.MakeInsteadCommand;
        CodeButton.Command = account.EnterCodeInsteadCommand;
        Devices.Does = l.Get("Account_SignOutAndIn");
        Devices.Chosen += device => account.SignOutAndInCommand.Execute(device);
        NameBox.Text = account.Name;
        PasswordBox.Changed += typed => account.Password = typed;
        account.PropertyChanged += OnChanged;
        account.Finished += Hide;
        // Signed out from elsewhere: the name is there, and the password is asked for.
        DialogParts.BeginAt(this, () => account.Name.Length > 0 && NameBox.Text == account.Name && PasswordBox.Password.Length == 0 ? PasswordBox.Box : NameBox);
        Refresh();
    }

    /// <summary>The dialog while it is open, for the smoke test to picture and close.</summary>
    internal static AccountSignInDialog? Current { get; private set; }

    public AccountSignInViewModel Account { get; }

    /// <summary>Shows it until the person closes it, this PC is signed in, or the code is chosen instead.</summary>
    internal static async Task ShowAsync(ShellPlatform platform, AccountSignInViewModel account)
    {
        var dialog = new AccountSignInDialog(account);
        dialog.FitWindow(AppHost.Window.Content.XamlRoot);
        Current = dialog;
        try
        {
            await platform.ShowAsync(dialog);
        }
        finally
        {
            Current = null;
            account.PropertyChanged -= dialog.OnChanged;
            account.Finished -= dialog.Hide;
            account.Closed();
            dialog.PasswordBox.Password = string.Empty; // it is in no field that is not shown
        }
    }

    private void FitWindow(XamlRoot root) => Body.Width = DialogParts.WidthIn(root, Widest);

    private void OnChanged(object? sender, PropertyChangedEventArgs e) => Refresh();

    private void Refresh()
    {
        Title = Account.Title;
        Intro.Visibility = Bind.Collapsed(Account.IsMaking);
        NamePart.Note = Account.NameNote;
        PasswordPart.Note = Account.PasswordNote;
        CodePart.Visibility = Bind.Visible(Account.AsksForCode);
        CodePart.Label = Account.CodeLabel;
        CodePart.Note = Account.CodeNote;
        CodeJoins.Visibility = Bind.Visible(Account.CodeJoins);
        Problem.Text = Account.Error ?? string.Empty;
        Problem.Visibility = Bind.VisibleIf(Account.Error);
        Devices.Rows = Account.Devices;
        BackButton.Visibility = Bind.Visible(Account.IsMaking);
        MakeButton.Visibility = Bind.Visible(Account.OffersAccount);
        CodeButton.Visibility = Bind.Visible(Account.OffersCode);
        Working.IsActive = Account.IsWorking;
        Working.Visibility = Bind.Visible(Account.IsWorking);
        PrimaryButtonText = Account.ActionLabel;
        IsPrimaryButtonEnabled = Account.CanGo;
        if (_form != Account.Form)
        {
            _form = Account.Form;
            Motion.Come(FormPanel, Movement.SectionComes(Motion.Moving, further: Account.IsMaking));
            if (NameBox.Text.Length == 0)
            {
                NameBox.Focus(FocusState.Programmatic);
            }
            else if (PasswordBox.Password.Length == 0)
            {
                PasswordBox.Box.Focus(FocusState.Programmatic);
            }
        }
    }

    private void OnNameTyped(object sender, TextChangedEventArgs e) => Account.Name = NameBox.Text;

    private void OnCodeTyped(object sender, TextChangedEventArgs e) => Account.Code = CodeBox.Text;

    private void OnPrimaryClick(ContentDialog sender, ContentDialogButtonClickEventArgs args)
    {
        args.Cancel = true; // open until the core has answered
        Account.GoCommand.Execute(null);
    }
}
