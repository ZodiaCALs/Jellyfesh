using System.Diagnostics;
using System.Globalization;
using Jellyfesh.App.Controls;
using Jellyfesh.Core;
using Jellyfesh.Services;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;

namespace Jellyfesh.App.Shell;

/// <summary>
/// <c>Jellyfesh.exe --smoke-test</c> (docs/windows.md, "When Jellyfesh does not start"): once the
/// main window is open, wait for its first frames, open every section in turn (each page loaded and
/// drawn), open and close the welcome guide (ADR-0042) and the mini player (ADR-0026 §4), narrow the
/// window to the phone layout and
/// open the tabs' places again, then close the
/// window, which shuts the core down, and exit with
/// <see cref="ExitCodes.Ok"/>. A failure anywhere, including one WinUI only reports through
/// UnhandledException or a failed navigation, exits with <see cref="ExitCodes.StartupFailed"/>, and
/// the watchdog ends a test that hangs (Startup). CI runs it on the published app. At every step it
/// looks at the shapes drawn (<see cref="SmokeShapes"/>) and fails at the end when one is not round.
/// With JF_SMOKE_SCREENSHOTS set it also saves a picture after each step (<see cref="SmokeScreenshots"/>),
/// with sample music playing when JF_SMOKE_MUSIC names a folder of it. Every step is timed
/// (<see cref="Timing"/>): Home's first content, each page it opens and the covers on it; with
/// JF_SMOKE_TIMING=1 and albums in the library (a second start with the sample library) it also plays
/// the first album and opens Now Playing twice. The run in another language ends with Restart Now
/// (<see cref="SmokeRestart"/>).
/// </summary>
internal static class SmokeTest
{
    /// <summary>Frames to wait for after something has loaded, so that it has really been drawn.</summary>
    private const int Frames = 3;

    /// <summary>Asks for the timed playing and Now Playing steps.</summary>
    public const string TimingVariable = "JF_SMOKE_TIMING";

    /// <summary>The run whose times are kept (docs/windows.md, "How quickly it starts"): nothing is collected while it opens a page.</summary>
    private static bool Timed { get; } = Environment.GetEnvironmentVariable(TimingVariable) == "1";

    /// <summary>How long a page's content or its covers are waited for before the time says so.</summary>
    private static readonly TimeSpan Patience = TimeSpan.FromSeconds(8);

    /// <summary>What went wrong in the steps that do not end the test (<see cref="StepAsync"/>).</summary>
    private static readonly List<string> Failed = [];

