using System.Diagnostics;
using System.Runtime.InteropServices;
using Jellyfesh.App.Shell;
using Jellyfesh.App.Theming;
using Jellyfesh.Drawing;
using Microsoft.UI;
using Microsoft.UI.Composition;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Documents;
using Microsoft.UI.Xaml.Hosting;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Animation;
using Windows.Foundation;
using Windows.UI;
using Windows.UI.Text;

namespace Jellyfesh.App.Controls;

/// <summary>
/// The text of a lyric line, wherever one shows (Now Playing, the player bar, the mini player, Desktop
/// Lyrics). One text block lays it out, sung or not, so its breaks, spaces and height never change
/// (docs/ui.md, "Lyrics that stay still"); being sung is colour only. What is sung and what is still to
/// come are painted in that block (TextHighlighters, which change nothing of the layout). The word
/// being sung is left out of it and drawn by copies of the same block, one for each colour of the edge
/// (<see cref="EdgeSlice"/>): two for a sharp edge, a few for a soft one. Each copy is clipped to its side
/// of the edge, and the compositor slides the clips through the word, linearly over the time it has left
/// (Misty MOT-06), so no app code runs per frame.
/// </summary>
/// <remarks>
/// Every letter is drawn once, in one colour, by the same text engine at the same place: nothing is
/// lighter, heavier or half a pixel off while it is sung, in right-to-left text, joined words, Han and
/// Kana and at every scale of the display. Where the word stands is measured in the laid-out text
/// (TextPointer.GetCharacterRect), again when the text gets another size, type or display.
/// </remarks>
public sealed partial class SungText : Grid
{
    /// <summary>The room at the end of its row over which a line on one row fades out when it is longer than that (epx).</summary>
    private const double FadeWidth = 32;

    private static SolidColorBrush? _clear;

    private readonly TextBlock _text = Block();

    /// <summary>The text in the colours it had, over the time it takes to get its new ones.</summary>
    private readonly TextBlock _before = Block();

    /// <summary>The text and the copies of it that draw the word being sung.</summary>
    private readonly Grid _layer = new();

    private readonly List<Copy> _copies = [];
    private readonly bool _oneRow;
    private LyricText _shown = LyricText.Of(string.Empty, []);
    private Paint? _paint;
    private SweepState _sweep;
    private long _sweptAt;
    private double _edge;
    private Storyboard? _sliding;
    private Storyboard? _changing;
    private bool _waits;

    /// <summary>The characters at the end of a row that is too short for the line, and how strong each is drawn; null until measured.</summary>
    private List<(int Index, double Strength)>? _faint;

    public SungText()
    {
        _before.Visibility = Visibility.Collapsed;
        _layer.Children.Add(_text);
        Children.Add(_before);
        Children.Add(_layer);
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
            Stop();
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
            _faint = null;
            Stop();
            Settle();
            HideCopies();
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
        foreach (var block in Blocks())
        {
            block.FontSize = size;
            block.FontWeight = weight;
            block.LineHeight = lineHeight > 0 ? TextScale.Shown(size) * lineHeight : 0;
            block.LineStackingStrategy = lineHeight > 0 ? LineStackingStrategy.BlockLineHeight : LineStackingStrategy.MaxHeight;
            block.TextAlignment = alignment;
        }

        Measured();
    }

    /// <summary>The whole text in <paramref name="ink"/>, changing to it over <paramref name="change"/>.</summary>
    public void Show(Brush ink, TimeSpan change)
    {
        Become(new Paint((SolidColorBrush)ink, null, _shown.Text.Length), change);
        Draw();
    }

    /// <summary>
    /// The text sung as far as <paramref name="sweep"/> says, in <paramref name="sung"/>, the rest in
    /// <paramref name="unsung"/>; while the song runs the word being sung goes on filling.
    /// </summary>
    public void Show(SweepState sweep, Brush sung, Brush unsung, TimeSpan change)
    {
        _sweep = sweep;
        _sweptAt = Stopwatch.GetTimestamp();
        Become(new Paint((SolidColorBrush)unsung, (SolidColorBrush)sung, 0), change);
        Draw();
    }

    /// <summary>What the text is painted with: its ink, and while it is sung the colour of its first characters.</summary>
    private sealed record Paint(SolidColorBrush Ink, SolidColorBrush? Sung, int Length);

    /// <summary>A copy of the text that draws the word being sung on one side of the edge, or in a step of it.</summary>
    private sealed class Copy
    {
        public TextBlock Block { get; } = Block();

