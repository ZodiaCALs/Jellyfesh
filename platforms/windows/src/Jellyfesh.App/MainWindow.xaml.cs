using System.Collections.Specialized;
using System.ComponentModel;
using Jellyfesh.App.Controls;
using Jellyfesh.App.Platform;
using Jellyfesh.App.Shell;
using Jellyfesh.App.Theming;
using Jellyfesh.App.Views;
using Jellyfesh.Core;
using Jellyfesh.Drawing;
using Jellyfesh.Interop;
using Jellyfesh.Services;
using Jellyfesh.ViewModels;
using Microsoft.UI;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Animation;
using Microsoft.UI.Xaml.Media.Imaging;
using Microsoft.UI.Xaml.Navigation;
using Windows.UI.ViewManagement;
using WinRT.Interop;
using VirtualKey = Windows.System.VirtualKey;

namespace Jellyfesh.App;

/// <summary>
/// The main window: wires the view model to the window's platform parts (media controls, taskbar,
/// icon, device notifications, backdrop) and keeps the drawing-time views active only while they
/// can be seen, so a minimised or covered-by-Now-Playing view draws nothing (Still mode).
/// </summary>
public sealed partial class MainWindow : Window, IShortcutWindow
{
    /// <summary>The page of each place: the sidebar's, the phone tabs' (Library opens the library place last shown) and Settings.</summary>
    private static readonly Dictionary<string, Type> TopPages = new()
    {
        ["home"] = typeof(HomePage),
        ["foryou"] = typeof(ForYouPage),
        ["albums"] = typeof(AlbumsPage),
        ["artists"] = typeof(ArtistsPage),
        ["songs"] = typeof(SongsPage),
        ["playlists"] = typeof(PlaylistsPage),
        ["favorites"] = typeof(FavoritesPage),
        ["downloads"] = typeof(DownloadsPage),
        ["search"] = typeof(SearchPage),
        ["sources"] = typeof(SourcesPage),
        ["settings"] = typeof(SettingsPage),
    };

    /// <summary>Each place's name (a string key) and glyph (a resource of Styles/Controls.xaml).</summary>
    private static readonly Dictionary<string, (string Label, string Glyph)> PlaceLooks = new()
    {
        ["home"] = ("Place_Home", "IconHome"),
        ["foryou"] = ("Place_ForYou", "IconForYou"),
        ["albums"] = ("Place_Albums", "IconAlbum"),
        ["artists"] = ("Place_Artists", "IconArtist"),
        ["songs"] = ("Place_Songs", "IconNote"),
        ["playlists"] = ("Place_Playlists", "IconPlaylist"),
        ["favorites"] = ("Place_Favourites", "IconHeart"),
        ["downloads"] = ("Place_Downloads", "IconDownload"),
        ["search"] = ("Place_Search", "IconSearch"),
        ["sources"] = ("Place_Sources", "IconSources"),
        ["library"] = ("Place_Library", "IconLibrary"),
        ["settings"] = ("Place_Settings", "IconSettings"),
    };

    /// <summary>Detail pages select their section's place.</summary>
    private static readonly Dictionary<Type, string> Sections = new()
    {
        [typeof(AlbumPage)] = "albums",
        [typeof(ArtistPage)] = "artists",
        [typeof(PlaylistPage)] = "playlists",
        [typeof(SourceBrowsePage)] = "sources",
        [typeof(SourceDiscoverPage)] = "sources",
    };

    private readonly AppViewModel _vm;
    private readonly ShellPlatform _platform;
    private readonly GlassController _glass;
    private readonly RoundFrame _frame;
    private readonly UISettings _ui = new();
    private readonly AccessibilitySettings _accessibility = new();
    private readonly DispatcherQueueTimer _noticeTimer;
    private readonly DispatcherQueueTimer _listTimer; // the notice of a list that ended early goes by itself
    private readonly nint _hwnd;
    private WindowShell? _shell;
    private MediaTransport? _media;
    private AudioDeviceNotifications? _devices;
    private NetworkStateReporter? _network;
    private bool _visible = true;
    private bool _nowPlayingOpen;
    private bool _hadTrack; // when the player was last shown or hidden
    private long _nowPlayingMoved = long.MinValue / 2; // when it last opened or closed
    private readonly DispatcherQueueTimer _due; // what opens by itself
    private OpeningCover? _opening; // the opening animation while it plays
    private ShellLayout _layout = ShellLayout.Initial;
    private bool _layoutApplied;

    /// <summary>The top bar once Settings has asked for it (ADR-0050), and what in the title bar takes the pointer.</summary>
    private TopBar? _bar;
    private TitleRegions? _regions;

    /// <summary>The pages' fades at their top and bottom.</summary>
    private readonly EdgeFade? _pageEdges;

    /// <summary>The mini player's window while it stands in for this one, which is minimised meanwhile (ADR-0049 §4).</summary>
    private MiniPlayerWindow? _mini;
    private bool _compact;

    /// <summary>The person closed this window and the mini player stayed (Open When the Window Is Closed): closing it quits.</summary>
    private bool _closedToMini;
    private bool _themeApplied;
    private Notification? _shownNotice;
    private readonly HashSet<string> _failedParts = [];
    private DesktopLyricsWindow? _desktopLyrics;

    /// <summary>The sidebar's places, the phone tabs and the Library tab's switcher, by place (made from the look's order).</summary>
    private readonly Dictionary<string, SidebarItem> _places = [];
    private readonly Dictionary<string, SidebarItem> _tabs = [];
    private readonly Dictionary<string, SidebarItem> _libraryTabs = [];
    private readonly SidebarItem _settingsItem;

    /// <summary>The window has closed: the Windows parts started after the first frame are not started any more.</summary>
    private bool _closed;

    /// <summary>High contrast as last read: ColorValuesChanged follows it (AccessibilitySettings' own event is refused in a desktop app).</summary>
    private bool? _highContrast;

    /// <summary>The look's order the places were last built for.</summary>
    private string? _placesOrder;

    /// <summary>The interface face last applied, and the app icon last shown (each applied again only when it changes).</summary>
    private string? _appliedFace;
    private string? _appliedIcon;

    /// <summary>The place of the page shown, and the library place last shown (where the Library tab goes).</summary>
    private string? _section;
    private string _lastLibraryPlace = "albums";

    /// <summary>Desktop Lyrics while open (the More menu unlocks it).</summary>
    internal DesktopLyricsWindow? DesktopLyrics => _desktopLyrics;

