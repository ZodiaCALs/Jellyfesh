using System.Collections.ObjectModel;
using CommunityToolkit.Mvvm.ComponentModel;
using Jellyfesh.Core;
using Jellyfesh.Formatting;

namespace Jellyfesh.Drawing;

/// <summary>
/// How much of a word-timed line is sung: the words before <see cref="Word"/> (every one when it is
/// past the last), and of that word <see cref="Progress"/> (0 to 1). The view sweeps it with a
/// compositor animation from there to its end over <see cref="Remaining"/> while <see cref="Running"/>,
/// so no app code runs per frame; it is told again when the word, the line or the anchor changes.
/// </summary>
public readonly record struct SweepState(int Line, int Word, float Progress, TimeSpan Remaining, bool Running)
{
    /// <summary>
    /// How much of <paramref name="line"/> is sung at <paramref name="tMs"/>, where <paramref name="cursor"/>
    /// is; null for a line without word timing, which is lit as a whole. No cursor: the line is over (a
    /// pause), however late its words are said to end.
    /// </summary>
    public static SweepState? Of(LyricLineViewModel line, LyricsCursor? cursor, uint tMs, bool running)
    {
        ArgumentNullException.ThrowIfNull(line);
        if (!line.HasWords)
        {
            return null;
        }

        if (cursor is not { } at)
        {
            return new SweepState(line.Index, line.Words.Count, 0, TimeSpan.Zero, false);
        }

        if (at.Word is not { } word || word >= line.Words.Count)
        {
            return new SweepState(line.Index, 0, 0, TimeSpan.Zero, false); // its first word is still to come
        }

        var end = line.Words[word].EndMs;
        return new SweepState(line.Index, word, at.WordProgress, TimeSpan.FromMilliseconds(end > tMs ? end - tMs : 0), running);
    }

    /// <summary>
    /// This sweep <paramref name="elapsed"/> later, for a view that has to draw it again meanwhile (the
    /// text's size or weight changed).
    /// </summary>
    public SweepState After(TimeSpan elapsed)
    {
        if (!Running || Remaining <= TimeSpan.Zero || elapsed <= TimeSpan.Zero)
        {
            return this;
        }

        var left = Remaining - elapsed;
        return left <= TimeSpan.Zero
            ? this with { Progress = 1, Remaining = TimeSpan.Zero }
            : this with { Progress = 1 - ((1 - Progress) * (float)(left / Remaining)), Remaining = left };
    }
}

/// <param name="isHeld">It is held on a long note (the core's <c>word_held</c>).</param>
public sealed class LyricWordViewModel(string text, bool joinsNext, uint startMs, uint endMs, bool isHeld = false)
{
    public string Text { get; } = text;

    public bool JoinsNext { get; } = joinsNext;

    public uint StartMs { get; } = startMs;

    public uint EndMs { get; } = endMs;

    public bool IsHeld { get; } = isHeld;
}

/// <summary>One lyric line with its translation and romanization.</summary>
public sealed partial class LyricLineViewModel : ObservableObject
{
    [ObservableProperty]
    private bool _isActive;

    /// <summary>Sung, active or still to come: its ink and scale (NowPlayingMotion).</summary>
    [ObservableProperty]
    private LyricLineRole _role;

    [ObservableProperty]
    private bool _showTranslation;

    [ObservableProperty]
    private bool _showRomanization;

    private IReadOnlyList<SungPiece>? _pieces;

