using System.ComponentModel;
using System.Diagnostics;
using System.Reflection;
using Jellyfesh.App.Controls;
using Jellyfesh.App.Platform;
using Jellyfesh.App.Shell;
using Jellyfesh.App.Theming;
using Jellyfesh.Appearance;
using Jellyfesh.Drawing;
using Jellyfesh.Formatting;
using Jellyfesh.Interop;
using Jellyfesh.Services;
using Jellyfesh.Settings;
using Jellyfesh.ViewModels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Microsoft.UI.Xaml.Navigation;

namespace Jellyfesh.App.Views;

/// <summary>A section of Settings, for links that open one directly (Sources Settings…).</summary>
public enum SettingsSection
{
    Appearance,
    Playback,
    Library,
    Downloads,
    Sources,
    Extensions,
    About,
}

public sealed partial class SettingsPage : JfPage
{
    /// <summary>The sections in every app's order (docs/ui.md, "Settings") and their names' string keys.</summary>
    private static readonly (SettingsSection Section, string Label)[] SectionLabels =
    [
        (SettingsSection.Appearance, "Section_Appearance"),
        (SettingsSection.Playback, "Section_Playback"),
        (SettingsSection.Library, "Section_Library"),
        (SettingsSection.Downloads, "Section_Downloads"),
        (SettingsSection.Sources, "Section_Sources"),
        (SettingsSection.Extensions, "Section_Extensions"),
        (SettingsSection.About, "Section_About"),
    ];

    private readonly Dictionary<SettingsSection, SidebarItem> _sections = [];
    private bool _syncing;

    /// <summary>How far the strip of sections fades at an end, and the settings under it.</summary>
    private const double EdgeRoom = 40;
    private const double TopRoom = 20;
    private EdgeFade? _sectionEdges;
    private EdgeFade? _topEdge;

    /// <summary>The section shown: looks tried in it and not kept go when another is chosen (ADR-0046).</summary>
    private SettingsSection _shown = SettingsSection.Appearance;

    public SettingsPage()
    {
        ViewModel = AppHost.App.CreateSettings(AppAssets.IconPreview);
        PageModel = ViewModel;
        InitializeComponent();
        ViewModel.PropertyChanged += OnViewModelChanged;
        Mini.PropertyChanged += OnMiniChanged;
        ViewModel.Trial.PropertyChanged += OnTrialChanged;
        ViewModel.Proxy.PropertyChanged += (_, e) =>
        {
            if (e.PropertyName == nameof(ProxyViewModel.ModeIndex))
            {
                SyncChoices();
            }
        };
        ViewModel.Player.PropertyChanged += OnPlayerChanged;
        ViewModel.SignInRequested += OnSignInRequested;
        ViewModel.ExtensionsRequested += () => ShowSection(SettingsSection.Extensions); // Customize…
        ViewModel.OpeningRequested += AppHost.Window.PlayOpening;
        LyricsWeightRow.Model = LyricsColourRow.Model = LyricsFonts.Model = ViewModel.LyricsLook;
        LyricsColourRow.OwnAsked += OnLyricsColourAsked;
        BuildSections();
        ShowSection(SettingsSection.Appearance);
        Loaded += (_, _) =>
        {
            AppHost.App.ThemeChanged += OnThemeChanged;
            BuildSwatches();
            OnThemeChanged();
            SyncChoices();
            ViewModel.SystemSolidGlass = AppHost.Window.SystemSolidGlass;
            ViewModel.SystemStandsStill = AppHost.App.SystemStandsStill;
        };
        Unloaded += (_, _) => AppHost.App.ThemeChanged -= OnThemeChanged;
        LicencesButton.Visibility = Bind.Visible(File.Exists(NoticesPath) || Links is not null);
        WebsiteButton.Visibility = Bind.Visible(Links is not null);
        VersionText.Text = Version();
        AboutIcon.Source = new BitmapImage(AppAssets.IconPng(AppHost.App.AppIcon, 64));
    }

    public SettingsViewModel ViewModel { get; }

    /// <summary>The third-party notices the build puts in the app's Licences folder (scripts/build.ps1).</summary>
    private static string NoticesPath => AppFolders.Notices;

    /// <summary>The website and its licences page, when the build knows the website (JfWebsite).</summary>
    private static AboutInfo.Links? Links => AppHost.Website;

    protected override void OnNavigatedTo(NavigationEventArgs e)
    {
        if (e.Parameter is SettingsSection section)
        {
            ShowSection(section);
        }

        base.OnNavigatedTo(e);
    }

    protected override void OnNavigatedFrom(NavigationEventArgs e)
    {
        ViewModel.Leave();
        base.OnNavigatedFrom(e);
    }

