// The v0.0.7 slices: AI Lyrics (ADR-0019), the look (ADR-0020), Jellyfesh Pro and updates
// (ADR-0021), as docs/core-api.md describes them. The core decides every value; the app shows them.

namespace Jellyfesh.Core;

// ---- AI Lyrics ------------------------------------------------------------------------------

public enum AiLyricsMode
{
    /// <summary>Whisper in the app; nothing leaves the device.</summary>
    OnDevice,

    /// <summary>The person's own provider, with their API key, after consent.</summary>
    Online,
}

/// <summary>What making lyrics would do now.</summary>
/// <param name="Engine">The engine, in the plugin's words: "Whisper Base on this device".</param>
/// <param name="UploadTo">The origin the online mode sends audio to.</param>
/// <param name="Automatic">Lyrics are made for each song that starts without synced lyrics.</param>
public sealed record AiLyricsPlan(AiLyricsMode Mode, string Engine, string? UploadTo, bool Automatic);

/// <summary>What must happen before <see cref="CoreCommand.MakeLyrics"/> works.</summary>
public abstract record AiLyricsNeed
{
    private AiLyricsNeed() { }

    /// <summary>Ready: Create Synced Lyrics works.</summary>
    public sealed record Nothing : AiLyricsNeed;

    /// <summary>Jellyfesh Pro is inactive: the Pro sheet.</summary>
    public sealed record Pro : AiLyricsNeed;

    /// <summary>The online mode needs the person's API key: Open AI Lyrics Settings.</summary>
    public sealed record SignIn : AiLyricsNeed;

    /// <summary>"Send This Song to {Origin}?", answered with AllowAudioUpload.</summary>
    public sealed record Consent(string Origin) : AiLyricsNeed;

    /// <summary>Download this on-device model first.</summary>
    public sealed record Model(string Id, string Name, ulong Bytes) : AiLyricsNeed;

    /// <summary>Making lyrics cannot work as set up; the reason is the core's.</summary>
    public sealed record Unavailable(string Reason) : AiLyricsNeed;
}

/// <summary>Where a lyrics job is.</summary>
public abstract record LyricsJobStage
{
    private LyricsJobStage() { }

    public sealed record Waiting : LyricsJobStage;

    public sealed record ReadingAudio : LyricsJobStage;

    public sealed record Sending(string Origin) : LyricsJobStage;

    /// <summary><paramref name="Fraction"/> from 0 to 1.</summary>
    public sealed record Recognising(float Fraction) : LyricsJobStage;

    public sealed record TimingWords : LyricsJobStage;

    public sealed record Done : LyricsJobStage;

    public sealed record Failed(string Message) : LyricsJobStage;

    public sealed record Cancelled : LyricsJobStage;

    /// <summary>Still waiting or running: Cancel stops it.</summary>
    public bool IsActive => this is not (Done or Failed or Cancelled);
}

/// <summary>A lyrics job: <see cref="Uid"/> when made for the song playing, <see cref="LibraryId"/> for a library song.</summary>
public sealed record LyricsJob(ulong Id, string Title, string? Artist, ulong? Uid, long? LibraryId, LyricsJobStage Stage);

/// <summary>Where an on-device speech model is.</summary>
public abstract record SpeechModelStatus
{
    private SpeechModelStatus() { }

    public sealed record NotDownloaded : SpeechModelStatus;

    /// <summary><paramref name="Fraction"/> from 0 to 1.</summary>
    public sealed record Downloading(float Fraction) : SpeechModelStatus;

    public sealed record Ready : SpeechModelStatus;

    public sealed record Failed(string Message) : SpeechModelStatus;
}

/// <summary>What an on-device model is good at: each has its line in On-Device Models (docs/models.md).</summary>
public enum ModelNote
{
    Quickest,
    Quick,
    QuickEnglish,
    Light,
    Balanced,
    Exact,
    ExactQuick,
    ExactFull,
    MostExactLight,
    MostExact,
    Texts,
}

/// <summary>What On-Device Models says of a model beside its name, its size and its download (docs/models.md):
/// of a speech model and a text model alike.</summary>
/// <param name="KeptBytes">What an interrupted download left: the next one goes on from there, Delete… removes it.</param>
/// <param name="Note">What it is good at: the line under its name.</param>
/// <param name="MemoryBytes">The memory it takes while it works, at its most.</param>
/// <param name="Languages">How many languages it understands.</param>
/// <param name="Language">The language it understands (a BCP 47 tag), when it is one alone.</param>
/// <param name="Recommended">Recommended for this device.</param>
/// <param name="InUse">The round mark: the plugin works with it. One of them has it, here or not.</param>
/// <param name="Next">Chosen, and used as soon as its download is done.</param>
public sealed record ModelFacts(
    ulong KeptBytes = 0,
    ModelNote? Note = null,
    ulong MemoryBytes = 0,
    uint Languages = 0,
    string? Language = null,
    bool Recommended = false,
    bool InUse = false,
    bool Next = false);

