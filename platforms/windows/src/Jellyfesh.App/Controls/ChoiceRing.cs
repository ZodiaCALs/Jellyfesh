using Jellyfesh.App.Theming;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Media;

namespace Jellyfesh.App.Controls;

/// <summary>
/// The ring around a choice's picture in Settings › Appearance (Theme, Now Playing Backdrop), as
/// macOS draws it: the picture 4 epx inside a ring of radius r-lg, line-soft and 1 epx wide, the
/// accent and 2 epx wide on the chosen one, never moving the picture. It follows the radio button
/// it is in (JfChoiceTileStyle), whose label below takes the accent text when chosen.
/// </summary>
public sealed partial class ChoiceRing : Grid
{
    /// <summary>The ring, over the picture and reaching out across the padding (so its width never moves the picture).</summary>
    private readonly Border _ring = new() { IsHitTestVisible = false, Margin = new Thickness(-4) };
    private ToggleButton? _choice;
    private bool _hovered;

    public ChoiceRing()
    {
        Padding = new Thickness(4);
        HorizontalAlignment = HorizontalAlignment.Center;
        _ring.CornerRadius = new CornerRadius(TokenValues.Number("Radius.Lg"));
        AutomationProperties.SetAccessibilityView(this, AccessibilityView.Raw);
        Loaded += (_, _) => Follow();
        Unloaded += (_, _) => Follow(stop: true);
    }

    private void Follow(bool stop = false)
    {
        if (_choice is not null)
        {
            _choice.Checked -= OnChanged;
            _choice.Unchecked -= OnChanged;
            _choice.PointerEntered -= OnEntered;
            _choice.PointerExited -= OnExited;
            _choice.PointerCanceled -= OnExited;
            _choice = null;
        }

        if (stop)
        {
            return;
        }

        if (!Children.Contains(_ring))
        {
            Children.Add(_ring); // last, over the picture
        }

        DependencyObject? node = this;
        while (node is not null and not ToggleButton)
        {
            node = VisualTreeHelper.GetParent(node);
        }

        _choice = node as ToggleButton;
        if (_choice is not null)
        {
            _choice.Checked += OnChanged;
            _choice.Unchecked += OnChanged;
            _choice.PointerEntered += OnEntered;
            _choice.PointerExited += OnExited;
            _choice.PointerCanceled += OnExited;
        }

        Draw();
    }

    private void OnChanged(object sender, RoutedEventArgs e) => Draw();

    private void OnEntered(object sender, Microsoft.UI.Xaml.Input.PointerRoutedEventArgs e)
    {
        _hovered = true;
        Draw();
    }

    private void OnExited(object sender, Microsoft.UI.Xaml.Input.PointerRoutedEventArgs e)
    {
        _hovered = false;
        Draw();
    }

    private void Draw()
    {
        var chosen = _choice?.IsChecked == true;
        var resources = Application.Current.Resources;
        _ring.BorderThickness = new Thickness(chosen ? 2 : 1);
        _ring.BorderBrush = (Brush)resources[chosen ? "JfAccent" : _hovered ? "JfLineStrong" : "JfLineSoft"];
    }
}
