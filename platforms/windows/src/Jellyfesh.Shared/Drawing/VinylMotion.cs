namespace Jellyfesh.Drawing;

/// <summary>
/// Now Playing's vinyl record (ADR-0038 §4): its numbers (the vinyl tokens) and when it turns. One
/// turn every vinyl.turn (10 s) while music plays; paused or stopped it stays where it is and goes
/// on from there (<see cref="VinylSpin"/>); with the system's animations off, or Reduce Motion, it
/// does not turn.
/// </summary>
public static class VinylMotion
{
    /// <summary>vinyl.turn: one turn while music plays.</summary>
    public const int TurnMs = 10_000;

    /// <summary>vinyl.label: the cover label's diameter, as a share of the record's.</summary>
    public const double Label = 0.42;

    /// <summary>vinyl.hole: the spindle hole, as a share of the record's diameter.</summary>
    public const double Hole = 0.03;

    /// <summary>vinyl.groove-step: the space between grooves, as a share of the record's diameter.</summary>
    public const double GrooveStep = 0.012;

    /// <summary>vinyl.groove-alpha: the grooves' opacity (white).</summary>
    public const double GrooveAlpha = 0.07;

    /// <summary>The disc, #141416 in both appearances.</summary>
    public const uint DiscRgb = 0x141416;

    /// <summary>The record turns: the look shows it, music plays, Now Playing is open and motion is not reduced.</summary>
    public static bool Turns(bool vinyl, bool playing, bool shown, bool reduceMotion) => vinyl && playing && shown && !reduceMotion;

    /// <summary>
    /// The grooves' radii in px for a record <paramref name="diameter"/> px across: a hairline every
    /// <see cref="GrooveStep"/> of the diameter (at least 2 px apart, so a small record's rings do not
    /// run together) from just outside the label to just inside the rim.
    /// </summary>
    public static IReadOnlyList<double> GrooveRadii(double diameter)
    {
        var radii = new List<double>();
        if (diameter <= 0)
        {
            return radii;
        }

        var step = Math.Max(diameter * GrooveStep, 2);
        for (var r = diameter * (Label / 2 + 0.02); r <= diameter * 0.48 + 1e-9; r += step)
        {
            radii.Add(r);
        }

        return radii;
    }
}

/// <summary>
/// Where the record stands across pauses (ADR-0038 §4). The compositor turns it (a linear animation
/// from <see cref="Start"/>'s angle, one turn per <see cref="VinylMotion.TurnMs"/>, forever); when it
/// stops, the app sets the angle <see cref="Stop"/> reckons and the next start goes on from there.
/// Nothing runs per frame.
/// </summary>
public sealed class VinylSpin
{
    private double _angle;
    private long? _since;

    /// <summary>The record turns now.</summary>
    public bool IsTurning => _since is not null;

    /// <summary>Its angle in degrees (0–360) at <paramref name="nowMs"/>.</summary>
    public double Angle(long nowMs) =>
        _since is { } since ? (_angle + (Math.Max(0, nowMs - since) * 360.0 / VinylMotion.TurnMs)) % 360 : _angle;

    /// <summary>Starts turning: the angle to turn from, or null when it already turns.</summary>
    public double? Start(long nowMs)
    {
        if (_since is not null)
        {
            return null;
        }

        _since = nowMs;
        return _angle;
    }

    /// <summary>Stops where it is: the angle to hold, or null when it was still.</summary>
    public double? Stop(long nowMs)
    {
        if (_since is null)
        {
            return null;
        }

        _angle = Angle(nowMs);
        _since = null;
        return _angle;
    }

    /// <summary>Back to upright and still (the record put away).</summary>
    public void Reset()
    {
        _angle = 0;
        _since = null;
    }
}
