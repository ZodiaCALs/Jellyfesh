using Microsoft.UI.Input;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Media;
using Windows.Foundation;
using Windows.Graphics;

namespace Jellyfesh.App.Shell;

/// <summary>
/// What in the title bar takes the pointer itself: Back and Refresh, the top bar's places and its search
/// field, a notice that stands there. Everything else in the title bar moves the window (Window.SetTitleBar),
/// so what these cover is given to Windows as pass-through regions, again whenever one of them has moved,
/// come or gone (<see cref="Changed"/>), once the layout that did it is done.
/// </summary>
internal sealed class TitleRegions
{
    private readonly InputNonClientPointerSource _source;
    private readonly FrameworkElement _root;
    private readonly Func<IEnumerable<FrameworkElement>> _elements;
    private RectInt32[] _set = [];
    private bool _changed = true;

    /// <param name="window">The window whose title bar it is.</param>
    /// <param name="root">The window's content.</param>
    /// <param name="elements">Everything that takes the pointer in the title bar when it shows.</param>
    public TitleRegions(Window window, FrameworkElement root, Func<IEnumerable<FrameworkElement>> elements)
    {
        _source = InputNonClientPointerSource.GetForWindowId(window.AppWindow.Id);
        _root = root;
        _elements = elements;
        root.LayoutUpdated += OnLayoutUpdated;

        // Closing lays the content out once more, when the window has no regions any longer.
        window.Closed += (_, _) => root.LayoutUpdated -= OnLayoutUpdated;
    }

    /// <summary>One of the elements may have moved, come or gone: the regions follow after the next layout.</summary>
    public void Changed()
    {
        _changed = true;
        _root.InvalidateArrange();
    }

    private void OnLayoutUpdated(object? sender, object e)
    {
        if (!_changed || _root.XamlRoot is not { } xaml)
        {
            return;
        }

        _changed = false;
        var scale = xaml.RasterizationScale;
        var regions = _elements().Where(IsShown).Select(element => Region(element, scale)).Where(r => r.Width > 0 && r.Height > 0).ToArray();
        if (!regions.SequenceEqual(_set))
        {
            _set = regions;
            _source.SetRegionRects(NonClientRegionKind.Passthrough, regions);
        }
    }

    /// <summary>Whether the element and everything around it shows and takes the pointer.</summary>
    private static bool IsShown(FrameworkElement element)
    {
        if (!element.IsLoaded || element.ActualWidth <= 0 || element.ActualHeight <= 0)
        {
            return false;
        }

        for (DependencyObject? around = element; around is UIElement shown; around = VisualTreeHelper.GetParent(around))
        {
            if (shown.Visibility != Visibility.Visible || !shown.IsHitTestVisible)
            {
                return false;
            }
        }

        return true;
    }

    private static RectInt32 Region(FrameworkElement element, double scale)
    {
        var bounds = element.TransformToVisual(null).TransformBounds(new Rect(0, 0, element.ActualWidth, element.ActualHeight));
        return new RectInt32((int)Math.Floor(bounds.X * scale), (int)Math.Floor(bounds.Y * scale), (int)Math.Ceiling(bounds.Width * scale), (int)Math.Ceiling(bounds.Height * scale));
    }
}
