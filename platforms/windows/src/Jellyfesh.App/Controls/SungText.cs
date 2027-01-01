using System.Diagnostics;
using System.Runtime.InteropServices;
using Jellyfesh.App.Shell;
using Jellyfesh.App.Theming;
using Jellyfesh.Drawing;
using Microsoft.UI;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Documents;
using Microsoft.UI.Xaml.Media;
using Windows.Foundation;
using Windows.UI;
using Windows.UI.Text;

namespace Jellyfesh.App.Controls;

/// <summary>
/// The text of a lyric line, wherever one shows (Now Playing, the player bar, the mini player, Desktop
/// Lyrics). One text block lays it out, sung or not, so its breaks, spaces and height never change
/// (docs/ui.md, "Lyrics that stay still"). At rest, or lit as a whole, that block is what shows; what is sung of a line whose words
/// light without a fill is painted in it (TextHighlighters, which change nothing of the layout). While a line's words fill,
/// <see cref="SungWords"/> draws them at the same places instead.
/// </summary>
/// <remarks>
/// Where the words stand is measured in the laid-out text (TextPointer.GetCharacterRect), again when the text gets another
/// size, type or display.
/// </remarks>
public sealed partial class SungText : Grid
{
    /// <summary>The room at the end of its row over which a line on one row fades out when it is longer than that (epx).</summary>
    private const double FadeWidth = 32;

    private static SolidColorBrush? _clear;

    /// <summary>Words cannot be drawn by themselves on this PC: they light without a fill from then on.</summary>
    private static bool _plain;

    private readonly TextBlock _text = Block();

    /// <summary>The text in the colours it had, over the time it takes to get its new ones.</summary>
    private readonly TextBlock _before = Block();

    private readonly bool _oneRow;
    private LyricText _shown = LyricText.Of(string.Empty, []);
    private Paint? _paint;
    private Singing? _singing;
    private double _edge;
    private double _size = 15;
    private FontFamily? _font;
    private bool _waits;

    /// <summary>Where the words show that are drawn by themselves, and the text they are cut from: made for the first line that needs them.</summary>
    private (Border Stage, TextBlock Letters, SungWords Words)? _words;

    /// <summary>The words drawn by themselves are what shows, not the text block.</summary>
    private bool _wordsShow;

    /// <summary>The characters at the end of a row that is too short for the line, and how strong each is drawn; null until measured.</summary>
    private List<(int Index, double Strength)>? _faint;

    public SungText()
    {
        _before.Visibility = Visibility.Collapsed;
        Children.Add(_before);
        Children.Add(_text);
        _text.SizeChanged += (_, _) => Measured();
        SizeChanged += (_, e) =>
        {
            if (OneRow)
            {
                Clip = new RectangleGeometry { Rect = new Rect(0, 0, e.NewSize.Width, Math.Max(e.NewSize.Height, 1)) };
                Measured();
            }
        };
        Loaded += (_, _) =>
        {
            XamlRoot.Changed += OnRootChanged;
            AppHost.App.ThemeChanged += OnThemeChanged;
            Measured();
        };
        Unloaded += (_, _) =>
        {
            if (XamlRoot is { } root)
            {
                root.Changed -= OnRootChanged;
            }

            AppHost.App.ThemeChanged -= OnThemeChanged;
            Wait(false);
        };
    }

    /// <summary>
    /// The line stands on one row, cut at its end: one filled word by word fades out there, any other
    /// ends with "…". Which of the two never changes while it shows.
    /// </summary>
    public bool OneRow
    {
        get => _oneRow;
        init
        {
            _oneRow = value;
            ApplyRow();
        }
    }

    /// <summary>The line (its words' places come with it). A new one shows at once, without what the last one was doing.</summary>
    public LyricText Shown
    {
        get => _shown;
        set
        {
            if (ReferenceEquals(_shown, value))
            {
                return;
            }

            _shown = value;
            _paint = null;
            _singing = null;
            _faint = null;
            Wait(false);
            ShowWords(false, Pace.AtOnce);
            _before.Visibility = Visibility.Collapsed;
            foreach (var block in Blocks())
            {
                block.Text = value.Text;
            }

            ApplyRow();
        }
    }

