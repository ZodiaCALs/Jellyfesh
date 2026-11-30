using Jellyfesh.Core;

namespace Jellyfesh.ViewModels;

/// <summary>
/// What a card or row that opens pages is known by, the same for the page it opens (Misty 1.2
/// PRI-06; docs/ui.md, "Back to a gallery"): an album, an artist, a playlist, a source's item, a song.
/// </summary>
public static class ReturnKeys
{
    /// <summary>The key of a row or card (its view model), or of a page's parameter; null for what opens no page.</summary>
    public static string? Of(object? item) => item switch
    {
        AlbumItem { Model: { } album } => AlbumKey(album.Id),
        Album album => AlbumKey(album.Id),
        ArtistItem { Model: { } artist } => ArtistKey(artist.Id),
        Artist artist => ArtistKey(artist.Id),
        PlaylistItem playlist => PlaylistKey(playlist.Id),
        PlaylistSummary playlist => PlaylistKey(playlist.Id),
        SourceEntryItem entry => SourceKey(entry.Item.Source, entry.Item.Id),
        SourceTarget { Node: { } node } target => SourceKey(target.Plugin, node),
        TrackItem { Ref: { } track } => $"track:{track}",
        _ => null,
    };

    private static string AlbumKey(long id) => $"album:{id}";

    private static string ArtistKey(long id) => $"artist:{id}";

    private static string PlaylistKey(long id) => $"playlist:{id}";

    private static string SourceKey(string plugin, string id) => $"{plugin}\u001f{id}";
}

/// <summary>
/// The card or row a page was opened from, to focus again when that page closes (PRI-06): its key,
/// which of the page's cards with that key it was, and the key of the card after it. Back on the
/// page, the focus goes to that card, else the one after it, else the page's title.
/// </summary>
public sealed record ReturnTarget(string Key, int Nth, string? Next)
{
    /// <summary>How long a page may take to show the card to focus (its rows can arrive after it opens).</summary>
    public static readonly TimeSpan Patience = TimeSpan.FromMilliseconds(600);

    /// <summary>
    /// Notes, among the keys of a page's cards in order, the card in use (<paramref name="opener"/>,
    /// its index, or -1), else the card the opened page belongs to (<paramref name="pageKey"/>).
    /// Null when there is neither.
    /// </summary>
    public static ReturnTarget? Remember(IReadOnlyList<string?> keys, int opener, string? pageKey)
    {
        var used = opener >= 0 && opener < keys.Count ? keys[opener] : null;
        var key = used ?? pageKey;
        if (key is null)
        {
            return null;
        }

        int at;
        var nth = 0;
        if (used is not null)
        {
            at = opener;
            for (var i = 0; i < opener; i++)
            {
                if (keys[i] == key)
                {
                    nth++;
                }
            }
        }
        else
        {
            at = IndexOf(keys, key, 0);
        }

        string? next = null;
        for (var i = at < 0 ? keys.Count : at + 1; i < keys.Count; i++)
        {
            if (keys[i] is { } other && other != key)
            {
                next = other;
                break;
            }
        }

        return new ReturnTarget(key, nth, next);
    }

    /// <summary>Which card to focus now among the page's keys: the one noted, else the one after it; -1 for neither.</summary>
    public int Find(IReadOnlyList<string?> keys)
    {
        var first = -1;
        var seen = 0;
        for (var i = 0; i < keys.Count; i++)
        {
            if (keys[i] != Key)
            {
                continue;
            }

            if (seen++ == Nth)
            {
                return i;
            }

            if (first < 0)
            {
                first = i;
            }
        }

        if (first >= 0)
        {
            return first;
        }

        return Next is null ? -1 : IndexOf(keys, Next, 0);
    }

    private static int IndexOf(IReadOnlyList<string?> keys, string key, int from)
    {
        for (var i = from; i < keys.Count; i++)
        {
            if (keys[i] == key)
            {
                return i;
            }
        }

        return -1;
    }
}
