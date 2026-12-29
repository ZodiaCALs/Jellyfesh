using Jellyfesh.App.Platform;
using Jellyfesh.Formatting;
using Jellyfesh.ViewModels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;

namespace Jellyfesh.App.Shell;

/// <summary>
/// The welcome guide (ADR-0042; docs/ui.md, "Welcome Guide") as a content dialog over the window:
/// where Jellyfesh is installed (the app's own folder), what is free, what Jellyfesh Pro adds and how
/// this build unlocks it, privacy in short, and the Licence Agreement, Privacy Policy and Terms of Sale
/// as links to the website (links only: they are drafts until final). WelcomeViewModel decides what it
/// says and records that it was seen once the dialog has been open and closes.
/// </summary>
internal static class WelcomeDialog
{
    /// <summary>The guide while it is open, for the smoke test to close it.</summary>
    internal static ContentDialog? Current { get; private set; }

    public static async Task ShowAsync(ShellPlatform platform, WelcomeViewModel welcome, ILocalizer l)
    {
        var panel = new StackPanel { Spacing = 8, MaxWidth = 480 };
        panel.Children.Add(Paragraph(l.Get("Welcome_Tagline"), dim: true));
        panel.Children.Add(Heading(l.Get("Welcome_WhereTitle")));
        panel.Children.Add(Paragraph(l.Get("Welcome_InstalledHere")));
        var path = Paragraph(welcome.InstallPath, dim: true);
        path.FontFamily = new FontFamily("Cascadia Mono, Consolas");
        path.IsTextSelectionEnabled = true;
        panel.Children.Add(path);
        panel.Children.Add(Paragraph(l.Get("Welcome_KeptApart")));
        panel.Children.Add(Heading(l.Get("Welcome_FreeTitle")));
        panel.Children.Add(Paragraph(l.Get("Welcome_Free")));
        panel.Children.Add(Heading(l.Get("Pro_Title")));
        panel.Children.Add(Paragraph(l.Get("Pro_Pitch")));
        foreach (var line in welcome.ProLines)
        {
            panel.Children.Add(Paragraph(welcome.Text(line)));
        }

        panel.Children.Add(Heading(l.Get("Welcome_PrivacyTitle")));
        panel.Children.Add(Paragraph(l.Get("Welcome_Privacy")));
        panel.Children.Add(Paragraph(welcome.CodeCheck));
        if (welcome.Links is { } links)
        {
            var legal = DialogParts.Row(
                DialogParts.Link(l.Get("Legal_LicenceAgreementLabel"), () => platform.OpenUrl(links.LicenceAgreement.ToString())),
                DialogParts.Link(l.Get("Legal_PrivacyPolicyLabel"), () => platform.OpenUrl(links.PrivacyPolicy.ToString())),
                DialogParts.Link(l.Get("Legal_TermsOfSaleLabel"), () => platform.OpenUrl(links.TermsOfSale.ToString())));
            legal.Margin = new Thickness(0, 6, 0, 0);
            panel.Children.Add(legal);
        }

        var dialog = new ContentDialog
        {
            Title = l.Get("Welcome_Title"),
            Content = panel,
            CloseButtonText = l.Get("Welcome_Continue"),
            CloseButtonStyle = (Style)Application.Current.Resources["JfAccentPillStyle"],
            DefaultButton = ContentDialogButton.Close,
        };
        // Only a guide that was shown counts as seen (another dialog may be open: ShellPlatform shows
        // one at a time and skips the rest).
        var opened = false;
        dialog.Opened += (_, _) =>
        {
            opened = true;

            // Enter goes on: WinUI gives the focus to the first link in it.
            Visuals.All<Button>(dialog).FirstOrDefault(b => b.Name == "CloseButton")?.Focus(FocusState.Programmatic);
        };
        Current = dialog;
        try
        {
            await platform.ShowAsync(dialog);
        }
        finally
        {
            Current = null;
            if (opened)
            {
                welcome.Closed();
            }
        }
    }

    private static TextBlock Heading(string text)
    {
        var heading = new TextBlock { Text = text, TextWrapping = TextWrapping.Wrap, Margin = new Thickness(0, 6, 0, 0) };
        if (Application.Current.Resources.TryGetValue("BodyStrongTextBlockStyle", out var style) && style is Style s)
        {
            heading.Style = s;
        }

        AutomationProperties.SetHeadingLevel(heading, AutomationHeadingLevel.Level2);
        return heading;
    }

    private static TextBlock Paragraph(string text, bool dim = false)
    {
        var paragraph = new TextBlock { Text = text, TextWrapping = TextWrapping.Wrap };
        if (dim && Application.Current.Resources.TryGetValue("JfInk70", out var ink) && ink is Brush brush)
        {
            paragraph.Foreground = brush;
        }

        return paragraph;
    }
}
