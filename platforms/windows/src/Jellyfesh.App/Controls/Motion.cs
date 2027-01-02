using System.Numerics;
using Jellyfesh.App.Shell;
using Jellyfesh.App.Theming;
using Jellyfesh.Drawing;
using Microsoft.UI.Composition;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Hosting;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Animation;
using Windows.Foundation;

namespace Jellyfesh.App.Controls;

/// <summary>
/// Movements on the compositor (ADR-0056): an element's Opacity, Scale and Translation go where Drawing/Movement says, on
/// its springs or along its curves, so no app code runs per frame and the element takes clicks all the while. A movement
/// that starts while another runs on the same property goes on from where that one has it, which is how one turns
/// round; a pace of "at once" sets the value.
/// </summary>
internal static class Motion
{
    /// <summary>How long a page or a section that was left stays in the picture: one that comes back meanwhile goes on from where it is.</summary>
    private static readonly TimeSpan Leaving = TimeSpan.FromMilliseconds(Movement.FadeOut);

    /// <summary>When <see cref="Swap"/> last let the element go (Environment.TickCount64).</summary>
    private static readonly DependencyProperty LeftAtProperty =
        DependencyProperty.RegisterAttached("LeftAt", typeof(long), typeof(Motion), new PropertyMetadata(long.MinValue / 2));

    /// <summary>What to do once the element has gone (<see cref="Go"/>); taken back when it comes again.</summary>
    private static readonly DependencyProperty GoneProperty =
        DependencyProperty.RegisterAttached("Gone", typeof(object), typeof(Motion), new PropertyMetadata(null));

    /// <summary>Each spring as key frames, made once: every movement of the app is on this thread's compositor.</summary>
    private static readonly Dictionary<Spring, IReadOnlyList<(float Time, float At, string Way, CompositionEasingFunction Easing)>> Springs = [];

    /// <summary>What waits for the next frame (<see cref="AfterFrame"/>).</summary>
    private static List<Action>? _afterFrame;

    /// <summary>
    /// How many times longer everything takes: more than one only while the smoke test reads how something comes and goes, on a
    /// computer without a graphics card, which draws fewer frames than a movement is long.
    /// </summary>
    internal static double Slowed { get; set; } = 1;

    /// <summary>How much moves now: what a view asks <see cref="Movement"/> with.</summary>
    public static Moving Moving => AppHost.App.Moving;

    private static Compositor Compositor => CompositionTarget.GetCompositorForCurrentThread();

    public static CompositionEasingFunction Easing(CubicBezierCurve curve) =>
        Compositor.CreateCubicBezierEasingFunction(new Vector2((float)curve.X1, (float)curve.Y1), new Vector2((float)curve.X2, (float)curve.Y2));

    // ---- one property of an element ----

    /// <summary>The element's Opacity goes to <paramref name="to"/>.</summary>
    public static void Fade(UIElement element, double to, Pace pace, int delayMs = 0)
    {
        if (pace.IsAtOnce)
        {
            element.Opacity = to;
            return;
        }

        element.StartAnimation(Number("Opacity", null, to, pace, delayMs));
    }

    /// <summary>The element's Scale goes to <paramref name="to"/>, about its CenterPoint.</summary>
    public static void Scale(UIElement element, double to, Pace pace, int delayMs = 0)
    {
        if (pace.IsAtOnce)
        {
            element.Scale = Even(to);
            return;
        }

        element.StartAnimation(Place("Scale", null, Even(to), pace, delayMs));
    }

    /// <summary>The element's Translation goes to <paramref name="to"/>.</summary>
    public static void Translate(UIElement element, Vector3 to, Pace pace, int delayMs = 0)
    {
        if (pace.IsAtOnce)
        {
            element.Translation = to;
            return;
        }

        element.StartAnimation(Place("Translation", null, to, pace, delayMs));
    }

    /// <summary>Scales about the middle of the element, as it is now.</summary>
    public static void Centre(UIElement element, double across = 0.5, double down = 0.5) =>
        element.CenterPoint = new Vector3((float)(element.ActualSize.X * across), (float)(element.ActualSize.Y * down), 0);

    // ---- something comes, or goes ----

    /// <summary>
    /// Once the next frame has been drawn. The compositor's clock runs on while a frame is made, and the first one of a page, a
    /// dialog or a menu can take longer than a whole movement: one that starts here is seen from its beginning.
    /// </summary>
    public static void AfterFrame(Action then)
    {
        if (_afterFrame is not null)
        {
            _afterFrame.Add(then);
            return;
        }

        _afterFrame = [then];
        CompositionTarget.Rendered += Drawn;

        static void Drawn(object? sender, RenderedEventArgs e)
        {
            CompositionTarget.Rendered -= Drawn;
            var all = _afterFrame ?? [];
            _afterFrame = null;
            foreach (var then in all)
            {
                try
                {
                    then();
                }
                catch (Exception failure) when (IsRefusal(failure))
                {
                    AppLog.Write("a movement did not begin", failure); // the others do
                }
            }
        }
    }

