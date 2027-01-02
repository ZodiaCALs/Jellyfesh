using System.Diagnostics;
using System.Diagnostics.Tracing;
using System.Globalization;
using System.Runtime.InteropServices;
using Jellyfesh.App.Platform;
using Jellyfesh.App.Views;
using Jellyfesh.Collections;
using Jellyfesh.Core;
using Jellyfesh.Services;
using Jellyfesh.ViewModels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Windows.Graphics;

namespace Jellyfesh.App.Shell;

/// <summary>
/// How long lists scroll (docs/windows.md, "How a long list scrolls"), measured in the smoke test's timed run with a
/// library of thousands of songs (SmokeLibrary): Songs and one long playlist, moved a part of the way with every
/// frame, so that what a row costs shows, and not how fast a wheel turns. Each line of the log has the frames (how
/// long they were on average, the longest of twenty and of all), what a row that came into view cost the window's
/// thread, and how many rows were still empty. Machines differ, so a plain line of text is measured first and a row is said
/// in lines too. A source's liked songs in Favourites, a queue of thousands, a covers' page and the window being sized are measured the
/// same way. What does not depend on the machine is held to: how much a row is made of, that only the rows in view are made,
/// and that a list stays where it is while what it shows goes on.
/// </summary>
internal sealed partial class SmokeScroll(MainWindow window)
{
    private const double RowHeight = 52;

    /// <summary>The most elements a song's row may be made of, its container with it, and the most rows of a list that may be made at once.</summary>
    private const int MostParts = 18;
    private const int MostRows = 150;

    /// <summary>What was not as it should be; the rest is measured all the same.</summary>
    private readonly List<string> _flaws = [];

    /// <summary>What measuring one plain line of text costs the window's thread here, in milliseconds.</summary>
    private double _line;

    public async Task RunAsync()
    {
        Startup.ArmWatchdog(TimeSpan.FromMinutes(6), ExitCodes.TimedOut, "the smoke test of long lists");
        Startup.EnterStage("smoke test: writing a long library");
        var started = Stopwatch.GetTimestamp();
        var folder = await Task.Run(SmokeLibrary.Write);
        Timing.Took($"writing {SmokeLibrary.Count} songs", started);

        // They stay in the library: the pages opened next would ask for covers the core has just thrown away.
        started = Stopwatch.GetTimestamp();
        var core = AppHost.Services.Core;
        AppHost.Services.Send(new CoreCommand.AddRoot(folder));
        await SmokeTest.UntilAsync(() => core.Stats().Tracks >= (ulong)SmokeLibrary.Count && !AppHost.App.IsScanning, "the long library is read", 90);
        Timing.Took("reading them", started);
        await Task.Delay(1500);
        _line = LineCost();
        AppLog.Write(string.Create(CultureInfo.InvariantCulture, $"timing: a plain line of text: {_line * 1000:F0} µs"));
        Memory("before the long lists");

        await OpenAsync("songs");
        var songs = (ListViewBase)window.ShownPage!.FindName("SongList");
        await ListAsync("Songs", songs);
        await PartsAsync(songs);
        await CollectionsAsync(songs);
        await PlaylistAsync();
        await SourceAsync();
        await OpenAsync("albums");
        await CoversAsync((ListViewBase)window.ShownPage!.FindName("AlbumGrid"));
        await SizingAsync();
        await QueueAsync();
        Memory("after them");
        if (_flaws.Count > 0)
        {
            throw new InvalidOperationException(string.Join("; ", _flaws));
        }
    }

    private void Expect(bool met, string what)
    {
        if (!met)
        {
            _flaws.Add(what);
            AppLog.Write($"smoke test: long lists: {what}");
        }
    }

    private async Task OpenAsync(string section)
    {
        Startup.EnterStage($"smoke test: a long {section}");
        var started = Stopwatch.GetTimestamp();
        window.ShowSection(section);
        await SmokeTest.FramesAsync(3);
        await Task.Delay(1200);
        Timing.Took($"opening a long {section} (with a second's rest)", started);
    }

