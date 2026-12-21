using System.Diagnostics;
using System.Globalization;

namespace Jellyfesh.App.Shell;

/// <summary>
/// How quickly Jellyfesh starts and switches (docs/windows.md, "How quickly it starts"): "timing: …"
/// lines in the log, in milliseconds since the process started (Windows' record of its creation, so
/// loading .NET and WinUI counts too) or since a step began. Every start logs when the window was
/// shown and drew its first frame; the smoke test adds Home's first content, each page it opens, the
/// covers, playing and Now Playing. A measurement costs one clock read.
/// </summary>
internal static class Timing
{
    /// <summary>The process's start as a Stopwatch timestamp, read once.</summary>
    private static readonly long Origin = Stopwatch.GetTimestamp() - (long)(SinceProcessStart().TotalSeconds * Stopwatch.Frequency);

    /// <summary>Milliseconds since the process started.</summary>
    public static double SinceStartMs => Stopwatch.GetElapsedTime(Origin).TotalMilliseconds;

    /// <summary>Logs that <paramref name="what"/> happened now: "timing: the first frame is drawn: 1530 ms after the process started".</summary>
    public static void Mark(string what) =>
        AppLog.Write(string.Create(CultureInfo.InvariantCulture, $"timing: {what}: {SinceStartMs:F0} ms after the process started"));

    /// <summary>Logs how long <paramref name="what"/> took since <paramref name="started"/> (a Stopwatch timestamp).</summary>
    public static void Took(string what, long started) =>
        AppLog.Write(string.Create(CultureInfo.InvariantCulture, $"timing: {what}: {Stopwatch.GetElapsedTime(started).TotalMilliseconds:F0} ms"));

    /// <summary>Milliseconds since <paramref name="started"/> (a Stopwatch timestamp).</summary>
    public static double Since(long started) => Stopwatch.GetElapsedTime(started).TotalMilliseconds;

    private static TimeSpan SinceProcessStart()
    {
        try
        {
            using var process = Process.GetCurrentProcess();
            var since = DateTime.Now - process.StartTime;
            return since > TimeSpan.Zero ? since : TimeSpan.Zero;
        }
        catch (Exception)
        {
            return TimeSpan.Zero; // then times count from the first measurement
        }
    }
}