    public static async void Run(MainWindow window)
    {
        try
        {
            var shots = SmokeScreenshots.FromEnvironment();
            if (shots is not null)
            {
                Startup.ArmWatchdog(SmokeScreenshots.Budget, ExitCodes.TimedOut, "the smoke test with screenshots");
            }

            if (Startup.Options.Restarted is { } was)
            {
                await SmokeRestart.ComeBackAsync(window, was);
                return;
            }

            Startup.EnterStage("smoke test: drawing the main window");
            if (shots is not null)
            {
                // Room for the default window, and for the widest layouts.
                SmokeDesktop.Widen(1600, 900);
                SmokeDesktop.Park();
                window.ResizeForSmokeTest(1280, 860);
            }

            await LoadedAsync(window.ContentRoot);
            await FramesAsync(Frames);

            // Home opens with the window: its first content (the library's sections, or the welcome).
            var covers = Artwork.Requested;
            if (await ContentAsync(window.ShownPage))
            {
                await FramesAsync(Frames);
                Timing.Mark("Home's first content is drawn");
                await CoversAsync("Home", Stopwatch.GetTimestamp(), covers);
            }
            else
            {
                AppLog.Write($"timing: Home's first content did not arrive within {Patience.TotalSeconds:0} s");
            }

            if (shots is not null)
            {
                await shots.LoadSampleMusicAsync();
            }

            var shapes = new SmokeShapes();
            foreach (var section in MainWindow.SmokeSections)
            {
                await OpenAsync(window, section);
                await shapes.CheckAsync(window, section);
                if (shots is not null)
                {
                    await shots.CaptureAsync(window, section);
                }
            }

            await SettingsAsync(window, shapes, shots);

            if (shots is { ForWords: true })
            {
                if (shots.HasSampleMusic)
                {
                    await new SmokeLyrics(window, shots).RunAsync(shapes);
                }

                await new SmokeLayouts(window, shots, shapes).RunAsync();
            }
            else if (shots is not null)
            {
                await new SmokeWindow(window, shots).RunAsync();

                // The player bar over a page, an album with its playing row, and Now Playing, in
                // the light appearance and then the dark one.
                await shots.PlayAsync();
                await OpenAsync(window, "albums");
                await shapes.CheckAsync(window, "the player bar");
                await shots.CaptureAsync(window, "albums-player-bar");
                await shots.AlbumAsync(window, "album");
                await shapes.CheckAsync(window, "an album");
                await shots.NowPlayingAsync(window, string.Empty, shapes);
                await shots.SetAppearanceAsync(AppearancePreference.Dark);
                await OpenAsync(window, "albums");
                await shots.CaptureAsync(window, "albums-dark");
                await shots.AlbumAsync(window, "album-dark");
                await shots.NowPlayingAsync(window, "dark-", shapes);
                await shots.SetAppearanceAsync(AppearancePreference.Light);
                if (shots.HasSampleMusic)
                {
                    await new SmokeLyrics(window, shots).RunAsync(shapes);
                }

                await new SmokeLayouts(window, shots, shapes).RunAsync();
                if (shots.HasSampleMusic)
                {
                    await StepAsync("Customize's Corners, Text Size and Density", new SmokeLook(window, shots, shapes).RunAsync);
                    await StepAsync("what moves", new SmokeMotion(window, shots).RunAsync);
                    await StepAsync("words one by one", () => new SmokeWords(window).PictureAsync(shots));
                }

                await new SmokeShortcuts(window, shots, shapes).RunAsync();
            }
            else if (Timed)
            {
                await PlayAndOpenNowPlayingAsync(window);
                await StepAsync("what the lyrics cost", new SmokeWords(window).MeasureAsync);
                await StepAsync("long lists", new SmokeScroll(window).RunAsync);
            }

            // The welcome guide (ADR-0042) opens over the window and closes again; with pictures, the other dialogs too.
            await new SmokeDialogs(window, shots, shapes).RunAsync();

            // What has no words of its own is pictured in one language.
            var once = shots is { ForWords: true } ? null : shots;
            await new SmokeOpening(window, once).RunAsync();

            // The mini player opens and closes (empty unless the screenshots' sample music plays).
            await new SmokeMini(window, shots, shapes).RunAsync();

            // The phone layout (ADR-0023): narrowed below 761 epx, the window shows the tab bar and,
            // on the library's pages, the Library switcher; their styles first load here.
            Startup.EnterStage("smoke test: narrowing the window to the phone layout");
            SmokeShapes.Collect();
            window.ResizeForSmokeTest(600, 860);
            for (var frame = 0; frame < 300 && !window.UsesPhoneLayout; frame++)
            {
                await FramesAsync(1);
            }

            if (window.UsesPhoneLayout)
            {
                foreach (var section in MainWindow.SmokePhoneSections)
                {
                    await OpenAsync(window, section);
                    await shapes.CheckAsync(window, "phone " + section);
                    if (shots is not null)
                    {
                        await shots.CaptureAsync(window, "phone-" + section);
                    }
                }

                if (once is not null)
                {
                    await once.NowPlayingAsync(window, "phone-", shapes, allPanes: false);
                }
            }
            else
            {
                AppLog.Write("smoke test: the window did not narrow, so the phone layout was not opened");
            }

            Startup.EnterStage("smoke test: looking at the shapes");
            shapes.Finish();
            if (Artwork.Failed > 0)
            {
                throw new InvalidOperationException($"{Artwork.Failed} pictures did not load; the log names them");
            }

            if (Failed.Count > 0)
            {
                throw new InvalidOperationException($"{Failed.Count} steps failed: {string.Join("; ", Failed)}");
            }

            if (shots is { ForWords: true })
            {
                await SmokeRestart.LeaveAsync(window);
                return;
            }

            Startup.EnterStage("smoke test: closing");
            AppLog.Write("smoke test: every page opened and was drawn");
            Startup.ExitCode = ExitCodes.Ok;
            window.Close(); // shuts the core down; Main returns the exit code once the last window has closed
        }
        catch (Exception e)
        {
            Startup.Fail(e, xamlWorks: true);
        }
    }

