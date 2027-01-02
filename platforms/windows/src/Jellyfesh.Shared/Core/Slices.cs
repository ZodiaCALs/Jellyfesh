namespace Jellyfesh.Core;

/// <summary>The <c>Playback</c> slice.</summary>
public sealed record PlaybackState(
    ulong Version,
    PlaybackStatus Status,
    PlaybackAnchor Anchor,
    float Volume,
    EqSettings Eq,
    ReplayGainMode ReplayGainMode,
    float PreampDb)
{
    public static PlaybackState Initial { get; } =
        new(0, PlaybackStatus.Stopped, default, 1f, EqSettings.None, ReplayGainMode.Off, 0f);
}

/// <summary>The <c>Queue</c> slice: the current entry and the next entries (at most 50).</summary>
public sealed record QueueState(
    ulong Version,
    uint Length,
    uint? Position,
    QueueItem? Current,
    bool Shuffle,
    RepeatMode Repeat,
    IReadOnlyList<QueueItem> UpNext)
{
    public static QueueState Initial { get; } = new(0, 0, null, null, false, RepeatMode.Off, []);
}

/// <summary>What is playing, with display metadata.</summary>
/// <param name="Link">Opens the song in its service (Open in {Service}), for songs from a source
/// that declares links.</param>
/// <param name="Quality">What plays as decoded, with the core's quality label; null until the
/// engine opened the track.</param>
public sealed record NowPlayingInfo(
    ulong Uid,
    TrackRef Track,
    string? Path,
    string Title,
    string? Artist,
    string? Album,
    ulong? DurationMs,
    ArtworkRef? Artwork,
    TrackFormat? Format,
    string? Link = null,
    AudioFormat? Quality = null,
    IReadOnlyList<StreamingQuality>? Qualities = null,
    QualityNote? QualityNote = null,
    StreamingQuality? QualityLevel = null,
    IReadOnlyList<ArtistLink>? Artists = null,
    ItemRef? AlbumPage = null);

/// <summary>
/// A piece of Now Playing's artist line (ADR-0038 §3): an artist's name and the page it opens
/// (<see cref="ItemRef.Artist"/>, or <see cref="ItemRef.Source"/> with an artist), or plain text
/// (<paramref name="Page"/> null). Joined, the pieces' texts are the artist line.
/// </summary>
public sealed record ArtistLink(string Text, ItemRef? Page);

public enum LyricTiming
{
    Unsynced,
    Line,
    Word,
}

public enum TextDirection
{
    Ltr,
    Rtl,
    Auto,
}

public sealed record LyricWord(uint StartMs, uint EndMs, string Text, bool JoinsNext);

public sealed record LyricLine(
    uint Id,
    uint? StartMs,
    uint? EndMs,
    string? Agent,
    string Text,
    IReadOnlyList<LyricWord> Words,
    IReadOnlyList<LyricWord> Background,
    TextDirection Direction);

public enum AuxKind
{
    Translation,
    Romanization,
}

public sealed record AuxLine(string Text, IReadOnlyList<LyricWord> Words);

/// <summary>A translation or romanization track, keyed by <see cref="LyricLine.Id"/>.</summary>
public sealed record AuxTrack(AuxKind Kind, string? Language, IReadOnlyDictionary<uint, AuxLine> Lines);

public sealed record LyricDocument(
    string? Language,
    LyricTiming Timing,
    int OffsetMs,
    IReadOnlyList<LyricLine> Lines,
    IReadOnlyList<AuxTrack> Tracks,
    string Format,
    string? Origin)
{
    public bool IsSynced => Timing != LyricTiming.Unsynced;

    public AuxTrack? Track(AuxKind kind) => Tracks.FirstOrDefault(t => t.Kind == kind);
}

/// <summary>What a line of synced lyrics is to the views (jf-lyrics <c>LineKind</c>): one with
/// words, an instrumental the lyrics mark (shown as dots), or only the end of the line before it
/// (not shown).</summary>
public enum LyricLineKind
{
    Words,
    Dots,
    End,
}

/// <summary>
/// The flat arrays the lyrics cursor searches (jf-lyrics <c>LyricTimeline</c>); empty when unsynced.
/// </summary>
public sealed record LyricTimelineData(
    uint[] LineStarts,
    uint[] LineEnds,
    uint[] SegmentStarts,
    uint[] SegmentLines,
    uint[] WordOffsets,
    uint[] WordStarts,
    uint[] WordEnds)
{
    /// <summary>What each line is to the views, by its index.</summary>
    public LyricLineKind[] LineKinds { get; init; } = [];

    /// <summary>Where the lyrics stay, in the pauses too: from each start, the line and whether it
    /// is the current one (false once it has dimmed in a long pause).</summary>
    public uint[] PlaceStarts { get; init; } = [];

    public uint[] PlaceLines { get; init; } = [];

    public bool[] PlaceCurrent { get; init; } = [];

    /// <summary>The words that are held on a long note, by the same index as <see cref="WordStarts"/> (ADR-0059); none when the core did not say.</summary>
    public bool[] WordHeld { get; init; } = [];

    public static LyricTimelineData Empty { get; } = new([], [], [], [], [], [], []);

    /// <summary>Which words of a line are held, in their order; none when the core did not say.</summary>
    public ReadOnlySpan<bool> HeldIn(int line)
    {
        if (line < 0 || line + 1 >= WordOffsets.Length)
        {
            return [];
        }

        var (first, last) = ((int)WordOffsets[line], (int)WordOffsets[line + 1]);
        return first < last && last <= WordHeld.Length ? WordHeld.AsSpan(first, last - first) : [];
    }
}

