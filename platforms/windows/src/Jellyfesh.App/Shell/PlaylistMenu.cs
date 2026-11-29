using Jellyfesh.Core;
using Jellyfesh.ViewModels;
using Microsoft.UI.Xaml.Controls;

namespace Jellyfesh.App.Shell;

/// <summary>
/// Add to Playlist…: a submenu with New Playlist… (it asks for the name first) and the person's
/// playlists, filled each time its menu opens. The songs come from the caller when one is chosen,
/// so an album, an artist or a playlist is only read then; a source's album or playlist is read by
/// the core (AddCollectionToPlaylist).
/// </summary>
internal static class PlaylistMenu
{
    public static Task FillAsync(MenuFlyoutSubItem submenu, ShellServices s, Func<Task<IReadOnlyList<TrackRef>>> tracks) =>
        FillAsync(submenu, s, async () => await PlaylistActions.CreateAsync(s, await tracks()), async id => PlaylistActions.AddTo(s, id, await tracks()));

    /// <summary>For a source's album or playlist, which the core reads and adds itself.</summary>
    public static Task FillAsync(MenuFlyoutSubItem submenu, ShellServices s, Collection collection) =>
        FillAsync(submenu, s, () => PlaylistActions.CreateWithCollectionAsync(s, collection), id =>
        {
            PlaylistActions.AddCollectionTo(s, id, collection);
            return Task.CompletedTask;
        });

    private static async Task FillAsync(MenuFlyoutSubItem submenu, ShellServices s, Func<Task> create, Func<long, Task> addTo)
    {
        submenu.Items.Clear();
        var newPlaylist = new MenuFlyoutItem { Text = s.L.Get("Menu_NewPlaylist") };
        newPlaylist.Click += async (_, _) => await create();
        submenu.Items.Add(newPlaylist);
        var playlists = await s.QueryAsync(c => c.Playlists());
        if (!playlists.IsOk || playlists.Value!.Count == 0)
        {
            return;
        }

        submenu.Items.Add(new MenuFlyoutSeparator());
        foreach (var playlist in playlists.Value!)
        {
            var id = playlist.Id;
            var item = new MenuFlyoutItem { Text = playlist.Name };
            item.Click += async (_, _) => await addTo(id);
            submenu.Items.Add(item);
        }
    }
}