    /// <summary>
    /// One of several steps that do not need each other: when it fails the test goes on with the next, and fails
    /// at its end with all of them. False when it failed.
    /// </summary>
    internal static async Task<bool> StepAsync(string what, Func<Task> step)
    {
        Startup.EnterStage("smoke test: " + what);
        try
        {
            await step();
            return true;
        }
        catch (InvalidOperationException e)
        {
            Failed.Add($"{what}: {e.Message}");
            AppLog.Write($"smoke test: a step failed: {what}: {e.Message}");
            return false;
        }
    }

    /// <summary>Waits up to five seconds for something that a step has started, longer when it says so.</summary>
    internal static async Task UntilAsync(Func<bool> done, string what, int seconds = 5)
    {
        for (var i = 0; i < seconds * 20; i++)
        {
            if (done())
            {
                return;
            }

            await Task.Delay(50);
        }

        throw new InvalidOperationException($"within {seconds} s it did not happen that {what}");
    }

    /// <summary>
    /// Opens a place and waits until its page has loaded and been drawn, timing it: how long the page
    /// took to build (the navigation itself, on the UI thread), when it was loaded, when its view
    /// model had its content, when that was drawn, and when the covers it asked for were drawn.
    /// </summary>
    private static async Task OpenAsync(MainWindow window, string section)
    {
        Startup.EnterStage($"smoke test: opening {section}");
        var covers = Artwork.Requested;
        var started = Stopwatch.GetTimestamp();
        var page = window.ShowSection(section)
            ?? throw new InvalidOperationException($"no page opened for {section}");
        var built = Timing.Since(started);
        if (!Timed)
        {
            SmokeShapes.Collect(); // between the page being made and its first layout
        }

        await LoadedAsync(page);
        var loaded = Timing.Since(started);
        var content = await ContentAsync(page) ? Timing.Since(started) : double.NaN;
        await FramesAsync(Frames);
        var drawn = Timing.Since(started);
        AppLog.Write(string.Create(CultureInfo.InvariantCulture,
            $"timing: opening {section}: built in {built:F0} ms, loaded at {loaded:F0} ms, its content at {(double.IsNaN(content) ? "(none within the wait)" : $"{content:F0} ms")}, drawn at {drawn:F0} ms"));
        await CoversAsync(section, started, covers);
    }

    /// <summary>
    /// Settings' other sections, each made with the page and first laid out when it is chosen, after a
    /// collection: what v0.1.1 drew as ellipses under About and Playback.
    /// </summary>
    private static async Task SettingsAsync(MainWindow window, SmokeShapes shapes, SmokeScreenshots? shots)
    {
        await OpenAsync(window, "settings");
        if (window.ShownPage is not Views.SettingsPage settings)
        {
            throw new InvalidOperationException("Settings did not open");
        }

        foreach (var section in Enum.GetValues<Views.SettingsSection>().Skip(1).Append(Views.SettingsSection.Appearance))
        {
            var name = section.ToString().ToLowerInvariant();
            Startup.EnterStage($"smoke test: opening Settings, {name}");
            SmokeShapes.Collect();
            settings.ShowSection(section);
            await FramesAsync(Frames);
            await shapes.CheckAsync(window, "settings " + name);
            if (shots is not null && section != Views.SettingsSection.Appearance)
            {
                await shots.CaptureAsync(window, "settings-" + name);
                if (section == Views.SettingsSection.Playback && !shots.ForWords)
                {
                    await EqualizerAsync(window, settings, shots);
                }
            }
        }
    }

    /// <summary>The equalizer, further down Playback, switched on for its picture.</summary>
    private static async Task EqualizerAsync(MainWindow window, Views.SettingsPage settings, SmokeScreenshots shots)
    {
        var band = Visuals.All<Slider>(settings).FirstOrDefault(s => s.Orientation == Orientation.Vertical)
            ?? throw new InvalidOperationException("the equalizer has no bands");
        settings.ViewModel.EqEnabled = true;
        band.StartBringIntoView(new BringIntoViewOptions { AnimationDesired = false, VerticalAlignmentRatio = 0.5 });
        await shots.CaptureAsync(window, "settings-equalizer");
        settings.ViewModel.EqEnabled = false;
    }

    /// <summary>
    /// Waits until the page's view model has loaded its content (a page without one has it at once);
    /// false when it did not within <see cref="Patience"/>.
    /// </summary>
    private static async Task<bool> ContentAsync(FrameworkElement? page)
    {
        if (page is not JfPage { ShownModel: { } model })
        {
            return true;
        }

        var waited = Stopwatch.GetTimestamp();
        while (!model.HasLoaded || model.IsLoading)
        {
            if (Stopwatch.GetElapsedTime(waited) > Patience)
            {
                return false;
            }

            await FramesAsync(1);
        }

        return true;
    }

