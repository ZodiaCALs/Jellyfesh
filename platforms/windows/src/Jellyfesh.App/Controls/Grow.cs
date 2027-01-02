using System.Numerics;
using Jellyfesh.App.Platform;
using Jellyfesh.App.Theming;
using Jellyfesh.Drawing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Windows.Foundation;

namespace Jellyfesh.App.Controls;

/// <summary>
/// A menu or popover grows out of the corner at what opened it (ADR-0056), instead of with WinUI's transition; it goes at once, as
/// WinUI takes it away when it is closed. On a flyout,
/// <c>controls:Grow.In="True"</c> (<see cref="From"/> in code); on the presenters, by their styles, <c>controls:Grow.Is="True"</c>,
/// which sees each one come.
/// </summary>
public static class Grow
{
    public static readonly DependencyProperty InProperty =
        DependencyProperty.RegisterAttached("In", typeof(bool), typeof(Grow), new PropertyMetadata(false, (d, _) =>
        {
            if (d is FlyoutBase flyout)
            {
                From(flyout);
            }
        }));

    public static readonly DependencyProperty IsProperty =
        DependencyProperty.RegisterAttached("Is", typeof(bool), typeof(Grow), new PropertyMetadata(false, (d, _) =>
        {
            if (d is FrameworkElement presenter)
            {
                Plain(presenter);
                presenter.Loaded -= OnLoaded;
                presenter.Loaded += OnLoaded;
                if (presenter is FlyoutPresenter)
                {
                    Presses.Follow(presenter); // a popover's buttons; a menu has none
                }
            }
        }));

    /// <summary>What the flyout that is opening belongs to.</summary>
    private static WeakReference<FrameworkElement>? _target;

    public static bool GetIn(DependencyObject flyout) => (bool)flyout.GetValue(InProperty);

    public static void SetIn(DependencyObject flyout, bool value) => flyout.SetValue(InProperty, value);

    public static bool GetIs(DependencyObject presenter) => (bool)presenter.GetValue(IsProperty);

    public static void SetIs(DependencyObject presenter, bool value) => presenter.SetValue(IsProperty, value);

    /// <summary>Gives a flyout our movement.</summary>
    public static T From<T>(T flyout)
        where T : FlyoutBase
    {
        flyout.AreOpenCloseAnimationsEnabled = false;
        flyout.Opening += (_, _) => _target = flyout.Target is { } target ? new(target) : null;
        return flyout;
    }

    /// <summary>Out of the menu's corner that is nearest to where it was asked for.</summary>
    private static void OnLoaded(object sender, RoutedEventArgs e)
    {
        var presenter = (FrameworkElement)sender;
        Plain(presenter); // for the next time it opens
        Motion.Enter(presenter, Movement.MenuComes(Motion.Moving), () => Corner(presenter) is var corner ? new((float)corner.X, (float)corner.Y, 0) : default);
    }

    /// <summary>
    /// WinUI gives a menu's window Windows' acrylic behind all of it. A solid panel covers it at rest, but not while it grows, so it has none
    /// then; the frosted one is seen through and needs it.
    /// </summary>
    private static void Plain(FrameworkElement presenter)
    {
        if (presenter is MenuFlyoutPresenter menu)
        {
            if (ThemeBrushes.PanelIsSolid)
            {
                menu.SystemBackdrop = null;
            }
            else
            {
                menu.ClearValue(MenuFlyoutPresenter.SystemBackdropProperty);
            }
        }
    }

    private static Point Corner(FrameworkElement presenter)
    {
        var (width, height) = (presenter.ActualWidth, presenter.ActualHeight);
        try
        {
            if (_target is not null && _target.TryGetTarget(out var target) && target.XamlRoot is { } root && root == presenter.XamlRoot)
            {
                var at = presenter.TransformToVisual(null).TransformBounds(new Rect(0, 0, width, height));
                var from = target.TransformToVisual(null).TransformBounds(new Rect(0, 0, target.ActualWidth, target.ActualHeight));
                var pointer = Displays.Pointer(root);

                // A context menu opens at the pointer, which is somewhere on a wide row; a button's beside the button.
                var origin = pointer is { } p && from.Contains(p) ? p : new Point(from.X + (from.Width / 2), from.Y + (from.Height / 2));
                return new Point(Math.Clamp(origin.X - at.X, 0, width), Math.Clamp(origin.Y - at.Y, 0, height));
            }
        }
        catch (Exception e) when (e is ArgumentException or InvalidOperationException or System.Runtime.InteropServices.COMException)
        {
            // It is in a window of its own that has no place in this one's: from its top then.
        }

        return new Point(width / 2, 0);
    }
}
