using System.Numerics;
using Jellyfesh.Drawing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Windows.Foundation.Collections;

namespace Jellyfesh.App.Controls;

/// <summary>
/// Rows added to, removed from and moved in a list that shows (ADR-0056, "Rows"): the layout is the new one at once, each row
/// that was in sight starts where it was and glides to its new place, and a new one fades in there. In a list that is scrolled
/// down the first row in sight stays where it is, whatever comes and goes above it, so nothing glides for that. Nothing hangs on a
/// row while the list scrolls: this looks at the list when its items change, and not otherwise.
/// </summary>
internal static class RowGlide
{
    /// <summary>How many rows have set out for another place.</summary>
    internal static int MovedForSmokeTest { get; private set; }

    public static void Follow(ListViewBase list)
    {
        Dictionary<object, float>? before = null;
        List<object> kept = [];
        var dragging = false;
        list.DragItemsStarting += (_, _) => dragging = true;
        list.DragItemsCompleted += (_, _) => list.DispatcherQueue.TryEnqueue(() => dragging = false); // the drop changes the items first
        list.Items.VectorChanged += (_, change) =>
        {
            // A whole new list comes as one (Cascade, or as it is), and one that is filled for the first time too.
            if (before is not null || dragging || change.CollectionChange is CollectionChange.Reset || Movement.Row(Motion.Moving).IsAtOnce || !list.IsLoaded)
            {
                return;
            }

            before = [];
            foreach (var row in Rows(list))
            {
                if (row.Content is { } item)
                {
                    before[item] = row.ActualOffset.Y;
                }
            }

            kept = before.Count > 0 ? Kept(list) : [];
            list.LayoutUpdated += OnLaidOut; // once for all that changes until then: a page may fill its list item by item
        };

        void OnLaidOut(object? sender, object e)
        {
            list.LayoutUpdated -= OnLaidOut;
            var was = before!;
            before = null;
            if (was.Count == 0)
            {
                return; // nothing showed before
            }

            var (pace, comes) = (Movement.Row(Motion.Moving), Movement.RowComes(Motion.Moving));
            var rows = Rows(list).Where(row => row.Content is not null).ToList();
            var anchor = kept.Select(item => rows.Find(row => ReferenceEquals(row.Content, item))).FirstOrDefault(row => row is not null);
            var shift = anchor is null ? 0 : anchor.ActualOffset.Y - was[anchor.Content];
            foreach (var row in rows)
            {
                if (!was.TryGetValue(row.Content, out var top))
                {
                    Motion.Centre(row);
                    Motion.Come(row, comes);
                }
                else if (top + shift - row.ActualOffset.Y is var away && Math.Abs(away) >= 1)
                {
                    MovedForSmokeTest++;
                    row.StartAnimation(Motion.Place("Translation", new Vector3(0, away, 0), Vector3.Zero, pace, 0));
                }
            }
        }
    }

    /// <summary>
    /// What a list that is scrolled down keeps in its place, the first of them that is still there: the rows in sight, from the top.
    /// Nothing in a list at its beginning, whose rows make room for what comes.
    /// </summary>
    private static List<object> Kept(ListViewBase list)
    {
        if (list.ItemsPanelRoot is not ItemsStackPanel panel)
        {
            return [];
        }

        var edge = -panel.TransformToVisual(list).TransformPoint(default).Y;
        return edge <= 0 ? [] : [.. Rows(list).Where(row => row.ActualOffset.Y + row.ActualHeight > edge).OrderBy(row => row.ActualOffset.Y).Select(row => row.Content).OfType<object>()];
    }

    /// <summary>The rows the list has made, the ones it keeps for later not among them.</summary>
    private static IEnumerable<SelectorItem> Rows(ListViewBase list) =>
        list.ItemsPanelRoot is { } panel ? panel.Children.OfType<SelectorItem>().Where(row => row.ActualOffset.Y >= 0 && list.IndexFromContainer(row) >= 0) : [];
}