    /// <summary>How soft the edge between what is sung and what is to come is, in ems (lyrics.sweep-edge); 0 is sharp.</summary>
    public double Edge
    {
        get => _edge;
        set
        {
            if (_edge != value)
            {
                _edge = value;
                Draw();
            }
        }
    }

    private static SolidColorBrush Clear => _clear ??= new SolidColorBrush(Colors.Transparent);

    /// <summary>The type of the text; the line's height in ems, or 0 for the type's own.</summary>
    public void SetType(double size, FontWeight weight, double lineHeight, TextAlignment alignment)
    {
        _size = size;
        _text.FontSize = size;
        _text.FontWeight = weight;
        _text.LineHeight = lineHeight > 0 ? TextScale.Shown(size) * lineHeight : 0;
        _text.LineStackingStrategy = lineHeight > 0 ? LineStackingStrategy.BlockLineHeight : LineStackingStrategy.MaxHeight;
        _text.TextAlignment = alignment;
        foreach (var block in Blocks().Skip(1))
        {
            LikeTheText(block);
        }

        Measured();
    }

    /// <summary>The text's font, when it is not the one of what it stands in.</summary>
    public void SetFont(FontFamily font)
    {
        _font = font;
        foreach (var block in Blocks())
        {
            block.FontFamily = font;
        }

        Measured();
    }

    /// <summary>The whole text in <paramref name="ink"/>, changing to it over <paramref name="change"/>.</summary>
    public void Show(Brush ink, TimeSpan change) => Become(new Paint((SolidColorBrush)ink, null, 0), change);

    /// <summary>
    /// The line while it is sung: what is sung of it in <paramref name="sung"/>, the rest in <paramref name="unsung"/>. While the
    /// song goes on its words light by themselves; told again of what is drawn already, this does nothing.
    /// </summary>
    public void Show(LyricLineViewModel line, SweepState sweep, SungMoment moment, WordStyle style, Brush sung, Brush unsung, TimeSpan change)
    {
        var (lit, still) = ((SolidColorBrush)sung, (SolidColorBrush)unsung);
        if (style.Light != WordLight.Fills || _plain || WordMoves.HasPictures(_shown.Text))
        {
            Become(new Paint(still, lit, _shown.LitInSteps(sweep)), change);
            return;
        }

        var next = new Singing(line.Pieces, moment, Stopwatch.GetTimestamp(), sweep, style, lit, still, change);
        if (_singing is { } was)
        {
            if (was.LooksLike(next) && moment.GoesOn(was.Moment, Stopwatch.GetElapsedTime(was.Told)))
            {
                return;
            }

            // Told where the song is before it is drawn, it still takes the time it was given to change its colours.
            next = next with { Change = _wordsShow || was.Change < change ? change : was.Change };
        }

        _singing = next;
        if (_paint is null)
        {
            // A line that is sung as soon as it shows: as it is before its first word, until its words are laid out.
            _paint = new Paint(still, null, 0);
            Colour(_text, still, []);
        }

        Draw();
    }

    /// <summary>What the text block is painted with: its ink, and the colour of its first characters while they are sung without a fill.</summary>
    private sealed record Paint(SolidColorBrush Ink, SolidColorBrush? Sung, int Lit)
    {
        public IReadOnlyList<(TextSpan Characters, SolidColorBrush Ink)> Own => Sung is { } sung ? [(new TextSpan(0, Lit), sung)] : [];
    }

    /// <summary>A line whose words are drawn by themselves: as the view was last told, and when that was.</summary>
    private sealed record Singing(
        IReadOnlyList<SungPiece> Pieces, SungMoment Moment, long Told, SweepState Sweep, WordStyle Style, SolidColorBrush Sung, SolidColorBrush Unsung, TimeSpan Change)
    {
        public bool LooksLike(Singing other) => ReferenceEquals(Pieces, other.Pieces) && Style == other.Style && Sung == other.Sung && Unsung == other.Unsung;
    }

    /// <summary>A text block that only draws: screen readers read the line itself.</summary>
    private static TextBlock Block()
    {
        var block = new TextBlock { TextWrapping = TextWrapping.Wrap, IsHitTestVisible = false };
        AutomationProperties.SetAccessibilityView(block, AccessibilityView.Raw);
        return block;
    }

    /// <summary>The text first, then what has to be laid out as it is.</summary>
    private IEnumerable<TextBlock> Blocks() => _words is { } words ? [_text, _before, words.Letters] : [_text, _before];

