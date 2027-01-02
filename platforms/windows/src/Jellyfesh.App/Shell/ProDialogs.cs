using Jellyfesh.App.Controls;
using Jellyfesh.App.Platform;
using Jellyfesh.App.Views;
using Jellyfesh.Formatting;
using Jellyfesh.ViewModels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;

namespace Jellyfesh.App.Shell;

/// <summary>
/// The Pro sheet, Enter Code, Sign In This Device and the question before Delete Account (docs/ui.md, "AI
/// Lyrics, Customize and Pro", "Accounts"; ADR-0032, ADR-0054, ADR-0057), as content dialogs over the window.
/// What they offer and what the core answered come from their view models; these only lay them out. The
/// accounts' sheets are Views/AccountSignInDialog and Views/AccountDialog.
/// </summary>
internal static class ProDialogs
{
    /// <summary>The one of these that is open, for the smoke test to picture and close.</summary>
    internal static ContentDialog? Current { get; private set; }

    /// <summary>
    /// "Jellyfesh Pro": what Pro is, Buy and Restore Purchases (store builds), Sign In This Device… while Pro
    /// is paused for it, Sign In…, Enter Code…, Not Now, and the Licence Agreement and Privacy Policy.
    /// </summary>
    public static async Task ShowSheetAsync(ShellPlatform platform, ProViewModel pro, ILocalizer l)
    {
        Action? next = null; // one dialog at a time: the sheet closes, then the next one opens
        var panel = new StackPanel { Spacing = 12, MaxWidth = 440 };
        panel.Children.Add(new TextBlock { Text = l.Get("Pro_Pitch"), TextWrapping = TextWrapping.Wrap });
        var dialog = new ContentDialog
        {
            Title = l.Get("Pro_Title"),
            Content = panel,
            CloseButtonText = l.Get("Pro_NotNow"),
            DefaultButton = ContentDialogButton.Close,
        };

        var actions = DialogParts.Row();
        if (pro.CanBuy)
        {
            actions.Children.Add(Button(pro.BuyLabel, accent: true, async () => await pro.BuyCommand.ExecuteAsync(null)));
            actions.Children.Add(Button(l.Get("Pro_RestoreLabel"), accent: false, async () => await pro.RestoreCommand.ExecuteAsync(null)));
        }

        Button Then(string text, bool accent, System.Windows.Input.ICommand command) => Button(text, accent, () =>
        {
            next = () => command.Execute(null);
            dialog.Hide();
            return Task.CompletedTask;
        });

        if (pro.NeedsSignIn)
        {
            panel.Children.Add(new TextBlock { Text = pro.Status, TextWrapping = TextWrapping.Wrap });
            actions.Children.Add(Then(l.Get("Pro_SignInDeviceLabel"), accent: !pro.CanBuy, pro.ShowSignInCommand));
        }

        if (pro.CanSignInAccount)
        {
            actions.Children.Add(Then(l.Get("Pro_SignInLabel"), accent: !pro.CanBuy && !pro.NeedsSignIn, pro.SignInAccountCommand));
        }

        if (pro.CanEnterCode)
        {
            actions.Children.Add(Then(l.Get("Pro_EnterCodeLabel"), accent: !pro.CanBuy && !pro.NeedsSignIn && !pro.CanSignInAccount, pro.EnterCodeCommand));
        }

        if (actions.Children.Count > 0)
        {
            panel.Children.Add(actions);
        }

        if (pro.Links is { } links)
        {
            panel.Children.Add(DialogParts.Row(
                DialogParts.Link(l.Get("Legal_LicenceAgreementLabel"), () => pro.OpenLicenceAgreementCommand.Execute(null)),
                DialogParts.Link(l.Get("Legal_PrivacyPolicyLabel"), () => pro.OpenPrivacyPolicyCommand.Execute(null))));
        }

        // Pro bought or restored meanwhile: the sheet has done its work.
        void OnPro(object? sender, System.ComponentModel.PropertyChangedEventArgs e)
        {
            if (pro.IsActive)
            {
                dialog.Hide();
            }
        }

        pro.PropertyChanged += OnPro;
        Current = dialog;
        try
        {
            await platform.ShowAsync(dialog);
        }
        finally
        {
            Current = null;
            pro.PropertyChanged -= OnPro;
        }

        next?.Invoke();
    }

