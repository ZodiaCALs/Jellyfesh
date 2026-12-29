using System.Globalization;
using System.Text;
using Jellyfesh.Drawing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Shapes;
using Windows.Foundation;

namespace Jellyfesh.App.Shell;

/// <summary>
/// The smoke test's look at every shape (docs/windows.md, "One shape for every button"). WinUI draws
/// a corner radius larger than half an element's shorter side as a flat ellipse; Theming/Corners fits
/// the radii, and in v0.1.1 lost what it knew about an element once .NET had collected the element's
/// managed wrapper. So this collects before each page, section and pane is laid out for the first
/// time, resizes the window, and then walks everything that is drawn. Every shape that is not round
/// is logged with where it is, and the test fails at its end, with all of them known. A focus ring is a
/// shape too: WinUI's radio buttons keep theirs 7 epx away at the sides and 3 above and below, which made
/// an oval around a round place.
/// </summary>
internal sealed class SmokeShapes
{
    private readonly SortedDictionary<string, string> _wrong = new(StringComparer.Ordinal);
    private readonly SortedDictionary<string, string> _cut = new(StringComparer.Ordinal);
    private int _seen;

    /// <summary>
    /// Collects every managed object nothing refers to, as .NET does by itself sooner or later: the
    /// wrapper of an element without a name or a binding is one.
    /// </summary>
    public static void Collect()
    {
        GC.Collect();
        GC.Collect();
    }

    /// <summary>Looks at all the window now shows, after a collection and a change of its size.</summary>
    public async Task CheckAsync(MainWindow window, string where)
    {
        Collect();
        await window.NudgeForSmokeTestAsync();
        Look(window.ContentRoot, where);
        foreach (var popup in VisualTreeHelper.GetOpenPopupsForXamlRoot(window.ContentRoot.XamlRoot))
        {
            if (popup.Child is { } child)
            {
                Look(child, where);
            }
        }
    }

    /// <summary>Looks at all another window shows, after a collection.</summary>
    public void Check(FrameworkElement root, string where)
    {
        Collect();
        root.UpdateLayout();
        Look(root, where);
    }

    /// <summary>Logs what was found, and fails the smoke test when a shape is not round.</summary>
    public void Finish()
    {
        AppLog.Write(string.Create(CultureInfo.InvariantCulture, $"smoke test: {_seen} rounded shapes looked at, {_wrong.Count} not round"));
        foreach (var (what, how) in _wrong)
        {
            AppLog.Write($"smoke test: not round: {what}: {how}");
        }

        AppLog.Write($"smoke test: {_cut.Count} focus rings are cut");
        foreach (var (what, how) in _cut)
        {
            AppLog.Write($"smoke test: a cut ring: {what}: {how}");
        }

        if (_wrong.Count > 0)
        {
            throw new InvalidOperationException(
                $"{_wrong.Count} shapes are drawn with corners that are not round, the first: {_wrong.First().Key}: {_wrong.First().Value}");
        }
    }

    private void Look(DependencyObject element, string where)
    {
        // WinUI's own scroll bars draw themselves: a 2 epx line with a radius of 3 at rest.
        if (element is ScrollBar or UIElement { Visibility: Visibility.Collapsed })
        {
            return;
        }

        if (element is FrameworkElement { ActualWidth: > 0, ActualHeight: > 0 } drawn && Radii(drawn) is { Length: > 0 } radii)
        {
            _seen++;
            var worst = radii.FirstOrDefault(r => !CornerFit.IsRound(drawn.ActualWidth, drawn.ActualHeight, r), -1);
            if (worst >= 0)
            {
                var radius = double.IsInfinity(worst) ? "not a circle" : string.Create(CultureInfo.InvariantCulture, $"with a radius of {worst:0.#}");
                _wrong.TryAdd(Describe(drawn), string.Create(CultureInfo.InvariantCulture,
                    $"{drawn.ActualWidth:0.#} x {drawn.ActualHeight:0.#} epx, {radius} (first seen: {where})"));
            }
        }

        if (element is Control { ActualWidth: > 0, ActualHeight: > 0 } control && RingIsUneven(control))
        {
            _wrong.TryAdd("the focus ring of " + Describe(control), $"{control.FocusVisualMargin} around a round control (first seen: {where})");
        }

        if (element is Control { ActualWidth: > 0, ActualHeight: > 0 } ringed && CutsRing(ringed) is { } cut)
        {
            _cut.TryAdd("the focus ring of " + Describe(ringed), $"{cut} (first seen: {where})");
        }

        var children = VisualTreeHelper.GetChildrenCount(element);
        for (var i = 0; i < children; i++)
        {
            Look(VisualTreeHelper.GetChild(element, i), where);
        }
    }

    /// <summary>Whether the system's focus ring around a circle or a capsule is not one itself: its corners are the control's, moved out by each side's margin.</summary>
    private static bool RingIsUneven(Control control)
    {
        var margin = control.FocusVisualMargin;
        return control is { UseSystemFocusVisuals: true, IsTabStop: true }
            && control.CornerRadius.TopLeft >= (Math.Min(control.ActualWidth, control.ActualHeight) / 2) - 0.5
            && (margin.Left != margin.Top || margin.Left != margin.Right || margin.Left != margin.Bottom);
    }