    private void LikeTheText(TextBlock block)
    {
        if (_font is { } font)
        {
            block.FontFamily = font;
        }

        block.FontSize = _text.FontSize;
        block.FontWeight = _text.FontWeight;
        block.LineHeight = _text.LineHeight;
        block.LineStackingStrategy = _text.LineStackingStrategy;
        block.TextAlignment = _text.TextAlignment;
        block.TextWrapping = _text.TextWrapping;
        block.TextTrimming = _text.TextTrimming;
        if (_words is { } words && ReferenceEquals(block, words.Letters))
        {
            var room = SungWords.Room(TextScale.Shown(_size));
            (block.Padding, block.Margin) = (new Thickness(room), new Thickness(-room));
        }
    }

    // ---- colours ----

    /// <summary>
    /// Takes new colours. Over <paramref name="change"/> the text in its old ones, or the words that were drawn by themselves,
    /// fades out while the text in the new ones fades in at the same place: one opacity animation each, on the compositor.
    /// </summary>
    private void Become(Paint paint, TimeSpan change)
    {
        var old = _paint;
        var pace = change > TimeSpan.Zero && IsLoaded && ActualHeight > 0 ? Pace.In((int)change.TotalMilliseconds) : Pace.AtOnce;
        _paint = paint;
        _singing = null;
        if (_wordsShow)
        {
            ShowWords(false, pace);
        }
        else if (old is not null && (old.Ink != paint.Ink || old.Sung != paint.Sung))
        {
            if (pace.IsAtOnce)
            {
                _before.Visibility = Visibility.Collapsed;
                Motion.Fade(_text, 1, pace);
            }
            else
            {
                Colour(_before, old.Ink, old.Own);
                _before.Visibility = Visibility.Visible;
                _before.Opacity = 1;
                Motion.Go(_before, Passage.Fading(pace), () => _before.Visibility = Visibility.Collapsed);
                Motion.Come(_text, Passage.Fading(pace));
            }
        }

        Draw();
    }

    /// <summary>
    /// Paints <paramref name="block"/> in <paramref name="ink"/>, with some of its characters in colours of
    /// their own, and those at the end of a row that is too short for the line fainter in what they have.
    /// </summary>
    private void Colour(TextBlock block, SolidColorBrush ink, IReadOnlyList<(TextSpan Characters, SolidColorBrush Ink)> own)
    {
        block.Foreground = ink;
        block.TextHighlighters.Clear();
        foreach (var (characters, colour) in own)
        {
            Highlight(block, characters, colour);
        }

        foreach (var (index, strength) in _faint ?? [])
        {
            var colour = own.LastOrDefault(o => index >= o.Characters.Start && index < o.Characters.End).Ink ?? ink;
            var c = colour.Color;
            if (c.A > 0)
            {
                Highlight(block, new TextSpan(index, 1), new SolidColorBrush(Color.FromArgb((byte)Math.Round(c.A * strength), c.R, c.G, c.B)));
            }
        }
    }

    private static void Highlight(TextBlock block, TextSpan characters, SolidColorBrush ink)
    {
        if (characters.Length <= 0)
        {
            return;
        }

        // Without a background of its own a highlighter paints the system's yellow.
        var highlighter = new TextHighlighter { Foreground = ink, Background = Clear };
        highlighter.Ranges.Add(new TextRange { StartIndex = characters.Start, Length = characters.Length });
        block.TextHighlighters.Add(highlighter);
    }

    // ---- drawing ----

    /// <summary>The text in its colours, or its words where the song is now.</summary>
    private void Draw()
    {
        if (OneRow)
        {
            _faint ??= FaintEnd();
        }

        if (_singing is { } singing)
        {
            // Before the text is laid out nobody knows where its words stand: drawn as soon as it is.
            Wait(!DrawWords(singing));
        }
        else if (_paint is { } paint)
        {
            Colour(_text, paint.Ink, paint.Own);
            Wait(OneRow && _faint is null);
        }
    }

