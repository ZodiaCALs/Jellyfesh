using Jellyfesh.Core;

namespace Jellyfesh.Drawing;

/// <summary>What moves, once everything that has a say is heard (ADR-0056; the core's <c>jf_tokens::moving</c>).</summary>
public enum Moving
{
    /// <summary>Every change shows at once.</summary>
    Nothing,

    /// <summary>Less movement was asked for: short fades, and nothing travels.</summary>
    Fades,

    /// <summary>Short, soft movements on Misty's curves.</summary>
    Calm,

    /// <summary>Springs, and lists that come in one after another.</summary>
    Lively,
}

/// <summary>
/// A spring as Apple writes one: how long it takes to answer, in milliseconds, and how much it bounces (0 not at all,
/// 1 for ever). With a mass of 1 its stiffness is (2π / response)² and its damping ratio 1 − bounce.
/// </summary>
public readonly record struct Spring(double Response, double Bounce)
{
    /// <summary>movement.response, movement.bounce: pages, panels, sheets, rows and everything that travels.</summary>
    public static readonly Spring Standard = new(340, 0.16);

    /// <summary>movement.snappy-response, movement.snappy-bounce: small things under a finger or a pointer.</summary>
    public static readonly Spring Snappy = new(260, 0.34);

    public double Damping => 1 - Bounce;

    /// <summary>Where it is <paramref name="ms"/> after it started from rest at 0 towards 1: past 1 while it bounces.</summary>
    public double At(double ms)
    {
        if (ms <= 0)
        {
            return 0;
        }

        var omega = Math.Tau / Response;
        if (Damping >= 1)
        {
            return 1 - (Math.Exp(-omega * ms) * (1 + (omega * ms)));
        }

        var turning = omega * Math.Sqrt(1 - (Damping * Damping));
        var fading = Damping * omega;
        return 1 - (Math.Exp(-fading * ms) * (Math.Cos(turning * ms) + (fading / turning * Math.Sin(turning * ms))));
    }

    /// <summary>When it has come to rest: from then on it is within <paramref name="within"/> of its end.</summary>
    public int Settles(double within = 0.001)
    {
        var last = 0;
        for (var ms = 1; ms < 10 * Response; ms++)
        {
            if (Math.Abs(At(ms) - 1) > within)
            {
                last = ms;
            }
        }

        return last + 1;
    }

    /// <summary>
    /// The spring as key frames with a curve to each (none: straight), for the compositor. Its own springs go on by the
    /// frame and not by the time, so on a PC that is busy they come in slow motion; these are where the spring is
    /// whenever a frame is drawn, within a quarter of a hundredth of the way.
    /// </summary>
    public IReadOnlyList<(double Time, double At, CubicBezierCurve? Curve)> Curves()
    {
        var ends = Settles();
        var count = (int)Math.Ceiling(ends / 43.0);
        var step = (double)ends / count;
        var curves = new List<(double, double, CubicBezierCurve?)>(count);
        for (var i = 0; i < count; i++)
        {
            var (from, to) = (At(step * i), i == count - 1 ? 1 : At(step * (i + 1)));
            var way = to - from;

            // A cubic in the time, which has the spring's speed at both ends. Where it hardly goes anywhere a line will do.
            CubicBezierCurve? curve = Math.Abs(way) < 0.02
                ? null
                : new(1.0 / 3, Math.Clamp(Speed(step * i) * step / 3 / way, 0, 1), 2.0 / 3, Math.Clamp(1 - (Speed(step * (i + 1)) * step / 3 / way), 0, 1));
            curves.Add(((double)(i + 1) / count, to, curve));
        }

        return curves;
    }

    /// <summary>How much of its way it goes in a millisecond, <paramref name="ms"/> after its start.</summary>
    private double Speed(double ms)
    {
        var omega = Math.Tau / Response;
        if (Damping >= 1)
        {
            return Math.Exp(-omega * ms) * omega * omega * ms;
        }

        var turning = omega * Math.Sqrt(1 - (Damping * Damping));
        return Math.Exp(-Damping * omega * ms) * omega * omega / turning * Math.Sin(turning * ms);
    }
}

