using System.Numerics;
using Jellyfesh.App.Shell;
using Jellyfesh.App.Theming;
using Jellyfesh.Appearance;
using Jellyfesh.Design;
using Jellyfesh.Drawing;
using Jellyfesh.ViewModels;
using Microsoft.UI.Composition;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Hosting;
using Microsoft.UI.Xaml.Markup;
using Microsoft.UI.Xaml.Media;
using Windows.Foundation;
using Color = Windows.UI.Color;
using Path = Microsoft.UI.Xaml.Shapes.Path;

namespace Jellyfesh.App.Controls;

/// <summary>
/// The opening animation (ADR-0047): over the whole window in the field's colour, the chosen App Icon draws
/// itself with the name under it, the jellyfish takes one stroke, and the cover lets the window through. The
/// token group opening says every length, time and colour. Every part is an animation on the compositor, all
/// started at once with their own delays, so loading underneath does not make it stutter. A click ends it and
/// reaches nothing underneath; it never takes the focus, and Narrator does not see it. Under reduced motion
/// the finished icon fades in and out. MainWindow puts it over everything and takes it away
/// (<see cref="Ended"/>).
/// </summary>
public sealed partial class OpeningCover : Grid
{
    private static readonly CubicBezierCurve InOut = new(0.42, 0, 0.58, 1);

    private readonly string _icon;
    private readonly bool _still;
    private readonly DispatcherQueueTimer _end;
    private readonly Grid _group = new() { HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center };
    private readonly Grid _glow = new() { VerticalAlignment = VerticalAlignment.Top };
    private readonly Grid _tile = new() { HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Top };
    private readonly Grid _face = new();
    private readonly Viewbox _name = new();
    private readonly LinearGradientBrush _letters = new() { MappingMode = BrushMappingMode.Absolute, StartPoint = new Point(0, Wordmark.GradientTop), EndPoint = new Point(0, Wordmark.GradientBottom) };
    private readonly Compositor _compositor = CompositionTarget.GetCompositorForCurrentThread();
    private readonly CompositionRadialGradientBrush _glowBrush;
    private readonly CompositionLinearGradientBrush _ground;
    private readonly CompositionRadialGradientBrush _light;
    private readonly CompositionLinearGradientBrush _ink;
    private float _side;
    private bool _leaving;

    /// <param name="icon">The App Icon setting.</param>
    /// <param name="still">Reduced motion: the finished icon only fades in and out.</param>
    public OpeningCover(string icon, bool still)
    {
        _icon = icon;
        _still = still;
        _glowBrush = _compositor.CreateRadialGradientBrush();
        _ground = _compositor.CreateLinearGradientBrush();
        _light = _compositor.CreateRadialGradientBrush();
        _ink = _compositor.CreateLinearGradientBrush();
        _end = DispatcherQueue.CreateTimer();
        _end.IsRepeating = false;
        _end.Tick += (_, _) => Ended?.Invoke();

        AutomationProperties.SetAccessibilityView(this, AccessibilityView.Raw);
        Background = (Brush)Application.Current.Resources["JfSky"];
        PointerPressed += (_, e) =>
        {
            e.Handled = true;
            Skip();
        };
        PointerWheelChanged += (_, e) => e.Handled = true;
        Loaded += (_, _) =>
        {
            // On a phone's width the icon is smaller.
            _side = (float)(XamlRoot.Size.Width < ShellLayout.WideMinWidth ? Tokens.Opening.IconCompact : Tokens.Opening.Icon);
            Compose();
            Paint();
            AppHost.App.ThemeChanged += Paint;
            Play();
        };
        Unloaded += (_, _) =>
        {
            AppHost.App.ThemeChanged -= Paint;
            _end.Stop();
        };
    }

    /// <summary>Raised once when it has faded away: nothing of it is over the window any longer.</summary>
    public event Action? Ended;

    /// <summary>A click or a key ends it early: it fades from how it is now.</summary>
    public void Skip()
    {
        if (_leaving)
        {
            return;
        }

        _leaving = true;
        var fade = _compositor.CreateScalarKeyFrameAnimation();
        fade.Target = "Opacity";
        fade.InsertKeyFrame(1f, 0f, Motion.Easing(TokenValues.Exit));
        fade.Duration = TimeSpan.FromMilliseconds(Tokens.Opening.SkipMs);
        StartAnimation(fade);
        EndAfter(Tokens.Opening.SkipMs);
    }

