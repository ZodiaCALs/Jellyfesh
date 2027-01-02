using Jellyfesh.App.Controls;
using Jellyfesh.Core;
using Jellyfesh.ViewModels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;

namespace Jellyfesh.App.Shell;

/// <summary>
/// The mini player's own menu (ADR-0049 §3): Layout, Shape and Size with their choices, the one in use
/// checked; then Keep on Top, Show Lyrics Line and Hide at the Screen's Edge; then Open Jellyfesh and Close
/// Mini Player. The same settings as Settings › Appearance › Mini Player.
/// </summary>
internal static class MiniPlayerMenu
{
    public static MenuFlyout Make(MiniWindowViewModel mini, Action open, Action close)
    {
        var l = AppHost.L;
        var menu = Grow.From(new MenuFlyout());
        menu.Items.Add(Choices(l.Get("MiniPlayer_Layout"), mini.Layout, mini.ChooseLayoutCommand.Execute,
            (MiniPlayerLayout.Card, l.Get("MiniPlayer_Card")), (MiniPlayerLayout.Cover, l.Get("MiniPlayer_Cover")), (MiniPlayerLayout.Bar, l.Get("MiniPlayer_Bar"))));
        menu.Items.Add(Choices(l.Get("MiniPlayer_Shape"), mini.Shape, mini.ChooseShapeCommand.Execute,
            (MiniPlayerShape.Rounded, l.Get("MiniPlayer_Rounded")), (MiniPlayerShape.Square, l.Get("MiniPlayer_Square")), (MiniPlayerShape.Capsule, l.Get("MiniPlayer_Capsule"))));
        var sizes = new List<(MiniPlayerSize, string)>
        {
            (MiniPlayerSize.Small, l.Get("MiniPlayer_Small")), (MiniPlayerSize.Medium, l.Get("MiniPlayer_Medium")), (MiniPlayerSize.Large, l.Get("MiniPlayer_Large")),
        };
        if (mini.Size == MiniPlayerSize.Custom)
        {
            sizes.Add((MiniPlayerSize.Custom, l.Get("MiniPlayer_Custom"))); // the size it was dragged to
        }

        menu.Items.Add(Choices(l.Get("MiniPlayer_Size"), mini.Size, mini.ChooseSizeCommand.Execute, [.. sizes]));
        menu.Items.Add(new MenuFlyoutSeparator());
        menu.Items.Add(Switch(l.Get("MiniPlayer_KeepOnTop"), mini.KeepOnTop, () => mini.ToggleKeepOnTopCommand.Execute(null)));
        menu.Items.Add(Switch(l.Get("MiniPlayer_LyricsLine"), mini.ShowLyricsLine, () => mini.ToggleLyricsLineCommand.Execute(null)));
        menu.Items.Add(Switch(l.Get("MiniPlayer_HideAtEdge"), mini.HideAtEdge, () =>
        {
            if (mini.HideAtEdgeNeedsPro)
            {
                open(); // the Pro sheet is the app's window's
            }

            mini.SetHideAtEdge(!mini.HideAtEdge);
        }));
        menu.Items.Add(new MenuFlyoutSeparator());
        menu.Items.Add(Item(l.Get("MiniPlayer_Open"), open));
        menu.Items.Add(Item(l.Get("MiniPlayer_Close"), close));
        return menu;
    }

    private static MenuFlyoutSubItem Choices<T>(string name, T chosen, Action<object?> choose, params (T Value, string Label)[] choices)
        where T : struct, Enum
    {
        var sub = new MenuFlyoutSubItem { Text = name };
        foreach (var (value, label) in choices)
        {
            var item = new RadioMenuFlyoutItem { Text = label, GroupName = name, IsChecked = EqualityComparer<T>.Default.Equals(value, chosen) };
            item.Click += (_, _) => choose(value);
            sub.Items.Add(item);
        }

        return sub;
    }

    private static ToggleMenuFlyoutItem Switch(string name, bool on, Action toggle)
    {
        var item = new ToggleMenuFlyoutItem { Text = name, IsChecked = on };
        item.Click += (_, _) => toggle();
        return item;
    }

    private static MenuFlyoutItem Item(string name, Action act)
    {
        var item = new MenuFlyoutItem { Text = name };
        item.Click += (_, _) => act();
        return item;
    }
}
