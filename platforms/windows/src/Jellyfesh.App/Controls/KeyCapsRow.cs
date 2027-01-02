using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;

namespace Jellyfesh.App.Controls;

/// <summary>
/// Keys as key caps, each in a box of its own (docs/ui.md, "Keyboard"; Settings › About, and the rows of
/// Customize's Shortcut Keys): one key's caps 4 apart, two keys 12. The view beside it names them to
/// screen readers.
/// </summary>
public sealed partial class KeyCapsRow : StackPanel
{
    public static readonly DependencyProperty ChordsProperty =
        DependencyProperty.Register(nameof(Chords), typeof(object), typeof(KeyCapsRow), new PropertyMetadata(null, (d, _) => ((KeyCapsRow)d).Draw()));

    public static readonly DependencyProperty CapsProperty =
        DependencyProperty.Register(nameof(Caps), typeof(object), typeof(KeyCapsRow), new PropertyMetadata(null, (d, e) => ((KeyCapsRow)d).Chords = e.NewValue is IReadOnlyList<string> caps ? new[] { caps } : null));

    public KeyCapsRow()
    {
        Orientation = Orientation.Horizontal;
        Spacing = 12;
        AutomationProperties.SetAccessibilityView(this, AccessibilityView.Raw);
    }

    /// <summary>The keys, each a list of its caps (IReadOnlyList of IReadOnlyList of string).</summary>
    public object? Chords
    {
        get => GetValue(ChordsProperty);
        set => SetValue(ChordsProperty, value);
    }

    /// <summary>One key's caps (IReadOnlyList of string).</summary>
    public object? Caps
    {
        get => GetValue(CapsProperty);
        set => SetValue(CapsProperty, value);
    }

    private void Draw()
    {
        Children.Clear();
        var resources = Application.Current.Resources;
        foreach (var chord in Chords as IEnumerable<IReadOnlyList<string>> ?? [])
        {
            var row = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 4 };
            foreach (var cap in chord)
            {
                row.Children.Add(new Border
                {
                    Style = (Style)resources["JfKeyCapStyle"],
                    Child = new TextBlock { Text = cap, Style = (Style)resources["JfKeyCapText"] },
                });
            }

            Children.Add(row);
        }
    }
}
