using System.Numerics;
using Jellyfesh.Drawing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Windows.Foundation.Collections;

namespace Jellyfesh.App.Controls;

/// <summary>
/// Rows added to, removed from and moved in a list that shows (ADR-0056, "Rows"): the layout is the new one at once, each row
/// that was in sight starts where it was and glides to its new place, and a new one fades in there. Nothing hangs on a row
/// while the list scrolls: this looks at the list when its items change, and not otherwise.
/// </summary>
internal static class RowGlide
{
    public static void Follow(ListViewBase list)
    {
        Dictionary<object, float>? before = null;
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

            if (before.Count == 0)
            {
                before = null;
                return;
            }

            list.LayoutUpdated += OnLaidOut;
        };

        void OnLaidOut(object? sender, object e)
        {
            list.LayoutUpdated -= OnLaidOut;
            var was = before!;
            before = null;
            var (pace, comes) = (Movement.Row(Motion.Moving), Movement.RowComes(Motion.Moving));
            foreach (var row in Rows(list))
            {
                if (row.Content is not { } item)
                {
                    continue;
                }

                if (!was.TryGetValue(item, out var top))
                {
                    Motion.Centre(row);
                    Motion.Come(row, comes);
                }
                else if (Math.Abs(top - row.ActualOffset.Y) >= 1)
                {
                    row.StartAnimation(Motion.Place("Translation", new Vector3(0, top - row.ActualOffset.Y, 0), Vector3.Zero, pace, 0));
                }
            }
        }
    }

    /// <summary>The rows the list has made, the ones it keeps for later not among them.</summary>
    private static IEnumerable<SelectorItem> Rows(ListViewBase list) =>
        list.ItemsPanelRoot is { } panel ? panel.Children.OfType<SelectorItem>().Where(row => row.ActualOffset.Y >= 0 && list.IndexFromContainer(row) >= 0) : [];
}