    public MainWindow(ICoreClient core)
    {
        // The view model exists before the XAML, so the controls it creates can bind to it. Each step
        // is logged until the first frame is drawn (Startup.Step): a crash names its step.
        Startup.Step("the view model");
        var queue = DispatcherQueue.GetForCurrentThread();
        FullCollections.Start(queue);
        var l = new ResourceLocalizer();
        _platform = new ShellPlatform(this, l);
        IProStore? store = null;
#if JF_DISTRIBUTION_MICROSOFT_STORE
        // The Store build sells Pro through the Store and reports its licence to the core.
        store = Optional("the Microsoft Store", () => StorePurchases.Create(WindowNative.GetWindowHandle(this), core));
#endif
        _vm = new AppViewModel(
            core,
            new WinUiDispatcher(queue),
            l,
            _platform,
            PortDrawingTime.Instance,
            CoreClock.Calibrate(core.MonotonicNowNs),
            new DispatcherOneShotTimer(queue),
            store,
            AppHost.Website,
            AppHost.Device,
            automated: Startup.SmokeTest);
        AppHost.Set(_vm, _platform, this);

        // The core's first snapshot is read on the thread pool while the window is built (it took
        // about 200 ms of the UI thread at every start); _vm.Start below takes it.
        _vm.BeginStart();

        Startup.Step("loading MainWindow.xaml");
        InitializeComponent();
        Startup.Step("MainWindow.xaml is loaded");
        Artwork.Room = Pictures;
        PageCover.Layer = Flights;

        // Every place's page is kept once built (ADR-0045): the frame caches as many pages as there
        // are places, so going back to one never builds it again (eight evicted pages from the
        // ninth place on, and each was built anew).
        ContentFrame.CacheSize = TopPages.Count;

        // Open AI Lyrics Settings (the Lyrics pane): Settings › Extensions.
        _vm.AiLyrics.SettingsRequested += () =>
        {
            CloseNowPlaying();
            Navigate(typeof(SettingsPage), SettingsSection.Extensions);
        };

        // The Pro sheet, Enter Code and Sign In This Device, from any Pro action (docs/ui.md).
        _vm.Pro.SheetRequested += () => _ = ProDialogs.ShowSheetAsync(_platform, _vm.Pro, l);
        _vm.Pro.CodeEntryRequested += entry => _ = ProDialogs.ShowCodeEntryAsync(_platform, entry, l);
        _vm.Pro.SignInRequested += offer => _ = ProDialogs.ShowSignInAsync(_platform, _vm.Pro, offer, l);
        _vm.Pro.AccountSignInRequested += account => _ = ProDialogs.ShowAccountSignInAsync(_platform, _vm.Pro, account);
        _vm.Pro.AccountRequested += account => _ = Views.AccountDialog.ShowAsync(_platform, account, _vm.Pro);
        // The welcome guide (ADR-0042): once at launch, until it has been seen, and from Settings › About.
        _vm.Welcome.Requested += () => _ = WelcomeDialog.ShowAsync(_platform, _vm.Welcome, l);
        // The plugin guide (ADR-0048): once after it, and from Settings › Sources, Extensions and About.
        _vm.PluginGuide.Requested += () => _ = PluginGuideDialog.ShowAsync(_platform, _vm.PluginGuide);

        // What opens by itself, one after the other: asked when the window has loaded, when what was over
        // it has gone, and when the core has something new to offer.
        _due = queue.CreateTimer();
        _due.Interval = TimeSpan.FromMilliseconds(400);
        _due.Tick += OnDue;
        Root.Loaded += (_, _) => OpenWhatIsDue();
        _platform.Freed += OpenWhatIsDue;
        _vm.Pro.PropertyChanged += (_, _) => OpenWhatIsDue();

        // The keyboard's Back key. In code because WinUI's XAML parser has no name for it: its table
        // of VirtualKey values (EnumValueTable) stops at the original keys, so Key="GoBack" fails to load.
        var backKey = new KeyboardAccelerator { Key = VirtualKey.GoBack };
        backKey.Invoked += OnBackKey;
        Root.KeyboardAccelerators.Add(backKey);

        // The places: the sidebar's and the phone tabs' from the look, Settings always at the sidebar's foot.
        _settingsItem = MakePlace("settings", "JfSidebarItemStyle", "Places");
        Foot.Children.Add(_settingsItem);
        Startup.Step("the places");
        Optional("the places", BuildPlaces);

        // Shadows of the library (covers, groups, the player bar) fall on the field (ThemeShadow receivers).
        Optional("the library's shadows", () => Elevation.AddReceiver(Elevation.Library, Field));

        // Misty 1.2 glass: the sidebar is Mist (it carries text); Mist and Veil surfaces have the full
        // glass edge and one shadow each, drawn as an image behind them (Controls/GlassShadow): a
        // projected ThemeShadow on an in-app acrylic surface was the likeliest cause of the v0.0.10
        // start-up crash CI found.


        Title = "Jellyfesh";
        _frame = new RoundFrame(this) { Radius = WindowOutline.Radius(TokenValues.Number("Radius.2xl")) };
        _frame.Changed += ShowFrame;
        WindowButtons.Follow(_frame);
        Optional("the title bar", () =>
        {
            _frame.Use(own: !_accessibility.HighContrast);
            _regions = new TitleRegions(this, Root, _frame, () => AppTitleBar.Height, TitleParts, () => WindowButtons.Places(Root));
        });
        NowPlaying.TopInset = ShellLayout.TitleBar;
        _pageEdges = EdgeFade.TryCreate(PageEdges, Field);
        PageEdges.Loaded += (_, _) => FadePages();
        PageEdges.SizeChanged += (_, _) => FadePages();
        _hwnd = WindowNative.GetWindowHandle(this);
        Optional("placing the window", PlaceWindow);
        ContentFrame.NavigationFailed += OnNavigationFailed;
        ContentFrame.Navigating += OnNavigating;

        Startup.Step("the glass");
        _glass = new GlassController(queue);
        _noticeTimer = queue.CreateTimer();
        _noticeTimer.IsRepeating = false;
        _noticeTimer.Tick += (_, _) =>
        {
            _noticeTimer.Stop();
            DismissNotice();
        };
        Notice.ButtonPressed += (_, _) => DismissNotice();
        GatheringNotice.ButtonPressed += (_, _) => (_vm.Gathering.IsLoading ? _vm.Gathering.CancelCommand : _vm.Gathering.CloseCommand).Execute(null);
        GatheringNotice.RestPressed += (_, _) => _vm.Gathering.LoadRestCommand.Execute(null);
        _listTimer = queue.CreateTimer();
        _listTimer.Interval = TimeSpan.FromSeconds(10);
        _listTimer.Tick += (_, _) =>
        {
            if (!GatheringNotice.IsHeld)
            {
                _vm.Gathering.CloseCommand.Execute(null);
            }
        };

        _vm.ThemeChanged += ApplyTheme;
        _vm.PropertyChanged += OnAppPropertyChanged;
        _vm.Player.PropertyChanged += OnPlayerPropertyChanged;
        _vm.Notifications.Items.CollectionChanged += OnNotificationsChanged;
        _vm.Gathering.PropertyChanged += (_, _) => ShowGathering();
        NowPlaying.CloseRequested += (_, _) => CloseNowPlaying();
        NowPlaying.CompactRequested += (_, _) => EnterCompact();
        NowPlaying.ViewsChanged += (_, _) => UpdateActivity();
        Mini.OpenRequested += (_, _) => OpenNowPlaying();
        Bar.OpenRequested += (_, panel) => OpenNowPlaying(panel);
        Bar.MiniPlayerRequested += (_, _) => EnterCompact();

        _ui.ColorValuesChanged += (_, _) => queue.TryEnqueue(ReadSystemPreferences);
        // May be refused in a desktop app (logged): ColorValuesChanged above still follows high
        // contrast, whose colours change with it (and reads the animation setting too). High
        // contrast's own event is not asked for: AccessibilitySettings refuses it in a desktop app
        // (Element not found), an exception at every start.
        TryHook("live changes of the animation setting", () => _ui.AnimationsEnabledChanged += (_, _) => queue.TryEnqueue(ReadSystemPreferences));
        VisibilityChanged += OnVisibilityChanged;
        Activated += (_, args) =>
        {
            var active = args.WindowActivationState != WindowActivationState.Deactivated;
            WindowButtons.ShowActive(active);
            if (!active)
            {
                _vm.Services.Recorder.Stop(); // a row that listened for a key
            }
        };
        AppWindow.Closing += OnClosing;
        Closed += OnClosed;
        Root.AddHandler(UIElement.PointerPressedEvent, new PointerEventHandler(OnRootPointerPressed), handledEventsToo: true);
        Presses.Follow(Root);

        Startup.Step("the core's first state");
        var firstState = System.Diagnostics.Stopwatch.GetTimestamp();
        _vm.Start();
        Timing.Took("the core's first state (its snapshot, applied to every view model)", firstState);
        AppLog.Write(string.Create(System.Globalization.CultureInfo.InvariantCulture,
            $"timing: reading the core's snapshot: {_vm.Services.Hub.SnapshotTook.TotalMilliseconds:F0} ms on the thread pool while the window was built, of which the window waited {_vm.Services.Hub.SnapshotWaited.TotalMilliseconds:F0} ms"));
        Startup.Step("the system's colours and animation setting");
        Optional("the system's colours and animation setting", ReadSystemPreferences);
        Startup.Step("the glass and the theme");
        _glass.Refresh();
        Startup.Step("the Windows parts");

        // The Windows parts: each that fails is logged and left out, and the window opens without it.
        // The window's procedure and icon before it shows (the taskbar's buttons come with its first
        // TaskbarButtonCreated); the media controls, the audio devices and the network state once the
        // first frame is drawn, which they do not change (they took 50 to 150 ms of every start).
        _shell = Optional("the taskbar buttons and the window icon", () => new WindowShell(_hwnd, _vm.Player, l));
        Optional("the window icon", () => _shell?.SetIcon(_vm.AppIcon));
        _vm.Services.Send(new CoreCommand.RefreshDevices());

        if (Startup.Options.Restarted is null)
        {
            Startup.Step("opening Home");
            SelectSection("home");
        }
        else
        {
            // Restart Now: back to the row it was pressed in.
            Startup.Step("opening Settings");
            SelectSection("settings");
            (ContentFrame.Content as SettingsPage)?.ShowLanguage();
        }

        Startup.Step("the layout");
        UpdateActivity();

        // The first layout and the first frame come after the window shows: logged too, so a
        // failure there names them.
        void OnFirstLayout(object? sender, object e)
        {
            Root.LayoutUpdated -= OnFirstLayout;
            Startup.Step("the first layout is done");
        }

        void OnFirstFrame(object? sender, object e)
        {
            CompositionTarget.Rendering -= OnFirstFrame;
            Startup.MarkFirstFrame();
            Optional("the window's shadow", _frame.ShowShadow);
            queue.TryEnqueue(DispatcherQueuePriority.Low, StartWindowsParts);
        }

        Root.Loaded += (_, _) => Startup.Step("the window's content is loaded");
        Root.Loaded += (_, _) =>
        {
            // WinUI finds something for the first focus only in a window whose title bar is its own.
            if (FocusManager.GetFocusedElement(Root.XamlRoot) is null)
            {
                (ContentFrame.Content as JfPage)?.TakeFocus();
            }
        };
        Root.Loaded += (_, _) => Root.XamlRoot.Changed += (_, _) =>
        {
            // Another display, another scale.
            LimitSize();
            LayOutPlaces();
            ApplyTitleBar();
        };
        Root.LayoutUpdated += OnFirstLayout;
        CompositionTarget.Rendering += OnFirstFrame;

        // A cold start: the icon draws itself while the pages come in under it (a smoke test plays it as a
        // step). The core's settings are here already, so no copy of them is kept for this.
        if (!Startup.SmokeTest && Startup.Options.Restarted is null && _vm.Settings.OpeningAnimation && _vm.Moving != Moving.Nothing)
        {
            PlayOpening();
        }

        Startup.Step("the main window is built");
    }

    public AppViewModel ViewModel => _vm;

    /// <summary>The ground every page stands on, into which a page's own edges fade (Controls/EdgeFade).</summary>
    internal UIElement Ground => Field;

    /// <summary>The Windows parts the first frame does not need: the media controls, audio device and network notifications.</summary>
    private void StartWindowsParts()
    {
        if (_closed)
        {
            return;
        }

        var queue = DispatcherQueue;
        _media ??= Optional("the system media controls", () => new MediaTransport(_hwnd, _vm.Player, _vm.Services, queue));
        _devices ??= Optional("the audio device notifications", () => new AudioDeviceNotifications(queue, c => _vm.Services.Send(c)));
        _network ??= Optional("the network state", () => new NetworkStateReporter(queue, c => _vm.Services.Send(c)));
    }

    /// <summary>
    /// Restart Now (Settings › Appearance › Language): the window closes as ever, which saves the session, and Main then
    /// opens Jellyfesh again with its window here.
    /// </summary>
    internal void Restart()
    {
        Startup.RestartWith = new StartupOptions(Startup.SmokeTest, Place());
        Close();
    }

    /// <summary>After Restart Now the window fills its screen again, if it did.</summary>
    internal void FillScreenAgain()
    {
        if (Startup.Options.Restarted is { Maximised: true })
        {
            Win32.ShowWindow(_hwnd, Win32.SW_MAXIMIZE);
        }
    }

    /// <summary>Where the window is, or goes back to from the whole screen.</summary>
    private WindowPlace Place()
    {
        var placement = new Win32.Placement { Length = System.Runtime.InteropServices.Marshal.SizeOf<Win32.Placement>() };
        if (Win32.IsZoomed(_hwnd) && Win32.GetWindowPlacement(_hwnd, ref placement))
        {
            var (bounds, work) = (Displays.Of(AppWindow.Id).Bounds, Displays.Of(AppWindow.Id).Work);
            var normal = placement.Normal;
            return new(normal.Left + work.X - bounds.X, normal.Top + work.Y - bounds.Y, normal.Right - normal.Left, normal.Bottom - normal.Top, Maximised: true);
        }

        var (at, size) = (AppWindow.Position, AppWindow.Size);
        return new(at.X, at.Y, size.Width, size.Height);
    }