/// <summary>Misty's curves a movement can take (motion.ease-fluid, motion.ease-exit).</summary>
public enum MotionCurve
{
    Fluid,
    Exit,
}

/// <summary>How a thing gets where it goes: on a spring, along a curve for a time, or at once (the default).</summary>
public readonly record struct Pace
{
    /// <summary>motion.ease-fluid and motion.ease-exit.</summary>
    private static readonly CubicBezierCurve Fluid = new(0.22, 1, 0.36, 1);
    private static readonly CubicBezierCurve Exit = new(0.4, 0, 1, 1);

    private Pace(Spring? spring, int ms, MotionCurve curve) => (Spring, Ms, Curve) = (spring, ms, curve);

    public static Pace AtOnce => default;

    public Spring? Spring { get; }

    /// <summary>How long the curve takes.</summary>
    public int Ms { get; }

    public MotionCurve Curve { get; }

    public bool IsAtOnce => Spring is null && Ms <= 0;

    /// <summary>When it is over, in milliseconds.</summary>
    public int Ends => Spring?.Settles() ?? Ms;

    /// <summary>How far along it is <paramref name="ms"/> after its start: 0 there, 1 at the end, a little more while a spring bounces.</summary>
    public double At(double ms) => Spring is { } spring ? spring.At(ms)
        : Ms <= 0 || ms >= Ms ? 1
        : (Curve is MotionCurve.Exit ? Exit : Fluid).Ease(Math.Max(0, ms) / Ms);

    public static Pace On(Spring spring) => new(spring, 0, MotionCurve.Fluid);

    public static Pace In(int ms, MotionCurve curve = MotionCurve.Fluid) => new(null, ms, curve);
}

/// <summary>
/// Something that comes or goes: where beside its place it starts (or ends) and how large it is there, in epx and as a
/// share of its size, and how it gets across. It fades in (or out) on a pace of its own.
/// </summary>
/// <param name="DelayMs">How much later it starts than what it comes with.</param>
public readonly record struct Passage(double X, double Y, double Scale, Pace Travel, Pace Fade, int DelayMs = 0)
{
    /// <summary>It is there, or gone, at once.</summary>
    public static Passage AtOnce => new(0, 0, 1, Pace.AtOnce, Pace.AtOnce);

    /// <summary>It only fades.</summary>
    public static Passage Fading(Pace fade) => new(0, 0, 1, Pace.AtOnce, fade);

    public bool Travels => !Travel.IsAtOnce && (X != 0 || Y != 0 || Scale != 1);

    /// <summary>When it is over, from the start of all it comes with.</summary>
    public int Ends => DelayMs + Math.Max(Travels ? Travel.Ends : 0, Fade.Ends);
}

/// <summary>
/// Every movement of the app, for how much moves (docs/ui.md, "Movement"; ADR-0056): what comes from where, how far and how
/// fast. Views ask here and say no number of their own. The values are the token group <c>movement</c>, with <c>switching</c>
/// and <c>motion</c> for Calm (ADR-0045's lengths); a test holds them to design/tokens.json. Only opacity and transforms
/// move, and nothing waits for a movement.
/// </summary>
public static class Movement
{
    // motion.dur-0, dur-1, dur-3, dur-4.
    public const int Dur0 = 80;
    public const int Dur1 = 160;
    public const int Dur3 = 380;
    public const int Dur4 = 600;

    /// <summary>switching.page-in, -page-back, -pane, -popup, -now-playing-open, -now-playing-close: what Calm takes.</summary>
    public const int PageIn = 180;
    public const int PageBack = 120;
    public const int Pane = 120;
    public const int Popup = 180;
    public const int NowPlayingOpen = 240;
    public const int NowPlayingClose = 200;

    /// <summary>movement.fade: Lively's fade in beside a spring; full opacity comes before the movement has settled.</summary>
    public const int Fade = 140;

    /// <summary>movement.fade-out: what leaves, in both levels, on Exit.</summary>
    public const int FadeOut = 90;

    /// <summary>A number, a bar or a ring runs to its new value.</summary>
    public const int Value = 240;