/// <summary>An on-device speech model ("Base · 148 MB").</summary>
public sealed record SpeechModel(string Id, string Name, ulong Bytes, SpeechModelStatus State)
{
    public ModelFacts Facts { get; init; } = new();
}

/// <summary>An origin the person allowed a plugin to send audio to (Sending Audio).</summary>
public sealed record AudioConsent(string Plugin, string Origin);

/// <summary>The <c>AiLyrics</c> slice.</summary>
/// <param name="Available">Offer Create Synced Lyrics (Pro may still be needed: see <see cref="Need"/>).</param>
/// <param name="Plugin">The AI Lyrics plugin: the first enabled one that makes lyrics.</param>
/// <param name="Plan">What making lyrics would do; null until the plugin answered or while Pro is off.</param>
/// <param name="Jobs">Waiting and running jobs and the newest finished ones, oldest first.</param>
public sealed record AiLyricsState(
    ulong Version,
    bool Available,
    string? Plugin,
    AiLyricsPlan? Plan,
    AiLyricsNeed Need,
    IReadOnlyList<LyricsJob> Jobs,
    IReadOnlyList<SpeechModel> Models,
    IReadOnlyList<AudioConsent> Consents)
{
    public static AiLyricsState Initial { get; } =
        new(0, false, null, null, new AiLyricsNeed.Unavailable(string.Empty), [], [], []);

    /// <summary>The newest job for the queue entry <paramref name="uid"/> (the song playing), if any.</summary>
    public LyricsJob? JobFor(ulong uid) => Jobs.LastOrDefault(j => j.Uid == uid);
}

// ---- the look -------------------------------------------------------------------------------

/// <summary>The face text uses: the platform's own (Segoe UI Variable, and its alternatives).</summary>
public enum Typeface
{
    System,
    Rounded,
    Serif,
    Mono,
}

/// <summary>Spacing: × 0.8, 1.0 or 1.2.</summary>
public enum Density
{
    Compact,
    Standard,
    Roomy,
}

public enum LyricsWeight
{
    Regular,
    Medium,
    Semibold,
    Bold,
    Heavy,
}

/// <summary>The colour of the sung part of lyrics.</summary>
public abstract record LyricsHighlight
{
    private LyricsHighlight() { }

    public sealed record Artwork : LyricsHighlight;

    public sealed record Accent : LyricsHighlight;

    /// <summary>0xRRGGBB.</summary>
    public sealed record Custom(uint Rgb) : LyricsHighlight;
}

/// <summary>A place of the navigation pane (Settings is never listed and always shown).</summary>
public enum Place
{
    Home,
    Albums,
    Artists,
    Songs,
    Playlists,
    Favourites,
    Search,
    Sources,
}

/// <summary>A section of Home.</summary>
public enum HomeSection
{
    Summary,
    RecentlyAdded,
    RecentlyPlayed,
    MostPlayed,
    Favourites,
}

public enum NowPlayingLayout
{
    Stage,
    Artwork,
    Lyrics,
}

public enum MiniPlayerStyle
{
    Bar,
    Compact,
    Floating,
}

