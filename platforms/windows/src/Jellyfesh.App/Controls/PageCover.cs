using System.Numerics;
using Jellyfesh.App.Shell;
using Jellyfesh.Drawing;
using Microsoft.UI.Composition;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Hosting;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Windows.Foundation;

namespace Jellyfesh.App.Controls;

/// <summary>
/// A card's cover on its way into the page it opens, and back to its card (ADR-0056). A picture of it goes, in a layer over the
/// pages and under the player: it stands where the cover was while the first frame of the other page is made, and sets out with
/// the next one, along the spring of Drawing/Movement. The page's own cover takes its place where it lands.
/// </summary>
/// <remarks>
/// WinUI's connected animation runs on while that first frame is made, which can take as long as most of the way, and shows the
/// frame the cover goes to, which is empty until the page's larger picture is decoded.
/// </remarks>
internal static class PageCover
{
    /// <summary>A row's small picture stays where it is: its page comes as a place does.</summary>
    private const double LeastSide = 96;

    /// <summary>How long the picture stays at its end for a page whose own is not decoded yet.</summary>
    private static readonly TimeSpan Patience = TimeSpan.FromSeconds(1);

    private static Flight? _flight;

    /// <summary>Where covers go: over the pages, and under what floats on them.</summary>
    public static Canvas? Layer { get; set; }

    /// <summary>The cover of a card, in its frame: the first picture in it, unless that is only a row's.</summary>
    public static FrameworkElement? Of(DependencyObject card)
    {
        var picture = Visuals.All<Image>(card).FirstOrDefault(image => Artwork.GetUri(image) is not null);
        return picture is { ActualWidth: >= LeastSide } ? VisualTreeHelper.GetParent(picture) as FrameworkElement ?? picture : null;
    }

    /// <summary>The cover leaves its page. False when it does not: it is out of sight, its picture is not there, or less movement is asked for.</summary>
    public static bool Leave(FrameworkElement? cover)
    {
        Forget();
        return cover is { IsLoaded: true } && Layer is { } layer && Movement.Cover(Motion.Moving).Spring is not null && IsInSight(cover)
            && PictureOf(cover) is { } picture && Artwork.IsDecoded(picture)
            && Quietly(() =>
            {
                _flight = new Flight(layer, cover, picture);
                return true;
            });
    }

    /// <summary>
    /// The page that it opens is being made. Its own cover takes this one as it is loaded (<see cref="Arrive"/>); for a page without
    /// one, this one is not held up.
    /// </summary>
    public static void Expect(FrameworkElement page)
    {
        if (_flight is not { } flight)
        {
            return;
        }

        page.Loaded += Once;

        void Once(object sender, RoutedEventArgs e)
        {
            page.Loaded -= Once;
            page.DispatcherQueue.TryEnqueue(DispatcherQueuePriority.Low, () =>
            {
                if (ReferenceEquals(_flight, flight) && flight.To is null)
                {
                    Forget();
                }
            });
        }
    }

    /// <summary>The cover it has left for is there, and laid out. False when none is on its way, or this one is out of sight.</summary>
    public static bool Arrive(FrameworkElement cover)
    {
        if (_flight is not { To: null } flight)
        {
            return false;
        }

        if (!IsInSight(cover) || !Quietly(() => flight.Aim(cover)))
        {
            Forget();
            return false;
        }

        Motion.AfterFrame(() =>
        {
            if (ReferenceEquals(_flight, flight)
                && !(Movement.Cover(Motion.Moving) is { Spring: not null } pace && Quietly(() => flight.SetOut(pace, () => _ = LandAsync(flight)))))
            {
                Forget();
            }
        });
        return true;
    }

    /// <summary>Nothing flies any more: each cover is in its own place.</summary>
    public static void Forget()
    {
        _flight?.End();
        _flight = null;
    }

    private static async Task LandAsync(Flight flight)
    {
        // The page's own picture is there by now, as a rule; if it is not, this one waits for it, and for it to have faded in.
        var until = Environment.TickCount64 + (long)Patience.TotalMilliseconds;
        var waited = false;
        while (ReferenceEquals(_flight, flight) && flight.To is { } cover && PictureOf(cover) is { } own && !Artwork.IsDecoded(own) && Environment.TickCount64 < until)
        {
            waited = true;
            await Task.Delay(30);
        }

        if (waited)
        {
            await Task.Delay(Movement.Fade);
        }

        if (ReferenceEquals(_flight, flight))
        {
            Forget();
        }
    }

