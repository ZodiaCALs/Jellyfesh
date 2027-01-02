using Jellyfesh.App.Platform;
using Jellyfesh.App.Shell;
using Jellyfesh.ViewModels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Windows.Foundation;
using VirtualKey = Windows.System.VirtualKey;

namespace Jellyfesh.App.Controls;

/// <summary>
/// Rows that stand on a page among other things: a source's liked songs under Favourites, what a search found kind by kind.
/// A ListView in such a place makes every row it has, however many, as nothing tells it which of them are in view; this makes
/// those in view and some around them, and uses a row that has gone for one that comes. Its rows do what a ListView's do: the
/// fill under the pointer and while pressed, a click or Return opens one, Up and Down go from one to the next, right-click and
/// More have its menu, and Narrator reads a list.
/// </summary>
public sealed partial class RowList : ItemsRepeater
{
    public static readonly DependencyProperty RowTemplateProperty =
        DependencyProperty.Register(nameof(RowTemplate), typeof(DataTemplate), typeof(RowList), new PropertyMetadata(null));

    private FlyoutBase? _menu;

    public RowList()
    {
        Layout = new StackLayout();
        ItemTemplate = new Rows(this);
        TabFocusNavigation = KeyboardNavigationMode.Once; // one stop for the list, as a ListView is
        ElementPrepared += (_, e) =>
        {
            FullCollections.Soon();
            Show(e.Element as PageRow, e.Index);
        };
        ElementClearing += (_, e) => ((e.Element as PageRow)?.Content as ArtworkItem)?.CancelArtwork();
        KeyDown += OnKeyDown;
    }

    /// <summary>A row was opened, with its item.</summary>
    public event TypedEventHandler<RowList, object>? Opens;

    /// <summary>What a row shows of its item.</summary>
    public DataTemplate? RowTemplate
    {
        get => (DataTemplate?)GetValue(RowTemplateProperty);
        set => SetValue(RowTemplateProperty, value);
    }

    /// <summary>Its rows' context menu, which their More opens too.</summary>
    public FlyoutBase? Menu
    {
        get => _menu;
        set
        {
            _menu = value;
            for (var i = 0; i < VisualTreeHelper.GetChildrenCount(this); i++)
            {
                if (VisualTreeHelper.GetChild(this, i) is PageRow row)
                {
                    row.ContextFlyout = value; // made before the page had its menu
                }
            }
        }
    }

    /// <summary>The side of its rows' covers (epx); 0 when they have none.</summary>
    public double ArtworkSize { get; set; } = 40;

    /// <summary>The rows that show the item now, if the list has made one.</summary>
    public PageRow? RowFor(object item) =>
        IndexOf(item) is >= 0 and var index ? TryGetElement(index) as PageRow : null;

    /// <summary>Makes the item's row, wherever it is in the list, and scrolls the page to it.</summary>
    public PageRow? BringIntoView(object item)
    {
        if (IndexOf(item) is not (>= 0 and var index))
        {
            return null;
        }

        var row = GetOrCreateElement(index) as PageRow;
        UpdateLayout();
        row?.StartBringIntoView(new BringIntoViewOptions { AnimationDesired = false });
        return row;
    }

    protected override AutomationPeer OnCreateAutomationPeer() => new Peer(this);

    private int IndexOf(object item) => ItemsSourceView?.IndexOf(item) ?? -1;

    private void Show(PageRow? row, int index)
    {
        if (row is null)
        {
            return;
        }

        if (!ReferenceEquals(row.ContextFlyout, _menu))
        {
            row.ContextFlyout = _menu;
        }

        AutomationProperties.SetPositionInSet(row, index + 1);
        AutomationProperties.SetSizeOfSet(row, ItemsSourceView?.Count ?? 0);
        Lists.Ask(row.Content, ArtworkSize, this);
    }

    private PageRow Make()
    {
        var row = new PageRow { ContentTemplate = RowTemplate };
        row.Click += (_, _) => Opens?.Invoke(this, row.Content);
        return row;
    }

    /// <summary>Up and Down; past its first and last row the key is the page's.</summary>
    private void OnKeyDown(object sender, KeyRoutedEventArgs e)
    {
        if (e.Key is VirtualKey.Up or VirtualKey.Down && Focused() is { } row
            && GetElementIndex(row) + (e.Key == VirtualKey.Down ? 1 : -1) is >= 0 and var next && next < ItemsSourceView.Count
            && GetOrCreateElement(next) is PageRow beside)
        {
            UpdateLayout();
            beside.Focus(FocusState.Keyboard);
            beside.StartBringIntoView(new BringIntoViewOptions { AnimationDesired = false });
            e.Handled = true;
        }
    }

    private PageRow? Focused()
    {
        var node = XamlRoot is { } root ? FocusManager.GetFocusedElement(root) as DependencyObject : null;
        while (node is not null and not PageRow)
        {
            node = VisualTreeHelper.GetParent(node);
        }

        return node as PageRow;
    }

    /// <summary>Makes the rows, and keeps those that have gone for the next ones.</summary>
    private sealed partial class Rows(RowList list) : IElementFactory
    {
        private readonly Stack<PageRow> _spare = [];

        public UIElement GetElement(ElementFactoryGetArgs args)
        {
            ArgumentNullException.ThrowIfNull(args);
            var row = _spare.TryPop(out var spare) ? spare : list.Make();
            row.DataContext = row.Content = args.Data;
            return row;
        }

        public void RecycleElement(ElementFactoryRecycleArgs args)
        {
            ArgumentNullException.ThrowIfNull(args);
            if (args.Element is PageRow row)
            {
                _spare.Push(row);
            }
        }
    }

    private sealed partial class Peer(RowList list) : RepeaterAutomationPeer(list)
    {
        protected override AutomationControlType GetAutomationControlTypeCore() => AutomationControlType.List;
    }
}

/// <summary>A row of a <see cref="RowList"/>: a button that looks like a ListView's row and is read as one (Styles/Controls.xaml).</summary>
public sealed partial class PageRow : Button
{
    public PageRow()
    {
        Style = (Style)Application.Current.Resources["JfListedRowStyle"];
    }

    protected override AutomationPeer OnCreateAutomationPeer() => new Peer(this);

    private sealed partial class Peer(PageRow row) : ButtonAutomationPeer(row)
    {
        protected override AutomationControlType GetAutomationControlTypeCore() => AutomationControlType.ListItem;

        protected override string GetClassNameCore() => "ListViewItem";

        protected override string GetNameCore() =>
            row.ContentTemplateRoot is { } content && AutomationProperties.GetName(content) is { Length: > 0 } name ? name : base.GetNameCore();
    }
}
