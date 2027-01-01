using System.Numerics;
using Jellyfesh.Drawing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Media;

namespace Jellyfesh.App.Controls;

/// <summary>
/// A heart given, or a mark that something is done (ADR-0056): the new shape grows past its size and springs back, and one
/// taken away shrinks first. Only for what the person has just done: a heart that shows because another song plays, or a
/// row that is scrolled in, is simply there.
/// </summary>
internal static class Pop
{
    /// <summary>How quickly it is at its largest (or smallest), before the spring takes it back.</summary>
    private const int Out = Movement.Dur0;

    public static void Play(FrameworkElement icon, bool given)
    {
        var pace = Movement.Pop(Motion.Moving);
        if (pace.IsAtOnce || !icon.IsLoaded)
        {
            return;
        }

        if (pace.Spring is not { } spring)
        {
            Motion.Come(icon, Passage.Fading(pace));
            return;
        }

        var far = given ? Movement.PopScale : Movement.UnpopScale;
        var ends = (double)Out + spring.Settles();
        var compositor = CompositionTarget.GetCompositorForCurrentThread();
        var way = compositor.CreateVector3KeyFrameAnimation();
        way.Target = "Scale";
        way.Duration = TimeSpan.FromMilliseconds(ends);
        way.InsertKeyFrame((float)(Out / ends), new Vector3((float)far, (float)far, 1), Motion.Easing(Motion.Curve(MotionCurve.Fluid)));
        var linear = compositor.CreateLinearEasingFunction();
        foreach (var (time, at) in spring.Samples())
        {
            if (time > 0)
            {
                var scale = (float)(far + ((1 - far) * at));
                way.InsertKeyFrame((float)((Out + (time * spring.Settles())) / ends), new Vector3(scale, scale, 1), linear);
            }
        }

        Motion.Centre(icon);
        icon.StartAnimation(way);
    }
}