    public const double PageRise = 24;
    public const double PageRiseCalm = 8;
    public const double SectionShift = 32;
    public const double SectionShiftCalm = 8;
    public const int CascadeRows = 14;
    public const int CascadeStep = 24;
    public const double CascadeRise = 16;
    public const double CascadeScale = 0.97;
    public const double DragScale = 1.03;
    public const double PressScale = 0.95;
    public const double PressScaleCalm = 0.98;
    public const double HoverLift = 4;
    public const double HoverLiftCalm = 2;
    public const double HoverScale = 1.02;
    public const double PlayScale = 0.8;
    public const double PopScale = 1.3;
    public const double UnpopScale = 0.8;
    public const double SheetScale = 0.92;
    public const double SheetScaleCalm = 0.96;
    public const double SheetRise = 16;
    public const double NoticeShift = 24;
    public const double NoticeShiftCalm = 8;
    public const double StageRise = 20;
    public const int StageStep = 40;
    public const double NowPlayingRise = 32;
    public const double NowPlayingSink = 24;
    public const double SongShift = 72;
    public const double SongScale = 0.9;
    public const double NamesShift = 12;
    public const int NamesDelay = 30;
    public const double PlayerRiseCalm = 8;
    public const double WindowScale = 0.9;

    private static readonly Pace Standard = Pace.On(Spring.Standard);
    private static readonly Pace Snappy = Pace.On(Spring.Snappy);

    /// <summary>
    /// What Settings › Appearance › Animations comes to. <paramref name="systemLess"/>: the system asks for less movement;
    /// <paramref name="systemNone"/>: its animations are turned off, as Windows' Animation Effects can be;
    /// <paramref name="reduceEffects"/>: Reduce Motion and Transparency is on.
    /// </summary>
    public static Moving Of(Animations animations, bool systemLess, bool systemNone, bool reduceEffects) => animations switch
    {
        Animations.Off => Moving.Nothing,
        _ when systemNone => Moving.Nothing,
        _ when systemLess || reduceEffects => Moving.Fades,
        Animations.Calm => Moving.Calm,
        _ => Moving.Lively,
    };

    /// <summary>Whether anything travels or changes its size.</summary>
    public static bool Travels(this Moving moving) => moving is Moving.Calm or Moving.Lively;

    /// <summary>
    /// A place chosen in the sidebar, the bar, the rail or the tabs: its page comes from below when it is
    /// <paramref name="further"/> down the list (further right in a bar), from above when it is further up; Calm always from
    /// below. So does a page opened from a row or a name, from below.
    /// </summary>
    public static Passage PlaceComes(Moving moving, bool further = true) => moving switch
    {
        Moving.Lively => new(0, further ? PageRise : -PageRise, 1, Standard, Pace.In(Fade)),
        Moving.Calm => new(0, PageRiseCalm, 1, Pace.In(PageIn), Pace.In(PageIn)),
        Moving.Fades => Passage.Fading(Less(PageIn)),
        _ => Passage.AtOnce,
    };

    /// <summary>Back: the page under the one left comes from above, in Calm in a fade.</summary>
    public static Passage BackComes(Moving moving) => moving switch
    {
        Moving.Lively => new(0, -PageRise, 1, Standard, Pace.In(Fade)),
        Moving.Calm or Moving.Fades => Passage.Fading(Pace.In(PageBack)),
        _ => Passage.AtOnce,
    };

    /// <summary>A page, a section or anything else that gives way to another.</summary>
    public static Passage Leaves(Moving moving) => moving is Moving.Nothing ? Passage.AtOnce : Passage.Fading(Pace.In(FadeOut, MotionCurve.Exit));

    /// <summary>The mark of the place or the tab chosen glides from the old one to the new one.</summary>
    public static Pace Mark(Moving moving) => moving switch
    {
        Moving.Lively => Standard,
        Moving.Calm => Pace.In(PageIn),
        _ => Pace.AtOnce,
    };

