using Jellyfesh.App.Shell;
using Jellyfesh.App.Theming;
using Jellyfesh.Drawing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;

namespace Jellyfesh.App.Controls;

/// <summary>
/// The play button over a row's artwork (docs/ui.md, "Rows and cards"; the web's ItemRow): the
/// play glyph on the scrim while the row is pointed at or has keyboard focus. It is the row's own:
/// a click passes through to the row, which plays from there as choosing it (a click, Enter) does,
/// and Narrator reads the row. A row that cannot play here shows none. The glyph is made when it first shows.
/// </summary>
public sealed partial class RowPlayGlyph : Grid
{
    public static readonly DependencyProperty IsPlayableProperty =
        DependencyProperty.Register(nameof(IsPlayable), typeof(bool), typeof(RowPlayGlyph), new PropertyMetadata(true, (d, _) => ((RowPlayGlyph)d).Update()));

    private readonly RowHover _row;
    private bool _shown;

    public RowPlayGlyph()
    {
        IsHitTestVisible = false;
        Opacity = 0;
        Style = (Style)Application.Current.Resources["JfRowShadeStyle"];
        AutomationProperties.SetAccessibilityView(this, AccessibilityView.Raw);
        _row = new RowHover(this, Update);
    }

    /// <summary>Made while the pointer is already over its row: shown once loaded, until the pointer leaves.</summary>
    public bool PointedAtFirst
    {
        get => _row.PointedAtFirst;
        set => _row.PointedAtFirst = value;
    }

    /// <summary>Choosing the row plays it here (a song that only opens its link shows no play button).</summary>
    public bool IsPlayable
    {
        get => (bool)GetValue(IsPlayableProperty);
        set => SetValue(IsPlayableProperty, value);
    }

    /// <summary>Fades in or out when the row's state changes.</summary>
    private void Update()
    {
        var shown = _row is not null && _row.IsActive && IsPlayable;
        if (shown == _shown)
        {
            return;
        }

        _shown = shown;
        if (Children.Count == 0)
        {
            Children.Add(new StrokeIcon
            {
                Data = Bind.Glyph("IconPlay"),
                Filled = true,
                Size = 18,
                Foreground = (Brush)Application.Current.Resources["JfOnAccent"],
                HorizontalAlignment = HorizontalAlignment.Center,
                VerticalAlignment = VerticalAlignment.Center,
            });
        }

        Motion.Show(this, shown, Movement.Pointed(Motion.Moving));
    }
}
