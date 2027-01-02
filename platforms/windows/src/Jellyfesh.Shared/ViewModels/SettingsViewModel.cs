using System.Collections.ObjectModel;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Jellyfesh.Appearance;
using Jellyfesh.Core;
using Jellyfesh.Formatting;
using Jellyfesh.Settings;

namespace Jellyfesh.ViewModels;

/// <summary>An app icon in the picker; the app supplies the preview image's URI.</summary>
public sealed class AppIconChoice(string id, string name, string? previewUri, bool isAutomatic)
{
    public string Id { get; } = id;

    public string Name { get; } = name;

    public string? PreviewUri { get; } = previewUri;

    public bool IsAutomatic { get; } = isAutomatic;
}

/// <summary>An accent swatch: its hue and the accent it gives in each appearance.</summary>
public sealed class AccentSwatch(int index, float hue, string name)
{
    public int Index { get; } = index;

    public float Hue { get; } = hue;

    /// <summary>For Narrator: "Hue 250".</summary>
    public string Name { get; } = name;

    public Rgba Light { get; } = AccentChoices.Accent(hue, dark: false);

    public Rgba Dark { get; } = AccentChoices.Accent(hue, dark: true);
}

/// <summary>One band of the equalizer, as the core's settings have it (kind, frequency, Q); the slider moves its gain.</summary>
public sealed partial class EqBandViewModel(int index, EqBand band, Action<EqBandViewModel> changed) : ObservableObject
{
    [ObservableProperty]
    private double _gainDb = band.GainDb;

    public int Index { get; } = index;

    /// <summary>The core's band; a change sends it back with the slider's gain.</summary>
    public EqBand Band { get; } = band;

    public float FrequencyHz => Band.FreqHz;

    public string Label => FrequencyHz >= 1000 ? $"{FrequencyHz / 1000:0.#}k" : $"{FrequencyHz:0}";

    internal bool Syncing { get; set; }

    /// <summary>Whether <paramref name="other"/> is this band apart from its gain.</summary>
    internal bool SameShape(EqBand other) =>
        Band.Kind == other.Kind && Band.FreqHz.Equals(other.FreqHz) && Band.Q.Equals(other.Q) && Band.Enabled == other.Enabled;

    partial void OnGainDbChanged(double value)
    {
        if (!Syncing)
        {
            changed(this);
        }
    }
}

/// <summary>
/// A choice in the equalizer's Preset menu: one of the core's presets (<see cref="ICoreClient.EqPresets"/>),
/// or Custom, which the menu lists only once a band no longer matches a preset.
/// </summary>
public sealed class EqPresetChoice
{
    private EqPresetChoice(string id, string name, EqSettings? settings)
    {
        Id = id;
        Name = name;
        Settings = settings;
    }

    public string Id { get; }

    /// <summary>"Flat", "Bass Boost", "Vocal", "Treble" or "Custom", translated.</summary>
    public string Name { get; }

    /// <summary>The core's settings for the preset; null for Custom.</summary>
    public EqSettings? Settings { get; }

    public bool IsCustom => Settings is null;

    public static EqPresetChoice For(EqPreset preset, ILocalizer l) =>
        new(preset.Id, NameKey(preset.Id) is { } key ? l.Get(key) : preset.Id, preset.Settings);

    public static EqPresetChoice Custom(ILocalizer l) => new("custom", l.Get("Eq_Custom"), null);

    public override string ToString() => Name;

    /// <summary>The string key of a preset's name, by the core's stable id.</summary>
    private static string? NameKey(string id) => id switch
    {
        "flat" => "Eq_Flat",
        "bass_boost" => "Eq_BassBoost",
        "vocal" => "Eq_Vocal",
        "treble" => "Eq_Treble",
        _ => null,
    };
}

/// <summary>A music folder in Settings › Library: where it is and the name its row and Remove Folder… show.</summary>
public sealed record FolderItem(string Path)
{
    /// <summary>The folder's own name ("Music"), or the whole path for a drive.</summary>
    public string Name { get; } = NameOf(Path);

    private static string NameOf(string path)
    {
        var name = System.IO.Path.GetFileName(path.TrimEnd('/', '\\'));
        return string.IsNullOrEmpty(name) ? path : name;
    }
}

/// <summary>
/// Settings: Appearance, Playback, Library, Sources and About (docs/ui.md, "Settings"). Every change
/// sends the core a modified copy of its Settings slice (or the dedicated command for EQ,
/// ReplayGain, crossfade and output); the slice coming back is the truth. While a slider moves,
/// echoes of older values are ignored for a moment so the thumb does not jump.
/// </summary>
public sealed partial class SettingsViewModel : PageViewModel
{
    private static readonly TimeSpan EchoGuard = TimeSpan.FromMilliseconds(700);

    private bool _syncing;
    private long _lastAudioEditMs = long.MinValue / 2;
    private long _lastLookEditMs = long.MinValue / 2;
    private IReadOnlyList<EqPreset> _eqPresets = [];
    private EqPresetChoice? _custom;

    /// <summary>The core's state the page last showed in full (<see cref="Apply"/>).</summary>
    private CoreSnapshot? _applied;

    // ---- appearance ----
    [ObservableProperty]
    private int _appearanceIndex;

    [ObservableProperty]
    private int _styleIndex;

    [ObservableProperty]
    private bool _hueFromArtwork = true;

    [ObservableProperty]
    private double _fixedHue = FallbackTheme.Hue;

    /// <summary>The chosen swatch, or -1 for the artwork's hue or a custom one.</summary>
    [ObservableProperty]
    private int _swatchIndex = -1;

