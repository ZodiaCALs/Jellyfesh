namespace Jellyfesh.Core;

// AI Sorting (Pro, on the device; ADR-0030; docs/ui.md "AI Sorting"): the AiSorting slice and its
// commands' records.

/// <summary>What Sort… groups a playlist's songs by.</summary>
public enum GroupBy
{
    Language,
    Singer,
    Style,
    Mood,
}

/// <summary>What placed a song in its group (Model: the text model's guess).</summary>
public enum GroupBasis
{
    Tag,
    Source,
    Lyrics,
    Title,
    Model,
    Artist,
    Metadata,
}

/// <summary>A song of a group: its place in the collection, and, in a playlist, its entry.</summary>
public sealed record GroupedSong(uint Position, TrackRef Track, long? Entry, GroupBasis Basis, float Confidence);

/// <summary>A group: its stable key (a language tag, a style, a mood, a singer) and the plugin's name for it, if any.</summary>
public sealed record SongGroup(string Key, string? Name, IReadOnlyList<GroupedSong> Songs);

/// <summary>How the grouping goes.</summary>
public abstract record GroupingState
{
    private GroupingState() { }

    /// <summary><paramref name="Progress"/> from 0 to 1.</summary>
    public sealed record Running(float Progress) : GroupingState;

    public sealed record Done : GroupingState;

    public sealed record Failed(string Message) : GroupingState;

    public sealed record Cancelled : GroupingState;
}

/// <summary>The current grouping; its groups largest first, the special groups last (some may show while it runs).</summary>
public sealed record Grouping(
    ulong Id,
    Collection Collection,
    GroupBy By,
    GroupingState State,
    bool CanSortPlaylist,
    bool CanMakePlaylists,
    IReadOnlyList<SongGroup> Groups);

/// <summary>What grouping by one facet needs first.</summary>
public abstract record AiSortingNeed
{
    private AiSortingNeed() { }

    public sealed record Nothing : AiSortingNeed;

    public sealed record Pro : AiSortingNeed;

    /// <summary>The text model, downloaded first (DownloadTextModel).</summary>
    public sealed record Model(string Id, string Name, ulong Bytes) : AiSortingNeed;

    public sealed record Unavailable(string Reason) : AiSortingNeed;
}

public sealed record AiSortingFacet(GroupBy By, AiSortingNeed Need);

/// <summary>A text model's state.</summary>
public abstract record TextModelStatus
{
    private TextModelStatus() { }

    public sealed record NotDownloaded : TextModelStatus;

    /// <summary><paramref name="Fraction"/> from 0 to 1.</summary>
    public sealed record Downloading(float Fraction) : TextModelStatus;

    public sealed record Ready : TextModelStatus;

    public sealed record Failed(string Message) : TextModelStatus;
}

/// <summary>An on-device text model ("Granite Multilingual · 70 MB").</summary>
public sealed record TextModelState(string Id, string Name, ulong Bytes, TextModelStatus State)
{
    public ModelFacts Facts { get; init; } = new();
}

/// <summary>The name the app worded for one group's playlist (Make a Playlist for Each Group).</summary>
public sealed record GroupName(string Group, string Name);

/// <summary>The <c>AiSorting</c> slice.</summary>
/// <param name="Available">Offer Sort… (Pro may still be needed: see <see cref="Facets"/>).</param>
/// <param name="Engine">"Granite Multilingual on this device".</param>
public sealed record AiSortingState(
    ulong Version,
    bool Available,
    string? Plugin,
    string? Engine,
    IReadOnlyList<AiSortingFacet> Facets,
    IReadOnlyList<TextModelState> Models,
    Grouping? Grouping)
{
    public static AiSortingState Initial { get; } = new(0, false, null, null, [], [], null);
}