    /// <param name="held">Which of the line's words are held on a long note, in their order; none when it is not known.</param>
    public LyricLineViewModel(int index, LyricLine line, string? translation, string? romanization, bool cjk, bool alternateVoice, LyricLineKind kind = LyricLineKind.Words, ReadOnlySpan<bool> held = default)
    {
        Index = index;
        Text = line.Text;
        IsInstrumental = kind == LyricLineKind.Dots;
        Shown = IsInstrumental ? LyricText.Dots : LyricText.Of(line.Text, line.Words);
        StartMs = line.StartMs;
        Translation = string.IsNullOrWhiteSpace(translation) ? null : translation;
        Romanization = string.IsNullOrWhiteSpace(romanization) ? null : romanization;
        var words = new LyricWordViewModel[line.Words.Count];
        for (var i = 0; i < words.Length; i++)
        {
            var w = line.Words[i];
            words[i] = new LyricWordViewModel(w.Text, w.JoinsNext, w.StartMs, w.EndMs, i < held.Length && held[i]);
        }

        Words = words;
        BackgroundText = line.Background.Count == 0
            ? null
            : string.Concat(line.Background.Select(w => w.JoinsNext ? w.Text : w.Text + " ")).TrimEnd();
        Direction = line.Direction;
        IsCjk = cjk;
        IsAlternateVoice = alternateVoice;
    }

    /// <summary>The line's place in the list that shows it.</summary>
    public int Index { get; }

    public string Text { get; }

    /// <summary>The line as it is drawn, sung or not: its text (an instrumental's dots) and where its words stand in it.</summary>
    public LyricText Shown { get; }

    public uint? StartMs { get; }

    public string? Translation { get; }

    public string? Romanization { get; }

    public IReadOnlyList<LyricWordViewModel> Words { get; }

    public string? BackgroundText { get; }

    public TextDirection Direction { get; }

    /// <summary>Han, Kana or Hangul: the view uses the taller CJK line height.</summary>
    public bool IsCjk { get; }

    /// <summary>A second singer in a duet: the view aligns the line to the other side.</summary>
    public bool IsAlternateVoice { get; }

    /// <summary>An instrumental the lyrics mark (<see cref="LyricLineKind.Dots"/>): shown as dots.</summary>
    public bool IsInstrumental { get; }

    public bool HasWords => Words.Count > 0;

    /// <summary>What of the line lights by itself, and when.</summary>
    public IReadOnlyList<SungPiece> Pieces => _pieces ??= Shown.Pieces(Words);

    public bool TranslationVisible => ShowTranslation && Translation is not null;

    public bool RomanizationVisible => ShowRomanization && Romanization is not null;

    partial void OnShowTranslationChanged(bool value) => OnPropertyChanged(nameof(TranslationVisible));

    partial void OnShowRomanizationChanged(bool value) => OnPropertyChanged(nameof(RomanizationVisible));
}

/// <summary>
/// The lyrics view's state. It draws when the current line or word changes (next_change), never per
/// frame: the sweep inside a word is the view's compositor animation (<see cref="SweepState"/>). Which
/// line is the current one, in the pauses too, is the core's rule (<see cref="ILyricsCursor.Place"/>).
/// </summary>
public sealed partial class LyricsPresenter : ObservableObject, ITimedView
{
    private readonly IDrawingTime _time;
    private ILyricsCursor? _timeline;
    private uint[] _starts = [];
    private int[] _rows = [];
    private LyricPlace _place;
    private LyricDocument? _doc;
    private (int Line, int Word, bool Running, long Serial) _lastSweep = NoSweep;
    private WordStyle _style = new(WordLight.Fills);
    private bool _showTranslation = true;
    private bool _showRomanization = true;

    /// <summary>The current line, an index into <see cref="Lines"/>; -1 for none (before the first line, in a long pause).</summary>
    [ObservableProperty]
    private int _activeIndex = -1;

