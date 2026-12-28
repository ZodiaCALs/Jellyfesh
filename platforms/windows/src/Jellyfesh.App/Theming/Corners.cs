using Jellyfesh.Drawing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace Jellyfesh.App.Theming;

/// <summary>
/// Corners as macOS draws them: a radius never larger than half the element's shorter side, so a
/// full radius (r-full, 999) is a capsule and a large radius on a small element a rounded
/// rectangle, never an ellipse. WinUI keeps each corner's radius within half the width across and
/// half the height down, separately, so a 999 radius on a wide row drew a flat ellipse, and its
/// clip cut what was inside (v0.1.1: Settings' theme tiles, the Customize row's highlight, the seek
/// bar). SwiftUI shrinks the radius instead (Drawing.CornerFit, tested).
/// <c>th:Corners.Fit="True"</c> on a Border, a panel, a ContentPresenter or a control (in its style,
/// for a control whose template binds its CornerRadius) keeps the radius it was given and draws
/// the fitted one, again whenever the element's size or the radius it is given changes.
/// </summary>
public static class Corners
{
    public static readonly DependencyProperty FitProperty =
        DependencyProperty.RegisterAttached("Fit", typeof(bool), typeof(Corners), new PropertyMetadata(false, OnFitChanged));

    /// <summary>Set once an element is fitted: a second style that asks for it changes nothing.</summary>
    private static readonly DependencyProperty IsFittedProperty =
        DependencyProperty.RegisterAttached("IsFitted", typeof(bool), typeof(Corners), new PropertyMetadata(false));

    public static bool GetFit(DependencyObject element) => (bool)element.GetValue(FitProperty);

    public static void SetFit(DependencyObject element, bool value) => element.SetValue(FitProperty, value);

    private static void OnFitChanged(DependencyObject d, DependencyPropertyChangedEventArgs e)
    {
        if (d is not FrameworkElement element || e.NewValue is not true || (bool)element.GetValue(IsFittedProperty)
            || RadiusProperty(element) is not { } property)
        {
            return;
        }

        element.SetValue(IsFittedProperty, true);

        // What the element was given lives in its two handlers, which the element itself holds. Nothing
        // is looked up by its managed wrapper: .NET collects the wrapper of an element that nothing in
        // the app refers to (no name, no binding), and v0.1.1, which kept a table by wrapper, then drew
        // the 999 it could not fit any more. The handlers take the element from their sender; a captured
        // one would never be freed.
        var fitting = new Fitting(property) { Given = (CornerRadius)element.GetValue(property) };
        element.RegisterPropertyChangedCallback(property, (sender, _) =>
        {
            if (!fitting.Drawing && sender is FrameworkElement changed)
            {
                fitting.Given = (CornerRadius)changed.GetValue(fitting.Property);
                Apply(changed, fitting);
            }
        });
        element.SizeChanged += (sender, _) =>
        {
            if (sender is FrameworkElement resized)
            {
                Apply(resized, fitting);
            }
        };
        Apply(element, fitting);
    }

    private static void Apply(FrameworkElement element, Fitting fitting)
    {
        var width = element.ActualWidth;
        var height = element.ActualHeight;
        if (width <= 0 || height <= 0)
        {
            return; // not laid out yet: SizeChanged comes
        }

        var given = fitting.Given;
        var (topLeft, topRight, bottomRight, bottomLeft) = CornerFit.Fit(width, height, given.TopLeft, given.TopRight, given.BottomRight, given.BottomLeft);
        var fitted = new CornerRadius(topLeft, topRight, bottomRight, bottomLeft);
        if ((CornerRadius)element.GetValue(fitting.Property) == fitted)
        {
            return;
        }

        fitting.Drawing = true;
        try
        {
            element.SetValue(fitting.Property, fitted);
        }
        finally
        {
            fitting.Drawing = false;
        }
    }

    /// <summary>The element's own CornerRadius property: each WinUI type that has one declares its own.</summary>
    private static DependencyProperty? RadiusProperty(FrameworkElement element) => element switch
    {
        Border => Border.CornerRadiusProperty,
        Grid => Grid.CornerRadiusProperty,
        StackPanel => StackPanel.CornerRadiusProperty,
        RelativePanel => RelativePanel.CornerRadiusProperty,
        ContentPresenter => ContentPresenter.CornerRadiusProperty,
        Control => Control.CornerRadiusProperty,
        _ => null,
    };

    /// <summary>What a fitted element was given, and whether its radius is just being drawn (its change callback must not take that for a new one).</summary>
    private sealed class Fitting(DependencyProperty property)
    {
        public DependencyProperty Property { get; } = property;

        public CornerRadius Given { get; set; }

        public bool Drawing { get; set; }
    }
}
