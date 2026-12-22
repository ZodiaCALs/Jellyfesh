namespace Jellyfesh.Core;

/// <summary>Runs work on the UI thread (DispatcherQueue in the app).</summary>
public interface IUiDispatcher
{
    bool HasThreadAccess { get; }

    /// <summary>Queues <paramref name="action"/> on the UI thread.</summary>
    void Post(Action action);
}

/// <summary>Which slices changed in one batch of events.</summary>
[Flags]
public enum SliceChange
{
    None = 0,
    Playback = 1 << 0,
    Queue = 1 << 1,
    NowPlaying = 1 << 2,
    Lyrics = 1 << 3,
    Theme = 1 << 4,
    Scan = 1 << 5,
    Library = 1 << 6,
    Settings = 1 << 7,
    Devices = 1 << 8,
    Sources = 1 << 9,
    Muted = 1 << 10,
    Remote = 1 << 11,
    AiLyrics = 1 << 12,
    Look = 1 << 13,
    Pro = 1 << 14,
    Update = 1 << 15,
    SourceLibrary = 1 << 16,
    Downloads = 1 << 17,
    AiSorting = 1 << 18,
    Radio = 1 << 19,
    Trial = 1 << 20,
    All = (1 << 21) - 1,
}

/// <summary>
/// The shell's mirror of the core: it receives events on the core's thread, keeps only the newest
/// copy of each slice, and applies them on the UI thread in one batch per dispatcher turn. A scan
/// that reports thousands of files a second therefore costs one UI update per frame at most.
/// The mirror is never changed by the shell itself (architecture §1, "one direction").
/// </summary>
public sealed class CoreHub : IDisposable
{
    private readonly IUiDispatcher _ui;
    private readonly object _gate = new();
    private Pending _pending = new();
    private bool _posted;
    private bool _refreshMuted;
    private bool _disposed;

    public CoreHub(ICoreClient core, IUiDispatcher ui)
    {
        Core = core;
        _ui = ui;
    }

    public ICoreClient Core { get; }

    /// <summary>The state as of the last applied batch (UI thread).</summary>
    public CoreSnapshot State { get; private set; } = CoreSnapshot.Initial;

    /// <summary>The latest scan progress while a scan runs.</summary>
    public ScanProgress? ScanProgress { get; private set; }

    /// <summary>How the last scan of this session ended (finished or failed), for Settings › Library's Last Scan.</summary>
    public ScanStatus? LastScan { get; private set; }

    /// <summary>Raised on the UI thread after a batch of slices was applied.</summary>
    public event Action<SliceChange>? Changed;

    /// <summary>
    /// Raised on the UI thread, in order, for events that are not slices: sign-in steps, search,
    /// browse, Discover, details and comments answers, source pictures, buffering, command
    /// failures, errors, and a scan's end.
    /// </summary>
    public event Action<CoreEvent>? Notification;

    /// <summary>How long reading the core's first snapshot took (the app's start-up log times it apart from applying it).</summary>
    public TimeSpan SnapshotTook { get; private set; }

    /// <summary>How long <see cref="Start"/> waited for a snapshot <see cref="BeginStart"/> was reading.</summary>
    public TimeSpan SnapshotWaited { get; private set; }

    /// <summary>The snapshot <see cref="BeginStart"/> reads on the thread pool, until <see cref="Start"/> takes it.</summary>
    private Task<CoreSnapshot>? _reading;

    /// <summary>Start has applied the first snapshot: from then on batches of events apply.</summary>
    private bool _started;

    /// <summary>
    /// Subscribes, then reads the core's first snapshot on the thread pool, so the app can build its
    /// window meanwhile (on the UI thread, reading it took about 200 ms of every start on a CI
    /// runner); <see cref="Start"/> then takes it. Events that arrive before Start wait for it.
    /// Optional: Start alone reads the snapshot itself.
    /// </summary>
    public void BeginStart()
    {
        if (_reading is not null || _started)
        {
            return;
        }

        Core.SetListener(OnCoreEvent);
        _reading = Task.Run(ReadSnapshot);
    }

    /// <summary>Subscribes (unless <see cref="BeginStart"/> did), then reads or takes the snapshot; call once on the UI thread.</summary>
    public void Start()
    {
        CoreSnapshot snapshot;
        if (_reading is { } reading)
        {
            var waiting = System.Diagnostics.Stopwatch.GetTimestamp();
            snapshot = reading.GetAwaiter().GetResult();
            SnapshotWaited = System.Diagnostics.Stopwatch.GetElapsedTime(waiting);
            _reading = null;
        }
        else
        {
            Core.SetListener(OnCoreEvent);
            snapshot = ReadSnapshot();
        }

        lock (_gate)
        {
            // Slices that arrived before the snapshot are older than it; versioned ones are
            // filtered again when applied.
            _pending.DropUnversionedSlices();
            _started = true;
        }

        State = snapshot;
        Changed?.Invoke(SliceChange.All);
        Drain();
    }

