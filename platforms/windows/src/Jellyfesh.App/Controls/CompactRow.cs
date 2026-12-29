using Jellyfesh.App.Shell;
using Jellyfesh.App.Theming;
using Jellyfesh.Drawing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;

namespace Jellyfesh.App.Controls;

/// <summary>
/// A row of Home's Compact layout (ADR-0050; Styles/Templates.xaml, CompactSongTemplate and
/// CompactAlbumTemplate): the cover 6 epx from the row's edges, the names, and a song's length at the
/// end, whose place More takes while the row is pointed at or has the keyboard's focus. The fill under
/// the pointer, and the soft accent of the song that plays, follow the corners of the card the rows are
/// on (Settings' and Home's grouped surface, 8 epx around them).
/// </summary>
public sealed partial class CompactRow : Grid
{
    public static readonly DependencyProperty CurrentProperty =
        DependencyProperty.Register(nameof(Current), typeof(bool), typeof(CompactRow), new PropertyMetadata(false, (d, _) => ((CompactRow)d).Update()));

    private readonly RowHover _row;

    public CompactRow()
    {
        Height = CompactGrid.RowHeight;
        Margin = new Thickness(0, 0, CompactGrid.Gap, 0);
        Padding = new Thickness(6, 0, 8, 0);
        ColumnSpacing = 12;
        CornerRadius = new CornerRadius(TokenValues.Number("Radius.2xl") - 8);
        ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(44) });
        ColumnDefinitions.Add(new ColumnDefinition());
        ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto, MinWidth = 28 });
        _row = new RowHover(this, Update);
        Update();
    }

    /// <summary>The song that plays.</summary>
    public bool Current
    {
        get => (bool)GetValue(CurrentProperty);
        set => SetValue(CurrentProperty, value);
    }

    private void Update()
    {
        var pointed = _row is { IsActive: true };
        Background = Current ? (Brush)Application.Current.Resources["JfAccentSoft"]
            : pointed ? (Brush)Application.Current.Resources["JfFillHover"]
            : new SolidColorBrush(Microsoft.UI.Colors.Transparent);
        foreach (var length in Children.OfType<TextBlock>())
        {
            length.Opacity = pointed ? 0 : 1; // More stands there
        }
    }
}