    /// <summary>WinUI does not let an element move so: one that has a RenderTransform too, one that has left the tree.</summary>
    public static bool IsRefusal(Exception failure) =>
        failure is ArgumentException or InvalidOperationException or UnauthorizedAccessException or System.Runtime.InteropServices.COMException;

    /// <summary>It is there unseen until the next frame has been drawn, and comes then. What WinUI cannot do with it leaves it where it is, whole.</summary>
    /// <remarks>
    /// WinUI leaves what has no opacity out of the picture, and an animation alone does not always have it drawn again: a dialog's sheet,
    /// which has a visual of its own for its shadow, showed only once its fade was over. So it is given its opacity first, and the
    /// movement takes it from there in the same frame. It is whole too if the movement is refused.
    /// </remarks>
    private static void AfterFrame(UIElement element, Action come)
    {
        element.Opacity = 0;
        AfterFrame(() =>
        {
            element.Opacity = 1;
            come();
        });
    }

    /// <summary>
    /// Something that has just been shown comes in from beside its place, which is <paramref name="rest"/> (a Translation it has
    /// for its shadow, say), and to the size it rests at. One that was on its way out turns round where it is.
    /// </summary>
    /// <param name="fresh">It has only now been made, with the view it is in: it is there unseen for the frame that first draws it (<see cref="AfterFrame"/>).</param>
    public static void Come(UIElement element, Passage passage, Vector3 rest = default, double size = 1, bool fresh = false)
    {
        if (fresh && !passage.Fade.IsAtOnce)
        {
            AfterFrame(element, () => Come(element, passage, rest, size));
            return;
        }

        var turns = element.GetValue(GoneProperty) is not null;
        element.SetValue(GoneProperty, null);
        if (passage.Fade.IsAtOnce)
        {
            element.Opacity = 1;
        }
        else
        {
            element.StartAnimation(Number("Opacity", turns ? null : 0, 1, passage.Fade, passage.DelayMs));
        }

        var moves = passage.Travels && (passage.X != 0 || passage.Y != 0);
        if (moves)
        {
            var from = rest + new Vector3((float)passage.X, (float)passage.Y, 0);
            element.StartAnimation(Place("Translation", turns ? null : from, rest, passage.Travel, passage.DelayMs));
        }
        else if (element.Translation != rest)
        {
            element.Translation = rest;
        }

        if (passage.Travels && passage.Scale != 1)
        {
            element.StartAnimation(Place("Scale", turns ? null : Even(passage.Scale * size), Even(size), passage.Travel, passage.DelayMs));
        }
        else if (element.Scale != Even(size))
        {
            element.Scale = Even(size);
        }
    }

    /// <summary>
    /// A small window has just been shown (the mini player, Desktop Lyrics): what is in it grows where it stands, from its
    /// middle, which a window shown for the first time knows once it is laid out.
    /// </summary>
    public static void Opens(FrameworkElement content)
    {
        var passage = Movement.WindowComes(Moving);
        if (passage.Fade.IsAtOnce)
        {
            return;
        }

        if (content.IsLoaded && content.ActualWidth > 0)
        {
            Grow();
            return;
        }

        content.Opacity = 0;
        content.Loaded += Once;

        void Once(object sender, RoutedEventArgs e)
        {
            content.Loaded -= Once;
            Grow();
        }

        void Grow()
        {
            content.Opacity = 1; // before it moves, as in AfterFrame
            Centre(content);
            Come(content, passage);
        }
    }

    /// <summary>Something goes from its place to beside it, and <paramref name="gone"/> is called when it is there, unless it came back meanwhile.</summary>
    public static void Go(UIElement element, Passage passage, Action gone, Vector3 rest = default)
    {
        if (passage.Fade.IsAtOnce)
        {
            element.SetValue(GoneProperty, null);
            gone();
            return;
        }

        var batch = Compositor.CreateScopedBatch(CompositionBatchTypes.Animation);
        element.StartAnimation(Number("Opacity", null, 0, passage.Fade, 0));
        if (passage.Travels && (passage.X != 0 || passage.Y != 0))
        {
            element.StartAnimation(Place("Translation", null, rest + new Vector3((float)passage.X, (float)passage.Y, 0), passage.Travel, 0));
        }

        if (passage.Travels && passage.Scale != 1)
        {
            element.StartAnimation(Place("Scale", null, Even(passage.Scale), passage.Travel, 0));
        }

        batch.End();
        element.SetValue(GoneProperty, batch);
        batch.Completed += (_, _) =>
        {
            if (ReferenceEquals(element.GetValue(GoneProperty), batch))
            {
                element.SetValue(GoneProperty, null);
                gone();
            }
        };
    }

