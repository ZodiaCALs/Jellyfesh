namespace Jellyfesh.Core;

/// <summary>
/// A page whose Refresh (<see cref="CoreCommand.Refresh"/>) reloads what it shows (v0.1.1, ADR-0044):
/// the core asks the library and the sources again, past its caches.
/// </summary>
public abstract record RefreshPage
{
    private RefreshPage() { }

    /// <summary>Home; with <paramref name="WithForYou"/> (phones, where Home shows For You) For You too.</summary>
    public sealed record Home(bool WithForYou) : RefreshPage;

    /// <summary>For You: every shelf and Because You Played, however new.</summary>
    public sealed record ForYou : RefreshPage;

    public sealed record Songs : RefreshPage;

    /// <summary>The library's albums, then the sources' liked albums.</summary>
    public sealed record Albums : RefreshPage;

    /// <summary>The library's artists, then the sources' followed artists.</summary>
    public sealed record Artists : RefreshPage;

    /// <summary>Jellyfesh's playlists, then the sources' playlists.</summary>
    public sealed record Playlists : RefreshPage;

    /// <summary>The hearts, then the sources' likes.</summary>
    public sealed record Favourites : RefreshPage;

    public sealed record Playlist(long Id) : RefreshPage;

    public sealed record Album(long Id) : RefreshPage;

    public sealed record Artist(long Id) : RefreshPage;

    /// <summary>Search results: every source asked afresh.</summary>
    public sealed record Search(string Query, SearchScope Scope) : RefreshPage;

    /// <summary>A source's Discover page ("library" for the library's), fetched afresh.</summary>
    public sealed record Discover(string SourceId) : RefreshPage;

    /// <summary>A source's page: its top level (<paramref name="Node"/> null) or an item it listed; its first page afresh.</summary>
    public sealed record Source(string Plugin, string? Node, ItemKind? Kind) : RefreshPage;
}

/// <summary>
/// How a Shuffle of a source's list gathering every page goes: sent while more pages are to come, and
/// once more when the list is in or gathering stopped (<paramref name="Done"/>).
/// </summary>
/// <param name="Request">The PlayCollection command.</param>
/// <param name="Loaded">Songs gathered so far.</param>
/// <param name="Total">How many items the list has, when the source says.</param>
/// <param name="Limit">The most songs a Shuffle gathers (5,000).</param>
/// <param name="Done">The list is in, or gathering stopped.</param>
/// <param name="Capped">The list has more than <paramref name="Limit"/> songs: its first are shuffled.</param>
public sealed record CollectionLoadingUpdate(ulong Request, uint Loaded, uint? Total, uint Limit, bool Done, bool Capped);
