using System.Collections.Specialized;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Jellyfesh.Core;
using Jellyfesh.Formatting;

namespace Jellyfesh.ViewModels;

/// <summary>A page of the plugin guide, in their order.</summary>
public enum PluginGuidePage
{
    WhatPluginsAre,
    AddSource,
    Unofficial,
    Manage,
    Install,
}

/// <summary>
/// The plugin guide (ADR-0048; docs/ui.md, "Plugin Guide"), Managing Plugins: five short pages, each saying
/// one thing with the thing itself under it. The controls are the ones of Settings › Sources and Settings ›
/// Extensions (<see cref="Plugins"/> is their model) and do the same; the guide only turns its pages. It
/// opens by itself once, after the welcome guide (<see cref="ByItself"/>), and with Plugin Guide… in
/// Settings; however it is closed, <see cref="Closed"/> records it as seen, and the core keeps that.
/// </summary>
public sealed partial class PluginGuideViewModel : ObservableObject
{
    private readonly ShellServices _s;
    private readonly Func<SettingsViewModel> _settings;
    private HashSet<string>? _before;

    /// <summary>Which of <see cref="Pages"/> shows.</summary>
    [ObservableProperty]
    private int _index;

    internal PluginGuideViewModel(ShellServices services, Func<SettingsViewModel> settings)
    {
        _s = services;
        _settings = settings;
    }

    /// <summary>Raised when the guide should open (the app shows it as a dialog).</summary>
    public event Action? Requested;

    /// <summary>Raised when the last page's Done, or Skip, closes it.</summary>
    public event Action? Finished;

    /// <summary>The settings' model while the guide is open.</summary>
    public SettingsViewModel? Plugins { get; private set; }

    /// <summary>The pages of this build: a store build installs no plugins and has no unofficial ones (ADR-0033).</summary>
    public IReadOnlyList<PluginGuidePage> Pages => For(_s.Hub.State.Sources.CanInstallPlugins);

    public PluginGuidePage Page => Pages[Math.Min(Index, Pages.Count - 1)];

    public bool IsLast => Index >= Pages.Count - 1;

    /// <summary>Back, from the second page.</summary>
    public bool CanGoBack => Index > 0;

    /// <summary>Skip, on every page but the last.</summary>
    public bool CanSkip => !IsLast;

    public string Title => _s.L.Get("PluginGuide_Title");

    /// <summary>"Page 2 of 5", for screen readers: the dots say it to everyone else.</summary>
    public string PlaceText => _s.L.Format("PluginGuide_Page", Index + 1, Pages.Count);

    /// <summary>"Continue", or "Done" on the last page.</summary>
    public string NextLabel => _s.L.Get(IsLast ? "PlaylistImport_Done" : "Welcome_Continue");

    /// <summary>A build that installs nothing says on its last page only where all of it is, under the guide's own title.</summary>
    public string PageTitle => Page switch
    {
        PluginGuidePage.WhatPluginsAre => _s.L.Get("PluginGuide_WhatTitle"),
        PluginGuidePage.AddSource => _s.L.Get("PluginGuide_AddTitle"),
        PluginGuidePage.Unofficial => _s.L.Get("PluginGuide_UnofficialTitle"),
        PluginGuidePage.Manage => _s.L.Get("PluginGuide_ManageTitle"),
        _ => _s.L.Get(CanInstall ? "PluginGuide_InstallTitle" : "PluginGuide_Title"),
    };

    public string PageText => Page switch
    {
        PluginGuidePage.WhatPluginsAre => _s.L.Get("PluginGuide_What"),
        PluginGuidePage.AddSource => _s.L.Get("PluginGuide_Add"),
        PluginGuidePage.Unofficial => _s.L.Get("PluginGuide_Unofficial"),
        PluginGuidePage.Manage => _s.L.Get("PluginGuide_Manage"),
        _ => _s.L.Get(CanInstall ? "PluginGuide_Install" : "PluginGuide_Where"),
    };

    public bool CanInstall => _s.Hub.State.Sources.CanInstallPlugins;

    /// <summary>The installed plugins, sources first.</summary>
    public IReadOnlyList<PluginViewModel> Installed =>
        Plugins is { } p ? [.. p.Plugins, .. p.Extensions.Select(e => e.Plugin)] : [];

    public bool HasInstalled => Installed.Count > 0;

    /// <summary>What was installed while the guide is open: its last page shows it under Install from File….</summary>
    public IReadOnlyList<PluginViewModel> Added => _before is { } before ? [.. Installed.Where(p => !before.Contains(p.Id))] : [];

    /// <summary>The pages of a build.</summary>
    public static IReadOnlyList<PluginGuidePage> For(bool installs) =>
        [.. Enum.GetValues<PluginGuidePage>().Where(p => p != PluginGuidePage.Unofficial || installs)];

    /// <summary>Opens it at its first page: by itself, and with Plugin Guide… in Settings › Sources, Extensions and About.</summary>
    public void Show()
    {
        if (Plugins is not null)
        {
            return; // open already
        }

        Plugins = _settings();
        Plugins.Activate();
        Plugins.Plugins.CollectionChanged += OnInstalledChanged;
        Plugins.Extensions.CollectionChanged += OnInstalledChanged;
        _before = [.. Installed.Select(p => p.Id)];
        Index = 0;
        OnPropertyChanged(string.Empty);
        Requested?.Invoke();
    }

    /// <summary>Continue, → and, on the last page, Done.</summary>
    [RelayCommand]
    private void Next()
    {
        if (IsLast)
        {
            Finished?.Invoke();
        }
        else
        {
            Index++;
        }
    }

    [RelayCommand]
    private void Back()
    {
        if (CanGoBack)
        {
            Index--;
        }
    }

    [RelayCommand]
    private void Skip() => Finished?.Invoke();

    /// <summary>→ and ←: they turn the pages and never close the guide.</summary>
    public void Turn(int by) => Index = Math.Clamp(Index + by, 0, Pages.Count - 1);

    /// <summary>The dialog has closed, in any way: the guide has been seen.</summary>
    public void Closed()
    {
        if (Plugins is { } plugins)
        {
            plugins.Plugins.CollectionChanged -= OnInstalledChanged;
            plugins.Extensions.CollectionChanged -= OnInstalledChanged;
            plugins.Deactivate();
            Plugins = null;
        }

        var settings = _s.Hub.State.Settings;
        if (!settings.PluginGuideSeen)
        {
            _s.Send(new CoreCommand.SetSettings(settings with { PluginGuideSeen = true }));
        }
    }

    partial void OnIndexChanged(int value) => OnPropertyChanged(string.Empty);

    private void OnInstalledChanged(object? sender, NotifyCollectionChangedEventArgs e)
    {
        OnPropertyChanged(nameof(Installed));
        OnPropertyChanged(nameof(HasInstalled));
        OnPropertyChanged(nameof(Added));
    }
}