    /// <summary>
    /// Sign In This Device: why the code asks for it, what the server keeps, until when Pro stays on
    /// without it, Not Now and Sign In This Device, which reads "Signing In…" while it runs. It stays open
    /// when a try failed, with the reason above its buttons, and closes by itself once this PC is signed
    /// in. When it opened by itself, a key meant for something else sends nothing: it takes none in its
    /// first second.
    /// </summary>
    public static async Task ShowSignInAsync(ShellPlatform platform, ProViewModel pro, SignInDeviceViewModel offer, ILocalizer l)
    {
        var until = Paragraph(offer.UntilText);
        var error = ErrorLine();
        var working = new ProgressRing { Width = 20, Height = 20, IsActive = false, HorizontalAlignment = HorizontalAlignment.Left };
        var panel = new StackPanel { Spacing = 12, MaxWidth = 480 };
        panel.Children.Add(Paragraph(offer.WhyText));
        panel.Children.Add(Paragraph(offer.KeptText));
        panel.Children.Add(until);
        panel.Children.Add(error);
        panel.Children.Add(working);
        var ready = !offer.OpenedByItself;
        var dialog = new ContentDialog
        {
            Title = offer.Title,
            Content = panel,
            PrimaryButtonText = offer.ActionLabel,
            PrimaryButtonStyle = (Style)Application.Current.Resources["JfAccentPillStyle"],
            CloseButtonText = l.Get("Pro_NotNow"),
            DefaultButton = ready ? ContentDialogButton.Primary : ContentDialogButton.None,
        };

        void Refresh()
        {
            until.Text = offer.UntilText;
            Say(error, offer.ErrorText);
            working.IsActive = offer.IsSigningIn;
            working.Visibility = offer.IsSigningIn ? Visibility.Visible : Visibility.Collapsed;
            dialog.PrimaryButtonText = offer.ActionLabel;
            dialog.IsPrimaryButtonEnabled = offer.CanSignIn;
        }

        dialog.Opened += async (_, _) =>
        {
            await Task.Delay(1000);
            ready = true;
            dialog.DefaultButton = ContentDialogButton.Primary;
        };
        dialog.PrimaryButtonClick += (_, e) =>
        {
            e.Cancel = true; // open until the core has signed this PC in
            if (ready)
            {
                offer.SignInCommand.Execute(null);
            }
        };
        offer.PropertyChanged += (_, _) => Refresh();
        offer.Finished += dialog.Hide;
        Refresh();
        Current = dialog;
        try
        {
            await platform.ShowAsync(dialog);
        }
        finally
        {
            Current = null;
            offer.Closed();
        }

        if (offer.NeedsCode)
        {
            pro.EnterCodeCommand.Execute(null);
        }
    }

    /// <summary>
    /// Enter Code: the code (XXXXX-XXXXX-XXXXX-XXXXX), what entering it sends, Cancel and Activate, which
    /// reads "Checking…" while the core reads the code list. The dialog stays open until the core kept the
    /// code, and says why it did not in the app's words.
    /// </summary>
    public static async Task ShowCodeEntryAsync(ShellPlatform platform, CodeEntryViewModel entry, ILocalizer l)
    {
        var box = new TextBox
        {
            Header = l.Get("Code_Label"),
            PlaceholderText = l.Get("Code_Placeholder"),
            MinWidth = 320,
            CharacterCasing = CharacterCasing.Upper,
            IsSpellCheckEnabled = false,
        };
        var error = ErrorLine();
        var sent = new TextBlock { Text = entry.SentText, Style = (Style)Application.Current.Resources["JfSecondaryBodyText"], FontSize = 13, TextWrapping = TextWrapping.Wrap };
        var working = new ProgressRing { Width = 20, Height = 20, IsActive = false, HorizontalAlignment = HorizontalAlignment.Left };
        var panel = new StackPanel { Spacing = 8, MaxWidth = 440 };
        panel.Children.Add(box);
        panel.Children.Add(sent);
        panel.Children.Add(error);
        panel.Children.Add(working);
        var dialog = new ContentDialog
        {
            Title = l.Get("Code_Title"),
            Content = panel,
            PrimaryButtonText = entry.ActivateLabel,
            CloseButtonText = l.Get("Action_Cancel"),
            DefaultButton = ContentDialogButton.Primary,
            IsPrimaryButtonEnabled = false,
        };

        void Refresh()
        {
            dialog.IsPrimaryButtonEnabled = entry.CanActivate;
            dialog.PrimaryButtonText = entry.ActivateLabel;
            working.IsActive = entry.IsWorking;
            working.Visibility = entry.IsWorking ? Visibility.Visible : Visibility.Collapsed;
            sent.Text = entry.SentText;
            Say(error, entry.Error);
        }

        box.TextChanged += (_, _) =>
        {
            entry.Code = box.Text;
            Refresh();
        };
        dialog.PrimaryButtonClick += (_, e) =>
        {
            e.Cancel = true; // open until the core answers
            entry.ActivateCommand.Execute(null);
            Refresh();
        };
        entry.PropertyChanged += (_, _) => Refresh();
        entry.Activated += dialog.Hide;
        Refresh();
        Current = dialog;
        try
        {
            await platform.ShowAsync(dialog);
        }
        finally
        {
            Current = null;
            entry.Close();
        }
    }

