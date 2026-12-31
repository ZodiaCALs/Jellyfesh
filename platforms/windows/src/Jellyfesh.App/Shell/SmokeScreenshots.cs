using System.Globalization;
using System.Runtime.InteropServices.WindowsRuntime;
using Jellyfesh.App.Views;
using Jellyfesh.Core;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Windows.Graphics.Imaging;

namespace Jellyfesh.App.Shell;

/// <summary>
/// The smoke test's screenshots (docs/testing.md, "Screenshots"). With <see cref="FolderVariable"/>
/// set to a folder, <see cref="SmokeTest"/> saves a picture of the window after each step: every
/// place, the player bar, an album, Now Playing's panes in both appearances, the mini player and the
/// phone layout. With <see cref="MusicVariable"/> set to a folder of sample music (CI writes an
/// invented library with tools/screenshots/sample-music.mjs), that folder joins the library and its
/// first album plays first, and every picture's name ends in "-sample-data". The pictures are read from
/// the screen, with everything the compositor draws (<see cref="SmokeDesktop"/>): glass, shadows, faded
/// edges. Without a desktop they are the window's XAML as RenderTargetBitmap draws it, without those.
/// </summary>
internal sealed class SmokeScreenshots
{
    /// <summary>The folder the pictures go to.</summary>
    public const string FolderVariable = "JF_SMOKE_SCREENSHOTS";

    /// <summary>A folder of sample music for the library (invented, never a person's).</summary>
    public const string MusicVariable = "JF_SMOKE_MUSIC";

    /// <summary>Another of the app's languages for this run ("ja"), whatever Windows' is.</summary>
    public const string LanguageVariable = "JF_SMOKE_LANGUAGE";

    /// <summary>How long a smoke test with screenshots may take, start to exit.</summary>
    public static readonly TimeSpan Budget = TimeSpan.FromMinutes(10);

    private readonly string _folder;
    private readonly string? _music;
    private int _count;

    private SmokeScreenshots(string folder, string? music)
    {
        _folder = folder;
        _music = music;
    }

    /// <summary>The screenshots the environment asks for, or null.</summary>
    public static SmokeScreenshots? FromEnvironment()
    {
        var folder = Environment.GetEnvironmentVariable(FolderVariable);
        if (string.IsNullOrWhiteSpace(folder))
        {
            return null;
        }

        Directory.CreateDirectory(folder);
        var music = Environment.GetEnvironmentVariable(MusicVariable);
        var shots = new SmokeScreenshots(folder, string.IsNullOrWhiteSpace(music) || !Directory.Exists(music) ? null : music);
        File.WriteAllText(Path.Combine(folder, "README.md"), shots.HasSampleMusic
            ? "# Windows screenshots (sample data)\n\nMade by Jellyfesh.exe --smoke-test in CI (Shell/SmokeScreenshots.cs). The library is invented sample music (tools/screenshots/sample-music.mjs): generated tones, made-up names, lyrics and gradient covers, played to a null output. Every picture's name ends in -sample-data.\n"
            : "# Windows screenshots\n\nMade by Jellyfesh.exe --smoke-test in CI (Shell/SmokeScreenshots.cs), with an empty library.\n");
        return shots;
    }

    /// <summary>Whether the pictures show the sample library.</summary>
    public bool HasSampleMusic => _music is not null;

    /// <summary>A run for the words of another language: the pages, Settings, the layouts and the dialogs, whose rows and buttons its words must fit.</summary>
    public bool ForWords => Language is not null;

    private static string? Language => Startup.SmokeTest && Environment.GetEnvironmentVariable(LanguageVariable) is { Length: > 0 } language ? language : null;