    private async Task ListAsync(string name, ListViewBase list)
    {
        var view = Visuals.All<ScrollViewer>(list).First();
        await ToAsync(view, 0);
        var parts = list.ContainerFromIndex(0) is DependencyObject row ? Parts(row) : 0;
        AppLog.Write($"timing: scrolling {name}: {list.Items.Count} rows of {parts} elements");
        Expect(parts is > 0 and <= MostParts, $"a row of {name} is made of {parts} elements");
        var fast = await MoveAsync(list, view, 8 * RowHeight, 150);
        Report($"{name}, 8 rows a frame", fast, 150 * 8);
        Report($"{name}, a row in two frames", await MoveAsync(list, view, RowHeight / 2, 200), 100);
        await ToAsync(view, 0);

        // Thrown to another part of the list, as by its scroll bar: how long until the rows there have their words.
        var waits = new List<double>();
        foreach (var share in new[] { 0.5, 0.1, 0.9, 0.3, 0.7, 0.2, 0.95, 0.4 })
        {
            var started = Stopwatch.GetTimestamp();
            view.ChangeView(null, view.ScrollableHeight * share, null, true);
            do
            {
                await SmokeTest.FramesAsync(1);
            }
            while (Empty(list) != 0 && Timing.Since(started) < 3000);
            waits.Add(Timing.Since(started));
        }

        AppLog.Write(string.Create(CultureInfo.InvariantCulture, $"timing: scrolling {name}, thrown elsewhere: its rows after {waits.Average():F0} ms, the longest {waits.Max():F0} ms"));
        await ToAsync(view, 0);
    }

    /// <summary>What of a frame is the picture's and not the rows': no scrolling at all, hardly any, and the same without the pages' fades and without glass.</summary>
    private async Task PartsAsync(ListViewBase list)
    {
        var view = Visuals.All<ScrollViewer>(list).First();
        Report("nothing", await FramesAsync(100, _ => { }), 0);
        Report("Songs, hardly moving", await MoveAsync(list, view, 2, 100), 4);
        window.FadesForSmokeTest = false;
        Report("Songs, hardly moving, without the pages' fades", await MoveAsync(list, view, 2, 100), 4);
        Theming.ThemeBrushes.SetSolidGlass(true);
        Report("Songs, hardly moving, without fades and glass", await MoveAsync(list, view, 2, 100), 4);
        window.FadesForSmokeTest = true;
        Theming.ThemeBrushes.SetSolidGlass(false);
        await ToAsync(view, 0);
    }

    /// <summary>What a row costs in references to WinUI's objects, and the same scrolling when .NET collects because of them (Platform/FullCollections).</summary>
    private async Task CollectionsAsync(ListViewBase list)
    {
        var view = Visuals.All<ScrollViewer>(list).First();
        await ToAsync(view, 0);
        using (var references = new References())
        {
            var (from, rows) = (references.Count, 60 * 8);
            await MoveAsync(list, view, 8 * RowHeight, 60);
            await Task.Delay(300); // they are told of a little later
            AppLog.Write(string.Create(CultureInfo.InvariantCulture, $"timing: scrolling Songs: {(references.Count - from) / (double)rows:F1} references to WinUI's objects a row"));
        }

        FullCollections.Ballasted = false;
        GC.Collect();
        await ToAsync(view, 0);
        Report("Songs, 8 rows a frame, without room for references", await MoveAsync(list, view, 8 * RowHeight, 150), 150 * 8);
        await ToAsync(view, 0);
        FullCollections.Ballasted = true;
    }

    /// <summary>Counts the references to native objects that .NET is told of.</summary>
    private sealed partial class References : EventListener
    {
        private long _count;

        public long Count => Interlocked.Read(ref _count);

        protected override void OnEventSourceCreated(EventSource eventSource)
        {
            if (eventSource.Name == "Microsoft-Windows-DotNETRuntime")
            {
                EnableEvents(eventSource, EventLevel.Informational, (EventKeywords)1); // the collector's
            }
        }