/// <summary>
/// The <c>Look</c> slice: every value resolved by the core (ADR-0020 §2). With
/// <see cref="Customized"/> false every value but <see cref="Vinyl"/>, <see cref="MiniWindow"/> and
/// <see cref="Shortcuts"/> is the Luminous default.
/// Lyrics have no glow (ADR-0038 §1).
/// </summary>
/// <param name="CornerScale">Radii ×, 0–2.</param>
/// <param name="Glass">Glass alpha and blur ×, 0–1 (Reduce Transparency and the Transparency setting still win).</param>
/// <param name="Aurora">The aurora field's strength, 0–1.</param>
/// <param name="TextScale">Every type size ×, 0.85–1.30.</param>
/// <param name="Sidebar">The places shown, in order.</param>
/// <param name="Home">Home's sections, in order.</param>
/// <param name="Plugin">The appearance plugin that made it.</param>
/// <param name="FontFamily">The interface font (ADR-0039): a family Customize's Typeface names, or null for <see cref="Typeface"/>.</param>
/// <param name="GlassStyle">The glass style to draw: the setting while Pro is active, else Standard (ADR-0039).</param>
/// <param name="GlassRecipe">How that style draws the grades; null reads as <see cref="GlassRecipe.Standard"/>.</param>
/// <param name="Backdrop">The Now Playing backdrop the core resolves: the setting, with Fluid read as Artwork while Pro is off.</param>
/// <param name="Fluid">While <paramref name="Backdrop"/> is Fluid: how its glows move.</param>
/// <param name="Vinyl">Now Playing's artwork as a turning record (ADR-0038 §4): the Vinyl setting
/// while Pro is active, with or without an appearance plugin.</param>
/// <param name="MiniWindow">The mini player's window (ADR-0049): the settings' layout, shape and size with
/// this look's corners and text size; null reads as <see cref="Core.MiniWindow.Default"/>.</param>
/// <param name="Shortcuts">The app's shortcut keys (ADR-0052): every command in the order to list them, with
/// the keys it has now. Customize's Shortcut Keys change them while Pro is active.</param>
/// <param name="LyricsTypeface">The lyrics' face (ADR-0059): the one the person chose for them, else the interface's.</param>
/// <param name="LyricsFontFamily">A family on this PC for the lyrics, before <paramref name="LyricsTypeface"/>; null for none.</param>
public sealed record LookState(
    ulong Version,
    float CornerScale,
    float Glass,
    float Aurora,
    Typeface Typeface,
    float TextScale,
    Density Density,
    LyricsWeight LyricsWeight,
    LyricsHighlight LyricsHighlight,
    IReadOnlyList<Place> Sidebar,
    IReadOnlyList<HomeSection> Home,
    NowPlayingLayout NowPlaying,
    MiniPlayerStyle MiniPlayer,
    bool Customized,
    string? Plugin,
    string? FontFamily = null,
    GlassStyle GlassStyle = GlassStyle.Standard,
    GlassRecipe? GlassRecipe = null,
    NowPlayingBackground Backdrop = NowPlayingBackground.Artwork,
    FluidSpec? Fluid = null,
    bool Vinyl = false,
    MiniWindow? MiniWindow = null,
    IReadOnlyList<Shortcut>? Shortcuts = null,
    Typeface LyricsTypeface = Typeface.System,
    string? LyricsFontFamily = null)
{
    /// <summary>The token field.aurora-strength, the default aurora.</summary>
    public const float DefaultAurora = 0.75f;

    /// <summary>The Luminous defaults (the core's LookSnapshot::defaults).</summary>
    public static LookState Default { get; } = new(
        0,
        CornerScale: 1f,
        Glass: 1f,
        Aurora: DefaultAurora,
        Typeface.System,
        TextScale: 1f,
        Density.Standard,
        LyricsWeight.Bold,
        new LyricsHighlight.Artwork(),
        [Place.Home, Place.Albums, Place.Artists, Place.Songs, Place.Playlists, Place.Favourites, Place.Search, Place.Sources],
        [HomeSection.Summary, HomeSection.RecentlyAdded, HomeSection.RecentlyPlayed, HomeSection.MostPlayed],
        NowPlayingLayout.Stage,
        MiniPlayerStyle.Bar,
        Customized: false,
        Plugin: null,
        GlassRecipe: GlassRecipe.Standard,
        MiniWindow: Core.MiniWindow.Default);

    /// <summary>Radii are this many times theirs, 0 to 2; once unless the look is customized.</summary>
    public double Corners => Customized && float.IsFinite(CornerScale) ? Math.Clamp(CornerScale, 0f, 2f) : 1;

    /// <summary>Type is this many times its size, 0.85 to 1.30; once unless the look is customized.</summary>
    public double TextSize => Customized && float.IsFinite(TextScale) ? Math.Round(Math.Clamp(TextScale, 0.85f, 1.3f), 3) : 1;

    /// <summary>Spacing is this many times its size, by <see cref="Density"/>; once unless the look is customized.</summary>
    public double Spacing => !Customized ? 1 : Density switch
    {
        Density.Compact => 0.8,
        Density.Roomy => 1.2,
        _ => 1.0,
    };

    /// <summary>The glass style's recipe: Standard's when the core sent none.</summary>
    public GlassRecipe Recipe => GlassRecipe ?? GlassRecipe.Standard;
}

