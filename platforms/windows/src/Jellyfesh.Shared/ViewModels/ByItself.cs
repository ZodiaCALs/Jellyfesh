using Jellyfesh.Core;

namespace Jellyfesh.ViewModels;

/// <summary>What opens over the window without being asked for.</summary>
public enum OwnDialog
{
    None,

    /// <summary>The welcome guide, until it has been seen (ADR-0042).</summary>
    WelcomeGuide,

    /// <summary>The plugin guide, once, after it (ADR-0048).</summary>
    PluginGuide,

    /// <summary>Sign In This Device, while the core says that the person hasn't seen its offer (ADR-0054).</summary>
    SignInDevice,
}

/// <summary>
/// What opens by itself, one after the other in this order and each at most once in a run: closing one is
/// recorded by the core, whose answer comes a moment later. The app asks when its window is free (no other
/// dialog, no opening animation, Now Playing not on its way) and opens what is <see cref="Next"/>. Never in
/// a test's run, which opens them as steps of its own.
/// </summary>
public sealed class ByItself(ShellServices services, bool automated)
{
    private readonly HashSet<OwnDialog> _opened = [];
    private bool _offered;

    /// <summary>Raised to open one; the app shows it.</summary>
    public event Action<OwnDialog>? Requested;

    /// <summary>The next one due, None when nothing is.</summary>
    public OwnDialog Next
    {
        get
        {
            var (settings, pro) = (services.Hub.State.Settings, services.Hub.State.Pro);
            return automated ? OwnDialog.None
                : !settings.WelcomeSeen && !_opened.Contains(OwnDialog.WelcomeGuide) ? OwnDialog.WelcomeGuide
                : !settings.PluginGuideSeen && !_opened.Contains(OwnDialog.PluginGuide) ? OwnDialog.PluginGuide
                : pro.SignIn is { Prompt: true, CodeNeeded: false } && !_offered ? OwnDialog.SignInDevice
                : OwnDialog.None;
        }
    }

    /// <summary>Opens the next one; false when nothing is due.</summary>
    public bool Open()
    {
        var next = Next;
        if (next == OwnDialog.None)
        {
            return false;
        }

        if (next == OwnDialog.SignInDevice)
        {
            _offered = true;
        }
        else
        {
            _opened.Add(next);
        }

        Requested?.Invoke(next);
        return true;
    }

    /// <summary>The core has heard that the offer was put off: should it ever make another, that one is new.</summary>
    internal void Follow(SliceChange changes)
    {
        if (changes.HasFlag(SliceChange.Pro) && services.Hub.State.Pro.SignIn is not { Prompt: true })
        {
            _offered = false;
        }
    }
}
