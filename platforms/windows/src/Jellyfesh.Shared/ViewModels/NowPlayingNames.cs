using Jellyfesh.Core;

namespace Jellyfesh.ViewModels;

/// <summary>A name under Now Playing's title (ADR-0038 §3): its text and the page it opens (null: plain text).</summary>
/// <param name="Page">A <see cref="SourceTarget"/>, a library <see cref="Album"/> or a library <see cref="Artist"/>, as SongPlaces opens them.</param>
public sealed record NowPlayingName(string Text, object? Page);

/// <summary>
/// Now Playing's names and buttons (ADR-0038): the artist line in pieces and the album, each name
/// with a page a link to the page the core names (the library's, or the song's source's when its
/// plugin gave the ids; plain text otherwise), and when Show Translations shows.
/// </summary>
public static class NowPlayingNames
{
    /// <summary>The page an <see cref="ItemRef"/> from the core's artist links or album page opens, titled <paramref name="title"/>.</summary>
    public static object? PageOf(ItemRef page, string title) => page switch
    {
        ItemRef.Artist a => new Artist(a.Id, title, 0),
        ItemRef.Album a => new Album(a.Id, title, null, null, 0, null),
        ItemRef.Source { Kind: ItemKind.Artist or ItemKind.Album } s => new SourceTarget(s.Plugin, s.Id, title, s.Kind),
        _ => null,
    };

    /// <summary>The artist pieces, each with its page.</summary>
    public static IReadOnlyList<NowPlayingName> Artists(IReadOnlyList<ArtistLink>? artists, string? fallback)
    {
        if (artists is { Count: > 0 })
        {
            return artists.Select(a => new NowPlayingName(a.Text, a.Page is null ? null : PageOf(a.Page, a.Text))).ToList();
        }

        // A core without pieces (a file, an older slice): the artist line, unlinked.
        return string.IsNullOrWhiteSpace(fallback) ? Array.Empty<NowPlayingName>() : new[] { new NowPlayingName(fallback, null) };
    }

    /// <summary>The album with its page, or null without an album.</summary>
    public static NowPlayingName? Album(string? album, ItemRef? page) =>
        string.IsNullOrWhiteSpace(album) ? null : new NowPlayingName(album, page is null ? null : PageOf(page, album));

    /// <summary>
    /// The page to open for a name: a library album with its full record, found in the library (its
    /// page's header shows the album artist, year and cover), else the page as it is.
    /// </summary>
    public static async Task<object?> PageToOpenAsync(ShellServices s, object? page) =>
        page is Album album ? await TrackPlaces.LibraryAlbumAsync(s, album.Id, album.Title) ?? album : page;

    /// <summary>Show Translations shows while the lyrics have a translation track with a line (ADR-0038 §2).</summary>
    public static bool HasTranslation(LyricDocument? doc) =>
        doc?.Tracks.Any(t => t.Kind == AuxKind.Translation && t.Lines.Count > 0) ?? false;
}
