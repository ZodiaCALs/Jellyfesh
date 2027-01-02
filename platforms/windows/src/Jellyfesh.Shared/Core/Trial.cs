// Trying looks (ADR-0046; docs/core-api.md, "Trying looks"): Settings › Appearance and Customize's
// settings try a look on the whole app before it is kept. The core holds the trial (TrySettings,
// TryPluginSettings, KeepTrial, UndoTrial) and describes it in the Trial slice; nothing tried is ever
// saved until Keep. These rules say which command a change sends, what a plugin's form shows, what the
// bar says and what Keep does.

namespace Jellyfesh.Core;

/// <summary>What a trial of looks changes (the core's <c>TrialChange</c>), in the order the pages show them.</summary>
public enum TrialChange
{
    Theme,
    Accent,
    Transparency,
    GlassStyle,
    PanelMaterial,
    Backdrop,
    FluidMotion,
    LyricsSize,
    LyricsAlign,
    Translation,
    Romanization,
    LyricsBar,
    LyricsGradual,
    Navigation,
    HomeLayout,
    LyricsFont,
    LyricsWeight,
    LyricsColour,
    WordByWord,

    /// <summary>The appearance plugin's settings (Customize).</summary>
    Plugin,
}

/// <summary>
/// The Trial slice: looks tried from Settings › Appearance or Customize's settings, shown on the whole app
/// and saved only by Keep. While <paramref name="Active"/> the page shows the bar with Undo and Keep, and its
/// controls show the tried values (the Settings slice; <paramref name="PluginSettingsJson"/> for the plugin's form).
/// </summary>
/// <param name="Plugin">The appearance plugin whose settings are tried.</param>
/// <param name="PluginSettingsJson">Those settings (JSON, defaults filled in).</param>
/// <param name="NeedsPro">It tries a Pro look while Pro is off: Keep opens the Pro sheet.</param>
/// <param name="Keeping">Keep was chosen and waits for Pro: the core keeps the trial once Pro is active.</param>
public sealed record TrialState(
    ulong Version,
    bool Active,
    IReadOnlyList<TrialChange> Changes,
    string? Plugin,
    string? PluginSettingsJson,
    bool NeedsPro,
    bool Keeping)
{
    public static TrialState None { get; } = new(0, false, [], null, null, false, false);
}

/// <summary>What the trial bar says under "Trying a new look.".</summary>
public enum TrialNote
{
    /// <summary>"Keep it, or Undo to go back."</summary>
    KeepOrUndo,

    /// <summary>"Keeping it needs Jellyfesh Pro.": Keep opens the Pro sheet.</summary>
    NeedsPro,
}

/// <summary>What Keep does.</summary>
public enum TrialKeep
{
    /// <summary>Sends KeepTrial: the core saves the trial.</summary>
    Save,

    /// <summary>Opens the Pro sheet and sends KeepTrial: the core keeps the trial once Pro is active.</summary>
    ProSheet,
}

/// <summary>The trial's rules, apart from the views so the tests read them.</summary>
public static class TrialRules
{
    /// <summary>The bar for the slice; null hides it.</summary>
    public static TrialNote? Note(TrialState trial) =>
        !trial.Active ? null : trial.NeedsPro ? TrialNote.NeedsPro : TrialNote.KeepOrUndo;

    public static TrialKeep Keep(TrialState trial) => trial.NeedsPro ? TrialKeep.ProSheet : TrialKeep.Save;

    /// <summary>Whether a plugin's settings are tried before they are kept: an appearance plugin's (Customize).</summary>
    public static bool TriesSettings(PluginInfo plugin) => plugin.Capabilities.Contains("appearance");

    /// <summary>The settings a plugin's form shows: the tried ones while the trial holds them, else <paramref name="stored"/>.</summary>
    public static string ShownSettings(TrialState trial, string plugin, string stored) =>
        trial.Active && trial.Plugin == plugin && trial.PluginSettingsJson is { } tried ? tried : stored;
}