    /// <summary>
    /// A section of a panel: it comes from the side its tab is on, <paramref name="further"/> towards the end or back towards
    /// the start.
    /// </summary>
    public static Passage SectionComes(Moving moving, bool further) => moving switch
    {
        Moving.Lively => new(further ? SectionShift : -SectionShift, 0, 1, Standard, Pace.In(Fade)),
        Moving.Calm => new(further ? SectionShiftCalm : -SectionShiftCalm, 0, 1, Pace.In(Pane), Pace.In(Pane)),
        Moving.Fades => Passage.Fading(Pace.In(Pane)),
        _ => Passage.AtOnce,
    };

    /// <summary>The section left goes half as far the other way.</summary>
    public static Passage SectionLeaves(Moving moving, bool further) => moving switch
    {
        Moving.Lively => new(further ? -SectionShift / 2 : SectionShift / 2, 0, 1, Pace.In(FadeOut, MotionCurve.Exit), Pace.In(FadeOut, MotionCurve.Exit)),
        _ => Leaves(moving),
    };

    /// <summary>
    /// A list or covers shown the first time: the first screenful comes one after another, <paramref name="index"/> by
    /// index, and the rest with the last of them. Not on Back, not after Refresh and not while scrolling. Without
    /// Lively they come with the page.
    /// </summary>
    public static Passage Cascade(Moving moving, int index, bool cover) => moving is Moving.Lively
        ? new(0, CascadeRise, cover ? CascadeScale : 1, Standard, Pace.In(Fade), Math.Clamp(index, 0, CascadeRows - 1) * CascadeStep)
        : Passage.AtOnce;

    /// <summary>Rows that make room, close a gap or are sorted glide to their new places.</summary>
    public static Pace Row(Moving moving) => moving switch
    {
        Moving.Lively => Standard,
        Moving.Calm => Pace.In(PageIn),
        _ => Pace.AtOnce,
    };

    /// <summary>A row that is new in a list that shows already.</summary>
    public static Passage RowComes(Moving moving) => moving switch
    {
        Moving.Lively => new(0, 0, CascadeScale, Standard, Pace.In(Fade)),
        Moving.Calm => new(0, 0, CascadeScale, Pace.In(PageIn), Pace.In(PageIn)),
        Moving.Fades => Passage.Fading(Less(PageIn)),
        _ => Passage.AtOnce,
    };

    /// <summary>A button or a cover held down, and how it comes back when it is let go.</summary>
    public static (double Scale, Pace Pace) Press(Moving moving) => moving switch
    {
        Moving.Lively => (PressScale, Snappy),
        Moving.Calm => (PressScaleCalm, Pace.In(Dur0)),
        _ => (1, Pace.AtOnce),
    };

    /// <summary>A cover pointed at: how far it rises, how large it grows, and how.</summary>
    public static (double Lift, double Scale, Pace Pace) Hover(Moving moving) => moving switch
    {
        Moving.Lively => (HoverLift, HoverScale, Snappy),
        Moving.Calm => (HoverLiftCalm, 1, Pace.In(Dur1)),
        _ => (0, 1, Pace.AtOnce),
    };

    /// <summary>A cover's Play button while it is pointed at: it springs in.</summary>
    public static Passage PlayComes(Moving moving) => moving switch
    {
        Moving.Lively => new(0, 0, PlayScale, Snappy, Pace.In(Fade)),
        Moving.Calm or Moving.Fades => Passage.Fading(Pace.In(Dur1)),
        _ => Passage.AtOnce,
    };

    /// <summary>What a row, or a window without a frame, shows while it is pointed at: a fade, whatever moves, as the pointer crosses many of them.</summary>
    public static Passage Pointed(Moving moving) => moving is Moving.Nothing ? Passage.AtOnce : Passage.Fading(Pace.In(Dur1));

    /// <summary>
    /// A heart given, a tick, "added", "downloaded": the new shape grows to <see cref="PopScale"/> and springs back; taken
    /// away it shrinks to <see cref="UnpopScale"/> first. Without Lively the shapes crossfade.
    /// </summary>
    public static Pace Pop(Moving moving) => moving switch
    {
        Moving.Lively => Snappy,
        Moving.Calm or Moving.Fades => Pace.In(Dur1),
        _ => Pace.AtOnce,
    };

