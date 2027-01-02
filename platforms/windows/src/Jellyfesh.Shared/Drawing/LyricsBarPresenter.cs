using CommunityToolkit.Mvvm.ComponentModel;
using Jellyfesh.Core;

namespace Jellyfesh.Drawing;

/// <summary>
/// The lyrics bar (docs/ui.md, "Discover, details, comments and the lyrics bar"): one line, and its
/// translation when Show Translations is on, in the player bar; Desktop Lyrics shows the line and
/// the next one. Which line comes from the core's lyrics_bar rule (<see cref="LyricsBars"/>): the line
/// being sung, and in a pause the one sung last, which dims in a long one. Its words fill like Now
/// Playing's: the view sweeps the word being sung with a compositor animation (<see cref="Sweep"/>),
/// so no app code runs per frame. It draws only while a view shows it.
/// </summary>
public sealed partial class LyricsBarPresenter : ObservableObject, ITimedView
{
    private readonly IDrawingTime _time;
    private ILyricsCursor? _cursor;
    private LyricDocument? _doc;
    private LyricTimelineData _timeline = LyricTimelineData.Empty;
    private ulong? _uid;
    private WordStyle _style = new(WordLight.Fills);
    private bool _showTranslation = true;
    private int _shown;
    private (int Line, int Word, bool Running, long Serial) _lastSweep = (-1, -1, false, -1);

    /// <summary>The line to show (its own view model: lit until it dims in a long pause), or null before the first line and without synced lyrics.</summary>
    [ObservableProperty]
    private LyricLineViewModel? _line;

    /// <summary>The line after it (Desktop Lyrics' second row).</summary>
    [ObservableProperty]
    private LyricLineViewModel? _next;

    [ObservableProperty]
    private bool _hasLine;

    public LyricsBarPresenter(IDrawingTime time) => _time = time;

    /// <summary>Like no sweep there is: the next one is told, whatever it is.</summary>
    private static (int Line, int Word, bool Running, long Serial) Untold => (-2, -1, false, -1);

    /// <summary>Raised when the sweep of <see cref="Line"/> changes: the word being sung, or all sung in a pause.</summary>
    public event Action<SweepState?>? SweepChanged;

    /// <summary>The sweep of <see cref="Line"/>: the word being sung, its progress and the time it has left; null when the line is lit as a whole.</summary>
    public SweepState? Sweep { get; private set; }

    /// <summary>How many views show the bar (the player bar, Desktop Lyrics); it draws while any does.</summary>
    public bool IsActive => _shown > 0 && _cursor is not null;

    /// <summary>A view starts or stops showing the bar.</summary>
    public void Show(bool shown)
    {
        _shown = Math.Max(0, _shown + (shown ? 1 : -1));
    }

    /// <summary>How the line's words light; with <see cref="WordLight.Line"/> it lights as a whole and there is no sweep.</summary>
    public WordStyle Style
    {
        get => _style;
        set
        {
            if (_style != value)
            {
                _style = value;
                _lastSweep = Untold;
            }
        }
    }

    /// <summary>Where the song is in the line: what the view draws the words that are still to come by.</summary>
    public SungMoment Moment { get; private set; }

    public bool ShowTranslation
    {
        get => _showTranslation;
        set
        {
            _showTranslation = value;
            if (Line is { } line)
            {
                line.ShowTranslation = value;
            }

            if (Next is { } next)
            {
                next.ShowTranslation = value;
            }
        }
    }

    /// <summary>
    /// Takes a new Lyrics slice (the same as Now Playing's); others than <paramref name="currentUid"/>'s are
    /// ignored, and the last song's line is gone until this one's lyrics are there.
    /// </summary>
    public void Load(LyricsState? state, ulong? currentUid)
    {
        if (currentUid is { } current && state?.Uid != current)
        {
            if (_uid != current)
            {
                Take(null);
            }

            return;
        }

        Take(state);
    }

    private void Take(LyricsState? state)
    {

        if (state is not null && state.Uid == _uid && ReferenceEquals(state.Doc, _doc))
        {
            return;
        }

        _uid = state?.Uid;
        _doc = state?.Doc;
        _timeline = state?.Timeline ?? LyricTimelineData.Empty;
        _cursor = state?.Timeline is { } t && _doc is { IsSynced: true } ? _time.CreateCursor(t) : null;
        if (_cursor is { IsEmpty: true })
        {
            _cursor = null;
        }

        Line = null;
        Next = null;
        HasLine = false;
        _lastSweep = (-1, -1, false, -1);
        SetSweep(null);
    }

    public void Render(in TimedFrame frame)
    {
        if (_cursor is null || _doc is null)
        {
            return;
        }

        var tMs = frame.PositionUs <= 0 ? 0 : (uint)Math.Min(frame.PositionUs / 1_000, uint.MaxValue);
        var bar = _cursor.Bar(tMs);
        if (bar.Line != Line?.Index)
        {
            Line = bar.Line is { } l ? Make(l) : null;
            HasLine = Line is not null;
        }

        if (Line is { } shown)
        {
            shown.IsActive = bar.Current;
            shown.Role = bar.Current ? LyricLineRole.Active : LyricLineRole.Sung;
        }

        if (bar.Next != Next?.Index)
        {
            Next = bar.Next is { } n ? Make(n) : null;
        }

        // Told again only when the word, the line, running or the anchor changes (not every wake).
        var cursor = _cursor.Cursor(tMs);
        Moment = new SungMoment(Math.Max(0, frame.PositionUs / 1_000.0), frame.IsRunning, cursor.Line != Line?.Index);
        var sweep = Style.Light == WordLight.Line || Line is not { } line ? null : SweepState.Of(line, cursor.Line == line.Index ? cursor : null, tMs, frame.IsRunning);
        var key = sweep is { } s ? (s.Line, s.Word, s.Running, frame.AnchorSerial) : (-1, -1, false, frame.AnchorSerial);
        if (key != _lastSweep)
        {
            _lastSweep = key;
            SetSweep(sweep);
        }
    }

    public long? NextChangeUs(long positionUs) =>
        _cursor?.NextChange(positionUs <= 0 ? 0 : (uint)Math.Min(positionUs / 1_000, uint.MaxValue)) is { } next ? next * 1_000L : null;

    private LyricLineViewModel Make(int index)
    {
        var doc = _doc!;
        var line = doc.Lines[index];
        var translation = doc.Track(AuxKind.Translation)?.Lines.GetValueOrDefault(line.Id)?.Text;
        return new LyricLineViewModel(index, line, translation, null, Jellyfesh.Formatting.Script.IsCjkLanguage(doc.Language) || Jellyfesh.Formatting.Script.HasCjk(line.Text), alternateVoice: false,
            index < _timeline.LineKinds.Length ? _timeline.LineKinds[index] : LyricLineKind.Words, _timeline.HeldIn(index))
        {
            // The bar's own copy, whatever Now Playing's line does.
            IsActive = true,
            Role = LyricLineRole.Active,
            ShowTranslation = _showTranslation,
            ShowRomanization = false,
        };
    }

    private void SetSweep(SweepState? sweep)
    {
        if (Sweep == sweep)
        {
            return;
        }

        Sweep = sweep;
        SweepChanged?.Invoke(sweep);
    }
}
