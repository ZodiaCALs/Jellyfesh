using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Markup;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Shapes;
using Windows.Foundation;
using Path = Microsoft.UI.Xaml.Shapes.Path;

namespace Jellyfesh.App.Controls;

/// <summary>
/// A Misty glyph (ICO-01: 1.75-unit strokes on a 24-unit grid, outline at rest, filled only for
/// active states such as pause). Takes its colour from its own Foreground when it has one, else
/// from the Foreground its button gives its content, so button states recolour it like a FontIcon.
/// Path data lives in Styles/Controls.xaml as Icon* strings. In a button it is as large as the
/// button's kind says (<see cref="DrawingProperty"/>, set by Styles/Buttons.xaml), so a view names an
/// icon and never its size; elsewhere <see cref="Size"/> says it.
/// </summary>
/// <remarks>
/// WinUI hands an inherited Foreground down without telling the elements below (text properties
/// are read where they are drawn), so neither a change callback nor a binding on this control's
/// Foreground ever saw a button's colour, and a glyph without a Foreground of its own drew nothing
/// (v0.1.1: the player bar's transport and Open Files…). Once loaded it follows the nearest
/// ancestor that sets one (the button template's ContentPresenter, or the control itself) and
/// redraws when that changes (hover, press, checked, disabled).
///
/// A panel with its one path, drawn larger or smaller than the grid by a transform: there are two or three in every
/// row of a list, and a control with a Viewbox around the path was six elements each.
/// </remarks>
public sealed partial class StrokeIcon : Panel
{
    public static readonly DependencyProperty ForegroundProperty =
        DependencyProperty.Register(nameof(Foreground), typeof(Brush), typeof(StrokeIcon), new PropertyMetadata(null, (d, _) => ((StrokeIcon)d).UpdateBrush()));

    public static readonly DependencyProperty DataProperty =
        DependencyProperty.Register(nameof(Data), typeof(string), typeof(StrokeIcon), new PropertyMetadata(string.Empty, (d, _) => ((StrokeIcon)d).UpdateGeometry()));

    public static readonly DependencyProperty FilledProperty =
        DependencyProperty.Register(nameof(Filled), typeof(bool), typeof(StrokeIcon), new PropertyMetadata(false, (d, _) => ((StrokeIcon)d).UpdateBrush()));

    public static readonly DependencyProperty SizeProperty =
        DependencyProperty.Register(nameof(Size), typeof(double), typeof(StrokeIcon), new PropertyMetadata(20.0, (d, _) => ((StrokeIcon)d).UpdateSize()));

    public static readonly DependencyProperty TightProperty =
        DependencyProperty.Register(nameof(Tight), typeof(bool), typeof(StrokeIcon), new PropertyMetadata(false, (d, _) => ((StrokeIcon)d).UpdateSize()));

    /// <summary>
    /// On a button's style: how large its icons are drawn (docs/ui.md, "Buttons (v0.1.2)", the Icon
    /// column). It is the size of the drawing, which fills 18 of the grid's 24 units, so the icon's
    /// box is a third larger.
    /// </summary>
    public static readonly DependencyProperty DrawingProperty =
        DependencyProperty.RegisterAttached("Drawing", typeof(double), typeof(StrokeIcon), new PropertyMetadata(0.0));

    /// <summary>The grid's units, and how many of them a glyph's drawing fills.</summary>
    private const double Grid = 24;
    private const double Drawn = 18;

    private readonly Path _path = new()
    {
        StrokeThickness = 1.75,
        StrokeStartLineCap = PenLineCap.Round,
        StrokeEndLineCap = PenLineCap.Round,
        StrokeLineJoin = PenLineJoin.Round,
    };

    private readonly CompositeTransform _scale = new();

    /// <summary>The icon's own size.</summary>
    private Size _box;

    /// <summary>The ancestor whose Foreground the glyph takes while it has none of its own, and the callback on it.</summary>
    private (DependencyObject Element, DependencyProperty Property, long Token)? _source;

    /// <summary>What the button's kind says about the size (<see cref="DrawingProperty"/>); 0 outside a button.</summary>
    private double _drawing;