        public RectangleGeometry Side { get; } = new();

        /// <summary>Where the edge is: what the compositor moves.</summary>
        public TranslateTransform At { get; } = new();
    }

    /// <summary>A text block that only draws: screen readers read the line itself.</summary>
    private static TextBlock Block()
    {
        var block = new TextBlock { TextWrapping = TextWrapping.Wrap, IsHitTestVisible = false };
        AutomationProperties.SetAccessibilityView(block, AccessibilityView.Raw);
        return block;
    }

    private IEnumerable<TextBlock> Blocks() => _copies.Select(c => c.Block).Prepend(_before).Prepend(_text);

    // ---- colours ----

    /// <summary>
    /// Takes new colours. Over <paramref name="change"/> the text in its old ones fades out while the text in
    /// the new ones fades in at the same place: one opacity animation each, on the compositor.
    /// </summary>
    private void Become(Paint paint, TimeSpan change)
    {
        var old = _paint;
        _paint = paint;
        if (old is null || (old.Ink == paint.Ink && old.Sung == paint.Sung))
        {
            return;
        }

        Settle();
        if (change <= TimeSpan.Zero || !IsLoaded || ActualHeight <= 0)
        {
            return;
        }

        Colour(_before, old.Ink, old.Sung is { } sung ? [(new TextSpan(0, old.Length), sung)] : []);
        _before.Visibility = Visibility.Visible;
        var changing = new Storyboard();
        changing.Children.Add(Fade(_before, 1, 0, change));
        changing.Children.Add(Fade(_layer, 0, 1, change));
        changing.Completed += (_, _) =>
        {
            if (ReferenceEquals(_changing, changing))
            {
                Settle();
            }
        };
        _changing = changing;
        changing.Begin();
    }

    private static DoubleAnimationUsingKeyFrames Fade(UIElement element, double from, double to, TimeSpan duration)
    {
        var fade = new DoubleAnimationUsingKeyFrames();
        fade.KeyFrames.Add(new DiscreteDoubleKeyFrame { KeyTime = KeyTime.FromTimeSpan(TimeSpan.Zero), Value = from });
        fade.KeyFrames.Add(Motion.Key(to, duration, TokenValues.Fluid));
        Storyboard.SetTarget(fade, element);
        Storyboard.SetTargetProperty(fade, "Opacity");
        return fade;
    }

