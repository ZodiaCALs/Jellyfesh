using System.ComponentModel;
using Jellyfesh.App.Shell;
using Jellyfesh.App.Theming;
using Jellyfesh.Core;
using Jellyfesh.Drawing;
using Microsoft.UI.Input;
using Microsoft.UI.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Automation.Provider;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Windows.Foundation;

namespace Jellyfesh.App.Controls;

/// <summary>
/// One lyric line in Now Playing (docs/ui.md, "Lyrics that stay still"; Luminous: 40 epx bold at line
/// height 1.18), with the background voice, the romanization and the translation under it. Its text is
/// a <see cref="SungText"/>, laid out once: being sung changes colours and nothing else. Lines still to
/// come are lyrics.ink-inactive (ink-50), sung ones ink-30, the current one ink-90 (or the look's
/// highlight) over ink-70 where it is still to be sung, crisp and at one size (ADR-0038 §1).
///
/// The whole line is a button that plays from it: pointed at, it brightens a step over a soft fill whose
/// room is always there (JfLyricLineStyle); the keyboard and Narrator press it as any other. A press that
/// moves is no click. A line without a time does none of this: it is text.
/// </summary>
public sealed partial class LyricLineView : Button
{
    public static readonly DependencyProperty LineProperty =
        DependencyProperty.Register(nameof(Line), typeof(LyricLineViewModel), typeof(LyricLineView), new PropertyMetadata(null, (d, e) => ((LyricLineView)d).OnLineChanged((LyricLineViewModel?)e.OldValue)));

    /// <summary>How far a click may slip before it is a drag (epx), as on the web.</summary>
    private const double Slip = 6;

    private readonly SungText _text = new();
    private readonly TextBlock _background = Under(FontWeights.SemiBold);
    private readonly TextBlock _romanization = Under(FontWeights.Medium);
    private readonly TextBlock _translation = Under(FontWeights.Medium);

    /// <summary>What stands under the line's text, in one ink.</summary>
    private readonly StackPanel _under = new() { Spacing = 4 };

    private SweepState? _sweep;
    private SungMoment _moment;
    private LyricsLook? _look;
    private bool _gradual;
    private LyricsAlign _align;
    private double _size = 30;
    private bool _pointedAt;
    private Point _pressed;
    private bool _slipped;

    public LyricLineView()
    {
        Style = (Style)Application.Current.Resources["JfLyricLineStyle"];
        _under.Children.Add(_background);
        _under.Children.Add(_romanization);
        _under.Children.Add(_translation);
        Content = new StackPanel { Spacing = 4, Children = { _text, _under } };

        // A click takes no focus, so Space goes on playing and pausing after it.
        AllowFocusOnInteraction = false;
        Click += (_, _) =>
        {
            if (!_slipped && Line?.StartMs is { } start)
            {
                PlayRequested?.Invoke(this, start);
            }
        };
    }

    /// <summary>The person chose this line: play from its start (ms).</summary>
    public event EventHandler<uint>? PlayRequested;

    public LyricLineViewModel? Line
    {
        get => (LyricLineViewModel?)GetValue(LineProperty);
        set => SetValue(LineProperty, value);
    }

    /// <summary>Gradual Change (ADR-0051): colours change slowly, and a word fills with a soft edge.</summary>
    public bool Gradual
    {
        get => _gradual;
        set
        {
            _gradual = value;
            _text.Edge = LyricsLook.Edge(value);
        }
    }

    /// <summary>It can be played from: a line of synced lyrics.</summary>
    private bool IsTimed => Line?.StartMs is not null;

    /// <summary>How long a line's colours take to change when it becomes the current one or stops being it.</summary>
    private TimeSpan Change => LyricsLook.Change(Gradual, Motion.Moving);

    /// <summary>The size of the text and where it starts: the Lyrics settings and the pane's width.</summary>
    public void SetLayout(double size, LyricsAlign align)
    {
        if (_size == size && _align == align)
        {
            return;
        }

        _size = size;
        _align = align;
        ApplyLayout();
    }

    /// <summary>The look's lyrics (ADR-0020): the lines' font and weight, and the current line's colour.</summary>
    internal void SetLook(LyricsLook look)
    {
        if (_look != look)
        {
            if (_look?.Font != look.Font)
            {
                FontFamily = new FontFamily(look.Font);
            }

            _look = look;
            ApplyLayout();
            ApplyInk(TimeSpan.Zero);
        }
    }

    /// <summary>
    /// How much of the current line is sung, and where the song is in it (LyricsPresenter.Sweep and Moment); null lights
    /// it as a whole. A line that is not the current one keeps its ink.
    /// </summary>
    public void ApplySweep(SweepState? sweep, SungMoment moment)
    {
        _sweep = sweep is { } s && s.Line == Line?.Index ? sweep : null;
        _moment = moment;
        if (Line is { IsActive: true } line)
        {
            ShowSung(line, TimeSpan.Zero);
        }
    }

