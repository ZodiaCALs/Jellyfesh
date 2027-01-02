using System.Diagnostics;
using System.Globalization;
using Jellyfesh.Drawing;

namespace Jellyfesh.App.Shell;

/// <summary>
/// Takes strips of moments for the smoke test: what moves, of which a picture at rest shows nothing. The screen is read on a thread of
/// its own while the window goes on, as neither may wait for the other, and the log has the times the moments are from.
/// </summary>
internal static class SmokeFilm
{
    /// <param name="act">What starts the movement: done on the window's thread, after the first moment.</param>
    /// <param name="part">The part of the screen to take; the whole window without one.</param>
    /// <param name="divide">How much smaller each moment is than the screen.</param>
    /// <param name="after">How long after <paramref name="act"/> the second moment is taken (ms), for what takes its time to begin.</param>
    public static async Task TakeAsync(
        MainWindow window, SmokeScreenshots shots, string name, Action act, PixelRect? part = null, int moments = 12, int apart = 30, int columns = 4, int? divide = null, int after = 0)
    {
        SmokeDesktop.Raise(window.Handle);
        await SmokeTest.FramesAsync(2);
        var (at, size) = (window.AppWindow.Position, window.AppWindow.Size);
        var all = part ?? new PixelRect(at.X, at.Y, size.Width, size.Height);
        var smaller = divide ?? (part is null ? 3 : 1);
        var times = new List<long>();
        var pictures = new List<(byte[] Pixels, int Width, int Height)>();
        var clock = Stopwatch.StartNew();
        await Task.Run(() =>
        {
            for (var i = 0; i < moments; i++)
            {
                var wait = (i * apart) + (i > 0 ? after : 0) - clock.ElapsedMilliseconds;
                if (wait > 0)
                {
                    Thread.Sleep((int)wait);
                }

                times.Add(clock.ElapsedMilliseconds);
                if (SmokeDesktop.Picture(all) is { } picture)
                {
                    pictures.Add(SmokeWindow.Smaller(picture, smaller));
                }

                if (i == 0)
                {
                    window.DispatcherQueue.TryEnqueue(() => act()); // after the moment before it
                }
            }
        });
        if (pictures.Count > 0)
        {
            var (pixels, width, height) = SmokeWindow.Sheet(pictures, columns, times: 1);
            await shots.SaveAsync(name, pixels, width, height);
        }

        AppLog.Write($"smoke test: {name}: moments at {string.Join(", ", times)} ms");
        await Task.Delay(250);
    }

    /// <summary>
    /// The same in numbers: how much of something has come, or gone, from moment to moment. A few pixels of it are read as often
    /// as the screen gives them, as a share of their way from what they were to what they are in the end, and the log says at how
    /// many moments they were between the two.
    /// </summary>
    /// <returns>At how many moments each was on its way.</returns>
    public static async Task<IReadOnlyList<int>> TraceAsync(MainWindow window, string name, Action act, IReadOnlyList<(string What, PixelRect At)> parts, int ms = 700)
    {
        SmokeDesktop.Raise(window.Handle);
        await SmokeTest.FramesAsync(2);
        var seen = new List<(long At, double[] Light)>();
        var clock = Stopwatch.StartNew();
        await Task.Run(() =>
        {
            while (clock.ElapsedMilliseconds < ms)
            {
                var at = clock.ElapsedMilliseconds;
                seen.Add((at, [.. parts.Select(part => SmokeDesktop.Picture(part.At) is var (pixels, _, _) ? pixels.Where((_, i) => i % 4 != 3).Average(p => p) : 0)]));
                if (seen.Count == 1)
                {
                    window.DispatcherQueue.TryEnqueue(() => act());
                }

                Thread.Sleep(4);
            }
        });
        var between = new List<int>();
        for (var i = 0; i < parts.Count; i++)
        {
            var (from, to) = (seen[0].Light[i], seen[^1].Light[i]);
            var way = seen.ConvertAll(s => (s.At, Share: Math.Abs(to - from) < 3 ? 0 : (s.Light[i] - from) / (to - from)));
            var first = way.FindIndex(w => w.Share > 0.04);
            var last = way.FindLastIndex(w => w.Share < 0.96);
            between.Add(way.Count(w => w.Share is > 0.04 and < 0.96));
            var shown = first < 0 ? "nothing changes" : string.Join(" ", way.Skip(Math.Max(0, first - 1)).Take(Math.Max(2, last - first + 3)).Select(w => string.Create(CultureInfo.InvariantCulture, $"{w.At}:{w.Share:F2}")));
            AppLog.Write($"smoke test: {name}: {parts[i].What}, {way.Count} moments, {between[i]} on the way: {shown}");
        }

        return between;
    }
}