    /// <summary>How see-through glass is, 0 (solid) to 100 (clearest); 50 keeps the tokens' alphas.</summary>
    [ObservableProperty]
    private double _transparency = AppSettings.DefaultTransparency * 100;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(PanelMaterialSolidOnly))]
    [NotifyPropertyChangedFor(nameof(AnimationsNote))]
    private bool _reduceEffects;

    [ObservableProperty]
    private bool _openingAnimation = true;

    /// <summary>Settings › Appearance › Animations (ADR-0056): Lively, Calm, Off. Applied at once, as no look is tried with it.</summary>
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(OpeningAnimationPlays))]
    private Animations _animations;

    /// <summary>Windows' Animation Effects are off, so nothing moves whatever is chosen: the window says.</summary>
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(AnimationsNote))]
    [NotifyPropertyChangedFor(nameof(OpeningAnimationPlays))]
    private bool _systemStandsStill;

    /// <summary>What Animations does, or why it does less now.</summary>
    public string AnimationsNote => S.L.Get(
        SystemStandsStill ? "Appearance_AnimationsSystemOff" : ReduceEffects ? "Appearance_AnimationsReduced" : "Appearance_AnimationsHint");

    /// <summary>With Animations off the icon does not draw itself either: its switch is greyed.</summary>
    public bool OpeningAnimationPlays => Animations != Animations.Off && !SystemStandsStill;

    /// <summary>Settings › Appearance › Transparency › Panel Material (v0.0.10): Solid (the default) or Frosted.</summary>
    [ObservableProperty]
    private PanelMaterial _panelMaterial;

    /// <summary>Settings › Appearance › Layout › Navigation (ADR-0050): where the places are in a wide window.</summary>
    [ObservableProperty]
    private Navigation _navigation;

    /// <summary>Settings › Appearance › Layout › Home (ADR-0050).</summary>
    [ObservableProperty]
    private HomeLayout _homeLayout;

    /// <summary>Settings › Appearance › Transparency › Glass Style (ADR-0039, Jellyfesh Pro): its index in <see cref="GlassStyles.All"/>.</summary>
    [ObservableProperty]
    private int _glassStyleIndex;

    /// <summary>Settings › Appearance › Fluid Motion (with the Fluid backdrop): its index in <see cref="FluidMotions.All"/>.</summary>
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(ShowFluidMotion))]
    private int _fluidMotionIndex = 1;

    /// <summary>The system keeps glass solid (transparency effects off, high contrast, battery saver): the window says.</summary>
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(PanelMaterialSolidOnly))]
    private bool _systemSolidGlass;

    /// <summary>Menus stay solid whatever is chosen: "Menus and popovers stay solid while transparency is reduced."</summary>
    public bool PanelMaterialSolidOnly => ReduceEffects || SystemSolidGlass;

    // Appearance › Lyrics: the only place the lyrics settings live.
    /// <summary>The Lyrics Size (ADR-0059) in per cent, 60 to 200: Now Playing's line, translation and romanization.</summary>
    [ObservableProperty]
    private double _lyricsPercent = 100;

    /// <summary>Playback › Radio › Explore (ADR-0040): how far Radio reaches; the core applies it from the next refill.</summary>
    [ObservableProperty]
    private RadioExplore _radioExplore = RadioExplore.Balanced;

    [ObservableProperty]
    private int _lyricsAlignIndex;

    [ObservableProperty]
    private bool _showTranslation;

    [ObservableProperty]
    private bool _showRomanization;

    /// <summary>Gradual Change (ADR-0051): lines brighten and dim slowly, words fill with a soft edge, lines fade out over more of the pane.</summary>
    [ObservableProperty]
    private bool _lyricsGradual = true;

    /// <summary>Show Lyrics Bar: the line being sung in the player bar.</summary>
    [ObservableProperty]
    private bool _showLyricsBar = true;

    /// <summary>Desktop Lyrics: the line being sung in a window above other apps.</summary>
    [ObservableProperty]
    private bool _desktopLyrics;

    [ObservableProperty]
    private AppIconChoice? _selectedIcon;

    // ---- playback ----
    [ObservableProperty]
    private bool _eqEnabled;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(EqPreampText))]
    private double _eqPreampDb;

    /// <summary>The Preset menu's choice: the core's preset the bands match, or Custom.</summary>
    [ObservableProperty]
    private EqPresetChoice? _selectedPreset;

    [ObservableProperty]
    private int _replayGainIndex;

    /// <summary>Settings › Playback › Streaming (ADR-0026 §1): the index in <see cref="QualityMenu.AllLevels"/>.</summary>
    [ObservableProperty]
    private int _streamingQualityIndex;

    /// <summary>Settings › Appearance › Mini Player › Keep on Top (ADR-0026 §4).</summary>
    [ObservableProperty]
    private bool _miniKeepOnTop = true;

    /// <summary>Open When the Window Is Closed: closing the window while music plays leaves the mini player.</summary>
    [ObservableProperty]
    private bool _miniOpenWhenClosed;

    /// <summary>Show Lyrics Line: the lyrics bar's line in the mini player.</summary>
    [ObservableProperty]
    private bool _miniShowLyricsLine = true;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(ReplayGainPreampText))]
    private double _replayGainPreampDb;

    [ObservableProperty]
    private bool _crossfadeEnabled;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(CrossfadeText))]
    private double _crossfadeSeconds = 6;

    [ObservableProperty]
    private bool _albumContinuity = true;

    [ObservableProperty]
    private bool _resumeOnLaunch;

    // ---- library ----
    [ObservableProperty]
    private bool _watchFolders;

    [ObservableProperty]
    private string _libraryStats = string.Empty;

    [ObservableProperty]
    private bool _isScanning;

    [ObservableProperty]
    private string _scanText = string.Empty;

    /// <summary>How this session's last scan ended ("12 added, 3 updated, 0 removed, 0 problems"); empty before one.</summary>
    [ObservableProperty]
    private string _lastScanText = string.Empty;

    // ---- sources ----
    [ObservableProperty]
    private bool _allowCommunity;

    /// <summary>False in store builds: no Install from File… and no Allow Unofficial Plugins.</summary>
    [ObservableProperty]
    private bool _canInstallPlugins = true;

    public SettingsViewModel(ShellServices services, PlayerViewModel player, Func<string, string?> iconPreview, ProViewModel? pro = null)
        : base(services)
    {
        Player = player;
        Pro = pro ?? new ProViewModel(services, null, null);
        Trial = new TrialViewModel(services, Pro);
        Trial.Undone += () =>
        {
            foreach (var extension in Extensions)
            {
                extension.Plugin.ForgetEdits();
            }
        };
        Updates = new UpdatesViewModel(services);
        Downloads = new DownloadSettingsViewModel(services);
        Language = new LanguageViewModel(services);
        LyricsLook = new LyricsLookViewModel(services, Pro, tries: true);
        Proxy = new ProxyViewModel(services);
        SignIns = new SourceSignIns(services);
        SignIns.Requested += flow => SignInRequested?.Invoke(flow);
        Icons.Add(new AppIconChoice(AppIcons.Automatic, services.L.Get("Icon_Automatic"), iconPreview(AppIcons.Automatic), true));
        foreach (var option in AppIcons.All)
        {
            Icons.Add(new AppIconChoice(option.Id, services.L.Get(option.NameKey), iconPreview(option.Id), false));
        }

        for (var i = 0; i < AccentChoices.SwatchHues.Count; i++)
        {
            var hue = AccentChoices.SwatchHues[i];
            Swatches.Add(new AccentSwatch(i, hue, services.L.Get(AccentChoices.SwatchNameKeys[i])));
        }

        Apply(services.Hub.State);
    }

    /// <summary>Output devices live on the player (the same list as Now Playing's picker).</summary>
    public PlayerViewModel Player { get; }

    /// <summary>About › Keyboard Shortcuts: the keys there are now (ADR-0052), a recorded one too.</summary>
    public IReadOnlyList<KeyboardShortcut> Shortcuts => KeyboardShortcuts.All(S.Hub.State.Look, S.L);


    public ObservableCollection<AppIconChoice> Icons { get; } = [];

    /// <summary>The ten accent swatches (AccentChoices.SwatchHues).</summary>
    public ObservableCollection<AccentSwatch> Swatches { get; } = [];

    /// <summary>"50 %": the transparency slider's value for Narrator and the label beside it.</summary>
    public string TransparencyText => S.L.Format("Appearance_TransparencyValue", (int)Math.Round(Transparency));

    /// <summary>"100 %", beside the Lyrics Size.</summary>
    public string LyricsPercentText => S.L.Format("Appearance_TransparencyValue", (int)Math.Round(LyricsPercent));

    /// <summary>"Hue 212": the custom hue slider's value.</summary>
    public string HueText => S.L.Format("Appearance_SwatchName", (int)Math.Round(FixedHue));

    /// <summary>The bands of the core's equalizer settings, in its order.</summary>
    public ObservableCollection<EqBandViewModel> Bands { get; } = [];

    /// <summary>The Preset menu: the core's presets (eq_presets) in its order, then Custom while the bands match none.</summary>
    public ObservableCollection<EqPresetChoice> Presets { get; } = [];

    /// <summary>"6 s": the crossfade length beside its slider.</summary>
    public string CrossfadeText => S.L.Format("Playback_SecondsValue", (int)Math.Round(CrossfadeSeconds));

    /// <summary>"+1.5 dB": Volume Levelling's preamp beside its slider.</summary>
    public string ReplayGainPreampText => Decibels(ReplayGainPreampDb);

    /// <summary>"−2.0 dB": the equalizer's preamp beside its slider.</summary>
    public string EqPreampText => Decibels(EqPreampDb);

    public ObservableCollection<FolderItem> Folders { get; } = [];

    /// <summary>The installed sources (Settings › Sources › Installed).</summary>
    public ObservableCollection<PluginViewModel> Plugins { get; } = [];

    /// <summary>The installed extensions (Settings › Extensions): AI Lyrics, Customize and others.</summary>
    public ObservableCollection<ExtensionViewModel> Extensions { get; } = [];

    /// <summary>Jellyfesh Pro (Settings › Extensions, and the Pro sheet).</summary>
    public ProViewModel Pro { get; }

    /// <summary>Looks being tried from Appearance or Customize (ADR-0046): the bar with Undo and Keep.</summary>
    public TrialViewModel Trial { get; }

    /// <summary>Another section or another page: looks tried here and not kept go (ADR-0046), and a row that listened for a key stops (ADR-0052).</summary>
    public void Leave()
    {
        S.Recorder.Stop();
        Trial.Leave();
    }

    /// <summary>Check for Updates (About, direct downloads).</summary>
    public UpdatesViewModel Updates { get; }

    /// <summary>Settings › Downloads (ADR-0025 §2).</summary>
    public DownloadSettingsViewModel Downloads { get; }

    /// <summary>Settings › Appearance › Language (ADR-0055).</summary>
    public LanguageViewModel Language { get; }

    /// <summary>Settings › Appearance › Lyrics: the lyrics' font, weight and colour, and words one by one (ADR-0059), tried as every look here.</summary>
    public LyricsLookViewModel LyricsLook { get; }

    /// <summary>Settings › Sources › Proxy (docs/proxy.md).</summary>
    public ProxyViewModel Proxy { get; }

    /// <summary>The Customize… row's Pro badge: Customize is part of Pro.</summary>
    public bool CustomizeNeedsPro => !Pro.IsActive;

    /// <summary>The glass styles' and Fluid's Pro badges (ADR-0039): they are part of Customize.</summary>
    public bool LooksNeedPro => !Pro.IsActive;

    /// <summary>The glass styles' names, in <see cref="GlassStyles.All"/>'s order.</summary>
    public IReadOnlyList<string> GlassStyleNames => _glassStyleNames ??= GlassStyles.All.Select(g => S.L.Get(GlassStyles.NameKey(g))).ToArray();

    private IReadOnlyList<string>? _glassStyleNames;

    /// <summary>Fluid Motion shows while Fluid is drawn: with Pro, or while it is tried (ADR-0046).</summary>
    public bool ShowFluidMotion => S.Hub.State.Look.Backdrop == NowPlayingBackground.Fluid;

    /// <summary>Raised when Opening Animation was turned on: the window plays it once.</summary>
    public event Action? OpeningRequested;

    /// <summary>Raised by Customize… to show Settings › Extensions.</summary>
    public event Action? ExtensionsRequested;

    /// <summary>The services Add a Source offers (SourcesState.Presets), in the core's order; empty hides the section.</summary>
    public ObservableCollection<SourcePresetViewModel> SourcePresets { get; } = [];

    public SourceSignIns SignIns { get; }

    /// <summary>Raised when a source's sign-in should open (the app shows it in a dialog).</summary>
    public event Action<SignInViewModel>? SignInRequested;

    /// <summary>The library's folders and how much is in them.</summary>
    protected override LibraryParts Shows => LibraryParts.Songs;

    protected override async Task LoadCoreAsync()
    {
        // Shown again after the library changed (a load instead of OnActivated): catch up first.
        CatchUp();
        if (_eqPresets.Count == 0)
        {
            var presets = await S.QueryAsync(c => c.EqPresets());
            if (presets.IsOk && presets.Value!.Count > 0)
            {
                _eqPresets = presets.Value!;
                Presets.Clear();
                foreach (var preset in _eqPresets)
                {
                    Presets.Add(EqPresetChoice.For(preset, S.L));
                }

                UpdatePresetChoice();
            }
        }

        var roots = await S.QueryAsync(c => c.Roots());
        Folders.Clear();
        foreach (var r in roots.Value ?? [])
        {
            Folders.Add(new FolderItem(r));
        }

        var stats = await S.QueryAsync(c => c.Stats());
        if (stats.IsOk)
        {
            var st = stats.Value!;
            LibraryStats = S.L.Format(
                "Library_StatsLine",
                S.L.Plural("Count_Songs", (long)st.Tracks),
                S.L.Plural("Count_Albums", (long)st.Albums),
                S.L.Plural("Count_Artists", (long)st.Artists),
                TimeFormat.Total(st.TotalDurationMs, S.L));
        }
    }

    /// <summary>
    /// Shown again: the page is kept between visits (ADR-0045), and it heard nothing while hidden, so
    /// it catches up on the settings, sources and plugins as they are now, unless nothing changed.
    /// </summary>
    protected override void OnActivated() => CatchUp();

    private void CatchUp()
    {
        var state = S.Hub.State;
        if (!ReferenceEquals(state, _applied))
        {
            Apply(state);
        }
    }

    protected override void OnSlices(SliceChange changes, CoreSnapshot state)
    {
        if (changes.HasFlag(SliceChange.Settings) || changes.HasFlag(SliceChange.Sources) || changes.HasFlag(SliceChange.Scan))
        {
            Apply(state);
        }
        else if (changes.HasFlag(SliceChange.Downloads))
        {
            Downloads.Apply(state.Settings, state.Downloads);
        }
        else if ((changes & (SliceChange.Pro | SliceChange.AiLyrics | SliceChange.AiSorting | SliceChange.Update)) != 0)
        {
            SyncPlugins(state);
            Updates.Update(state.Update, state.Settings);
            OnPropertyChanged(nameof(CustomizeNeedsPro));
            OnPropertyChanged(nameof(LooksNeedPro));
            OnPropertyChanged(nameof(ShowFluidMotion));
        }

        if (changes.HasFlag(SliceChange.Trial))
        {
            Trial.Update(state.Trial);
            foreach (var extension in Extensions)
            {
                extension.Plugin.TrialChanged(state.Trial);
            }
        }

        if ((changes & (SliceChange.Look | SliceChange.Lyrics | SliceChange.Pro)) != 0)
        {
            LyricsLook.Follow(state);
        }

        if (changes.HasFlag(SliceChange.Look))
        {
            OnPropertyChanged(nameof(Shortcuts)); // a key recorded in Customize
            OnPropertyChanged(nameof(ShowFluidMotion));
        }

        if (changes.HasFlag(SliceChange.Scan) && !state.Scanning)
        {
            _ = LoadAsync(); // a finished scan changes folders and counts
        }
    }

    /// <summary>The scan's progress line (from the hub's latest progress) and how the last scan ended.</summary>
    public void UpdateScan(ScanProgress? progress)
    {
        IsScanning = progress is not null;
        ScanText = progress is null ? string.Empty : S.L.Format("Scan_Progress", progress.FilesSeen, progress.FilesChanged);
        LastScanText = S.Hub.LastScan switch
        {
            ScanStatus.Finished f => S.L.Format("Scan_Report", f.Report.Added, f.Report.Updated, f.Report.Removed, f.Report.Errors.Count),
            ScanStatus.Failed x => x.Message,
            _ => string.Empty,
        };
    }

    // ---- appearance: every look is tried on the whole app, and kept or undone from the bar (ADR-0046) ----
    partial void OnAppearanceIndexChanged(int value) => TryLooks(s => s with
    {
        Appearance = value switch
        {
            1 => AppearancePreference.Light,
            2 => AppearancePreference.Dark,
            _ => AppearancePreference.System,
        },
    });

    /// <summary>
    /// Now Playing Backdrop: Artwork (0), Blurred Cover (1), Misty (2), with the style kept in step,
    /// or Fluid (3; ADR-0039), Jellyfesh Pro: tried without it too, and keeping it opens the Pro sheet.
    /// </summary>
    partial void OnStyleIndexChanged(int value)
    {
        var background = value switch
        {
            1 => NowPlayingBackground.BlurredCover,
            2 => NowPlayingBackground.Misty,
            3 => NowPlayingBackground.Fluid,
            _ => NowPlayingBackground.Artwork,
        };
        TryLooks(s => NowPlayingBackdrops.Choose(s, background));
    }

    /// <summary>Glass Style (ADR-0039): Standard, or a Jellyfesh Pro style, tried without Pro too (keeping one opens the Pro sheet).</summary>
    partial void OnGlassStyleIndexChanged(int value)
    {
        var style = GlassStyles.All[Math.Clamp(value, 0, GlassStyles.All.Count - 1)];
        TryLooks(s => s with { GlassStyle = style });
    }

    partial void OnFluidMotionIndexChanged(int value) =>
        TryLooks(s => s with { FluidMotion = FluidMotions.All[Math.Clamp(value, 0, FluidMotions.All.Count - 1)] });

    partial void OnHueFromArtworkChanged(bool value) => TryLooks(s => s with
    {
        HueSource = value ? new HueSource.Artwork() : new HueSource.Fixed((float)FixedHue),
    });

    partial void OnFixedHueChanged(double value)
    {
        OnPropertyChanged(nameof(HueText));
        if (!HueFromArtwork && !_syncing)
        {
            var hue = AccentChoices.Normalize((float)value);
            _lastLookEditMs = Environment.TickCount64;
            SwatchIndex = AccentChoices.SwatchIndex(new HueSource.Fixed(hue));
            TryLooks(s => s with { HueSource = new HueSource.Fixed(hue) });
        }
    }

    /// <summary>A swatch was chosen: its hue becomes the fixed accent hue.</summary>
    [RelayCommand]
    private void ChooseSwatch(AccentSwatch? swatch)
    {
        if (swatch is null)
        {
            return;
        }

        _syncing = true;
        try
        {
            HueFromArtwork = false;
            FixedHue = swatch.Hue;
            SwatchIndex = swatch.Index;
        }
        finally
        {
            _syncing = false;
        }

        TryLooks(s => s with { HueSource = new HueSource.Fixed(swatch.Hue) });
    }

    partial void OnTransparencyChanged(double value)
    {
        OnPropertyChanged(nameof(TransparencyText));
        if (!_syncing)
        {
            _lastLookEditMs = Environment.TickCount64;
            TryLooks(s => s with { Transparency = (float)Math.Clamp(value / 100, 0, 1) });
        }
    }

    partial void OnReduceEffectsChanged(bool value) => Change(s => s with { ReduceEffects = value });

    /// <summary>Opening Animation (ADR-0047): applied at once; turned on, it plays, so the person sees what they turned on.</summary>
    partial void OnAnimationsChanged(Animations value) => Change(s => s with { Animations = value });

    partial void OnOpeningAnimationChanged(bool value)
    {
        Change(s => s with { OpeningAnimation = value });
        if (value && !_syncing)
        {
            OpeningRequested?.Invoke();
        }
    }

    partial void OnPanelMaterialChanged(PanelMaterial value) => TryLooks(s => s with { PanelMaterial = value });

    partial void OnNavigationChanged(Navigation value) => TryLooks(s => s with { Navigation = value });

    partial void OnHomeLayoutChanged(HomeLayout value) => TryLooks(s => s with { HomeLayout = value });

    partial void OnLyricsPercentChanged(double value)
    {
        OnPropertyChanged(nameof(LyricsPercentText));
        if (!_syncing)
        {
            _lastLookEditMs = Environment.TickCount64;
            TryLooks(s => s with { LyricsScale = LyricsSizes.Scale(value) });
        }
    }

    partial void OnLyricsAlignIndexChanged(int value) => TryLooks(s => s with { LyricsAlign = value == 1 ? LyricsAlign.Center : LyricsAlign.Start });

    partial void OnShowTranslationChanged(bool value) => TryLooks(s => s with { ShowTranslation = value });

    partial void OnShowRomanizationChanged(bool value) => TryLooks(s => s with { ShowRomanization = value });

    partial void OnLyricsGradualChanged(bool value) => TryLooks(s => s with { LyricsGradual = value });

    partial void OnShowLyricsBarChanged(bool value) => TryLooks(s => s with { ShowLyricsBar = value });

    partial void OnDesktopLyricsChanged(bool value) => Change(s => s with { DesktopLyrics = value });

    /// <summary>Customize…: Settings › Extensions, where Customize's settings are.</summary>
    [RelayCommand]
    private void OpenCustomize() => ExtensionsRequested?.Invoke();

    partial void OnSelectedIconChanged(AppIconChoice? value)
    {
        if (value is not null)
        {
            Change(s => s with { AppIcon = value.Id });
        }
    }

    // ---- playback ----
    partial void OnEqEnabledChanged(bool value) => SendEq();

    partial void OnEqPreampDbChanged(double value) => SendEq();

    /// <summary>
    /// A preset chosen in the menu: its bands and preamp (the core's settings) with the switch as it
    /// is. Custom is only a label for bands that match no preset, so choosing it changes nothing.
    /// </summary>
    partial void OnSelectedPresetChanged(EqPresetChoice? value)
    {
        if (!_syncing && value?.Settings is { } preset)
        {
            ApplyEq(preset);
        }
    }

    /// <summary>Reset to Flat: the core's flat preset (every gain and the preamp at 0 dB), the switch as it is.</summary>
    [RelayCommand]
    private void ResetToFlat()
    {
        var flat = _eqPresets.FirstOrDefault(p => p.Id == "flat")?.Settings
            ?? CurrentEq() with { PreampDb = 0f, Bands = Bands.Select(b => b.Band with { GainDb = 0f }).ToArray() };
        ApplyEq(flat);
        UpdatePresetChoice();
    }

    partial void OnReplayGainIndexChanged(int value) => SendReplayGain();

    partial void OnReplayGainPreampDbChanged(double value) => SendReplayGain();

    partial void OnCrossfadeEnabledChanged(bool value) => SendCrossfade();

    partial void OnCrossfadeSecondsChanged(double value) => SendCrossfade();

    partial void OnAlbumContinuityChanged(bool value) => SendCrossfade();

    partial void OnResumeOnLaunchChanged(bool value) => Change(s => s with { ResumeOnLaunch = value });

    partial void OnRadioExploreChanged(RadioExplore value) => Change(s => s with { RadioExplore = value });

    partial void OnMiniKeepOnTopChanged(bool value) => ChangeMiniPlayer(m => m with { KeepOnTop = value });

    partial void OnMiniOpenWhenClosedChanged(bool value) => ChangeMiniPlayer(m => m with { OpenWhenWindowClosed = value });

    partial void OnMiniShowLyricsLineChanged(bool value) => ChangeMiniPlayer(m => m with { ShowLyricsLine = value });

    private void ChangeMiniPlayer(Func<MiniPlayerSettings, MiniPlayerSettings> edit) =>
        Change(s => s with { MiniPlayer = edit(s.MiniPlayer ?? MiniPlayerSettings.Default) });

    /// <summary>
    /// Settings › Playback › Streaming Quality's levels (QualityMenu.SettingsLevels): Master and Hi-Res
    /// only where an enabled source offers them, or while one is chosen.
    /// </summary>
    public IReadOnlyList<StreamingQuality> StreamingLevels { get; private set; } = QualityMenu.SettingsLevels([], StreamingQuality.Auto);

    /// <summary>Their names, the choice's items (StreamingQualityIndex picks one).</summary>
    public ObservableCollection<string> StreamingLevelNames { get; } = [];

    partial void OnStreamingQualityIndexChanged(int value)
    {
        if (value >= 0 && value < StreamingLevels.Count)
        {
            var level = StreamingLevels[value];
            Change(s => s with { StreamingQuality = level });
        }
    }

    /// <summary>Lists the levels the enabled sources offer (only when they change), with the chosen one picked.</summary>
    private void SyncStreamingLevels(CoreSnapshot state)
    {
        var chosen = state.Settings.StreamingQuality;
        var levels = QualityMenu.SettingsLevels(state.Sources.Plugins.Where(p => p.Enabled).SelectMany(p => p.Qualities ?? []), chosen);
        if (StreamingLevelNames.Count != levels.Count || !levels.SequenceEqual(StreamingLevels))
        {
            StreamingLevels = levels;
            StreamingLevelNames.Clear();
            foreach (var level in levels)
            {
                StreamingLevelNames.Add(QualityMenu.LevelName(level, S.L));
            }
        }

        StreamingQualityIndex = Math.Max(0, StreamingLevels.ToList().IndexOf(chosen));
    }

    // ---- library ----
    partial void OnWatchFoldersChanged(bool value) => Change(s => s with { WatchFolders = value });

    /// <summary>Add Folder…: a folder the person picks joins the library.</summary>
    [RelayCommand]
    private Task AddFolder() => LibraryActions.AddFolderAsync(S);

    /// <summary>Remove Folder… asks first: its songs leave the library and its playlists; the files stay.</summary>
    [RelayCommand]
    private async Task RemoveFolder(FolderItem? folder)
    {
        if (folder is not null && await S.Platform.ConfirmAsync(
                S.L.Format("Library_RemoveFolderTitle", folder.Name), S.L.Get("Library_RemoveFolderBody"), S.L.Get("Action_RemoveFolder"), S.L.Get("Action_Cancel")))
        {
            S.Send(new CoreCommand.RemoveRoot(folder.Path));
            Folders.Remove(folder);
        }
    }

    /// <summary>Show in Explorer for a music folder.</summary>
    [RelayCommand]
    private void ShowFolder(FolderItem? folder)
    {
        if (folder is not null)
        {
            S.Platform.ShowInExplorer(folder.Path);
        }
    }

    [RelayCommand]
    private void Rescan() => S.Send(new CoreCommand.Rescan());

    // ---- sources ----

    /// <summary>
    /// Allow Unofficial Plugins (ADR-0033): off is the setting off (every unofficial plugin stops, keeping
    /// its accounts and settings); on shows its one warning first while the core says it is due
    /// (SourcesState.CommunityWarning), then sends AllowCommunityPlugins, which turns every unofficial
    /// plugin on; accepted once, on goes straight through.
    /// </summary>
    partial void OnAllowCommunityChanged(bool value)
    {
        if (_syncing)
        {
            return;
        }

        if (!value)
        {
            Change(s => s with { AllowCommunityPlugins = false });
            return;
        }

        if (!S.Hub.State.Sources.CommunityWarning)
        {
            S.Send(new CoreCommand.AllowCommunityPlugins());
            return;
        }

        _ = ConfirmUnofficialAsync();
    }

    private async Task ConfirmUnofficialAsync()
    {
        if (await S.Platform.ConfirmAsync(S.L.Get("Community_Title"), S.L.Get("Community_Disclosure"), S.L.Get("Community_Accept"), S.L.Get("Action_Cancel"), deletes: false))
        {
            S.Send(new CoreCommand.AllowCommunityPlugins());
        }
        else
        {
            _syncing = true;
            AllowCommunity = false;
            _syncing = false;
        }
    }

    /// <summary>Install from File…: a .jfpkg the person picks.</summary>
    [RelayCommand]
    private async Task InstallPlugin()
    {
        var path = await S.Platform.PickFileAsync([".jfpkg"]);
        if (path is not null)
        {
            S.Send(new CoreCommand.InstallPlugin(path));
        }
    }

    internal void RequestSignIn(PluginInfo plugin, AuthMethod method) => SignIns.SignIn(plugin, method);

    internal void RequestAddAccount(PluginInfo plugin, AuthMethod method) => SignIns.AddAccount(plugin, method);

    /// <summary>Connects to a service from Add a Source; see <see cref="SourceSignIns.Connect"/>.</summary>
    public void Connect(SourcePresetViewModel preset, string? address, AuthMethod method) => SignIns.Connect(preset, address, method);

    private void Change(Func<AppSettings, AppSettings> edit)
    {
        if (_syncing)
        {
            return;
        }

        S.Send(new CoreCommand.SetSettings(edit(S.Hub.State.Settings)));
    }

    /// <summary>
    /// A look changed on Appearance: tried on the whole app and saved only by Keep (ADR-0046). The settings
    /// the core shows during a trial already hold the looks tried before, so the tries add up.
    /// </summary>
    private void TryLooks(Func<AppSettings, AppSettings> edit)
    {
        if (_syncing)
        {
            return;
        }

        S.Send(new CoreCommand.TrySettings(edit(S.Hub.State.Settings)));
    }

    private string Decibels(double db) =>
        S.L.Format("Playback_DecibelValue", Math.Round(db, 1).ToString("+0.0;−0.0;0.0", S.L.Culture));

    /// <summary>The equalizer as the page shows it: the switch, the preamp and the core's bands with the sliders' gains.</summary>
    private EqSettings CurrentEq() => new(
        EqEnabled,
        (float)Math.Round(EqPreampDb, 1),
        Bands.Select(b => b.Band with { GainDb = (float)Math.Round(b.GainDb, 1) }).ToArray());

    private void OnBandChanged(EqBandViewModel band)
    {
        SendEq();
        UpdatePresetChoice();
    }

    private void SendEq()
    {
        if (_syncing)
        {
            return;
        }

        _lastAudioEditMs = Environment.TickCount64;
        S.Send(new CoreCommand.SetEq(CurrentEq()));
    }

    /// <summary>Shows <paramref name="eq"/>'s gains and preamp and sends it with the switch as it is.</summary>
    private void ApplyEq(EqSettings eq)
    {
        _syncing = true;
        try
        {
            EqPreampDb = eq.PreampDb;
            if (Bands.Count == eq.Bands.Count)
            {
                foreach (var band in Bands)
                {
                    band.Syncing = true;
                    band.GainDb = eq.Bands[band.Index].GainDb;
                    band.Syncing = false;
                }
            }
            else
            {
                SyncBands(eq);
            }
        }
        finally
        {
            _syncing = false;
        }

        _lastAudioEditMs = Environment.TickCount64;
        S.Send(new CoreCommand.SetEq(eq with { Enabled = EqEnabled }));
    }

    /// <summary>
    /// The Preset menu follows the bands: the core's preset whose gains they have, else Custom, which
    /// is listed only then. The menu's own selection, changed here, applies no preset.
    /// </summary>
    private void UpdatePresetChoice()
    {
        if (_eqPresets.Count == 0)
        {
            return;
        }

        var current = CurrentEq();
        var match = Presets.FirstOrDefault(p => p.Settings is { } s && current.SameGains(s));
        var syncing = _syncing;
        _syncing = true;
        try
        {
            if (match is not null)
            {
                SelectedPreset = match;
                if (_custom is not null)
                {
                    Presets.Remove(_custom);
                }
            }
            else
            {
                _custom ??= EqPresetChoice.Custom(S.L);
                if (!Presets.Contains(_custom))
                {
                    Presets.Add(_custom);
                }

                SelectedPreset = _custom;
            }
        }
        finally
        {
            _syncing = syncing;
        }
    }

    /// <summary>The sliders take the core's bands: new ones when the layout changed, else only their gains.</summary>
    private void SyncBands(EqSettings eq)
    {
        if (Bands.Count != eq.Bands.Count || Bands.Zip(eq.Bands).Any(p => !p.First.SameShape(p.Second)))
        {
            Bands.Clear();
            for (var i = 0; i < eq.Bands.Count; i++)
            {
                Bands.Add(new EqBandViewModel(i, eq.Bands[i], OnBandChanged));
            }

            return;
        }

        foreach (var band in Bands)
        {
            band.Syncing = true;
            band.GainDb = eq.Bands[band.Index].GainDb;
            band.Syncing = false;
        }
    }

    private void SendReplayGain()
    {
        if (_syncing)
        {
            return;
        }

        _lastAudioEditMs = Environment.TickCount64;
        var mode = ReplayGainIndex switch
        {
            1 => ReplayGainMode.Track,
            2 => ReplayGainMode.Album,
            _ => ReplayGainMode.Off,
        };
        S.Send(new CoreCommand.SetReplayGain(mode, (float)Math.Round(ReplayGainPreampDb, 1)));
    }

    private void SendCrossfade()
    {
        if (_syncing)
        {
            return;
        }

        _lastAudioEditMs = Environment.TickCount64;
        var ms = (uint)Math.Clamp(Math.Round(CrossfadeSeconds) * 1_000, CrossfadeSettings.MinDurationMs, CrossfadeSettings.MaxDurationMs);
        S.Send(new CoreCommand.SetCrossfade(new CrossfadeSettings(CrossfadeEnabled, ms, AlbumContinuity)));
    }

    private void Apply(CoreSnapshot state)
    {
        _applied = state;
        var s = state.Settings;
        Trial.Update(state.Trial);
        LyricsLook.Follow(state);
        OnPropertyChanged(nameof(ShowFluidMotion));
        _syncing = true;
        try
        {
            AppearanceIndex = s.Appearance switch
            {
                AppearancePreference.Light => 1,
                AppearancePreference.Dark => 2,
                _ => 0,
            };
            StyleIndex = NowPlayingBackdrops.Of(s) switch
            {
                NowPlayingBackground.BlurredCover => 1,
                NowPlayingBackground.Misty => 2,
                NowPlayingBackground.Fluid => 3,
                _ => 0,
            };
            GlassStyleIndex = Math.Max(0, GlassStyles.All.ToList().IndexOf(s.GlassStyle));
            FluidMotionIndex = Math.Max(0, FluidMotions.All.ToList().IndexOf(s.FluidMotion));
            PanelMaterial = s.PanelMaterial;
            Navigation = s.Navigation;
            HomeLayout = s.HomeLayout;
            HueFromArtwork = s.HueSource is HueSource.Artwork;
            var lookEchoes = Environment.TickCount64 - _lastLookEditMs <= EchoGuard.TotalMilliseconds;
            if (s.HueSource is HueSource.Fixed f && !lookEchoes)
            {
                FixedHue = f.Hue;
            }

            SwatchIndex = AccentChoices.SwatchIndex(s.HueSource);
            if (!lookEchoes)
            {
                Transparency = Math.Round(Math.Clamp(s.Transparency, 0, 1) * 100);
            }

            ReduceEffects = s.ReduceEffects;
            OpeningAnimation = s.OpeningAnimation;
            Animations = s.Animations;
            if (!lookEchoes)
            {
                LyricsPercent = LyricsSizes.Percent(s.LyricsScale);
            }

            LyricsAlignIndex = s.LyricsAlign == LyricsAlign.Center ? 1 : 0;
            SelectedIcon = Icons.FirstOrDefault(i => i.Id == s.AppIcon) ?? Icons[0];
            ShowTranslation = s.ShowTranslation;
            ShowRomanization = s.ShowRomanization;
            LyricsGradual = s.LyricsGradual;
            ShowLyricsBar = s.ShowLyricsBar;
            DesktopLyrics = s.DesktopLyrics;
            CanInstallPlugins = state.Sources.CanInstallPlugins;
            ResumeOnLaunch = s.ResumeOnLaunch;
            RadioExplore = s.RadioExplore;
            SyncStreamingLevels(state);
            var mini = s.MiniPlayer ?? MiniPlayerSettings.Default;
            MiniKeepOnTop = mini.KeepOnTop;
            MiniOpenWhenClosed = mini.OpenWhenWindowClosed;
            MiniShowLyricsLine = mini.ShowLyricsLine;
            WatchFolders = s.WatchFolders;
            AllowCommunity = s.AllowCommunityPlugins;
            if (Environment.TickCount64 - _lastAudioEditMs > EchoGuard.TotalMilliseconds)
            {
                EqEnabled = s.Eq.Enabled;
                EqPreampDb = s.Eq.PreampDb;
                SyncBands(s.Eq);
                ReplayGainIndex = s.ReplayGainMode switch
                {
                    ReplayGainMode.Track => 1,
                    ReplayGainMode.Album => 2,
                    _ => 0,
                };
                ReplayGainPreampDb = s.PreampDb;
                CrossfadeEnabled = s.Crossfade.Enabled;
                CrossfadeSeconds = s.Crossfade.DurationMs / 1000.0;
                AlbumContinuity = s.Crossfade.AlbumContinuity;
            }

            UpdatePresetChoice();
            SyncPlugins(state);
            SourceSignIns.Sync(SourcePresets, state.Sources, S.L);
            Updates.Update(state.Update, s);
            Downloads.Apply(s, state.Downloads);
            Proxy.Apply(s.Proxy);
        }
        finally
        {
            _syncing = false;
        }

        UpdateScan(S.Hub.ScanProgress);
    }

    /// <summary>Sources under Sources, extensions (AI Lyrics, Customize) under Extensions, each in the core's order.</summary>
    private void SyncPlugins(CoreSnapshot state)
    {
        var byId = Plugins.ToDictionary(p => p.Id);
        Plugins.Clear();
        foreach (var info in state.Sources.Sources)
        {
            var vm = byId.TryGetValue(info.Id, out var existing) ? existing : new PluginViewModel(S, this);
            vm.Update(info);
            Plugins.Add(vm);
        }

        var extensions = Extensions.ToDictionary(e => e.Plugin.Id);
        Extensions.Clear();
        foreach (var info in state.Sources.Extensions)
        {
            var vm = extensions.TryGetValue(info.Id, out var existing) ? existing : new ExtensionViewModel(S, new PluginViewModel(S, this));
            vm.Update(info, state);
            Extensions.Add(vm);
        }
    }
}