    /// <summary>Play and Pause, Shuffle, Repeat, a switch, a round mark: the shapes change into each other.</summary>
    public static Pace Turn(Moving moving) => moving switch
    {
        Moving.Lively => Snappy,
        Moving.Calm => Pace.In(Dur1),
        _ => Pace.AtOnce,
    };

    /// <summary>A menu, popover or tooltip grows out of the corner at what opened it.</summary>
    public static Passage MenuComes(Moving moving) => moving switch
    {
        Moving.Lively => new(0, 0, SheetScale, Standard, Pace.In(Fade)),
        Moving.Calm => new(0, 0, SheetScaleCalm, Pace.In(Popup), Pace.In(Popup)),
        Moving.Fades => Passage.Fading(Less(Popup)),
        _ => Passage.AtOnce,
    };

    /// <summary>A sheet or dialog in the middle of the window, which dims meanwhile.</summary>
    public static Passage SheetComes(Moving moving) => MenuComes(moving) with { Y = moving is Moving.Lively ? SheetRise : 0 };

    public static Passage SheetLeaves(Moving moving) => moving switch
    {
        Moving.Lively or Moving.Calm => new(0, 0, SheetScaleCalm, Pace.In(FadeOut, MotionCurve.Exit), Pace.In(FadeOut, MotionCurve.Exit)),
        _ => Leaves(moving),
    };

    /// <summary>A notice drops in from the edge it stands at, and goes the same way.</summary>
    public static Passage NoticeComes(Moving moving) => moving switch
    {
        Moving.Lively => new(0, -NoticeShift, 1, Snappy, Pace.In(Fade)),
        Moving.Calm => new(0, -NoticeShiftCalm, 1, Pace.In(Popup), Pace.In(Popup)),
        Moving.Fades => Passage.Fading(Less(Popup)),
        _ => Passage.AtOnce,
    };

    public static Passage NoticeLeaves(Moving moving) => moving switch
    {
        Moving.Lively or Moving.Calm => NoticeComes(moving) with { Travel = Pace.In(FadeOut, MotionCurve.Exit), Fade = Pace.In(FadeOut, MotionCurve.Exit) },
        _ => Leaves(moving),
    };

    /// <summary>
    /// A part of a page that opens from its cover, or of Now Playing that opens out of the player: names, controls, the
    /// pane, each <see cref="StageStep"/> after the one before. The cover itself travels on <see cref="Cover"/>.
    /// </summary>
    public static Passage StageComes(Moving moving, int part) => moving is Moving.Lively
        ? new(0, StageRise, 1, Standard, Pace.In(Fade), part * StageStep)
        : Passage.AtOnce;

    /// <summary>A cover that grows into the page's own or the player's into Now Playing's, and back: only Lively takes it along.</summary>
    public static Pace Cover(Moving moving) => moving is Moving.Lively ? Standard : Pace.AtOnce;

    /// <summary>Now Playing as a whole: in Lively its backdrop fades in and its parts come by themselves (<see cref="StageComes"/>).</summary>
    public static Passage NowPlayingComes(Moving moving) => moving switch
    {
        Moving.Lively => Passage.Fading(Pace.In(Fade)),
        Moving.Calm => new(0, NowPlayingRise, 1, Pace.In(NowPlayingOpen), Pace.In(NowPlayingOpen)),
        Moving.Fades => Passage.Fading(Less(NowPlayingOpen)),
        _ => Passage.AtOnce,
    };

    public static Passage NowPlayingLeaves(Moving moving) => moving switch
    {
        Moving.Calm => new(0, NowPlayingSink, 1, Pace.In(NowPlayingClose, MotionCurve.Exit), Pace.In(NowPlayingClose, MotionCurve.Exit)),
        Moving.Fades => Passage.Fading(Less(NowPlayingClose)),
        _ => Leaves(moving),
    };

