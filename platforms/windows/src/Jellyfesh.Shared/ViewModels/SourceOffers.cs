using Jellyfesh.Core;
using Jellyfesh.Formatting;

namespace Jellyfesh.ViewModels;

/// <summary>
/// What a source's page and its card say about the source (docs/ui.md v0.0.10, "What {Service}
/// Gives Jellyfesh" and "Update notice"): one line for each of its offers, in the core's order and
/// the spec's words, and the community plugin update notice.
/// </summary>
public static class SourceOffers
{
    /// <summary>"What NetEase Cloud Music Gives Jellyfesh".</summary>
    public static string Title(PluginInfo plugin, ILocalizer l) => l.Format("Offers_Title", plugin.Name);

    /// <summary>A line for each thing the source gives, in the core's order; only what it gives.</summary>
    public static IReadOnlyList<string> Lines(PluginInfo plugin, ILocalizer l) =>
        (plugin.Offers ?? []).Select(offer => Line(offer, plugin, l)).OfType<string>().ToList();

    /// <summary>An offer's line; Quality Levels names the best level the source offers (none without one).</summary>
    public static string? Line(SourceOffer offer, PluginInfo plugin, ILocalizer l) => offer switch
    {
        SourceOffer.Search => l.Get("Offer_Search"),
        SourceOffer.LikedSongs => l.Get("Offer_LikedSongs"),
        SourceOffer.LikedAlbums => l.Get("Offer_LikedAlbums"),
        SourceOffer.LikedArtists => l.Get("Offer_LikedArtists"),
        SourceOffer.Playlists => l.Get("Offer_Playlists"),
        SourceOffer.Recommendations => l.Get("Offer_Recommendations"),
        SourceOffer.Discover => l.Get("Offer_Discover"),
        SourceOffer.Lyrics => l.Get("Offer_Lyrics"),
        SourceOffer.Comments => l.Get("Offer_Comments"),
        SourceOffer.Details => l.Get("Offer_Details"),
        SourceOffer.Downloads => l.Get("Offer_Downloads"),
        SourceOffer.QualityLevels => Best(plugin.Qualities) is { } best ? l.Format("Offer_QualityLevels", QualityMenu.LevelName(best, l)) : null,
        SourceOffer.RemotePlayback => l.Format("Offer_RemotePlayback", plugin.Name),
        _ => null,
    };

    /// <summary>The best of the levels a source offers: Master, else Hi-Res, Lossless, High, Normal, Low.</summary>
    public static StreamingQuality? Best(IReadOnlyList<StreamingQuality>? qualities) =>
        qualities is null ? null
            : QualityMenu.AllLevels.Where(level => level != StreamingQuality.Auto && qualities.Contains(level)).Select(level => (StreamingQuality?)level).FirstOrDefault();

    /// <summary>"A newer version (1.2.0) is in Jellyfesh's Community Plugins.", while the installed copy is older; else empty.</summary>
    public static string UpdateNotice(PluginInfo plugin, ILocalizer l) =>
        plugin.Update is { Length: > 0 } update ? l.Format("Source_UpdateNotice", update) : string.Empty;

    /// <summary>Where Download opens the Community Plugins (an https address from the core); null: no button.</summary>
    public static string? CommunityPluginsUrl(SourcesState sources) => ItemLinks.Usable(sources.CommunityPluginsUrl);
}