    /// <summary>The line the view keeps at its anchor: the current one, in a pause the one sung last, before the first line that one.</summary>
    [ObservableProperty]
    private int _scrollIndex = -1;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(HasNone))]
    private bool _hasLyrics;

    /// <summary>The song's lyrics are on their way: from a busy service up to a minute after it has begun (ADR-0053).</summary>
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(HasNone))]
    private bool _isWaiting;

    [ObservableProperty]
    private bool _isSynced;

    [ObservableProperty]
    private bool _hasWordTiming;

    [ObservableProperty]
    private bool _hasTranslation;

    [ObservableProperty]
    private bool _hasRomanization;

    [ObservableProperty]
    private string? _language;

    public LyricsPresenter(IDrawingTime time) => _time = time;

    private static (int Line, int Word, bool Running, long Serial) NoSweep => (-1, -1, false, -1);

    /// <summary>Like no sweep there is: the next one is told, whatever it is.</summary>
    private static (int Line, int Word, bool Running, long Serial) Untold => (-2, -1, false, -1);

    /// <summary>The lines on show, in order: every line but those that only say when the one before them ends.</summary>
    public ObservableCollection<LyricLineViewModel> Lines { get; } = [];

    /// <summary>The song has no lyrics: known only once the core has looked.</summary>
    public bool HasNone => !HasLyrics && !IsWaiting;

    /// <summary>Raised when <see cref="Lines"/> are another song's: the view starts again at their line.</summary>
    public event Action? LinesReplaced;

    /// <summary>The track these lyrics belong to.</summary>
    public ulong? Uid { get; private set; }

    /// <summary>Set by the view while the lyrics are visible.</summary>
    public bool IsActive { get; set; }

    /// <summary>How the current line's words light; with <see cref="WordLight.Line"/> it lights as a whole and there is no sweep.</summary>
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

    /// <summary>How much of the current line is sung, or null when it is lit as a whole (line timing, Word by Word off, less motion) or there is none.</summary>
    public SweepState? Sweep { get; private set; }

    /// <summary>Where the song is in the current line: what the view draws the words that are still to come by.</summary>
    public SungMoment Moment { get; private set; }

    public event Action<SweepState?>? SweepChanged;

    public bool ShowTranslation
    {
        get => _showTranslation;
        set
        {
            _showTranslation = value;
            foreach (var line in Lines)
            {
                line.ShowTranslation = value;
            }
        }
    }

    public bool ShowRomanization
    {
        get => _showRomanization;
        set
        {
            _showRomanization = value;
            foreach (var line in Lines)
            {
                line.ShowRomanization = value;
            }
        }
    }

    /// <summary>
    /// Takes a new Lyrics slice. Lyrics for another track than <paramref name="currentUid"/> are ignored; until
    /// the slice has this one's, the last song's lines are gone and nothing says that it has none.
    /// </summary>
    public void Load(LyricsState? state, ulong? currentUid)
    {
        if (currentUid is { } current && state?.Uid != current)
        {
            if (Uid != current)
            {
                IsWaiting = true;
                Take(null);
            }

            return;
        }

        IsWaiting = false;
        Take(state);
    }

    private void Take(LyricsState? state)
    {

        if (state is not null && state.Uid == Uid && ReferenceEquals(state.Doc, _doc))
        {
            return;
        }

        Uid = state?.Uid;
        _doc = state?.Doc;
        var timeline = _doc is { IsSynced: true } ? state?.Timeline : null;
        _timeline = timeline is null ? null : _time.CreateCursor(timeline);
        _starts = timeline?.LineStarts ?? [];
        _place = default;
        Lines.Clear();
        ActiveIndex = -1;
        ScrollIndex = -1;
        _lastSweep = NoSweep;
        SetSweep(null);

        var doc = _doc;
        HasLyrics = doc is { Lines.Count: > 0 };
        IsSynced = _timeline is { IsEmpty: false };
        HasWordTiming = doc?.Timing == LyricTiming.Word;
        Language = doc?.Language;
        HasTranslation = doc?.Track(AuxKind.Translation) is { Lines.Count: > 0 };
        HasRomanization = doc?.Track(AuxKind.Romanization) is { Lines.Count: > 0 };
        AddLines(doc, timeline ?? LyricTimelineData.Empty);
        LinesReplaced?.Invoke();
    }

    public void Render(in TimedFrame frame)
    {
        if (_timeline is null)
        {
            return;
        }

        var tMs = ToMs(frame.PositionUs);
        var place = _timeline.Place(tMs);
        if (place != _place || ScrollIndex < 0)
        {
            MoveTo(place, tMs);
        }

        UpdateSweep(_timeline.Cursor(tMs), tMs, frame);
    }

    public long? NextChangeUs(long positionUs) =>
        _timeline?.NextChange(ToMs(positionUs)) is { } next ? next * 1_000L : null;

    private void AddLines(LyricDocument? doc, LyricTimelineData timeline)
    {
        var kinds = timeline.LineKinds;
        _rows = new int[doc?.Lines.Count ?? 0];
        if (doc is null)
        {
            return;
        }

        var translation = doc.Track(AuxKind.Translation);
        var romanization = doc.Track(AuxKind.Romanization);
        var cjkLanguage = Script.IsCjkLanguage(doc.Language);
        var firstAgent = doc.Lines.Select(l => l.Agent).FirstOrDefault(a => a is not null);
        for (var i = 0; i < doc.Lines.Count; i++)
        {
            var line = doc.Lines[i];
            // Lyrics without times keep their blank lines: they part the verses.
            var kind = i < kinds.Length ? kinds[i] : LyricLineKind.Words;
            _rows[i] = Lines.Count;
            if (kind == LyricLineKind.End)
            {
                continue;
            }

            Lines.Add(new LyricLineViewModel(
                Lines.Count,
                line,
                translation?.Lines.GetValueOrDefault(line.Id)?.Text,
                romanization?.Lines.GetValueOrDefault(line.Id)?.Text,
                cjkLanguage || Script.HasCjk(line.Text),
                alternateVoice: firstAgent is not null && line.Agent is not null && line.Agent != firstAgent,
                kind,
                timeline.HeldIn(i))
            {
                ShowTranslation = _showTranslation,
                ShowRomanization = _showRomanization,
            });
        }
    }

    /// <summary>The lyrics move to <paramref name="place"/>: its line is the current one, or dims in a long pause, and nothing scrolls then.</summary>
    private void MoveTo(LyricPlace place, uint tMs)
    {
        _place = place;
        var row = place.Line is { } line && line < _rows.Length ? _rows[line] : -1;
        var active = place.Current ? row : -1;
        var started = _starts.Count(s => s <= tMs);
        for (var i = 0; i < _rows.Length; i++)
        {
            // A line that is not shown has the row of the next one that is.
            if (_rows[i] < Lines.Count && (i + 1 == _rows.Length || _rows[i + 1] != _rows[i]))
            {
                Lines[_rows[i]].IsActive = _rows[i] == active;
                Lines[_rows[i]].Role = NowPlayingMotion.Role(i, place, started);
            }
        }

        ActiveIndex = active;
        ScrollIndex = row >= 0 ? row : Lines.Count > 0 ? 0 : -1;
    }

    private void UpdateSweep(LyricsCursor cursor, uint tMs, in TimedFrame frame)
    {
        Moment = new SungMoment(Math.Max(0, frame.PositionUs / 1_000.0), frame.IsRunning, cursor.Line != _place.Line);
        var sweep = Style.Light == WordLight.Line || ActiveIndex < 0 || _place.Line is not { } line
            ? null
            : SweepState.Of(Lines[ActiveIndex], cursor.Line == line ? cursor : null, tMs, frame.IsRunning);

        // Told again only when the word, the line, running or the anchor changes (not at every wake).
        var key = sweep is { } s ? (s.Line, s.Word, s.Running, frame.AnchorSerial) : NoSweep;
        if (key != _lastSweep)
        {
            _lastSweep = key;
            SetSweep(sweep);
        }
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

    private static uint ToMs(long positionUs) =>
        positionUs <= 0 ? 0 : (uint)Math.Min(positionUs / 1_000, uint.MaxValue);
}
