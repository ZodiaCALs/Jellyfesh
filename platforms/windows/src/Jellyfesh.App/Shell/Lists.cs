using Jellyfesh.App.Controls;
using Jellyfesh.App.Platform;
using Jellyfesh.ViewModels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Media;

namespace Jellyfesh.App.Shell;

/// <summary>
/// Virtualised lists of library rows (GridView, ListView): as the list realises a container it
/// pages the row in (placeholders fill when their page of the core's query arrives), asks for the
/// row's thumbnail at the size it is drawn, off the UI thread, and gives it the context menu; a
/// recycled container cancels its thumbnail. For a song whose list does not say whether it is a
/// favourite the core is asked, once, for its heart (v0.0.10). Nothing is loaded for rows that are
/// never shown. What comes, goes and moves among rows that show glides (Controls/RowGlide).
/// </summary>
internal static class Lists
{
    public static void Attach(ListViewBase list, double artworkSize, Action<int>? realize = null, FlyoutBase? menu = null) =>
        Attach(list, () => artworkSize, realize, menu is null ? null : _ => menu);

    /// <summary>
    /// The same for a list whose rows are of more than one kind (a source's albums and songs): each
    /// realised row gets the menu <paramref name="menuFor"/> gives for it, or none.
    /// </summary>
    public static void Attach(ListViewBase list, double artworkSize, Action<int>? realize, Func<object?, FlyoutBase?>? menuFor) =>
        Attach(list, () => artworkSize, realize, menuFor);

    /// <summary>The same for a grid whose covers change size with the window (the Albums grid).</summary>
    public static void Attach(ListViewBase list, Func<double> artworkSize, Action<int>? realize, FlyoutBase? menu) =>
        Attach(list, artworkSize, realize, menu is null ? null : _ => menu);

    private static void Attach(ListViewBase list, Func<double> artworkSize, Action<int>? realize, Func<object?, FlyoutBase?>? menuFor)
    {
        if (list is ListView)
        {
            RowGlide.Follow(list);
        }

        list.ContainerContentChanging += (sender, args) =>
        {
            if (args.InRecycleQueue)
            {
                (args.Item as ArtworkItem)?.CancelArtwork();
                return;
            }

            if (args.Phase != 0)
            {
                return;
            }

            FullCollections.Soon();
            realize?.Invoke(args.ItemIndex);
            Cascade.RowMade(sender, args.ItemContainer, args.ItemIndex);
            if (menuFor is not null)
            {
                var menu = menuFor(args.Item);
                if (!ReferenceEquals(args.ItemContainer.ContextFlyout, menu))
                {
                    args.ItemContainer.ContextFlyout = menu;
                }
            }

            Ask(args.Item, artworkSize(), sender);
        };
    }

    /// <summary>A row of <paramref name="list"/> comes into view: what its item still has to ask for, its heart and its cover (<paramref name="artworkSize"/> epx, or none).</summary>
    public static void Ask(object? shown, double artworkSize, UIElement list)
    {
        if (shown is TrackItem { HeartKnown: false } song)
        {
            AppHost.Services.Hearts.Ask(song);
        }

        if (shown is ArtworkItem item && artworkSize > 0)
        {
            item.RequestArtwork(AppHost.Services.Thumbnails, artworkSize * (list.XamlRoot?.RasterizationScale ?? 1.0));
        }
    }

    /// <summary>Whether an element is the whole of a row or a card: a list's item, or a row of a RowList.</summary>
    public static bool IsRow(DependencyObject? element) => element is SelectorItem or PageRow;

    /// <summary>The list item (row or card) holding <paramref name="element"/>, if any.</summary>
    public static Control? RowOf(DependencyObject? element)
    {
        while (element is not null && !IsRow(element))
        {
            element = VisualTreeHelper.GetParent(element);
        }

        return element as Control;
    }

    /// <summary>The list a row is in, and its item there; none when it is in no list.</summary>
    public static (FrameworkElement List, object Item)? PlaceOf(Control row)
    {
        if (row is PageRow { Content: { } item })
        {
            DependencyObject? around = row;
            while (around is not null and not RowList)
            {
                around = VisualTreeHelper.GetParent(around);
            }

            return around is RowList rows ? (rows, item) : null;
        }

        return ItemsControl.ItemsControlFromItemContainer(row) is ListViewBase list && list.ItemFromContainer(row) is { } listed ? (list, listed) : null;
    }

    /// <summary>A list's items, in order.</summary>
    public static IEnumerable<object> ItemsIn(FrameworkElement list) => list switch
    {
        ListViewBase all => all.Items,
        RowList { ItemsSourceView: { } view } => Enumerable.Range(0, view.Count).Select(view.GetAt),
        _ => [],
    };

    /// <summary>The row or card that shows an item, if the list has made one.</summary>
    public static Control? RowFor(FrameworkElement list, object item) =>
        list is RowList rows ? rows.RowFor(item) : (list as ListViewBase)?.ContainerFromItem(item) as Control;

    /// <summary>Scrolls to an item, and gives its row or card.</summary>
    public static Control? BringIntoView(FrameworkElement list, object item)
    {
        if (list is RowList rows)
        {
            return rows.BringIntoView(item);
        }

        if (list is not ListViewBase all)
        {
            return null;
        }

        all.ScrollIntoView(item);
        all.UpdateLayout();
        return all.ContainerFromItem(item) as Control;
    }

    /// <summary>
    /// Gives the row holding <paramref name="element"/> the focus before something in it opens a page
    /// (a name, the song menu's Go to), so going back focuses that row (PRI-06).
    /// </summary>
    public static void FocusRowOf(DependencyObject? element) => RowOf(element)?.Focus(FocusState.Programmatic);

    /// <summary>The row a context menu was opened on (its container's content or data context).</summary>
    public static T? ItemOf<T>(FlyoutBase flyout)
        where T : class =>
        flyout.Target switch
        {
            SelectorItem container when container.Content is T item => item,
            FrameworkElement element => element.DataContext as T,
            _ => null,
        };
}
