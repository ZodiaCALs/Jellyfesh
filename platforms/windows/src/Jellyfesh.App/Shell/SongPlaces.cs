using Jellyfesh.App.Views;
using Jellyfesh.Core;
using Jellyfesh.ViewModels;

namespace Jellyfesh.App.Shell;

/// <summary>
/// Go to Album and Go to Artist (the song menu, a row's names, the player bar's names and More):
/// opens the page TrackPlaces finds, in the song's source or the library. Opening a page closes Now
/// Playing (MainWindow.Navigate), so the bar's names leave it closed.
/// </summary>
internal static class SongPlaces
{
    public static async void GoToAlbum(ShellServices s, TrackItem item)
    {
        try
        {
            Open(TrackPlaces.SourceAlbum(item) as object ?? await TrackPlaces.AlbumAsync(s, item));
        }
        catch (Exception e)
        {
            // async void: an exception would end the app.
            AppLog.Write("Go to Album failed", e);
        }
    }

    public static async void GoToArtist(ShellServices s, TrackItem item)
    {
        try
        {
            Open(TrackPlaces.SourceArtist(item) as object ?? await TrackPlaces.ArtistAsync(s, item));
        }
        catch (Exception e)
        {
            AppLog.Write("Go to Artist failed", e);
        }
    }

    /// <summary>What plays: its album's page (the player bar's name, More › Go to Album).</summary>
    public static async void GoToAlbum(PlayerViewModel player)
    {
        try
        {
            Open(await player.AlbumPageAsync());
        }
        catch (Exception e)
        {
            AppLog.Write("Go to Album failed", e);
        }
    }

    /// <summary>What plays: its artist's page.</summary>
    public static async void GoToArtist(PlayerViewModel player)
    {
        try
        {
            Open(await player.ArtistPageAsync());
        }
        catch (Exception e)
        {
            AppLog.Write("Go to Artist failed", e);
        }
    }

    /// <summary>Opens a source's page (SourceTarget), a library album or a library artist; nothing for null.</summary>
    public static void Open(object? page)
    {
        switch (page)
        {
            case SourceTarget target:
                AppHost.Window.Navigate(typeof(SourceBrowsePage), target);
                break;
            case Album album:
                AppHost.Window.Navigate(typeof(AlbumPage), album);
                break;
            case Artist artist:
                AppHost.Window.Navigate(typeof(ArtistPage), artist);
                break;
        }
    }
}
