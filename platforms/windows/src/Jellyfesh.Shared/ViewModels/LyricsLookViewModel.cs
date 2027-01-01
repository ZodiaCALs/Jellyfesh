using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Jellyfesh.Appearance;
using Jellyfesh.Core;
using Jellyfesh.Formatting;
using Jellyfesh.Settings;

namespace Jellyfesh.ViewModels;

/// <summary>A colour for the words that are sung, as the swatches offer it; without one it is Custom Colour….</summary>
public sealed record LyricsColour(LyricsHighlight? Colour, string Name);

/// <summary>A row of the list of fonts: one of them, or the heading over those of this PC.</summary>
/// <param name="Value">The font as the setting keeps it; null for the heading.</param>
public sealed record FontRow(string Title, string? Value)
{
    public bool IsHeading => Value is null;

    /// <summary>The font the name is written in, never nothing: a heading's is the app's.</summary>
    public string Font => Value ?? string.Empty;
}

/// <summary>
/// The lyrics' own look (ADR-0059): size, font, weight, colour, the words that light one by one, and how the lines stand.
/// The lyrics' menu in Now Playing saves each change at once, Settings › Appearance › Lyrics tries it on the whole app first
/// (ADR-0046); the rest is one thing. Weight and colour are Jellyfesh Pro's: in Settings they are tried without it, and Keep asks
/// for it; in the menu its sheet opens instead, as at Vinyl's button.
/// </summary>
public sealed partial class LyricsLookViewModel : ObservableObject
{
    /// <summary>What a slider says counts this long after it was moved: the core's answers to its first steps come later than its last ones (ms).</summary>
    private const long Echoes = 700;

    private readonly ShellServices _s;
    private readonly ProViewModel _pro;
    private readonly bool _tries;
    private bool _syncing;
    private long _movedAt = long.MinValue / 2;

