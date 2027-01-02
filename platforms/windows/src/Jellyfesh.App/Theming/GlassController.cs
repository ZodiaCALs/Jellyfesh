using Microsoft.UI.Dispatching;
using Microsoft.Windows.System.Power;
using Windows.UI.ViewManagement;

namespace Jellyfesh.App.Theming;

/// <summary>
/// Whether glass may be translucent (ADR-0007): solid Cloud for every glass surface when Windows'
/// transparency effects are off, in Battery Saver, in high contrast or with Reduce Motion and Transparency
/// (Misty MAT-08). Blur and tint never animate (MAT-10): a change swaps them. The window itself has no
/// material of Windows' any more (Mica until v0.1.2): the Luminous field covers all of it.
/// </summary>
internal sealed class GlassController
{
    private readonly UISettings _ui = new();
    private readonly AccessibilitySettings _accessibility = new();
    private bool _reduceEffects;

    public GlassController(DispatcherQueue queue)
    {
        // These fire on background threads. Each subscription is guarded: some appeared after
        // Windows 10 1809, the minimum (ADR-0007), and a missing one only loses live updates. High
        // contrast is followed by the window (UISettings.ColorValuesChanged, then ApplyTheme, which
        // refreshes this): AccessibilitySettings refuses its own event in a desktop app.
        Try(() => _ui.AdvancedEffectsEnabledChanged += (_, _) => queue.TryEnqueue(Refresh));
        Try(() => PowerManager.EnergySaverStatusChanged += (_, _) => queue.TryEnqueue(Refresh));
    }

    /// <summary>The system keeps glass solid: transparency effects off, battery saver or high contrast (not the app's own setting).</summary>
    public bool IsSystemSolid { get; private set; }

    public void SetReduceEffects(bool reduce)
    {
        _reduceEffects = reduce;
        Refresh();
    }

    public void Refresh()
    {
        var batterySaver = false;
        var effects = true;
        var highContrast = false;
        Try(() => batterySaver = PowerManager.EnergySaverStatus == EnergySaverStatus.On);
        Try(() => effects = _ui.AdvancedEffectsEnabled);
        Try(() => highContrast = _accessibility.HighContrast);
        IsSystemSolid = !effects || batterySaver || highContrast;
        ThemeBrushes.SetSolidGlass(_reduceEffects || IsSystemSolid);
    }

    private static int _failures;

    /// <summary>A setting Windows refuses (an older version): left out, and logged the first few times.</summary>
    private static void Try(Action action)
    {
        try
        {
            action();
        }
        catch (Exception e)
        {
            if (Interlocked.Increment(ref _failures) <= 3)
            {
                Shell.AppLog.Write("the glass: a setting is not available on this PC", e);
            }
        }
    }
}
