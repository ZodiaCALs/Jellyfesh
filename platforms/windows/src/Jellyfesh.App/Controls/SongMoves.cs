using Jellyfesh.Drawing;
using Jellyfesh.ViewModels;
using Microsoft.UI.Xaml;

namespace Jellyfesh.App.Controls;

/// <summary>
/// The cover and the names of the song that plays where they stand small (the player bar, the capsule, the mini player): the
/// next song's come a little from its side (Movement.NamesCome), while they can be seen.
/// </summary>
internal static class SongMoves
{
    public static void Follow(PlayerViewModel player, FrameworkElement view, params FrameworkElement[] parts)
    {
        view.Loaded += (_, _) =>
        {
            player.SongChanging -= Move;
            player.SongChanging += Move;
        };
        view.Unloaded += (_, _) =>
        {
            if (!view.IsLoaded) // one moved within the tree may load again before its last Unloaded arrives
            {
                player.SongChanging -= Move;
            }
        };

        void Move(bool forward)
        {
            if (view.Visibility != Visibility.Visible || view.XamlRoot is not { IsHostVisible: true })
            {
                return;
            }

            foreach (var part in parts)
            {
                Motion.Come(part, Movement.NamesCome(Motion.Moving, forward));
            }
        }
    }
}