    /// <summary>Shows the window after another start was redirected here (single instance).</summary>
    public void BringToFront()
    {
        ExitCompact();
        if (Win32.IsIconic(_hwnd))
        {
            Win32.ShowWindow(_hwnd, Win32.SW_RESTORE);
        }

        AppWindow.Show();
        Activate();
        Win32.SetForegroundWindow(_hwnd);
    }

    /// <summary>The system keeps glass solid (transparency effects off, battery saver, high contrast): Settings says menus stay solid.</summary>
    public bool SystemSolidGlass => _glass.IsSystemSolid;

    /// <summary>Opens a page in the content frame (detail pages pass what to show).</summary>
    public void Navigate(Type page, object? parameter = null)
    {
        var focused = _nowPlayingOpen || FocusGoesWithPage();
        if (_nowPlayingOpen)
        {
            CloseNowPlaying();
        }

        if (ContentFrame.CurrentSourcePageType == page && parameter is null)
        {
            return;
        }

        // The card or row in use on the page left, for the focus to go back to it (PRI-06).
        ReturnTarget? opener = null;
        Optional("noting the card that opens the page", () => { opener = RememberReturn(parameter); });
        var depth = ContentFrame.BackStack.Count;

        // The pages move as ComesAs says (ADR-0056), not with the system's transitions; a card's cover grows into the page's own.
        _flies = Sections.ContainsKey(page) && opener is not null && ContentFrame.Content is FrameworkElement left
            && CardOf(left, opener) is { } card && PageCover.Leave(PageCover.Of(card));
        ContentFrame.Navigate(page, parameter, new SuppressNavigationTransitionInfo());
        if (focused)
        {
            FocusShownPage();
        }

        if (ContentFrame.BackStack.Count == depth + 1)
        {
            _returns.RemoveRange(Math.Min(depth, _returns.Count), _returns.Count - Math.Min(depth, _returns.Count));
            while (_returns.Count < depth)
            {
                _returns.Add(null);
            }

            _returns.Add(opener);
        }
    }

    // ---- the focus goes with the page ----

    /// <summary>
    /// Whether the focus goes with the page shown: it is on it, on a menu that closes, or nowhere yet. Windows
    /// would then give it to the window's first button, Back, which Space presses. A place in the sidebar, a
    /// dialog and the top bar's field keep theirs.
    /// </summary>
    private bool FocusGoesWithPage() =>
        Root.XamlRoot is not { } root
        || FocusManager.GetFocusedElement(root) is not DependencyObject focused
        || focused is MenuFlyoutItemBase
        || ContentFrame.Content is JfPage page && page.Holds(focused);

    /// <summary>The page that opened takes the focus once it is there, unless a control on it has: Search's field, or the card gone back to.</summary>
    private void FocusShownPage()
    {
        if (ContentFrame.Content is not JfPage page)
        {
            return;
        }

        page.Loaded += OnLoaded;

        void OnLoaded(object sender, RoutedEventArgs e)
        {
            page.Loaded -= OnLoaded;
            if (ReferenceEquals(ContentFrame.Content, page) && !page.Holds(FocusManager.GetFocusedElement(page.XamlRoot) as DependencyObject))
            {
                page.TakeFocus();
            }
        }
    }

    // ---- back to a gallery (Misty 1.2 PRI-06; docs/ui.md v0.0.10) ----

    /// <summary>For each page of the back stack (by depth), the card or row on it that opened the page above it.</summary>
    private readonly List<ReturnTarget?> _returns = [];

    /// <summary>
    /// Notes, on the page shown now, the card or row in use (the list item holding the focus), else the
    /// card the page being opened belongs to (<paramref name="parameter"/>), and the card after it.
    /// </summary>
    private ReturnTarget? RememberReturn(object? parameter)
    {
        if (ContentFrame.Content is not FrameworkElement page)
        {
            return null;
        }

        var cards = Cards(page);
        var opener = -1;
        if (page.XamlRoot is { } root && FocusManager.GetFocusedElement(root) is DependencyObject focused && Lists.RowOf(focused) is { } row
            && Lists.PlaceOf(row) is var (list, item))
        {
            opener = cards.FindIndex(c => ReferenceEquals(c.List, list) && ReferenceEquals(c.Item, item));
        }

        return ReturnTarget.Remember(cards.ConvertAll(c => c.Key), opener, ReturnKeys.Of(parameter));
    }

    /// <summary>
    /// Back on a page: focuses the card or row that opened the page just closed, else the one after
    /// it, with the focus ring, and brings it into view. Its rows may come a moment after the page.
    /// </summary>
    private async void Refocus(ReturnTarget target)
    {
        try
        {
            var page = ContentFrame.Content;
            var started = Environment.TickCount64;
            while (ReferenceEquals(ContentFrame.Content, page) && page is FrameworkElement shown)
            {
                var cards = Cards(shown);
                var at = target.Find(cards.ConvertAll(c => c.Key));
                if (at >= 0)
                {
                    Lists.BringIntoView(cards[at].List, cards[at].Item)?.Focus(FocusState.Keyboard);
                    return;
                }

                if (Environment.TickCount64 - started > ReturnTarget.Patience.TotalMilliseconds)
                {
                    return;
                }

                await Task.Delay(50);
            }
        }
        catch (Exception e)
        {
            // async void: an exception would end the app.
            AppLog.Write("putting the focus back on the card failed", e);
        }
    }

    /// <summary>A page's cards and rows in order, list by list, each with its key (ReturnKeys).</summary>
    private static List<(FrameworkElement List, object Item, string? Key)> Cards(FrameworkElement page)
    {
        var cards = new List<(FrameworkElement List, object Item, string? Key)>();
        var pending = new Stack<DependencyObject>();
        pending.Push(page);
        var lists = new List<FrameworkElement>();
        var rows = new HashSet<DependencyObject>();
        while (pending.Count > 0)
        {
            var node = pending.Pop();
            if (rows.Contains(node))
            {
                continue; // a list's own rows are read from its items; what stands under them may have lists of its own
            }

            if (node is ListViewBase list)
            {
                lists.Add(list);
                if (list.ItemsPanelRoot is { } panel)
                {
                    rows.Add(panel);
                }
            }
            else if (node is Controls.RowList listed)
            {
                lists.Add(listed);
                continue;
            }

            for (var i = VisualTreeHelper.GetChildrenCount(node) - 1; i >= 0; i--)
            {
                pending.Push(VisualTreeHelper.GetChild(node, i));
            }
        }

        foreach (var list in lists)
        {
            foreach (var item in Lists.ItemsIn(list))
            {
                cards.Add((list, item, ReturnKeys.Of(item)));
            }
        }

        return cards;
    }

    /// <summary>The Search key: the top bar's field while it has one, else the search page with its box focused.</summary>
    public void ShowSearch()
    {
        ExitCompact();
        if (_bar is { HasField: true } bar && _layout.Places == ShellPlaces.TopBar)
        {
            CloseNowPlaying();
            bar.FocusField();
            return;
        }

        SelectSection("search");
        if (ContentFrame.Content is SearchPage search)
        {
            search.FocusBox();
        }
    }

    /// <summary>Opens what is due by itself (ViewModels/ByItself), a moment later: the window has shown itself then, and the dialog before has faded away.</summary>
    private void OpenWhatIsDue()
    {
        if (_vm.ByItself.Next != OwnDialog.None)
        {
            _due.Start();
        }
    }

    private void OnDue(DispatcherQueueTimer sender, object args)
    {
        if (_opening is not null || Environment.TickCount64 - _nowPlayingMoved < 1000)
        {
            return; // the opening animation plays, or Now Playing is on its way: again in a moment
        }

        _due.Stop();
        if (_visible && !_compact && !_platform.IsBusy)
        {
            _vm.ByItself.Open();
        }
    }

    /// <summary>
    /// Puts the opening animation over everything (ADR-0047), with the chosen App Icon: at a cold start, and
    /// when Settings turned it on. The app loads and answers under it.
    /// </summary>
    internal void PlayOpening() => PlayOpening(_vm.Settings.AppIcon, still: _vm.ReduceMotion);

    internal void PlayOpening(string icon, bool still)
    {
        if (_opening is not null || _compact)
        {
            return;
        }

        Optional("the opening animation", () =>
        {
            var cover = new OpeningCover(icon, still);
            Canvas.SetZIndex(cover, 10);
            cover.Ended += () =>
            {
                Root.Children.Remove(cover);
                _opening = null;
            };
            _opening = cover;
            Root.Children.Add(cover);
        });
    }

    /// <summary>Settings (Ctrl+,): the page in the main window (ADR-0023).</summary>
    public void ShowSettings()
    {
        ExitCompact();
        SelectSection("settings");
    }

    public void OpenNowPlaying(NowPlayingPanel panel = NowPlayingPanel.Default)
    {
        ExitCompact();
        if (!_vm.Player.HasTrack)
        {
            return;
        }

        FullCollections.Soon();
        if (_nowPlayingOpen)
        {
            NowPlaying.ShowPanel(panel);
            return;
        }

        _nowPlayingOpen = true;
        _nowPlayingMoved = Environment.TickCount64;
        // The artwork grows out of the player's (with Lively).
        PlayerCover.Leave(PlayerArt);
        NowPlaying.Open(animate: true, panel);
        UpdateActivity();
        ShowRefresh();
        ShowBack();
    }

    /// <summary>
    /// The mini player (ADR-0026 §4, ADR-0049): a small window of its own (Shell/MiniPlayerWindow) in this
    /// one's place, which goes to the taskbar until the person asks for it again (Open Jellyfesh, the
    /// cover, Close Mini Player, Ctrl+M, or this window's button in the taskbar). Open When the Window Is
    /// Closed brings it here when the window is closed while music plays (<see cref="OnClosing"/>).
    /// </summary>
    /// <param name="evenWithoutTrack">The smoke test opens it with nothing playing.</param>
    /// <param name="withKeyboard">It was opened with a key: the keyboard goes on in it.</param>
    public void EnterCompact(bool evenWithoutTrack = false, bool withKeyboard = false)
    {
        if (_compact || (!_vm.Player.HasTrack && !evenWithoutTrack))
        {
            return;
        }

        _mini = Optional("the mini player", () =>
        {
            var mini = new MiniPlayerWindow(_vm, _vm.Services.Device);
            mini.OpenRequested += ExitCompact;
            mini.CloseRequested += CloseMini;
            mini.Closed += (_, _) =>
            {
                if (ReferenceEquals(_mini, mini))
                {
                    ExitCompact(); // closed by Windows (Alt+F4)
                }
            };
            return mini;
        });
        if (_mini is null)
        {
            return;
        }

        _compact = true;
        if (_nowPlayingOpen)
        {
            _nowPlayingOpen = false;
            NowPlaying.Close(animate: false);
            ShowRefresh();
            ShowBack();
        }

        DismissNotice();
        UpdateActivity();
        _mini.Open(withKeyboard);
        (AppWindow.Presenter as OverlappedPresenter)?.Minimize();
    }