/// <summary>A sign-in button of an installed source: the method's title ("Sign In with QR Code") and the command that starts it.</summary>
public sealed class SignInAction(SignInMethodChoice choice, Action start)
{
    public string Title => choice.Title;

    public AuthMethod Method => choice.Method;

    public IRelayCommand Command { get; } = new RelayCommand(start);

    public override string ToString() => Title;
}

/// <summary>
/// One of a source's signed-in accounts in Settings › Sources (ADR-0029 §1; docs/ui.md, "Accounts"):
/// its name (never its id), checked while active; choosing it switches to it, and Sign Out signs out
/// of it.
/// </summary>
public sealed class SourceAccountItem(ShellServices s, string plugin, SourceAccount account)
{
    public string Name => account.Name;

    public bool IsActive => account.Active;

    /// <summary>The accounts of one source choose together.</summary>
    public string GroupName => "accounts:" + plugin;

    /// <summary>"Sign Out of {name}", for Narrator.</summary>
    public string SignOutLabel => s.L.Format("Source_SignOutAccount", account.Name);

    /// <summary>Makes it the active account; the source's lists show its kept lists, then refresh.</summary>
    public IRelayCommand SwitchCommand { get; } = new RelayCommand(() =>
    {
        if (!account.Active)
        {
            s.Send(new CoreCommand.SwitchAccount(plugin, account.Id));
        }
    });

