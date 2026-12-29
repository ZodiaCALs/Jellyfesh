using Microsoft.UI;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Windows.Devices.Input;

namespace Jellyfesh.App.Controls;

/// <summary>
/// What a finger can hit is 44 epx even where a button's shape is smaller (docs/ui.md, "Buttons
/// (v0.1.2)"): a clear area behind the shape in the button's template (Styles/Buttons.xaml), reaching
/// past the button on every side it is short of 44, so nothing moves and nothing is drawn. WinUI helps
/// only apps in a CoreWindow with touches beside a control, not a desktop app. On a PC without a touch
/// screen it is not there: the pointer finds exactly what is drawn.
/// </summary>
public sealed partial class TouchReach : Panel
{
    /// <summary>What a finger can hit, across and down (epx).</summary>
    public const double Target = 44;

    public TouchReach()
    {
        if (!HasTouch)
        {
            Visibility = Visibility.Collapsed;
            return;
        }

        Background = new SolidColorBrush(Colors.Transparent);
        Loaded += (_, _) =>
        {
            if (VisualTreeHelper.GetParent(this) is FrameworkElement button)
            {
                button.SizeChanged -= OnButtonSizeChanged;
                button.SizeChanged += OnButtonSizeChanged;
                ReachPast(button);
            }
        };
    }

    /// <summary>This PC has a touch screen (the smoke test sets it, to try the area on a PC without one).</summary>
    public static bool HasTouch { get; set; } = new TouchCapabilities().TouchPresent > 0;

    private void OnButtonSizeChanged(object sender, SizeChangedEventArgs e) => ReachPast((FrameworkElement)sender);

    private void ReachPast(FrameworkElement button)
    {
        var across = Math.Max(0, (Target - button.ActualWidth) / 2);
        var down = Math.Max(0, (Target - button.ActualHeight) / 2);
        Margin = new Thickness(-across, -down, -across, -down);
    }
}
