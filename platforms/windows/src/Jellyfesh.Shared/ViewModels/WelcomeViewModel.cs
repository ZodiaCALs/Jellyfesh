using Jellyfesh.Core;
using Jellyfesh.Services;

namespace Jellyfesh.ViewModels;

/// <summary>A line of the welcome guide's Jellyfesh Pro part about how Pro is unlocked.</summary>
public enum WelcomeProLine
{
    /// <summary>"Pro features are free in this preview build."</summary>
    Preview,

    /// <summary>"Unlock it with a code: Settings › Extensions › Jellyfesh Pro › Enter Code…"</summary>
    Code,

    /// <summary>"Buy it in Settings › Extensions › Jellyfesh Pro."</summary>
    Store,

    /// <summary>"App Store and Google Play copies of Jellyfesh sell Pro in their store and take no code."</summary>
    StoreCopies,
}

/// <summary>
/// The welcome guide (ADR-0042; docs/ui.md, "Welcome Guide"): where Jellyfesh is installed (the app's
/// own folder), what is free, what Jellyfesh Pro adds and how this build unlocks it, privacy in short,
/// and the legal pages. It opens once at launch while the core's <see cref="AppSettings.WelcomeSeen"/>
/// is off, and from Settings › About › Welcome Guide…; the app shows it as a dialog when
/// <see cref="Requested"/> is raised and reports its closing with <see cref="Closed"/>, which turns the
/// setting on. The same rules as the other apps' (platforms/linux/src/logic/welcome.rs).
/// </summary>
public sealed class WelcomeViewModel(ShellServices services, string installPath, AboutInfo.Links? links)
{
    private readonly ShellServices _s = services;

    /// <summary>The folder Jellyfesh runs from, as Setup installed it (or wherever it was copied).</summary>
    public string InstallPath { get; } = installPath;

    /// <summary>The website's legal pages, when the build knows the website.</summary>
    public AboutInfo.Links? Links { get; } = links;

    /// <summary>Raised when the guide should open (the app shows it as a dialog).</summary>
    public event Action? Requested;

    /// <summary>How Pro is unlocked in this build, from the core's Pro slice.</summary>
    public IReadOnlyList<WelcomeProLine> ProLines => Lines(_s.Hub.State.Pro);

    /// <summary>
    /// Free in a Pro Preview build; else a code where the build takes codes, and the store where it
    /// sells Pro (the direct download says the App Store and Google Play copies sell it there).
    /// </summary>
    public static IReadOnlyList<WelcomeProLine> Lines(ProState pro)
    {
        if (pro.Preview)
        {
            return [WelcomeProLine.Preview];
        }

        var lines = new List<WelcomeProLine>();
        if (pro.Codes)
        {
            lines.Add(WelcomeProLine.Code);
        }

        lines.Add(pro.Stores.Count > 0 ? WelcomeProLine.Store : WelcomeProLine.StoreCopies);
        return lines;
    }

    /// <summary>
    /// The privacy part's sentence about a Jellyfesh Pro code, in the app's words: the public list's
    /// check, or in a build made with a Pro server the PC's sign-in with it (ADR-0043 §8).
    /// </summary>
    public string CodeCheck => _s.L.Get(CodeCheckKey(_s.Hub.State.Pro));

    /// <summary>Which sentence: builds made with a Pro server sign the PC in with it (<see cref="ProState.SignsIn"/>).</summary>
    public static string CodeCheckKey(ProState pro) => pro.SignsIn ? "Welcome_PrivacyServer" : "Welcome_PrivacyCode";

    /// <summary>Whether the guide opens at launch: until it has been seen, never in a smoke test (which opens it as a step).</summary>
    public static bool OpensAtLaunch(bool seen, bool automated) => !seen && !automated;

    /// <summary>At launch, once the core's settings are in.</summary>
    public void StartIfDue(bool automated)
    {
        if (OpensAtLaunch(_s.Hub.State.Settings.WelcomeSeen, automated))
        {
            Requested?.Invoke();
        }
    }

    /// <summary>Settings › About › Welcome Guide….</summary>
    public void Show() => Requested?.Invoke();

    /// <summary>The dialog closed (Continue, Esc or its close button): the guide has been seen.</summary>
    public void Closed()
    {
        var settings = _s.Hub.State.Settings;
        if (!settings.WelcomeSeen)
        {
            _s.Send(new CoreCommand.SetSettings(settings with { WelcomeSeen = true }));
        }
    }

    /// <summary>A Pro line in the app's words.</summary>
    public string Text(WelcomeProLine line) => line switch
    {
        WelcomeProLine.Preview => _s.L.Get("Pro_Preview"),
        WelcomeProLine.Code => _s.L.Get("Welcome_ProCode"),
        WelcomeProLine.Store => _s.L.Get("Welcome_ProStore"),
        _ => _s.L.Get("Welcome_ProStoreCopies"),
    };
}