    // ---- the parts, as they are at the end ----

    private void Compose()
    {
        var side = _side;
        _group.RowDefinitions.Add(new RowDefinition { Height = new GridLength(side) });
        _group.RowDefinitions.Add(new RowDefinition { Height = new GridLength(Tokens.Opening.Gap) });
        _group.RowDefinitions.Add(new RowDefinition { Height = new GridLength(Tokens.Opening.NameHeight) });
        (_glow.Width, _glow.Height, _glow.HorizontalAlignment) = (side, side, HorizontalAlignment.Center);
        (_tile.Width, _tile.Height) = (side, side);
        _tile.Children.Add(new GlassShadow { Level = 2, Radius = side * Tokens.Opening.Corner });
        _tile.Children.Add(_face);
        var letters = new Path { Data = (Geometry)XamlBindingHelper.ConvertValue(typeof(Geometry), Wordmark.Letters), Fill = _letters };
        var artwork = new Canvas { Width = Wordmark.Width, Height = Wordmark.Height };
        artwork.Children.Add(letters);
        _name.Child = artwork;
        SetRow(_name, 2);
        _group.Children.Add(_glow);
        _group.Children.Add(_tile);
        _group.Children.Add(_name);
        Children.Add(_group);

        // The glow reaches far past the tile, which it stands behind.
        var reach = side * (float)Tokens.Opening.Glow;
        var glow = Sprite(_glowBrush, reach);
        glow.Offset = new Vector3((side - reach) / 2, (side - reach) / 2, 0);
        ElementCompositionPreview.SetElementChildVisual(_glow, glow);
        ElementCompositionPreview.SetElementChildVisual(_face, Icon());
    }

