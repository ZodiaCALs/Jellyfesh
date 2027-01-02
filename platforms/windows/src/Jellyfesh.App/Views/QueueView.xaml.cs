using Jellyfesh.App.Controls;
using Jellyfesh.App.Shell;
using Jellyfesh.ViewModels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Windows.ApplicationModel.DataTransfer;

namespace Jellyfesh.App.Views;

public sealed partial class QueueView : UserControl
{
    private QueueEntryItem? _menuItem;

    public QueueView()
    {
        Queue = AppHost.App.Queue;
        Player = AppHost.App.Player;
        Radio = AppHost.App.Radio;
        InitializeComponent();

        // An entry's menu is its song's (docs/ui.md, "Song menu"): Go to Album, Go to Artist and Open
        // in {Service} for a source's song, Show in Explorer and Get Info for a library song. The song
        // is queued already, so Play Next moves it to the top of Up Next instead of queueing it again,
        // and Remove from Queue ends the menu (SongMenuOptions.Queue).
        var menu = new TrackMenu(AppHost.Services, "Menu_RemoveFromQueue", _ => Queue.RemoveCommand.Execute(_menuItem), SongMenuOptions.Queue, row => (row as QueueEntryItem)?.Song);
        var playNext = new MenuFlyoutItem { Text = AppHost.L.Get("Menu_PlayNext") };
        playNext.Click += (_, _) => Queue.PlayNextCommand.Execute(_menuItem);
        menu.Flyout.Items.Insert(0, playNext);
        menu.Flyout.Opening += (_, _) => _menuItem = Lists.ItemOf<QueueEntryItem>(menu.Flyout);
        Lists.Attach(List, 40, realize: Queue.LoadMoreIfNeeded, menu: menu.Flyout);
        RowGlide.Follow(List);
    }

    public QueueViewModel Queue { get; }

    /// <summary>The player, for the remote session's message.</summary>
    public PlayerViewModel Player { get; }

    /// <summary>Radio (ADR-0035): "Playing from Radio" and Stop Radio while it plays.</summary>
    public RadioViewModel Radio { get; }

    private void OnStopRadioClick(object sender, RoutedEventArgs e) => Radio.Stop();

    private void OnItemClick(object sender, ItemClickEventArgs e) => Queue.JumpToCommand.Execute(e.ClickedItem as QueueEntryItem);

    private void OnDragItemsCompleted(ListViewBase sender, DragItemsCompletedEventArgs args)
    {
        if (args.DropResult == DataPackageOperation.Move && args.Items.FirstOrDefault() is QueueEntryItem item)
        {
            Queue.CommitDrag(item);
        }
    }

    private void OnMoveUp(KeyboardAccelerator sender, KeyboardAcceleratorInvokedEventArgs args) => Move(args, -1);

    private void OnMoveDown(KeyboardAccelerator sender, KeyboardAcceleratorInvokedEventArgs args) => Move(args, 1);

    private void Move(KeyboardAcceleratorInvokedEventArgs args, int by)
    {
        if (List.SelectedItem is QueueEntryItem item)
        {
            var to = Queue.UpNext.IndexOf(item) + by;
            if (to >= 0 && to < Queue.UpNext.Count)
            {
                Queue.MoveTo(item, to);
            }

            args.Handled = true;
        }
    }

    private void OnRemoveKey(KeyboardAccelerator sender, KeyboardAcceleratorInvokedEventArgs args)
    {
        if (List.SelectedItem is QueueEntryItem item)
        {
            Queue.RemoveCommand.Execute(item);
            args.Handled = true;
        }
    }
}