    /// <summary>The app's window again, as it was; the mini player closes.</summary>
    public void ExitCompact()
    {
        if (!_compact)
        {
            return;
        }

        _compact = false;
        _closedToMini = false;
        var mini = _mini;
        _mini = null;
        if (AppWindow.Presenter is OverlappedPresenter { State: OverlappedPresenterState.Minimized } presenter)
        {
            presenter.Restore(activateWindow: true);
        }

        Optional("closing the mini player", () => mini?.Close());
        UpdateActivity();
    }

    /// <summary>Close Mini Player: the app's window again, or, where the person had closed that, the end.</summary>
    private void CloseMini()
    {
        if (_closedToMini)
        {
            Close();
        }
        else
        {
            ExitCompact();
        }
    }

    /// <summary>
    /// Open When the Window Is Closed (ADR-0026 §4): closing the full window while music plays
    /// leaves the mini player instead. Closing the mini player, or the window while nothing plays,
    /// quits as before.
    /// </summary>
    private void OnClosing(AppWindow sender, AppWindowClosingEventArgs args)
    {
        if (_vm.Services.Recorder.IsListening && Keys.IsDown(VirtualKey.Menu))
        {
            args.Cancel = true; // Alt+F4 pressed for a row that listens: the row says that Windows uses it
            return;
        }

        if (!_compact && _vm.Player.IsPlaying && _vm.MiniPlayer.OpenWhenWindowClosed)
        {
            args.Cancel = true;
            EnterCompact();
            _closedToMini = _compact;
        }
    }

    /// <summary>The cover in the player: the bar's, or the capsule's.</summary>
    private FrameworkElement PlayerArt => ShowsBar ? Bar.ArtElement : Mini.ArtElement;

    public void CloseNowPlaying()
    {
        if (!_nowPlayingOpen)
        {
            return;
        }

        _nowPlayingOpen = false;
        _nowPlayingMoved = Environment.TickCount64;

        // The artwork goes back into the player.
        var flies = NowPlaying.SendArtworkBack();
        NowPlaying.Close(animate: true);
        UpdateActivity();
        if (flies)
        {
            Dock.UpdateLayout(); // the player shows again
            if (!PlayerCover.Arrive(PlayerArt))
            {
                PlayerCover.Forget();
            }
        }

        ShowRefresh();
        ShowBack();
        if (ShowsBar)
        {
            Bar.Focus(FocusState.Programmatic);
        }
        else
        {
            Mini.Focus(FocusState.Programmatic);
        }
    }

    /// <summary>The window's width picks the layout: the sidebar or the phone tabs, the player bar or the capsule.</summary>
    private void OnRootSizeChanged(object sender, SizeChangedEventArgs e)
    {
        FullCollections.Soon();
        if (LayoutFor(e.NewSize.Width) != _layout)
        {
            UpdateActivity();
        }
        else
        {
            ApplyTitleBar(); // the room between its ends
        }
    }

    /// <summary>A first size of about 1280 × 860 epx, kept inside the screen, centred.</summary>
    private void PlaceWindow()
    {
        if (Startup.Options.Restarted is { IsSome: true } was
            && DisplayArea.GetFromRect(new(was.X, was.Y, was.Width, was.Height), DisplayAreaFallback.None) is not null)
        {
            // Twice: on a screen with another scale Windows gives the window that screen's size for it.
            var place = new Windows.Graphics.RectInt32(was.X, was.Y, was.Width, was.Height);
            AppWindow.MoveAndResize(place);
            AppWindow.MoveAndResize(place);
            LimitSize();
            return;
        }

        var scale = Math.Max(1.0, Win32.GetDpiForWindow(_hwnd) / 96.0);
        var area = DisplayArea.GetFromWindowId(AppWindow.Id, DisplayAreaFallback.Primary).WorkArea;
        var width = (int)Math.Min(1280 * scale, area.Width * 0.92);
        var height = (int)Math.Min(860 * scale, area.Height * 0.92);
        AppWindow.MoveAndResize(new Windows.Graphics.RectInt32(
            area.X + ((area.Width - width) / 2), area.Y + ((area.Height - height) / 2), width, height));
        LimitSize();
    }

    /// <summary>No smaller than the phone layout and Now Playing need (ShellLayout), in the display's pixels.</summary>
    private void LimitSize()
    {
        if (AppWindow.Presenter is OverlappedPresenter presenter)
        {
            var scale = Math.Max(1.0, Win32.GetDpiForWindow(_hwnd) / 96.0);
            presenter.PreferredMinimumWidth = (int)(ShellLayout.LeastWidth * scale);
            presenter.PreferredMinimumHeight = (int)(ShellLayout.LeastHeight * scale);
        }
    }

    /// <summary>
    /// Subscribes to a system notification the window can do without: one Windows refuses (an older
    /// version, ADR-0007's minimum is 1809, or a notification a desktop app may not have) is logged
    /// with its HRESULT, and only live updates are lost.
    /// </summary>
    private static void TryHook(string what, Action hook)
    {
        try
        {
            hook();
        }
        catch (Exception e)
        {
            AppLog.Write($"{what}: not available on this PC", e);
        }
    }

    /// <summary>
    /// Runs a part of the window that it can do without (the title bar, icons, media controls, …):
    /// one that fails on this PC is logged, once per part, and the window goes on without it.
    /// </summary>
    private void Optional(string what, Action action)
    {
        try
        {
            action();
        }
        catch (Exception e)
        {
            if (_failedParts.Add(what))
            {
                AppLog.Write($"{what}: not available on this PC", e);
            }
        }
    }

    private T? Optional<T>(string what, Func<T> create)
        where T : class
    {
        T? made = null;
        // A statement lambda, so this calls Optional(string, Action): the expression
        // lambda `() => made = create()` is a Func<T> and called this method again,
        // forever (the stack overflow CI's smoke test found).
        Optional(what, () => { made = create(); });
        return made;
    }

    private void OnNavigationFailed(object sender, NavigationFailedEventArgs e)
    {
        AppLog.Write($"opening {e.SourcePageType?.Name ?? "a page"} failed", e.Exception);
        if (Startup.SmokeTest)
        {
            e.Handled = true;
            Startup.Fail(e.Exception, xamlWorks: true);
        }
    }

    // ---- the smoke test (Jellyfesh.exe --smoke-test, Shell/SmokeTest.cs) ----

    /// <summary>Every place, in the sidebar's order, then Settings: what the smoke test opens.</summary>
    internal static IReadOnlyList<string> SmokeSections { get; } = [.. TopPages.Keys];

    /// <summary>The places the smoke test opens again in the phone layout (the tabs and the Library switcher).</summary>
    internal static IReadOnlyList<string> SmokePhoneSections { get; } = ["home", "albums", "search", "settings"];

    internal nint Handle => _hwnd;

    /// <summary>The window's content, whose first frames the smoke test waits for.</summary>
    internal FrameworkElement ContentRoot => Root;

    /// <summary>The smoke test opens the welcome guide as About's Welcome Guide… does.</summary>
    internal void ShowWelcomeGuide() => _vm.Welcome.Show();

    /// <summary>The player bar, or the capsule.</summary>
    internal FrameworkElement BarForSmokeTest => ShowsBar ? Bar : Mini;

    /// <summary>As the title bar's Back.</summary>
    internal void BackForSmokeTest() => GoBack();

    /// <summary>The page shown (the smoke test waits for its content).</summary>
    internal FrameworkElement? ShownPage => ContentFrame.Content as FrameworkElement;

    /// <summary>Now Playing, whose drawing the smoke test times.</summary>
    internal FrameworkElement NowPlayingElement => NowPlaying;

    /// <summary>Opens a place as the sidebar would, and returns the page that now shows.</summary>
    internal FrameworkElement? ShowSection(string tag)
    {
        SelectSection(tag);
        return ContentFrame.Content as FrameworkElement;
    }

    /// <summary>The smoke test's phone layout: the window this many effective pixels wide.</summary>
    internal void ResizeForSmokeTest(double width, double height)
    {
        var scale = Math.Max(1.0, Win32.GetDpiForWindow(_hwnd) / 96.0);
        var (w, h) = ((int)(width * scale), (int)(height * scale));

        // At the top of the screen, clear of the taskbar, which would cover its lower edge in the pictures.
        var area = Displays.Of(AppWindow.Id).Work;
        var x = Math.Clamp(AppWindow.Position.X, area.X, Math.Max(area.X, area.X + area.Width - w));
        AppWindow.MoveAndResize(new Windows.Graphics.RectInt32(x, area.Y, w, h));
    }

    /// <summary>The smoke test's change of size: a little narrower and back, each laid out and drawn.</summary>
    internal async Task NudgeForSmokeTestAsync()
    {
        var size = AppWindow.Size;
        AppWindow.Resize(new Windows.Graphics.SizeInt32(size.Width - 32, size.Height - 16));
        await SmokeTest.FramesAsync(2);
        AppWindow.Resize(size);
        await SmokeTest.FramesAsync(2);
    }

    /// <summary>The window's frame, its buttons and its regions, for the smoke test.</summary>
    internal RoundFrame Frame => _frame;

    /// <summary>Whether the pages fade out at their edges, for the smoke test to see what that costs.</summary>
    internal bool FadesForSmokeTest
    {
        set => PageEdges.Visibility = Bind.Visible(value);
    }

    internal CaptionButtons ButtonsForSmokeTest => WindowButtons;

    internal int RegionsPutBack => _regions?.PutBack ?? 0;

    /// <summary>The top bar while it stands in the title bar's place, and the place shown, for the smoke test.</summary>
    internal TopBar? ShownTopBar => BarShows ? _bar : null;

    internal string? Section => _section;

    internal MiniPlayerWindow? MiniPlayerShown => _mini;

    internal bool OpeningPlays => _opening is not null;

    internal bool IsShownForSmokeTest => _visible;

    /// <summary>Whether the window shows the phone layout (the smoke test checks it got there).</summary>
    internal bool UsesPhoneLayout => _layout.Phone;

