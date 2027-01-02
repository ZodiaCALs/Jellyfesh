namespace Jellyfesh.Core;

public enum AppearancePreference
{
    System,
    Light,
    Dark,
}

/// <summary>The Now Playing backdrop: baked artwork, or Misty's own field (ADR-0013); kept in step with <see cref="NowPlayingBackground"/>.</summary>
public enum BackdropStyle
{
    Artwork,
    Misty,
}

/// <summary>
/// What Now Playing shows behind it (docs/ui.md v0.0.10, ADR-0029 §6): the baked backdrop, the
/// Blurred Cover the core bakes beside it, or Misty's field; from v0.1.1 Fluid (ADR-0039, Jellyfesh
/// Pro), the cover's colours in soft glows that move slowly.
/// </summary>
public enum NowPlayingBackground
{
    Artwork,
    BlurredCover,
    Misty,
    Fluid,
}

/// <summary>
/// A glass style (ADR-0039, Jellyfesh Pro), Settings › Appearance › Transparency › Glass Style: a
/// recipe over Misty's grades (<see cref="GlassRecipe"/>). The look says which recipe to draw:
/// Standard while Pro is off.
/// </summary>
public enum GlassStyle
{
    Standard,
    Clear,
    Frosted,
    Smoked,
    Milky,
    Deep,
}

/// <summary>How the Fluid backdrop moves (ADR-0039): slow and close, the default, or quicker and wider.</summary>
public enum FluidMotion
{
    Calm,
    Flowing,
    Lively,
}

/// <summary>
/// How far Radio reaches from the liked songs: Settings › Playback › Radio › Explore (ADR-0040).
/// The core picks the songs; a change applies from Radio's next refill.
/// </summary>
public enum RadioExplore
{
    /// <summary>Close to the liked songs: more of them and of their artists' other songs.</summary>
    Familiar,
    /// <summary>The default, wider than v0.1.0's Radio.</summary>
    Balanced,
    /// <summary>Further: more songs like the songs Radio found, and other artists first.</summary>
    Adventurous,
}

/// <summary>Where the theme hue comes from.</summary>
public abstract record HueSource
{
    private HueSource() { }

    public sealed record Artwork : HueSource;

    public sealed record Fixed(float Hue) : HueSource;
}

/// <summary>
/// How much Jellyfesh moves (Settings › Appearance › Animations; ADR-0056): springy, soft and short, or not at
/// all. The system's own and Reduce Motion and Transparency still ask for less (<c>Drawing.Movement</c>).
/// </summary>
public enum Animations
{
    Lively,
    Calm,
    Off,
}

/// <summary>How lyrics lines line up on Now Playing.</summary>
public enum LyricsAlign
{
    /// <summary>The start edge (left in left-to-right text).</summary>
    Start,
    Center,
}

/// <summary>
/// Where the places are in a wide window (Settings › Appearance › Layout; ADR-0050). Narrow windows keep
/// their tabs; the look has the places and their order for all three.
/// </summary>
public enum Navigation
{
    /// <summary>The panel at the side.</summary>
    Sidebar,

    /// <summary>A bar at the top with the places and the search field.</summary>
    TopBar,

    /// <summary>A narrow strip of icons at the side (Icon Rail).</summary>
    Rail,
}

/// <summary>How Home is laid out (ADR-0050); the look has the sections and their order for both.</summary>
public enum HomeLayout
{
    /// <summary>Shelves of covers.</summary>
    Shelves,

    /// <summary>Every section as columns of small rows.</summary>
    Compact,
}

/// <summary>Crossfade between tracks; with album continuity, tracks of one album join gaplessly.</summary>
public sealed record CrossfadeSettings(bool Enabled, uint DurationMs, bool AlbumContinuity)
{
    public const uint MinDurationMs = 1_000;
    public const uint MaxDurationMs = 12_000;

    public static CrossfadeSettings Default { get; } = new(false, 6_000, true);
}

/// <summary>Where the proxy comes from (docs/proxy.md): the system, address by address; none at all; or <see cref="ProxySettings.Address"/>.</summary>
public enum ProxyMode
{
    System,
    None,
    Custom,
}

/// <summary>Which proxy everything Jellyfesh fetches goes through; an address on the local network never does.</summary>
/// <param name="Address">With Custom: http://, https:// or socks5://; while it is blank the system's proxies count.</param>
/// <param name="Name">The name the proxy wants, blank when it wants none.</param>
/// <param name="HasPassword">The keystore has its password (<see cref="CoreCommand.SetProxyPassword"/>): the core's to say.</param>
public sealed record ProxySettings(
    ProxyMode Mode = ProxyMode.System,
    string Address = "",
    string Name = "",
    bool HasPassword = false);

