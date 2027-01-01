using Jellyfesh.App.Controls;
using Jellyfesh.ViewModels;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;

namespace Jellyfesh.App.Shell;

/// <summary>
/// Virtualised lists of library rows (GridView, ListView): as the list realises a container it
/// pages the row in (placeholders fill when their page of the core's query arrives), asks for the
/// row's thumbnail at the size it is drawn, off the UI thread, and gives it the context menu; a
/// recycled container cancels its thumbnail. A song row whose list does not say whether its song
/// is a favourite asks the core, once, for its heart (v0.0.10). Nothing is loaded for rows that are
/// never shown.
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

            if (args.Item is TrackItem { HeartKnown: false } song)
            {
                _ = song.RequestHeartAsync(AppHost.Services.Core);
            }

            if (args.Item is ArtworkItem item && artworkSize() is var size && size > 0)
            {
                var scale = sender.XamlRoot?.RasterizationScale ?? 1.0;
                item.RequestArtwork(AppHost.Services.Thumbnails, size * scale);
            }
        };
    }

    /// <summary>The list item (row or card) holding <paramref name="element"/>, if any.</summary>
    public static SelectorItem? RowOf(Microsoft.UI.Xaml.DependencyObject? element)
    {
        while (element is not null and not SelectorItem)
        {
            element = Microsoft.UI.Xaml.Media.VisualTreeHelper.GetParent(element);
        }

        return element as SelectorItem;
    }

    /// <summary>
    /// Gives the row holding <paramref name="element"/> the focus before something in it opens a page
    /// (a name, the song menu's Go to), so going back focuses that row (PRI-06).
    /// </summary>
    public static void FocusRowOf(Microsoft.UI.Xaml.DependencyObject? element) =>
        RowOf(element)?.Focus(Microsoft.UI.Xaml.FocusState.Programmatic);

    /// <summary>The row a context menu was opened on (its container's content or data context).</summary>
    public static T? ItemOf<T>(FlyoutBase flyout)
        where T : class =>
        flyout.Target switch
        {
            SelectorItem container when container.Content is T item => item,
            Microsoft.UI.Xaml.FrameworkElement element => element.DataContext as T,
            _ => null,
        };
}
