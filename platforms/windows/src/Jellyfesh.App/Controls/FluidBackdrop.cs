using System.Numerics;
using Jellyfesh.Core;
using Jellyfesh.Drawing;
using Microsoft.UI.Composition;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Hosting;
using Windows.UI;

namespace Jellyfesh.App.Controls;

/// <summary>
/// The Fluid backdrop (ADR-0039, Jellyfesh Pro): the artwork's first colour, then four soft glows in
/// its colours, each a composition sprite with a radial gradient (the core's stops, so nothing is
/// blurred). Each glow moves by the core's formula (FluidField.At) as expression animations over a
/// linear clock of its own, so the compositor moves them and the app computes nothing per frame. The
/// glows rest under reduced motion and while Now Playing cannot be seen (closed, the window minimised
/// or hidden), and start again from their resting place when it can.
/// </summary>
public sealed partial class FluidBackdrop : Grid
{
    private const string Clock = "clock";

    private readonly Compositor _compositor;
    private readonly ContainerVisual _root;
    private readonly SpriteVisual _base;
    private readonly List<(SpriteVisual Visual, CompositionRadialGradientBrush Brush, CompositionPropertySet Clock)> _glows = [];
    private FluidSpec? _spec;
    private IReadOnlyList<Rgba> _colours = [];
    private bool _moving;

    public FluidBackdrop()
    {
        IsHitTestVisible = false;
        _compositor = ElementCompositionPreview.GetElementVisual(this).Compositor;
        _root = _compositor.CreateContainerVisual();
        _root.RelativeSizeAdjustment = Vector2.One;
        _base = _compositor.CreateSpriteVisual();
        _base.RelativeSizeAdjustment = Vector2.One;
        _root.Children.InsertAtBottom(_base);
        ElementCompositionPreview.SetElementChildVisual(this, _root);
        SizeChanged += (_, _) => Build();
        Unloaded += (_, _) => Rest();
    }

    /// <summary>Shows <paramref name="spec"/> in <paramref name="colours"/> (the base first); the glows move while <paramref name="moving"/>.</summary>
    public void Show(FluidSpec spec, IReadOnlyList<Rgba> colours, bool moving)
    {
        var rebuilt = !ReferenceEquals(spec, _spec) && !Same(spec, _spec);
        var recoloured = !colours.SequenceEqual(_colours);
        var restarted = moving != _moving;
        _spec = spec;
        _colours = colours;
        _moving = moving;
        if (rebuilt)
        {
            Build();
            return;
        }

        if (recoloured)
        {
            Paint();
        }

        if (restarted)
        {
            Animate();
        }
    }

    /// <summary>Lays the glows out for the control's size, paints and starts them.</summary>
    private void Build()
    {
        foreach (var (visual, _, clock) in _glows)
        {
            visual.StopAnimation("Offset");
            visual.StopAnimation("Scale");
            clock.StopAnimation("u");
            _root.Children.Remove(visual);
        }

        _glows.Clear();
        if (_spec is not { } spec || ActualWidth <= 0 || ActualHeight <= 0)
        {
            Paint();
            return;
        }

        foreach (var glow in spec.Glows)
        {
            var (x, y, radius, _, _) = FluidField.Place(glow, ActualWidth, ActualHeight);
            var brush = _compositor.CreateRadialGradientBrush();
            var visual = _compositor.CreateSpriteVisual();
            visual.Brush = brush;
            visual.Size = new Vector2((float)(2 * radius), (float)(2 * radius));
            visual.CenterPoint = new Vector3((float)radius, (float)radius, 0);
            visual.Offset = new Vector3((float)(x - radius), (float)(y - radius), 0);
            _root.Children.InsertAtTop(visual);
            var clock = _compositor.CreatePropertySet();
            clock.InsertScalar("u", 0f);
            _glows.Add((visual, brush, clock));
        }

        Paint();
        Animate();
    }