    public IRelayCommand SignOutCommand { get; } = new RelayCommand(() => s.Send(new CoreCommand.SignOutAccount(plugin, account.Id)));
}

/// <summary>
/// One installed source in Settings › Sources › Installed: its name, badge and status; Enabled, a
/// sign-in button for each method it offers (or Sign Out), its accounts with Add Account… (v0.0.10),
/// its own settings, "Version · Author" and Uninstall…, which asks first. An appearance plugin's
/// settings (Customize) are tried on the whole app as they change, with no Save (ADR-0046).
/// </summary>
public sealed partial class PluginViewModel(ShellServices s, SettingsViewModel owner) : ObservableObject
{
    /// <summary>How long a tried form's own changes come back from the core as echoes, which do not rebuild it.</summary>
    private const long EchoGuardMs = 700;

    private bool _syncing;

    /// <summary>A tried form's settings as last tried (or as it was built): the same settings are not tried again.</summary>
    private string? _triedJson;
    private long _lastEditMs = long.MinValue / 2;

    /// <summary>The plugin and version the schema in the app's language was asked for, and the answer.</summary>
    private (string Id, string Version, string Language)? _localizedFor;
    private string? _localizedSchema;

    [ObservableProperty]
    private bool _isEnabled;

    [ObservableProperty]
    private PluginInfo? _info;