public abstract record LyricsOrigin
{
    private LyricsOrigin() { }

    public sealed record Sidecar(string Path) : LyricsOrigin;

    public sealed record Embedded : LyricsOrigin;

    /// <summary>The plugin with this id (its credit is in <see cref="LyricDocument.Origin"/>).</summary>
    public sealed record Plugin(string Id) : LyricsOrigin;

    /// <summary>Made by AI Lyrics: "Made by AI Lyrics · {Engine}".</summary>
    public sealed record Made(string PluginId, string Engine) : LyricsOrigin;
}

/// <summary>The <c>Lyrics</c> slice for the track with <see cref="Uid"/>.</summary>
/// <param name="Estimated">The words' times are worked out from the lines' (Estimate the Words, ADR-0059): Info goes on saying "Line by line".</param>
public sealed record LyricsState(ulong Uid, LyricDocument? Doc, LyricTimelineData? Timeline, LyricsOrigin? Source, bool Estimated = false);

public enum Appearance
{
    Light,
    Dark,
}

/// <summary>Every theme colour as sRGB with alpha, keyed by token name (<c>ink.ink-90</c>).</summary>
public sealed record ThemePalette(float Hue, Appearance Appearance, IReadOnlyDictionary<string, Rgba> Colors)
{
    public Rgba? this[string name] => Colors.TryGetValue(name, out var c) ? c : null;
}

/// <summary>An 8-bit sRGB colour with alpha.</summary>
public readonly record struct Rgba(byte R, byte G, byte B, byte A)
{
    /// <summary>From 0xRRGGBBAA, the packing assumed for the bindings' <c>ThemeColor.Rgba</c>.</summary>
    public static Rgba FromPacked(uint rrggbbaa) =>
        new((byte)(rrggbbaa >> 24), (byte)(rrggbbaa >> 16), (byte)(rrggbbaa >> 8), (byte)rrggbbaa);

    public uint Packed => ((uint)R << 24) | ((uint)G << 16) | ((uint)B << 8) | A;

    public override string ToString() => $"#{R:x2}{G:x2}{B:x2}{A:x2}";

    /// <summary>Linear interpolation per channel, for colour crossfades.</summary>
    public static Rgba Lerp(Rgba a, Rgba b, double t)
    {
        t = Math.Clamp(t, 0, 1);
        static byte Mix(byte x, byte y, double t) => (byte)Math.Round(x + ((y - x) * t));
        return new Rgba(Mix(a.R, b.R, t), Mix(a.G, b.G, t), Mix(a.B, b.B, t), Mix(a.A, b.A, t));
    }
}

/// <summary>
/// The <c>Theme</c> slice: Misty colours at the artwork hue and baked backdrops, with the Blurred
/// Cover baked beside them for each appearance (v0.0.10; null without a cover), and the Fluid
/// backdrop's four colours, the base first (v0.1.1, ADR-0039; empty from an older core).
/// </summary>
public sealed record ThemeState(
    ulong? Uid,
    float Hue,
    bool FromArtwork,
    ThemePalette Light,
    ThemePalette Dark,
    string? BackdropLight,
    string? BackdropDark,
    string? BlurredCoverLight = null,
    string? BlurredCoverDark = null,
    IReadOnlyList<Rgba>? FluidLight = null,
    IReadOnlyList<Rgba>? FluidDark = null)
{
    /// <summary>The Fluid backdrop's colours for <paramref name="appearance"/> (empty from an older core).</summary>
    public IReadOnlyList<Rgba> FluidFor(Appearance appearance) => (appearance == Appearance.Dark ? FluidDark : FluidLight) ?? [];

    public ThemePalette For(Appearance appearance) => appearance == Appearance.Dark ? Dark : Light;

    public string? BackdropFor(Appearance appearance) => appearance == Appearance.Dark ? BackdropDark : BackdropLight;

    public string? BlurredCoverFor(Appearance appearance) => appearance == Appearance.Dark ? BlurredCoverDark : BlurredCoverLight;
}

/// <summary>The <c>Devices</c> slice; <see cref="Selected"/> null follows the system default.</summary>
public sealed record DevicesState(ulong Version, IReadOnlyList<DeviceInfo> Devices, string? Selected)
{
    public static DevicesState Initial { get; } = new(0, [], null);
}

