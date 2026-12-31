using Jellyfesh.App.Platform;
using Jellyfesh.Drawing;
using Microsoft.UI.Input;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Media;
using Windows.Foundation;
using Windows.Graphics;

namespace Jellyfesh.App.Shell;

/// <summary>
/// What of the window Windows is asked about, and what takes the pointer itself. The title bar moves the
/// window, and the window's outline sizes it while the app draws the frame (RoundFrame answers for both);
/// in the title bar Back and Refresh, the top bar's places and its search field, and a notice that stands
/// there are the content's. All of it is told to Windows as regions, again whenever one of them has moved,
/// come or gone or the window has another size or shape (<see cref="Changed"/>), once the layout that did
/// it is done.
/// </summary>
internal sealed class TitleRegions
{
    private readonly InputNonClientPointerSource _source;
    private readonly FrameworkElement _root;
    private readonly RoundFrame _frame;
    private readonly nint _hwnd;
    private readonly Func<double> _strip;
    private readonly Func<IEnumerable<FrameworkElement>> _elements;
    private readonly Func<IEnumerable<(WindowPart Part, Rect Place)>> _buttons;
    private RectInt32[] _through = [];
    private RectInt32[] _asked = [];
    private bool _changed = true;
    private bool _telling;

    /// <param name="window">The window whose title bar it is.</param>
    /// <param name="root">The window's content.</param>
    /// <param name="frame">The window's frame.</param>
    /// <param name="strip">How high the title bar is.</param>
    /// <param name="elements">Everything that takes the pointer in the title bar when it shows.</param>
    /// <param name="buttons">The window's own buttons, where they take the pointer.</param>
    public TitleRegions(
        Window window, FrameworkElement root, RoundFrame frame, Func<double> strip, Func<IEnumerable<FrameworkElement>> elements,
        Func<IEnumerable<(WindowPart Part, Rect Place)>> buttons)
    {
        _source = InputNonClientPointerSource.GetForWindowId(window.AppWindow.Id);
        _root = root;
        _frame = frame;
        _hwnd = WinRT.Interop.WindowNative.GetWindowHandle(window);
        _strip = strip;
        _elements = elements;
        _buttons = buttons;
        root.LayoutUpdated += OnLayoutUpdated;
        _source.RegionsChanged += OnRegionsChanged;

        // Closing lays the content out once more, when the window has no regions any longer.
        window.Closed += (_, _) =>
        {
            root.LayoutUpdated -= OnLayoutUpdated;
            _source.RegionsChanged -= OnRegionsChanged;
        };
    }

    /// <summary>How often the regions were put back after the Windows App SDK's title bar had put its own there (the smoke test logs it).</summary>
    internal int PutBack { get; private set; }

    /// <summary>One of the elements may have moved, come or gone, or the window has another shape: the regions follow after the next layout.</summary>
    public void Changed()
    {
        _changed = true;
        _root.InvalidateArrange();
    }

    private void OnLayoutUpdated(object? sender, object e)
    {
        if (!_changed || _root.XamlRoot is not { } xaml || !Win32.GetClientRect(_hwnd, out var all))
        {
            return;
        }

        _changed = false;
        var scale = xaml.RasterizationScale;
        var corner = _frame.Shown;
        var through = _elements().Where(IsShown).SelectMany(element => Region(element, scale, corner)).Where(r => r.Width > 0 && r.Height > 0).ToArray();
        if (!through.SequenceEqual(_through))
        {
            _through = through;
            _source.SetRegionRects(NonClientRegionKind.Passthrough, through);
        }

        _frame.Buttons = [.. _buttons().Select(b => (b.Part, ToPixels(Region(b.Place, scale))))];
        var asked = new List<RectInt32> { new(0, 0, all.Right, (int)Math.Round(_strip() * scale)) };
        if (_frame is { IsOwn: true, IsMaximised: false })
        {
            asked.AddRange(WindowOutline.Grips(all.Right, all.Bottom, _frame.Shown * scale, scale).Select(ToRect));
        }

        Ask([.. asked]);
    }

    private void Ask(RectInt32[] asked)
    {
        if (!asked.SequenceEqual(_asked))
        {
            _asked = asked;
            Tell();
        }
    }

    private void Tell()
    {
        _telling = true;
        try
        {
            _source.SetRegionRects(NonClientRegionKind.Caption, _asked);
        }
        finally
        {
            _telling = false;
        }
    }

    /// <summary>The Windows App SDK's own title bar puts its regions back at times, all but those the content's pointer passes through: ours again.</summary>
    private void OnRegionsChanged(InputNonClientPointerSource sender, NonClientRegionsChangedEventArgs args)
    {
        if (!_telling && args.ChangedRegions.Contains(NonClientRegionKind.Caption) && !sender.GetRegionRects(NonClientRegionKind.Caption).SequenceEqual(_asked))
        {
            PutBack++;
            _root.DispatcherQueue.TryEnqueue(Tell);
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

    /// <summary>Where an element takes the pointer: all of it, but a round button in the window's corner only its circle.</summary>
    private static IEnumerable<RectInt32> Region(FrameworkElement element, double scale, double corner)
    {
        var bounds = element.TransformToVisual(null).TransformBounds(new Rect(0, 0, element.ActualWidth, element.ActualHeight));
        var all = Region(bounds, scale);
        return element is ButtonBase && Math.Abs(bounds.Width - bounds.Height) < 1 && bounds.X < corner && bounds.Y < corner
            ? WindowOutline.Disc(ToPixels(all)).Select(ToRect)
            : [all];
    }

    private static RectInt32 Region(Rect bounds, double scale) =>
        new((int)Math.Floor(bounds.X * scale), (int)Math.Floor(bounds.Y * scale), (int)Math.Ceiling(bounds.Width * scale), (int)Math.Ceiling(bounds.Height * scale));

    private static PixelRect ToPixels(RectInt32 r) => new(r.X, r.Y, r.Width, r.Height);

    private static RectInt32 ToRect(PixelRect r) => new(r.X, r.Y, r.Width, r.Height);
}