    [ObservableProperty]
    private PluginSettingsForm? _form;

    public string Id => Info?.Id ?? string.Empty;

    public string Name => Info?.Name ?? string.Empty;

    /// <summary>"Version 1.2.0 · Author".</summary>
    public string Details => Info is null ? string.Empty : s.L.Format("Source_Details", Info.Version, Info.Author);

    public bool IsOfficial => Info?.Badge == PluginBadge.Official;

    /// <summary>Its icon as a URI an image loads; without one it has the glyph of its kind.</summary>
    public string? IconUri => Info?.Icon is { } icon ? FileUris.From(icon) : null;

    public bool HasIcon => IconUri is not null;

    /// <summary>Enabled can be switched: an unofficial one follows Allow Unofficial Plugins (ADR-0033).</summary>
    public bool CanSwitch => IsOfficial || s.Hub.State.Settings.AllowCommunityPlugins;

    /// <summary>"Official" or "Community · unofficial".</summary>
    public string BadgeLabel => s.L.Get(IsOfficial ? "Source_Official" : "Source_Community");

    public string? Account => Info?.Account;

    /// <summary>"Signed in as …" or "Not signed in"; empty for a source that never signs in.</summary>
    public string Status => Info switch
    {
        { Account: { } account } => s.L.Format("Source_SignedInAs", account),
        { AuthMethods.Count: > 0 } => s.L.Get("Source_NotSignedIn"),
        _ => string.Empty,
    };

