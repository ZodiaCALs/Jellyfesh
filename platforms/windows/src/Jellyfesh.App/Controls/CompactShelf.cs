using System.Collections;
using System.Collections.ObjectModel;
using System.Collections.Specialized;
using Jellyfesh.App.Theming;
using Jellyfesh.Drawing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;

namespace Jellyfesh.App.Controls;

/// <summary>
/// A section of Home in the Compact layout (ADR-0050): the section's entries as columns of small rows,
/// filled column by column, as many columns as fit and at most four rows (Drawing.CompactGrid). It is a
/// GridView, so a row is chosen, has its menu and takes the arrow keys as a card on the shelf; it holds
/// only the entries that show (<see cref="Source"/> has them all) and never scrolls.
/// </summary>
public sealed partial class CompactShelf : GridView
{
    public static readonly DependencyProperty SourceProperty =
        DependencyProperty.Register(nameof(Source), typeof(object), typeof(CompactShelf), new PropertyMetadata(null, (d, e) => ((CompactShelf)d).OnSourceChanged(e.OldValue, e.NewValue)));

    private readonly ObservableCollection<object> _shown = [];
    private bool _filling;

    public CompactShelf()
    {
        Style = (Style)Application.Current.Resources["JfCompactShelfStyle"];
        ItemsSource = _shown;
        SizeChanged += (_, _) => LayOut();
        Loaded += (_, _) => LayOut();
        ActualThemeChanged += (_, _) => LayOut(); // the look's density may be another (LookResources.Refresh)
    }

    /// <summary>The section's entries, in order.</summary>
    public object? Source
    {
        get => GetValue(SourceProperty);
        set => SetValue(SourceProperty, value);
    }

    /// <summary>Whether every row is inside the section (Shell/SmokeLayouts).</summary>
    internal bool AllShowForSmokeTest => Enumerable.Range(0, Items.Count).All(i =>
        ContainerFromIndex(i) is FrameworkElement row
        && row.TransformToVisual(this).TransformBounds(new(0, 0, row.ActualWidth, row.ActualHeight)) is var at
        && at.Left > -1 && at.Top > -1 && at.Right < ActualWidth + 1 && at.Bottom < ActualHeight + 1);

    private void OnSourceChanged(object? old, object? now)
    {
        if (old is INotifyCollectionChanged before)
        {
            before.CollectionChanged -= OnEntriesChanged;
        }

        if (now is INotifyCollectionChanged after)
        {
            after.CollectionChanged += OnEntriesChanged;
        }

        LayOut();
    }

    /// <summary>A section is filled entry by entry: laid out once, when it is done.</summary>
    private void OnEntriesChanged(object? sender, NotifyCollectionChangedEventArgs e)
    {
        if (!_filling)
        {
            _filling = true;
            DispatcherQueue.TryEnqueue(() =>
            {
                _filling = false;
                LayOut();
            });
        }
    }

    private void LayOut()
    {
        if (Source is not IEnumerable entries || ActualWidth <= 0)
        {
            return;
        }

        var all = entries.Cast<object>().ToList();

        // The shelf reaches a column's gap past its place (JfCompactShelfStyle).
        var grid = CompactGrid.For(ActualWidth - CompactGrid.Gap, all.Count);
        var row = CompactGrid.Row(LookResources.Spacing);
        Height = grid.Rows * row;
        if (ItemsPanelRoot is ItemsWrapGrid panel)
        {
            panel.MaximumRowsOrColumns = Math.Max(1, grid.Rows);
            panel.ItemHeight = row;
            panel.ItemWidth = grid.ColumnWidth;
        }

        // Only what changed: an entry that stays keeps its row, its cover and the focus.
        for (var i = 0; i < grid.Shown; i++)
        {
            if (i >= _shown.Count)
            {
                _shown.Add(all[i]);
            }
            else if (!ReferenceEquals(_shown[i], all[i]))
            {
                _shown[i] = all[i];
            }
        }

        while (_shown.Count > grid.Shown)
        {
            _shown.RemoveAt(_shown.Count - 1);
        }
    }
}
