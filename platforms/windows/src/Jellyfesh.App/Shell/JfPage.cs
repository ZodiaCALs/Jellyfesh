using Jellyfesh.ViewModels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Navigation;

namespace Jellyfesh.App.Shell;

/// <summary>
/// A page whose view model listens to the core only while the page is shown (PageViewModel's
/// Activate and Deactivate), so hidden pages cost nothing; a library change while hidden reloads
/// on return. The focus can be on the page itself, as it opens (<see cref="TakeFocus"/>): a screen
/// reader then says its title.
/// </summary>
public partial class JfPage : Page
{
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

    /// <summary>The page for screen readers: a part of the window, named by its title, the heading of the first level that each page has.</summary>
    private sealed partial class PagePeer(JfPage page) : FrameworkElementAutomationPeer(page)
    {
        protected override AutomationControlType GetAutomationControlTypeCore() => AutomationControlType.Pane;

        protected override string GetNameCore() => Title(page) ?? base.GetNameCore();

        private static string? Title(DependencyObject element)
        {
            if (element is TextBlock text && AutomationProperties.GetHeadingLevel(text) == AutomationHeadingLevel.Level1)
            {
                return text.Text;
            }

            for (var i = 0; i < VisualTreeHelper.GetChildrenCount(element); i++)
            {
                if (Title(VisualTreeHelper.GetChild(element, i)) is { } title)
                {
                    return title;
                }
            }

            return null;
        }
    }
}