/// <summary>
/// How a glass style draws Misty's grades (ADR-0039; the core's jf_palette::glass_recipe).
/// </summary>
/// <param name="Alpha">Each grade's tint alpha × this (at most opaque), before the Transparency setting.</param>
/// <param name="Blur">Each grade's blur ×. In-app acrylic has the system's own blur, so Windows keeps it.</param>
/// <param name="Saturation">The saturation behind the glass (Misty's is 1.75); acrylic keeps its own.</param>
/// <param name="Tint">The theme colour (glass-styles.smoke, .milk, .deep) that tints every grade, or null for each grade's own.</param>
/// <param name="Thickness">For materials that come in thicknesses (macOS): steps thicker (+) or thinner (−).</param>
public sealed record GlassRecipe(float Alpha, float Blur, float Saturation, string? Tint, int Thickness)
{
    /// <summary>Misty's grades as they are.</summary>
    public static GlassRecipe Standard { get; } = new(1f, 1f, 1.75f, null, 0);
}

/// <summary>
/// One glow of the Fluid backdrop (ADR-0039): a radial gradient of colour <paramref name="Color"/>
/// (0 is the base) resting at <paramref name="X"/>, <paramref name="Y"/> (shares of the width and
/// height) with <paramref name="Radius"/> (a share of the longer side). At t ms its centre moves by
/// TravelX·cos(2π·t/PeriodMs + PhaseX) across and TravelY·sin(4π·t/PeriodMs + PhaseY) down (shares
/// of the longer side), and it scales by 1 + Pulse·sin(2π·t/PeriodMs + PhaseY).
/// </summary>
public sealed record FluidGlow(
    int Color,
    float X,
    float Y,
    float Radius,
    uint PeriodMs,
    float TravelX,
    float TravelY,
    float Pulse,
    float PhaseX,
    float PhaseY);

/// <summary>How the Fluid backdrop moves: fill with colour 0, then draw each glow in order.</summary>
public sealed record FluidSpec(FluidMotion Motion, IReadOnlyList<FluidGlow> Glows);

// ---- Jellyfesh Pro and updates --------------------------------------------------------------

/// <summary>A store that sells Jellyfesh Pro.</summary>
public enum ProStore
{
    AppStore,
    MicrosoftStore,
    GooglePlay,
}

/// <summary>Where Pro comes from.</summary>
public abstract record ProSource
{
    private ProSource() { }

    public sealed record None : ProSource;

    /// <summary>A Pro Preview build: "Pro features are free in this preview build."</summary>
    public sealed record Preview : ProSource;

    /// <summary>"Jellyfesh Pro · Purchased".</summary>
    public sealed record Purchased(ProStore Store) : ProSource;

    /// <summary>A code whose last group is Suffix; ProState.Code has its status (ADR-0032).</summary>
    public sealed record Code(string Suffix) : ProSource;

    /// <summary>The account this PC is signed in to; ProState.Account has its status (ADR-0057).</summary>
    public sealed record Account(string Name) : ProSource;
}

/// <summary>What the code's checks said (ADR-0032 §5).</summary>
public enum CodeState
{
    /// <summary>"Pro is on · code …-{suffix} · checked today" (or "checked {date}").</summary>
    On,

    /// <summary>"Checking your code…".</summary>
    Checking,

    /// <summary>"Couldn't check your code; Pro stays on until {date}." (UntilMs).</summary>
    Unchecked,

    /// <summary>Pro is paused, saying why (Problem).</summary>
    Paused,

    /// <summary>"This code was removed, so Pro is off."</summary>
    Removed,

    /// <summary>"This code expired on {date}, so Pro is off." (ExpiresMs, ADR-0043 §4).</summary>
    Expired,

    /// <summary>"This device was signed out of this code, so Pro is off." (ADR-0043 §3).</summary>
    SignedOut,
}

/// <summary>Why a check of the code could not answer.</summary>
public enum CodeProblem
{
    Offline,
    Unavailable,
    Invalid,
}

/// <summary>Why Enter Code refused a code (the app words it).</summary>
public enum CodeError
{
    Malformed,
    NotListed,
    Offline,
    Unavailable,
    Invalid,

    /// <summary>The code is signed in on as many devices as it allows (ProState.DevicesInUse, ADR-0043).</summary>
    Limit,

    /// <summary>The code's expiry has passed.</summary>
    Expired,

    /// <summary>This PC is signed in to an account whose Pro works, and the code belongs to another
    /// account (ADR-0057).</summary>
    Taken,
}

