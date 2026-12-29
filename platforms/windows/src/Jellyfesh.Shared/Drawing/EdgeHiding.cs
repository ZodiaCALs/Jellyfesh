namespace Jellyfesh.Drawing;

/// <summary>What the mini player at the screen's edge does next.</summary>
public enum EdgeStep
{
    Hide,
    Show,
}

/// <summary>A step, and how long everything has to stay as it is before it is taken.</summary>
public readonly record struct EdgeDue(EdgeStep Step, int AfterMs);

/// <summary>
/// When the mini player, kept at an edge of the screen, slides out of sight and when it comes back (Hide
/// at the Screen's Edge, ADR-0049 §2), as on the Mac (EdgeHiding). The rule alone, without a clock: the
/// window says what happens to it, and asks what is due and after how long.
/// </summary>
/// <param name="hideDelayMs">mini-window.hide-delay.</param>
/// <param name="showDelayMs">mini-window.show-delay.</param>
public sealed class EdgeHiding(int hideDelayMs, int showDelayMs)
{
    private bool _pointed;
    private bool _focused;
    private bool _dragged;

    /// <summary>
    /// The person has had to do with the window where it is: they dropped it there, or the pointer or the
    /// keyboard has been in it. One that came there by itself shows until then.
    /// </summary>
    private bool _met;

    /// <summary>The window is kept at an edge it can hide at.</summary>
    public bool Docked { get; set; }

    /// <summary>The pointer is on the window; on its tab while the window is hidden.</summary>
    public bool Pointed
    {
        get => _pointed;
        set => _met |= _pointed = value;
    }

    /// <summary>The window's menu is open.</summary>
    public bool MenuOpen { get; set; }

    /// <summary>The window has the keyboard's focus.</summary>
    public bool Focused
    {
        get => _focused;
        set => _met |= _focused = value;
    }

    /// <summary>The person moves the window, or drags its edge.</summary>
    public bool Dragged
    {
        get => _dragged;
        set => _met |= _dragged = value;
    }

    public bool Hidden { get; private set; }

    /// <summary>What happens next if nothing changes.</summary>
    public EdgeDue? Due
    {
        get
        {
            if (Hidden)
            {
                // With its edge gone (a display, or Pro), moved by itself or with the keyboard in it, it shows at once.
                return !Docked || Focused || !_met ? new(EdgeStep.Show, 0) : Pointed ? new(EdgeStep.Show, showDelayMs) : null;
            }

            return Docked && _met && !Pointed && !MenuOpen && !Focused && !Dragged ? new(EdgeStep.Hide, hideDelayMs) : null;
        }
    }

    /// <summary>The window came where it is by itself: its display is gone, or another took its place.</summary>
    public void Moved() => _met = _pointed || _focused || _dragged;

    public void Take(EdgeStep step)
    {
        Hidden = step == EdgeStep.Hide;
        Pointed = false; // the pointer was on the other of the two, the window or its tab
    }

}