        protected override void OnEventWritten(EventWrittenEventArgs eventData)
        {
            if (eventData.EventName?.StartsWith("IncreaseMemoryPressure", StringComparison.Ordinal) == true)
            {
                Interlocked.Increment(ref _count);
            }
        }
    }

    private async Task PlaylistAsync()
    {
        var core = AppHost.Services.Core;
        var songs = await Task.Run(() => core.Tracks(new TrackQuery(0, (uint)SmokeLibrary.Count, TrackSort.Title)).Select(t => (TrackRef)new TrackRef.Library(t.Id)).ToList());
        const string name = "Smoke Test";
        AppHost.Services.Send(new CoreCommand.CreatePlaylist(name, songs));
        PlaylistSummary? made = null;
        await SmokeTest.UntilAsync(() => (made = core.Playlists().FirstOrDefault(p => p.Name == name)) is not null, "a long playlist is made", 20);
        window.Navigate(typeof(PlaylistPage), made!);
        await SmokeTest.FramesAsync(3);
        await Task.Delay(1200);
        await ListAsync("a playlist", (ListViewBase)window.ShownPage!.FindName("EntryList"));
        AppHost.Services.Send(new CoreCommand.DeletePlaylist(made!.Id));
    }

    /// <summary>A source's liked songs, thousands of them on a page among other things (Controls/RowList).</summary>
    private async Task SourceAsync()
    {
        await OpenAsync("favorites");
        if (window.ShownPage is not FavoritesPage page || page.FindName("SourceLists") is not SourceSections { Model: { } sources } sections)
        {
            throw new InvalidOperationException("Favourites did not open");
        }

        var started = Stopwatch.GetTimestamp();
        sources.Update(SmokeLibrary.LikedSongs());
        await SmokeTest.FramesAsync(3);
        Timing.Took("showing a source's liked songs", started);
        var view = Visuals.All<ScrollViewer>(page).First();
        var list = Visuals.All<Controls.RowList>(sections).First(l => l.Visibility == Visibility.Visible);
        await ToAsync(view, 0);
        var row = Visuals.All<Controls.PageRow>(list).FirstOrDefault();
        var parts = row is null ? 0 : Parts(row);
        AppLog.Write($"timing: scrolling a source's songs: {list.ItemsSourceView.Count} rows of {parts} elements, {Made()} of them made");
        Expect(list.ItemsSourceView.Count == SmokeLibrary.Count && parts is > 0 and <= MostParts, $"a source's liked songs are {list.ItemsSourceView.Count} rows of {parts} elements");
        Report("a source's songs, 8 rows a frame", await MoveAsync(list, view, 8 * RowHeight, 150), 150 * 8);
        Expect(Made() is > 0 and <= MostRows, $"{Made()} rows of a source's {list.ItemsSourceView.Count} liked songs are made");
        Report("a source's songs, a row in two frames", await MoveAsync(list, view, RowHeight / 2, 200), 100);

        // Nobody has signed in: the page shows what the core has again.
        sources.Update(AppHost.Services.Hub.State.SourceLibrary);
        await ToAsync(view, 0);

        int Made() => Visuals.All<Controls.PageRow>(list).Count();
    }

