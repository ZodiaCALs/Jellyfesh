using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Jellyfesh.Appearance;
using Jellyfesh.Core;
using Jellyfesh.Drawing;
using Jellyfesh.Formatting;
using Jellyfesh.Services;

namespace Jellyfesh.ViewModels;

/// <summary>
/// The root of the shell's state: it starts the hub, keeps the player, queue and lyrics in step
/// with the core's slices, and makes page view models. One per window.
/// </summary>
public sealed partial class AppViewModel : ObservableObject, IDisposable
{
    private bool _systemIsDark;
    private bool _systemStandsStill;
    private bool _lyricsHidden;
    private bool _disposed;

    private SearchViewModel? _search;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(MiniPlayer))]
    private AppSettings _settings = AppSettings.Default;

    /// <summary>Settings › Appearance › Mini Player (ADR-0026 §4); the core's defaults until it says.</summary>
    public MiniPlayerSettings MiniPlayer => Settings.MiniPlayer ?? MiniPlayerSettings.Default;

    [ObservableProperty]
    private Core.Appearance _appearance = Core.Appearance.Light;

    [ObservableProperty]
    private ThemePalette _palette = FallbackTheme.Value.Light;

    [ObservableProperty]
    private string? _backdropPath;

    /// <summary>What Now Playing shows behind it now (NowPlayingBackdrops): the backdrop, the Blurred Cover, or null for the Misty field.</summary>
    [ObservableProperty]
    private string? _nowPlayingBackdropPath;

    /// <summary>The Blurred Cover for the current appearance, for Settings' preview; null without a cover.</summary>
    [ObservableProperty]
    private string? _blurredCoverPath;

    /// <summary>The Fluid backdrop's four colours for the appearance in use, the base first (ADR-0039).</summary>
    [ObservableProperty]
    private IReadOnlyList<Rgba> _fluidColors = [];

    private bool _panelMaterialMoved;

    [ObservableProperty]
    private string _appIcon = AppIcons.DefaultLight;

    [ObservableProperty]
    private bool _isScanning;

    [ObservableProperty]
    private string _scanText = string.Empty;

    /// <summary>
    /// How much moves (ADR-0056): Settings › Appearance › Animations, unless Windows' Animation Effects are off or Reduce
    /// Motion and Transparency is on. Every view asks Drawing/Movement with it.
    /// </summary>
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(ReduceMotion))]
    private Moving _moving = Moving.Lively;

    /// <summary>How the words of the current lyric line light (ADR-0059): what the person chose, as far as anything moves.</summary>
    [ObservableProperty]
    private WordStyle _wordStyle = new(WordLight.Fills, Rises: true, Grows: true);

    /// <summary>The look (ADR-0020): the window applies it live.</summary>
    [ObservableProperty]
    private LookState _look = LookState.Default;

    /// <summary>Now Playing shows Show Translations (ADR-0038 §2): the song's lyrics have a translation with a line.</summary>
    [ObservableProperty]
    private bool _hasTranslation;

    /// <summary>Windows' Animation Effects are off: nothing moves, whatever is chosen.</summary>
    public bool SystemStandsStill => _systemStandsStill;

    /// <summary>Nothing travels or turns by itself: the record, the Fluid backdrop and the level glyph stand still.</summary>
    public bool ReduceMotion => !Moving.Travels();

    public AppViewModel(
        ICoreClient core,
        IUiDispatcher ui,
        ILocalizer localizer,
        IShellPlatform platform,
        IDrawingTime time,
        IMonotonicClock clock,
        IOneShotTimer timer,
        IProStore? store = null,
        AboutInfo.Links? links = null,
        DevicePreferences? device = null,
        bool automated = false)
    {
        var hub = new CoreHub(core, ui);
        var ticker = new PlaybackTicker(time.CreateClock(), clock, timer);
        device ??= new DevicePreferences(null);
        Services = new ShellServices(hub, ui, localizer, platform, time, ticker) { Device = device, LanguageAtStart = AppLanguages.Chosen(device) };

        // Before the first snapshot is read: the plugins' names in it, and what sources say, come in the app's language.
        core.SetLanguage(localizer.LanguageTag());
        Player = new PlayerViewModel(Services);
        Queue = new QueueViewModel(Services);
        Radio = new RadioViewModel(Services);
        Gathering = new GatheringViewModel(Services);
        Lyrics = new LyricsPresenter(time);
        LyricsBar = new LyricsBarPresenter(time);
        Pro = new ProViewModel(Services, store, links);
        LyricsLook = new LyricsLookViewModel(Services, Pro, tries: false);
        AiLyrics = new AiLyricsViewModel(Services, Pro);
        MiniWindow = new MiniWindowViewModel(Services, Pro, Player);
        Comments = new CommentsViewModel(Services);
        Welcome = new WelcomeViewModel(Services, AppFolders.Home, links);
        PluginGuide = new PluginGuideViewModel(Services, () => CreateSettings(_ => null));
        ByItself = new ByItself(Services, automated);
        ByItself.Requested += OpenByItself;
        Links = links;
        ticker.Attach(Lyrics);
        ticker.Attach(LyricsBar);
    }

    public ShellServices Services { get; }

    public PlayerViewModel Player { get; }

    public QueueViewModel Queue { get; }

    /// <summary>The mini player's window (ADR-0049): its size and shape, its lines and its menu.</summary>
    public MiniWindowViewModel MiniWindow { get; }

    /// <summary>Radio (v0.1.0, ADR-0035): For You's card, the player bar, More and the queue.</summary>
    public RadioViewModel Radio { get; }

    /// <summary>A Shuffle gathering a source's whole list (v0.1.1, ADR-0044): the window's notice, with Cancel.</summary>
    public GatheringViewModel Gathering { get; }

    public LyricsPresenter Lyrics { get; }

    /// <summary>The lyrics bar (the player bar's line, Desktop Lyrics).</summary>
    public LyricsBarPresenter LyricsBar { get; }

    /// <summary>The lyrics' menu in Now Playing (ADR-0059).</summary>
    public LyricsLookViewModel LyricsLook { get; }

    /// <summary>Jellyfesh Pro: the Pro sheet and Settings › Extensions show it.</summary>
    public ProViewModel Pro { get; }

    /// <summary>AI Lyrics in the Lyrics pane and the song menu.</summary>
    public AiLyricsViewModel AiLyrics { get; }

    /// <summary>Now Playing's Comments pane, for songs from sources with comments.</summary>
    public CommentsViewModel Comments { get; }

    /// <summary>The welcome guide (ADR-0042): once at launch, and from Settings › About.</summary>
    public WelcomeViewModel Welcome { get; }

    /// <summary>The plugin guide (ADR-0048): once after the welcome guide, and from Settings.</summary>
    public PluginGuideViewModel PluginGuide { get; }

    /// <summary>What opens over the window without being asked for, one after the other; never in a test's run.</summary>
    public ByItself ByItself { get; }

    /// <summary>The website's pages (About, the legal links), when the build knows the website.</summary>
    public AboutInfo.Links? Links { get; }

    public NotificationsViewModel Notifications => Services.Notifications;

    /// <summary>Raised after the theme, appearance or style changed, for the app to restyle (UI thread).</summary>
    public event Action? ThemeChanged;

    /// <summary>
    /// Starts reading the core's first snapshot on the thread pool while the window is built
    /// (CoreHub.BeginStart); <see cref="Start"/> takes it. Optional.
    /// </summary>
    public void BeginStart() => Services.Hub.BeginStart();

    public void Start()
    {
        Services.Hub.Changed += OnChanged;
        Services.Hub.Notification += OnNotification;
        Services.Hub.Start();
    }

    /// <summary>
    /// Once, with the core's first settings: a Frosted Panel Material this device kept before the
    /// core held it (v0.0.10) moves to the core's settings, and the device's copy goes.
    /// </summary>
    private void MovePanelMaterial(AppSettings settings)
    {
        if (_panelMaterialMoved)
        {
            return;
        }

        _panelMaterialMoved = true;
        var kept = Services.Device.Get(PanelMaterials.PreferenceKey);
        if (kept is null)
        {
            return;
        }

        if (PanelMaterials.Parse(kept) == PanelMaterial.Frosted && settings.PanelMaterial != PanelMaterial.Frosted)
        {
            Services.Send(new CoreCommand.SetSettings(settings with { PanelMaterial = PanelMaterial.Frosted }));
        }

        Services.Device.Set(PanelMaterials.PreferenceKey, null);
    }

    /// <summary>The system's light/dark choice, and whether its animations are turned off altogether (UISettings in the app).</summary>
    public void SetSystemPreferences(bool isDark, bool standsStill)
    {
        _systemIsDark = isDark;
        _systemStandsStill = standsStill;
        UpdateAppearance(Services.Hub.State);
    }

    public HomeViewModel CreateHome() => new(Services);

    public ForYouViewModel CreateForYou() => new(Services);

    public AlbumsViewModel CreateAlbums() => new(Services);

    public AlbumDetailViewModel CreateAlbum(Album album) => new(Services, album);

    public ArtistsViewModel CreateArtists() => new(Services);

    public ArtistDetailViewModel CreateArtist(Artist artist) => new(Services, artist);

    public SongsViewModel CreateSongs() => new(Services);

    public PlaylistsViewModel CreatePlaylists() => new(Services);

    public PlaylistDetailViewModel CreatePlaylist(PlaylistSummary playlist) => new(Services, playlist);

    public FavoritesViewModel CreateFavorites() => new(Services);

    public DownloadsViewModel CreateDownloads() => new(Services);

    /// <summary>Search, one for the app: its page shows it, and while the top bar shows the bar's field has its words.</summary>
    public SearchViewModel Search => _search ??= new SearchViewModel(Services);

    public SourcesViewModel CreateSources() => new(Services);

    /// <summary>A source's Discover page (its shelves from the core).</summary>
    public DiscoverViewModel CreateDiscover(string source, string title) => new(Services, source, title);

    /// <summary>A page of a source's catalogue: its top level, a folder, an artist, an album or a playlist.</summary>
    public SourceBrowseViewModel CreateSourceBrowse(SourceTarget target) => new(Services, target);

    public SettingsViewModel CreateSettings(Func<string, string?> iconPreview) => new(Services, Player, iconPreview, Pro);

    /// <summary>
    /// Open Files… (the sidebar's foot, ADR-0023): plays the files picked, in the order picked,
    /// without adding them to the library. Any file can be picked; one the core cannot play is
    /// reported as any song that fails.
    /// </summary>
    [RelayCommand]
    private async Task OpenFilesAsync()
    {
        var files = await Services.Platform.PickFilesAsync([]);
        if (files.Count > 0)
        {
            Services.Send(new CoreCommand.PlayTracks([.. files.Select(f => new TrackRef.File(f))], 0));
        }
    }

    /// <summary>
    /// Show Translations (Now Playing's button, Ctrl+Shift+T; ADR-0038 §2): switches Settings ›
    /// Appearance › Lyrics › Show Translations while the song has a translation; nothing otherwise,
    /// as the button is hidden then.
    /// </summary>
    [RelayCommand]
    private void ToggleTranslations()
    {
        if (HasTranslation)
        {
            var settings = Services.Hub.State.Settings;
            Services.Send(new CoreCommand.SetSettings(settings with { ShowTranslation = !settings.ShowTranslation }));
        }
    }

    /// <summary>
    /// Vinyl (Now Playing's button; ADR-0038 §4): part of Customize, so with Pro it switches the
    /// setting the core keeps with the look, and without Pro it opens the Pro sheet.
    /// </summary>
    [RelayCommand]
    private void ToggleVinyl() => Pro.Require(() =>
    {
        var settings = Services.Hub.State.Settings;
        Services.Send(new CoreCommand.SetSettings(settings with { Vinyl = !settings.Vinyl }));
    });

    private void OpenByItself(OwnDialog dialog)
    {
        switch (dialog)
        {
            case OwnDialog.WelcomeGuide:
                Welcome.Show();
                break;
            case OwnDialog.PluginGuide:
                PluginGuide.Show();
                break;
            case OwnDialog.SignInDevice:
                Pro.OfferSignIn(byItself: true);
                break;
        }
    }

    private void OnChanged(SliceChange changes)
    {
        var state = Services.Hub.State;
        Player.OnSlices(changes, state);
        if (changes.HasFlag(SliceChange.Pro))
        {
            Pro.Update(state.Pro);
        }

        if (changes.HasFlag(SliceChange.Look))
        {
            Look = state.Look;
        }

        if ((changes & (SliceChange.AiLyrics | SliceChange.Lyrics | SliceChange.NowPlaying | SliceChange.Pro | SliceChange.Remote)) != 0)
        {
            AiLyrics.Update(state);
        }

        if ((changes & (SliceChange.NowPlaying | SliceChange.Sources | SliceChange.Remote)) != 0)
        {
            Comments.Update(state);
        }

        if (changes.HasFlag(SliceChange.Queue))
        {
            Queue.OnQueue(state.Queue);
        }

        if (changes.HasFlag(SliceChange.Radio))
        {
            Radio.Update(state.Radio);
        }

        var remote = state.Remote.HasSession;
        if (changes.HasFlag(SliceChange.Lyrics) || changes.HasFlag(SliceChange.NowPlaying) || remote != _lyricsHidden)
        {
            // A remote session's service plays its own lyrics, if any: none are shown meanwhile.
            _lyricsHidden = remote;
            Lyrics.Load(remote ? null : state.Lyrics, remote ? null : state.NowPlaying?.Uid);
            LyricsBar.Load(remote ? null : state.Lyrics, remote ? null : state.NowPlaying?.Uid);
            Services.Ticker.Invalidate();
            HasTranslation = !remote && state.Lyrics is { } lyrics && lyrics.Uid == state.NowPlaying?.Uid && NowPlayingNames.HasTranslation(lyrics.Doc);
        }

        if (changes.HasFlag(SliceChange.Settings))
        {
            MovePanelMaterial(state.Settings);
            Settings = state.Settings;
            Lyrics.ShowTranslation = state.Settings.ShowTranslation;
            LyricsBar.ShowTranslation = state.Settings.ShowTranslation;
            Lyrics.ShowRomanization = state.Settings.ShowRomanization;
        }

        if ((changes & (SliceChange.Settings | SliceChange.Look | SliceChange.Lyrics | SliceChange.Pro)) != 0)
        {
            LyricsLook.Follow(state);
        }

        if (changes.HasFlag(SliceChange.Scan))
        {
            IsScanning = state.Scanning;
            var p = Services.Hub.ScanProgress;
            ScanText = p is null ? string.Empty : Services.L.Format("Scan_Progress", p.FilesSeen, p.FilesChanged);
        }

        if (changes.HasFlag(SliceChange.Library))
        {
            Services.Thumbnails.Clear();
        }

        MiniWindow.Follow(changes);
        ByItself.Follow(changes);

        // The look says whether Fluid is drawn (Jellyfesh Pro, ADR-0039).
        if (changes.HasFlag(SliceChange.Theme) || changes.HasFlag(SliceChange.Settings) || changes.HasFlag(SliceChange.Look))
        {
            UpdateAppearance(state);
        }
    }

    private void OnNotification(CoreEvent e)
    {
        switch (e)
        {
            case CoreEvent.Buffering b:
                Player.OnBuffering(b);
                break;
            case CoreEvent.CollectionLoading:
                Gathering.OnNotification(e);
                break;
            case CoreEvent.CommandFailed f when Services.Failed(f.Id, f.Message):
                break; // its sender put it in words
            case CoreEvent.CommandFailed f when Services.IsHandled(f.Id):
                break; // the page that sent it shows it
            default:
                Notifications.Show(e);
                break;
        }
    }

    /// <summary>The lyrics' views draw in the new style as soon as the presenters tell them where the song is.</summary>
    partial void OnWordStyleChanged(WordStyle value)
    {
        Lyrics.Style = LyricsBar.Style = value;
        Services.Ticker.Invalidate();
    }

    private void UpdateAppearance(CoreSnapshot state)
    {
        var appearance = AppearanceResolver.Effective(state.Settings.Appearance, _systemIsDark);
        Moving = Movement.Of(state.Settings.Animations, systemLess: false, systemNone: _systemStandsStill, state.Settings.ReduceEffects);
        WordStyle = Drawing.WordStyle.Of(state.Settings, Moving);
        Appearance = appearance;
        Palette = AppearanceResolver.Palette(state.Theme, appearance);
        BackdropPath = state.Theme?.BackdropFor(appearance);
        BlurredCoverPath = state.Theme?.BlurredCoverFor(appearance);
        NowPlayingBackdropPath = NowPlayingBackdrops.PathFor(state.Settings, state.Theme, appearance, state.Look);
        FluidColors = FluidField.Colors(state.Theme, Palette, appearance);
        AppIcon = AppIcons.Resolve(state.Settings.AppIcon, appearance);
        ThemeChanged?.Invoke();
    }

    /// <summary>Stops listening and shuts the core down (saving the session).</summary>
    public void Dispose()
    {
        if (_disposed)
        {
            return;
        }

        _disposed = true;
        Services.Hub.Changed -= OnChanged;
        Services.Hub.Notification -= OnNotification;
        Services.Hub.Dispose();
        Services.Core.Shutdown();
        Services.Core.Dispose();
    }
}