    /// <summary>The tile's face: the ground, the light on it and the jellyfish, inside the rounded tile.</summary>
    private ContainerVisual Icon()
    {
        const float Canvas = (float)Tokens.Opening.Canvas;
        var corner = new Vector2(_side * (float)Tokens.Opening.Corner);
        var face = _compositor.CreateContainerVisual();
        face.Size = new Vector2(_side);
        face.Clip = _compositor.CreateRectangleClip(0, 0, _side, _side, corner, corner, corner, corner);
        (_ground.StartPoint, _ground.EndPoint) = (new Vector2(0.5f, 0), new Vector2(0.5f, 1));
        face.Children.InsertAtTop(Sprite(_ground, _side));
        _light.EllipseCenter = Canvases(Tokens.Opening.ShineCenter) / Canvas;
        _light.EllipseRadius = new Vector2((float)Tokens.Opening.ShineRadius / Canvas);
        face.Children.InsertAtTop(Sprite(_light, _side));

        // The jellyfish, in the canvas's own lengths.
        _ink.MappingMode = CompositionMappingMode.Absolute;
        (_ink.StartPoint, _ink.EndPoint) = (new Vector2(0, (float)Tokens.Opening.LineGradient[0]), new Vector2(0, (float)Tokens.Opening.LineGradient[1]));
        var glyph = _compositor.CreateContainerVisual();
        glyph.Size = new Vector2(_side);
        glyph.Opacity = (float)Tokens.Opening.LineAlpha;
        face.Children.InsertAtTop(glyph);

        // The bell is drawn in about its middle, and the half disc grows from there.
        var middle = Canvases(Tokens.Opening.ArcCenter);
        var bell = _compositor.CreateContainerVisual();
        bell.Size = new Vector2(_side);
        bell.CenterPoint = new Vector3(middle / Canvas * _side, 0);
        glyph.Children.InsertAtTop(bell);
        var arcs = Shapes();
        bell.Children.InsertAtTop(arcs);
        Arc(arcs, middle, Tokens.Opening.ArcInner, new OpeningPart(Tokens.Opening.InnerDelayMs, Tokens.Opening.InnerMs));
        Arc(arcs, middle, Tokens.Opening.ArcOuter, new OpeningPart(Tokens.Opening.OuterDelayMs, Tokens.Opening.OuterMs));

        // A whole disc of which only the half over its middle shows; the cut goes with it.
        var core = Shapes();
        var disc = _compositor.CreateEllipseGeometry();
        (disc.Center, disc.Radius) = (middle, new Vector2((float)Tokens.Opening.CoreRadius));
        var half = _compositor.CreateSpriteShape(disc);
        half.FillBrush = _ink;
        core.Shapes.Add(half);
        core.Clip = _compositor.CreateInsetClip(0, 0, 0, _side * (1 - (middle.Y / Canvas)));
        core.CenterPoint = bell.CenterPoint;
        bell.Children.InsertAtTop(core);

        var tentacles = Shapes();
        glyph.Children.InsertAtTop(tentacles);
        var count = Tokens.Opening.TentacleX.Count;
        for (var i = 0; i < count; i++)
        {
            var line = _compositor.CreateLineGeometry();
            var x = (float)Tokens.Opening.TentacleX[i];
            (line.Start, line.End) = (new Vector2(x, (float)Tokens.Opening.TentacleTop), new Vector2(x, (float)Tokens.Opening.TentacleEnd[i]));
            var tentacle = Line(line);
            tentacles.Shapes.Add(tentacle);
            var drawn = Opening.Tentacle(i, count, Tokens.Opening.TentacleDelayMs, Tokens.Opening.TentacleStepMs, Tokens.Opening.TentacleMs);
            Draw(tentacle, "TrimEnd", 0, 1, drawn);
            if (!_still)
            {
                var follows = Opening.Tentacle(i, count, Tokens.Opening.SwimDelayMs + Tokens.Opening.SwimTrailMs, Tokens.Opening.SwimTrailStepMs, Tokens.Opening.SwimMs);
                Run(tentacle, "Offset", There(new Vector2(0, -Canvas * (float)Tokens.Opening.SwimRise)), follows);
            }
        }

        if (!_still)
        {
            Run(core, "Scale", Change(Vector3.Zero, Vector3.One, TokenValues.Spring), new OpeningPart(Tokens.Opening.CoreDelayMs, Tokens.Opening.CoreMs));

            // One stroke: drawn in at 35 %, risen at 55 %, at rest again at the end.
            var swim = new OpeningPart(Tokens.Opening.SwimDelayMs, Tokens.Opening.SwimMs);
            var rise = _compositor.CreateScalarKeyFrameAnimation();
            var ease = Motion.Easing(InOut);
            rise.InsertKeyFrame(0f, 0f);
            rise.InsertKeyFrame(0.55f, -_side * (float)Tokens.Opening.SwimRise, ease);
            rise.InsertKeyFrame(1f, 0f, ease);
            Run(bell, "Offset.Y", rise, swim);
            var drawnIn = _compositor.CreateScalarKeyFrameAnimation();
            drawnIn.InsertKeyFrame(0f, 1f);
            drawnIn.InsertKeyFrame(0.35f, (float)Tokens.Opening.SwimWidth, ease);
            drawnIn.InsertKeyFrame(0.55f, 1f, ease);
            drawnIn.InsertKeyFrame(1f, 1f);
            Run(bell, "Scale.X", drawnIn, swim);
        }

        return face;
    }

    /// <summary>Half a circle over the middle, from its top down both sides: a circle begins at its top and goes clockwise.</summary>
    private void Arc(ShapeVisual visual, Vector2 middle, double radius, OpeningPart part)
    {
        for (var right = 0; right < 2; right++)
        {
            var circle = _compositor.CreateEllipseGeometry();
            (circle.Center, circle.Radius) = (middle, new Vector2((float)radius));
            (circle.TrimStart, circle.TrimEnd) = right == 1 ? (0f, 0.25f) : (0.75f, 1f);
            var arc = Line(circle);
            visual.Shapes.Add(arc);
            if (right == 1)
            {
                Draw(arc, "TrimEnd", 0, 0.25f, part);
            }
            else
            {
                Draw(arc, "TrimStart", 1, 0.75f, part);
            }
        }
    }

