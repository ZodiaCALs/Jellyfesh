using System.Numerics;
using Jellyfesh.Drawing;
using Microsoft.UI.Composition;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Hosting;
using Windows.UI;

namespace Jellyfesh.App.Controls;

/// <summary>
/// The words of the line that is sung, each drawn by itself (ADR-0059): it fills from its start to its end, goes up as it
/// begins, and the letters of a long note swell one after another. All that the line has still to do is given to the
/// compositor at once, with the times at which it is to start, so no app code runs per frame, nor for each word.
/// </summary>
/// <remarks>
/// The words are cut out of one picture of the line's letters and coloured in. WinUI draws that picture as it draws the
/// text, at the display's own scale (TextBlock.GetAlphaMask), so a word at rest is what the text has there, pixel for pixel.
/// Each has its room up to halfway to what stands beside it (<see cref="TextRows"/>) and is moved and scaled as a whole:
/// no letter is laid out again, so none moves another.
/// </remarks>
internal sealed class SungWords
{
    private readonly FrameworkElement _host;
    private readonly TextBlock _letters;
    private readonly Compositor _compositor;
    private readonly ContainerVisual _line;
    private readonly List<ContainerVisual> _words = [];

    /// <summary>All that was made for the line as it is drawn, to be given back with it.</summary>
    private readonly List<IDisposable> _made = [];

    private CompositionSurfaceBrush? _picture;

    /// <param name="host">Where the words show: an element over the text, of its place and size.</param>
    /// <param name="letters">The text once more, in full ink, unseen, with <see cref="Room"/> around it.</param>
    public SungWords(FrameworkElement host, TextBlock letters)
    {
        (_host, _letters) = (host, letters);
        _compositor = ElementCompositionPreview.GetElementVisual(host).Compositor;
        _line = _compositor.CreateContainerVisual();

        // Two words that join are cut at one place: with a soft border each, the ground would show through there.
        _line.BorderMode = CompositionBorderMode.Hard;
        ElementCompositionPreview.SetElementChildVisual(host, _line);

        // Unseen for the compositor alone: to XAML it is there, and so its picture is kept up to date.
        ElementCompositionPreview.GetElementVisual(letters).Opacity = 0;
    }

    /// <summary>What a line is drawn with.</summary>
    /// <param name="Size">The type's size, in epx.</param>
    /// <param name="Edge">How wide the gradient between what is sung and what is to come is, in epx; 0 for a sharp edge.</param>
    /// <param name="Faint">The characters at the end of a row that is too short for the line, in order, and how strong each is; what comes after them does not show.</param>
    public sealed record Look(WordStyle Style, Color Sung, Color Unsung, double Size, double Edge, IReadOnlyList<(int Index, double Strength)> Faint);

    /// <summary>The line's picture as the words are cut from it: its size and the display's scale, with the room around the text in it.</summary>
    private readonly record struct Page(Vector2 Size, float Room, float Scale, Look Look)
    {
        /// <summary>A place in the text, in the picture and on a whole pixel.</summary>
        public float Across(double place) => At(place, Size.X);

        public float Down(double place) => At(place, Size.Y);

        private float At(double place, float most) => (float)Math.Clamp(Math.Round((place + Room) * Scale) / Scale, 0, most);
    }

    /// <summary>Room around the text in its picture, for what letters have outside their boxes and lines: whole pixels at every scale Windows has (epx).</summary>
    public static double Room(double size) => Math.Ceiling(size * 0.35 / 4) * 4;

