using Jellyfesh.App.Views;
using Jellyfesh.Core;
using Jellyfesh.ViewModels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace Jellyfesh.App.Shell;

/// <summary>
/// The song menu (docs/ui.md): Play Next, Play Last, Add to Playlist…, Add to Favourites or Remove
/// from Favourites, Go to Album, Go to Artist, Open in {Service} (songs with a link) and Show in
/// Explorer, and an optional removal (from a playlist, from favourites, from the queue, a download).
/// A remote source's songs are never queued, so they have no Play Next, Play Last or Add to
/// Playlist… (ADR-0018). What it shows for a row is SongMenuState's, with the list's
/// SongMenuOptions; it only sends commands and opens pages. One menu serves every row of a list; it
/// reads its row when it opens (the row's song, for rows that are not songs themselves: the queue's
/// entries, the downloads).
/// </summary>
internal sealed class TrackMenu
{
    private readonly ShellServices _s;
    private readonly MenuFlyoutItem _playNext;
    private readonly MenuFlyoutItem _playLast;
    private readonly MenuFlyoutSubItem _playlists;
    private readonly MenuFlyoutItem _favorite;
    private readonly MenuFlyoutItem _download;
    private readonly MenuFlyoutItem _goToAlbum;
    private readonly MenuFlyoutItem _goToArtist;
    private readonly MenuFlyoutItem _makeLyrics;
    private readonly MenuFlyoutItem _openLink;
    private readonly MenuFlyoutItem _showFile;
    private readonly MenuFlyoutItem _getInfo;
    private readonly MenuFlyoutItem? _remove;
    private readonly SongMenuOptions _options;
    private readonly Func<object?, TrackItem?>? _songOf;
    private TrackItem? _item;

    /// <param name="services">The app's services.</param>
    /// <param name="removeKey">The removal's words, with <paramref name="onRemove"/>.</param>
    /// <param name="onRemove">Takes the row's song out of the list.</param>
    /// <param name="options">The entries the list offers (SongMenuOptions.Default when null).</param>
    /// <param name="songOf">The song of a row that is not a TrackItem itself (a queue entry, a download).</param>
    public TrackMenu(ShellServices services, string? removeKey = null, Action<TrackItem>? onRemove = null, SongMenuOptions? options = null, Func<object?, TrackItem?>? songOf = null)
    {
        _s = services;
        _options = options ?? SongMenuOptions.Default;
        _songOf = songOf;
        var l = services.L;
        Flyout = new MenuFlyout();
        _playNext = Item(l.Get("Menu_PlayNext"), () => TrackActions.PlayNext(_s, Items()));
        _playLast = Item(l.Get("Menu_PlayLast"), () => TrackActions.PlayLast(_s, Items()));
        _playlists = new MenuFlyoutSubItem { Text = l.Get("Menu_AddToPlaylist") };
        _favorite = Item(l.Get("Menu_Favorite"), () =>
        {
            if (_item is not null)
            {
                TrackActions.ToggleFavorite(_s, _item);
            }
        });
        _download = Item(l.Get("Menu_Download"), () =>
        {
            if (DownloadActions.For(_s.Hub.State.Sources, _item) is { } target)
            {
                DownloadActions.Download(_s, target);
            }
        });
        _goToAlbum = Item(l.Get("Menu_GoToAlbum"), GoToAlbum);
        _goToArtist = Item(l.Get("Menu_GoToArtist"), GoToArtist);
        _makeLyrics = Item(l.Get("AiLyrics_Create"), MakeLyrics);
        _openLink = Item(string.Empty, () => ItemLinks.Open(_s, _item?.Link));
        _showFile = Item(l.Get("Menu_ShowInExplorer"), ShowFile);
        _getInfo = Item(l.Get("Menu_GetInfo"), () =>
        {
            if (_item is not null)
            {
                InfoDialog.ShowForTrack(_s, _item);
            }
        });
        Flyout.Items.Add(_playNext);
        Flyout.Items.Add(_playLast);
        Flyout.Items.Add(_playlists);
        Flyout.Items.Add(_favorite);
        Flyout.Items.Add(_download);
        Flyout.Items.Add(new MenuFlyoutSeparator());
        Flyout.Items.Add(_goToAlbum);
        Flyout.Items.Add(_goToArtist);
        Flyout.Items.Add(_makeLyrics);
        Flyout.Items.Add(_openLink);
        Flyout.Items.Add(_showFile);
        Flyout.Items.Add(_getInfo);
        if (removeKey is not null && onRemove is not null)
        {
            Flyout.Items.Add(new MenuFlyoutSeparator());
            _remove = Item(l.Get(removeKey), () =>
            {
                if (_item is not null)
                {
                    onRemove(_item);
                }
            });
            Flyout.Items.Add(_remove);
        }

        Flyout.Opening += OnOpening;
    }

