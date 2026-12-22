using Jellyfesh.App.Shell;
using Jellyfesh.App.Theming;
using Jellyfesh.Appearance;
using Jellyfesh.Core;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Shapes;

namespace Jellyfesh.App.Controls;

/// <summary>What a preview in Settings → Appearance shows.</summary>
public enum PreviewKind
{
    /// <summary>The light appearance: the field, a Cloud card, ink and the accent.</summary>
    Light,

    /// <summary>The dark appearance.</summary>
    Dark,

    /// <summary>Follows the system: light and dark side by side.</summary>
    System,
}

/// <summary>
/// A small picture of the theme for the Theme choice, as macOS draws it: a window 72 by 48 at r-md
/// with a Cloud sidebar, three ink lines on the field and the accent's dot, in the core's colours
/// at the current hue (light, dark, or light with the dark window's right half over it).
/// </summary>
public sealed partial class ThemePreview : Grid
{
    public static readonly DependencyProperty KindProperty =
        DependencyProperty.Register(nameof(Kind), typeof(PreviewKind), typeof(ThemePreview), new PropertyMetadata(PreviewKind.Light, (d, _) => ((ThemePreview)d).Redraw()));

    private const double PictureWidth = 72;
    private const double PictureHeight = 48;

    public ThemePreview()
    {
        Width = PictureWidth;
        Height = PictureHeight;
        CornerRadius = new CornerRadius(TokenValues.Number("Radius.Md"));
        AutomationProperties.SetAccessibilityView(this, AccessibilityView.Raw);
        IsHitTestVisible = false;
        Loaded += (_, _) =>
        {
            AppHost.App.ThemeChanged += Redraw;
            Redraw();
        };
        Unloaded += (_, _) => AppHost.App.ThemeChanged -= Redraw;
    }

    public PreviewKind Kind
    {
        get => (PreviewKind)GetValue(KindProperty);
        set => SetValue(KindProperty, value);
    }

    private void Redraw()
    {
        Children.Clear();
        var theme = AppHost.Services.Hub.State.Theme;
        var light = AppearanceResolver.Palette(theme, Core.Appearance.Light);
        var dark = AppearanceResolver.Palette(theme, Core.Appearance.Dark);
        if (Kind == PreviewKind.System)
        {
            Children.Add(Window(light));
            var right = Window(dark);
            right.Clip = new RectangleGeometry { Rect = new Windows.Foundation.Rect(PictureWidth / 2, 0, PictureWidth / 2, PictureHeight) };
            Children.Add(right);
        }
        else
        {
            Children.Add(Window(Kind == PreviewKind.Dark ? dark : light));
        }
    }

    /// <summary>macOS's MiniWindow: an 18 epx Cloud sidebar, then the field with three lines and the accent's dot.</summary>
    private static Grid Window(ThemePalette palette)
    {
        SolidColorBrush Brush(string name) => new(ThemeBrushes.ToColor(palette[name]));
        var window = new Grid();
        window.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(18) });
        window.ColumnDefinitions.Add(new ColumnDefinition());
        window.Children.Add(new Border { Background = Brush("glass.cloud") });
        var field = new Grid { Background = Brush("field.sky"), Padding = new Thickness(6) };
        SetColumn(field, 1);
        var lines = new StackPanel { Spacing = 4, HorizontalAlignment = HorizontalAlignment.Left, VerticalAlignment = VerticalAlignment.Top };
        lines.Children.Add(Line(26, 4, Brush("ink.ink-70")));
        lines.Children.Add(Line(34, 3, Brush("ink.ink-30")));
        lines.Children.Add(Line(30, 3, Brush("ink.ink-30")));
        field.Children.Add(lines);
        field.Children.Add(new Ellipse { Width = 9, Height = 9, HorizontalAlignment = HorizontalAlignment.Right, VerticalAlignment = VerticalAlignment.Bottom, Fill = Brush("accent.accent") });
        window.Children.Add(field);
        return window;
    }

    /// <summary>A capsule of text in the picture.</summary>
    private static Rectangle Line(double width, double height, Brush fill) => new()
    {
        Width = width,
        Height = height,
        RadiusX = height / 2,
        RadiusY = height / 2,
        HorizontalAlignment = HorizontalAlignment.Left,
        Fill = fill,
    };
}