    /// <summary>Sign In to Jellyfesh Pro (ADR-0057); Enter Code follows once it has closed, when that is chosen instead.</summary>
    public static async Task ShowAccountSignInAsync(ShellPlatform platform, ProViewModel pro, AccountSignInViewModel account)
    {
        await AccountSignInDialog.ShowAsync(platform, account);
        if (account.WantsCode)
        {
            pro.EnterCodeCommand.Execute(null);
        }
    }

    /// <summary>
    /// Delete the Account “{name}”?: what goes with it, the password, Cancel and Delete Account. It stays open until the
    /// account is gone, or says why it is not.
    /// </summary>
    public static async Task AskDeletionAsync(ShellPlatform platform, DeleteAccountViewModel question, ILocalizer l)
    {
        var password = new PasswordField();
        var error = ErrorLine();
        var working = new ProgressRing { Width = 20, Height = 20, IsActive = false, HorizontalAlignment = HorizontalAlignment.Left };
        var panel = new StackPanel { Spacing = 14, MaxWidth = 440 };
        panel.Children.Add(Paragraph(question.Body));
        panel.Children.Add(new LabelledField { Label = l.Get("Account_Password"), Field = password });
        panel.Children.Add(error);
        panel.Children.Add(working);
        var dialog = new ContentDialog
        {
            Title = question.Title,
            Content = panel,
            PrimaryButtonText = l.Get("Account_DeleteAction"),
            PrimaryButtonStyle = (Style)Application.Current.Resources["JfDangerPillStyle"],
            CloseButtonText = l.Get("Action_Cancel"),
            DefaultButton = ContentDialogButton.None, // Return never deletes by itself
        };

        void Refresh()
        {
            Say(error, question.Error);
            working.IsActive = question.IsWorking;
            working.Visibility = question.IsWorking ? Visibility.Visible : Visibility.Collapsed;
            dialog.IsPrimaryButtonEnabled = question.CanDelete;
        }

        password.Changed += typed => question.Password = typed;
        dialog.PrimaryButtonClick += (_, e) =>
        {
            e.Cancel = true; // open until the core answers
            question.DeleteCommand.Execute(null);
        };
        question.PropertyChanged += (_, _) => Refresh();
        question.Finished += dialog.Hide;
        DialogParts.BeginAt(dialog, () => password.Box);
        Refresh();
        Current = dialog;
        try
        {
            await platform.ShowAsync(dialog);
        }
        finally
        {
            Current = null;
            question.Closed();
            password.Password = string.Empty;
        }
    }

    private static TextBlock Paragraph(string text) => new() { Text = text, TextWrapping = TextWrapping.Wrap };

    /// <summary>Why something did not work, in the danger colour, read out as soon as it comes.</summary>
    private static TextBlock ErrorLine()
    {
        var error = Paragraph(string.Empty);
        error.Visibility = Visibility.Collapsed;
        if (Application.Current.Resources.TryGetValue("JfDanger", out var danger) && danger is Brush brush)
        {
            error.Foreground = brush;
        }

        AutomationProperties.SetLiveSetting(error, Microsoft.UI.Xaml.Automation.Peers.AutomationLiveSetting.Assertive);
        return error;
    }

    private static void Say(TextBlock error, string? why)
    {
        error.Text = why ?? string.Empty;
        error.Visibility = string.IsNullOrEmpty(why) ? Visibility.Collapsed : Visibility.Visible;
    }

    private static Button Button(string text, bool accent, Func<Task> click)
    {
        async void Run()
        {
            try
            {
                await click();
            }
            catch (Exception e)
            {
                // async void: an exception would end the app.
                AppLog.Write($"{text} failed", e);
            }
        }

        return DialogParts.Button(text, Run, accent ? "JfAccentPillStyle" : "JfPillStyle");
    }
}