    /// <summary>The trial bar came: once it shows, Narrator says "Trying a new look." (ADR-0046).</summary>
    private void OnTrialChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName != nameof(TrialViewModel.IsActive) || !ViewModel.Trial.IsActive)
        {
            return;
        }

        DispatcherQueue.TryEnqueue(() =>
        {
            if ((FrameworkElementAutomationPeer.FromElement(TrialTitle) ?? FrameworkElementAutomationPeer.CreatePeerForElement(TrialTitle)) is { } peer)
            {
                peer.RaiseNotificationEvent(
                    AutomationNotificationKind.Other, AutomationNotificationProcessing.ImportantMostRecent, ViewModel.Trial.Title, "TrialBar");
            }
        });
    }

    private static string Version()
    {
        var app = Assembly.GetExecutingAssembly().GetCustomAttribute<AssemblyInformationalVersionAttribute>()?.InformationalVersion;
        string? core;
        try
        {
            core = FfiCoreClient.LibraryVersion();
        }
        catch (Exception)
        {
            core = null;
        }

        return AboutInfo.Version(app, core, AppHost.L);
    }

    /// <summary>The section pills (Controls/SidebarItem in JfTabStyle), sharing the track's width.</summary>
    private void BuildSections()
    {
        var style = (Style)Application.Current.Resources["JfTabStyle"];
        foreach (var (section, label) in SectionLabels)
        {
            var item = new SidebarItem
            {
                Label = AppHost.L.Get(label),
                GroupName = "SettingsSections",
                Style = style,
                HorizontalAlignment = HorizontalAlignment.Stretch,
                Padding = new Thickness(12, 0, 12, 0),
            };
            var chosen = section;
            item.Click += (_, _) => ShowSection(chosen);
            Sections.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            Grid.SetColumn(item, Sections.Children.Count);
            Sections.Children.Add(item);
            _sections[section] = item;
        }
    }

    /// <summary>File Names: Enter sends the template (the preview follows each key).</summary>
    private void OnNameTemplateKeyDown(object sender, Microsoft.UI.Xaml.Input.KeyRoutedEventArgs e)
    {
        if (e.Key == Windows.System.VirtualKey.Enter)
        {
            ViewModel.Downloads.CommitNameTemplateCommand.Execute(null);
            e.Handled = true;
        }
    }

    /// <summary>File Names: leaving the field sends the template.</summary>
    private void OnNameTemplateLostFocus(object sender, RoutedEventArgs e) => ViewModel.Downloads.CommitNameTemplateCommand.Execute(null);

    /// <summary>File Names: an Add button puts its part at the end.</summary>
    private void OnAddNamePartClick(object sender, RoutedEventArgs e) =>
        ViewModel.Downloads.AddNamePartCommand.Execute((sender as FrameworkElement)?.Tag as NameChoice);

    /// <summary>Edit as Text shows or hides the template's field (ToggleButton.IsChecked is a bool?, the view model's a bool).</summary>
    private void OnEditNameAsTextClick(object sender, RoutedEventArgs e)
    {
        if (sender is Microsoft.UI.Xaml.Controls.Primitives.ToggleButton toggle)
        {
            ViewModel.Downloads.EditNameAsText = toggle.IsChecked == true;
        }
    }

    /// <summary>A tag's checkbox under Downloads › Tags (CheckBox.IsChecked is a bool?, the choice's a bool).</summary>
    private void OnDownloadTagClick(object sender, RoutedEventArgs e)
    {
        if (sender is CheckBox { Tag: TagChoice tag } box)
        {
            tag.IsChecked = box.IsChecked == true;
        }
    }

    /// <summary>Shows one section, from its pill, a link (Sources Settings…, Customize…) or Ctrl+,.</summary>
    public void ShowSection(SettingsSection section)
    {
        if (section != _shown)
        {
            // It comes from the side its tab is on, and the one left goes the other way.
            var further = section > _shown;
            Motion.Swap(Panel(_shown), Movement.SectionLeaves(Motion.Moving, further), Panel(section), Movement.SectionComes(Motion.Moving, further));
            ViewModel.Leave();
            _shown = section;
        }

        foreach (var (each, item) in _sections)
        {
            item.IsChecked = each == section;
            Panel(each).Visibility = Bind.Visible(each == section);
        }

        _sections[section].StartBringIntoView(); // in a strip that scrolls

        Scroller.ChangeView(null, 0, null, disableAnimation: true);
    }

    private FrameworkElement Panel(SettingsSection section) => section switch
    {
        SettingsSection.Playback => PlaybackPanel,
        SettingsSection.Library => LibraryPanel,
        SettingsSection.Downloads => DownloadsPanel,
        SettingsSection.Sources => SourcesPanel,
        SettingsSection.Extensions => ExtensionsPanel,
        SettingsSection.About => AboutPanel,
        _ => AppearancePanel,
    };

    /// <summary>Appearance with its Language in sight: where Restart Now was pressed.</summary>
    public void ShowLanguage()
    {
        ShowSection(SettingsSection.Appearance);
        if (IsLoaded)
        {
            Bring();
        }
        else
        {
            Loaded += OnceLoaded;
        }

        void OnceLoaded(object sender, RoutedEventArgs e)
        {
            Loaded -= OnceLoaded;
            Bring();
        }

        void Bring() => DispatcherQueue.TryEnqueue(
            Microsoft.UI.Dispatching.DispatcherQueuePriority.Low,
            () => LanguageGroup.StartBringIntoView(new BringIntoViewOptions { VerticalAlignmentRatio = 0.5, AnimationDesired = false }));
    }

    /// <summary>The smoke test asks whether the Language group is in sight, and its row with Restart Now.</summary>
    internal bool LanguageShownForSmokeTest => IsInSight(LanguageGroup);

    internal bool RestartShownForSmokeTest => IsInSight(RestartRow);

    private bool IsInSight(FrameworkElement part)
    {
        if (!part.IsLoaded || part.ActualHeight <= 0)
        {
            return false;
        }

        var top = part.TransformToVisual(Scroller).TransformPoint(default).Y;
        return top >= 0 && top + part.ActualHeight <= Scroller.ActualHeight;
    }

    /// <summary>A group of the section shown at the top, for the smoke test's pictures.</summary>
    internal void ScrollToForSmokeTest(string group) =>
        (FindName(group) as FrameworkElement)?.StartBringIntoView(new BringIntoViewOptions { VerticalAlignmentRatio = 0, AnimationDesired = false });

    /// <summary>The section shown from this far down; false when it is not that long.</summary>
    internal bool ScrollToForSmokeTest(double offset)
    {
        Scroller.ChangeView(null, offset, null, disableAnimation: true);
        return offset <= Scroller.ScrollableHeight;
    }

    /// <summary>The pills fill the track as wide as the reading measure, and scroll sideways when they do not fit.</summary>
    private void OnSectionScrollerSizeChanged(object sender, SizeChangedEventArgs e)
    {
        SectionTrack.MinWidth = e.NewSize.Width;
        if (SectionScroller.ScrollableWidth > 0)
        {
            _sections[_shown].StartBringIntoView(new BringIntoViewOptions { AnimationDesired = false }); // the one shown stays in sight
        }

        FadeSections();
    }

    private void OnSectionsSizeChanged(object sender, SizeChangedEventArgs e) => FadeSections();

    private void OnSectionsScrolled(object? sender, ScrollViewerViewChangedEventArgs e) => FadeSections();

    /// <summary>The strip fades at the end beyond which more sections stand, and only there.</summary>
    private void FadeSections()
    {
        var (from, to) = (SectionScroller.HorizontalOffset, SectionScroller.ScrollableWidth);
        if (to > 0.5)
        {
            _sectionEdges ??= EdgeFade.TryCreate(SectionEdges, AppHost.Window.Ground, sideways: true);
        }

        _sectionEdges?.Update(new EdgeBand(0, from > 0.5 ? EdgeRoom : 0), new EdgeBand(0, from < to - 0.5 ? EdgeRoom : 0));
    }

    /// <summary>The settings go out under the strip as a page goes out under the title bar.</summary>
    private void OnScrolled(object? sender, ScrollViewerViewChangedEventArgs e)
    {
        var scrolled = Scroller.VerticalOffset > 0.5;
        if (scrolled)
        {
            _topEdge ??= EdgeFade.TryCreate(TopEdge, AppHost.Window.Ground);
        }

        _topEdge?.Update(new EdgeBand(0, scrolled ? TopRoom : 0), default);
    }

    // ---- choices that have no two-way binding of their own (typed selections) ----

    private void SyncChoices()
    {
        _syncing = true;
        try
        {
            ArtworkStyle.IsChecked = ViewModel.StyleIndex == 0;
            BlurredCoverStyle.IsChecked = ViewModel.StyleIndex == 1;
            MistyStyle.IsChecked = ViewModel.StyleIndex == 2;
            FluidStyle.IsChecked = ViewModel.StyleIndex == 3;
            FluidCalm.IsChecked = ViewModel.FluidMotionIndex == 0;
            FluidFlowing.IsChecked = ViewModel.FluidMotionIndex == 1;
            FluidLively.IsChecked = ViewModel.FluidMotionIndex == 2;
            GlassStyleBox.SelectedIndex = ViewModel.GlassStyleIndex;
            SystemMode.IsChecked = ViewModel.AppearanceIndex == 0;
            LightMode.IsChecked = ViewModel.AppearanceIndex == 1;
            DarkMode.IsChecked = ViewModel.AppearanceIndex == 2;
            LyricsStart.IsChecked = ViewModel.LyricsAlignIndex == 0;
            LyricsCentre.IsChecked = ViewModel.LyricsAlignIndex == 1;
            NavigationSidebar.IsChecked = ViewModel.Navigation == Core.Navigation.Sidebar;
            NavigationTopBar.IsChecked = ViewModel.Navigation == Core.Navigation.TopBar;
            NavigationRail.IsChecked = ViewModel.Navigation == Core.Navigation.Rail;
            HomeShelves.IsChecked = ViewModel.HomeLayout == Core.HomeLayout.Shelves;
            HomeCompact.IsChecked = ViewModel.HomeLayout == Core.HomeLayout.Compact;
            MiniCard.IsChecked = Mini.Layout == Core.MiniPlayerLayout.Card;
            MiniCover.IsChecked = Mini.Layout == Core.MiniPlayerLayout.Cover;
            MiniBar.IsChecked = Mini.Layout == Core.MiniPlayerLayout.Bar;
            MiniRounded.IsChecked = Mini.Shape == Core.MiniPlayerShape.Rounded;
            MiniSquare.IsChecked = Mini.Shape == Core.MiniPlayerShape.Square;
            MiniCapsule.IsChecked = Mini.Shape == Core.MiniPlayerShape.Capsule;
            MiniSmall.IsChecked = Mini.Size == Core.MiniPlayerSize.Small;
            MiniMedium.IsChecked = Mini.Size == Core.MiniPlayerSize.Medium;
            MiniLarge.IsChecked = Mini.Size == Core.MiniPlayerSize.Large;
            MiniCustom.IsChecked = Mini.Size == Core.MiniPlayerSize.Custom;
            MiniCustom.Visibility = Bind.Visible(Mini.Size == Core.MiniPlayerSize.Custom);
            MiniHideAtEdge.IsOn = Mini.HideAtEdge;
            PanelSolid.IsChecked = ViewModel.PanelMaterial == PanelMaterial.Solid;
            PanelFrosted.IsChecked = ViewModel.PanelMaterial == PanelMaterial.Frosted;
            ExploreFamiliar.IsChecked = ViewModel.RadioExplore == global::Jellyfesh.Core.RadioExplore.Familiar;
            ExploreBalanced.IsChecked = ViewModel.RadioExplore == global::Jellyfesh.Core.RadioExplore.Balanced;
            ExploreAdventurous.IsChecked = ViewModel.RadioExplore == global::Jellyfesh.Core.RadioExplore.Adventurous;
            GainOff.IsChecked = ViewModel.ReplayGainIndex == 0;
            GainTrack.IsChecked = ViewModel.ReplayGainIndex == 1;
            GainAlbum.IsChecked = ViewModel.ReplayGainIndex == 2;
            AnimationsLively.IsChecked = ViewModel.Animations == global::Jellyfesh.Core.Animations.Lively;
            AnimationsCalm.IsChecked = ViewModel.Animations == global::Jellyfesh.Core.Animations.Calm;
            AnimationsOff.IsChecked = ViewModel.Animations == global::Jellyfesh.Core.Animations.Off;
            ProxySystem.IsChecked = ViewModel.Proxy.ModeIndex == 0;
            ProxyNone.IsChecked = ViewModel.Proxy.ModeIndex == 1;
            ProxyCustom.IsChecked = ViewModel.Proxy.ModeIndex == 2;
            foreach (var child in SwatchPanel.Children)
            {
                if (child is RadioButton { Tag: AccentSwatch swatch } button)
                {
                    button.IsChecked = swatch.Index == ViewModel.SwatchIndex;
                }
            }
            IconGrid.SelectedItem = ViewModel.SelectedIcon;
            DeviceBox.SelectedItem = ViewModel.Player.SelectedDevice;
            PresetBox.SelectedItem = ViewModel.SelectedPreset;
        }
        finally
        {
            _syncing = false;
        }
    }

    private void OnViewModelChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName is nameof(SettingsViewModel.StyleIndex) or nameof(SettingsViewModel.SelectedIcon)
            or nameof(SettingsViewModel.AppearanceIndex) or nameof(SettingsViewModel.SwatchIndex)
            or nameof(SettingsViewModel.LyricsAlignIndex)
            or nameof(SettingsViewModel.SelectedPreset) or nameof(SettingsViewModel.PanelMaterial)
            or nameof(SettingsViewModel.RadioExplore) or nameof(SettingsViewModel.ReplayGainIndex)
            or nameof(SettingsViewModel.FluidMotionIndex) or nameof(SettingsViewModel.GlassStyleIndex)
            or nameof(SettingsViewModel.Navigation) or nameof(SettingsViewModel.HomeLayout)
            or nameof(SettingsViewModel.Animations))
        {
            SyncChoices();
        }

        if (e.PropertyName == nameof(SettingsViewModel.FixedHue))
        {
            ShowHuePreview();
        }
    }

    private void OnPlayerChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName == nameof(PlayerViewModel.SelectedDevice))
        {
            SyncChoices();
        }
    }

    /// <summary>Add Account… (v0.0.10): the source's one sign-in method, or a menu of them.</summary>
    private void OnAddAccountClick(object sender, RoutedEventArgs e)
    {
        if (sender is not Button { Tag: PluginViewModel plugin } button)
        {
            return;
        }

        if (plugin.AddAccountActions.Count == 1)
        {
            plugin.AddAccountActions[0].Command.Execute(null);
            return;
        }

        var menu = Grow.From(new MenuFlyout());
        foreach (var action in plugin.AddAccountActions)
        {
            menu.Items.Add(new MenuFlyoutItem { Text = action.Title, Command = action.Command });
        }

        menu.ShowAt(button);
    }

    /// <summary>Panel Material: Solid or Frosted, kept on this device (v0.0.10).</summary>
    private void OnPanelMaterialChecked(object sender, RoutedEventArgs e)
    {
        if (!_syncing)
        {
            ViewModel.PanelMaterial = ReferenceEquals(sender, PanelFrosted) ? PanelMaterial.Frosted : PanelMaterial.Solid;
        }
    }

    // ---- the mini player (ADR-0049): the same choices as its own menu ----

    private static MiniWindowViewModel Mini => AppHost.App.MiniWindow;

    private void OnMiniChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName is nameof(MiniWindowViewModel.Layout) or nameof(MiniWindowViewModel.Shape) or nameof(MiniWindowViewModel.Size) or nameof(MiniWindowViewModel.HideAtEdge))
        {
            SyncChoices();
        }
    }

    private void OnMiniLayoutChecked(object sender, RoutedEventArgs e)
    {
        if (!_syncing)
        {
            Mini.ChooseLayoutCommand.Execute(ReferenceEquals(sender, MiniCover) ? Core.MiniPlayerLayout.Cover : ReferenceEquals(sender, MiniBar) ? Core.MiniPlayerLayout.Bar : Core.MiniPlayerLayout.Card);
        }
    }

    private void OnMiniShapeChecked(object sender, RoutedEventArgs e)
    {
        if (!_syncing)
        {
            Mini.ChooseShapeCommand.Execute(ReferenceEquals(sender, MiniSquare) ? Core.MiniPlayerShape.Square : ReferenceEquals(sender, MiniCapsule) ? Core.MiniPlayerShape.Capsule : Core.MiniPlayerShape.Rounded);
        }
    }

    private void OnMiniSizeChecked(object sender, RoutedEventArgs e)
    {
        if (!_syncing)
        {
            Mini.ChooseSizeCommand.Execute(ReferenceEquals(sender, MiniSmall) ? Core.MiniPlayerSize.Small : ReferenceEquals(sender, MiniLarge) ? Core.MiniPlayerSize.Large : Core.MiniPlayerSize.Medium);
        }
    }

    private void OnMiniHideToggled(object sender, RoutedEventArgs e)
    {
        if (!_syncing && MiniHideAtEdge.IsOn != Mini.HideAtEdge)
        {
            Mini.SetHideAtEdge(MiniHideAtEdge.IsOn);
            DispatcherQueue.TryEnqueue(SyncChoices); // without Pro it stays off, and the Pro sheet opens
        }
    }

    private void OnNavigationChecked(object sender, RoutedEventArgs e)
    {
        if (!_syncing)
        {
            ViewModel.Navigation = ReferenceEquals(sender, NavigationTopBar) ? Core.Navigation.TopBar : ReferenceEquals(sender, NavigationRail) ? Core.Navigation.Rail : Core.Navigation.Sidebar;
        }
    }

    private void OnHomeLayoutChecked(object sender, RoutedEventArgs e)
    {
        if (!_syncing)
        {
            ViewModel.HomeLayout = ReferenceEquals(sender, HomeCompact) ? Core.HomeLayout.Compact : Core.HomeLayout.Shelves;
        }
    }

    private void OnStyleChecked(object sender, RoutedEventArgs e)
    {
        if (!_syncing)
        {
            ViewModel.StyleIndex = ReferenceEquals(sender, FluidStyle) ? 3
                : ReferenceEquals(sender, MistyStyle) ? 2
                : ReferenceEquals(sender, BlurredCoverStyle) ? 1
                : 0;
            DispatcherQueue.TryEnqueue(SyncChoices); // Fluid without Pro: the backdrop in use again
        }
    }

    /// <summary>
    /// Glass Style (ADR-0039): the view model opens the Pro sheet for a style that needs Pro while it
    /// is off and keeps the style in use, which the box then shows again.
    /// </summary>
    private void OnGlassStyleChanged(object sender, SelectionChangedEventArgs e)
    {
        if (!_syncing && GlassStyleBox.SelectedIndex >= 0)
        {
            ViewModel.GlassStyleIndex = GlassStyleBox.SelectedIndex;
            DispatcherQueue.TryEnqueue(SyncChoices);
        }
    }

    /// <summary>Fluid Motion (ADR-0039): Calm, Flowing or Lively.</summary>
    private void OnFluidMotionChecked(object sender, RoutedEventArgs e)
    {
        if (!_syncing)
        {
            ViewModel.FluidMotionIndex = ReferenceEquals(sender, FluidCalm) ? 0 : ReferenceEquals(sender, FluidLively) ? 2 : 1;
        }
    }

    private void OnModeChecked(object sender, RoutedEventArgs e)
    {
        if (!_syncing)
        {
            ViewModel.AppearanceIndex = ReferenceEquals(sender, DarkMode) ? 2 : ReferenceEquals(sender, LightMode) ? 1 : 0;
        }
    }

    private void OnExploreChecked(object sender, RoutedEventArgs e)
    {
        if (!_syncing)
        {
            ViewModel.RadioExplore = ReferenceEquals(sender, ExploreFamiliar) ? global::Jellyfesh.Core.RadioExplore.Familiar
                : ReferenceEquals(sender, ExploreAdventurous) ? global::Jellyfesh.Core.RadioExplore.Adventurous
                : global::Jellyfesh.Core.RadioExplore.Balanced;
        }
    }

    private void OnReplayGainChecked(object sender, RoutedEventArgs e)
    {
        if (!_syncing)
        {
            ViewModel.ReplayGainIndex = ReferenceEquals(sender, GainTrack) ? 1 : ReferenceEquals(sender, GainAlbum) ? 2 : 0;
        }
    }

    /// <summary>The lyrics' fonts open at the one in use (ADR-0059).</summary>
    private void OnLyricsFontsOpened(object? sender, object e) => LyricsFonts.Open();

    /// <summary>A colour of one's own for the lyrics: the picker opens at its swatch, and each colour it goes over is tried.</summary>
    private void OnLyricsColourAsked(object? sender, FrameworkElement swatch)
    {
        var picker = new ColorPicker { Color = LyricsColours.Colour(ViewModel.LyricsLook.OwnColour), IsAlphaEnabled = false, IsMoreButtonVisible = false };
        picker.ColorChanged += (_, args) => ViewModel.LyricsLook.ChooseOwnColour(LyricsColours.Rgb(args.NewColor));
        Grow.From(new Flyout { Content = picker }).ShowAt(swatch);
    }

    /// <summary>A double click on the Lyrics Size gives the size it comes with.</summary>
    private void OnLyricsSizeDoubleTapped(object sender, DoubleTappedRoutedEventArgs e) => ViewModel.LyricsPercent = 100;

    private void OnLyricsAlignChecked(object sender, RoutedEventArgs e)
    {
        if (!_syncing)
        {
            ViewModel.LyricsAlignIndex = ReferenceEquals(sender, LyricsCentre) ? 1 : 0;
        }
    }

    private void OnAnimationsChecked(object sender, RoutedEventArgs e)
    {
        if (!_syncing)
        {
            ViewModel.Animations = ReferenceEquals(sender, AnimationsOff) ? global::Jellyfesh.Core.Animations.Off
                : ReferenceEquals(sender, AnimationsCalm) ? global::Jellyfesh.Core.Animations.Calm
                : global::Jellyfesh.Core.Animations.Lively;
        }
    }

    // ---- Sources › Proxy ----

    private void OnProxyModeChecked(object sender, RoutedEventArgs e)
    {
        if (!_syncing)
        {
            ViewModel.Proxy.ModeIndex = ReferenceEquals(sender, ProxyCustom) ? 2 : ReferenceEquals(sender, ProxyNone) ? 1 : 0;
        }
    }

    /// <summary>What a field has goes to the core when the person leaves it or presses Enter, not with each key.</summary>
    private void OnProxyLostFocus(object sender, RoutedEventArgs e) => ViewModel.Proxy.CommitCommand.Execute(null);

    private void OnProxyKeyDown(object sender, KeyRoutedEventArgs e)
    {
        if (e.Key == Windows.System.VirtualKey.Enter)
        {
            ViewModel.Proxy.CommitCommand.Execute(null);
            e.Handled = true;
        }
    }

    /// <summary>The field shows a kept password as dots that are no text of its own: Backspace or Delete takes them away, and the password with them.</summary>
    private void OnProxyPasswordKeyDown(object sender, KeyRoutedEventArgs e)
    {
        if (e.Key is Windows.System.VirtualKey.Back or Windows.System.VirtualKey.Delete && sender is PasswordBox { Password.Length: 0 })
        {
            ViewModel.Proxy.ForgetPasswordCommand.Execute(null);
        }
        else
        {
            OnProxyKeyDown(sender, e);
        }
    }

    // ---- accent swatches, the hue track and the previews ----

    /// <summary>Ten round swatches, a radio group Narrator reads as "Hue 250, 1 of 10".</summary>
    private void BuildSwatches()
    {
        if (SwatchPanel.Children.Count > 0)
        {
            return;
        }

        foreach (var swatch in ViewModel.Swatches)
        {
            var button = new RadioButton
            {
                Tag = swatch,
                GroupName = "AccentSwatch",
                Style = (Style)Application.Current.Resources["JfSwatchStyle"],
                IsChecked = swatch.Index == ViewModel.SwatchIndex,
            };
            Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(button, swatch.Name);
            ToolTipService.SetToolTip(button, swatch.Name);
            button.Checked += (_, _) =>
            {
                if (!_syncing)
                {
                    ViewModel.ChooseSwatchCommand.Execute(swatch);
                }
            };
            SwatchPanel.Children.Add(button);
        }
    }

    /// <summary>Swatch colours, the hue track and the previews in the current appearance.</summary>
    private void OnThemeChanged()
    {
        var dark = AppHost.App.Appearance == Core.Appearance.Dark;
        foreach (var child in SwatchPanel.Children)
        {
            if (child is RadioButton { Tag: AccentSwatch swatch } button)
            {
                button.Background = new SolidColorBrush(ThemeBrushes.ToColor(dark ? swatch.Dark : swatch.Light));
            }
        }

        var track = new LinearGradientBrush { StartPoint = new Windows.Foundation.Point(0, 0.5), EndPoint = new Windows.Foundation.Point(1, 0.5) };
        foreach (var (offset, color) in AccentChoices.HueTrack(dark))
        {
            track.GradientStops.Add(new GradientStop { Offset = offset, Color = ThemeBrushes.ToColor(color) });
        }

        HueSlider.Background = track;
        ShowHuePreview();
        var backdrop = AppHost.App.BackdropPath;
        // The pictures are 72 by 48 epx: decoded for twice that, never at the backdrop's full size.
        ArtworkStylePreview.Source = backdrop is null ? null : new BitmapImage(new Uri(Core.FileUris.From(backdrop)!)) { DecodePixelWidth = 144 };

        // The Blurred Cover as the core baked it for this appearance; the Misty field without a cover.
        var blurred = AppHost.App.BlurredCoverPath;
        BlurredCoverStylePreview.Source = blurred is null ? null : new BitmapImage(new Uri(Core.FileUris.From(blurred)!)) { DecodePixelWidth = 144 };
        ShowFluidPreview();
    }

    /// <summary>Fluid's preview: the cover's colours in three still glows over the first (ADR-0039).</summary>
    private void ShowFluidPreview()
    {
        var colours = AppHost.App.FluidColors;
        FluidPreview.Children.Clear();
        if (colours.Count < 4)
        {
            return;
        }

        FluidPreview.Background = new SolidColorBrush(ThemeBrushes.ToColor(colours[0]));
        foreach (var (index, x, y) in new[] { (1, 0.2, 0.25), (2, 0.85, 0.3), (3, 0.3, 0.9) })
        {
            var c = ThemeBrushes.ToColor(colours[index]);
            var glow = new RadialGradientBrush
            {
                Center = new Windows.Foundation.Point(x, y),
                GradientOrigin = new Windows.Foundation.Point(x, y),
                RadiusX = 0.6,
                RadiusY = 0.9,
                MappingMode = BrushMappingMode.RelativeToBoundingBox,
            };
            glow.GradientStops.Add(new GradientStop { Color = c, Offset = 0 });
            glow.GradientStops.Add(new GradientStop { Color = Windows.UI.Color.FromArgb(0, c.R, c.G, c.B), Offset = 1 });
            FluidPreview.Children.Add(new Microsoft.UI.Xaml.Shapes.Rectangle { Fill = glow });
        }
    }

    private void ShowHuePreview()
    {
        var dark = AppHost.App.Appearance == Core.Appearance.Dark;
        HuePreview.Fill = new SolidColorBrush(ThemeBrushes.ToColor(AccentChoices.Accent((float)ViewModel.FixedHue, dark)));
    }

    private void OnIconChanged(object sender, SelectionChangedEventArgs e)
    {
        if (!_syncing && IconGrid.SelectedItem is AppIconChoice choice)
        {
            ViewModel.SelectedIcon = choice;
        }
    }

    private void OnDeviceChanged(object sender, SelectionChangedEventArgs e)
    {
        if (!_syncing && DeviceBox.SelectedItem is DeviceOption device)
        {
            ViewModel.Player.SelectedDevice = device;
        }
    }

    /// <summary>A preset chosen in the Preset menu (Custom only labels bands that match none).</summary>
    private void OnPresetChanged(object sender, SelectionChangedEventArgs e)
    {
        if (!_syncing && PresetBox.SelectedItem is EqPresetChoice choice && !ReferenceEquals(choice, ViewModel.SelectedPreset))
        {
            ViewModel.SelectedPreset = choice;
        }
    }

    private void OnShowFolderClick(object sender, RoutedEventArgs e) => ViewModel.ShowFolderCommand.Execute((sender as FrameworkElement)?.Tag as FolderItem);

    private void OnRemoveFolderClick(object sender, RoutedEventArgs e) => ViewModel.RemoveFolderCommand.Execute((sender as FrameworkElement)?.Tag as FolderItem);

    /// <summary>A settings choice; the combo box shows each choice by its title (SettingChoice.ToString), as the device list does.</summary>
    private void OnFieldChoiceChanged(object sender, SelectionChangedEventArgs e)
    {
        if (sender is ComboBox { DataContext: SettingField field, SelectedItem: SettingChoice choice })
        {
            field.SelectedOption = choice;
        }
    }

    /// <summary>An ordered checklist's item shown or hidden (CheckBox.IsChecked is a bool?, the item's a bool).</summary>
    private void OnChecklistItemClick(object sender, RoutedEventArgs e)
    {
        if (sender is CheckBox { DataContext: ChecklistItem item } box)
        {
            item.IsChecked = box.IsChecked == true;
        }
    }

    // ---- font fields (profile 1.6, ADR-0039): the presets, then this PC's families, searchable ----

    /// <summary>A font field takes focus: every choice is listed.</summary>
    private async void OnFontFieldFocus(object sender, RoutedEventArgs e)
    {
        if (sender is AutoSuggestBox { DataContext: SettingField field } box)
        {
            var installed = await SystemFonts.FamiliesAsync();
            box.ItemsSource = FontChoices.Suggestions(field.Options, installed, string.Empty);
            box.IsSuggestionListOpen = true;
            ShowFontNote(field, installed);
        }
    }

    /// <summary>Typing narrows the choices (case and accents aside).</summary>
    private async void OnFontFieldTextChanged(AutoSuggestBox sender, AutoSuggestBoxTextChangedEventArgs args)
    {
        if (args.Reason == AutoSuggestionBoxTextChangeReason.UserInput && sender.DataContext is SettingField field)
        {
            var installed = await SystemFonts.FamiliesAsync();
            sender.ItemsSource = FontChoices.Suggestions(field.Options, installed, sender.Text);
        }
    }

    private async void OnFontFieldChosen(AutoSuggestBox sender, AutoSuggestBoxSuggestionChosenEventArgs args)
    {
        if (sender.DataContext is SettingField field && args.SelectedItem is SettingChoice choice)
        {
            field.ChooseFont(choice.Value);
            ShowFontNote(field, await SystemFonts.FamiliesAsync());
        }
    }

    /// <summary>Enter takes the chosen suggestion, else the first that matches; the box shows the choice in use.</summary>
    private async void OnFontFieldSubmitted(AutoSuggestBox sender, AutoSuggestBoxQuerySubmittedEventArgs args)
    {
        if (sender.DataContext is not SettingField field)
        {
            return;
        }

        var installed = await SystemFonts.FamiliesAsync();
        var choice = args.ChosenSuggestion as SettingChoice
            ?? FontChoices.Suggestions(field.Options, installed, args.QueryText).FirstOrDefault();
        if (choice is not null)
        {
            field.ChooseFont(choice.Value);
        }

        sender.Text = field.FontTitle;
        ShowFontNote(field, installed);
    }

    /// <summary>"{font} isn’t on this device, so Jellyfesh uses the system font." for a family this PC lacks.</summary>
    private static void ShowFontNote(SettingField field, IReadOnlyList<string> installed) =>
        field.Note = installed.Count > 0 && FontChoices.IsMissing(field.Text, field.Options, installed)
            ? AppHost.L.Format("Settings_FontMissing", field.FontTitle)
            : string.Empty;

    /// <summary>A colour well opens on the field's colour.</summary>
    private void OnColorFlyoutOpening(object sender, object e)
    {
        if (sender is Flyout { Content: ColorPicker { Tag: SettingField field } picker } && Bind.ColorOf(field.Text) is { } color)
        {
            picker.Color = color;
        }
    }

    private void OnFieldColorChanged(ColorPicker sender, ColorChangedEventArgs args)
    {
        if (sender.Tag is SettingField field)
        {
            field.Text = $"#{args.NewColor.R:X2}{args.NewColor.G:X2}{args.NewColor.B:X2}";
        }
    }

    private void OnSignInRequested(SignInViewModel flow) => SourceDialogs.ShowSignIn(flow);

    /// <summary>A service in Add a Source: "Connect to …", then the sign-in dialog.</summary>
    private async void OnSourcePresetClick(object sender, RoutedEventArgs e)
    {
        if ((sender as FrameworkElement)?.Tag is SourcePresetViewModel preset)
        {
            await SourceDialogs.ConnectAsync(preset, ViewModel.Connect);
        }
    }

    /// <summary>The notices file next to the app, else the website's licences page.</summary>
    private void OnLicencesClick(object sender, RoutedEventArgs e)
    {
        if (File.Exists(NoticesPath))
        {
            Process.Start(new ProcessStartInfo(NoticesPath) { UseShellExecute = true });
        }
        else if (Links is { } links)
        {
            AppHost.Platform.OpenUrl(links.Licences.AbsoluteUri);
        }
    }

    private void OnWebsiteClick(object sender, RoutedEventArgs e)
    {
        if (Links is { } links)
        {
            AppHost.Platform.OpenUrl(links.Website.AbsoluteUri);
        }
    }

    private void OnWelcomeGuideClick(object sender, RoutedEventArgs e) => AppHost.App.Welcome.Show();

    /// <summary>Plugin Guide…, in the headings of Sources and Extensions and in About (ADR-0048).</summary>
    private void OnPluginGuideClick(object sender, RoutedEventArgs e) => AppHost.App.PluginGuide.Show();

    private void OnOpenLogsClick(object sender, RoutedEventArgs e)
    {
        Directory.CreateDirectory(AppLog.Folder);
        Process.Start(new ProcessStartInfo("explorer.exe", $"\"{AppLog.Folder}\"") { UseShellExecute = false });
    }
}