/// <summary>The code kept on this device and what its checks said.</summary>
/// <param name="Suffix">The code's last group: "code …-ABCDE".</param>
/// <param name="CheckedAtMs">The last successful check, ms since the epoch.</param>
/// <param name="UntilMs">While Unchecked: when Pro pauses.</param>
/// <param name="Problem">While Unchecked or Paused: why.</param>
/// <param name="CheckAtLaunch">The controller's switch: codes are checked at every launch.</param>
/// <param name="ExpiresMs">When the code stops working, if it has an expiry (ADR-0043 §4).</param>
/// <param name="SignedIn">This device is signed in with the Pro server (ADR-0043).</param>
public sealed record ProCodeStatus(
    string Suffix,
    CodeState State,
    long CheckedAtMs,
    long? UntilMs,
    CodeProblem? Problem,
    bool CheckAtLaunch,
    long? ExpiresMs = null,
    bool SignedIn = false);

/// <summary>The offer to sign this PC in with the Jellyfesh Pro server (ADR-0054): there is one, and
/// this PC isn't signed in with it. Nothing is sent to it before CoreCommand.SignInDevice.</summary>
/// <param name="UntilMs">When Pro pauses unless this PC signs in, ms since the epoch.</param>
/// <param name="Needed">Pro is paused until this PC signs in.</param>
/// <param name="Prompt">The person hasn't seen the offer: show it now, by itself (Not Now is
/// CoreCommand.PutOffSignIn).</param>
/// <param name="SigningIn">The sign-in is running: Sign In This Device reads "Signing In…".</param>
/// <param name="Error">Why the last try didn't sign this PC in, worded as Enter Code's.</param>
/// <param name="DevicesInUse">With Error Limit: how many devices the code is signed in on.</param>
/// <param name="CodeNeeded">The code isn't in the keystore any more: open Enter Code, which signs this
/// PC in.</param>
public sealed record ProSignIn(
    long UntilMs,
    bool Needed,
    bool Prompt,
    bool SigningIn,
    CodeError? Error,
    uint? DevicesInUse,
    bool CodeNeeded);

/// <summary>The account this PC is signed in to (ADR-0057; docs/accounts.md), and what its checks
/// said.</summary>
/// <param name="CheckedAtMs">When the server last answered for it, ms since the epoch.</param>
/// <param name="UntilMs">While Unchecked: when Pro pauses.</param>
/// <param name="Problem">Why the last check failed, until one succeeds; null while On or SignedOut.</param>
/// <param name="ExpiresMs">When the account's Pro ends; while Expired, when it ended. Null: it has no end.</param>
/// <param name="Devices">How many devices are signed in, this one among them.</param>
/// <param name="Limit">How many may be; null: any number.</param>
/// <param name="FromCode">Its Pro comes from a code that is joined to it.</param>
/// <param name="TemporaryPassword">The seller made its password: ask the person to choose their own.</param>
public sealed record ProAccount(
    string Name,
    AccountState State,
    long CheckedAtMs,
    long? UntilMs,
    CodeProblem? Problem,
    long? ExpiresMs,
    uint Devices,
    uint? Limit,
    bool FromCode,
    bool TemporaryPassword);

/// <summary>How the account this PC is signed in to stands.</summary>
public enum AccountState
{
    /// <summary>Signed in, and its Pro works.</summary>
    On,

    /// <summary>Signed in, and the account has no Pro.</summary>
    NoPro,

    /// <summary>A check is running and the account is not On.</summary>
    Checking,

    /// <summary>The last check failed; Pro stays on until UntilMs.</summary>
    Unchecked,

    /// <summary>Checks have failed for 14 days: Pro is paused, saying why (Problem).</summary>
    Paused,

    /// <summary>The account's Pro ended (ExpiresMs).</summary>
    Expired,

    /// <summary>This PC was signed out of the account, which may be gone: the person signs in
    /// again.</summary>
    SignedOut,
}

/// <summary>A device that is signed in to the account, or with its code.</summary>
/// <param name="Id">For CoreCommand.SignOutAccountDevices and CoreCommand.SignInAccount; never shown.</param>
/// <param name="Platform">macos, windows, linux, android or web.</param>
/// <param name="Os">"macOS 15.2"; may be empty.</param>
/// <param name="Model">"Mac14,2", "Chrome 131"; may be empty.</param>
/// <param name="App">The Jellyfesh version it has; may be empty.</param>
/// <param name="FirstMs">When it first signed in, ms since the epoch.</param>
/// <param name="LastMs">When it was last used.</param>
/// <param name="ThisDevice">It is this PC.</param>
public sealed record AccountDevice(
    string Id,
    string Platform,
    string Os,
    string Model,
    string App,
    long FirstMs,
    long LastMs,
    bool ThisDevice);

