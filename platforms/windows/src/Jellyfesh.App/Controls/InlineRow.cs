using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Windows.Foundation;

namespace Jellyfesh.App.Controls;

/// <summary>
/// One line of parts side by side, each given what the ones before it left: the line under a song's
/// title ("Artist · Album") and the bar's second line. The first name ends with "…" when it alone is
/// too long; the next ones get what remains, so nothing spills out of the column.
/// </summary>
public sealed partial class InlineRow : Panel
{
    protected override Size MeasureOverride(Size availableSize)
    {
        double used = 0;
        double height = 0;
        foreach (var child in Children)
        {
            var left = double.IsInfinity(availableSize.Width) ? double.PositiveInfinity : Math.Max(0, availableSize.Width - used);
            child.Measure(new Size(left, availableSize.Height));
            used += child.DesiredSize.Width;
            height = Math.Max(height, child.DesiredSize.Height);
        }

        return new Size(double.IsInfinity(availableSize.Width) ? used : Math.Min(used, availableSize.Width), height);
    }

    protected override Size ArrangeOverride(Size finalSize)
    {
        double x = 0;
        foreach (var child in Children)
        {
            var width = Math.Min(child.DesiredSize.Width, Math.Max(0, finalSize.Width - x));
            var height = Math.Min(child.DesiredSize.Height, finalSize.Height);
            child.Arrange(new Rect(x, (finalSize.Height - height) / 2, width, height));
            x += width;
        }

        return finalSize;
    }
}
