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
/// at the current hue (light, dark, or for System the light window with the dark one below its
/// diagonal, macOS's DiagonalHalf: shapes clipped by Drawing.HalfPlane, since WinUI clips to
/// rectangles only).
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
        Style = (Style)Application.Current.Resources["JfThemePictureStyle"];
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
            Children.Add(DarkBelowDiagonal(dark));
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

    /// <summary>
    /// The dark window's parts below the diagonal from the bottom-left corner to the top-right one:
    /// each part of <see cref="Window"/> (at the same places: the 18 epx sidebar, the field 6 epx in,
    /// the lines from its top-left corner 4 epx apart, the dot in its bottom-right corner) clipped to
    /// that half.
    /// </summary>
    private static Canvas DarkBelowDiagonal(ThemePalette palette)
    {
        SolidColorBrush Brush(string name) => new(ThemeBrushes.ToColor(palette[name]));
        var canvas = new Canvas { Width = PictureWidth, Height = PictureHeight, IsHitTestVisible = false };
        var from = (0.0, PictureHeight);
        var to = (PictureWidth, 0.0);
        void Part(IReadOnlyList<(double X, double Y)> shape, Brush fill)
        {
            var kept = Drawing.HalfPlane.Clip(shape, from, to);
            if (kept.Count == 0)
            {
                return;
            }

            var polygon = new Polygon { Fill = fill };
            foreach (var (x, y) in kept)
            {
                polygon.Points.Add(new Windows.Foundation.Point(x, y));
            }

            canvas.Children.Add(polygon);
        }

        Part(Drawing.HalfPlane.Rect(0, 0, 18, PictureHeight), Brush("glass.cloud"));
        Part(Drawing.HalfPlane.Rect(18, 0, PictureWidth - 18, PictureHeight), Brush("field.sky"));
        Part(Drawing.HalfPlane.Rect(24, 6, 26, 4), Brush("ink.ink-70"));
        Part(Drawing.HalfPlane.Rect(24, 14, 34, 3), Brush("ink.ink-30"));
        Part(Drawing.HalfPlane.Rect(24, 21, 30, 3), Brush("ink.ink-30"));
        // The accent's dot lies wholly below the diagonal.
        var dot = new Ellipse { Width = 9, Height = 9, Fill = Brush("accent.accent") };
        Canvas.SetLeft(dot, PictureWidth - 6 - 9);
        Canvas.SetTop(dot, PictureHeight - 6 - 9);
        canvas.Children.Add(dot);
        return canvas;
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