    /// <summary>
    /// The next song's artwork comes from the right (<paramref name="forward"/>; Previous: from the left); the one before
    /// leaves the other way (<see cref="SongLeaves"/>). Without Lively they crossfade.
    /// </summary>
    public static Passage SongComes(Moving moving, bool forward) => moving switch
    {
        Moving.Lively => new(forward ? SongShift : -SongShift, 0, SongScale, Standard, Pace.In(Fade)),
        Moving.Calm => Passage.Fading(Pace.In(Dur3)),
        Moving.Fades => Passage.Fading(Less(Dur3)),
        _ => Passage.AtOnce,
    };

    public static Passage SongLeaves(Moving moving, bool forward) => moving switch
    {
        Moving.Lively => new(forward ? -SongShift : SongShift, 0, SongScale, Standard, Pace.In(Fade)),
        _ => SongComes(moving, forward),
    };

    /// <summary>The next song's names, a little later and less far; in the player bar its cover too.</summary>
    public static Passage NamesCome(Moving moving, bool forward) => moving is Moving.Lively
        ? new(forward ? NamesShift : -NamesShift, 0, 1, Standard, Pace.In(Fade), NamesDelay)
        : SongComes(moving, forward);

    /// <summary>The artwork rests at a smaller size while paused.</summary>
    public static Pace Paused(Moving moving) => moving switch
    {
        Moving.Lively => Standard,
        Moving.Calm => Pace.In(Dur3),
        _ => Pace.AtOnce,
    };

    /// <summary>
    /// The player when the first song starts and when the queue ends: from below the window's edge, which is
    /// <paramref name="height"/> away.
    /// </summary>
    public static Passage PlayerComes(Moving moving, double height) => moving switch
    {
        Moving.Lively => new(0, height, 1, Standard, Pace.In(Fade)),
        Moving.Calm => new(0, PlayerRiseCalm, 1, Pace.In(PageIn), Pace.In(PageIn)),
        Moving.Fades => Passage.Fading(Less(PageIn)),
        _ => Passage.AtOnce,
    };

    /// <summary>It goes back there when the queue ends.</summary>
    public static Passage PlayerLeaves(Moving moving, double height) => moving switch
    {
        Moving.Lively => new(0, height, 1, Standard, Pace.In(Fade)),
        Moving.Calm => new(0, PlayerRiseCalm, 1, Pace.In(PageIn), Pace.In(PageIn)),
        _ => Leaves(moving),
    };

    /// <summary>The mini player and Desktop Lyrics, where they stand.</summary>
    public static Passage WindowComes(Moving moving) => moving switch
    {
        Moving.Lively => new(0, 0, WindowScale, Standard, Pace.In(Fade)),
        Moving.Calm => Passage.Fading(Pace.In(PageIn)),
        Moving.Fades => Passage.Fading(Less(PageIn)),
        _ => Passage.AtOnce,
    };

    /// <summary>The lyrics glide to the next line (ADR-0059 §3): on the spring, each line further down lyrics.stagger later; together and softly; or they are there.</summary>
    public static (Pace Pace, TimeSpan Stagger) LinesGlide(Moving moving) => moving switch
    {
        Moving.Lively => (Standard, NowPlayingMotion.Stagger),
        Moving.Calm => (Pace.In(Dur3), TimeSpan.Zero),
        _ => (Pace.AtOnce, TimeSpan.Zero),
    };

    /// <summary>A number, a bar or a ring that changes runs to its new value.</summary>
    public static Pace Runs(Moving moving) => moving.Travels() ? Pace.In(Value) : Pace.AtOnce;

    /// <summary>What was loading takes the place of its placeholder.</summary>
    public static Passage Arrives(Moving moving) => moving is Moving.Nothing ? Passage.AtOnce : Passage.Fading(Pace.In(Fade));

    /// <summary>The colours of a new theme, accent or appearance, and the backdrop of the next song.</summary>
    public static Pace Colours(Moving moving) => moving switch
    {
        Moving.Lively or Moving.Calm => Pace.In(Dur4),
        Moving.Fades => Less(Dur4),
        _ => Pace.AtOnce,
    };

    /// <summary>A switch where less movement is asked for: a fade of its own length, at most dur-1 (ADR-0045).</summary>
    private static Pace Less(int ms) => Pace.In(Math.Min(ms, Dur1));
}