    public bool IsSignedIn => Info?.Account is not null;

    /// <summary>Its signed-in accounts, the active one checked (empty from a core that does not list them).</summary>
    public IReadOnlyList<SourceAccountItem> Accounts { get; private set; } = [];

    public bool HasAccounts => Accounts.Count > 0;

    /// <summary>Add Account…, one action per sign-in method (the page asks which when there are several).</summary>
    public IReadOnlyList<SignInAction> AddAccountActions { get; private set; } = [];

    public bool CanAddAccount => HasAccounts && AddAccountActions.Count > 0;

    /// <summary>"A newer version ({update}) is in Jellyfesh's Community Plugins.", on its card (v0.0.10).</summary>
    public string UpdateNotice => Info is { } info ? SourceOffers.UpdateNotice(info, s.L) : string.Empty;

    /// <summary>Download, which opens the Community Plugins; no button without their address.</summary>
    public bool CanDownloadUpdate => UpdateNotice.Length > 0 && SourceOffers.CommunityPluginsUrl(s.Hub.State.Sources) is not null;

    [RelayCommand]
    private void DownloadUpdate() => ItemLinks.Open(s, SourceOffers.CommunityPluginsUrl(s.Hub.State.Sources));

    /// <summary>The one Sign Out of a core that lists no accounts (with accounts, each has its own).</summary>
    public bool ShowsSignOut => IsSignedIn && !HasAccounts;