    // ---- what draws while it can be seen (Still mode) ----

    /// <summary>The player bar rather than the capsule: windows 900 epx and wider with the look's Bar style (ADR-0020).</summary>
    private bool ShowsBar => _layout.Bar;

    /// <summary>
    /// The seek bar and lyrics draw only while Now Playing is open, the mini player's ring only while
    /// it shows, and nothing while the window is minimised or hidden; the ticker then sleeps.
    /// </summary>
    private void UpdateActivity()
    {
        var player = _vm.Player;
        ApplyLayout();
        var floating = player.HasTrack && !_nowPlayingOpen && !_compact;
        var mini = floating && !ShowsBar;
        var bar = floating && ShowsBar;
        ShowPlayer(Mini, mini);
        ShowPlayer(Bar, bar);
        _hadTrack = player.HasTrack;
        player.Progress.IsActive = _visible && _nowPlayingOpen && !_compact;
        player.BarProgress.IsActive = _visible && bar;
        player.MiniProgress.IsActive = _compact || (_visible && mini);
        if (!_compact)
        {
            Mini.UpdateSteps(); // the mini player's window has its own
        }

        _vm.Lyrics.IsActive = _visible && _nowPlayingOpen && !_compact && NowPlaying.ShowsLyrics;
        NowPlaying.FluidActive = _visible && _nowPlayingOpen && !_compact;
        _vm.Services.Ticker.Invalidate();
    }

    /// <summary>
    /// The player bar or the capsule: with the first song it rises from below the window's edge, and with the end of the queue it goes
    /// back there; under Now Playing, or where the other one takes its place, it only fades (ADR-0056).
    /// </summary>
    private void ShowPlayer(FrameworkElement player, bool shown)
    {
        if (shown == (player.Visibility == Visibility.Visible))
        {
            return;
        }

        var height = Dock.ActualHeight + Dock.Margin.Bottom;
        if (shown)
        {
            var first = !_hadTrack && Startup.FirstFrameDrawn;
            Motion.Swap(goes: null, default, player, first ? Movement.PlayerComes(_vm.Moving, height > 40 ? height : 96) : Passage.AtOnce);
        }
        else
        {
            Motion.Swap(player, _vm.Player.HasTrack ? Movement.Leaves(_vm.Moving) : Movement.PlayerLeaves(_vm.Moving, height), comes: null, default);
        }

        player.Visibility = Bind.Visible(shown);
    }

    private void OnVisibilityChanged(object sender, WindowVisibilityChangedEventArgs args)
    {
        if (args.Visible && !_visible && _compact)
        {
            ExitCompact(); // its button in the taskbar
        }

        _visible = args.Visible;
        UpdateActivity();
        if (_visible)
        {
            OpenWhatIsDue();
        }
    }

