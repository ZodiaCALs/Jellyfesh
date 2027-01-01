using System.Numerics;
using Jellyfesh.Drawing;
using Microsoft.UI.Composition;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Shapes;
using Windows.Foundation;
using Windows.UI;

namespace Jellyfesh.App.Controls;

/// <summary>
/// Now Playing's vinyl record (ADR-0038 §4), in the artwork's place while the look says so: a
/// #141416 disc with hairline grooves (white at vinyl.groove-alpha, every vinyl.groove-step of the
/// diameter from the label to the rim, at least 2 px apart; built once per size), the cover as a
/// round label of vinyl.label of the diameter, and a spindle hole of vinyl.hole. It is square, as
/// wide as it is given. The label turns on the compositor: a linear animation of its Rotation, one
/// turn per vinyl.turn, repeated forever (the rings look the same at any angle, so only the label
/// moves). Stopping holds the angle <see cref="VinylSpin"/> reckons and the next start goes on from
/// there. No app code runs per frame and nothing is laid out again while it turns.
/// </summary>
public sealed partial class VinylRecord : Grid
{
    public static readonly DependencyProperty ArtworkUriProperty =
        DependencyProperty.Register(nameof(ArtworkUri), typeof(string), typeof(VinylRecord), new PropertyMetadata(null, (d, e) => Artwork.SetUri(((VinylRecord)d)._cover, e.NewValue as string)));

    /// <summary>The disc, in both appearances.</summary>
    public static readonly Color DiscColor = Color.FromArgb(
        255, (byte)((VinylMotion.DiscRgb >> 16) & 0xFF), (byte)((VinylMotion.DiscRgb >> 8) & 0xFF), (byte)(VinylMotion.DiscRgb & 0xFF));

    private readonly Canvas _grooves = new() { IsHitTestVisible = false };
    private readonly Border _label = new() { HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center };
    private readonly Image _cover = new() { Stretch = Stretch.UniformToFill };
    private readonly Ellipse _hole = new() { HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center };
    private readonly VinylSpin _spin = new();
    private ScalarKeyFrameAnimation? _turn;
    private double _diameter;

    public VinylRecord()
    {
        var disc = new SolidColorBrush(DiscColor);
        Children.Add(new Ellipse { Fill = disc });
        Children.Add(_grooves);
        Artwork.SetSide(_cover, VinylMotion.Label * NowPlayingStage.Cover);
        _label.Background = (Brush)Application.Current.Resources["JfFill"];
        _label.Child = _cover;
        Children.Add(_label);
        _hole.Fill = disc;
        Children.Add(_hole);
        SizeChanged += (_, e) => Build(Math.Min(e.NewSize.Width, e.NewSize.Height));
    }

    /// <summary>The cover, as a file URI (the player's artwork).</summary>
    public string? ArtworkUri
    {
        get => (string?)GetValue(ArtworkUriProperty);
        set => SetValue(ArtworkUriProperty, value);
    }

    /// <summary>Turns the label on the compositor (true), or holds it where it is now (false).</summary>
    public void SetTurning(bool turning)
    {
        var now = Environment.TickCount64;
        if (turning)
        {
            if (_spin.Start(now) is not { } from)
            {
                return; // already turning
            }

            var compositor = CompositionTarget.GetCompositorForCurrentThread();
            var linear = compositor.CreateLinearEasingFunction();
            _turn = compositor.CreateScalarKeyFrameAnimation();
            _turn.Target = "Rotation";
            _turn.InsertKeyFrame(0f, (float)from, linear);
            _turn.InsertKeyFrame(1f, (float)from + 360f, linear);
            _turn.Duration = TimeSpan.FromMilliseconds(VinylMotion.TurnMs);
            _turn.IterationBehavior = AnimationIterationBehavior.Forever;
            _label.StartAnimation(_turn);
        }
        else if (_spin.Stop(now) is { } angle)
        {
            StopTurning();
            _label.Rotation = (float)angle;
        }
    }

    /// <summary>Puts the record away: upright and still.</summary>
    public void Reset()
    {
        StopTurning();
        _spin.Reset();
        _label.Rotation = 0;
    }

    /// <summary>Square: the width it is given (the height when the width is open).</summary>
    protected override Size MeasureOverride(Size availableSize)
    {
        var side = double.IsInfinity(availableSize.Width) ? availableSize.Height : availableSize.Width;
        if (!double.IsInfinity(availableSize.Height))
        {
            side = Math.Min(side, availableSize.Height);
        }

        side = double.IsInfinity(side) ? 0 : side;
        base.MeasureOverride(new Size(side, side));
        return new Size(side, side);
    }

    private void StopTurning()
    {
        if (_turn is not null)
        {
            _label.StopAnimation(_turn);
            _turn = null;
        }
    }

    /// <summary>The grooves, the label and the hole for a record <paramref name="side"/> px across.</summary>
    private void Build(double side)
    {
        if (side <= 0 || Math.Abs(side - _diameter) < 0.5)
        {
            return;
        }

        _diameter = side;
        _grooves.Width = _grooves.Height = side;
        _grooves.Children.Clear();
        var groove = new SolidColorBrush(Color.FromArgb((byte)Math.Round(255 * VinylMotion.GrooveAlpha), 255, 255, 255));
        foreach (var r in VinylMotion.GrooveRadii(side))
        {
            var ring = new Ellipse { Width = 2 * r, Height = 2 * r, Stroke = groove, StrokeThickness = 1 };
            Canvas.SetLeft(ring, (side / 2) - r);
            Canvas.SetTop(ring, (side / 2) - r);
            _grooves.Children.Add(ring);
        }

        var label = side * VinylMotion.Label;
        _label.Width = _label.Height = label;
        _label.CornerRadius = new CornerRadius(label / 2);
        _label.CenterPoint = new Vector3((float)(label / 2), (float)(label / 2), 0);
        _hole.Width = _hole.Height = Math.Max(2, side * VinylMotion.Hole);
    }
}