/// <summary>The <c>Sources</c> slice: the installed plugins and the services Add a Source offers, in order.</summary>
/// <param name="AllowCommunity">Allow Unofficial Plugins is on: unofficial plugins may run (ADR-0033).</param>
/// <param name="CanInstallPlugins">False in store builds: no Install from File… and no Allow Unofficial Plugins.</param>
/// <param name="CommunityWarning">Turning on Allow Unofficial Plugins shows its one warning first: until the
/// person accepts it once (the core's community_warning, ADR-0033).</param>
public sealed record SourcesState(
    ulong Version,
    IReadOnlyList<PluginInfo> Plugins,
    IReadOnlyList<SourcePreset> Presets,
    bool AllowCommunity,
    bool CanInstallPlugins = true,
    string? CommunityPluginsUrl = null,
    bool CommunityWarning = false)
{
    public static SourcesState Initial { get; } = new(0, [], [], false);

    /// <summary>The installed music sources (Settings › Sources, the Sources page).</summary>
    public IEnumerable<PluginInfo> Sources => Plugins.Where(p => p.Kind == PluginKind.Source);

    /// <summary>The installed extensions (Settings › Extensions).</summary>
    public IEnumerable<PluginInfo> Extensions => Plugins.Where(p => p.Kind == PluginKind.Extension);

    public PluginInfo? Find(string? id) => id is null ? null : Plugins.FirstOrDefault(p => p.Id == id);

    /// <summary>The sources a search of everything asks, as the core decides (PluginSummary.searchable, ADR-0027 §3).</summary>
    public IEnumerable<PluginInfo> Searchable => Plugins.Where(p => p.Searchable);
}

/// <summary>
/// The <c>Remote</c> slice (ADR-0018): the remote session while Jellyfesh controls a service's own
/// player. While <see cref="Source"/> is set, the player shows its track instead of the engine's,
/// and the transport commands control the service (the core routes them).
/// </summary>
/// <param name="SourceName">The source's name: Open in {Service}, and the Lyrics and Queue panes.</param>
/// <param name="Item">The track playing, as the service reports it.</param>
/// <param name="Context">The album or playlist it plays from, when the service says.</param>
/// <param name="Anchor">The time base for progress, like the Playback slice's.</param>
/// <param name="Device">The device playing: Playing on {Device}.</param>
/// <param name="Devices">Every device the service lists, for Devices.</param>
/// <param name="Error">What went wrong last talking to the service; after the session ended, why it ended.</param>
public sealed record RemoteState(
    ulong Version,
    string? Source,
    string? SourceName,
    PlaybackStatus Status,
    SourceItem? Item,
    SourceItem? Context,
    PlaybackAnchor Anchor,
    bool Shuffle,
    RepeatMode Repeat,
    RemoteDevice? Device,
    IReadOnlyList<RemoteDevice> Devices,
    string? Error,
    QualityNote? QualityNote = null,
    IReadOnlyList<ArtistLink>? Artists = null,
    ItemRef? AlbumPage = null)
{
    public static RemoteState Initial { get; } =
        new(0, null, null, PlaybackStatus.Stopped, null, null, default, false, RepeatMode.Off, null, [], null);

    /// <summary>A remote session runs: the player shows it.</summary>
    public bool HasSession => Source is not null;
}

/// <summary>Everything a UI mirrors; each slice carries its own version where the core has one.</summary>
public sealed record CoreSnapshot(
    PlaybackState Playback,
    QueueState Queue,
    NowPlayingInfo? NowPlaying,
    LyricsState? Lyrics,
    ThemeState? Theme,
    ulong LibraryRevision,
    bool Scanning,
    AppSettings Settings,
    DevicesState Devices,
    SourcesState Sources,
    bool Muted,
    RemoteState Remote,
    AiLyricsState AiLyrics,
    LookState Look,
    ProState Pro,
    UpdateState Update,
    SourceLibraryState SourceLibrary,
    DownloadsState Downloads)
{
    public static CoreSnapshot Initial { get; } = new(
        PlaybackState.Initial, QueueState.Initial, null, null, null, 0, false,
        AppSettings.Default, DevicesState.Initial, SourcesState.Initial, false, RemoteState.Initial,
        AiLyricsState.Initial, LookState.Default, ProState.Initial, UpdateState.Initial,
        SourceLibraryState.Initial, DownloadsState.Initial);

    /// <summary>The AiSorting slice (ADR-0030).</summary>
    public AiSortingState AiSorting { get; init; } = AiSortingState.Initial;

    /// <summary>The Radio slice (v0.1.0, ADR-0035).</summary>
    public RadioState Radio { get; init; } = RadioState.Off;

    /// <summary>The Trial slice: looks being tried (ADR-0046).</summary>
    public TrialState Trial { get; init; } = TrialState.None;
}