    /// <summary>The Lyrics Size, 60 to 200 per cent.</summary>
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(PercentText))]
    private double _percent = 100;

    /// <summary>The font in use, as the setting keeps it: blank for Same as the App, a preset's value, or a family on this PC.</summary>
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(FontTitle))]
    private string _font = string.Empty;

    /// <summary>The weight the lines are drawn in: the one chosen, else the look's.</summary>
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(WeightName))]
    private LyricsWeight _weight = LyricsWeight.Bold;

    /// <summary>The place of the colour in use among <see cref="Colours"/>; the last for one of the person's own.</summary>
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(ColourName))]
    private int _colourIndex;

    /// <summary>The person's own colour (0xRRGGBB), and what its picker opens on.</summary>
    [ObservableProperty]
    private uint _ownColour = 0xFFFFFF;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(ShowsTimesNote))]
    private bool _wordByWord = true;

    [ObservableProperty]
    private bool _wordsRise = true;

    [ObservableProperty]
    private bool _longNotesGrow = true;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(ShowsTimesNote))]
    private bool _estimateWords;

    /// <summary>Start, Centre.</summary>
    [ObservableProperty]
    private int _alignIndex;

    [ObservableProperty]
    private bool _showTranslation = true;

    [ObservableProperty]
    private bool _showRomanization = true;

    [ObservableProperty]
    private bool _gradual = true;

    /// <summary>Anything of it is not as it was made: Reset to Defaults shows.</summary>
    [ObservableProperty]
    private bool _isOwn;

    /// <summary>Weight and Colour have the Pro badge.</summary>
    [ObservableProperty]
    private bool _needsPro = true;

    /// <summary>The song's lyrics have times for their lines only.</summary>
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(ShowsTimesNote))]
    private bool _hasLineTimesOnly;

    /// <param name="tries">In Settings: changes are tried, and saved by Keep.</param>
    public LyricsLookViewModel(ShellServices services, ProViewModel pro, bool tries)
    {
        ArgumentNullException.ThrowIfNull(services);
        ArgumentNullException.ThrowIfNull(pro);
        (_s, _pro, _tries) = (services, pro, tries);
        var l = services.L;
        Presets =
        [
            new(string.Empty, l.Get("LyricsLook_SameFont")),
            new("system", l.Get("Font_System")),
            new("rounded", l.Get("Font_Rounded")),
            new("serif", l.Get("Font_Serif")),
            new("mono", l.Get("Font_Monospaced")),
        ];
        Colours =
        [
            new(new LyricsHighlight.Artwork(), l.Get("LyricsLook_Artwork")),
            new(new LyricsHighlight.Accent(), l.Get("LyricsLook_Accent")),
            new(new LyricsHighlight.Custom(0xFFFFFF), l.Get("LyricsLook_White")),
            new(new LyricsHighlight.Custom(0xFF5A5F), l.Get("Accent_Red")),
            new(new LyricsHighlight.Custom(0xFF9F0A), l.Get("Accent_Orange")),
            new(new LyricsHighlight.Custom(0xFFD60A), l.Get("LyricsLook_Yellow")),
            new(new LyricsHighlight.Custom(0x30D158), l.Get("Accent_Green")),
            new(new LyricsHighlight.Custom(0x64D2FF), l.Get("Accent_Cyan")),
            new(new LyricsHighlight.Custom(0x5E9EFF), l.Get("Accent_Blue")),
            new(new LyricsHighlight.Custom(0xBF5AF2), l.Get("Accent_Violet")),
            new(null, l.Get("LyricsLook_OwnColour")),
        ];
        WeightNames = [.. Weights.Select(w => l.Get($"Weight_{w}"))];
    }

    public static IReadOnlyList<LyricsWeight> Weights { get; } = [LyricsWeight.Regular, LyricsWeight.Medium, LyricsWeight.Semibold, LyricsWeight.Bold, LyricsWeight.Heavy];

    /// <summary>What they are called, in the order of <see cref="Weights"/>.</summary>
    public IReadOnlyList<string> WeightNames { get; }

    public IReadOnlyList<LyricsColour> Colours { get; }

    /// <summary>The fonts before those of this PC: the app's own, then the typefaces.</summary>
    public IReadOnlyList<SettingChoice> Presets { get; }

    public string PercentText => _s.L.Format("Appearance_TransparencyValue", (int)Math.Round(Percent));

    public string FontTitle => FontChoices.Title(Font, Presets);

    public string WeightName => WeightNames[Math.Max(0, Weights.ToList().IndexOf(Weight))];

    public string ColourName => Colours[Math.Clamp(ColourIndex, 0, Colours.Count - 1)].Name;

    /// <summary>"This song’s lyrics have times for lines only.", over the switch that helps.</summary>
    public bool ShowsTimesNote => WordByWord && HasLineTimesOnly && !EstimateWords;

    /// <summary>The list of fonts: the presets, then this PC's families under their heading; what a search finds of them.</summary>
    public IReadOnlyList<FontRow> Fonts(IEnumerable<string> installed, string query)
    {
        ArgumentNullException.ThrowIfNull(installed);
        var found = FontChoices.Suggestions(Presets, installed, query).Select(f => new FontRow(f.Title, f.Value)).ToList();
        var first = found.FindIndex(f => Presets.All(p => p.Value != f.Value));
        if (first >= 0)
        {
            found.Insert(first, new FontRow(_s.L.Get("Font_OnThisDevice"), null));
        }

        return found;
    }

    /// <summary>The core's state as it is now: the settings (the tried ones during a trial), what they come to, and the song's lyrics.</summary>
    public void Follow(CoreSnapshot state)
    {
        ArgumentNullException.ThrowIfNull(state);
        var (s, look) = (state.Settings, state.Look);
        _syncing = true;
        try
        {
            if (Environment.TickCount64 - _movedAt > Echoes)
            {
                Percent = LyricsSizes.Percent(s.LyricsScale);
            }

            Font = s.LyricsFont ?? string.Empty;
            Weight = look.LyricsWeight;
            ColourIndex = PlaceOf(look.LyricsHighlight);
            if (look.LyricsHighlight is LyricsHighlight.Custom { Rgb: var own } && ColourIndex == Colours.Count - 1)
            {
                OwnColour = own;
            }

            WordByWord = s.WordByWord;
            WordsRise = s.WordRise;
            LongNotesGrow = s.WordGrow;
            EstimateWords = s.WordEstimate;
            AlignIndex = s.LyricsAlign == LyricsAlign.Center ? 1 : 0;
            ShowTranslation = s.ShowTranslation;
            ShowRomanization = s.ShowRomanization;
            Gradual = s.LyricsGradual;
            IsOwn = Made(s) != s;
            NeedsPro = !state.Pro.Active;
            HasLineTimesOnly = state.Lyrics is { Doc.Timing: LyricTiming.Line, Estimated: false };
        }
        finally
        {
            _syncing = false;
        }
    }

    public void ChooseFont(string font) => Change(s => s with { LyricsFont = font.Length > 0 ? font : null });

    /// <summary>A weight was chosen. Without Jellyfesh Pro the menu's keeps the one there is.</summary>
    public void ChooseWeight(LyricsWeight weight)
    {
        if (!_syncing && weight != Weight && !ChangeWithPro(s => s with { LyricsWeight = weight }))
        {
            OnPropertyChanged(nameof(Weight)); // the choice goes back to it
        }
    }

    /// <summary>A swatch was chosen: its colour, or the person's own as it was the last time.</summary>
    public void ChooseColour(int index)
    {
        if (!_syncing && index >= 0 && index < Colours.Count && index != ColourIndex
            && !ChangeWithPro(s => s with { LyricsColour = Colours[index].Colour ?? new LyricsHighlight.Custom(OwnColour) }))
        {
            OnPropertyChanged(nameof(ColourIndex));
        }
    }

    /// <summary>A colour of the person's own, as its picker is moved.</summary>
    public void ChooseOwnColour(uint rgb)
    {
        if (!_syncing && rgb != OwnColour && ChangeWithPro(s => s with { LyricsColour = new LyricsHighlight.Custom(rgb) }))
        {
            OwnColour = rgb;
        }
    }

    /// <summary>Whether a weight or a colour can be chosen here; else the Pro sheet has opened.</summary>
    public bool MayChooseWithPro() => _tries || _pro.Require(() => { });

    /// <summary>A double click on the size's slider: 100 per cent.</summary>
    public void ResetSize() => Percent = 100;

    /// <summary>Reset to Defaults: every setting of the lyrics' look as it was made.</summary>
    [RelayCommand]
    private void Reset()
    {
        _movedAt = long.MinValue / 2;
        Change(Made);
    }

    partial void OnPercentChanged(double value)
    {
        if (!_syncing)
        {
            _movedAt = Environment.TickCount64;
            Change(s => s with { LyricsScale = LyricsSizes.Scale(value) });
        }
    }

    partial void OnWordByWordChanged(bool value) => Change(s => s with { WordByWord = value });

    partial void OnWordsRiseChanged(bool value) => Change(s => s with { WordRise = value });

    partial void OnLongNotesGrowChanged(bool value) => Change(s => s with { WordGrow = value });

    partial void OnEstimateWordsChanged(bool value) => Change(s => s with { WordEstimate = value });

    partial void OnAlignIndexChanged(int value) => Change(s => s with { LyricsAlign = value == 1 ? LyricsAlign.Center : LyricsAlign.Start });

    partial void OnShowTranslationChanged(bool value) => Change(s => s with { ShowTranslation = value });

    partial void OnShowRomanizationChanged(bool value) => Change(s => s with { ShowRomanization = value });

    partial void OnGradualChanged(bool value) => Change(s => s with { LyricsGradual = value });

    /// <summary>These settings with the lyrics' look as it was made.</summary>
    private static AppSettings Made(AppSettings s)
    {
        var made = AppSettings.Default;
        return s with
        {
            LyricsScale = made.LyricsScale,
            LyricsFont = made.LyricsFont,
            LyricsWeight = made.LyricsWeight,
            LyricsColour = made.LyricsColour,
            WordByWord = made.WordByWord,
            WordRise = made.WordRise,
            WordGrow = made.WordGrow,
            WordEstimate = made.WordEstimate,
            LyricsAlign = made.LyricsAlign,
            ShowTranslation = made.ShowTranslation,
            ShowRomanization = made.ShowRomanization,
            LyricsGradual = made.LyricsGradual,
        };
    }

    private int PlaceOf(LyricsHighlight colour)
    {
        var place = Colours.ToList().FindIndex(c => c.Colour == colour);
        return place >= 0 ? place : Colours.Count - 1;
    }

    private bool ChangeWithPro(Func<AppSettings, AppSettings> edit)
    {
        if (!MayChooseWithPro())
        {
            return false;
        }

        Change(edit);
        return true;
    }

    private void Change(Func<AppSettings, AppSettings> edit)
    {
        if (_syncing)
        {
            return;
        }

        // The settings the core shows during a trial hold what was tried before, so the tries add up.
        var next = edit(_s.Hub.State.Settings);
        _s.Send(_tries ? new CoreCommand.TrySettings(next) : new CoreCommand.SetSettings(next));
    }
}