    protected override AutomationPeer OnCreateAutomationPeer() => new LyricLinePeer(this);

    // ---- the pointer: a line without a time does not answer it ----

    protected override void OnPointerEntered(PointerRoutedEventArgs e)
    {
        if (!IsTimed)
        {
            return;
        }

        base.OnPointerEntered(e);
        if (e.Pointer.PointerDeviceType != PointerDeviceType.Touch)
        {
            ProtectedCursor ??= InputSystemCursor.Create(InputSystemCursorShape.Hand);
            PointAt(true);
        }
    }

    protected override void OnPointerExited(PointerRoutedEventArgs e)
    {
        base.OnPointerExited(e);
        PointAt(false);
    }

    protected override void OnPointerPressed(PointerRoutedEventArgs e)
    {
        if (!IsTimed)
        {
            return;
        }

        _pressed = e.GetCurrentPoint(null).Position;
        _slipped = false;
        base.OnPointerPressed(e);
    }

    protected override void OnPointerReleased(PointerRoutedEventArgs e)
    {
        var at = e.GetCurrentPoint(null).Position;
        _slipped = Math.Abs(at.X - _pressed.X) > Slip || Math.Abs(at.Y - _pressed.Y) > Slip;
        base.OnPointerReleased(e);
        _slipped = false;
    }

    /// <summary>As if the pointer were over the line (also for the smoke test's pictures).</summary>
    internal void PointAt(bool pointedAt)
    {
        if (_pointedAt != pointedAt)
        {
            _pointedAt = pointedAt;
            ApplyInk(TokenValues.Duration(1));
        }
    }

    /// <summary>For the smoke test: where the letters of the line stand; null before the layout.</summary>
    internal string? LayoutForSmokeTest() => _text.LettersForSmokeTest();

    /// <summary>For the smoke test: the line's own text.</summary>
    internal SungText TextForSmokeTest => _text;

    // ---- the line ----

    private static TextBlock Under(Windows.UI.Text.FontWeight weight)
    {
        var block = new TextBlock { TextWrapping = TextWrapping.Wrap, FontWeight = weight, LineStackingStrategy = LineStackingStrategy.BlockLineHeight, IsHitTestVisible = false };
        AutomationProperties.SetAccessibilityView(block, AccessibilityView.Raw);
        block.Foreground = (Brush)Application.Current.Resources["JfInk90"];
        return block;
    }

    private void OnLineChanged(LyricLineViewModel? old)
    {
        if (old is not null)
        {
            old.PropertyChanged -= OnLinePropertyChanged;
        }

        _sweep = null;
        _pointedAt = false;
        if (Line is not { } line)
        {
            return;
        }

        line.PropertyChanged += OnLinePropertyChanged;
        _text.Shown = line.Shown;
        _background.Text = line.BackgroundText ?? string.Empty;
        _translation.Text = line.Translation ?? string.Empty;
        _romanization.Text = line.Romanization ?? string.Empty;
        FlowDirection = line.Direction == TextDirection.Rtl ? FlowDirection.RightToLeft : FlowDirection.LeftToRight;
        IsTabStop = IsTimed;
        var l = AppHost.L;
        AutomationProperties.SetHelpText(this, IsTimed ? l.Get("Lyrics_PlayFromLine") : string.Empty);
        ApplyLayout();
        ShowUnder();
        ApplyInk(TimeSpan.Zero);
    }

    private void OnLinePropertyChanged(object? sender, PropertyChangedEventArgs e)
    {
        switch (e.PropertyName)
        {
            case nameof(LyricLineViewModel.IsActive):
                if (FrameworkElementAutomationPeer.FromElement(this) is { } peer && Line is { } line)
                {
                    peer.RaisePropertyChangedEvent(SelectionItemPatternIdentifiers.IsSelectedProperty, !line.IsActive, line.IsActive);
                }

                if (Line is { IsActive: true })
                {
                    ApplyInk(Change); // when it stops, its new role says what it becomes
                }

                break;
            case nameof(LyricLineViewModel.Role):
                ApplyInk(Change);
                break;
            case nameof(LyricLineViewModel.TranslationVisible) or nameof(LyricLineViewModel.RomanizationVisible):
                ShowUnder();
                break;
        }
    }

    /// <summary>What stands under the line: the background voice, and what the Lyrics settings show. Narrator reads the same.</summary>
    private void ShowUnder()
    {
        var line = Line;
        _background.Visibility = Bind.VisibleIf(line?.BackgroundText);
        _romanization.Visibility = Bind.Visible(line is { RomanizationVisible: true });
        _translation.Visibility = Bind.Visible(line is { TranslationVisible: true });
        _under.Visibility = Bind.Visible(line is not null && (line.BackgroundText is not null || line.RomanizationVisible || line.TranslationVisible));
        AutomationProperties.SetName(this, string.Join("\n", new[]
        {
            line is { IsInstrumental: true } ? AppHost.L.Get("Sorting_Instrumental") : line?.Text,
            line?.BackgroundText,
            line is { RomanizationVisible: true } ? line.Romanization : null,
            line is { TranslationVisible: true } ? line.Translation : null,
        }.Where(t => !string.IsNullOrWhiteSpace(t))));
    }

