using System.ComponentModel;
using Jellyfesh.App.Shell;
using Jellyfesh.ViewModels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;

namespace Jellyfesh.App.Views;

/// <summary>For You's shelves, on the desktop page and in the phones' Home (the view model decides what each does).</summary>
public sealed partial class ForYouSections : UserControl
{
    private readonly HashSet<ListViewBase> _attached = [];
    private readonly FlyoutBase _entryMenu = new EntryMenu(AppHost.Services).Flyout;
    private readonly FlyoutBase _trackMenu = new TrackMenu(AppHost.Services).Flyout;
    private ForYouShelves? _model;

    public ForYouSections()
    {
        InitializeComponent();
    }

    /// <summary>Radio's card (ADR-0035).</summary>
    public RadioViewModel Radio => AppHost.App.Radio;

    private void OnStartRadioClick(object sender, RoutedEventArgs e) => Radio.Start();

    private void OnStopRadioClick(object sender, RoutedEventArgs e) => Radio.Stop();

    /// <summary>The shelves; set once, by the page.</summary>
    public ForYouShelves? Model
    {
        get => _model;
        set
        {
            if (_model is not null)
            {
                _model.OpenRequested -= OnOpenRequested;
                _model.PropertyChanged -= OnModelChanged;
            }

            _model = value;
            if (_model is not null)
            {
                _model.OpenRequested += OnOpenRequested;
                _model.PropertyChanged += OnModelChanged;
            }

            Repeater.ItemsSource = value?.Shelves;
            ShowEmpty();
        }
    }

    private void OnModelChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName is nameof(ForYouShelves.IsEmpty) or null or "")
        {
            ShowEmpty();
        }
    }

    private void ShowEmpty() => Empty.Visibility = Bind.Visible(_model?.IsEmpty == true);

    /// <summary>Each shelf's row loads its covers through the core and gets the song and entry menus.</summary>
    private void OnListLoaded(object sender, RoutedEventArgs e)
    {
        if (sender is ListViewBase list && _attached.Add(list))
        {
            Lists.Attach(list, 150, null, row => row switch
            {
                SourceEntryItem => _entryMenu,
                TrackItem => _trackMenu,
                _ => null,
            });
        }
    }

    private void OnItemClick(object sender, ItemClickEventArgs e)
    {
        if ((sender as FrameworkElement)?.Tag is ForYouShelf shelf)
        {
            _model?.Open(shelf, e.ClickedItem);
        }
    }

    private void OnTryAgainClick(object sender, RoutedEventArgs e) => _model?.TryAgain((sender as FrameworkElement)?.Tag as ForYouShelf);

    private static void OnOpenRequested(SourceTarget target) => AppHost.Window.Navigate(typeof(SourceBrowsePage), target);
}