    /// <summary>A queue of thousands: its rows come page by page, and stay where they are when the next song begins.</summary>
    private async Task QueueAsync()
    {
        var songs = await Task.Run(() => AppHost.Services.Core.Tracks(new TrackQuery(0, (uint)SmokeLibrary.Count, TrackSort.Title)).Select(t => (TrackRef)new TrackRef.Library(t.Id)).ToList());
        AppHost.Services.Send(new CoreCommand.PlayTracks(songs, 0));
        AppHost.Services.Send(new CoreCommand.Pause());
        var queue = AppHost.App.Queue;
        await SmokeTest.UntilAsync(() => queue.UpNext.Count >= 50, "a long queue is made", 10);
        window.OpenNowPlaying(NowPlayingPanel.Queue);
        await Task.Delay(1500);
        var list = (ListViewBase)Visuals.All<QueueView>(window.ContentRoot).First().FindName("List");
        var view = Visuals.All<ScrollViewer>(list).First();
        AppLog.Write($"timing: scrolling the queue: rows of {(list.ContainerFromIndex(0) is DependencyObject row ? Parts(row) : 0)} elements");
        Report("the queue, 4 rows a frame", await MoveAsync(list, view, 4 * RowHeight, 150), 150 * 4);
        await Task.Delay(500);

        var (place, rows, moved) = (First(), queue.UpNext.Count, Controls.RowGlide.MovedForSmokeTest);
        var playing = queue.Current;
        AppHost.Services.Send(new CoreCommand.Next());
        await SmokeTest.UntilAsync(() => !ReferenceEquals(queue.Current, playing), "the next song of a long queue begins");
        AppHost.Services.Send(new CoreCommand.Pause());
        await Task.Delay(700);
        Expect(rows > 200 && queue.UpNext.Count > rows - 20 && ReferenceEquals(First(), place),
            $"a queue scrolled to row {(place is null ? -1 : queue.UpNext.IndexOf(place))} of {rows} shows row {(list.ItemsPanelRoot as ItemsStackPanel)?.FirstVisibleIndex} of {queue.UpNext.Count} when the next song has begun");
        Expect(Controls.RowGlide.MovedForSmokeTest == moved, $"{Controls.RowGlide.MovedForSmokeTest - moved} rows of a queue that is scrolled down glide when the next song has begun");
        window.CloseNowPlaying();
        AppHost.Services.Send(new CoreCommand.ClearQueue());
        await Task.Delay(700);

        QueueEntryItem? First() => list.ItemsPanelRoot is ItemsStackPanel { FirstVisibleIndex: >= 0 and var first } && first < queue.UpNext.Count ? queue.UpNext[first] : null;
    }

    private async Task CoversAsync(ListViewBase grid)
    {
        var view = Visuals.All<ScrollViewer>(grid).First();
        await ToAsync(view, 0);
        var parts = grid.ContainerFromIndex(0) is DependencyObject tile ? Parts(tile) : 0;
        var across = (grid.ItemsPanelRoot as ItemsWrapGrid)?.Children.OfType<FrameworkElement>().Select(c => Math.Round(c.ActualOffset.X)).Distinct().Count() ?? 4;
        const int frames = 120;
        const double step = 80;
        AppLog.Write($"timing: scrolling Albums: {grid.Items.Count} covers of {parts} elements, {across} to a row");
        Report("Albums, 80 a frame", await MoveAsync(grid, view, step, frames), (int)(frames * step / 290 * across));
    }

    /// <summary>The window 6 wider and then narrower with every frame, as a hand drags its side: what laying its page out again costs.</summary>
    private async Task SizingAsync()
    {
        foreach (var section in new[] { "home", "songs", "settings" })
        {
            window.ShowSection(section);
            await Task.Delay(700);
            await SizeAsync($"sizing the window on {section}", 120);
        }

        using (var references = new References())
        {
            var from = references.Count;
            await SizeAsync(null, 40);
            await Task.Delay(300);
            AppLog.Write($"timing: sizing the window on settings: {(references.Count - from) / 40} references to WinUI's objects a frame");
        }

        FullCollections.Ballasted = false;
        await SizeAsync("sizing the window on settings, without room for references", 120);
        FullCollections.Ballasted = true;
    }

    private async Task SizeAsync(string? name, int count)
    {
        var from = window.AppWindow.Size;
        var frames = await FramesAsync(count, i => window.AppWindow.Resize(new SizeInt32(from.Width - (6 * (i < count / 2 ? i : count - i)), from.Height)));
        if (name is not null)
        {
            Report(name, frames, 0);
        }

        window.AppWindow.Resize(from);
        await SmokeTest.FramesAsync(2);
    }

    // ---- measuring ----

