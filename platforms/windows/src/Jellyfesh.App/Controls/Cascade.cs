using Jellyfesh.Drawing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace Jellyfesh.App.Controls;

/// <summary>
/// The first time a page shows a list or covers, what is in sight comes in one after another (ADR-0056). Once: whatever the
/// list loads, sorts or is scrolled to after that is simply there, and a page that Back shows has come before.
/// </summary>
internal static class Cascade
{
    /// <summary>The rows of a list's first layout are made within this; later ones are scrolled to, or belong to a page of it that arrived.</summary>
    private const long FirstLayout = 120;

    /// <summary>When the list's first row was made (Environment.TickCount64); 0 before.</summary>
    private static readonly DependencyProperty BeganProperty =
        DependencyProperty.RegisterAttached("Began", typeof(long), typeof(Cascade), new PropertyMetadata(0L));

    private static long _heldUntil;

    /// <summary>What shows now has been seen before, or the window is only just opening: its lists are there at once.</summary>
    public static void Hold() => _heldUntil = Environment.TickCount64 + 1000;

    /// <summary>A list has made a row for an item in sight (ContainerContentChanging).</summary>
    public static void RowMade(ListViewBase list, UIElement row, int index)
    {
        var now = Environment.TickCount64;
        var began = (long)list.GetValue(BeganProperty);
        if (began == 0)
        {
            began = now < _heldUntil ? 1 : now;
            list.SetValue(BeganProperty, began);
        }

        if (now - began > FirstLayout)
        {
            return;
        }

        var passage = Movement.Cascade(Motion.Moving, index, cover: list is GridView);
        if (passage != Passage.AtOnce)
        {
            Motion.Come(row, passage, fresh: true);
        }
    }
}