    /// <summary>A flight is never worth an error: what WinUI cannot do here (a window that is closing, a cover that just went) leaves the views as they are.</summary>
    internal static bool Quietly(Func<bool> fly)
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

    private static BitmapImage? PictureOf(FrameworkElement cover) =>
        Visuals.All<Image>(cover).FirstOrDefault(image => Artwork.GetUri(image) is not null)?.Source as BitmapImage;

    /// <summary>At least half of it can be seen in the page it is on.</summary>
    public static bool IsInSight(FrameworkElement cover)
    {
        if (cover.ActualWidth <= 0 || cover.XamlRoot?.Content is not FrameworkElement window)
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

    /// <summary>One cover on its way.</summary>
    private sealed class Flight
    {
        private readonly Canvas _layer;
        private readonly UIElement _from;
        private readonly Rect _start;
        private readonly Grid _carrier;
        private readonly RectangleClip _clip;
        private readonly Visual _visual;
        private UIElement? _hidden;
        private Rect _end;
        private double _corner;

        /// <summary>The picture stands over the cover, which is not seen from now on: the page it is on is about to go.</summary>
        public Flight(Canvas layer, FrameworkElement cover, BitmapImage picture)
        {
            (_layer, _from) = (layer, Lifted(cover));
            _start = PlaceOf(cover);
            _carrier = new Grid { Width = _start.Width, Height = _start.Height, Children = { Picture(picture) } };
            Canvas.SetLeft(_carrier, _start.X);
            Canvas.SetTop(_carrier, _start.Y);
            ElementCompositionPreview.SetIsTranslationEnabled(_carrier, true);
            _visual = ElementCompositionPreview.GetElementVisual(_carrier);
            var corner = Corner(CornerOf(cover) * _start.Width / cover.ActualWidth);
            _clip = _visual.Compositor.CreateRectangleClip(0, 0, (float)_start.Width, (float)_start.Height, corner, corner, corner, corner);
            _visual.Clip = _clip;
            layer.Children.Add(_carrier);
            _from.Opacity = 0;
        }

        public FrameworkElement? To { get; private set; }

        /// <summary>It will land here. The larger picture of the two is over the other one as soon as it is decoded.</summary>
        public bool Aim(FrameworkElement cover)
        {
            (To, _end, _hidden, _corner) = (cover, PlaceOf(cover), Lifted(cover), CornerOf(cover));
            _hidden.Opacity = 0;
            if (PictureOf(cover) is { } larger && _end.Width > _start.Width)
            {
                _carrier.Children.Add(Picture(larger));
            }

            return true;
        }

        public bool SetOut(Pace pace, Action there)
        {
            var size = (float)(_end.Width / _start.Width);
            var batch = _visual.Compositor.CreateScopedBatch(CompositionBatchTypes.Animation);
            _visual.StartAnimation("Translation", Motion.Place("Translation", Vector3.Zero, new((float)(_end.X - _start.X), (float)(_end.Y - _start.Y), 0), pace, 0));
            _visual.StartAnimation("Scale", Motion.Place("Scale", Vector3.One, new(size, size, 1), pace, 0));
            foreach (var corner in new[] { nameof(_clip.TopLeftRadius), nameof(_clip.TopRightRadius), nameof(_clip.BottomRightRadius), nameof(_clip.BottomLeftRadius) })
            {
                _clip.StartAnimation(corner, Motion.Plane(Corner(_corner / size), pace)); // as round as the cover it becomes, at the size it has then
            }

            batch.End();
            batch.Completed += (_, _) => there();
            return true;
        }

        public void End()
        {
            _from.Opacity = 1;
            if (_hidden is not null)
            {
                _hidden.Opacity = 1;
            }

            _layer.Children.Remove(_carrier);
        }

        private static Image Picture(BitmapImage source) => new() { Source = source, Stretch = Stretch.UniformToFill };

        private static Vector2 Corner(double radius) => new((float)radius);

        private static double CornerOf(FrameworkElement cover) =>
            Math.Min(cover is Border border ? border.CornerRadius.TopLeft : cover is Grid grid ? grid.CornerRadius.TopLeft : 0, cover.ActualWidth / 2);

        /// <summary>The cover with its shadow: a card's stands in the part that rises under the pointer.</summary>
        private static UIElement Lifted(FrameworkElement cover) =>
            VisualTreeHelper.GetParent(cover) is Grid around && Math.Abs(around.ActualWidth - cover.ActualWidth) < 1 ? around : cover;

        private Rect PlaceOf(FrameworkElement cover) => cover.TransformToVisual(_layer).TransformBounds(new(0, 0, cover.ActualWidth, cover.ActualHeight));
    }
}
