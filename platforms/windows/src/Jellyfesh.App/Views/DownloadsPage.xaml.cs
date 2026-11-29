using Jellyfesh.App.Shell;
using Jellyfesh.ViewModels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace Jellyfesh.App.Views;

public sealed partial class DownloadsPage : JfPage
{
    private readonly TrackMenu _songMenu;
    private DownloadedSong? _menuSong;

    public DownloadsPage()
    {
        ViewModel = AppHost.App.CreateDownloads();
        PageModel = ViewModel;

        // A downloaded song's menu is the song menu (docs/ui.md, "Song menu"), with Remove Download…
        // (it asks first) at its end; the page does not know the songs' hearts (SongMenuOptions.Downloaded).
        _songMenu = new TrackMenu(AppHost.Services, "Menu_RemoveDownload", _ => ViewModel.RemoveSongCommand.Execute(_menuSong), SongMenuOptions.Downloaded, row => (row as DownloadedSong)?.Song);
        _songMenu.Flyout.Opening += (_, _) => _menuSong = Lists.ItemOf<DownloadedSong>(_songMenu.Flyout);
        InitializeComponent();
    }

    public DownloadsViewModel ViewModel { get; }

    private static T? ItemOf<T>(object sender)
        where T : class => (sender as FrameworkElement)?.DataContext as T;

    private void OnRetryClick(object sender, RoutedEventArgs e) => ViewModel.RetryCommand.Execute(ItemOf<DownloadRow>(sender));

    private void OnCancelClick(object sender, RoutedEventArgs e) => ViewModel.CancelCommand.Execute(ItemOf<DownloadRow>(sender));

    private void OnRemoveAlbumClick(object sender, RoutedEventArgs e) => ViewModel.RemoveAlbumCommand.Execute(ItemOf<DownloadedAlbum>(sender));

    private void OnRemoveSongClick(object sender, RoutedEventArgs e) => ViewModel.RemoveSongCommand.Execute(ItemOf<DownloadedSong>(sender));

    private void OnSongClick(object sender, ItemClickEventArgs e) => ViewModel.PlaySongCommand.Execute(e.ClickedItem as DownloadedSong);

    /// <summary>Each song row of each album's list gets the song menu, which its More button opens too.</summary>
    private void OnSongContainerChanging(ListViewBase sender, ContainerContentChangingEventArgs args)
    {
        if (!args.InRecycleQueue && !ReferenceEquals(args.ItemContainer.ContextFlyout, _songMenu.Flyout))
        {
            args.ItemContainer.ContextFlyout = _songMenu.Flyout;
        }
    }
}
