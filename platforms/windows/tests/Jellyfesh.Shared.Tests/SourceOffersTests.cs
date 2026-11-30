using Jellyfesh.Core;
using Jellyfesh.Tests.Support;
using Jellyfesh.ViewModels;
using Xunit;

namespace Jellyfesh.Tests;

/// <summary>
/// Core group 3 (ADR-0029; docs/ui.md v0.0.10): community downloads behind a one-time warning, their
/// new reasons, each download's source, what a source gives Jellyfesh and the update notice.
/// </summary>
public class SourceOffersTests
{
    private static PluginInfo Plugin(bool warning = false, string? update = null, IReadOnlyList<SourceOffer>? offers = null, IReadOnlyList<StreamingQuality>? qualities = null) =>
        new("org.netease", "NetEase Cloud Music", "1.0.0", "Someone", PluginBadge.Community, false, ["search"], [], true, "ana", false, "{}", "{}", null,
            Download: true, Qualities: qualities, Offers: offers, DownloadWarning: warning, Update: update);

    private static readonly SourceTrack Song = new("org.netease", "s1", "Lantern", "Band", "Night Swim", 180_000, null, null);

    [Fact]
    public void A_community_plugins_first_download_asks_once_then_downloads()
    {
        using var h = new AppHarness(English.Instance).Started();
        h.Emit(new CoreEvent.Sources(new SourcesState(2, [Plugin(warning: true)], [], true)));
        var target = new DownloadTarget.Track(new TrackRef.Source(Song));

        h.Platform.Confirm = false;
        DownloadActions.Download(h.App.Services, target);
        h.Ui.RunAll();
        var asked = Assert.Single(h.Platform.Asked);
        Assert.Equal(("Download from NetEase Cloud Music?", "Downloading from NetEase Cloud Music breaks its terms. Download only songs your account can already play, and keep them for yourself.", "Download"), asked);
        Assert.DoesNotContain(h.Core.Sent, c => c is CoreCommand.Download or CoreCommand.AcknowledgeDownloads);

        h.Platform.Confirm = true;
        DownloadActions.Download(h.App.Services, target);
        h.Ui.RunAll();
        Assert.Equal([new CoreCommand.AcknowledgeDownloads("org.netease"), new CoreCommand.Download(target)], h.Core.Sent.Where(c => c is CoreCommand.Download or CoreCommand.AcknowledgeDownloads));

        // Once acknowledged, the core stops asking for the warning: Download goes straight through.
        h.Emit(new CoreEvent.Sources(new SourcesState(3, [Plugin(warning: false)], [], true)));
        DownloadActions.Download(h.App.Services, target);
        Assert.Equal(2, h.Platform.Asked.Count);
        Assert.Equal(new CoreCommand.Download(target), h.Core.Sent[^1]);
    }

    [Fact]
    public void Downloads_say_why_and_where_from()
    {
        Assert.Equal("NetEase Cloud Music only lets your account play a preview of this song.", Downloads.Reason(new DownloadError.Preview("NetEase Cloud Music"), English.Instance));
        Assert.Equal("NetEase Cloud Music sent a protected file, which Jellyfesh doesn't download.", Downloads.Reason(new DownloadError.Protected("NetEase Cloud Music"), English.Instance));

        var item = new DownloadItem(1, Song, new DownloadState.Queued(), 0, null, null, null, false, "NetEase Cloud Music");
        Assert.Equal("Band · Night Swim · NetEase Cloud Music", new DownloadRow(item, English.Instance).Byline);
        Assert.Equal("Band · NetEase Cloud Music", new DownloadedSong(item, English.Instance).Byline);
        Assert.Equal("Band · Night Swim", new DownloadRow(item with { Source = "" }, English.Instance).Byline);
    }

    [Fact]
    public void A_source_lists_what_it_gives_in_the_cores_order()
    {
        var plugin = Plugin(
            offers: [SourceOffer.Search, SourceOffer.LikedSongs, SourceOffer.LikedArtists, SourceOffer.Recommendations, SourceOffer.QualityLevels, SourceOffer.RemotePlayback, SourceOffer.Downloads],
            qualities: [StreamingQuality.Auto, StreamingQuality.Lossless, StreamingQuality.HiRes, StreamingQuality.High]);
        Assert.Equal("What NetEase Cloud Music Gives Jellyfesh", SourceOffers.Title(plugin, English.Instance));
        Assert.Equal(
            ["Songs, albums, artists and playlists in Search", "Your liked songs", "Your followed artists", "Recommendations in For You", "Streaming up to Hi-Res", "Plays on NetEase Cloud Music's own apps and devices", "Downloads"],
            SourceOffers.Lines(plugin, English.Instance));

        // Only what it gives: Quality Levels without levels says nothing; no offers, no list.
        Assert.Empty(SourceOffers.Lines(Plugin(offers: [SourceOffer.QualityLevels]), English.Instance));
        Assert.Empty(SourceOffers.Lines(Plugin(), English.Instance));
        Assert.Equal(StreamingQuality.Master, SourceOffers.Best([StreamingQuality.Low, StreamingQuality.Master]));
    }

    [Fact]
    public void An_older_community_plugin_points_to_the_newer_one()
    {
        Assert.Equal("A newer version (1.2.0) is in Jellyfesh's Community Plugins.", SourceOffers.UpdateNotice(Plugin(update: "1.2.0"), English.Instance));
        Assert.Null(SourceOffers.UpdateNotice(Plugin(), English.Instance));

        using var h = new AppHarness(English.Instance).Started();
        var settings = h.App.CreateSettings(_ => null);
        settings.Activate();
        h.Emit(new CoreEvent.Sources(new SourcesState(2, [Plugin(update: "1.2.0")], [], true)));
        var card = Assert.Single(settings.Plugins);
        Assert.Equal("A newer version (1.2.0) is in Jellyfesh's Community Plugins.", card.UpdateNotice);
        Assert.False(card.CanDownloadUpdate); // no address, no button

        h.Emit(new CoreEvent.Sources(new SourcesState(3, [Plugin(update: "1.2.0")], [], true, CommunityPluginsUrl: "https://jellyfesh.example/community")));
        card = Assert.Single(settings.Plugins);
        Assert.True(card.CanDownloadUpdate);
        card.DownloadUpdateCommand.Execute(null);
        Assert.Equal(["https://jellyfesh.example/community"], h.Platform.Opened);
    }
}