    /// <param name="Made">How many rows were made in it, or given another song.</param>
    /// <param name="Paused">How long .NET stopped everything in it to collect what is no longer used, and the oldest generation it looked at.</param>
    private readonly record struct Frame(double Took, double Busy, int Empty, int Made, double Paused, int Generation, long Allocated);

    private async Task<List<Frame>> MoveAsync(FrameworkElement list, ScrollViewer view, double step, int frames)
    {
        var from = view.VerticalOffset;
        var made = 0;
        var (all, listed) = (list as ListViewBase, list as Controls.RowList);
        if (all is not null)
        {
            all.ContainerContentChanging += OnMade;
        }

        if (listed is not null)
        {
            listed.ElementPrepared += OnPrepared;
        }

        try
        {
            return await FramesAsync(frames, i => view.ChangeView(null, from + (step * (i + 1)), null, true), () => all is null ? 0 : Empty(all), () => made);
        }
        finally
        {
            if (all is not null)
            {
                all.ContainerContentChanging -= OnMade;
            }

            if (listed is not null)
            {
                listed.ElementPrepared -= OnPrepared;
            }
        }

        void OnMade(ListViewBase sender, ContainerContentChangingEventArgs e) => made += !e.InRecycleQueue && e.Phase == 0 ? 1 : 0;

        void OnPrepared(ItemsRepeater sender, ItemsRepeaterElementPreparedEventArgs e) => made++;
    }

    /// <summary>Does <paramref name="step"/> at every frame, and says how long each frame was, how long the window's thread was at work in it, and how many rows it showed empty.</summary>
    private static async Task<List<Frame>> FramesAsync(int count, Action<int> step, Func<int>? empty = null, Func<int>? made = null)
    {
        GC.Collect();
        await SmokeTest.FramesAsync(2);
        var frames = new List<Frame>(count);
        var done = new TaskCompletionSource();
        var (at, last, lastBusy) = (0, 0L, 0UL);
        var (rows, paused, collected, allocated) = (0, GC.GetTotalPauseDuration(), GC.CollectionCount(0), GC.GetAllocatedBytesForCurrentThread());
        void OnRendering(object? sender, object e)
        {
            var now = Stopwatch.GetTimestamp();
            QueryThreadCycleTime(GetCurrentThread(), out var busy);
            if (last != 0)
            {
                var (madeNow, pausedNow, collectedNow, allocatedNow) = (made?.Invoke() ?? 0, GC.GetTotalPauseDuration(), GC.CollectionCount(0), GC.GetAllocatedBytesForCurrentThread());
                frames.Add(new Frame(
                    (now - last) * 1000.0 / Stopwatch.Frequency, (busy - lastBusy) / CyclesInMs, empty?.Invoke() ?? 0, madeNow - rows,
                    (pausedNow - paused).TotalMilliseconds, collectedNow == collected ? -1 : GC.GetGCMemoryInfo(GCKind.Any).Generation, allocatedNow - allocated));
                (rows, paused, collected, allocated) = (madeNow, pausedNow, collectedNow, allocatedNow);
            }

            (last, lastBusy) = (now, busy);
            if (at < count)
            {
                step(at++);
            }
            else
            {
                CompositionTarget.Rendering -= OnRendering;
                done.TrySetResult();
            }
        }

        CompositionTarget.Rendering += OnRendering;
        await done.Task;
        return frames;
    }