    /// <summary>Draws the line's words where the song is now, and all they still do while it goes on.</summary>
    public void Draw(IReadOnlyList<SungPiece> pieces, TextRows rows, Look look, SungMoment now)
    {
        Clear();
        var scale = (float)(_host.XamlRoot?.RasterizationScale ?? 1);
        var room = (float)Room(look.Size);
        var page = new Page(_letters.ActualSize, room, scale, look);
        _line.Offset = new Vector3(-room, -room, 0);
        if (_picture is null)
        {
            // The picture has the display's pixels: each of them stands for its own again.
            _picture = (CompositionSurfaceBrush)_letters.GetAlphaMask();
            _picture.Stretch = CompositionStretch.None;
            (_picture.HorizontalAlignmentRatio, _picture.VerticalAlignmentRatio) = (0, 0);
        }

        _picture.Scale = new Vector2(1 / scale);

        // Up by a whole number of pixels, so that a word that is up is as crisp as one that is not.
        var up = look.Style.Rises ? (float)(Math.Max(1, Math.Round(WordMoves.RiseBy * look.Size * scale)) / scale) : 0;
        foreach (var piece in pieces)
        {
            var word = _compositor.CreateContainerVisual();
            _words.Add(word);
            _line.Children.InsertAtTop(word);
            var swells = piece.IsHeld && look.Style.Grows && !now.Over && piece.ToMs > now.AtMs;
            foreach (var part in rows.Parts(piece.Characters))
            {
                var ink = Ink(page, piece, part.Way.Soft(look.Edge), now);
                if (swells)
                {
                    Letters(page, word, piece, rows, part, ink, now);
                }
                else
                {
                    Whole(page, word, rows, part, ink);
                }
            }

            if (up > 0)
            {
                Rise(word, piece, up, now);
            }
        }
    }

    /// <summary>The line stops being the current one: its words come down while it takes the colours it has from then on.</summary>
    public void Leave(Pace pace)
    {
        foreach (var word in _words)
        {
            word.StartAnimation("Offset.Y", Motion.Number("Offset.Y", null, 0, pace, 0));
        }
    }

    public void Clear()
    {
        _line.Children.RemoveAll();
        foreach (var made in _made.Concat(_words))
        {
            made.Dispose();
        }

        _made.Clear();
        _words.Clear();
    }

    // ---- what a word is made of ----

    /// <summary>The colour of a word's part in a row: what is sung, what is to come, or the edge between the two that goes through it in its time.</summary>
    private CompositionBrush Ink(Page page, SungPiece piece, WordPart way, SungMoment now)
    {
        var progress = now.Over ? 1 : piece.ProgressAt(now.AtMs);
        if (progress >= 1 || (progress <= 0 && !now.Running))
        {
            return Made(_compositor.CreateColorBrush(progress >= 1 ? page.Look.Sung : page.Look.Unsung));
        }

        var gradient = Made(_compositor.CreateLinearGradientBrush());
        gradient.ColorStops.Add(Made(_compositor.CreateColorGradientStop(0, page.Look.Sung)));
        gradient.ColorStops.Add(Made(_compositor.CreateColorGradientStop(1, page.Look.Unsung)));

        // A gradient's ends are shares of what it is painted on.
        (Vector2 Sung, Vector2 ToCome) At(double edge)
        {
            var (sung, toCome) = way.Gradient(edge, page.Look.Edge, 1 / page.Scale);
            return (new((float)((sung + page.Room) / page.Size.X), 0), new((float)((toCome + page.Room) / page.Size.X), 0));
        }

        (gradient.StartPoint, gradient.EndPoint) = At(way.EdgeAt(progress));
        var starts = Math.Max(0, piece.FromMs - now.AtMs);
        var (wait, takes) = way.Timing(progress, TimeSpan.FromMilliseconds(piece.ToMs - Math.Max(piece.FromMs, now.AtMs)));
        if (now.Running && takes > TimeSpan.Zero)
        {
            var (sung, toCome) = At(way.To);
            foreach (var (end, to) in new[] { ("StartPoint", sung), ("EndPoint", toCome) })
            {
                var going = Made(_compositor.CreateVector2KeyFrameAnimation());
                going.InsertKeyFrame(1, to, Made(_compositor.CreateLinearEasingFunction()));
                going.Duration = takes;
                going.DelayTime = wait + TimeSpan.FromMilliseconds(starts);
                gradient.StartAnimation(end, going);
            }
        }

        return gradient;
    }

    /// <summary>A word's part in a row as one piece; where the row is too short for the line, the characters at its end one by one, each fainter.</summary>
    private void Whole(Page page, ContainerVisual word, TextRows rows, PlacedPart part, CompositionBrush ink)
    {
        var faint = page.Look.Faint;
        if (faint.Count == 0 || part.Characters.End <= faint[0].Index)
        {
            Cut(page, word, part.Room, ink);
            return;
        }

        if (part.Characters.Start < faint[0].Index)
        {
            Cut(page, word, rows.Parts(part.Characters with { Length = faint[0].Index - part.Characters.Start })[0].Room, ink);
        }

        foreach (var (index, strength) in faint.Where(f => f.Index >= part.Characters.Start && f.Index < part.Characters.End))
        {
            foreach (var character in rows.Parts(new TextSpan(index, 1)))
            {
                Cut(page, word, character.Room, ink).Opacity = (float)strength;
            }
        }
    }

