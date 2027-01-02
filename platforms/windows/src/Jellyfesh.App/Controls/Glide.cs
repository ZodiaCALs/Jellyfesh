using System.Numerics;
using Jellyfesh.Drawing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Media;

namespace Jellyfesh.App.Controls;

/// <summary>Which mark glides: a place's or a tab's, or a choice's among a few side by side.</summary>
public enum GlideMark
{
    None,
    Place,
    Choice,
}

/// <summary>
/// The mark of the one chosen (the filled capsule behind a place, a tab or a segment) glides in from the one chosen before
/// (ADR-0056). Each item draws the mark itself, in the layer its template calls Current: the new one's starts where the old
/// one's is and goes to its own place, under the words of the items it passes. At rest nothing is left of it, so the looks,
/// high contrast and the keyboard's ring are the styles' alone.
/// </summary>
public static class Glide
{
    public static readonly DependencyProperty MarkProperty =
        DependencyProperty.RegisterAttached("Mark", typeof(GlideMark), typeof(Glide), new PropertyMetadata(GlideMark.None, OnMarkChanged));

    /// <summary>On an item whose mark glides: where it started from, when, and how.</summary>
    private static readonly DependencyProperty FlightProperty =
        DependencyProperty.RegisterAttached("Flight", typeof(object), typeof(Glide), new PropertyMetadata(null));

    /// <summary>The one chosen last in each group.</summary>
    private static readonly Dictionary<string, WeakReference<RadioButton>> Chosen = new(StringComparer.Ordinal);

    public static GlideMark GetMark(DependencyObject item) => (GlideMark)item.GetValue(MarkProperty);

    public static void SetMark(DependencyObject item, GlideMark mark) => item.SetValue(MarkProperty, mark);

    private static void OnMarkChanged(DependencyObject item, DependencyPropertyChangedEventArgs e)
    {
        if (item is RadioButton button)
        {
            button.Checked -= OnChosen;
            if ((GlideMark)e.NewValue != GlideMark.None)
            {
                button.Checked += OnChosen;
            }
        }
    }

    private static void OnChosen(object sender, RoutedEventArgs e)
    {
        var item = (RadioButton)sender;
        if (string.IsNullOrEmpty(item.GroupName))
        {
            return;
        }

        Chosen.TryGetValue(item.GroupName, out var last);
        Chosen[item.GroupName] = new(item);
        Canvas.SetZIndex(item, 0);
        if (last is null || !last.TryGetTarget(out var before) || ReferenceEquals(before, item))
        {
            return;
        }

        var on = Under(before);
        before.SetValue(FlightProperty, null);
        Canvas.SetZIndex(before, 0);
        var pace = GetMark(item) is GlideMark.Choice ? Movement.Turn(Motion.Moving) : Movement.Mark(Motion.Moving);
        if (pace.IsAtOnce || !IsThere(before) || !IsThere(item) || before.XamlRoot != item.XamlRoot || MarkOf(item) is not { } mark)
        {
            return;
        }

        // The two centres: marks of two widths keep their shape, which scaling would not.
        var from = before.TransformToVisual(item).TransformPoint(new(before.ActualWidth / 2, before.ActualHeight / 2));
        var start = on + new Vector3((float)(from.X - (item.ActualWidth / 2)), (float)(from.Y - (item.ActualHeight / 2)), 0);
        Canvas.SetZIndex(item, -1); // under the words it passes
        item.SetValue(FlightProperty, new Flight(start, pace, Environment.TickCount64));
        mark.StartAnimation(Motion.Place("Translation", start, Vector3.Zero, pace, 0));
    }

    /// <summary>How far from its place an item's mark still is.</summary>
    private static Vector3 Under(RadioButton item) =>
        item.GetValue(FlightProperty) is Flight flight ? flight.From * (1 - (float)flight.Pace.At(Environment.TickCount64 - flight.Began)) : Vector3.Zero;

    /// <summary>It can be seen: the same place has an item in the sidebar, in the bar and among the phone's tabs, and only one of them shows.</summary>
    private static bool IsThere(RadioButton item)
    {
        if (!item.IsLoaded || item.ActualWidth <= 0)
        {
            return false;
        }

        for (DependencyObject? around = item; around is not null; around = VisualTreeHelper.GetParent(around))
        {
            if (around is UIElement { Visibility: Visibility.Collapsed })
            {
                return false;
            }
        }

        return true;
    }

    private static FrameworkElement? MarkOf(DependencyObject item)
    {
        for (var i = 0; i < VisualTreeHelper.GetChildrenCount(item); i++)
        {
            var part = VisualTreeHelper.GetChild(item, i);
            if (part is FrameworkElement { Name: "Current" } mark)
            {
                return mark;
            }

            if (MarkOf(part) is { } within)
            {
                return within;
            }
        }

        return null;
    }

    private sealed record Flight(Vector3 From, Pace Pace, long Began);
}