    // ---- its colours ----

    /// <summary>In the palette of the chosen icon, for the appearance: again when the core's settings or theme came.</summary>
    private void Paint()
    {
        var dark = AppHost.App.Appearance == Core.Appearance.Dark;
        var colours = OpeningPalette.Parse(TokenValues.OpeningIcon(AppIcons.Resolve(_icon, AppHost.App.Appearance)));
        Stops(_glowBrush, (0, colours.TileTop, 0.4), (1, colours.TileTop, 0));
        Stops(_ground, (0, colours.TileTop, 1), (1, colours.TileBottom, 1));
        Stops(_light, (0, colours.Light, 1), (0.55f, colours.Light, 0.42), (1, colours.Light, 0));
        Stops(_ink, (0, colours.GlyphTop, 1), (1, colours.GlyphBottom, 1));
        var (top, bottom) = Wordmark.Colours(dark);
        _letters.GradientStops.Clear();
        _letters.GradientStops.Add(new GradientStop { Color = Of(top, 1), Offset = 0 });
        _letters.GradientStops.Add(new GradientStop { Color = Of(bottom, 1), Offset = 1 });
    }

    private void Stops(CompositionGradientBrush brush, params (float Offset, uint Colour, double Share)[] stops)
    {
        brush.ColorStops.Clear();
        foreach (var (offset, colour, share) in stops)
        {
            brush.ColorStops.Add(_compositor.CreateColorGradientStop(offset, Of(colour, share)));
        }
    }

    /// <summary>0xAARRGGBB with its opacity times <paramref name="share"/>.</summary>
    private static Color Of(uint colour, double share) =>
        Color.FromArgb((byte)Math.Round((colour >> 24) * share), (byte)(colour >> 16), (byte)(colour >> 8), (byte)colour);

    // ---- the animation ----

    /// <summary>What moves as an element: the tile and its glow, the name, and in the end all of it with the cover.</summary>
    private void Play()
    {
        _group.UpdateLayout();
        foreach (var element in new FrameworkElement[] { _group, _glow, _tile })
        {
            element.CenterPoint = new Vector3((float)element.ActualWidth / 2, (float)element.ActualHeight / 2, 0);
        }

        var still = new OpeningPart(Tokens.Opening.StillMs, (int)TokenValues.Duration(1).TotalMilliseconds);
        var leave = _still ? still : new OpeningPart(Tokens.Opening.LeaveDelayMs, Tokens.Opening.LeaveMs);
        Fade(this, 1, 0, leave, TokenValues.Exit);
        EndAfter(leave.End);
        if (_still)
        {
            Fade(_group, 0, 1, new OpeningPart(0, still.Length), TokenValues.Fluid);
            return;
        }

        var tile = new OpeningPart(0, Tokens.Opening.TileMs);
        var glow = new OpeningPart(0, 2 * Tokens.Opening.TileMs);
        var small = new Vector3((float)Tokens.Opening.TileScale, (float)Tokens.Opening.TileScale, 1);
        Fade(_tile, 0, 1, tile, TokenValues.Fluid);
        Run(_tile, "Scale", Change(small, Vector3.One, TokenValues.Fluid), tile);
        Fade(_glow, 0, 1, glow, TokenValues.Fluid);
        Run(_glow, "Scale", Change(small, Vector3.One, TokenValues.Fluid), glow);
        var name = new OpeningPart(Tokens.Opening.NameDelayMs, Tokens.Opening.NameMs);
        Fade(_name, 0, 1, name, TokenValues.Fluid);
        Run(_name, "Translation", Change(new Vector3(0, (float)Tokens.Opening.NameRise, 0), Vector3.Zero, TokenValues.Fluid), name);
        var grown = new Vector3((float)Tokens.Opening.LeaveScale, (float)Tokens.Opening.LeaveScale, 1);
        Run(_group, "Scale", Change(Vector3.One, grown, TokenValues.Exit), leave);
    }

