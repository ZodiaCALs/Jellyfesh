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
/// How a source's list that is gathered page by page goes: sent while more pages are to come, and once more
/// when the list is in or loading it stopped (<paramref name="Done"/>). A Shuffle says so from its first page;
/// any other command for a whole list only once its source keeps it waiting (ADR-0053).
/// </summary>
/// <param name="Request">The command that loads the list, as CancelCollectionLoading takes it.</param>
/// <param name="Loaded">Songs gathered so far.</param>
/// <param name="Total">How many items the list has, when the source says.</param>
/// <param name="Limit">The most songs it takes: 5,000 for a Shuffle, 10,000 for the others.</param>
/// <param name="Done">The list is in, or gathering stopped.</param>
/// <param name="Capped">The list has more than <paramref name="Limit"/> songs: its first are shuffled.</param>
/// <param name="Notice">Why the list is not whole yet: what it waits for, or with <paramref name="Done"/> why it ended early.</param>
public sealed record CollectionLoadingUpdate(ulong Request, uint Loaded, uint? Total, uint Limit, bool Done, bool Capped, ListNotice? Notice = null);

/// <summary>Why a source's list is not whole yet (ADR-0053, docs/busy-sources.md); each names the source as the person knows it.</summary>
public abstract record ListNotice(string Service)
{
    /// <summary>It says that it is asked too often.</summary>
    public sealed record Busy(string Service) : ListNotice(Service);

    public sealed record Unreachable(string Service) : ListNotice(Service);

    /// <summary>Something that waiting does not mend, in the source's words.</summary>
    public sealed record Failed(string Service, string Error) : ListNotice(Service);
}
