using Microsoft.UI.Composition.SystemBackdrops;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Media;
using Microsoft.Windows.System.Power;
using Windows.UI.ViewManagement;

namespace Jellyfesh.App.Theming;

/// <summary>
/// The window material and the glass fallbacks (ADR-0007): Mica Alt on Windows 11 (Luminous,
/// v0.0.6: the title bar's material; the navigation pane is Clear glass over the field); the solid
/// field on Windows 10 (Mica falls back to a solid colour there anyway); and solid Cloud for every
/// glass surface when transparency effects are off, in Battery Saver, in high contrast or with
/// Reduce effects (Misty MAT-08). Blur and tint never animate (MAT-10): a change swaps them.
/// </summary>
internal sealed class BackdropController
{
    private readonly Window _window;
    private readonly DispatcherQueue _queue;
    private readonly UISettings _ui = new();
    private readonly AccessibilitySettings _accessibility = new();
    private MicaBackdrop? _mica;
    private bool _reduceEffects;
    private bool _backdropFailed;

    public BackdropController(Window window)
    {
        _window = window;
        _queue = window.DispatcherQueue;
        // These fire on background threads. Each subscription is guarded: some appeared after
        // Windows 10 1809, the minimum (ADR-0007), and a missing one only loses live updates. High
        // contrast is followed by the window (UISettings.ColorValuesChanged, then ApplyTheme, which
        // refreshes the material): AccessibilitySettings refuses its own event in a desktop app.
        Try(() => _ui.AdvancedEffectsEnabledChanged += (_, _) => _queue.TryEnqueue(Refresh));
        Try(() => PowerManager.EnergySaverStatusChanged += (_, _) => _queue.TryEnqueue(Refresh));
    }

    /// <summary>True when Mica shows through the window (the content then leaves the pane clear).</summary>
    public bool HasMica { get; private set; }

    public bool IsHighContrast => _accessibility.HighContrast;

    /// <summary>The system keeps glass solid: transparency effects off, battery saver or high contrast (not the app's own setting).</summary>
    public bool IsSystemSolid { get; private set; }

    /// <summary>Raised after the material changed (UI thread).</summary>
    public event Action? Changed;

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
        var solid = _reduceEffects || IsSystemSolid;
        var mica = false;
        try
        {
            // Mica is Windows 11's; on Windows 10 IsSupported is false and the field shows instead.
            mica = !solid && MicaController.IsSupported();
            if (mica)
            {
                _mica ??= new MicaBackdrop { Kind = MicaKind.BaseAlt };
                if (!ReferenceEquals(_window.SystemBackdrop, _mica))
                {
                    _window.SystemBackdrop = _mica;
                }
            }
            else if (_window.SystemBackdrop is not null)
            {
                _window.SystemBackdrop = null;
            }
        }
        catch (Exception e)
        {
            // Without a system backdrop the window shows the field: the look of Windows 10.
            mica = false;
            if (!_backdropFailed)
            {
                _backdropFailed = true;
                Shell.AppLog.Write("Mica is not available", e);
            }
        }

        HasMica = mica;
        ThemeBrushes.SetSolidGlass(solid);
        Changed?.Invoke();
    }

    private static int _failures;

    /// <summary>A material setting Windows refuses (an older version): left out, and logged the first few times.</summary>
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
                Shell.AppLog.Write("the window material: a setting is not available on this PC", e);
            }
        }
    }
}