    /// <summary>Draws a line by moving one of its ends; its round caps are not there before.</summary>
    private void Draw(CompositionSpriteShape line, string end, float from, float to, OpeningPart part)
    {
        if (_still)
        {
            return;
        }

        var drawn = _compositor.CreateScalarKeyFrameAnimation();
        drawn.InsertKeyFrame(0f, from);
        drawn.InsertKeyFrame(1f, to, Motion.Easing(TokenValues.Fluid));
        Run(line.Geometry, end, drawn, part);
        var there = _compositor.CreateScalarKeyFrameAnimation();
        there.InsertKeyFrame(0f, 0f);
        there.InsertKeyFrame(1f, line.StrokeThickness, _compositor.CreateLinearEasingFunction());
        Run(line, "StrokeThickness", there, part with { Length = 10 });
    }

    private void Fade(UIElement element, float from, float to, OpeningPart part, CubicBezierCurve curve)
    {
        var fade = _compositor.CreateScalarKeyFrameAnimation();
        fade.InsertKeyFrame(0f, from);
        fade.InsertKeyFrame(1f, to, Motion.Easing(curve));
        Run(element, "Opacity", fade, part);
    }

    private Vector3KeyFrameAnimation Change(Vector3 from, Vector3 to, CubicBezierCurve curve)
    {
        var change = _compositor.CreateVector3KeyFrameAnimation();
        change.InsertKeyFrame(0f, from);
        change.InsertKeyFrame(1f, to, Motion.Easing(curve));
        return change;
    }

    /// <summary>Up at 55 % and back, eased in and out: the bell's stroke as it reaches a tentacle.</summary>
    private Vector2KeyFrameAnimation There(Vector2 up)
    {
        var change = _compositor.CreateVector2KeyFrameAnimation();
        var ease = Motion.Easing(InOut);
        change.InsertKeyFrame(0f, Vector2.Zero);
        change.InsertKeyFrame(0.55f, up, ease);
        change.InsertKeyFrame(1f, Vector2.Zero, ease);
        return change;
    }

    /// <summary>All of it starts at once; a part shows its first moment until its own time comes.</summary>
    private static void Time(KeyFrameAnimation animation, OpeningPart part)
    {
        animation.DelayTime = TimeSpan.FromMilliseconds(part.Start);
        animation.DelayBehavior = AnimationDelayBehavior.SetInitialValueBeforeDelay;
        animation.Duration = TimeSpan.FromMilliseconds(part.Length);
    }

    private static void Run(CompositionObject target, string property, KeyFrameAnimation animation, OpeningPart part)
    {
        Time(animation, part);
        target.StartAnimation(property, animation);
    }

    private static void Run(UIElement target, string property, KeyFrameAnimation animation, OpeningPart part)
    {
        Time(animation, part);
        animation.Target = property;
        target.StartAnimation(animation);
    }

    /// <summary>The cover goes once it has faded, a moment later than the compositor needs.</summary>
    private void EndAfter(int milliseconds)
    {
        _end.Stop();
        _end.Interval = TimeSpan.FromMilliseconds(milliseconds + 40);
        _end.Start();
    }

    // ---- small parts ----

    private SpriteVisual Sprite(CompositionBrush brush, float side)
    {
        var sprite = _compositor.CreateSpriteVisual();
        sprite.Brush = brush;
        sprite.Size = new Vector2(side);
        return sprite;
    }

    /// <summary>A visual as large as the tile whose shapes are in the canvas's lengths.</summary>
    private ShapeVisual Shapes()
    {
        var visual = _compositor.CreateShapeVisual();
        visual.Size = new Vector2(_side);
        var canvas = _compositor.CreateViewBox();
        canvas.Size = new Vector2((float)Tokens.Opening.Canvas);
        visual.ViewBox = canvas;
        return visual;
    }

    private CompositionSpriteShape Line(CompositionGeometry geometry)
    {
        var line = _compositor.CreateSpriteShape(geometry);
        line.StrokeBrush = _ink;
        line.StrokeThickness = (float)Tokens.Opening.Stroke;
        line.StrokeStartCap = CompositionStrokeCap.Round;
        line.StrokeEndCap = CompositionStrokeCap.Round;
        return line;
    }

    private static Vector2 Canvases(IReadOnlyList<double> point) => new((float)point[0], (float)point[1]);
}