    /// <summary>
    /// Logs when the pictures asked for since <paramref name="mark"/> (Artwork.Requested before the
    /// step) were all drawn, counted from <paramref name="started"/>: covers come a moment after a page,
    /// as the core makes or finds each thumbnail. Waits a second for the first to be asked for.
    /// </summary>
    private static async Task CoversAsync(string what, long started, int mark)
    {
        var waited = Stopwatch.GetTimestamp();
        var stable = 0;
        while (Stopwatch.GetElapsedTime(waited) < Patience)
        {
            var asked = Artwork.Requested - mark;
            if (asked == 0 && Stopwatch.GetElapsedTime(waited) > TimeSpan.FromSeconds(1))
            {
                AppLog.Write($"timing: {what}'s covers: none asked for");
                return;
            }

            // Settled and nothing new asked for over a few frames: the covers in view are drawn.
            stable = asked > 0 && Artwork.SettledSince(mark) ? stable + 1 : 0;
            if (stable >= Frames)
            {
                AppLog.Write(string.Create(CultureInfo.InvariantCulture,
                    $"timing: {what}'s covers: {asked} drawn at {Timing.Since(started):F0} ms"));
                return;
            }

            await FramesAsync(1);
        }

        AppLog.Write($"timing: {what}'s covers: {Artwork.Requested - mark} asked for, not all drawn within {Patience.TotalSeconds:0} s");
    }

    /// <summary>
    /// With JF_SMOKE_TIMING (a second start with the sample library): plays the first album, timing
    /// until the player shows it, then opens Now Playing twice, timing until it is drawn, and closes
    /// it again. Nothing happens without an album to play.
    /// </summary>
    private static async Task PlayAndOpenNowPlayingAsync(MainWindow window)
    {
        var albums = AppHost.Services.Core.Albums(0, 1);
        if (albums.Count == 0)
        {
            AppLog.Write("timing: no album to play, so Now Playing is not timed");
            return;
        }

        Startup.EnterStage("smoke test: playing the first album");
        var started = Stopwatch.GetTimestamp();
        AppHost.Services.Send(new CoreCommand.PlayCollection(new Collection.Album(albums[0].Id), 0, false));
        while (!AppHost.App.Player.HasTrack && Stopwatch.GetElapsedTime(started) < Patience)
        {
            await FramesAsync(1);
        }

        if (!AppHost.App.Player.HasTrack)
        {
            AppLog.Write($"timing: the album did not start within {Patience.TotalSeconds:0} s, so Now Playing is not timed");
            return;
        }

        await FramesAsync(Frames);
        Timing.Took("playing: the player shows the first song", started);
        await Task.Delay(1500); // the cover's theme and the lyrics arrive

        foreach (var time in new[] { "the first time", "again" })
        {
            Startup.EnterStage($"smoke test: opening Now Playing {time}");
            var covers = Artwork.Requested;
            started = Stopwatch.GetTimestamp();
            window.OpenNowPlaying(Views.NowPlayingPanel.Lyrics);
            await LoadedAsync(window.NowPlayingElement);
            await FramesAsync(Frames);
            Timing.Took($"opening Now Playing {time}: drawn", started);
            await CoversAsync($"Now Playing ({time})", started, covers);
            await Task.Delay(600); // its entrance ends
            window.CloseNowPlaying();
            await Task.Delay(600);
        }
    }

    private static Task LoadedAsync(FrameworkElement element)
    {
        if (element.IsLoaded)
        {
            return Task.CompletedTask;
        }

        var loaded = new TaskCompletionSource();
        void OnLoaded(object sender, RoutedEventArgs e)
        {
            element.Loaded -= OnLoaded;
            loaded.TrySetResult();
        }

        element.Loaded += OnLoaded;
        return loaded.Task;
    }

    /// <summary>Completes after <paramref name="count"/> frames have been rendered.</summary>
    internal static Task FramesAsync(int count)
    {
        var done = new TaskCompletionSource();
        var seen = 0;
        void OnRendering(object? sender, object e)
        {
            if (++seen >= count)
            {
                CompositionTarget.Rendering -= OnRendering;
                done.TrySetResult();
            }
        }

        CompositionTarget.Rendering += OnRendering;
        return done.Task;
    }
}
