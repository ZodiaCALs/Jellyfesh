using Jellyfesh.App.Controls;
using Jellyfesh.App.Shell;
using Jellyfesh.Drawing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Windows.Foundation;

namespace Jellyfesh.App.Views;

/// <summary>Lyrics Look, "Aa" in Now Playing's top bar (ADR-0059): the lyrics' menu, beside the lyrics, which show each change at once.</summary>
public sealed partial class NowPlayingView
{
    private Flyout? _lyricsLook;

    /// <summary>The menu while it is open, for the smoke test.</summary>
    internal LyricsLookMenu? LyricsLookForSmokeTest => _lyricsLook is { IsOpen: true, Content: LyricsLookMenu menu } ? menu : null;

    internal void ToggleLyricsLookForSmokeTest()
    {
        if (_lyricsLook is { IsOpen: true } open)
        {
            open.Hide();
        }
        else
        {
            OnLyricsLookClick(LyricsLookButton, new RoutedEventArgs());
        }
    }

    /// <summary>The button is there while lyrics show: in their pane, or as the line under the cover in the Artwork layout.</summary>
    private void OfferLyricsLook()
    {
        var offered = LyricsTab.IsChecked == true && Shell.Lyrics.HasLyrics && !Player.IsRemote;
        LyricsLookButton.Visibility = Bind.Visible(offered);
        if (!offered)
        {
            _lyricsLook?.Hide();
        }
    }

    private void OnLyricsLookClick(object sender, RoutedEventArgs e)
    {
        var flyout = _lyricsLook ??= MakeLyricsLook();
        var place = LyricsLookPlace.For(
            Surface.ActualWidth,
            At(TopBar).Bottom + 8,
            At(Dock).Top - 12,
            At(LyricsLookButton).Right,
            SidePanel.Visibility == Visibility.Visible ? At(SidePanel).Left : null);
        ((LyricsLookMenu)flyout.Content).Open(place);
        flyout.ShowAt(Surface, new FlyoutShowOptions
        {
            Position = new Point(place.X, place.Y),
            Placement = place.Low ? FlyoutPlacementMode.TopEdgeAlignedLeft : FlyoutPlacementMode.BottomEdgeAlignedLeft,
        });
    }

    private Flyout MakeLyricsLook()
    {
        var flyout = Grow.From(new Flyout
        {
            Content = new LyricsLookMenu(),
            FlyoutPresenterStyle = (Style)Application.Current.Resources["JfPagePresenterStyle"],
            LightDismissOverlayMode = LightDismissOverlayMode.Off, // the lyrics stay as bright as they are
            ShouldConstrainToRootBounds = true,
        });
        flyout.Opened += (_, _) => LyricsLookButton.IsChecked = true;
        flyout.Closed += (_, _) => LyricsLookButton.IsChecked = false;
        return flyout;
    }

    private Rect At(FrameworkElement part) => part.TransformToVisual(Surface).TransformBounds(new Rect(0, 0, part.ActualWidth, part.ActualHeight));
}