    /// <summary>The base fill and each glow's gradient in the current colours.</summary>
    private void Paint()
    {
        _base.Brush = _compositor.CreateColorBrush(Colour(0, 1));
        if (_spec is not { } spec)
        {
            return;
        }

        for (var i = 0; i < _glows.Count && i < spec.Glows.Count; i++)
        {
            var brush = _glows[i].Brush;
            brush.ColorStops.Clear();
            foreach (var (offset, alpha) in FluidField.Stops)
            {
                brush.ColorStops.Add(_compositor.CreateColorGradientStop(offset, Colour(spec.Glows[i].Color, alpha)));
            }
        }
    }

    /// <summary>Starts each glow round its path, or leaves it at rest.</summary>
    private void Animate()
    {
        if (_spec is not { } spec)
        {
            return;
        }

        for (var i = 0; i < _glows.Count && i < spec.Glows.Count; i++)
        {
            var (visual, _, clock) = _glows[i];
            var glow = spec.Glows[i];
            var (x, y, radius, travelX, travelY) = FluidField.Place(glow, ActualWidth, ActualHeight);
            visual.StopAnimation("Offset");
            visual.StopAnimation("Scale");
            clock.StopAnimation("u");
            visual.Offset = new Vector3((float)(x - radius), (float)(y - radius), 0);
            visual.Scale = Vector3.One;
            if (!_moving)
            {
                continue;
            }

            // One round of the path per period: u goes from 0 to 1, again and again.
            var tick = _compositor.CreateScalarKeyFrameAnimation();
            tick.InsertKeyFrame(0f, 0f);
            tick.InsertKeyFrame(1f, 1f, _compositor.CreateLinearEasingFunction());
            tick.Duration = TimeSpan.FromMilliseconds(Math.Max(glow.PeriodMs, 1u));
            tick.IterationBehavior = AnimationIterationBehavior.Forever;
            clock.StartAnimation("u", tick);

            // dx = TravelX · cos(2πu + PhaseX), dy = TravelY · sin(4πu + PhaseY), scale = 1 + Pulse · sin(2πu + PhaseY).
            var offset = _compositor.CreateExpressionAnimation(
                "Vector3(restX + travelX * Cos(6.2831853 * clock.u + phaseX), restY + travelY * Sin(12.5663706 * clock.u + phaseY), 0)");
            offset.SetReferenceParameter(Clock, clock);
            offset.SetScalarParameter("restX", (float)(x - radius));
            offset.SetScalarParameter("restY", (float)(y - radius));
            offset.SetScalarParameter("travelX", (float)travelX);
            offset.SetScalarParameter("travelY", (float)travelY);
            offset.SetScalarParameter("phaseX", glow.PhaseX);
            offset.SetScalarParameter("phaseY", glow.PhaseY);
            visual.StartAnimation("Offset", offset);

            var scale = _compositor.CreateExpressionAnimation(
                "Vector3(1 + pulse * Sin(6.2831853 * clock.u + phaseY), 1 + pulse * Sin(6.2831853 * clock.u + phaseY), 1)");
            scale.SetReferenceParameter(Clock, clock);
            scale.SetScalarParameter("pulse", glow.Pulse);
            scale.SetScalarParameter("phaseY", glow.PhaseY);
            visual.StartAnimation("Scale", scale);
        }
    }

    /// <summary>Stops every animation (the control left the page).</summary>
    private void Rest()
    {
        _moving = false;
        Animate();
    }

    /// <summary>Colour <paramref name="index"/> of the four (the last for a missing one) at <paramref name="alpha"/> × its own.</summary>
    private Color Colour(int index, float alpha)
    {
        if (_colours.Count == 0)
        {
            return Color.FromArgb(0, 0, 0, 0);
        }

        var c = _colours[Math.Clamp(index, 0, _colours.Count - 1)];
        return Color.FromArgb((byte)Math.Round(c.A * Math.Clamp(alpha, 0f, 1f)), c.R, c.G, c.B);
    }

    private static bool Same(FluidSpec a, FluidSpec? b) =>
        b is not null && a.Motion == b.Motion && a.Glows.SequenceEqual(b.Glows);
}
