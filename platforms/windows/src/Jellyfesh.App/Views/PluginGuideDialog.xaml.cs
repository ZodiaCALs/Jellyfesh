using System.ComponentModel;
using System.Numerics;
using Jellyfesh.App.Controls;
using Jellyfesh.App.Platform;
using Jellyfesh.App.Shell;
using Jellyfesh.App.Theming;
using Jellyfesh.Formatting;
using Jellyfesh.ViewModels;
using Microsoft.UI.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Documents;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Shapes;
using VirtualKey = Windows.System.VirtualKey;

namespace Jellyfesh.App.Views;

/// <summary>
/// The plugin guide's dialog (PluginGuideDialog.xaml): PluginGuideViewModel turns its pages, this lays them
/// out, gives them their icons and tells Narrator which one shows. ← and → turn the pages, Enter goes on and
/// Esc closes it.
/// </summary>
public sealed partial class PluginGuideDialog : ContentDialog
{
    private const double PageWidth = 512;
    private const double PageHeight = 540;

    /// <summary>Below this the foot has the dots over its buttons.</summary>
    private const double Narrow = 430;

    public PluginGuideDialog(PluginGuideViewModel guide)
    {
        Guide = guide;
        Plugins = guide.Plugins!;
        InitializeComponent();
        var l = AppHost.L;
        Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(this, guide.Title);
        SkipButton.Content = l.Get("PluginGuide_Skip");
        BackButton.Content = l.Get("Shortcut_Back");
        Say(SourcesLine, l.Get("PluginGuide_WhatSources"));
        Say(ExtensionsLine, l.Get("PluginGuide_WhatExtensions"));
        foreach (var _ in guide.Pages)
        {
            Dots.Children.Add(new Ellipse { Width = 7, Height = 7 });
        }

        guide.PropertyChanged += OnGuideChanged;
        guide.Finished += Hide;
        Plugins.SignInRequested += SourceDialogs.ShowSignIn;
        Opened += OnOpened;
        DialogParts.BeginAt(this, () => NextButton);
        ShowPage();
    }

    /// <summary>The guide while it is open, for the smoke test to picture and close it.</summary>
    internal static PluginGuideDialog? Current { get; private set; }

    /// <summary>Shows the guide until the person closes it, whatever is opened from it meanwhile.</summary>
    internal static async Task ShowAsync(ShellPlatform platform, PluginGuideViewModel guide)
    {
        var dialog = new PluginGuideDialog(guide);
        dialog.FitWindow(AppHost.Window.Content.XamlRoot);
        Current = dialog;
        try
        {
            await platform.ShowGuideAsync(dialog);
        }
        finally
        {
            Current = null;
            dialog.Leave();
            guide.Closed();
        }
    }

    public PluginGuideViewModel Guide { get; }

    /// <summary>The settings' model, whose controls these are.</summary>
    public SettingsViewModel Plugins { get; }

    /// <summary>The guide is over: nothing of it listens any longer.</summary>
    public void Leave()
    {
        Guide.PropertyChanged -= OnGuideChanged;
        Guide.Finished -= Hide;
        Plugins.SignInRequested -= SourceDialogs.ShowSignIn;
        if (XamlRoot is { } root)
        {
            root.Changed -= OnRootChanged;
        }
    }

    /// <summary>Whether a page's own part shows.</summary>
    private Visibility On(PluginGuidePage page, string name) => Bind.Visible(page.ToString() == name);

    private void OnOpened(ContentDialog sender, ContentDialogOpenedEventArgs args)
    {
        XamlRoot.Changed -= OnRootChanged;
        XamlRoot.Changed += OnRootChanged;
        Announce();
    }

    private void OnRootChanged(XamlRoot sender, XamlRootChangedEventArgs args) => FitWindow(sender);

    /// <summary>As high on every page, so the buttons stay where they are, and inside the window (the dialog keeps 16 around it).</summary>
    internal void FitWindow(XamlRoot root)
    {
        FillWindow(root.Size);
        Body.Width = Math.Clamp(root.Size.Width - 82, 270, PageWidth);
        Body.Height = Math.Clamp(root.Size.Height - 76, 300, PageHeight);
        Grid.SetRow(Dots, Body.Width < Narrow ? 0 : 1);
    }

