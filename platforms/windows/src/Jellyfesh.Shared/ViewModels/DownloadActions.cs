using Jellyfesh.Core;
using Jellyfesh.Formatting;

namespace Jellyfesh.ViewModels;

/// <summary>
/// Download (ADR-0025): in the More menus of songs, albums and playlists from a source that allows
/// downloads (its plugin's download capability). The core queues it and the Downloads page shows its
/// progress; while the core cannot download yet, the person is told so in the app's words.
/// </summary>
public static class DownloadActions
{
    /// <summary>The source is on and lets this app download from it.</summary>
    public static bool Offered(SourcesState sources, string plugin) => sources.Find(plugin) is { Download: true, Enabled: true };

    /// <summary>What Download downloads for a song: a source's song not yet on this device.</summary>
    public static DownloadTarget? For(SourcesState sources, TrackItem? song) =>
        song is { IsDownloaded: false, Ref: TrackRef.Source source } && Offered(sources, source.Track.Plugin)
            ? new DownloadTarget.Track(source)
            : null;

    /// <summary>What Download downloads for an album or a playlist (one whose songs the service lists).</summary>
    public static DownloadTarget? For(SourcesState sources, string plugin, string? id, ItemKind? kind, bool songsListed = true) =>
        id is not null && kind is ItemKind.Album or ItemKind.Playlist && songsListed && Offered(sources, plugin)
            ? new DownloadTarget.Collection(plugin, id, kind.Value)
            : null;

    /// <summary>For a source's album or playlist listed in search or browse.</summary>
    public static DownloadTarget? For(SourcesState sources, SourceEntryItem? entry) =>
        entry is null ? null : For(sources, entry.Item.Source, entry.Item.Id, entry.Item.Kind, entry.SongsListed);

    /// <summary>
    /// Download. A community plugin's first Download asks first, once per plugin (ADR-0029; docs/ui.md,
    /// "Steps that ask first"): Download sends AcknowledgeDownloads, then the download; Cancel sends nothing.
    /// </summary>
    public static void Download(ShellServices s, DownloadTarget target)
    {
        var plugin = target switch
        {
            DownloadTarget.Track { Value: TrackRef.Source source } => source.Track.Plugin,
            DownloadTarget.Collection collection => collection.Plugin,
            _ => null,
        };
        if (s.Hub.State.Sources.Plugins.FirstOrDefault(p => p.Id == plugin) is { DownloadWarning: true } warned)
        {
            _ = AskThenDownloadAsync(s, target, warned);
            return;
        }

        Send(s, target);
    }

    private static async Task AskThenDownloadAsync(ShellServices s, DownloadTarget target, PluginInfo plugin)
    {
        try
        {
            if (await s.Platform.ConfirmAsync(s.L.Format("Downloads_WarningTitle", plugin.Name), s.L.Format("Downloads_Warning", plugin.Name), s.L.Get("Menu_Download"), s.L.Get("Action_Cancel")))
            {
                s.Send(new CoreCommand.AcknowledgeDownloads(plugin.Id));
                Send(s, target);
            }
        }
        catch (Exception e)
        {
            // Fire and forget: a failure to ask must not end the app.
            System.Diagnostics.Debug.WriteLine($"download warning: {e.Message}");
        }
    }

    private static void Send(ShellServices s, DownloadTarget target) =>
        s.Send(new CoreCommand.Download(target), message =>
        {
            if (SearchViewModel.IsNotAvailableMessage(message))
            {
                s.Notifications.Info(s.L.Get("Place_Downloads"), s.L.Get("Downloads_NotAvailable"));
            }
            else
            {
                s.Notifications.Error(s.L.Get("Place_Downloads"), message);
            }
        });
}
