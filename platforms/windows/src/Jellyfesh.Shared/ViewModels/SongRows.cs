namespace Jellyfesh.ViewModels;

/// <summary>
/// A song row's columns at its width (docs/ui.md, "Rows, glass and Misty 1.2", v0.0.10; Jellyfesh
/// Web's ItemRow): the artwork (or the number) with its play button, the title over the artist, the
/// album, the heart, the length and More. From 720 epx of row width the album has a column of its
/// own (the title 1.4 parts, the album 1); narrower, the line under the title reads "Artist · Album".
/// The heart (32 epx), the length (48, tabular figures, end-aligned) and More keep fixed widths 4 epx
/// apart, so they line up down the list. Phones (the layout up to 760 epx) show the artwork, the two
/// lines, the heart and More: no length, and the names are plain text (More has Go to Album and Go
/// to Artist). Pure: the row gives it its width and the layout, and shows what it says.
/// </summary>
/// <param name="AlbumColumn">The album has a column of its own.</param>
/// <param name="AlbumInline">The album follows the artist under the title ("Artist · Album").</param>
/// <param name="Length">The length shows.</param>
/// <param name="Links">The artist and the album open their pages.</param>
public readonly record struct SongRowColumns(bool AlbumColumn, bool AlbumInline, bool Length, bool Links)
{
    /// <summary>From this row width the album has a column of its own (720 epx).</summary>
    public const double AlbumColumnMinWidth = 720;

    /// <summary>The title's share of the room the title and the album columns split.</summary>
    public const double TitleShare = 1.4;

    /// <summary>The album's share of that room.</summary>
    public const double AlbumShare = 1;

    /// <summary>The heart's fixed width (32 epx).</summary>
    public const double HeartWidth = 32;

    /// <summary>The length's fixed width (48 epx).</summary>
    public const double LengthWidth = 48;

    /// <summary>Between the heart, the length and More (space.s1, 4 epx).</summary>
    public const double TrailingGap = 4;

    /// <summary>
    /// What a song row <paramref name="width"/> epx wide shows: <paramref name="showsAlbum"/> when its
    /// song has an album to show (not on the album's own page), <paramref name="phone"/> in the
    /// phones' layout.
    /// </summary>
    public static SongRowColumns For(double width, bool showsAlbum, bool phone)
    {
        var column = showsAlbum && !phone && double.IsFinite(width) && width >= AlbumColumnMinWidth;
        return new SongRowColumns(column, showsAlbum && !column, Length: !phone, Links: !phone);
    }
}
