using Jellyfesh.App.Controls;
using Jellyfesh.App.Shell;
using Jellyfesh.Core;
using Jellyfesh.Drawing;
using Jellyfesh.ViewModels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Input;
using Windows.System;

namespace Jellyfesh.App.Views;

public sealed partial class SearchPage : JfPage
{
    /// <summary>The song menu, shared by the library's songs and every source's.</summary>
    private readonly FlyoutBase _menu;

    /// <summary>The menu of the sources' albums, artists, playlists and folders (Play, Open in {Service}).</summary>
    private readonly FlyoutBase _entryMenu;

    public SearchPage()
    {
        ViewModel = AppHost.App.Search;
        PageModel = ViewModel;
        InitializeComponent();
        _menu = new TrackMenu(AppHost.Services).Flyout;
        _entryMenu = new EntryMenu(AppHost.Services).Flyout;
        TrackList.Menu = _menu;
        AlbumList.Menu = new CollectionMenu(AppHost.Services, o => o is AlbumItem a ? new Collection.Album(a.Id) : null, goToArtist: true).Flyout;
        ArtistList.Menu = new CollectionMenu(AppHost.Services, o => o is ArtistItem { IsLoaded: true } a ? new Collection.Artist(a.Id) : null).Flyout;
        ViewModel.OpenRequested += target => AppHost.Window.Navigate(typeof(SourceBrowsePage), target);
        Loaded += (_, _) => FocusBox();
    }

    public SearchViewModel ViewModel { get; }

    /// <summary>The focus in the page's field (the top bar has its own: AppHost.Window.ShowSearch).</summary>
    public void FocusBox()
    {
        if (Layout.OwnSearchField)
        {
            Box.Focus(FocusState.Programmatic);
            Box.SelectAll();
        }
    }

    private void OnBoxKeyDown(object sender, KeyRoutedEventArgs e)
    {
        if (e.Key == VirtualKey.Enter)
        {
            ViewModel.SubmitCommand.Execute(null);
            e.Handled = true;
        }
    }

    private void OnTrackClick(RowList sender, object item) => ViewModel.PlayTrackCommand.Execute(item as TrackItem);

    /// <summary>A tab: All, Library or a source's.</summary>
    private void OnTabClick(object sender, RoutedEventArgs e)
    {
        if ((sender as FrameworkElement)?.DataContext is SearchTabItem tab)
        {
            Select(tab.Id);
        }
    }

    /// <summary>A tab's results come from the side it is on (ADR-0056).</summary>
    private void Select(string tab)
    {
        var before = PlaceOf(ViewModel.SelectedTab);
        ViewModel.SelectTabCommand.Execute(tab);
        var now = PlaceOf(ViewModel.SelectedTab);
        if (now != before)
        {
            Motion.Come(Results, Movement.SectionComes(Motion.Moving, further: now > before));
        }
    }

    private int PlaceOf(string tab) => ViewModel.Tabs.TakeWhile(t => t.Id != tab).Count();

    /// <summary>"Results from {Service}": that source's tab.</summary>
    private void OnApartClick(object sender, RoutedEventArgs e)
    {
        if ((sender as FrameworkElement)?.DataContext is SourceResultGroup group)
        {
            Select(group.Source);
        }
    }

    /// <summary>A source's group of songs (From Your Sources), with the song menu.</summary>
    private void OnOnlineTracksLoaded(object sender, RoutedEventArgs e) => ((RowList)sender).Menu = _menu;

    /// <summary>A source's group of albums, artists, playlists and folders, with their menu.</summary>
    private void OnOnlineEntriesLoaded(object sender, RoutedEventArgs e) => ((RowList)sender).Menu = _entryMenu;

    private void OnEntryClick(RowList sender, object item) => ViewModel.OpenEntryCommand.Execute(item as SourceEntryItem);

    private void OnAlbumClick(RowList sender, object item)
    {
        if (item is AlbumItem { Model: { } album })
        {
            AppHost.Window.Navigate(typeof(AlbumPage), album);
        }
    }

    private void OnArtistClick(RowList sender, object item)
    {
        if (item is ArtistItem { Model: { } artist })
        {
            AppHost.Window.Navigate(typeof(ArtistPage), artist);
        }
    }
}
