using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Media;

namespace Jellyfesh.App.Shell;

/// <summary>What stands in the visual tree.</summary>
internal static class Visuals
{
    /// <summary>The part of this name in what is made in <paramref name="root"/>, a control's template too.</summary>
    public static FrameworkElement? Named(DependencyObject root, string name)
    {
        for (var i = 0; i < VisualTreeHelper.GetChildrenCount(root); i++)
        {
            var child = VisualTreeHelper.GetChild(root, i);
            if (child is FrameworkElement part && part.Name == name)
            {
                return part;
            }

            if (Named(child, name) is { } found)
            {
                return found;
            }
        }

        return null;
    }

    /// <summary>Every <typeparamref name="T"/> that is made in <paramref name="root"/>, from the top, none inside another.</summary>
    public static IEnumerable<T> All<T>(DependencyObject root)
        where T : DependencyObject
    {
        for (var i = 0; i < VisualTreeHelper.GetChildrenCount(root); i++)
        {
            var child = VisualTreeHelper.GetChild(root, i);
            foreach (var found in child is T wanted ? [wanted] : All<T>(child))
            {
                yield return found;
            }
        }
    }
}