/// <summary>
/// The core's <c>Settings</c> slice. The core stores it and applies playback, library and source
/// settings; the shell applies the appearance ones, the lyrics bar and Desktop Lyrics among them.
/// Change it by sending back a modified copy (<see cref="CoreCommand.SetSettings"/>).
/// </summary>
/// <param name="CheckForUpdates">Direct downloads: check at most once a day.</param>
/// <param name="ShowLyricsBar">The one-line lyrics bar in the player bar.</param>
/// <param name="DesktopLyrics">The current line in a window of its own above other apps.</param>
/// <param name="StreamingQuality">The level asked of sources (ADR-0026), also the bar's quality menu.</param>
/// <param name="Downloads">Settings › Downloads (ADR-0025). The core always sends it; null (a record built without it) reads as <see cref="DownloadSettings.Default"/>.</param>
/// <param name="MiniPlayer">Settings › Appearance › Mini Player (ADR-0026). Null (a record built without it) reads as <see cref="MiniPlayerSettings.Default"/>.</param>
/// <param name="NowPlayingBackground">Settings › Appearance › Now Playing Backdrop (v0.0.10); the core keeps <see cref="Style"/> in step.</param>
/// <param name="PanelMaterial">Settings › Appearance › Transparency › Panel Material (v0.0.10): what menus and popovers open on.</param>
/// <param name="RadioExplore">Settings › Playback › Radio › Explore (v0.1.1, ADR-0040): how far Radio reaches.</param>
/// <param name="GlassStyle">Settings › Appearance › Transparency › Glass Style (ADR-0039, Jellyfesh Pro).</param>
/// <param name="FluidMotion">Settings › Appearance › Fluid Motion, with the Fluid backdrop (ADR-0039).</param>
/// <param name="Vinyl">Vinyl (Now Playing's vinyl button, ADR-0038 §4): shown only while the look says so (Pro).</param>
/// <param name="WelcomeSeen">The welcome guide has been seen (ADR-0042): shown at launch while false, set when it closes; the core keeps it on.</param>
/// <param name="PluginGuideSeen">The plugin guide has been seen (ADR-0048): it opens by itself once, after the welcome guide.</param>
/// <param name="OpeningAnimation">Settings › Appearance › Opening Animation (ADR-0047).</param>
/// <param name="Navigation">Settings › Appearance › Layout › Navigation (ADR-0050).</param>
/// <param name="HomeLayout">Settings › Appearance › Layout › Home (ADR-0050).</param>
/// <param name="LyricsScale">The Lyrics Size (ADR-0059): the line, the translation and the romanization in Now Playing × it, 0.6 to 2.0.</param>
/// <param name="LyricsGradual">Settings › Appearance › Lyrics › Gradual Change (ADR-0051).</param>
/// <param name="LyricsFont">The lyrics' own font (ADR-0059): null for the app's; "system", "rounded", "serif", "mono", or a family on this PC. The look says what to draw.</param>
/// <param name="LyricsWeight">The lyrics' own weight (Jellyfesh Pro), or null for the look's.</param>
/// <param name="LyricsColour">The colour of sung words (Jellyfesh Pro), or null for the look's.</param>
/// <param name="WordByWord">Words light as they are sung, when the lyrics have their times (ADR-0059).</param>
/// <param name="WordRise">Words Rise: a word goes up a little as it begins.</param>
/// <param name="WordGrow">Long Notes Grow: a word that is held swells letter by letter.</param>
/// <param name="WordEstimate">Estimate the Words: the core gives words times in lines that have none.</param>
/// <param name="Animations">Settings › Appearance › Animations (ADR-0056).</param>
/// <param name="Proxy">Settings › Sources › Proxy (docs/proxy.md). The core always sends it; null (a record built without it) leaves the core's as it is.</param>
public sealed record AppSettings(
    AppearancePreference Appearance,
    BackdropStyle Style,
    string AppIcon,
    HueSource HueSource,
    bool ReduceEffects,
    float Transparency,
    float LyricsScale,
    LyricsAlign LyricsAlign,
    bool ShowTranslation,
    bool ShowRomanization,
    CrossfadeSettings Crossfade,
    ReplayGainMode ReplayGainMode,
    float PreampDb,
    EqSettings Eq,
    string? OutputDevice,
    bool ResumeOnLaunch,
    bool WatchFolders,
    bool AllowCommunityPlugins,
    bool CheckForUpdates = true,
    bool ShowLyricsBar = true,
    bool DesktopLyrics = false,
    StreamingQuality StreamingQuality = StreamingQuality.Auto,
    DownloadSettings? Downloads = null,
    MiniPlayerSettings? MiniPlayer = null,
    NowPlayingBackground NowPlayingBackground = NowPlayingBackground.Artwork,
    global::Jellyfesh.Appearance.PanelMaterial PanelMaterial = global::Jellyfesh.Appearance.PanelMaterial.Solid,
    RadioExplore RadioExplore = RadioExplore.Balanced,
    GlassStyle GlassStyle = GlassStyle.Standard,
    FluidMotion FluidMotion = FluidMotion.Flowing,
    bool Vinyl = false,
    bool WelcomeSeen = false,
    bool PluginGuideSeen = false,
    bool OpeningAnimation = true,
    Navigation Navigation = Navigation.Sidebar,
    HomeLayout HomeLayout = HomeLayout.Shelves,
    bool LyricsGradual = true,
    string? LyricsFont = null,
    LyricsWeight? LyricsWeight = null,
    LyricsHighlight? LyricsColour = null,
    bool WordByWord = true,
    bool WordRise = true,
    bool WordGrow = true,
    bool WordEstimate = false,
    Animations Animations = Animations.Lively,
    ProxySettings? Proxy = null)
{
    /// <summary>How see-through glass is by default: the tokens' own alphas (0 solid … 1 clearest).</summary>
    public const float DefaultTransparency = 0.5f;

    public static AppSettings Default { get; } = new(
        AppearancePreference.System,
        BackdropStyle.Artwork,
        "automatic",
        new HueSource.Artwork(),
        ReduceEffects: false,
        DefaultTransparency,
        LyricsScale: 1f,
        LyricsAlign.Start,
        ShowTranslation: true,
        ShowRomanization: true,
        CrossfadeSettings.Default,
        ReplayGainMode.Off,
        PreampDb: 0f,
        EqSettings.None,
        OutputDevice: null,
        ResumeOnLaunch: false,
        WatchFolders: true,
        AllowCommunityPlugins: false,
        CheckForUpdates: true,
        ShowLyricsBar: true,
        DesktopLyrics: false,
        StreamingQuality.Auto,
        DownloadSettings.Default,
        MiniPlayerSettings.Default);
}