    /// <summary>What shows only while something is pointed at, and goes as quickly as all that leaves.</summary>
    public static void Show(UIElement element, bool shown, Passage passage)
    {
        Fade(element, shown ? 1 : 0, shown ? passage.Fade : Movement.Leaves(Moving).Fade);
        if (passage.Scale != 1)
        {
            Centre(element);
            Scale(element, shown ? 1 : passage.Scale, passage.Travel);
        }
    }

    /// <summary>
    /// One view is about to give way to another, in the tree (a page) or by Visibility (a section). WinUI keeps what was hidden
    /// in the picture until its animation is over, without clicks, focus or a place in the layout, and the new one is
    /// there from its first frame. To be called before the change; <paramref name="centre"/> is the point of the element about
    /// which it grows, where it does.
    /// </summary>
    public static void Swap(UIElement? goes, Passage leaving, UIElement? comes, Passage coming, Vector3 centre = default)
    {
        if (goes is not null && !ReferenceEquals(goes, comes))
        {
            ElementCompositionPreview.SetIsTranslationEnabled(goes, true);
            ElementCompositionPreview.SetImplicitHideAnimation(goes, leaving.Fade.IsAtOnce ? null : Together(leaving, comes: false, turns: false, centre));
            goes.SetValue(LeftAtProperty, Environment.TickCount64);
        }

        if (comes is not null)
        {
            // Always one: what left last time is still clear when it comes back.
            var turns = Environment.TickCount64 - (long)comes.GetValue(LeftAtProperty) < Leaving.TotalMilliseconds;
            ElementCompositionPreview.SetIsTranslationEnabled(comes, true);
            ElementCompositionPreview.SetImplicitShowAnimation(comes, Together(coming, comes: true, turns, centre));
        }
    }

    /// <summary>
    /// Something that WinUI has just opened in a popup (a menu, a dialog's sheet, what dims the window) comes in, about
    /// <paramref name="centre"/>, and unseen for its first frame. To be called each time it is loaded.
    /// </summary>
    public static void Enter(UIElement element, Passage coming, Func<Vector3> centre)
    {
        if (!coming.Fade.IsAtOnce)
        {
            AfterFrame(element, Show);
            return;
        }

        try
        {
            Show();
        }
        catch (Exception failure) when (IsRefusal(failure))
        {
            AppLog.Write("something that opened is where WinUI put it", failure);
        }

        void Show()
        {
            element.CenterPoint = centre();
            Come(element, coming, new(0, 0, element.Translation.Z)); // as far in front as WinUI has put it, for its shadow
        }
    }

    /// <summary>
    /// The lyrics cascade (NowPlayingMotion.CascadeLag): the line is drawn this much lower while
    /// the list scrolls, so it starts later than the line above it. Linear between the samples.
    /// </summary>
    public static void Lag(UIElement element, IReadOnlyList<CascadeKeyframe> frames, TimeSpan duration)
    {
        if (duration <= TimeSpan.Zero || frames.Count < 2)
        {
            return;
        }

        var animation = Compositor.CreateVector3KeyFrameAnimation();
        animation.Target = "Translation";
        animation.Duration = duration;
        var linear = Compositor.CreateLinearEasingFunction();
        foreach (var frame in frames)
        {
            animation.InsertKeyFrame((float)frame.Progress, new Vector3(0, (float)frame.Offset, 0), linear);
        }

        element.StartAnimation(animation);
    }

    /// <summary>A XAML key frame on <paramref name="curve"/> (for Storyboards of layout properties).</summary>
    public static SplineDoubleKeyFrame Key(double value, TimeSpan at, CubicBezierCurve curve) => new()
    {
        KeyTime = KeyTime.FromTimeSpan(at),
        Value = value,
        KeySpline = new KeySpline { ControlPoint1 = new Point(curve.X1, curve.Y1), ControlPoint2 = new Point(curve.X2, curve.Y2) },
    };

    // ---- the animations themselves ----

    /// <summary>An animation of a number (Opacity, a part of a visual); without <paramref name="from"/> it starts where the property is.</summary>
    public static CompositionAnimation Number(string target, double? from, double to, Pace pace, int delayMs)
    {
        var along = Compositor.CreateScalarKeyFrameAnimation();
        along.Target = target;
        if (from is { } start)
        {
            along.InsertKeyFrame(0, (float)start);
        }

        if (pace.Spring is { } spring)
        {
            along.SetScalarParameter("to", (float)to);
            foreach (var (time, at, way, easing) in Along(spring))
            {
                if (from is { } known)
                {
                    along.InsertKeyFrame(time, (float)(known + ((to - known) * at)), easing);
                }
                else
                {
                    along.InsertExpressionKeyFrame(time, way, easing);
                }
            }
        }
        else
        {
            along.InsertKeyFrame(1, (float)to, Easing(Curve(pace.Curve)));
        }

        Time(along, pace, delayMs);
        return along;
    }

