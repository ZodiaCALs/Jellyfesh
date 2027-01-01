using Jellyfesh.App.Shell;
using Jellyfesh.Drawing;
using Microsoft.UI.Composition;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Animation;
using Microsoft.UI.Xaml.Media.Imaging;

namespace Jellyfesh.App.Controls;

/// <summary>
/// A cover on its way from where it was to where it goes (ADR-0056): a card's into the page it opens, the player's into Now
/// Playing's, and both back again. WinUI's connected animation carries a picture of it over everything else, here on
/// the spring of Drawing/Movement. Where one cannot fly (the cover is out of sight,
/// less movement is asked for) the views change without it.
/// </summary>
internal static class CoverFlight
{
    /// <summary>The flights there are, there and back; each has one cover at a time.</summary>
    public const string ToPage = "page-cover";
    public const string ToPlayer = "player-artwork";

    /// <summary>A row's small picture stays where it is: its page comes as a place does.</summary>
    private const double LeastSide = 96;

    /// <summary>The picture of the cover that left last.</summary>
    private static ImageSource? _picture;

    /// <summary>Takes a picture of the cover, which may go out of the tree then. False when none flies.</summary>
    public static bool Leave(string flight, FrameworkElement? cover)
    {
        if (cover is null || Movement.Cover(Motion.Moving).Spring is not { } spring || !IsInSight(cover))
        {
            return false;
        }

        return Quietly(() =>
        {
            var service = ConnectedAnimationService.GetForCurrentView();
            service.GetAnimation(flight)?.Cancel(); // one that never arrived
            service.DefaultDuration = TimeSpan.FromMilliseconds(spring.Settles());
            service.PrepareToAnimate(flight, cover);
            _picture = Visuals.All<Image>(cover).FirstOrDefault()?.Source;
            return true;
        });
    }

    /// <summary>The cover it has left for is there, and laid out: it flies. False when none was on its way.</summary>
    public static bool Arrive(string flight, FrameworkElement cover) => Quietly(() =>
    {
        if (ConnectedAnimationService.GetForCurrentView().GetAnimation(flight) is not { } animation)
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

        StandIn(cover);
        return animation.TryStart(cover);
    });

    /// <summary>
    /// The picture that has flown stands in the frame until the larger one for it is decoded: it is the same cover, and the frame
    /// alone is an empty grey.
    /// </summary>
    private static void StandIn(FrameworkElement cover)
    {
        var (picture, image) = (_picture, Visuals.All<Image>(cover).FirstOrDefault());
        _picture = null;
        if (picture is null || image?.Source is not BitmapImage { PixelWidth: 0 } || VisualTreeHelper.GetParent(image) is not Border frame)
        {
            return;
        }

        var own = frame.Background;
        frame.Background = new ImageBrush { ImageSource = picture, Stretch = Stretch.UniformToFill };
        image.ImageOpened += Take;
        image.ImageFailed += Fail;

        void Take(object sender, RoutedEventArgs e) => Give();

        void Fail(object sender, ExceptionRoutedEventArgs e) => Give();

        // Only once the larger one has faded in over it.
        async void Give()
        {
            image.ImageOpened -= Take;
            image.ImageFailed -= Fail;
            await Task.Delay(Movement.Fade * 2);
            frame.Background = own;
        }
    }

    /// <summary>No view took it.</summary>
    public static void Forget(string flight) => Quietly(() =>
    {
        ConnectedAnimationService.GetForCurrentView().GetAnimation(flight)?.Cancel();
        return true;
    });

    /// <summary>The cover of a card, in its frame: the first picture in it, unless that is only a row's.</summary>
    public static FrameworkElement? Of(DependencyObject card)
    {
        var picture = Visuals.All<Image>(card).FirstOrDefault(image => Artwork.GetUri(image) is not null);
        return picture is { ActualWidth: >= LeastSide } ? VisualTreeHelper.GetParent(picture) as FrameworkElement ?? picture : null;
    }

    /// <summary>At least half of it can be seen in the page it is on.</summary>
    private static bool IsInSight(FrameworkElement cover)
    {
        if (!cover.IsLoaded || cover.ActualWidth <= 0 || cover.XamlRoot?.Content is not FrameworkElement window)
        {
            return false;
        }

        DependencyObject? around = cover;
        while (around is not null and not ScrollViewer { VerticalScrollMode: not ScrollMode.Disabled } and not Page)
        {
            around = VisualTreeHelper.GetParent(around);
        }

        var view = around as FrameworkElement ?? window;
        var at = cover.TransformToVisual(view).TransformBounds(new(0, 0, cover.ActualWidth, cover.ActualHeight));
        var seen = Math.Min(at.Bottom, view.ActualHeight) - Math.Max(at.Top, 0);
        return seen >= at.Height / 2 && at.Left < view.ActualWidth && at.Right > 0;
    }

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

    /// <summary>A flight is never worth an error: what WinUI cannot do here (a window that is closing, a cover that just went) leaves the views as they are.</summary>
    private static bool Quietly(Func<bool> fly)
    {
        try
        {
            return fly();
        }
        catch (Exception e) when (e is InvalidOperationException or ArgumentException or System.Runtime.InteropServices.COMException)
        {
            AppLog.Write($"a cover did not fly: {e.Message}");
            return false;
        }
    }
}