/// <summary>What is being done with accounts.</summary>
public enum AccountTask
{
    LookingUp,
    SigningIn,
    Making,
    ChangingPassword,
    LoadingDevices,

    /// <summary>Other devices are being signed out.</summary>
    SigningOut,
    Deleting,
}

/// <summary>Why it wasn't done (the app words it).</summary>
public enum AccountError
{
    /// <summary>This can't be a name: 3 to 64 letters, digits and . _ - @ +, without spaces.</summary>
    Name,

    /// <summary>This can't be a password: it has fewer than 8 characters (or more than 128).</summary>
    Password,

    /// <summary>The name or the password is wrong: never which.</summary>
    Wrong,

    /// <summary>Another account has the name.</summary>
    Taken,

    /// <summary>Only the seller makes accounts.</summary>
    Closed,

    /// <summary>An account is made only with a code.</summary>
    CodeNeeded,

    /// <summary>The code can't be used for an account.</summary>
    CodeInvalid,

    /// <summary>The code belongs to another account.</summary>
    CodeTaken,

    /// <summary>The account is signed in on as many devices as it allows (ProState.AccountDevices).</summary>
    Limit,

    /// <summary>The seller blocked the account.</summary>
    Blocked,

    /// <summary>Too many tries (ProState.AccountWaitMs).</summary>
    TooManyTries,

    /// <summary>The server takes no more accounts now.</summary>
    Full,

    /// <summary>No Jellyfesh Pro server is known that has accounts: a code still works.</summary>
    NoServer,

    /// <summary>The server could not be reached.</summary>
    Offline,

    /// <summary>The server gave no answer.</summary>
    Unavailable,

    /// <summary>The answer did not verify: an update may help.</summary>
    Invalid,
}

/// <summary>Who makes accounts, as the seller chose.</summary>
public enum SignUp
{
    /// <summary>Anyone: Make an Account, with a code or without.</summary>
    Open,

    /// <summary>Whoever has a code: Make an Account asks for one, unless one is kept on this PC.</summary>
    WithCode,

    /// <summary>Only the seller: no Make an Account.</summary>
    Closed,
}

/// <summary>The <c>Pro</c> slice.</summary>
/// <param name="Preview">A Pro Preview build.</param>
/// <param name="Stores">Where this build can sell Pro: Buy and Restore Purchases only for these.</param>
/// <param name="Codes">Offer Enter Code… (false in App Store and Google Play builds).</param>
/// <param name="Code">The code kept on this device, if one was entered.</param>
/// <param name="Entering">Enter Code is reading the list: Activate reads "Checking…".</param>
/// <param name="CodeError">Why the last code entered was refused.</param>
/// <param name="DevicesInUse">With CodeError Limit: how many devices the code is signed in on.</param>
/// <param name="SignsIn">Entering a code signs this PC in with the Jellyfesh Pro server: Settings says what is sent.</param>
/// <param name="SignIn">The offer to sign this PC in with it (ADR-0054), while there is one.</param>
/// <param name="Accounts">This build can sign in to accounts (ADR-0057): Sign In… comes before Enter Code….</param>
/// <param name="Account">The account this PC is signed in to, or was until the server said otherwise. A
/// code may be kept beside it: Source says which one gives Pro.</param>
/// <param name="AccountTask">What is being done with accounts now.</param>
/// <param name="AccountError">Why the last thing done with accounts failed, until the next try or
/// CoreCommand.ForgetAccountError.</param>
/// <param name="AccountWaitMs">With AccountError TooManyTries: how long to wait, in ms.</param>
/// <param name="AccountDevices">The devices the account is signed in on, the last used first: after
/// CoreCommand.LoadAccountDevices, and with AccountError Limit, when one of them has to go for this PC.</param>
/// <param name="SignUp">Who makes accounts, once the server said it (CoreCommand.LookForAccounts).</param>
public sealed record ProState(
    ulong Version,
    bool Active,
    ProSource Source,
    bool Preview,
    IReadOnlyList<ProStore> Stores,
    bool Codes,
    ProCodeStatus? Code,
    bool Entering,
    CodeError? CodeError,
    uint? DevicesInUse = null,
    bool SignsIn = false,
    ProSignIn? SignIn = null,
    bool Accounts = false,
    ProAccount? Account = null,
    AccountTask? AccountTask = null,
    AccountError? AccountError = null,
    long? AccountWaitMs = null,
    IReadOnlyList<AccountDevice>? AccountDevices = null,
    SignUp? SignUp = null)
{
    public static ProState Initial { get; } = new(0, false, new ProSource.None(), false, [], true, null, false, null);
}