    /// <summary>The change of colours is over, or another begins: only the text as it is now shows.</summary>
    private void Settle()
    {
        _changing?.Stop();
        _changing = null;
        _before.Visibility = Visibility.Collapsed;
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

    // ---- the word being sung ----

    /// <summary>The colours, and the word being sung where the song is now.</summary>
    private void Draw()
    {
        _sliding?.Stop();
        _sliding = null;
        if (_paint is not { } paint)
        {
            return;
        }

        if (OneRow)
        {
            _faint ??= FaintEnd();
        }

        if (paint.Sung is not { } sung)
        {
            Colour(_text, paint.Ink, []);
            HideCopies();
            Wait(OneRow && _faint is null);
            return;
        }

        var sweep = _sweep.After(Stopwatch.GetElapsedTime(_sweptAt));
        var lit = _shown.Lit(sweep);
        _paint = paint with { Length = lit.Sung };
        var parts = lit.Filling is { } word ? Boxes(word) is { } boxes ? WordPart.Of(boxes) : null : [];
        if (parts is { Count: > 0 })
        {
            Colour(_text, paint.Ink, [(new TextSpan(0, lit.Sung), sung), (lit.Filling!.Value, Clear)]);
            Fill(lit.Filling.Value, parts, sweep, sung.Color, paint.Ink.Color);
        }
        else
        {
            Colour(_text, paint.Ink, [(new TextSpan(0, lit.Sung), sung)]);
            HideCopies();
        }

        // Before the text is laid out nobody knows where the word stands: drawn again as soon as it is.
        Wait(parts is null || (OneRow && _faint is null));
    }

    /// <summary>
    /// The word in each row it stands in, drawn by a copy for each slice of the edge: clipped to the slice, and the
    /// clips slide from where the edge is to where the word's part ends.
    /// </summary>
    private void Fill(TextSpan word, IReadOnlyList<WordPart> parts, SweepState sweep, Color sung, Color unsung)
    {
        var soft = _edge * _text.FontSize;
        var slices = EdgeSlice.Of(soft);
        var reach = Math.Max(ActualWidth, _text.ActualWidth) + soft + _text.FontSize;
        var sliding = new Storyboard();
        var used = 0;
        foreach (var part in parts.Select(p => p.Soft(soft)))
        {
            var (wait, duration) = part.Timing(sweep.Progress, sweep.Remaining);
            foreach (var slice in slices)
            {
                var copy = used < _copies.Count ? _copies[used] : AddCopy();
                used++;
                Colour(copy.Block, Clear, [(word, new SolidColorBrush(Mix(unsung, sung, slice.Share)))]);
                var (from, to) = (Math.Max(slice.From, -reach), Math.Min(slice.To, reach));
                if (part.IsLeftwards)
                {
                    (from, to) = (-to, -from);
                }

                copy.Side.Rect = new Rect(from, part.Top, to - from, part.Bottom - part.Top);
                copy.At.X = part.EdgeAt(sweep.Progress);
                copy.Block.Visibility = Visibility.Visible;
                if (sweep.Running && duration > TimeSpan.Zero)
                {
                    var slide = new DoubleAnimation
                    {
                        From = copy.At.X,
                        To = part.To,
                        BeginTime = wait,
                        Duration = new Duration(duration),
                        EnableDependentAnimation = false,
                    };
                    Storyboard.SetTarget(slide, copy.At);
                    Storyboard.SetTargetProperty(slide, "X");
                    sliding.Children.Add(slide);
                }
            }
        }

        foreach (var spare in _copies.Skip(used))
        {
            spare.Block.Visibility = Visibility.Collapsed;
        }

        if (sliding.Children.Count > 0)
        {
            _sliding = sliding;
            sliding.Begin();
        }
    }

    /// <summary>One more copy, in the type of the text.</summary>
    private Copy AddCopy()
    {
        if (_copies.Count == 0)
        {
            // Where two copies meet, a clip with a soft border of its own would let the ground show through.
            ElementCompositionPreview.GetElementVisual(_layer).BorderMode = CompositionBorderMode.Hard;
        }

        var copy = new Copy();
        var block = copy.Block;
        block.Text = _shown.Text;
        block.FontSize = _text.FontSize;
        block.FontWeight = _text.FontWeight;
        block.LineHeight = _text.LineHeight;
        block.LineStackingStrategy = _text.LineStackingStrategy;
        block.TextAlignment = _text.TextAlignment;
        block.TextWrapping = _text.TextWrapping;
        block.TextTrimming = _text.TextTrimming;
        // High contrast's plate behind text would hide the copies under this one.
        block.HighContrastAdjustment = ElementHighContrastAdjustment.None;
        copy.Side.Transform = copy.At;
        block.Clip = copy.Side;
        _copies.Add(copy);
        _layer.Children.Add(block);
        return copy;
    }

    private void HideCopies()
    {
        foreach (var copy in _copies)
        {
            copy.Block.Visibility = Visibility.Collapsed;
        }
    }

    /// <summary>Nothing moves any more and nothing is waited for.</summary>
    private void Stop()
    {
        _sliding?.Stop();
        _sliding = null;
        Wait(false);
    }

    private static Color Mix(Color from, Color to, double share)
    {
        byte Between(byte a, byte b) => (byte)Math.Round(a + ((b - a) * share));
        return Color.FromArgb(Between(from.A, to.A), Between(from.R, to.R), Between(from.G, to.G), Between(from.B, to.B));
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

    /// <summary>For the smoke test: where every letter stands, in the text and in each copy of it that shows, which must be the same places; null before the layout.</summary>
    internal string? LettersForSmokeTest()
    {
        var all = new TextSpan(0, _shown.Text.Length);
        string? letters = null;
        foreach (var block in _copies.Where(c => c.Block.Visibility == Visibility.Visible).Select(c => c.Block).Prepend(_text))
        {
            if (Boxes(all, block) is not { } boxes)
            {
                return null;
            }

            var here = string.Join(' ', boxes.Select(b => string.Create(System.Globalization.CultureInfo.InvariantCulture, $"{b.Leading:0.#},{b.Top:0.#}")));
            if (letters is not null && letters != here)
            {
                throw new InvalidOperationException($"a copy of \"{_shown.Text}\" is laid out in another way than the text");
            }

            letters = here;
        }

        return letters;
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
        if (_paint?.Sung is not null)
        {
            Draw();
        }
    }

    /// <summary>The theme's colours cross over in dur-4; the copies' own are mixed from them, so once that is done.</summary>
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