    /// <summary>Before XAML starts: the app's strings and .NET's dates and numbers in the language the run asks for.</summary>
    public static void UseLanguage()
    {
        if (Language is { } language)
        {
            Microsoft.Windows.Globalization.ApplicationLanguages.PrimaryLanguageOverride = language;
            CultureInfo.DefaultThreadCurrentUICulture = CultureInfo.CurrentUICulture = CultureInfo.GetCultureInfo(language);
            CultureInfo.DefaultThreadCurrentCulture = CultureInfo.CurrentCulture = CultureInfo.GetCultureInfo(language);
        }
    }

    /// <summary>Adds the sample music to the library and waits until the scan has found it.</summary>
    public async Task LoadSampleMusicAsync()
    {
        if (_music is null)
        {
            return;
        }

        Startup.EnterStage("smoke test: adding the sample music");
        AppHost.Services.Send(new CoreCommand.AddRoot(_music));
        for (var i = 0; i < 600; i++)
        {
            await Task.Delay(100);
            if (i > 10 && !AppHost.App.IsScanning && AlbumCount() > 0)
            {
                break;
            }
        }

        // The pages hear of the new library revision.
        await Task.Delay(1500);
        AppLog.Write($"smoke test: the sample music gave {AlbumCount()} albums");
    }

    /// <summary>Plays the first album and waits until the player shows it.</summary>
    public async Task PlayAsync()
    {
        if (_music is null)
        {
            return;
        }

        var albums = AppHost.Services.Core.Albums(0, 1);
        if (albums.Count == 0)
        {
            AppLog.Write("smoke test: no sample album to play");
            return;
        }

        Startup.EnterStage("smoke test: playing the sample album");
        AppHost.Services.Send(new CoreCommand.PlayCollection(new Collection.Album(albums[0].Id), 0, false));
        for (var i = 0; i < 150 && !AppHost.App.Player.HasTrack; i++)
        {
            await Task.Delay(100);
        }

        // The theme from the cover, the lyrics and a little of the song.
        await Task.Delay(2500);
        AppLog.Write($"smoke test: playing: {AppHost.App.Player.HasTrack}");
    }

    /// <summary>The first album's page, with its playing row.</summary>
    public async Task AlbumAsync(MainWindow window, string name)
    {
        if (_music is null)
        {
            return;
        }

        var albums = AppHost.Services.Core.Albums(0, 1);
        if (albums.Count == 0)
        {
            return;
        }

        window.Navigate(typeof(AlbumPage), albums[0]);
        await CaptureAsync(window, name, settle: 1200);
    }

    /// <summary>Now Playing's Lyrics, Queue and Info panes, then Now Playing closed again.</summary>
    public async Task NowPlayingAsync(MainWindow window, string prefix, SmokeShapes shapes, bool allPanes = true)
    {
        if (!AppHost.App.Player.HasTrack)
        {
            AppLog.Write("smoke test: nothing plays, so Now Playing is not pictured");
            return;
        }

        SmokeShapes.Collect();
        var started = System.Diagnostics.Stopwatch.GetTimestamp();
        window.OpenNowPlaying(NowPlayingPanel.Lyrics);
        await SmokeTest.FramesAsync(3);
        Timing.Took($"opening Now Playing ({prefix}lyrics): drawn", started);
        await shapes.CheckAsync(window, prefix + "Now Playing");
        await CaptureAsync(window, prefix + "now-playing-lyrics", settle: 1500);
        if (allPanes)
        {
            SmokeShapes.Collect();
            window.OpenNowPlaying(NowPlayingPanel.Queue);
            await shapes.CheckAsync(window, prefix + "Now Playing's queue");
            await CaptureAsync(window, prefix + "now-playing-queue");
            SmokeShapes.Collect();
            window.OpenNowPlaying(NowPlayingPanel.Info);
            await shapes.CheckAsync(window, prefix + "Now Playing's info");
            await CaptureAsync(window, prefix + "now-playing-info");
            window.OpenNowPlaying(NowPlayingPanel.Lyrics);
        }

        window.CloseNowPlaying();
        await Task.Delay(600);
    }

