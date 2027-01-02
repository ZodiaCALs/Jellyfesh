using Jellyfesh.Drawing;
using Microsoft.UI.Composition;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Animation;

namespace Jellyfesh.App.Controls;

/// <summary>
/// The player's cover on its way into Now Playing's, and back (ADR-0056): WinUI's connected animation carries a picture of it over
/// everything else, here on the spring of Drawing/Movement. Both views are there all the time, and their pictures decoded, so
/// nothing holds it up as a page would that is only being made (<see cref="PageCover"/>). Where it cannot fly (less movement is
/// asked for) the views change without it.
/// </summary>
internal static class PlayerCover
{
    private const string Flight = "player-artwork";

    /// <summary>Takes a picture of the cover, which may be hidden then. False when none flies.</summary>
    public static bool Leave(FrameworkElement cover)
    {
        if (Movement.Cover(Motion.Moving).Spring is not { } spring || !PageCover.IsInSight(cover))
        {
            return false;
        }

        return PageCover.Quietly(() =>
        {
            var service = ConnectedAnimationService.GetForCurrentView();
            service.GetAnimation(Flight)?.Cancel(); // one that never arrived
            service.DefaultDuration = TimeSpan.FromMilliseconds(spring.Settles());
            service.PrepareToAnimate(Flight, cover);
            return true;
        });
    }

    /// <summary>The cover it has left for is there, and laid out: it flies. False when none was on its way.</summary>
    public static bool Arrive(FrameworkElement cover) => PageCover.Quietly(() =>
    {
        if (ConnectedAnimationService.GetForCurrentView().GetAnimation(Flight) is not { } animation)
        {
            return false;
        }

        if (Movement.Cover(Motion.Moving).Spring is not { } spring)
        {
            animation.Cancel();
            return false;
        }

        animation.Configuration = new BasicConnectedAnimationConfiguration();
        foreach (var part in new[] { ConnectedAnimationComponent.OffsetX, ConnectedAnimationComponent.OffsetY, ConnectedAnimationComponent.Scale })
        {
            animation.SetAnimationComponent(part, Way(spring));
        }

        return animation.TryStart(cover);
    });

    /// <summary>No view took it.</summary>
    public static void Forget() => PageCover.Quietly(() =>
    {
        ConnectedAnimationService.GetForCurrentView().GetAnimation(Flight)?.Cancel();
        return true;
    });

    /// <summary>From where it starts to where it ends, along the spring.</summary>
    private static ScalarKeyFrameAnimation Way(Spring spring)
    {
        var compositor = CompositionTarget.GetCompositorForCurrentThread();
        var way = compositor.CreateScalarKeyFrameAnimation();
        way.Duration = TimeSpan.FromMilliseconds(spring.Settles());
        foreach (var (time, at, _, easing) in Motion.Along(spring))
        {
            way.InsertExpressionKeyFrame(time, FormattableString.Invariant($"StartingValue + ((FinalValue - StartingValue) * {at:F5})"), easing);
        }

        return way;
    }
}