    /// <summary>The words by themselves; false while the text is not laid out.</summary>
    private bool DrawWords(Singing singing)
    {
        if (Boxes(new TextSpan(0, _shown.Text.Length)) is not { } boxes || (OneRow && _faint is null))
        {
            return false;
        }

        try
        {
            var words = _words ?? MakeWords();
            if (Boxes(new TextSpan(0, 1), words.Letters) is null)
            {
                return false;
            }

            var size = TextScale.Shown(_size);
            words.Words.Draw(
                singing.Pieces,
                new TextRows(_shown.Text, boxes),
                new SungWords.Look(singing.Style, singing.Sung.Color, singing.Unsung.Color, size, _edge * size, _faint ?? []),
                singing.Moment.After(Stopwatch.GetElapsedTime(singing.Told)));
            if (!_wordsShow)
            {
                ShowWords(true, singing.Change > TimeSpan.Zero ? Pace.In((int)singing.Change.TotalMilliseconds) : Pace.AtOnce);
            }

            return true;
        }
        catch (Exception e) when (e is COMException or InvalidCastException or ArgumentException)
        {
            AppLog.Write("the words of a lyric line cannot be drawn by themselves on this PC, and light without a fill", e);
            _plain = true;
            Become(new Paint(singing.Unsung, singing.Sung, _shown.LitInSteps(singing.Sweep)), TimeSpan.Zero);
            return true;
        }
    }

    private (Border Stage, TextBlock Letters, SungWords Words) MakeWords()
    {
        var letters = Block();
        letters.Text = _shown.Text;
        letters.Foreground = new SolidColorBrush(Colors.Black);

        // A text block can say where its characters stand only once somebody has asked for its own start (or it has
        // highlighters, as the text has): without this every box of it stays empty, and the words never show.
        _ = letters.ContentStart;
        // High contrast's plate behind text would be in the picture of the letters.
        letters.HighContrastAdjustment = ElementHighContrastAdjustment.None;
        var stage = new Border { IsHitTestVisible = false, Opacity = 0 };
        Children.Add(letters);
        Children.Add(stage);
        var made = (stage, letters, new SungWords(stage, letters));
        _words = made;
        LikeTheText(letters);
        return made;
    }

    /// <summary>The words drawn by themselves take the text's place, or give it back.</summary>
    private void ShowWords(bool show, Pace pace)
    {
        if (_words is not { } words)
        {
            return;
        }

        _wordsShow = show;
        if (show)
        {
            _before.Visibility = Visibility.Collapsed;
            Motion.Fade(_text, 0, pace);
            Motion.Come(words.Stage, Passage.Fading(pace));
        }
        else
        {
            Motion.Fade(_text, 1, pace);
            if (!pace.IsAtOnce)
            {
                words.Words.Leave(pace);
            }

            Motion.Go(words.Stage, Passage.Fading(pace), () =>
            {
                words.Stage.Opacity = 0;
                words.Words.Clear();
            });
        }
    }

    // ---- places ----

    /// <summary>The boxes of these characters, in the text's own coordinates (from the right edge in right-to-left text); null while it is not laid out.</summary>
    private List<CharacterBox>? Boxes(TextSpan characters, TextBlock? block = null)
    {
        block ??= _text;
        if (!IsLoaded || block.ActualHeight <= 0 || block.Inlines is not [Run run])
        {
            return null;
        }

        try
        {
            var boxes = new List<CharacterBox>(characters.Length);
            for (var i = characters.Start; i < characters.End; i++)
            {
                var leading = run.ContentStart.GetPositionAtOffset(i, LogicalDirection.Forward).GetCharacterRect(LogicalDirection.Forward);
                var trailing = run.ContentStart.GetPositionAtOffset(i + 1, LogicalDirection.Backward).GetCharacterRect(LogicalDirection.Backward);
                if (leading.IsEmpty || trailing.IsEmpty || leading.Height <= 0)
                {
                    return null;
                }

                boxes.Add(new CharacterBox(leading.X, trailing.X, leading.Y, leading.Height));
            }

            return boxes;
        }
        catch (Exception e) when (e is COMException or ArgumentException or NullReferenceException)
        {
            return null; // between two layouts
        }
    }

    /// <summary>For the smoke test: the line's words are drawn by themselves now.</summary>
    internal bool WordsShowForSmokeTest => _wordsShow;