/// <summary>What a store says about Jellyfesh Pro, as the app's store glue verified it.</summary>
/// <param name="Product">The store's product id (org.jellyfesh.pro).</param>
/// <param name="Active">Whether the person owns it now (false after a refund).</param>
/// <param name="Transaction">The store's order id, if it gives one.</param>
public sealed record StoreEntitlement(ProStore Store, string Product, bool Active, string? Transaction);

/// <summary>A newer release and its page.</summary>
public sealed record UpdateInfo(string Version, string Url);

/// <summary>The <c>Update</c> slice (direct downloads).</summary>
/// <param name="Supported">Show Check for Updates and its setting.</param>
/// <param name="Auto">Checks run by themselves (supported and the setting on).</param>
public sealed record UpdateState(
    ulong Version,
    bool Supported,
    bool Checking,
    UpdateInfo? Available,
    long? LastCheckedMs,
    bool Auto,
    string? Error)
{
    public static UpdateState Initial { get; } = new(0, false, false, null, null, false, null);
}

/// <summary>
/// How the Windows app applies the Look slice (ADR-0020 §2): the navigation pane's places and
/// Home's sections in the slice's order, the platform's own faces, the aurora's strength.
/// </summary>
public static class LookRules
{
    /// <summary>
    /// The navigation pane's tags for the slice's places, in its order (Settings is always shown
    /// apart). Downloads (ADR-0025), which the look does not place, follows the last of the
    /// library's places, as in the other apps; For You (v0.0.10, docs/ui.md "Navigation") follows
    /// Home, or leads without it.
    /// </summary>
    public static IReadOnlyList<string> SidebarTags(LookState look)
    {
        var tags = look.Sidebar.Select(p => p switch
        {
            Place.Home => "home",
            Place.Albums => "albums",
            Place.Artists => "artists",
            Place.Songs => "songs",
            Place.Playlists => "playlists",
            Place.Favourites => "favorites",
            Place.Search => "search",
            _ => "sources",
        }).Distinct().ToList();
        var lastLibrary = tags.FindLastIndex(IsLibraryTag);
        tags.Insert(lastLibrary >= 0 ? lastLibrary + 1 : tags.Count, "downloads");
        tags.Insert(tags.IndexOf("home") + 1, "foryou");
        return tags;
    }

    /// <summary>A place of the library (above the pane's separator), as opposed to Search and Sources.</summary>
    public static bool IsLibraryTag(string tag) => tag is not ("search" or "sources");

    /// <summary>
    /// The tab a place belongs to in the phone layout (docs/ui.md, "Navigation"): Home, Search,
    /// Sources and Settings are tabs of their own; For You is a section of Home; the library's places
    /// share the Library tab.
    /// </summary>
    public static string PhoneTab(string tag) => tag switch
    {
        "foryou" => "home",
        "home" or "search" or "sources" or "settings" => tag,
        _ => "library",
    };

    /// <summary>The phone layout's tabs: the slice's places in its order, the library's places as one Library tab, then Settings.</summary>
    public static IReadOnlyList<string> PhoneTabs(LookState look) =>
        SidebarTags(look).Select(PhoneTab).Distinct().Append("settings").ToArray();

    /// <summary>What the Library tab switches between: the slice's library places in its order (Home is a tab of its own).</summary>
    public static IReadOnlyList<string> LibraryTags(LookState look) =>
        SidebarTags(look).Where(t => PhoneTab(t) == "library").ToArray();

    /// <summary>
    /// The face for a typeface: Segoe UI Variable, then Cascadia Mono for mono and Georgia for serif
    /// (ADR-0020 §2; no bundled fonts). Windows has no rounded face: Rounded keeps the system's.
    /// </summary>
    public static string FontFamily(Typeface typeface) => typeface switch
    {
        Typeface.Serif => "Georgia",
        Typeface.Mono => "Cascadia Mono, Consolas",
        _ => "Segoe UI Variable Text, Segoe UI",
    };

    /// <summary>
    /// The interface font for the look (ADR-0039): the family Customize's Typeface names, then the
    /// typeface's own faces, so XAML falls back to them where the family is missing (and for
    /// characters it lacks).
    /// </summary>
    public static string FontFamily(LookState look) => FontFamily(look.FontFamily, look.Typeface);

