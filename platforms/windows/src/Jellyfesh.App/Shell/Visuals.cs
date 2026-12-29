using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Media;

namespace Jellyfesh.App.Shell;

/// <summary>What stands in the visual tree.</summary>
internal static class Visuals
{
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
