using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Markup;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Shapes;
using Path = Microsoft.UI.Xaml.Shapes.Path;

namespace Jellyfesh.App.Controls;

/// <summary>
/// A Misty glyph (ICO-01: 1.75-unit strokes on a 24-unit grid, outline at rest, filled only for
/// active states such as pause). Takes its colour from its own Foreground when it has one, else
/// from the Foreground its button gives its content, so button states recolour it like a FontIcon.
/// Path data lives in Styles/Controls.xaml as Icon* strings.
/// </summary>
/// <remarks>
/// WinUI hands an inherited Foreground down without telling the elements below (text properties
/// are read where they are drawn), so neither a change callback nor a binding on this control's
/// Foreground ever saw a button's colour, and a glyph without a Foreground of its own drew nothing
/// (v0.1.1: the player bar's transport and Open Files…). Once loaded it follows the nearest
/// ancestor that sets one (the button template's ContentPresenter, or the control itself) and
/// redraws when that changes (hover, press, checked, disabled).
/// </remarks>
public sealed partial class StrokeIcon : ContentControl
{
    public static readonly DependencyProperty DataProperty =
        DependencyProperty.Register(nameof(Data), typeof(string), typeof(StrokeIcon), new PropertyMetadata(string.Empty, (d, _) => ((StrokeIcon)d).UpdateGeometry()));

    public static readonly DependencyProperty FilledProperty =
        DependencyProperty.Register(nameof(Filled), typeof(bool), typeof(StrokeIcon), new PropertyMetadata(false, (d, _) => ((StrokeIcon)d).UpdateBrush()));

    public static readonly DependencyProperty SizeProperty =
        DependencyProperty.Register(nameof(Size), typeof(double), typeof(StrokeIcon), new PropertyMetadata(20.0, (d, _) => ((StrokeIcon)d).UpdateSize()));

    private readonly Path _path = new()
    {
        StrokeThickness = 1.75,
        StrokeStartLineCap = PenLineCap.Round,
        StrokeEndLineCap = PenLineCap.Round,
        StrokeLineJoin = PenLineJoin.Round,
    };

    private readonly Viewbox _box = new() { Stretch = Stretch.Uniform };

    /// <summary>The ancestor whose Foreground the glyph takes while it has none of its own, and the callback on it.</summary>
    private (DependencyObject Element, DependencyProperty Property, long Token)? _source;

    public StrokeIcon()
    {
        IsTabStop = false;
        HorizontalContentAlignment = HorizontalAlignment.Stretch;
        VerticalContentAlignment = VerticalAlignment.Stretch;
        var canvas = new Canvas { Width = 24, Height = 24 };
        canvas.Children.Add(_path);
        _box.Child = canvas;
        Content = _box;
        AutomationProperties.SetAccessibilityView(this, AccessibilityView.Raw);
        RegisterPropertyChangedCallback(ForegroundProperty, (_, _) => UpdateBrush());
        Loaded += (_, _) => FollowSource();
        Unloaded += (_, _) => StopFollowing();
        UpdateSize();
    }

    /// <summary>Path markup on the 24-unit grid.</summary>
    public string Data
    {
        get => (string)GetValue(DataProperty);
        set => SetValue(DataProperty, value);
    }

    /// <summary>Filled glyph (play, pause) instead of a stroke.</summary>
    public bool Filled
    {
        get => (bool)GetValue(FilledProperty);
        set => SetValue(FilledProperty, value);
    }

    public double Size
    {
        get => (double)GetValue(SizeProperty);
        set => SetValue(SizeProperty, value);
    }

    private void UpdateGeometry()
    {
        _path.Data = string.IsNullOrWhiteSpace(Data)
            ? null
            : (Geometry)XamlBindingHelper.ConvertValue(typeof(Geometry), Data);
    }

    /// <summary>The colour to draw in: its own Foreground, else the one its source gives.</summary>
    private Brush? Ink =>
        _source is { } source && ReadLocalValue(ForegroundProperty) == DependencyProperty.UnsetValue
            ? source.Element.GetValue(source.Property) as Brush ?? Foreground
            : Foreground;

    private void UpdateBrush()
    {
        var ink = Ink;
        _path.Stroke = Filled ? null : ink;
        _path.Fill = Filled ? ink : null;
    }

    /// <summary>Finds the nearest ancestor that gives its content a Foreground (a ContentPresenter, a control or a text block) and follows it.</summary>
    private void FollowSource()
    {
        StopFollowing();
        for (var node = VisualTreeHelper.GetParent(this); node is not null; node = VisualTreeHelper.GetParent(node))
        {
            var property = node switch
            {
                ContentPresenter => ContentPresenter.ForegroundProperty,
                Control => Control.ForegroundProperty,
                TextBlock => TextBlock.ForegroundProperty,
                _ => null,
            };
            if (property is not null)
            {
                _source = (node, property, node.RegisterPropertyChangedCallback(property, (_, _) => UpdateBrush()));
                break;
            }
        }

        UpdateBrush();
    }

    private void StopFollowing()
    {
        if (_source is { } source)
        {
            source.Element.UnregisterPropertyChangedCallback(source.Property, source.Token);
            _source = null;
        }
    }

    private void UpdateSize()
    {
        _box.Width = Size;
        _box.Height = Size;
    }
}