    private CoreSnapshot ReadSnapshot()
    {
        var reading = System.Diagnostics.Stopwatch.GetTimestamp();
        var snapshot = Core.Snapshot();
        SnapshotTook = System.Diagnostics.Stopwatch.GetElapsedTime(reading);
        return snapshot;
    }

    /// <summary>Sends a command. Results come back as slices or a failure notification.</summary>
    public ulong Send(CoreCommand command)
    {
        if (command is CoreCommand.SetMuted)
        {
            // The core publishes `muted` only in the snapshot; read it after the next anchor.
            _refreshMuted = true;
        }

        return Core.Send(command);
    }

    /// <summary>Called by the core on its own thread.</summary>
    internal void OnCoreEvent(CoreEvent e)
    {
        bool post;
        lock (_gate)
        {
            if (_disposed)
            {
                return;
            }

            _pending.Add(e);
            post = !_posted;
            _posted = true;
        }

        if (post)
        {
            _ui.Post(Drain);
        }
    }

    private void Drain()
    {
        Pending batch;
        lock (_gate)
        {
            if (!_started)
            {
                return; // before the first snapshot: Start applies what came, and posts again from then on
            }

            batch = _pending;
            _pending = new Pending();
            _posted = false;
        }

        var (state, changes) = batch.ApplyTo(State);
        if (batch.Scan is ScanStatus.Progress p)
        {
            ScanProgress = p.Value;
        }
        else if (batch.Scan is not null)
        {
            ScanProgress = null;
            LastScan = batch.Scan;
        }

        State = state;
        if (changes != SliceChange.None)
        {
            Changed?.Invoke(changes);
        }

        foreach (var e in batch.Notifications)
        {
            Notification?.Invoke(e);
        }

        if (_refreshMuted && changes.HasFlag(SliceChange.Playback))
        {
            _refreshMuted = false;
            _ = RefreshMutedAsync();
        }
    }

    private async Task RefreshMutedAsync()
    {
        bool muted;
        try
        {
            muted = await Task.Run(() => Core.Snapshot().Muted).ConfigureAwait(false);
        }
        catch (CoreQueryException)
        {
            return;
        }

        _ui.Post(() =>
        {
            if (State.Muted != muted)
            {
                State = State with { Muted = muted };
                Changed?.Invoke(SliceChange.Muted);
            }
        });
    }

    public void Dispose()
    {
        lock (_gate)
        {
            _disposed = true;
        }

        Core.SetListener(null);
    }

    /// <summary>Newest copy of each slice since the last drain, plus ordered notifications.</summary>
    private sealed class Pending
    {
        public PlaybackState? Playback;
        public QueueState? Queue;
        public bool HasNowPlaying;
        public NowPlayingInfo? NowPlaying;
        public LyricsState? Lyrics;
        public ThemeState? Theme;
        public ScanStatus? Scan;
        public ulong? LibraryRevision;
        public AppSettings? Settings;
        public DevicesState? Devices;
        public SourcesState? Sources;
        public RemoteState? Remote;
        public AiLyricsState? AiLyrics;
        public AiSortingState? AiSorting;
        public RadioState? Radio;
        public TrialState? Trial;
        public LookState? Look;
        public ProState? Pro;
        public UpdateState? Update;
        public SourceLibraryState? SourceLibrary;
        public DownloadsState? Downloads;
        public readonly List<CoreEvent> Notifications = [];

        public void Add(CoreEvent e)
        {
            switch (e)
            {
                case CoreEvent.Playback p when Playback is null || p.State.Version >= Playback.Version:
                    Playback = p.State;
                    break;
                case CoreEvent.Queue q when Queue is null || q.State.Version >= Queue.Version:
                    Queue = q.State;
                    break;
                case CoreEvent.NowPlaying n:
                    HasNowPlaying = true;
                    NowPlaying = n.Info;
                    break;
                case CoreEvent.Lyrics l:
                    Lyrics = l.State;
                    break;
                case CoreEvent.Theme t:
                    Theme = t.State;
                    break;
                case CoreEvent.Scan s:
                    // A finished or failed scan is also news; progress only replaces progress.
                    if (s.Status is not ScanStatus.Progress)
                    {
                        Notifications.Add(e);
                    }

                    Scan = s.Status;
                    break;
                case CoreEvent.LibraryChanged lc:
                    LibraryRevision = Math.Max(LibraryRevision ?? 0, lc.Revision);
                    break;
                case CoreEvent.Settings st:
                    Settings = st.Value;
                    break;
                case CoreEvent.Devices d when Devices is null || d.State.Version >= Devices.Version:
                    Devices = d.State;
                    break;
                case CoreEvent.Sources so when Sources is null || so.State.Version >= Sources.Version:
                    Sources = so.State;
                    break;
                case CoreEvent.Remote r when Remote is null || r.State.Version >= Remote.Version:
                    Remote = r.State;
                    break;
                case CoreEvent.AiLyrics a when AiLyrics is null || a.State.Version >= AiLyrics.Version:
                    AiLyrics = a.State;
                    break;
                case CoreEvent.AiSorting so when AiSorting is null || so.State.Version >= AiSorting.Version:
                    AiSorting = so.State;
                    break;
                case CoreEvent.Radio ra when Radio is null || ra.State.Version >= Radio.Version:
                    Radio = ra.State;
                    break;
                case CoreEvent.Trial tr when Trial is null || tr.State.Version >= Trial.Version:
                    Trial = tr.State;
                    break;
                case CoreEvent.Look lk when Look is null || lk.State.Version >= Look.Version:
                    Look = lk.State;
                    break;
                case CoreEvent.Pro pr when Pro is null || pr.State.Version >= Pro.Version:
                    Pro = pr.State;
                    break;
                case CoreEvent.UpdateStatus u when Update is null || u.State.Version >= Update.Version:
                    Update = u.State;
                    break;
                case CoreEvent.SourceLibrary sl when SourceLibrary is null || sl.State.Version >= SourceLibrary.Version:
                    SourceLibrary = sl.State;
                    break;
                case CoreEvent.Downloads dl when Downloads is null || dl.State.Version >= Downloads.Version:
                    Downloads = dl.State;
                    break;
                case CoreEvent.Playback or CoreEvent.Queue or CoreEvent.Devices or CoreEvent.Sources or CoreEvent.Remote
                    or CoreEvent.AiLyrics or CoreEvent.AiSorting or CoreEvent.Radio or CoreEvent.Trial or CoreEvent.Look or CoreEvent.Pro
                    or CoreEvent.UpdateStatus or CoreEvent.SourceLibrary or CoreEvent.Downloads:
                    break; // an older version than one already pending
                default:
                    Notifications.Add(e);
                    break;
            }
        }

