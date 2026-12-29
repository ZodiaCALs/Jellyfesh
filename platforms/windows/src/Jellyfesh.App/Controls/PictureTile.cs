using Jellyfesh.App.Theming;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;

namespace Jellyfesh.App.Controls;

/// <summary>
/// One of the choices shown as a small picture of what it does, its name under it (JfChoiceTileStyle):
/// where the places are, and the mini player's layout. x:Uid gives it its <see cref="Label"/>.
/// </summary>
public sealed partial class PictureTile : RadioButton
{
    public static readonly DependencyProperty LabelProperty =
        DependencyProperty.Register(nameof(Label), typeof(string), typeof(PictureTile), new PropertyMetadata(string.Empty, (d, e) => ((PictureTile)d).OnLabelChanged((string)e.NewValue)));

    public static readonly DependencyProperty PictureProperty =
        DependencyProperty.Register(nameof(Picture), typeof(LayoutPictureKind), typeof(PictureTile), new PropertyMetadata(LayoutPictureKind.Sidebar, (d, e) => ((PictureTile)d)._picture.Kind = (LayoutPictureKind)e.NewValue));

    private readonly LayoutPicture _picture = new();
    private readonly TextBlock _name = new() { MaxWidth = 80, HorizontalAlignment = HorizontalAlignment.Center, TextAlignment = TextAlignment.Center, TextWrapping = TextWrapping.Wrap };

    public PictureTile()
    {
        Style = (Style)Application.Current.Resources["JfChoiceTileStyle"];
        var ring = new ChoiceRing();
        ring.Children.Add(new Border { CornerRadius = new CornerRadius(TokenValues.Number("Radius.Md")), Child = _picture });
        var tile = new StackPanel { Spacing = 4 };
        tile.Children.Add(ring);
        tile.Children.Add(_name);
        Content = tile;
    }

    /// <summary>The choice's name, also for Narrator.</summary>
    public string Label
    {
        get => (string)GetValue(LabelProperty);
        set => SetValue(LabelProperty, value);
    }

    public LayoutPictureKind Picture
    {
        get => (LayoutPictureKind)GetValue(PictureProperty);
        set => SetValue(PictureProperty, value);
    }

    private void OnLabelChanged(string label)
    {
        _name.Text = label;
        AutomationProperties.SetName(this, label);
    }
}