    /// <summary>Settings › Appearance › Appearance, as the person would choose it.</summary>
    public async Task SetAppearanceAsync(AppearancePreference appearance)
    {
        var settings = AppHost.App.Settings;
        if (settings.Appearance == appearance)
        {
            return;
        }

        AppHost.Services.Send(new CoreCommand.SetSettings(settings with { Appearance = appearance }));
        for (var i = 0; i < 50 && AppHost.App.Settings.Appearance != appearance; i++)
        {
            await Task.Delay(100);
        }

        // The theme crossfades (dur-4).
        await Task.Delay(1000);
    }

    /// <summary>Saves a picture of the main window as it now shows.</summary>
    public Task CaptureAsync(MainWindow window, string name, int settle = 800) => CaptureAsync(window.Handle, window.ContentRoot, name, settle);

    /// <summary>Saves a picture of one of the app's windows as the screen shows it, or, where there is none, of its content as XAML draws it.</summary>
    public async Task CaptureAsync(nint window, FrameworkElement root, string name, int settle = 800)
    {
        try
        {
            // Pictures decode and transitions end.
            await Task.Delay(settle);
            SmokeDesktop.Raise(window);
            await SmokeTest.FramesAsync(2);
            await Task.Delay(100); // the compositor has shown the last frame
            if (SmokeDesktop.IsThere && SmokeDesktop.Picture(window) is var (pixels, width, height))
            {
                await SaveAsync(name, pixels, width, height, 1);
                return;
            }

            // What stands at the window's edges has a shadow that goes on outside it: the picture ends where the window does.
            root.Clip = new RectangleGeometry { Rect = new Windows.Foundation.Rect(0, 0, root.ActualWidth, root.ActualHeight) };
            var bitmap = new RenderTargetBitmap();
            await bitmap.RenderAsync(root);
            root.Clip = null;
            await SaveAsync(name, (await bitmap.GetPixelsAsync()).ToArray(), bitmap.PixelWidth, bitmap.PixelHeight, root.XamlRoot?.RasterizationScale ?? 1);
        }
        catch (Exception e)
        {
            // A picture that cannot be taken does not fail the smoke test.
            AppLog.Write($"smoke test: no screenshot of {name}", e);
        }
    }

    /// <summary>Saves a picture of the whole screen: a menu, or a window beside the screen's edge.</summary>
    public async Task CaptureScreenAsync(string name, int settle)
    {
        await Task.Delay(settle);
        if (SmokeDesktop.IsThere && SmokeDesktop.Picture(0) is var (pixels, width, height))
        {
            await SaveAsync(name, pixels, width, height, 1);
        }
    }

    /// <summary>Saves a picture made elsewhere, in BGRA rows from the top.</summary>
    public Task SaveAsync(string name, byte[] pixels, int width, int height) => SaveAsync(name, pixels, width, height, 1);

    private async Task SaveAsync(string name, byte[] pixels, int width, int height, double scale)
    {
        var file = Path.Combine(_folder, $"{(Language is { } language ? language + "-" : string.Empty)}{++_count:00}-{name}{(HasSampleMusic ? "-sample-data" : string.Empty)}.png");
        using (var stream = File.Create(file))
        {
            var encoder = await BitmapEncoder.CreateAsync(BitmapEncoder.PngEncoderId, stream.AsRandomAccessStream());
            encoder.SetPixelData(BitmapPixelFormat.Bgra8, BitmapAlphaMode.Premultiplied, (uint)width, (uint)height, 96 * scale, 96 * scale, pixels);
            await encoder.FlushAsync();
        }

        AppLog.Write($"smoke test: screenshot {Path.GetFileName(file)} ({width}x{height} px)");
    }

    private static int AlbumCount()
    {
        try
        {
            return AppHost.Services.Core.Albums(0, 50).Count;
        }
        catch (Exception)
        {
            return 0;
        }
    }
}