    /// <summary>
    /// What cuts the ring around a control that shows whole itself: the edge of what scrolls, at the end of its
    /// scrolling (elsewhere a person scrolls on), or a card, whose corners clip what is in it.
    /// </summary>
    private static string? CutsRing(Control control)
    {
        var margin = control.FocusVisualMargin;
        if (control is not { UseSystemFocusVisuals: true, IsTabStop: true } || margin is { Left: >= 0, Top: >= 0, Right: >= 0, Bottom: >= 0 })
        {
            return null;
        }

        for (var parent = VisualTreeHelper.GetParent(control); parent is not null; parent = VisualTreeHelper.GetParent(parent))
        {
            double width, height;
            var (left, top, right, bottom) = (true, true, true, true);
            if (parent is ScrollViewer scroller && !scroller.CanContentRenderOutsideBounds)
            {
                (width, height) = (scroller.ViewportWidth, scroller.ViewportHeight);
                (left, right) = (scroller.HorizontalOffset < 1, scroller.HorizontalOffset > scroller.ScrollableWidth - 1);
                (top, bottom) = (scroller.VerticalOffset < 1, scroller.VerticalOffset > scroller.ScrollableHeight - 1);
            }
            else if (parent is FrameworkElement card && Radii(card).Length > 0)
            {
                (width, height) = (card.ActualWidth, card.ActualHeight);
            }
            else
            {
                continue;
            }

            var own = control.TransformToVisual((UIElement)parent).TransformBounds(new Rect(0, 0, control.ActualWidth, control.ActualHeight));
            if (own.Left < -0.5 || own.Top < -0.5 || own.Right > width + 0.5 || own.Bottom > height + 0.5)
            {
                return null; // part of it is out of sight too
            }

            string[] cut =
            [
                left && own.Left + margin.Left < -0.5 ? "left" : string.Empty,
                top && own.Top + margin.Top < -0.5 ? "top" : string.Empty,
                right && own.Right - margin.Right > width + 0.5 ? "right" : string.Empty,
                bottom && own.Bottom - margin.Bottom > height + 0.5 ? "bottom" : string.Empty,
            ];
            if (cut.Any(side => side.Length > 0))
            {
                return $"cut by {Called((FrameworkElement)parent)} at its {string.Join(", ", cut.Where(side => side.Length > 0))}";
            }
        }

        return null;
    }

    /// <summary>
    /// The radii an element draws itself, none for one without corners. A Control has a CornerRadius
    /// too, but the parts of its template draw it, so they are looked at.
    /// </summary>
    private static double[] Radii(FrameworkElement element)
    {
        CornerRadius radius;
        switch (element)
        {
            case Ellipse:
                return [double.PositiveInfinity]; // round only as a circle
            case Rectangle rectangle:
                return rectangle is { RadiusX: 0, RadiusY: 0 } ? [] : [Math.Max(rectangle.RadiusX, rectangle.RadiusY)];
            case Border border:
                radius = border.CornerRadius;
                break;
            case Grid grid:
                radius = grid.CornerRadius;
                break;
            case StackPanel stack:
                radius = stack.CornerRadius;
                break;
            case RelativePanel panel:
                radius = panel.CornerRadius;
                break;
            case ContentPresenter presenter:
                radius = presenter.CornerRadius;
                break;
            default:
                return [];
        }

        return radius == default ? [] : [radius.TopLeft, radius.TopRight, radius.BottomRight, radius.BottomLeft];
    }

    /// <summary>The element, the text in it, and what it is in: "Grid Root ("Welcome Guide…") in Button, StackPanel AboutPanel, SettingsPage".</summary>
    private static string Describe(FrameworkElement element)
    {
        var text = new StringBuilder(Called(element));
        if (FirstText(element) is { } label)
        {
            text.Append(" (\"").Append(label).Append("\")");
        }

        var separator = " in ";
        for (var parent = VisualTreeHelper.GetParent(element); parent is not null; parent = VisualTreeHelper.GetParent(parent))
        {
            // The nearest control, what has a name, and the app's own views say where it is.
            var own = parent.GetType().Namespace?.StartsWith("Jellyfesh", StringComparison.Ordinal) == true;
            if (parent is FrameworkElement around && (own || around.Name.Length > 0 || parent is ButtonBase))
            {
                text.Append(separator).Append(Called(around));
                separator = ", ";
            }
        }

        return text.ToString();
    }

    private static string Called(FrameworkElement element) =>
        element.Name.Length > 0 ? $"{element.GetType().Name} {element.Name}" : element.GetType().Name;

    private static string? FirstText(DependencyObject element)
    {
        if (element is TextBlock { Text.Length: > 0 } text)
        {
            return text.Text.Length > 40 ? text.Text[..40] : text.Text;
        }

        var children = VisualTreeHelper.GetChildrenCount(element);
        for (var i = 0; i < children; i++)
        {
            if (FirstText(VisualTreeHelper.GetChild(element, i)) is { } found)
            {
                return found;
            }
        }

        return null;
    }
}