    public bool CanSignIn => Info is { AuthMethods.Count: > 0 } && !IsSignedIn;

    public bool VendorPlayback => Info?.VendorPlayback ?? false;

    public IReadOnlyList<AuthMethod> AuthMethods => Info?.AuthMethods ?? [];

    /// <summary>It signs in some way (AI Lyrics' API key): its sign-in row shows.</summary>
    public bool HasAuthMethods => AuthMethods.Count > 0;

    /// <summary>A button for each way the source signs in, in its order, with the shared labels.</summary>
    public IReadOnlyList<SignInAction> SignInActions { get; private set; } = [];

    public bool HasSettings => Form is { IsEmpty: false };

    /// <summary>An appearance plugin (Customize): its settings are tried on the whole app as they change, and kept with Keep.</summary>
    public bool TriesSettings => Info is { } info && TrialRules.TriesSettings(info);

    /// <summary>Its settings are saved with Save: every plugin but an appearance one.</summary>
    public bool SavesSettings => !TriesSettings;

    public void Update(PluginInfo info, TrialState? trial = null)
    {
        ArgumentNullException.ThrowIfNull(info);
        _syncing = true;
        Info = info;
        IsEnabled = info.Enabled;
        var language = s.L.LanguageTag();
        var key = (info.Id, info.Version, language);
        var localized = _localizedFor == key ? _localizedSchema : null;
        SetForm(PluginSettingsForm.Create(localized ?? info.SettingsSchemaJson, Shown(info, trial ?? s.Hub.State.Trial)));
        SignInActions = info.AuthMethods.Select(m => new SignInAction(SignInMethodChoice.For(m, s.L), () => SignIn(m))).ToArray();
        Accounts = (info.Accounts ?? []).Select(a => new SourceAccountItem(s, info.Id, a)).ToArray();
        AddAccountActions = info.AuthMethods.Select(m => new SignInAction(SignInMethodChoice.For(m, s.L), () => owner.RequestAddAccount(info, m))).ToArray();
        _syncing = false;
        OnPropertyChanged(string.Empty);
        if (_localizedFor != key && language != "en")
        {
            _ = LocalizeAsync(key);
        }
    }

    /// <summary>
    /// The settings in the app's language (localized_settings_schema, API 1.2), English where the
    /// plugin has no word: asked once per plugin version, then the form is built from it.
    /// </summary>
    private async Task LocalizeAsync((string Id, string Version, string Language) key)
    {
        _localizedFor = key;
        _localizedSchema = null;
        var schema = await s.QueryAsync(c => c.LocalizedSettingsSchema(key.Id, key.Language));
        if (schema.IsOk && schema.Value is { Length: > 0 } text && _localizedFor == key && Info is { } info && info.Id == key.Id)
        {
            _localizedSchema = text;
            SetForm(PluginSettingsForm.Create(text, Shown(info, s.Hub.State.Trial)));
            OnPropertyChanged(nameof(HasSettings));
        }
    }

