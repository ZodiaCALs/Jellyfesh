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
    /// <summary>The window is kept at an edge it can hide at.</summary>
    public bool Docked { get; set; }

    /// <summary>The pointer is on the window; on its tab while the window is hidden.</summary>
    public bool Pointed { get; set; }

    /// <summary>The window's menu is open.</summary>
    public bool MenuOpen { get; set; }

    /// <summary>The window has the keyboard's focus.</summary>
    public bool Focused { get; set; }

    /// <summary>The person moves the window, or drags its edge.</summary>
    public bool Dragged { get; set; }

    public bool Hidden { get; private set; }

    /// <summary>What happens next if nothing changes.</summary>
    public EdgeDue? Due
    {
        get
        {
            if (Hidden)
            {
                // With its edge gone (a display, or Pro) or the keyboard in it, it shows at once.
                return !Docked || Focused ? new(EdgeStep.Show, 0) : Pointed ? new(EdgeStep.Show, showDelayMs) : null;
            }

            return Docked && !Pointed && !MenuOpen && !Focused && !Dragged ? new(EdgeStep.Hide, hideDelayMs) : null;
        }
    }

    public void Take(EdgeStep step)
    {
        Hidden = step == EdgeStep.Hide;
        Pointed = false; // the pointer was on the other of the two, the window or its tab
    }

    /// <summary>The window was closed: the next time it opens it shows.</summary>
    public void Reset()
    {
        Docked = Pointed = MenuOpen = Focused = Dragged = Hidden = false;
    }
}