    /// <summary>The type and where the text starts; a second singer in a duet keeps to the other side when lines start at the edge.</summary>
    private void ApplyLayout()
    {
        var line = Line;
        var centre = _align == LyricsAlign.Center;
        var alignment = centre ? TextAlignment.Center : line?.IsAlternateVoice == true ? TextAlignment.End : TextAlignment.Start;

        // Han, Kana and Hangul need the taller lines.
        var height = TokenValues.Number(line?.IsCjk == true ? "Lyrics.CjkLineHeight" : "Lyrics.LineHeight");
        _text.SetType(_size, _look?.Weight ?? FontWeights.Bold, height, alignment);

        // What stands under it keeps its token sizes' ratio to the line (18 and 15 at 40).
        var share = _size / TokenValues.Number("Lyrics.LineSize");
        foreach (var (block, token) in new[] { (_background, "Translation"), (_translation, "Translation"), (_romanization, "Romanization") })
        {
            var size = Math.Round(share * TokenValues.Number($"Lyrics.{token}Size"));
            block.FontSize = size;
            block.LineHeight = TextScale.Shown(size) * TokenValues.Number($"Lyrics.{token}LineHeight");
            block.TextAlignment = alignment;
        }
    }

    /// <summary>
    /// The inks: the current line's own; ink-30 once sung, ink-50 still to come, each a step brighter while pointed
    /// at. What stands under it is ink-70 under the current line and like the line under any other.
    /// </summary>
    internal void ApplyInk(TimeSpan change)
    {
        if (Line is not { } line)
        {
            return;
        }

        var res = Application.Current.Resources;
        var ink = (SolidColorBrush)res[line.IsActive ? "JfInk70" : line.Role == LyricLineRole.Upcoming
            ? _pointedAt ? "JfInk70" : "JfInk50"
            : _pointedAt ? "JfInk50" : "JfInk30"];
        if (line.IsActive)
        {
            ShowSung(line, change);
        }
        else
        {
            _text.Show(ink, change);
        }

        // The inks are one colour in different strengths, so one opacity says which.
        var full = ((SolidColorBrush)res["JfInk90"]).Color.A;
        Motion.Fade(_under, full > 0 ? Math.Min(1f, ink.Color.A / (float)full) : 1, IsLoaded ? Pace.In((int)change.TotalMilliseconds) : Pace.AtOnce);
    }

    /// <summary>The current line: word by word, or as a whole without word timing, without Word by Word and when less is to move.</summary>
    private void ShowSung(LyricLineViewModel line, TimeSpan change)
    {
        var res = Application.Current.Resources;
        var sung = _look?.Highlight ?? (Brush)res["JfInk90"];
        var style = AppHost.App.WordStyle;
        if (line.HasWords && style.Light != WordLight.Line)
        {
            // Its first word is still to come until the sweep says more.
            var (sweep, moment) = _sweep is { } told ? (told, _moment) : (new SweepState(line.Index, 0, 0, TimeSpan.Zero, false), new SungMoment(line.Words[0].StartMs, false, false));
            _text.Show(line, sweep, moment, style, sung, (Brush)res["JfInk70"], change);
        }
        else
        {
            _text.Show(sung, change);
        }
    }

    /// <summary>
    /// The line for screen readers: a button, "Play from this line", whose current one is selected
    /// (architecture §12); text when it has no time.
    /// </summary>
    private sealed partial class LyricLinePeer(LyricLineView owner) : ButtonAutomationPeer(owner), ISelectionItemProvider
    {
        public bool IsSelected => owner.Line?.IsActive == true;

        public IRawElementProviderSimple? SelectionContainer => null;

        public void AddToSelection()
        {
        }

        public void RemoveFromSelection()
        {
        }

        public void Select()
        {
            if (owner.IsTimed)
            {
                Invoke();
            }
        }

        protected override AutomationControlType GetAutomationControlTypeCore() =>
            owner.IsTimed ? AutomationControlType.Button : AutomationControlType.Text;

        protected override string GetClassNameCore() => nameof(LyricLineView);

        protected override object? GetPatternCore(PatternInterface patternInterface) => patternInterface switch
        {
            PatternInterface.SelectionItem when owner.IsTimed => this,
            PatternInterface.Invoke when !owner.IsTimed => null,
            _ => base.GetPatternCore(patternInterface),
        };
    }
}
