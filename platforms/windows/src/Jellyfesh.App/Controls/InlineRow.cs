using Jellyfesh.Drawing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Windows.Foundation;

namespace Jellyfesh.App.Controls;

/// <summary>
/// One line of names side by side: the line under a song's title ("Artist · Album") and the bar's
/// second line. The names are links (NameLink) and the text between them their separators; what each may
/// take is <see cref="InlineParts"/>', so nothing spills out of the column and no name shows as one letter.
/// </summary>
public sealed partial class InlineRow : Panel
{
    protected override Size MeasureOverride(Size availableSize)
    {
        var parts = new List<(double Width, bool Separator)>(Children.Count);
        foreach (var child in Children)
        {
            child.Measure(new Size(double.PositiveInfinity, availableSize.Height));
            parts.Add((child.DesiredSize.Width, child is TextBlock));
        }

        var rooms = InlineParts.Fit(availableSize.Width, parts);
        double used = 0;
        double height = 0;
        for (var i = 0; i < Children.Count; i++)
        {
            if (rooms[i] < parts[i].Width)
            {
                Children[i].Measure(new Size(rooms[i], availableSize.Height));
            }

            used += rooms[i];
            height = Math.Max(height, Children[i].DesiredSize.Height);
        }

        return new Size(used, height);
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