    // ---- trying looks (ADR-0046) ----

    /// <summary>The settings the form shows: an appearance plugin's tried ones while the trial holds them.</summary>
    private static string Shown(PluginInfo info, TrialState trial) =>
        TrialRules.TriesSettings(info) ? TrialRules.ShownSettings(trial, info.Id, info.SettingsJson) : info.SettingsJson;

    /// <summary>The schema the form is built from: the one in the app's language once it came.</summary>
    private string SchemaOf(PluginInfo info) =>
        _localizedFor is { } key && key.Id == info.Id && key.Version == info.Version && _localizedSchema is { } localized
            ? localized
            : info.SettingsSchemaJson;

    private void SetForm(PluginSettingsForm form)
    {
        if (Form is { } old)
        {
            Watch(old, false);
        }

        s.Recorder.Stop();
        Form = form;
        MakeShortcuts(form);
        _triedJson = null;
        if (Info is { } info && TrialRules.TriesSettings(info))
        {
            _triedJson = form.ToJson();
            Watch(form, true);
        }
    }

    /// <summary>A tried form follows every change of its fields: a slider while it moves, a choice when made.</summary>
    private void Watch(PluginSettingsForm form, bool on)
    {
        foreach (var field in form.Fields)
        {
            if (on)
            {
                field.PropertyChanged += OnFieldChanged;
                field.Items.CollectionChanged += OnChecklistChanged;
            }
            else
            {
                field.PropertyChanged -= OnFieldChanged;
                field.Items.CollectionChanged -= OnChecklistChanged;
            }

            foreach (var item in field.Items)
            {
                if (on)
                {
                    item.PropertyChanged += OnFieldChanged;
                }
                else
                {
                    item.PropertyChanged -= OnFieldChanged;
                }
            }
        }
    }

    private void OnFieldChanged(object? sender, System.ComponentModel.PropertyChangedEventArgs e)
    {
        if (e.PropertyName is nameof(SettingField.Value) or nameof(SettingField.IsOn) or nameof(SettingField.Choice)
            or nameof(SettingField.Text) or nameof(ChecklistItem.IsChecked))
        {
            TrySettings();
        }
    }

    private void OnChecklistChanged(object? sender, System.Collections.Specialized.NotifyCollectionChangedEventArgs e) => TrySettings();

    /// <summary>An appearance plugin's settings changed on its form: the whole app tries them at once.</summary>
    private void TrySettings()
    {
        if (_syncing || Info is not { } info || Form is not { } form || !TrialRules.TriesSettings(info) || !form.Validate())
        {
            return;
        }

        var json = form.ToJson();
        if (json == _triedJson)
        {
            return;
        }

        _triedJson = json;
        _lastEditMs = Environment.TickCount64;
        s.Send(new CoreCommand.TryPluginSettings(info.Id, json));
        ShowShortcuts(form);
    }

    // ---- shortcut keys (ADR-0052) ----

    /// <summary>The rows of the form's shortcut settings: what the core says of the keys pressed in them goes into the form, and is tried.</summary>
    private void MakeShortcuts(PluginSettingsForm form)
    {
        if (Info is not { } info || !form.Fields.Any(f => f.Kind == SettingFieldKind.Shortcut))
        {
            return;
        }

        foreach (var field in form.Fields.Where(f => f.Kind == SettingFieldKind.Shortcut))
        {
            field.Shortcut = new ShortcutField(
                field.Label,
                s.L,
                s.Recorder,
                (command, choice) => s.Core.ChooseShortcut(info.Id, form.ToJson(), command, choice),
                changes => ChangeShortcuts(form, changes),
                command => form.Fields.FirstOrDefault(f => f.Shortcut?.Shortcut?.Command == command)?.Label ?? KeyboardShortcuts.Name(command, s.L));
        }

        ShowShortcuts(form);
    }

    /// <summary>Every row's keys with the form's settings: a key taken from one command changes another's row too.</summary>
    private void ShowShortcuts(PluginSettingsForm form)
    {
        if (Info is not { } info || !form.Fields.Any(f => f.Shortcut is not null))
        {
            return;
        }

        var rows = s.Core.PluginShortcuts(info.Id, form.ToJson()).ToDictionary(r => r.Setting, r => r.Shortcut, StringComparer.Ordinal);
        foreach (var field in form.Fields)
        {
            if (field.Shortcut is { } row)
            {
                row.Shortcut = rows.GetValueOrDefault(field.Name);
            }
        }
    }

    /// <summary>The changes a key makes, all at once: one of them may take the key from another command.</summary>
    private void ChangeShortcuts(PluginSettingsForm form, IReadOnlyList<ShortcutChange> changes)
    {
        _syncing = true;
        foreach (var change in changes)
        {
            if (form.Fields.FirstOrDefault(f => f.Name == change.Setting) is { } field)
            {
                field.Text = change.Value;
            }
        }

        _syncing = false;
        TrySettings();
    }

    /// <summary>
    /// The trial changed: an appearance plugin's form shows the settings it holds, or the stored ones once it
    /// lets them go (Undo, Keep), unless the form is being changed right now (the core echoing it).
    /// </summary>
    internal void TrialChanged(TrialState trial)
    {
        if (Info is not { } info || !TrialRules.TriesSettings(info) || Form is not { } form
            || Environment.TickCount64 - _lastEditMs <= EchoGuardMs)
        {
            return;
        }

        var fresh = PluginSettingsForm.Create(SchemaOf(info), Shown(info, trial));
        if (fresh.ToJson() != form.ToJson())
        {
            SetForm(fresh);
            OnPropertyChanged(nameof(HasSettings));
        }
    }

    /// <summary>Undo or Reset to Defaults went out: the next trial change shows its settings, however recent the last edit.</summary>
    internal void ForgetEdits() => _lastEditMs = long.MinValue / 2;

    partial void OnIsEnabledChanged(bool value)
    {
        if (_syncing || Info is null)
        {
            return;
        }

        // It asks nothing: an unofficial plugin's switch works while Allow Unofficial Plugins is on (ADR-0033).
        s.Send(new CoreCommand.SetPluginEnabled(Info.Id, value));
    }

    /// <summary>Signs in with <paramref name="method"/>, one of the methods the source offers.</summary>
    [RelayCommand]
    private void SignIn(AuthMethod method)
    {
        if (Info is { } info && info.AuthMethods.Contains(method))
        {
            owner.RequestSignIn(info, method);
        }
    }

    [RelayCommand]
    private void SignOut()
    {
        if (Info is { } info)
        {
            s.Send(new CoreCommand.Logout(info.Id));
        }
    }

    [RelayCommand]
    private void SaveSettings()
    {
        if (Info is { } info && Form is { } form && form.Validate())
        {
            s.Send(new CoreCommand.SetPluginSettings(info.Id, form.ToJson()));
        }
    }

    /// <summary>Uninstall… asks "Uninstall Name?" first: its settings and sign-in are removed.</summary>
    [RelayCommand]
    private async Task Uninstall()
    {
        if (Info is { } info && await s.Platform.ConfirmAsync(
                s.L.Format("Source_UninstallTitle", info.Name), s.L.Get("Source_UninstallBody"), s.L.Get("Action_Uninstall"), s.L.Get("Action_Cancel")))
        {
            s.Send(new CoreCommand.UninstallPlugin(info.Id));
        }
    }
}
