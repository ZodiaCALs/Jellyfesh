using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Shapes;

namespace Jellyfesh.App.Theming;

/// <summary>
/// The main window's corners as they are now, for what covers all of it from outside its content: the scrim
/// behind a dialog, which WinUI puts into a popup of its own, over the window's clear corners too.
/// <c>th:WindowCorners.Follow="True"</c> on a Rectangle gives it the window's corners while it shows.
/// </summary>
public static class WindowCorners
{
    public static readonly DependencyProperty FollowProperty =
        DependencyProperty.RegisterAttached("Follow", typeof(bool), typeof(WindowCorners), new PropertyMetadata(false, OnFollowChanged));

    private static double _radius;

    private static event Action? Changed;

    public static bool GetFollow(DependencyObject element) => (bool)element.GetValue(FollowProperty);

    public static void SetFollow(DependencyObject element, bool value) => element.SetValue(FollowProperty, value);

    /// <summary>The window has corners of this radius now (epx).</summary>
    internal static void Show(double radius)
    {
        if (radius != _radius)
        {
            _radius = radius;
            Changed?.Invoke();
        }
    }

    private static void OnFollowChanged(DependencyObject d, DependencyPropertyChangedEventArgs e)
    {
        if (d is not Rectangle cover || e.NewValue is not true)
        {
            return;
        }

        void Cut() => (cover.RadiusX, cover.RadiusY) = (_radius, _radius);
        cover.Loaded += (_, _) =>
        {
            Changed -= Cut;
            Changed += Cut;
            Cut();
        };
        cover.Unloaded += (_, _) => Changed -= Cut;
        Cut();
    }
}