    public MenuFlyout Flyout { get; }

    private IEnumerable<TrackItem> Items() => _item is null ? [] : [_item];

    private static MenuFlyoutItem Item(string text, Action action)
    {
        var item = new MenuFlyoutItem { Text = text };
        item.Click += (_, _) => action();
        return item;
    }

    private async void GoToAlbum()
    {
        if (_item is { } item && TrackPlaces.SourceAlbum(item) is { } page)
        {
            AppHost.Window.Navigate(typeof(SourceBrowsePage), page);
        }
        else if (_item is { } song && await TrackPlaces.AlbumAsync(_s, song) is { } album)
        {
            AppHost.Window.Navigate(typeof(AlbumPage), album);
        }
    }

    private async void GoToArtist()
    {
        if (_item is { } item && TrackPlaces.SourceArtist(item) is { } page)
        {
            AppHost.Window.Navigate(typeof(SourceBrowsePage), page);
        }
        else if (_item is { } song && await TrackPlaces.ArtistAsync(_s, song) is { } artist)
        {
            AppHost.Window.Navigate(typeof(ArtistPage), artist);
        }
    }

    /// <summary>Create Synced Lyrics for a library song (after what AI Lyrics needs first).</summary>
    private async void MakeLyrics()
    {
        if (_item?.Ref is TrackRef.Library song)
        {
            try
            {
                await AppHost.App.AiLyrics.CreateFor(new SongRef.Library(song.Id));
            }
            catch (Exception e)
            {
                // async void: an exception would end the app.
                AppLog.Write("Create Synced Lyrics failed", e);
            }
        }
    }

    private async void ShowFile()
    {
        if (_item is { } item)
        {
            await TrackPlaces.ShowInExplorerAsync(_s, item);
        }
    }

    private static Visibility Shown(bool shown) => shown ? Visibility.Visible : Visibility.Collapsed;

    private async void OnOpening(object? sender, object e)
    {
        _item = _songOf is null ? Lists.ItemOf<TrackItem>(Flyout) : _songOf(Lists.ItemOf<object>(Flyout));
        var menu = SongMenuState.For(_item, _s.Hub.State.Sources, _options, AppHost.App.AiLyrics.OffersForSongs);
        _playNext.Visibility = Shown(menu.QueueActions);
        _playLast.Visibility = Shown(menu.QueueActions);
        _playNext.IsEnabled = menu.CanPlay;
        _playLast.IsEnabled = menu.CanPlay;
        _playlists.Visibility = Shown(menu.AddToPlaylist);
        _openLink.Visibility = Shown(menu.OpenInService);
        _openLink.Text = ItemLinks.OpenInLabel(_s.L, ItemLinks.ServiceName(_s.Hub.State.Sources, _item?.SourceId));
        _favorite.Visibility = Shown(menu.Favourite);
        _favorite.Text = _s.L.Get(menu.IsFavourite ? "Menu_Unfavorite" : "Menu_Favorite");
        _favorite.IsEnabled = menu.CanFavourite;
        // A source's song not yet on this device, when its source allows downloads (ADR-0025).
        _download.Visibility = Shown(menu.Download);
        _goToAlbum.IsEnabled = menu.GoToAlbum;
        _goToArtist.IsEnabled = menu.GoToArtist;

        // Library songs, while AI Lyrics is offered (docs/ui.md, "Song menu").
        _makeLyrics.Visibility = Shown(menu.CreateSyncedLyrics);
        _showFile.IsEnabled = menu.ShowInExplorer;
        _getInfo.IsEnabled = menu.GetInfo;
        if (_remove is not null)
        {
            _remove.IsEnabled = menu.CanRemove;
        }

        var item = _item;
        _playlists.IsEnabled = menu.CanAddToPlaylist;
        await PlaylistMenu.FillAsync(_playlists, _s, () => Task.FromResult<IReadOnlyList<TrackRef>>(item?.Ref is { } r ? [r] : []));
    }
}
