using System.ComponentModel;
using Jellyfesh.Drawing;
using Jellyfesh.ViewModels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Navigation;

namespace Jellyfesh.App.Shell;

/// <summary>
/// A page whose view model listens to the core only while the page is shown (PageViewModel's
/// Activate and Deactivate), so hidden pages cost nothing; a library change while hidden reloads
/// on return. The focus can be on the page itself, as it opens (<see cref="TakeFocus"/>): a screen
/// reader then says its title. What scrolls in it goes up to the window's edge, and its bar stands clear
/// of that (<see cref="PlaceScrollBars"/>).
/// </summary>
public partial class JfPage : Page
{
    public JfPage()
    {
        Loaded += (_, _) =>
        {
            AppHost.Metrics.PropertyChanged -= OnMeasuresChanged;
            AppHost.Metrics.PropertyChanged += OnMeasuresChanged;
            PlaceScrollBars();
        };
        Unloaded += (_, _) =>
        {
            if (!IsLoaded)
            {
                AppHost.Metrics.PropertyChanged -= OnMeasuresChanged;
            }
        };
    }

    /// <summary>The page's view model, set by the derived page before it is shown.</summary>
    protected PageViewModel? PageModel { get; set; }

    /// <summary>The view model of the page shown, for the title bar's Refresh (ADR-0044).</summary>
    public PageViewModel? ShownModel => PageModel;

    /// <summary>The layout's measures (gutters, the room at the end, the title size) for the page's bindings.</summary>
    public ShellMetrics Layout => AppHost.Metrics;

    /// <summary>
    /// The focus on the page and on none of its buttons, without a ring: Space goes on playing and pausing,
    /// and Tab goes to the page's first control. The page is no stop of Tab's own.
    /// </summary>
    public void TakeFocus()
    {
        IsTabStop = true;
        Focus(FocusState.Programmatic);
    }

    /// <summary>Whether <paramref name="element"/> is the page or on it.</summary>
    public bool Holds(DependencyObject? element)
    {
        while (element is not null && !ReferenceEquals(element, this))
        {
            element = VisualTreeHelper.GetParent(element);
        }

        return element is not null;
    }

    protected override void OnLostFocus(RoutedEventArgs e)
    {
        base.OnLostFocus(e);
        if (FocusState == FocusState.Unfocused)
        {
            IsTabStop = false;
        }
    }

    protected override AutomationPeer OnCreateAutomationPeer() => new PagePeer(this);

    protected override void OnNavigatedTo(NavigationEventArgs e)
    {
        base.OnNavigatedTo(e);
        PageModel?.Activate();
        AppHost.Window.PageShown(this);
    }

    protected override void OnNavigatedFrom(NavigationEventArgs e)
    {
        PageModel?.Deactivate();
        base.OnNavigatedFrom(e);
    }

    private void OnMeasuresChanged(object? sender, PropertyChangedEventArgs e) => PlaceScrollBars();

    /// <summary>
    /// The scroll bar of what reaches the window's edge: beside the strip the window is sized by, and ending above
    /// the floating player and the window's round corner.
    /// </summary>
    private void PlaceScrollBars()
    {
        foreach (var view in Visuals.All<ScrollViewer>(this))
        {
            if (view.VerticalScrollMode == ScrollMode.Disabled
                || Visuals.All<ScrollBar>(view).LastOrDefault(bar => bar.Orientation == Orientation.Vertical) is not { } bar)
            {
                continue;
            }

            // The pages end at the window's right edge and bottom; a list may end a little before the edge.
            var beside = ActualWidth - view.TransformToVisual(this).TransformPoint(new Windows.Foundation.Point(view.ActualWidth, 0)).X;
            bar.Margin = new Thickness(0, 0, Math.Max(0, WindowOutline.Grip + 2 - beside), Math.Max(Layout.Layout.Floor, 24));
        }
    }

    /// <summary>The page for screen readers: a part of the window, named by its title, the heading of the first level that each page has.</summary>
    private sealed partial class PagePeer(JfPage page) : FrameworkElementAutomationPeer(page)
    {
        protected override AutomationControlType GetAutomationControlTypeCore() => AutomationControlType.Pane;

        protected override string GetNameCore() =>
            Visuals.All<TextBlock>(page).FirstOrDefault(t => AutomationProperties.GetHeadingLevel(t) == AutomationHeadingLevel.Level1)?.Text ?? base.GetNameCore();
    }
}