    private void Report(string what, List<Frame> frames, int rows)
    {
        var took = frames.Select(f => f.Took).Order().ToList();
        var busy = frames.Sum(f => f.Busy);
        var row = rows > 0 ? string.Create(CultureInfo.InvariantCulture, $", {busy / rows:F2} a row ({busy / rows / _line:F0} lines of text)") : string.Empty;
        AppLog.Write(string.Create(CultureInfo.InvariantCulture,
            $"timing: scrolling {what}: {took.Count} frames of {took.Average():F1} ms, half within {took[took.Count / 2]:F0}, 95 % within {took[took.Count * 95 / 100]:F0}, the longest {took[^1]:F0}; the window's thread {busy / frames.Count:F1} ms a frame{row}; {frames.Sum(f => f.Made)} rows made; empty rows at most {frames.Max(f => f.Empty)}; {frames.Average(f => f.Allocated) / 1024:F0} KB of .NET's a frame, collected in {frames.Count(f => f.Generation >= 0)} frames, {frames.Count(f => f.Generation == 2)} of them all of it, {frames.Sum(f => f.Paused):F0} ms in all"));

        // What was in the longest ones: a hitch is seen where an average is not.
        var longest = frames.Index().OrderByDescending(f => f.Item.Took).Take(3);
        AppLog.Write($"timing:   the longest: {string.Join("; ", longest.Select(f => string.Create(CultureInfo.InvariantCulture, $"frame {f.Index} {f.Item.Took:F0} ms, the thread {f.Item.Busy:F0} ms, {f.Item.Made} rows made{(f.Item.Generation < 0 ? "" : $", {f.Item.Paused:F0} ms of it a collection of generation {f.Item.Generation}")}")))}");
    }

    /// <summary>How many of the rows in view have nothing to show yet.</summary>
    private static int Empty(ListViewBase list)
    {
        if (list.ItemsPanelRoot is not ItemsStackPanel panel || panel.FirstVisibleIndex < 0)
        {
            return 0;
        }

        var empty = 0;
        for (var i = panel.FirstVisibleIndex; i <= panel.LastVisibleIndex; i++)
        {
            empty += list.Items[i] is TrackItem { IsLoaded: false } or QueueEntryItem { Title.Length: 0 } ? 1 : 0;
        }

        return empty;
    }

    private static async Task ToAsync(ScrollViewer view, double offset)
    {
        view.ChangeView(null, offset, null, true);
        await SmokeTest.FramesAsync(5);
        await Task.Delay(500);
    }

    /// <summary>How many elements a row is made of.</summary>
    private static int Parts(DependencyObject element)
    {
        var parts = 1;
        for (var i = 0; i < VisualTreeHelper.GetChildrenCount(element); i++)
        {
            parts += Parts(VisualTreeHelper.GetChild(element, i));
        }

        return parts;
    }

    private static double LineCost()
    {
        const int lines = 2000;
        var room = new Windows.Foundation.Size(double.PositiveInfinity, double.PositiveInfinity);
        QueryThreadCycleTime(GetCurrentThread(), out var before);
        for (var i = 0; i < lines; i++)
        {
            new TextBlock { Text = $"A plain line of text, number {i}" }.Measure(room);
        }

        QueryThreadCycleTime(GetCurrentThread(), out var after);
        return (after - before) / CyclesInMs / lines;
    }

    private static void Memory(string when)
    {
        GC.Collect();
        using var process = Process.GetCurrentProcess();
        AppLog.Write($"timing: memory {when}: {process.PrivateMemorySize64 >> 20} MB, of them {GC.GetTotalMemory(false) >> 20} MB .NET's");
    }

    /// <summary>How long the thread that asks has been at work, in milliseconds.</summary>
    internal static double BusyMs
    {
        get
        {
            QueryThreadCycleTime(GetCurrentThread(), out var cycles);
            return cycles / CyclesInMs;
        }
    }

    /// <summary>How many of the processor's cycles are a millisecond of a thread that is at work.</summary>
    private static double CyclesInMs { get; } = MeasureCycles();

    private static double MeasureCycles()
    {
        var most = 0.0;
        for (var i = 0; i < 5; i++)
        {
            QueryThreadCycleTime(GetCurrentThread(), out var before);
            var started = Stopwatch.GetTimestamp();
            while (Timing.Since(started) < 10)
            {
            }

            QueryThreadCycleTime(GetCurrentThread(), out var after);
            most = Math.Max(most, (after - before) / Timing.Since(started));
        }

        return most;
    }

    [LibraryImport("kernel32.dll")]
    private static partial nint GetCurrentThread();

    [LibraryImport("kernel32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool QueryThreadCycleTime(nint thread, out ulong cycles);
}
