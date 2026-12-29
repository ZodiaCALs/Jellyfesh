using Jellyfesh.App.Shell;
using Jellyfesh.App.Theming;
using Jellyfesh.Drawing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Shapes;

namespace Jellyfesh.App.Controls;

/// <summary>What a <see cref="LayoutPicture"/> shows.</summary>
public enum LayoutPictureKind
{
    /// <summary>The window with its places in the panel, in a bar along the top, or as icons at the side.</summary>
    Sidebar,
    TopBar,
    Rail,

    /// <summary>The mini player as a card, as a cover or as a bar.</summary>
    MiniCard,
    MiniCover,
    MiniBar,
}

/// <summary>
/// The small pictures of the layouts in Settings › Appearance (docs/ui.md, "Settings"), 72 by 48 as the
/// theme's pictures (<see cref="ThemePreview"/>), with the web's measures (LayoutPicture.svelte): the
/// window with its places at the side, in a narrow strip or along the top, and the mini player on the
/// field. In the app's own colours: the brushes cross over with the theme by themselves.
/// </summary>
public sealed partial class LayoutPicture : Canvas
{
    public static readonly DependencyProperty KindProperty =
        DependencyProperty.Register(nameof(Kind), typeof(LayoutPictureKind), typeof(LayoutPicture), new PropertyMetadata(LayoutPictureKind.Sidebar, (d, _) => ((LayoutPicture)d).Draw()));

    private const double PictureWidth = 72;
    private const double PictureHeight = 48;

    public LayoutPicture()
    {
        Width = PictureWidth;
        Height = PictureHeight;
        Clip = new RectangleGeometry { Rect = new Windows.Foundation.Rect(0, 0, PictureWidth, PictureHeight) };
        AutomationProperties.SetAccessibilityView(this, AccessibilityView.Raw);
        IsHitTestVisible = false;
        Draw();
    }

    public LayoutPictureKind Kind
    {
        get => (LayoutPictureKind)GetValue(KindProperty);
        set => SetValue(KindProperty, value);
    }

    private void Draw()
    {
        Children.Clear();
        switch (Kind)
        {
            case LayoutPictureKind.TopBar:
                Page(0, 11);
                Box(0, 0, PictureWidth, 11, "JfCloud");
                Marks((6, 4, 8), (17, 4, 5), (25, 4, 5), (33, 4, 5));
                var field = Box(48, 3, 18, 5, "JfFill", 2.5);
                field.Stroke = Ink("JfInk30");
                field.StrokeThickness = 1;
                break;
            case LayoutPictureKind.Rail:
                Page(9, 0);
                Box(0, 0, 9, PictureHeight, "JfCloud");
                Marks((3, 8, 3), (3, 15, 3), (3, 22, 3), (3, 29, 3));
                break;
            case LayoutPictureKind.MiniCard:
                Mini(9, 14, 54, 20, cover: 14, (32, 29, 2.5), (29, 18, 24), (29, 22.5, 16));
                break;
            case LayoutPictureKind.MiniCover:
                Mini(22, 10, 28, 28, cover: 28, (36, 31, 3));
                break;
            case LayoutPictureKind.MiniBar:
                Mini(6, 19, 60, 10, cover: 6, (59, 24, 2.5), (18, 21.5, 22), (18, 25, 14));
                break;
            default:
                Page(18, 0);
                Box(0, 0, 18, PictureHeight, "JfCloud");
                Marks((4, 8, 11), (4, 15, 9), (4, 22, 9), (4, 29, 9));
                break;
        }
    }

    /// <summary>The window's page from (x, y): the field, three lines of text and the accent's dot.</summary>
    private void Page(double x, double y)
    {
        Box(0, 0, PictureWidth, PictureHeight, "JfSky");
        Box(x + 6, y + 6, 26, 4, "JfInk70", 2);
        Box(x + 6, y + 14, 34, 3, "JfInk30", 1.5);
        Box(x + 6, y + 21, 30, 3, "JfInk30", 1.5);
        Dot(61.5, 37.5, 4.5, "JfAccent");
    }

    /// <summary>The places: the first is the one shown.</summary>
    private void Marks(params (double X, double Y, double Width)[] marks)
    {
        for (var i = 0; i < marks.Length; i++)
        {
            Box(marks[i].X, marks[i].Y, marks[i].Width, 3, i == 0 ? "JfAccent" : "JfInk30", 1.5);
        }
    }

    /// <summary>The mini player on the field: its window, the cover in it, its lines and its play button.</summary>
    private void Mini(double x, double y, double width, double height, double cover, (double X, double Y, double Radius) play, params (double X, double Y, double Width)[] lines)
    {
        Box(0, 0, PictureWidth, PictureHeight, "JfSky");
        var window = Box(x, y, width, height, "JfCloud", 3);
        window.Stroke = Ink("JfLineSoft");
        window.StrokeThickness = 0.5;
        var inset = (height - cover) / 2;
        Box(x + inset, y + inset, cover, cover, "JfAccentSoft", inset == 0 ? 3 : 1.5);
        Dot(x + inset + (cover * 0.62), y + inset + (cover * 0.36), cover * 0.22, "JfInk30");
        for (var i = 0; i < lines.Length; i++)
        {
            Box(lines[i].X, lines[i].Y, lines[i].Width, i == 0 ? 2.5 : 2, i == 0 ? "JfInk70" : "JfInk30", 1);
        }

        Dot(play.X, play.Y, play.Radius, "JfAccent");
    }

    private Rectangle Box(double x, double y, double width, double height, string brush, double radius = 0)
    {
        var box = new Rectangle { Width = width, Height = height, RadiusX = radius, RadiusY = radius, Fill = Ink(brush) };
        SetLeft(box, x);
        SetTop(box, y);
        Children.Add(box);
        return box;
    }

    private void Dot(double x, double y, double radius, string brush)
    {
        var dot = new Ellipse { Width = 2 * radius, Height = 2 * radius, Fill = Ink(brush) };
        SetLeft(dot, x - radius);
        SetTop(dot, y - radius);
        Children.Add(dot);
    }

    private static Brush Ink(string key) => (Brush)Application.Current.Resources[key];
}
