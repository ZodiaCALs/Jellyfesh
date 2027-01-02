using Microsoft.UI.Dispatching;

namespace Jellyfesh.App.Platform;

/// <summary>
/// Keeps .NET's full collections out of what a person sees move. WinUI's .NET projection tells the collector of a thousand
/// bytes for each reference to one of WinUI's objects (GC.AddMemoryPressure), and once those come to 4 MB, or to a third of
/// what .NET's heap holds if that is more, a full collection is due: every few thousand references, so about once a second
/// while the window is sized and every few seconds while a long list is scrolled. A full one asks every WinUI object of the app for what it
/// refers to, on the thread that made the last reference, which is the window's: 50 to 150 ms in which no frame is made.
/// </summary>
/// <remarks>
/// A block that nobody writes to makes the heap larger by its size, so there is room for many more references; Windows gives
/// it none of the PC's memory, as none of it is ever touched. And when the window has come to rest, a collection is
/// asked for, so that the next movement begins with all of the room.
/// </remarks>
internal static class FullCollections
{
    /// <summary>A third of it is how much the references may come to.</summary>
    private const int Ballast = 96 << 20;

    /// <summary>How long nothing has happened when the window counts as being at rest.</summary>
    private static readonly TimeSpan Rest = TimeSpan.FromMilliseconds(900);

    /// <summary>Less than this since the last collection is not worth one.</summary>
    private const long Worth = 3 << 20;

    private static byte[]? _ballast;
    private static DispatcherQueueTimer? _timer;
    private static long _last;
    private static long _collectedAt;

    /// <summary>Once, before there is much to collect.</summary>
    public static void Start(DispatcherQueue queue)
    {
        Ballasted = true;
        _timer = queue.CreateTimer();
        _timer.Interval = Rest / 2;
        _timer.Tick += (_, _) => Look();
    }

    /// <summary>The block is there; the smoke test takes it away to measure what it is worth.</summary>
    internal static bool Ballasted
    {
        get => _ballast is not null;
        set
        {
            _ballast = value ? _ballast ?? GC.AllocateUninitializedArray<byte>(Ballast) : null;
            GC.KeepAlive(_ballast);
        }
    }

    /// <summary>Something has moved, and with it came and went what .NET has to collect: once it is at rest. Costs a clock read.</summary>
    public static void Soon()
    {
        _last = Environment.TickCount64;
        if (_timer is { IsRunning: false } timer)
        {
            timer.Start();
        }
    }

    private static void Look()
    {
        if (Environment.TickCount64 - _last < Rest.TotalMilliseconds)
        {
            return;
        }

        _timer!.Stop();
        var allocated = GC.GetTotalAllocatedBytes();
        if (allocated - _collectedAt < Worth)
        {
            return;
        }

        _collectedAt = allocated;
        Task.Run(() => GC.Collect(GC.MaxGeneration, GCCollectionMode.Forced, blocking: false));
    }
}