    public StrokeIcon()
    {
        _path.RenderTransform = _scale;
        Children.Add(_path);
        AutomationProperties.SetAccessibilityView(this, AccessibilityView.Raw);
        Loaded += (_, _) =>
        {
            FollowSource();
            _drawing = DrawingIn(this);
            UpdateSize();
        };
        Unloaded += (_, _) => StopFollowing();
        UpdateSize();
    }

    /// <summary>The colour it is drawn in; without one, that of its button's words.</summary>
    public Brush? Foreground
    {
        get => (Brush?)GetValue(ForegroundProperty);
        set => SetValue(ForegroundProperty, value);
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

    /// <summary>The side of the icon's box (epx); in a button the button's kind says it.</summary>
    public double Size
    {
        get => (double)GetValue(SizeProperty);
        set => SetValue(SizeProperty, value);
    }

    /// <summary>Beside words: the icon takes only the width it draws, so the gap to the words is the gap one sees.</summary>
    public bool Tight
    {
        get => (bool)GetValue(TightProperty);
        set => SetValue(TightProperty, value);
    }

    public static double GetDrawing(DependencyObject element) => (double)element.GetValue(DrawingProperty);

    public static void SetDrawing(DependencyObject element, double value) => element.SetValue(DrawingProperty, value);

    /// <summary>The size the kind of the button around <paramref name="element"/> gives its icons; 0 when there is none.</summary>
    internal static double DrawingIn(DependencyObject element)
    {
        for (var node = VisualTreeHelper.GetParent(element); node is not null; node = VisualTreeHelper.GetParent(node))
        {
            if (node is Control control && GetDrawing(control) is > 0 and var drawing)
            {
                return drawing;
            }
        }

        return 0;
    }

    /// <summary>The side of the box of an icon drawn <paramref name="drawing"/> epx large.</summary>
    internal static double BoxFor(double drawing) => drawing * Grid / Drawn;

    private void UpdateGeometry()
    {
        _path.Data = string.IsNullOrWhiteSpace(Data)
            ? null
            : (Geometry)XamlBindingHelper.ConvertValue(typeof(Geometry), Data);
        if (Tight)
        {
            UpdateSize();
        }
    }

    protected override Size MeasureOverride(Size availableSize)
    {
        _path.Measure(new Size(double.PositiveInfinity, double.PositiveInfinity));
        return _box;
    }

    /// <summary>In the middle of a room that is larger than the icon; the path has all the room its strokes want, so nothing is cut.</summary>
    protected override Size ArrangeOverride(Size finalSize)
    {
        var at = new Point((finalSize.Width - _box.Width) / 2, (finalSize.Height - _box.Height) / 2);
        _path.Arrange(new Rect(at, new Size(Math.Max(Grid, _path.DesiredSize.Width), Math.Max(Grid, _path.DesiredSize.Height))));
        return finalSize;
    }

    /// <summary>The colour to draw in: its own Foreground, else the one its source gives.</summary>
    private Brush? Ink => Foreground ?? _source?.Element.GetValue(_source.Value.Property) as Brush;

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
        var bySize = _drawing <= 0 || ReadLocalValue(SizeProperty) != DependencyProperty.UnsetValue;
        var box = bySize ? Size : BoxFor(_drawing);
        // A small icon's strokes are a little heavier, so they read as the large ones do.
        _path.StrokeThickness = bySize || _drawing >= 16 ? 1.75 : 2;
        var (left, width) = (0.0, Grid);
        if (Tight && _path.Data is { } data)
        {
            var stroke = Filled ? 0 : _path.StrokeThickness;
            var bounds = data.Bounds;
            if (bounds.Width > 0)
            {
                (left, width) = (bounds.X - (stroke / 2), bounds.Width + stroke);
            }
        }

        _scale.ScaleX = _scale.ScaleY = box / Grid;
        _scale.TranslateX = -left * box / Grid;
        var size = new Size(box * width / Grid, box);
        if (size != _box)
        {
            _box = size;
            InvalidateMeasure();
        }
    }
}