    /// <summary>The same of a place or a scale.</summary>
    public static CompositionAnimation Place(string target, Vector3? from, Vector3 to, Pace pace, int delayMs)
    {
        var along = Compositor.CreateVector3KeyFrameAnimation();
        along.Target = target;
        if (from is { } start)
        {
            along.InsertKeyFrame(0, start);
        }

        if (pace.Spring is { } spring)
        {
            along.SetVector3Parameter("to", to);
            foreach (var (time, at, way, easing) in Along(spring))
            {
                if (from is { } known)
                {
                    along.InsertKeyFrame(time, known + ((to - known) * at), easing);
                }
                else
                {
                    along.InsertExpressionKeyFrame(time, way, easing);
                }
            }
        }
        else
        {
            along.InsertKeyFrame(1, to, Easing(Curve(pace.Curve)));
        }

        Time(along, pace, delayMs);
        return along;
    }

    /// <summary>The same of a place or a size on a plane.</summary>
    public static CompositionAnimation Plane(Vector2 to, Pace pace)
    {
        var along = Compositor.CreateVector2KeyFrameAnimation();
        if (pace.Spring is { } spring)
        {
            along.SetVector2Parameter("to", to);
            foreach (var (time, _, way, easing) in Along(spring))
            {
                along.InsertExpressionKeyFrame(time, way, easing);
            }
        }
        else
        {
            along.InsertKeyFrame(1, to, Easing(Curve(pace.Curve)));
        }

        Time(along, pace, 0);
        return along;
    }

    /// <summary>A spring as the key frames of an animation (<see cref="Spring.Curves"/>): when, how far, the same from wherever the property is, and how it gets there.</summary>
    public static IReadOnlyList<(float Time, float At, string Way, CompositionEasingFunction Easing)> Along(Spring spring)
    {
        if (!Springs.TryGetValue(spring, out var frames))
        {
            frames = [.. spring.Curves().Select(c => (
                (float)c.Time,
                (float)c.At,
                string.Create(System.Globalization.CultureInfo.InvariantCulture, $"this.StartingValue + ((to - this.StartingValue) * {c.At:F5})"),
                c.Curve is { } curve ? Easing(curve) : (CompositionEasingFunction)Compositor.CreateLinearEasingFunction()))];
            Springs[spring] = frames;
        }

        return frames;
    }

    public static CubicBezierCurve Curve(MotionCurve curve) => curve is MotionCurve.Exit ? TokenValues.Exit : TokenValues.Fluid;

    /// <summary>What <see cref="Swap"/> gives WinUI to play: the fade, and the way there.</summary>
    private static CompositionAnimationGroup Together(Passage passage, bool comes, bool turns, Vector3 centre)
    {
        var beside = new Vector3((float)passage.X, (float)passage.Y, 0);
        var travel = passage.Travels ? passage.Travel : passage.Fade.IsAtOnce ? Pace.In(1) : passage.Fade;
        var fade = passage.Fade.IsAtOnce ? Pace.In(1) : passage.Fade;
        var both = Compositor.CreateAnimationGroup();
        both.Add(comes
            ? Number("Opacity", turns ? null : passage.Fade.IsAtOnce ? 1 : 0, 1, fade, passage.DelayMs)
            : Number("Opacity", null, 0, fade, passage.DelayMs));
        both.Add(comes
            ? Place("Translation", turns ? null : passage.Travels ? beside : Vector3.Zero, Vector3.Zero, travel, passage.DelayMs)
            : Place("Translation", null, passage.Travels ? beside : Vector3.Zero, travel, passage.DelayMs));
        if (passage.Scale != 1)
        {
            both.Add(Place("CenterPoint", centre, centre, Pace.In(1), 0));
            both.Add(comes
                ? Place("Scale", turns ? null : Even(passage.Scale), Vector3.One, travel, passage.DelayMs)
                : Place("Scale", null, Even(passage.Scale), travel, passage.DelayMs));
        }

        return both;
    }

    private static Vector3 Even(double scale) => new((float)scale, (float)scale, 1);

    private static void Time(KeyFrameAnimation animation, Pace pace, int delayMs)
    {
        animation.Duration = TimeSpan.FromMilliseconds(Math.Max(1, pace.Ends * Slowed));
        if (delayMs > 0)
        {
            animation.DelayTime = TimeSpan.FromMilliseconds(delayMs * Slowed);
            animation.DelayBehavior = AnimationDelayBehavior.SetInitialValueBeforeDelay;
        }
    }
}