        public void DropUnversionedSlices()
        {
            HasNowPlaying = false;
            NowPlaying = null;
            Lyrics = null;
            Theme = null;
            Settings = null;
        }

        public (CoreSnapshot State, SliceChange Changes) ApplyTo(CoreSnapshot s)
        {
            var changes = SliceChange.None;
            if (Playback is { } p && p.Version >= s.Playback.Version)
            {
                s = s with { Playback = p };
                changes |= SliceChange.Playback;
            }

            if (Queue is { } q && q.Version >= s.Queue.Version)
            {
                s = s with { Queue = q };
                changes |= SliceChange.Queue;
            }

            if (HasNowPlaying)
            {
                s = s with { NowPlaying = NowPlaying };
                changes |= SliceChange.NowPlaying;
            }

            if (Lyrics is { } l)
            {
                s = s with { Lyrics = l };
                changes |= SliceChange.Lyrics;
            }

            if (Theme is { } t)
            {
                s = s with { Theme = t };
                changes |= SliceChange.Theme;
            }

            if (Scan is { } scan)
            {
                s = s with { Scanning = scan is ScanStatus.Progress };
                changes |= SliceChange.Scan;
            }

            if (LibraryRevision is { } rev && rev > s.LibraryRevision)
            {
                s = s with { LibraryRevision = rev };
                changes |= SliceChange.Library;
            }

            if (Settings is { } st)
            {
                s = s with { Settings = st };
                changes |= SliceChange.Settings;
            }

            if (Devices is { } d && d.Version >= s.Devices.Version)
            {
                s = s with { Devices = d };
                changes |= SliceChange.Devices;
            }

            if (Sources is { } so && so.Version >= s.Sources.Version)
            {
                s = s with { Sources = so };
                changes |= SliceChange.Sources;
            }

            if (Remote is { } r && r.Version >= s.Remote.Version)
            {
                s = s with { Remote = r };
                changes |= SliceChange.Remote;
            }

            if (AiLyrics is { } ai && ai.Version >= s.AiLyrics.Version)
            {
                s = s with { AiLyrics = ai };
                changes |= SliceChange.AiLyrics;
            }

            if (Look is { } look && look.Version >= s.Look.Version)
            {
                s = s with { Look = look };
                changes |= SliceChange.Look;
            }

            if (Pro is { } pro && pro.Version >= s.Pro.Version)
            {
                s = s with { Pro = pro };
                changes |= SliceChange.Pro;
            }

            if (Update is { } up && up.Version >= s.Update.Version)
            {
                s = s with { Update = up };
                changes |= SliceChange.Update;
            }

            if (SourceLibrary is { } library && library.Version >= s.SourceLibrary.Version)
            {
                s = s with { SourceLibrary = library };
                changes |= SliceChange.SourceLibrary;
            }

            if (Downloads is { } downloads && downloads.Version >= s.Downloads.Version)
            {
                s = s with { Downloads = downloads };
                changes |= SliceChange.Downloads;
            }

            if (AiSorting is { } sorting && sorting.Version >= s.AiSorting.Version)
            {
                s = s with { AiSorting = sorting };
                changes |= SliceChange.AiSorting;
            }

            if (Radio is { } radio && radio.Version >= s.Radio.Version)
            {
                s = s with { Radio = radio };
                changes |= SliceChange.Radio;
            }

            if (Trial is { } trial && trial.Version >= s.Trial.Version)
            {
                s = s with { Trial = trial };
                changes |= SliceChange.Trial;
            }

            return (s, changes);
        }
    }
}
