using Jellyfesh.App.Platform;
using Jellyfesh.Formatting;
using Jellyfesh.ViewModels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;

namespace Jellyfesh.App.Shell;

/// <summary>
/// The Pro sheet and Enter Code (docs/ui.md, "AI Lyrics, Customize and Pro"; ADR-0032), as content
/// dialogs over the window. What they offer and what the core answered come from ProViewModel and
/// CodeEntryViewModel; these only lay them out.
/// </summary>
internal static class ProDialogs
{
    /// <summary>
    /// "Jellyfesh Pro": what Pro is, Buy and Restore Purchases (store builds), Enter Code…, Not Now,
    /// and the Licence Agreement and Privacy Policy.
    /// </summary>
    public static async Task ShowSheetAsync(ShellPlatform platform, ProViewModel pro, ILocalizer l)
    {
        var enterCode = false;
        var panel = new StackPanel { Spacing = 12, MaxWidth = 440 };
        panel.Children.Add(new TextBlock { Text = l.Get("Pro_Pitch"), TextWrapping = TextWrapping.Wrap });
        var dialog = new ContentDialog
        {
            Title = l.Get("Pro_Title"),
            Content = panel,
            CloseButtonText = l.Get("Pro_NotNow"),
            DefaultButton = ContentDialogButton.Close,
        };

        var actions = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8 };
        if (pro.CanBuy)
        {
            actions.Children.Add(Button(pro.BuyLabel, accent: true, async () => await pro.BuyCommand.ExecuteAsync(null)));
            actions.Children.Add(Button(l.Get("Pro_RestoreLabel"), accent: false, async () => await pro.RestoreCommand.ExecuteAsync(null)));
        }

        if (pro.CanEnterCode)
        {
            // One dialog at a time: the sheet closes, then Enter Code opens.
            actions.Children.Add(Button(l.Get("Pro_EnterCodeLabel"), accent: !pro.CanBuy, () =>
            {
                enterCode = true;
                dialog.Hide();
                return Task.CompletedTask;
            }));
        }

        if (actions.Children.Count > 0)
        {
            panel.Children.Add(actions);
        }

        if (pro.Links is { } links)
        {
            var legal = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 4 };
            legal.Children.Add(Link(l.Get("Legal_LicenceAgreementLabel"), () => pro.OpenLicenceAgreementCommand.Execute(null)));
            legal.Children.Add(Link(l.Get("Legal_PrivacyPolicyLabel"), () => pro.OpenPrivacyPolicyCommand.Execute(null)));
            panel.Children.Add(legal);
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
        try
        {
            await platform.ShowAsync(dialog);
        }
        finally
        {
            pro.PropertyChanged -= OnPro;
        }

        if (enterCode)
        {
            pro.EnterCodeCommand.Execute(null);
        }
    }

    /// <summary>
    /// Enter Code: the code (XXXXX-XXXXX-XXXXX-XXXXX), Cancel and Activate, which reads "Checking…"
    /// while the core reads the code list. The dialog stays open until the core kept the code, and
    /// says why it did not in the app's words.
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
        var error = new TextBlock { TextWrapping = TextWrapping.Wrap, Visibility = Visibility.Collapsed };
        if (Application.Current.Resources.TryGetValue("JfDanger", out var danger) && danger is Brush brush)
        {
            error.Foreground = brush;
        }

        AutomationProperties.SetLiveSetting(error, Microsoft.UI.Xaml.Automation.Peers.AutomationLiveSetting.Assertive);
        var working = new ProgressRing { Width = 20, Height = 20, IsActive = false, HorizontalAlignment = HorizontalAlignment.Left };
        var panel = new StackPanel { Spacing = 8 };
        panel.Children.Add(box);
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
            error.Text = entry.Error ?? string.Empty;
            error.Visibility = string.IsNullOrEmpty(entry.Error) ? Visibility.Collapsed : Visibility.Visible;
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
        try
        {
            await platform.ShowAsync(dialog);
        }
        finally
        {
            entry.Close();
        }
    }

    private static Button Button(string text, bool accent, Func<Task> click)
    {
        var button = new Button { Content = text };
        if (Application.Current.Resources.TryGetValue(accent ? "JfAccentPillStyle" : "JfChipButtonStyle", out var style) && style is Style s)
        {
            button.Style = s;
        }

        button.Click += async (_, _) =>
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
        };
        return button;
    }

    private static HyperlinkButton Link(string text, Action open)
    {
        var link = new HyperlinkButton { Content = text };
        link.Click += (_, _) => open();
        return link;
    }
}
