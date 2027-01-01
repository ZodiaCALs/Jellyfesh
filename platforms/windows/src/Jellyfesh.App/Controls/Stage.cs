using Jellyfesh.Drawing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;

namespace Jellyfesh.App.Controls;

/// <summary>
/// The parts of a page that opens from a cover (ADR-0056): <c>controls:Stage.Part="0"</c> is the page's own cover, into which
/// the card's grows; 1, 2 and so on rise after one another: the title, the lines under it, the buttons. Any other way to
/// the page (a row, a name, Back) shows them with it.
/// </summary>
public static class Stage
{
    /// <summary>-1: no part of it.</summary>
    public static readonly DependencyProperty PartProperty =
        DependencyProperty.RegisterAttached("Part", typeof(int), typeof(Stage), new PropertyMetadata(-1, OnPartChanged));

    /// <summary>On a page: its cover, once it is there.</summary>
    private static readonly DependencyProperty CoverProperty =
        DependencyProperty.RegisterAttached("Cover", typeof(FrameworkElement), typeof(Stage), new PropertyMetadata(null));

    /// <summary>The page that is opening from a cover.</summary>
    private static WeakReference<Page>? _opening;

    public static int GetPart(DependencyObject element) => (int)element.GetValue(PartProperty);

    public static void SetPart(DependencyObject element, int part) => element.SetValue(PartProperty, part);

    /// <summary>The page's own cover, for its way back.</summary>
    public static FrameworkElement? CoverOf(Page page) => (FrameworkElement?)page.GetValue(CoverProperty);

    /// <summary>This page opens from the cover that has just left for it (null: the next one opens without).</summary>
    public static void Open(Page? page) => _opening = page is null ? null : new(page);

    private static void OnPartChanged(DependencyObject element, DependencyPropertyChangedEventArgs e)
    {
        if (element is FrameworkElement part && (int)e.OldValue < 0)
        {
            part.Loaded += OnLoaded;
        }
    }

    private static void OnLoaded(object sender, RoutedEventArgs e)
    {
        var part = (FrameworkElement)sender;
        if (PageOf(part) is not { } page)
        {
            return;
        }

        var number = GetPart(part);
        if (number == 0)
        {
            page.SetValue(CoverProperty, part);
        }

        if (_opening is null || !_opening.TryGetTarget(out var opening) || !ReferenceEquals(opening, page))
        {
            return;
        }

        if (number > 0)
        {
            Motion.Come(part, Movement.StageComes(Motion.Moving, number), fresh: true);
        }
        else if (!PageCover.Arrive(part))
        {
            Motion.Come(part, Movement.StageComes(Motion.Moving, 0), fresh: true);
        }
    }

    private static Page? PageOf(DependencyObject? element)
    {
        while (element is not null and not Page)
        {
            element = VisualTreeHelper.GetParent(element);
        }

        return element as Page;
    }
}