    /// <summary>
    /// WinUI makes the dialog, or the root of its template, as large as the window, with the sheet in its middle, and
    /// follows the window's size only while the dialog is shown the first time: once a question had taken its place,
    /// the guide was left beside a window that got smaller.
    /// </summary>
    private void FillWindow(Windows.Foundation.Size window)
    {
        for (DependencyObject? around = Body; around is not null; around = VisualTreeHelper.GetParent(around))
        {
            if (around is FrameworkElement part && (part.Name == "LayoutRoot" || ReferenceEquals(part, this)) && !double.IsNaN(part.Width))
            {
                (part.Width, part.Height) = (window.Width, window.Height);
            }
        }
    }

    private void OnGuideChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (string.IsNullOrEmpty(e.PropertyName))
        {
            ShowPage();
            Announce();
        }
    }

    private void ShowPage()
    {
        PageIcon.Data = Bind.Glyph(Guide.Page switch
        {
            PluginGuidePage.WhatPluginsAre => "IconPlugin",
            PluginGuidePage.AddSource => "IconSources",
            PluginGuidePage.Unofficial => "IconShield",
            PluginGuidePage.Manage => "IconSettings",
            _ => "IconDownload",
        });
        for (var i = 0; i < Dots.Children.Count; i++)
        {
            ((Ellipse)Dots.Children[i]).Fill = (Brush)Application.Current.Resources[i == Guide.Index ? "JfAccent" : "JfInk30"];
        }

        Scroller.ChangeView(null, 0, null, disableAnimation: true);
        if (AppHost.App.ReduceMotion)
        {
            Motion.Enter(PagePanel, Vector3.Zero, TokenValues.Duration(1), TokenValues.Fluid);
        }
        else
        {
            Motion.Enter(PagePanel, new Vector3(0, 8, 0), TokenValues.Duration(2), TokenValues.Fluid);
        }

        // Skip and Back come and go with the pages: a focus that went with one of them goes on from Continue.
        if (XamlRoot is { } root && FocusManager.GetFocusedElement(root) is not (Button { Visibility: Visibility.Visible } or ToggleSwitch))
        {
            NextButton.Focus(FocusState.Programmatic);
        }
    }

    /// <summary>Narrator says which page shows; the dots say it to everyone else.</summary>
    private void Announce()
    {
        if (IsLoaded && (FrameworkElementAutomationPeer.FromElement(PageTitle) ?? FrameworkElementAutomationPeer.CreatePeerForElement(PageTitle)) is { } peer)
        {
            peer.RaiseNotificationEvent(AutomationNotificationKind.Other, AutomationNotificationProcessing.MostRecent, $"{Guide.PageTitle}. {Guide.PlaceText}", "Jellyfesh.PluginGuide");
        }
    }

    private void OnPreviewKeyDown(object sender, KeyRoutedEventArgs e)
    {
        if (e.Key is VirtualKey.Left or VirtualKey.Right)
        {
            Guide.Turn(e.Key == VirtualKey.Right ? 1 : -1);
            e.Handled = true;
        }
    }

    private async void OnPresetClick(object sender, RoutedEventArgs e)
    {
        try
        {
            if ((sender as FrameworkElement)?.Tag is SourcePresetViewModel preset)
            {
                await SourceDialogs.ConnectAsync(preset, Plugins.Connect);
            }
        }
        catch (Exception error)
        {
            // async void: an exception would end the app.
            AppLog.Write("connecting from the plugin guide failed", error);
        }
    }

    /// <summary>A line whose first word is bold ("**Sources** play music…").</summary>
    private static void Say(TextBlock line, string text)
    {
        foreach (var (part, strong) in Emphasis.Parts(text))
        {
            line.Inlines.Add(new Run { Text = part, FontWeight = strong ? FontWeights.SemiBold : FontWeights.Normal });
        }
    }
}
