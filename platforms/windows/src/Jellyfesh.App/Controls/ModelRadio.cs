using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using VirtualKey = Windows.System.VirtualKey;

namespace Jellyfesh.App.Controls;

/// <summary>
/// The round mark of an on-device model (docs/models.md), with the words that go with it. The core says which one is used,
/// and choosing one that is not here yet asks first: so a click, Space or Narrator's Select only runs its command, and the
/// mark moves when the core has. Up and Down go from one row's mark to the next, as in any group of them; the rows are an
/// ItemsRepeater's, whose buttons stand between the marks.
/// </summary>
public sealed partial class ModelRadio : RadioButton
{
    public ModelRadio()
    {
        Loaded += (_, _) => Count();
    }

    /// <summary>In place of WinUI's, which would fill the mark at once.</summary>
    protected override void OnToggle()
    {
    }

    protected override void OnPreviewKeyDown(KeyRoutedEventArgs e)
    {
        ArgumentNullException.ThrowIfNull(e);
        if (e.Key is VirtualKey.Up or VirtualKey.Down && Beside(e.Key == VirtualKey.Down ? 1 : -1) is { } next)
        {
            next.Focus(FocusState.Keyboard);
            next.StartBringIntoView();
            e.Handled = true;
        }

        base.OnPreviewKeyDown(e);
    }

    /// <summary>"2 of 10", for Narrator.</summary>
    private void Count()
    {
        if (Row() is var (list, index))
        {
            AutomationProperties.SetPositionInSet(this, index + 1);
            AutomationProperties.SetSizeOfSet(this, list.ItemsSourceView.Count);
        }
    }

    private ModelRadio? Beside(int step) =>
        Row() is var (list, index) && index + step >= 0 && index + step < list.ItemsSourceView.Count && list.TryGetElement(index + step) is { } row ? In(row) : null;

    /// <summary>The list, and this row's place in it.</summary>
    private (ItemsRepeater List, int Index)? Row()
    {
        for (DependencyObject child = this; VisualTreeHelper.GetParent(child) is { } parent; child = parent)
        {
            if (parent is ItemsRepeater list && child is UIElement row && list.GetElementIndex(row) is >= 0 and var index)
            {
                return (list, index);
            }
        }

        return null;
    }

    private static ModelRadio? In(DependencyObject element)
    {
        if (element is ModelRadio found)
        {
            return found;
        }

        for (var i = 0; i < VisualTreeHelper.GetChildrenCount(element); i++)
        {
            if (In(VisualTreeHelper.GetChild(element, i)) is { } inside)
            {
                return inside;
            }
        }

        return null;
    }
}