    /// <summary>The letters of a long note in one row, each in its own room, swelling about its middle in its turn.</summary>
    private void Letters(Page page, ContainerVisual word, SungPiece piece, TextRows rows, PlacedPart part, CompositionBrush ink, SungMoment now)
    {
        var letters = WordMoves.Letters(_letters.Text, piece.Characters);
        for (var i = 0; i < letters.Count; i++)
        {
            if (letters[i].Start < part.Characters.Start || letters[i].Start >= part.Characters.End || rows.Parts(letters[i]) is not [var placed, ..])
            {
                continue;
            }

            var letter = Cut(page, word, placed.Room, ink);
            var faint = page.Look.Faint;
            if (faint.Count > 0 && letters[i].Start >= faint[0].Index)
            {
                letter.Opacity = (float)faint.FirstOrDefault(f => f.Index == letters[i].Start).Strength;
            }

            letter.CenterPoint = new Vector3((float)((placed.Way.From + placed.Way.To) / 2) + page.Room, (float)placed.Middle + page.Room, 0);
            var way = now.Running ? piece.Swell(now.AtMs, i, letters.Count) : WordPath.Still(WordMoves.Swell(i, letters.Count, piece.ProgressAt(now.AtMs)));
            letter.Scale = Size(way.Values[0]);
            if (!way.Stays)
            {
                var swelling = Made(_compositor.CreateVector3KeyFrameAnimation());
                Along(swelling, way, (at, value, straight) => swelling.InsertKeyFrame(at, Size(value), straight));
                letter.StartAnimation("Scale", swelling);
            }
        }

        static Vector3 Size(double swell) => new(new Vector2((float)(1 + (WordMoves.SwellBy * swell))), 1);
    }

    /// <summary>The word goes up as it begins, and is up from then on.</summary>
    private void Rise(ContainerVisual word, SungPiece piece, float up, SungMoment now)
    {
        var way = now.Over ? WordPath.Still(1) : now.Running ? piece.Rise(now.AtMs) : WordPath.Still(piece.RiseAt(now.AtMs));
        word.Offset = new Vector3(0, -up * (float)way.Values[0], 0);
        if (!way.Stays)
        {
            var rising = Made(_compositor.CreateScalarKeyFrameAnimation());
            Along(rising, way, (at, value, straight) => rising.InsertKeyFrame(at, -up * (float)value, straight));
            word.StartAnimation("Offset.Y", rising);
        }
    }

    /// <summary>A piece of the picture in this ink: as large as the picture, and cut down to its room.</summary>
    private SpriteVisual Cut(Page page, ContainerVisual word, TextRoom room, CompositionBrush ink)
    {
        var brush = Made(_compositor.CreateMaskBrush());
        (brush.Source, brush.Mask) = (ink, _picture);
        var piece = Made(_compositor.CreateSpriteVisual());
        piece.Size = page.Size;
        piece.Brush = brush;
        piece.Clip = Made(_compositor.CreateInsetClip(
            page.Across(room.Left), page.Down(room.Top), page.Size.X - page.Across(room.Right), page.Size.Y - page.Down(room.Bottom)));
        word.Children.InsertAtTop(piece);
        return piece;
    }

    private void Along(KeyFrameAnimation animation, WordPath way, Action<float, double, CompositionEasingFunction> insert)
    {
        var straight = Made(_compositor.CreateLinearEasingFunction());
        for (var i = 0; i < way.Values.Count; i++)
        {
            insert((float)i / (way.Values.Count - 1), way.Values[i], straight);
        }

        animation.Duration = TimeSpan.FromMilliseconds(Math.Max(1, way.TakesMs));
        animation.DelayTime = TimeSpan.FromMilliseconds(way.WaitMs);
    }

    private T Made<T>(T made)
        where T : IDisposable
    {
        _made.Add(made);
        return made;
    }
}
