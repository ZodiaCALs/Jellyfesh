using Jellyfesh.Drawing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;

namespace Jellyfesh.App.Controls;

/// <summary>
/// A button held down is a little smaller and springs back when it is let go (ADR-0056, Movement.Press). One look at the
/// pointer for a whole window, popover or dialog rather than one for each button, as rows alone have thousands. Tabs, places and
/// round marks have a mark that glides instead.
/// </summary>
internal static class Presses
{
    /// <summary>The edge of a wide button goes in no further than this, so that it is still under the finger that holds it.</summary>
    private const double Most = 4;

    public static void Follow(UIElement root)
    {
        Control? held = null;
        root.AddHandler(UIElement.PointerPressedEvent, new PointerEventHandler((_, e) =>
        {
            LetGo();
            if (ButtonOf(e.OriginalSource as DependencyObject, root) is { IsEnabled: true } button)
            {
                held = button;
                Hold(button);
            }
        }), handledEventsToo: true);
        var up = new PointerEventHandler((_, _) => LetGo());
        root.AddHandler(UIElement.PointerReleasedEvent, up, handledEventsToo: true);
        root.AddHandler(UIElement.PointerCanceledEvent, up, handledEventsToo: true);
        root.AddHandler(UIElement.PointerCaptureLostEvent, up, handledEventsToo: true);

        void LetGo()
        {
            if (held is { } button)
            {
                held = null;
                Motion.Scale(button, 1, Movement.Press(Motion.Moving).Pace);
            }
        }
    }

    private static void Hold(Control button)
    {
        var (scale, pace) = Movement.Press(Motion.Moving);
        if (scale < 1 && button.ActualWidth > 0)
        {
            Motion.Centre(button);
            Motion.Scale(button, Math.Max(scale, 1 - (2 * Most / button.ActualWidth)), pace);
        }
    }

    /// <summary>The button of its own, or the choice that opens its list, that a press inside <paramref name="root"/> is on, if it is on one.</summary>
    internal static Control? ButtonOf(DependencyObject? pressed, UIElement root)
    {
        for (; pressed is not null && !ReferenceEquals(pressed, root); pressed = VisualTreeHelper.GetParent(pressed))
        {
            if (pressed is ButtonBase or ComboBox)
            {
                return pressed is RadioButton or CheckBox ? null : (Control)pressed;
            }
        }

        return null;
    }
}
