using System.ComponentModel;
using Jellyfesh.App.Shell;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace Jellyfesh.App.Controls;

/// <summary>
/// A shelf of covers (JfShelfStyle) goes on past the page's own margin to the window's edge, where its covers go out of sight,
/// instead of being cut off in the page; scrolled to its end, the last one stands where the rest of the page ends.
/// </summary>
public static class Shelf
{
    public static readonly DependencyProperty ReachesProperty =
        DependencyProperty.RegisterAttached("Reaches", typeof(bool), typeof(Shelf), new PropertyMetadata(false, OnChanged));

    public static bool GetReaches(DependencyObject shelf) => (bool)shelf.GetValue(ReachesProperty);

    public static void SetReaches(DependencyObject shelf, bool reaches) => shelf.SetValue(ReachesProperty, reaches);

    private static void OnChanged(DependencyObject d, DependencyPropertyChangedEventArgs e)
    {
        if (d is not GridView shelf || e.NewValue is not true)
        {
            return;
        }

        var follows = false;
        shelf.Loaded += (_, _) => Follow(true);
        shelf.Unloaded += (_, _) => Follow(shelf.IsLoaded);

        void Follow(bool on)
        {
            if (on)
            {
                Fit();
            }

            if (on == follows)
            {
                return;
            }

            follows = on;
            if (on)
            {
                AppHost.Metrics.PropertyChanged += OnMetricsChanged;
            }
            else
            {
                AppHost.Metrics.PropertyChanged -= OnMetricsChanged;
            }
        }

        void OnMetricsChanged(object? sender, PropertyChangedEventArgs args) => Fit();

        void Fit()
        {
            var gutter = AppHost.Metrics.Layout.PageGutter;
            var (margin, padding) = (shelf.Margin, shelf.Padding);
            if (margin.Right != -gutter)
            {
                shelf.Margin = margin with { Right = -gutter };
                shelf.Padding = padding with { Right = gutter };
            }
        }
    }
}