    /// <summary>The lyrics' font (ADR-0059): the one chosen for them, which the core makes the interface's when none is.</summary>
    public static string LyricsFontFamily(LookState look) => FontFamily(look.LyricsFontFamily, look.LyricsTypeface);

    private static string FontFamily(string? chosen, Typeface typeface) =>
        global::Jellyfesh.Appearance.FontChoices.ForXaml(chosen) is { Length: > 0 } family
            ? $"{family}, {FontFamily(typeface)}"
            : FontFamily(typeface);

    /// <summary>The aurora field's opacity: its glows are drawn at the default strength, scaled down (never up) to the slice's.</summary>
    public static double AuroraOpacity(LookState look) => Math.Clamp(look.Aurora / LookState.DefaultAurora, 0, 1);

    /// <summary>
    /// The Transparency the glass is drawn with: the setting's times the look's glass, so a look
    /// without glass is solid and the setting (and Reduce Transparency, which makes glass solid)
    /// still wins (ADR-0020 §2).
    /// </summary>
    public static float GlassTransparency(LookState look, float setting) =>
        Unit(setting, 0) * Unit(look.Glass, 1);

    /// <summary>The lyric lines' weight (OpenType): Regular 400, Medium 500, Semibold 600, Bold 700 (v0.0.6), Heavy 800.</summary>
    public static ushort LyricsFontWeight(LookState look) => look.LyricsWeight switch
    {
        LyricsWeight.Regular => 400,
        LyricsWeight.Medium => 500,
        LyricsWeight.Semibold => 600,
        LyricsWeight.Heavy => 800,
        _ => 700,
    };

    /// <summary>
    /// The colour the current line lights up in: the theme's ink-90 for Artwork (v0.0.6, tinted by
    /// the artwork's hue), its accent text for Accent, or the plugin's 0xRRGGBB.
    /// </summary>
    public static (HighlightInk Ink, uint Rgb) Highlight(LookState look) => look.LyricsHighlight switch
    {
        LyricsHighlight.Accent => (HighlightInk.Accent, 0u),
        LyricsHighlight.Custom c => (HighlightInk.Custom, c.Rgb & 0xFFFFFF),
        _ => (HighlightInk.Ink, 0u),
    };

    /// <summary>Now Playing's vinyl record (ADR-0038 §4): the core sets it only while Pro is active.</summary>
    public static bool Vinyl(LookState look) => look.Vinyl;

    /// <summary>
    /// How Now Playing is arranged on a wide window for the look's layout and the pane chosen:
    /// Stage (v0.0.6); Artwork puts the cover and the line being sung in place of the Lyrics pane
    /// (the other panes keep the stage); Lyrics lays any pane across the window under a small cover.
    /// Narrow windows keep one view at a time whatever the layout.
    /// </summary>
    public static NowPlayingArrangement Arrangement(NowPlayingLayout layout, bool lyricsPane) => layout switch
    {
        NowPlayingLayout.Artwork when lyricsPane => NowPlayingArrangement.Cover,
        NowPlayingLayout.Lyrics => NowPlayingArrangement.WidePane,
        _ => NowPlayingArrangement.Stage,
    };

    /// <summary>
    /// The full player bar shows only for the Bar style on a wide window (v0.0.6); otherwise the
    /// capsule does: as a compact bar across the window (Compact: cover, title, play) or floating.
    /// </summary>
    public static bool ShowsPlayerBar(MiniPlayerStyle style, bool wide) => wide && style == MiniPlayerStyle.Bar;

    /// <summary>The capsule stretched into a compact bar across the window.</summary>
    public static bool StretchesCapsule(MiniPlayerStyle style) => style == MiniPlayerStyle.Compact;

    private static float Unit(float value, float otherwise) => float.IsNaN(value) ? otherwise : Math.Clamp(value, 0f, 1f);
}

/// <summary>How Now Playing's player and pane share a wide window.</summary>
public enum NowPlayingArrangement
{
    /// <summary>The player beside the pane (v0.0.6).</summary>
    Stage,

    /// <summary>A large cover with the line being sung below it, no pane.</summary>
    Cover,

    /// <summary>The pane across the window, under a row with a small cover and the titles.</summary>
    WidePane,
}

/// <summary>Where the current lyric line's colour comes from.</summary>
public enum HighlightInk
{
    /// <summary>The theme's ink-90 (the Luminous default).</summary>
    Ink,

    /// <summary>The theme's accent text colour.</summary>
    Accent,

    /// <summary>A colour the appearance plugin chose.</summary>
    Custom,
}