    private void OnPlayerPropertyChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName == nameof(PlayerViewModel.HasTrack))
        {
            if (!_vm.Player.HasTrack)
            {
                CloseNowPlaying();
                ExitCompact();
            }

            UpdateActivity();
        }
    }

    private void OnAppPropertyChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName is nameof(AppViewModel.IsScanning) or nameof(AppViewModel.ScanText))
        {
            ShowScan();
            LayOutPlaces();
        }
        else if (e.PropertyName == nameof(AppViewModel.Settings))
        {
            SyncDesktopLyrics();
            if (LayoutFor(Root.ActualWidth) != _layout)
            {
                UpdateActivity(); // Settings › Appearance › Layout › Navigation
            }

        }
        else if (e.PropertyName == nameof(AppViewModel.Look))
        {
            Optional("the look", ApplyLook);
        }
    }

    /// <summary>
    /// The Look slice, live (ADR-0020 §2): the sidebar's places in its order (a separator before
    /// Search and Sources), the phone tabs and the Library switcher in the same order, the platform's
    /// face for its typeface (or the family Customize's Typeface names, with the typeface's faces
    /// after it where it is missing; ADR-0039), the corners, the text size and the density of everything
    /// (Theming/LookResources), the window's own corners with them, the aurora's strength, the glass (the
    /// Transparency setting times the look's glass, in the glass style's recipe) and Desktop Lyrics' highlight.
    /// The lyrics, the lyrics bar, Now Playing's layout and backdrop and the bottom player's style
    /// follow it in their views.
    /// </summary>
    private void ApplyLook()
    {
        Startup.Step("the look");
        var look = _vm.Look;
        var rebuilt = _placesOrder;
        BuildPlaces();
        rebuilt = ReferenceEquals(rebuilt, _placesOrder) ? null : _placesOrder;
        var measured = LookResources.Set(look);
        var family = LookRules.FontFamily(look);
        if (family != _appliedFace || rebuilt is not null || measured)
        {
            // A new FontFamily lays out every text below it again: only when the face, the measures or the places changed.
            _appliedFace = family;
            var face = new Microsoft.UI.Xaml.Media.FontFamily(family);
            ContentFrame.FontFamily = face;
            OpenFilesButton.FontFamily = face;
            foreach (var item in _places.Values.Concat(_tabs.Values).Concat(_libraryTabs.Values).Append(_settingsItem))
            {
                item.FontFamily = face;
            }

            NowPlaying.FontFamily = face;
            Bar.FontFamily = face;
            Mini.FontFamily = face;

            // Text without a size of its own.
            ContentFrame.FontSize = NowPlaying.FontSize = Bar.FontSize = Mini.FontSize = LookResources.Type(14);
            _bar?.NamesChanged(face);
        }

        if (measured)
        {
            LookResources.Refresh(Root);
        }

        _frame.Radius = WindowOutline.Radius(PanelCorner);
        Glows.Opacity = LookRules.AuroraOpacity(look);
        UpdateActivity(); // the mini-player style: the bar, a compact bar or the floating capsule
        ThemeBrushes.SetTransparency(LookRules.GlassTransparency(look, _vm.Settings.Transparency));
        ThemeBrushes.SetGlassStyle(look.Recipe);
        if (_desktopLyrics is { } desktop)
        {
            DressDesktopLyrics(desktop);
        }
    }

    /// <summary>Desktop Lyrics in this look: the colour of its words, its lines' size and its corners.</summary>
    private void DressDesktopLyrics(DesktopLyricsWindow desktop)
    {
        desktop.Highlight = LyricsLook.BarHighlight(_vm.Look);
        desktop.TextSize = _vm.Look.TextSize;
        desktop.Corner = PanelCorner;
    }

    /// <summary>The panels' corner radius in this look (r-2xl; Customize's Corners changes it).</summary>
    private double PanelCorner => TokenValues.Number("Radius.2xl") * _vm.Look.Corners;

    /// <summary>Desktop Lyrics follows its setting: opened when on, closed when off; its close button turns it off.</summary>
    private void SyncDesktopLyrics()
    {
        var wanted = _vm.Settings.DesktopLyrics;
        if (wanted && _desktopLyrics is null)
        {
            _desktopLyrics = Optional("Desktop Lyrics", () =>
            {
                var window = new DesktopLyricsWindow(_vm.LyricsBar, _vm.Services.L, () =>
                    _vm.Services.Send(new CoreCommand.SetSettings(_vm.Services.Hub.State.Settings with { DesktopLyrics = false })));
                window.Closed += (_, _) => _desktopLyrics = null;
                DressDesktopLyrics(window);
                window.Theme = Root.RequestedTheme;
                Motion.Opens((FrameworkElement)window.Content);
                window.Activate();
                return window;
            });
        }
        else if (!wanted && _desktopLyrics is { } open)
        {
            _desktopLyrics = null;
            Optional("closing Desktop Lyrics", open.Close);
        }
    }

    // ---- appearance ----

    private void ReadSystemPreferences()
    {
        // A dark system background means the dark app mode.
        var background = _ui.GetColorValue(UIColorType.Background);
        var dark = (background.R + background.G + background.B) / 3 < 128;
        _vm.SetSystemPreferences(dark, !_ui.AnimationsEnabled);

        // High contrast turned on or off: its colours, the solid glass and the material.
        var highContrast = _accessibility.HighContrast;
        if (_highContrast is { } before && before != highContrast)
        {
            ApplyTheme();
        }

        _highContrast = highContrast;
    }

    /// <summary>Light or dark, the theme colours (crossfaded unless motion is reduced), the material and the icons.</summary>
    private void ApplyTheme()
    {
        Startup.Step("the theme");
        var dark = _vm.Appearance == Core.Appearance.Dark;
        Root.RequestedTheme = dark ? ElementTheme.Dark : ElementTheme.Light;
        Optional("the window's frame", () =>
        {
            _frame.Dark = dark;
            _frame.Colour = ThemeBrushes.Rgb(_vm.Palette, "JfSky");
            if (_frame.IsOwn == _accessibility.HighContrast)
            {
                _frame.Use(own: !_accessibility.HighContrast); // high contrast has Windows' own frame and buttons
            }
        });
        if (_desktopLyrics is { } lyrics)
        {
            lyrics.Theme = Root.RequestedTheme;
        }

        Glows.Visibility = Bind.Collapsed(_accessibility.HighContrast); // nothing behind the text but Windows' own colour
        if (_accessibility.HighContrast)
        {
            ThemeBrushes.ApplyHighContrast(_ui);
        }
        else
        {
            ThemeBrushes.Apply(_vm.Palette, _themeApplied ? Movement.Colours(_vm.Moving) : Pace.AtOnce);
        }

        _themeApplied = true;
        ThemeBrushes.SetTransparency(LookRules.GlassTransparency(_vm.Look, _vm.Settings.Transparency));
        ThemeBrushes.SetPanelMaterial(_vm.Settings.PanelMaterial); // menus and popovers (v0.0.10)
        _glass.SetReduceEffects(_vm.Settings.ReduceEffects);
        Optional("the window icon", () => _shell?.SetIcon(_vm.AppIcon));
        if (_vm.AppIcon != _appliedIcon)
        {
            // The theme changes with every song's cover; the icons only when another is chosen.
            _appliedIcon = _vm.AppIcon;
            Optional("the title bar's icon", () => TitleIcon.Source = new BitmapImage(AppAssets.IconPng(_vm.AppIcon, 32)));
            Optional("the sidebar's icon", () => BrandIcon.Source = new BitmapImage(AppAssets.IconPng(_vm.AppIcon, 64)));
            if (_bar is { } bar)
            {
                Optional("the top bar's icon", () => bar.MarkIcon = AppAssets.IconPng(_vm.AppIcon, 64));
            }
        }

        Optional("the caption buttons' colours", () => ApplyCaptionButtons(dark));
        NowPlaying.ApplyTheme();
    }

    /// <summary>
    /// The window's corners as they are now: round while it stands free, square while it is maximised or
    /// snapped, or with Windows' own frame. Everything the window shows is cut to them, and what is in a corner
    /// keeps clear of it.
    /// </summary>
    private void ShowFrame()
    {
        var corners = new CornerRadius(_frame.Shown);
        Root.CornerRadius = corners;
        WindowEdge.CornerRadius = corners;
        WindowEdge.Visibility = Bind.Visible(_frame is { IsOwn: true, IsMaximised: false });
        WindowButtons.Visibility = Bind.Visible(_frame.IsOwn);
        WindowCorners.Show(_frame.Shown);
        ApplyTitleBar();
    }

    /// <summary>The colours of Windows' own buttons, which are there with its own frame.</summary>
    private void ApplyCaptionButtons(bool dark)
    {
        var bar = AppWindow.TitleBar;
        var ink = dark ? Colors.White : Colors.Black;
        bar.ButtonBackgroundColor = Colors.Transparent;
        bar.ButtonInactiveBackgroundColor = Colors.Transparent;
        bar.ButtonForegroundColor = ink;
        bar.ButtonHoverForegroundColor = ink;
        bar.ButtonPressedForegroundColor = ink;
        bar.ButtonHoverBackgroundColor = Windows.UI.Color.FromArgb(24, ink.R, ink.G, ink.B);
        bar.ButtonPressedBackgroundColor = Windows.UI.Color.FromArgb(40, ink.R, ink.G, ink.B);
        bar.ButtonInactiveForegroundColor = Windows.UI.Color.FromArgb(128, ink.R, ink.G, ink.B);
    }

    // ---- navigation: the sidebar, the phone tabs and the Library switcher (ADR-0023) ----

    /// <summary>
    /// Makes the places from the look's order (ADR-0020 §2): the sidebar's, with a separator before
    /// Search and Sources; the phone tabs (the library's places as one Library tab, Settings last);
    /// and the Library tab's switcher. Then marks the place shown.
    /// </summary>
    private void BuildPlaces()
    {
        var look = _vm.Look;
        // The places are built again only when the look's order changes: the core's first state
        // brings the look a second time at start, and every Look slice since (v0.1.1 built them anew
        // each time, during start-up too).
        var order = string.Join(",", LookRules.SidebarTags(look)) + "|" + string.Join(",", LookRules.PhoneTabs(look));
        if (order == _placesOrder)
        {
            MarkPlace(_section);
            return;
        }

        _placesOrder = order;
        Places.Children.Clear();
        _places.Clear();
        var library = true;
        foreach (var tag in LookRules.SidebarTags(look))
        {
            if (!PlaceLooks.ContainsKey(tag))
            {
                continue;
            }

            if (library && !LookRules.IsLibraryTag(tag) && Places.Children.Count > 0)
            {
                // The web's separator: a hairline 12 in from the sides (LayOutPlaces: how far from the rows).
                Places.Children.Add(new Border { Height = 1, Background = (Brush)Application.Current.Resources["JfLineSoft"] });
            }

            library = LookRules.IsLibraryTag(tag);
            var item = MakePlace(tag, "JfSidebarItemStyle", "Places");
            Places.Children.Add(item);
            _places[tag] = item;
        }

        TabItems.Children.Clear();
        TabItems.ColumnDefinitions.Clear();
        _tabs.Clear();
        foreach (var tag in LookRules.PhoneTabs(look))
        {
            var item = MakePlace(tag, "JfPhoneTabStyle", "Tabs");
            TabItems.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            Grid.SetColumn(item, TabItems.Children.Count);
            TabItems.Children.Add(item);
            _tabs[tag] = item;
        }

        LibraryTabs.Children.Clear();
        _libraryTabs.Clear();
        foreach (var tag in LookRules.LibraryTags(look))
        {
            var item = MakePlace(tag, "JfTabStyle", "LibraryTabs");
            LibraryTabs.Children.Add(item);
            _libraryTabs[tag] = item;
        }

        _bar?.Build(look, MakeBarPlace);
        MarkPlace(_section);
        ShapePanel();
    }

    private void OnSidebarSizeChanged(object sender, SizeChangedEventArgs e) => LayOutPlaces();

    /// <summary>
    /// The panel as the sidebar or as the icon rail (ADR-0050): the same places in the same order, as rows
    /// with their names or as circles that say them in a tooltip and to screen readers.
    /// </summary>
    private void ShapePanel()
    {
        var rail = _layout.Places == ShellPlaces.Rail;
        WordmarkName.Visibility = Bind.Visible(!rail);
        Wordmark.Padding = rail ? new Thickness(6, 0, 6, 14) : new Thickness(10, 0, 10, 24);
        PanelBody.Padding = rail ? new Thickness(12, 16, 12, 12) : new Thickness(12, 20, 12, 12);
        OpenFilesButton.Visibility = Bind.Visible(!rail);
        RailOpenFilesButton.Visibility = Bind.Visible(rail);
        ScanPanel.Padding = rail ? new Thickness(0, 10, 0, 6) : new Thickness(12, 8, 12, 4);
        ShowScan();
        var style = (Style)Application.Current.Resources[rail ? "JfPlaceCircleStyle" : "JfSidebarItemStyle"];
        foreach (var item in Places.Children.Concat(Foot.Children).OfType<SidebarItem>())
        {
            if (ReferenceEquals(item.Style, style))
            {
                continue;
            }

            item.ClearValue(FrameworkElement.WidthProperty);
            item.ClearValue(FrameworkElement.HeightProperty);
            item.ClearValue(FrameworkElement.MinHeightProperty);
            item.Style = style;
            ToolTipService.SetToolTip(item, rail ? new ToolTip { Content = item.Label, Placement = PlacementMode.Right } : null);
        }

        LayOutPlaces();
    }

    /// <summary>While the library is scanned: a bar with how far it is, and in the icon rail and the top bar a ring that says it.</summary>
    private void ShowScan()
    {
        var rail = _layout.Places == ShellPlaces.Rail;
        ScanPanel.Visibility = Bind.Visible(_vm.IsScanning);
        ScanText.Text = _vm.ScanText;
        ScanText.Visibility = ScanBar.Visibility = Bind.Visible(!rail);
        ScanRing.Visibility = Bind.Visible(rail);
        ScanRing.IsActive = rail && _vm.IsScanning;
        ToolTipService.SetToolTip(ScanRing, _vm.ScanText);
        AutomationProperties.SetName(ScanRing, _vm.ScanText);
        _bar?.ShowScan(_vm.IsScanning, _vm.ScanText);
    }

    /// <summary>
    /// The panel's rows for the room there is (Drawing.SidebarRows): the places, the separator, and
    /// Open Files… and Settings at the foot, one distance apart, lower in a low window.
    /// </summary>
    private void LayOutPlaces()
    {
        var rail = _layout.Places == ShellPlaces.Rail;
        var room = SidebarBody.ActualHeight - (_vm.IsScanning ? ScanPanel.ActualHeight : 0);
        var places = Places.Children.OfType<SidebarItem>().ToList();
        var foot = Foot.Children.OfType<Control>().Where(row => row.Visibility == Visibility.Visible).ToList();
        var library = places.Count(p => LookRules.IsLibraryTag(p.Place));
        var rows = SidebarRows.For(
            room > 0 ? room : double.PositiveInfinity,
            library,
            places.Count - library,
            foot.Count,
            Root.XamlRoot?.RasterizationScale ?? 1,
            rail ? SidebarRows.RailHeight : SidebarRows.FullHeight);
        foreach (var row in places.Cast<Control>().Concat(foot))
        {
            if (rail)
            {
                row.Width = row.Height = rows.Height;
            }
            else
            {
                row.MinHeight = rows.Height;
            }
        }

        foreach (var separator in Places.Children.OfType<Border>())
        {
            var side = rail ? 8 : 12;
            separator.Margin = new Thickness(side, rows.SeparatorMargin, side, rows.SeparatorMargin);
        }

        Places.Spacing = rows.Gap;
        PlacesView.Height = rows.ListHeight + Places.Margin.Top + Places.Margin.Bottom;
        Foot.Spacing = rows.Gap;
        Foot.Margin = new Thickness(0, rows.Gap, 0, 0);
    }

    /// <summary>The string key of a place's name.</summary>
    internal static string PlaceName(string tag) => PlaceLooks[tag].Label;

    private SidebarItem MakeBarPlace(string tag, string style) => MakePlace(tag, style, "Bar");

    /// <summary>A place in one of its looks; choosing it opens its page.</summary>
    private SidebarItem MakePlace(string tag, string style, string group)
    {
        var (label, glyph) = PlaceLooks[tag];
        var item = new SidebarItem
        {
            Place = tag,
            Label = _vm.Services.L.Get(label),
            Glyph = (string)Application.Current.Resources[glyph],
            GroupName = group,
            Style = (Style)Application.Current.Resources[style],
        };
        item.Click += OnPlaceClick;
        return item;
    }

    /// <summary>Choosing a place opens its page, also the place already chosen (from an album back to Albums).</summary>
    private void OnPlaceClick(object sender, RoutedEventArgs e)
    {
        if (sender is SidebarItem item)
        {
            SelectSection(item.Place);
        }
    }

    /// <summary>Open Files… plays files without adding them to the library.</summary>
    private void OnOpenFilesClick(object sender, RoutedEventArgs e) => _vm.OpenFilesCommand.Execute(null);

    private void SelectSection(string tag)
    {
        if (tag == "library")
        {
            tag = _libraryTabs.ContainsKey(_lastLibraryPlace) ? _lastLibraryPlace : LookRules.LibraryTags(_vm.Look).FirstOrDefault() ?? "albums";
        }

        if (TopPages.TryGetValue(tag, out var page))
        {
            Navigate(page);
        }

        // Navigate does nothing for the page already shown; the place stays marked either way.
        MarkPlace(SectionOf(ContentFrame.CurrentSourcePageType));
    }

    /// <summary>The place a page belongs to: its own, or for a detail page its section's.</summary>
    private static string? SectionOf(Type? page) =>
        page is null ? null : TopPages.FirstOrDefault(p => p.Value == page).Key ?? Sections.GetValueOrDefault(page);

    /// <summary>Marks the place shown in the sidebar, the phone tabs and the Library switcher.</summary>
    private void MarkPlace(string? tag)
    {
        _section = tag;
        if (tag is not null && LookRules.PhoneTab(tag) == "library")
        {
            _lastLibraryPlace = tag;
        }

        foreach (var (place, item) in _places)
        {
            item.IsChecked = place == tag;
        }

        _settingsItem.IsChecked = tag == "settings";
        _bar?.Show(tag);
        var tab = tag is null ? null : LookRules.PhoneTab(tag);
        foreach (var (place, item) in _tabs)
        {
            item.IsChecked = place == tab;
        }

        foreach (var (place, item) in _libraryTabs)
        {
            item.IsChecked = place == tag;
        }

        UpdateLibrarySwitcher();
    }

    /// <summary>The Library tab's switcher shows above the library's pages in the phone layout.</summary>
    private void UpdateLibrarySwitcher() =>
        LibrarySwitcher.Visibility = _layout.Phone && _section is { } tag && _libraryTabs.ContainsKey(tag)
            ? Visibility.Visible
            : Visibility.Collapsed;

    /// <summary>The window's layout as its width, the look and Settings › Appearance › Layout have it.</summary>
    private ShellLayout LayoutFor(double width) =>
        ShellLayout.For(width > 0 ? width : 1280, _vm.Player.HasTrack, _vm.Look.MiniPlayer, _vm.Settings.Navigation, _vm.Look.Spacing, _vm.Look.TextSize);

    /// <summary>
    /// The layout for the window's width (ShellLayout, Jellyfesh Web's measures): where the places are,
    /// where the bottom player floats, the fades above it and at the pages' top, and the pages' measures.
    /// The title bar names Jellyfesh only in the phone layout; the panel's mark does otherwise.
    /// </summary>
    private void ApplyLayout()
    {
        var width = Root.ActualWidth;
        var layout = LayoutFor(width);
        var placesChanged = layout.Places != _layout.Places || !_layoutApplied;
        _layout = layout;
        _layoutApplied = true;
        if (placesChanged)
        {
            SidebarColumn.Width = new GridLength(layout.Column);
            Sidebar.Visibility = Bind.Visible(layout.Column > 0);
            Tabs.Visibility = Bind.Visible(layout.Phone);
            TitleName.Visibility = Bind.Visible(layout.Phone);
            ShellGrid.Margin = new Thickness(0, layout.Strip, 0, 0);
            if (layout.Column > 0)
            {
                ShapePanel();
            }
        }

        ApplyTitleBar();
        Dock.Margin = new Thickness(layout.DockSide, 0, layout.DockSide, layout.DockBottom);
        Mini.Place(_vm.Look.MiniPlayer, (width > 0 ? width : 1280) - layout.Column - (2 * layout.DockSide));
        FadePages();
        Bar.ShowsVolumeLine = layout.VolumeLine;
        UpdateLibrarySwitcher();
        AppHost.Metrics.Set(layout, searchInBar: layout.Places == ShellPlaces.TopBar && _bar is { HasField: true });
    }

    /// <summary>The pages come out from under what is above them, and are gone behind the player and the tabs.</summary>
    private void FadePages() =>
        _pageEdges?.Update(new EdgeBand(0, ShellLayout.TopFade), _layout.Floor > 0 ? new EdgeBand(_layout.Floor, ShellLayout.Fade) : default);

    // ---- the title bar, and the top bar in its place (ADR-0050) ----

    /// <summary>The top bar stands in the title bar's place, unless Now Playing covers it.</summary>
    private bool BarShows => _layout.Places == ShellPlaces.TopBar && !_nowPlayingOpen;

    /// <summary>
    /// The title bar, or the top bar in its place: how high the strip is that moves the window, where the
    /// window's buttons are and how much room they take at its end, and where the notices stand.
    /// </summary>
    private void ApplyTitleBar()
    {
        if (_layout.Places == ShellPlaces.TopBar && _bar is null)
        {
            _bar = Optional("the top bar", MakeBar);
        }

        var bar = BarShows && _bar is not null;
        BarHost.Visibility = Bind.Visible(_layout.Places == ShellPlaces.TopBar);
        TitleBarRow.Visibility = Bind.Visible(!bar);
        AppTitleBar.Height = bar ? _layout.Strip : ShellLayout.TitleBar;
        var middle = bar ? ShellLayout.S3 + (ShellLayout.TopBarHeight / 2) : ShellLayout.TitleBar / 2;
        WindowButtons.Place(AppTitleBar.Height, middle, _frame.Shown);
        BackButton.Margin = new Thickness(WindowOutline.ButtonInset(_frame.Shown, TopBarFit.Circle, middle), 0, 0, 0);
        var caption = CaptionRoom();
        CaptionColumn.Width = new GridLength(caption);
        BarHost.Margin = new Thickness(ShellLayout.S3, ShellLayout.S3, caption + ShellLayout.S3, 0);
        PlaceNotices(bar, caption);
        _regions?.Changed();
    }

    private TopBar MakeBar()
    {
        var bar = new TopBar();
        bar.NamesChanged(new FontFamily(LookRules.FontFamily(_vm.Look)));
        bar.Build(_vm.Look, MakeBarPlace);
        bar.MarkIcon = AppAssets.IconPng(_vm.AppIcon, 64);
        bar.Show(_section);
        bar.ShowScan(_vm.IsScanning, _vm.ScanText);
        bar.BackRequested += () => GoBack();
        bar.RefreshRequested += RefreshShownPage;
        bar.OpenFilesRequested += () => _vm.OpenFilesCommand.Execute(null);
        bar.SearchRequested += () =>
        {
            if (_section != "search")
            {
                SelectSection("search");
            }
        };
        bar.SearchLeft += () =>
        {
            // Out of the field, and back to the page under Search's results.
            (ContentFrame.Content as JfPage)?.TakeFocus();
            if (_section == "search")
            {
                GoBack();
            }
        };
        bar.PartsMoved += () => _regions?.Changed();
        BarHost.Content = bar;
        ShowBack();
        ShowRefresh();
        return bar;
    }

    /// <summary>What the window's buttons take at the title bar's end, in epx.</summary>
    private double CaptionRoom()
    {
        if (_frame.IsOwn)
        {
            return WindowButtons.Room;
        }

        var room = 138.0;
        Optional("the caption buttons' room", () =>
        {
            var scale = Root.XamlRoot?.RasterizationScale ?? Math.Max(1.0, Win32.GetDpiForWindow(_hwnd) / 96.0);
            if (AppWindow.TitleBar.RightInset is > 0 and var inset)
            {
                room = Math.Ceiling(inset / scale);
            }
        });
        return room;
    }

    /// <summary>What in the title bar takes the pointer itself.</summary>
    private IEnumerable<FrameworkElement> TitleParts() =>
        [.. BarShows && _bar is { } bar ? bar.Parts : [BackButton, RefreshButton], Notice, GatheringNotice];

    /// <summary>
    /// The notices in the middle of the title bar, between the buttons at its ends, so that they cover no
    /// title and no button; under the top bar, and in a window with no room between those buttons under them.
    /// </summary>
    private void PlaceNotices(bool bar, double caption)
    {
        var width = Root.ActualWidth;
        var start = _layout.Phone ? 150 : 56;
        var end = caption + 60;
        var (left, right) = _layout.Phone ? (start, end) : (Math.Max(start, end), Math.Max(start, end));
        var below = bar || width - left - right < 240;
        Notices.Margin = below ? new Thickness(16, (bar ? _layout.Strip : ShellLayout.TitleBar) + ShellLayout.S3, 16, 0) : new Thickness(left, 8, right, 0);
    }

    private void OnNoticesSizeChanged(object sender, SizeChangedEventArgs e) => _regions?.Changed();

    // ---- one page gives way to another (ADR-0056; docs/ui.md, "Movement") ----

    /// <summary>A cover has left the page shown for the one that opens, or for the card it came from.</summary>
    private bool _flies;

    /// <summary>The card or row that Back goes to.</summary>
    private ReturnTarget? _backTo;

    private void OnNavigating(object sender, NavigatingCancelEventArgs e)
    {
        if (ContentFrame.Content is UIElement left)
        {
            Motion.Swap(left, Movement.Leaves(_vm.Moving), comes: null, default);
        }
    }

    private void OnNavigated(object sender, NavigationEventArgs e)
    {
        FullCollections.Soon();
        if (e.Content is FrameworkElement page)
        {
            if (_section is null)
            {
                Cascade.Hold(); // the first page comes with the window
            }
            else
            {
                Motion.Swap(goes: null, default, page, ComesAs(page, e));
            }
        }

        _flies = false;
        _backTo = null;
        ShowBack();
        MarkPlace(SectionOf(e.SourcePageType));
        FollowRefresh(e.Content as JfPage);
    }

    /// <summary>
    /// How the page that has just been put in the frame comes: a place from where it is in the list of places, a page out of
    /// the cover that opened it (the cover flies, its words rise, the rest fades in) or from below, and Back with the cover going
    /// where it was, else from above.
    /// </summary>
    private Passage ComesAs(FrameworkElement page, NavigationEventArgs e)
    {
        var moving = _vm.Moving;
        Stage.Open(null);
        if (e.NavigationMode == NavigationMode.Back)
        {
            Cascade.Hold(); // what it shows has come before
            if (!_flies)
            {
                return Movement.BackComes(moving);
            }

            page.UpdateLayout(); // the card has its place again
            if (_backTo is { } target && CardOf(page, target) is { } card && PageCover.Of(card) is { } cover && PageCover.Arrive(cover))
            {
                return Movement.Arrives(moving);
            }

            PageCover.Forget();
            return Movement.BackComes(moving);
        }

        if (_flies)
        {
            Stage.Open(page as Page);
            PageCover.Expect(page);
            return Movement.Arrives(moving);
        }

        return Movement.PlaceComes(moving, Sections.ContainsKey(e.SourcePageType) || PlaceAt(SectionOf(e.SourcePageType)) > PlaceAt(_section));
    }

    /// <summary>Where a place stands in the list of places; Settings is at its foot.</summary>
    private int PlaceAt(string? place) => place == "settings" ? int.MaxValue : place is null ? -1 : _places.Keys.ToList().IndexOf(place);

    /// <summary>The container of a card or row on a page, if the page has made it.</summary>
    private static Control? CardOf(FrameworkElement page, ReturnTarget target)
    {
        var cards = Cards(page);
        return target.Find(cards.ConvertAll(c => c.Key)) is >= 0 and var at ? Lists.RowFor(cards[at].List, cards[at].Item) : null;
    }

    // ---- Refresh (v0.1.1, ADR-0044) ----

    private PageViewModel? _refreshModel;

    /// <summary>A page was shown with its view model (detail pages set theirs as they are shown).</summary>
    public void PageShown(JfPage page)
    {
        if (ReferenceEquals(ContentFrame.Content, page))
        {
            FollowRefresh(page);
        }
    }

    /// <summary>The title bar's Refresh follows the page shown: there when the page has one, a ring while it runs.</summary>
    private void FollowRefresh(JfPage? page)
    {
        var model = page?.ShownModel;
        if (!ReferenceEquals(model, _refreshModel))
        {
            if (_refreshModel is not null)
            {
                _refreshModel.PropertyChanged -= OnRefreshModelChanged;
            }

            _refreshModel = model;
            if (model is not null)
            {
                model.PropertyChanged += OnRefreshModelChanged;
            }
        }

        ShowRefresh();
    }

    private void OnRefreshModelChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName is nameof(PageViewModel.CanRefresh) or nameof(PageViewModel.IsRefreshing) or null or "")
        {
            ShowRefresh();
        }
    }

    /// <summary>
    /// Refresh stays enabled while the page reloads: disabled it would lose the keyboard's focus and
    /// dim its ring. The page takes no second refresh meanwhile (PageViewModel.Refresh).
    /// </summary>
    private void ShowRefresh()
    {
        var model = _refreshModel;
        var busy = model is { IsRefreshing: true };
        var there = model is { CanRefresh: true };
        RefreshButton.Visibility = Bind.Visible(there && !_nowPlayingOpen);
        RefreshIcon.Visibility = Bind.Visible(!busy);
        RefreshRing.Visibility = Bind.Visible(busy);
        RefreshRing.IsActive = busy;
        _bar?.ShowRefresh(there, busy);
        _regions?.Changed();
    }

    /// <summary>The page under Now Playing and the mini player is not the one in view: it is left as it is.</summary>
    private void RefreshShownPage()
    {
        if (!_nowPlayingOpen && !_compact)
        {
            _refreshModel?.Refresh();
        }
    }

    private void OnRefreshClick(object sender, RoutedEventArgs e) => RefreshShownPage();

    // ---- a Shuffle's whole list (ADR-0044) ----

    private void ShowGathering()
    {
        var list = _vm.Gathering;
        if (list.IsShown)
        {
            GatheringNotice.ShowList(list.Text, list.Detail, list.IsLoading, list.Spoken);
        }
        else
        {
            GatheringNotice.Hide();
        }

        if (list is { IsShown: true, IsLoading: false })
        {
            _listTimer.Start();
        }
        else
        {
            _listTimer.Stop();
        }
    }

    /// <summary>
    /// The title bar's back button goes back through the pages, and is there while there is one to go
    /// back to (the top bar's is dimmed until then). Now Playing has a button of its own that closes it
    /// (Library), so the title bar's hides over it; Esc, Alt+Left, the keyboard's and the mouse's Back
    /// still close it.
    /// </summary>
    private void ShowBack()
    {
        BackButton.Visibility = Bind.Visible(ContentFrame.CanGoBack && !_nowPlayingOpen);
        if (_bar is { } bar)
        {
            bar.CanGoBack = ContentFrame.CanGoBack;
        }

        _regions?.Changed();
    }

    /// <summary>Closes the mini player, then Now Playing, else goes back a page; false when there is nothing to go back to.</summary>
    private bool GoBack()
    {
        if (_compact)
        {
            ExitCompact();
        }
        else if (_nowPlayingOpen)
        {
            CloseNowPlaying();
        }
        else if (!ContentFrame.CanGoBack)
        {
            return false;
        }
        else
        {
            var depth = ContentFrame.BackStack.Count - 1;
            var target = depth < _returns.Count ? _returns[depth] : null;
            var focused = FocusGoesWithPage();
            _backTo = target;
            _flies = ContentFrame.Content is Page left && PageCover.Leave(Stage.CoverOf(left));
            ContentFrame.GoBack();
            if (focused)
            {
                FocusShownPage();
            }

            if (_returns.Count > depth)
            {
                _returns.RemoveRange(depth, _returns.Count - depth);
            }

            if (target is not null)
            {
                Refocus(target);
            }
        }

        return true;
    }

    private void OnBackClick(object sender, RoutedEventArgs e) => GoBack();

    private void OnRootPointerPressed(object sender, PointerRoutedEventArgs e)
    {
        _vm.Services.Recorder.Stop(); // a click elsewhere (on the row's own button, its click starts or stops it)
        // The mouse's back button.
        if (e.GetCurrentPoint(Root).Properties.IsXButton1Pressed)
        {
            GoBack();
            e.Handled = true;
        }
    }

    // ---- keys (docs/shortcut-keys.md; docs/windows.md, "Keys") ----

    /// <summary>Text boxes keep their keys: Space types, Esc and the arrows edit (docs/ui.md, "Keyboard").</summary>
    private static bool IsTextInput(object? element) => element is TextBox or PasswordBox or RichEditBox or AutoSuggestBox;

    private void OnRootPreviewKeyDown(object sender, KeyRoutedEventArgs e) => OnKey(e, Root.XamlRoot, first: true);

    private void OnRootKeyDown(object sender, KeyRoutedEventArgs e) => OnKey(e, Root.XamlRoot, first: false);

    /// <summary>
    /// A key pressed in one of the app's windows. The core says which command it is for (ADR-0052): there is
    /// no table of keys here. It is asked before the focused control sees the key for keys with Ctrl or Alt,
    /// the F keys and the arrows with Shift, and after it for the rest (KeyPresses.IsSeenFirst). While a row
    /// of Customize's Shortcut Keys listens, every key is that row's and nothing else's.
    /// </summary>
    internal void OnKey(KeyRoutedEventArgs e, XamlRoot? root, bool first)
    {
        _opening?.Skip(); // any key ends it, and does what it does
        if (e.Handled || root is null || Keys.Read(e) is not { } press)
        {
            return;
        }

        if (_vm.Services.Recorder.IsListening)
        {
            if (first && !e.KeyStatus.WasKeyDown)
            {
                _vm.Services.Recorder.Press(press);
            }

            e.Handled = true;
            return;
        }

        if (KeyPresses.IsHeldAlone(press) || KeyPresses.IsSeenFirst(press) != first
            || _vm.Services.Core.ShortcutFor(press, typing: IsTextInput(FocusManager.GetFocusedElement(root))) is not { } command)
        {
            return;
        }

        // Held down, only skipping and the volume go on; the other repeats do nothing.
        e.Handled = (e.KeyStatus.WasKeyDown && !ShortcutActions.GoesOn(command)) || ShortcutActions.Do(command, _vm, this);
    }

    /// <summary>The keyboard's Back key, the mouse's and the media keys stay the app's own (docs/shortcut-keys.md).</summary>
    private void OnBackKey(KeyboardAccelerator sender, KeyboardAcceleratorInvokedEventArgs args) => args.Handled = GoBack();

    bool IShortcutWindow.ToggleNowPlaying()
    {
        if (_nowPlayingOpen)
        {
            CloseNowPlaying();
            return true;
        }

        OpenNowPlaying();
        return _nowPlayingOpen;
    }

    bool IShortcutWindow.ShowNowPlaying(bool queue)
    {
        OpenNowPlaying(queue ? NowPlayingPanel.Queue : NowPlayingPanel.Lyrics);
        return _nowPlayingOpen;
    }

    bool IShortcutWindow.ToggleMiniPlayer()
    {
        var open = _compact;
        if (open)
        {
            ExitCompact();
        }
        else
        {
            EnterCompact(withKeyboard: true);
        }

        return _compact != open;
    }

    bool IShortcutWindow.RefreshPage()
    {
        var can = !_nowPlayingOpen && !_compact && _refreshModel is { CanRefresh: true };
        RefreshShownPage();
        return can;
    }

    bool IShortcutWindow.OpenPlace(string place)
    {
        ExitCompact();
        CloseNowPlaying();
        SelectSection(place);
        return true;
    }

    bool IShortcutWindow.OpenSearch()
    {
        ShowSearch();
        return true;
    }

    bool IShortcutWindow.GoBack() => GoBack();

    // ---- notices ----

    private void OnNotificationsChanged(object? sender, NotifyCollectionChangedEventArgs e)
    {
        var items = _vm.Notifications.Items;
        if (items.Count == 0)
        {
            Notice.Hide();
            _shownNotice = null;
            return;
        }

        var latest = items[^1];
        if (ReferenceEquals(latest, _shownNotice))
        {
            return;
        }

        _shownNotice = latest;
        Notice.Show(latest);

        // Good news fades on its own; problems stay until dismissed.
        _noticeTimer.Stop();
        if (latest.Severity is NotificationSeverity.Success or NotificationSeverity.Informational)
        {
            _noticeTimer.Interval = TimeSpan.FromSeconds(6);
            _noticeTimer.Start();
        }
    }

    /// <summary>The notice shown goes, and the one before it comes back if it was not dismissed (OnNotificationsChanged).</summary>
    private void DismissNotice()
    {
        if (_shownNotice is { } shown)
        {
            _shownNotice = null;
            _vm.Notifications.Dismiss(shown);
        }
    }

    private void OnClosed(object sender, WindowEventArgs args)
    {
        _closed = true;
        AppLog.Write("the window closed; shutting down");

        // A new start now opens a new window rather than handing itself to this process; and should
        // shutting down hang, the process still ends, so it never lingers without a window. The core
        // may wait up to a minute for plugin installs already under way.
        Program.ReleaseInstanceKey();
        if (Startup.WindowOpen)
        {
            Startup.ArmWatchdog(TimeSpan.FromMinutes(2), ExitCodes.ShutdownHung, "shutting down");
        }

        var mini = _mini;
        _mini = null;
        Optional("closing the mini player", () => mini?.Close());
        Optional("closing Desktop Lyrics", () => _desktopLyrics?.Close());
        Optional("closing the media controls", () => _media?.Dispose());
        Optional("closing the device notifications", () => _devices?.Dispose());
        Optional("closing the network notifications", () => _network?.Dispose());
        Optional("closing the taskbar buttons", () => _shell?.Dispose());
        _vm.Dispose(); // saves the session and shuts the core down
        Optional("closing the window's frame", _frame.Dispose);
        AppLog.Write("shut down");
    }
}