    /// <summary>For the smoke test: where a character stands, in the line's text; null before the layout.</summary>
    internal Rect? PlaceForSmokeTest(int character) =>
        Boxes(new TextSpan(character, 1)) is [var box] ? new Rect(Math.Min(box.Leading, box.Trailing), box.Top, Math.Abs(box.Trailing - box.Leading), box.Height) : null;

    /// <summary>
    /// For the smoke test: where every letter stands; null before the layout. The text the words are cut from must have
    /// each at the same place, its room around it aside.
    /// </summary>
    internal string? LettersForSmokeTest()
    {
        var all = new TextSpan(0, _shown.Text.Length);
        if (Boxes(all) is not { Count: > 0 } boxes)
        {
            return null;
        }

        if (_wordsShow && _words is { } words)
        {
            if (Boxes(all, words.Letters) is not { } cut)
            {
                return null;
            }

            var (across, down) = (cut[0].Leading - boxes[0].Leading, cut[0].Top - boxes[0].Top);
            if (boxes.Zip(cut).Any(pair => Math.Abs(pair.Second.Leading - pair.First.Leading - across) > 0.1 || Math.Abs(pair.Second.Top - pair.First.Top - down) > 0.1))
            {
                throw new InvalidOperationException($"the letters \"{_shown.Text}\" is cut from are laid out in another way than the text");
            }
        }

        return string.Join(' ', boxes.Select(b => string.Create(System.Globalization.CultureInfo.InvariantCulture, $"{b.Leading:0.#},{b.Top:0.#}")));
    }

    /// <summary>The text has another size, type or row: its letters stand elsewhere.</summary>
    private void Measured()
    {
        _faint = null;
        Draw();
    }

    /// <summary>Draws again once the text is laid out.</summary>
    private void Wait(bool waits)
    {
        if (waits == _waits)
        {
            return;
        }

        _waits = waits;
        if (waits)
        {
            LayoutUpdated += OnLaidOut;
        }
        else
        {
            LayoutUpdated -= OnLaidOut;
        }
    }

    private void OnLaidOut(object? sender, object e)
    {
        if (_shown.Text.Length == 0 || Boxes(new TextSpan(0, 1)) is not null)
        {
            Wait(false);
            Draw();
        }
    }

    /// <summary>Another display with another scale: the text is laid out anew.</summary>
    private void OnRootChanged(XamlRoot sender, XamlRootChangedEventArgs args)
    {
        if (_singing is not null)
        {
            Draw();
        }
    }

    /// <summary>The theme's colours cross over in dur-4; the words' own are taken from them, so once that is done.</summary>
    private async void OnThemeChanged()
    {
        try
        {
            await Task.Delay(TokenValues.Duration(4) + TimeSpan.FromMilliseconds(50));
            if (IsLoaded)
            {
                Draw();
            }
        }
        catch (Exception e)
        {
            // async void: an exception would end the app.
            AppLog.Write("a lyric line could not take the theme's colours", e);
        }
    }

    // ---- a line on one row ----

    private void ApplyRow()
    {
        if (!OneRow)
        {
            return;
        }

        foreach (var block in Blocks())
        {
            block.TextWrapping = TextWrapping.NoWrap;
            block.TextTrimming = _shown.Words.Count > 0 ? TextTrimming.None : TextTrimming.CharacterEllipsis;
        }
    }

    /// <summary>
    /// The last characters that show of a line that is longer than its row: each fainter the nearer it is to the
    /// row's end, instead of cut in full ink. None for a line that fits, or that ends with "…"; null before the layout.
    /// </summary>
    private List<(int Index, double Strength)>? FaintEnd()
    {
        var width = ActualWidth;
        var length = _shown.Text.Length;
        if (_shown.Words.Count == 0 || length == 0)
        {
            return [];
        }

        if (width <= 0 || Boxes(new TextSpan(length - 1, 1)) is not [var last])
        {
            return null;
        }

        var faint = new List<(int Index, double Strength)>();
        if (Math.Max(last.Leading, last.Trailing) <= width + 0.5)
        {
            return faint;
        }

        for (var i = 0; i < length; i++)
        {
            if (Boxes(new TextSpan(i, 1)) is not [var box])
            {
                return null;
            }

            var strength = (width - ((box.Leading + box.Trailing) / 2)) / FadeWidth;
            if (strength is > 0 and < 1)
            {
                faint.Add((i, strength));
            }
        }

        return faint;
    }
}
