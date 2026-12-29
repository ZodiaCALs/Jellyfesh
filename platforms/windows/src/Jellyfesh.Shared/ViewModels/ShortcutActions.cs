using Jellyfesh.Core;

namespace Jellyfesh.ViewModels;

/// <summary>What the shortcut keys ask of the app's window. Each says whether there was something to do.</summary>
public interface IShortcutWindow
{
    /// <summary>Shows Now Playing, or closes it.</summary>
    bool ToggleNowPlaying();

    /// <summary>Now Playing with its lyrics, or with its queue.</summary>
    bool ShowNowPlaying(bool queue);

    /// <summary>The mini player in the window's place, or the window again.</summary>
    bool ToggleMiniPlayer();

    /// <summary>The page shown, read again.</summary>
    bool RefreshPage();

    /// <summary>A place by its tag ("albums").</summary>
    bool OpenPlace(string place);

    /// <summary>Search, with the focus in its field.</summary>
    bool OpenSearch();

    /// <summary>Closes Now Playing, or goes back a page.</summary>
    bool GoBack();
}

/// <summary>
/// What each command of the shortcut keys does (ADR-0052; docs/shortcut-keys.md, "Acting on a key"). The core
/// says which key is for which command; the app carries every one of them out, also those that have no key
/// until a person gives them one. Pure but for what it asks for: the window reads the keys.
/// </summary>
public static class ShortcutActions
{
    /// <summary>Skip Forward and Skip Back (docs/ui.md, "Keyboard").</summary>
    private const int SkipSeconds = 5;

    /// <summary>Does it; false when there was nothing to do, and the key is left to others.</summary>
    public static bool Do(ShortcutCommand command, AppViewModel app, IShortcutWindow window)
    {
        ArgumentNullException.ThrowIfNull(app);
        ArgumentNullException.ThrowIfNull(window);
        var player = app.Player;
        return command switch
        {
            ShortcutCommand.PlayPause => Run(player.HasTrack, () => player.PlayPauseCommand.Execute(null)),
            ShortcutCommand.Stop => Run(player.HasTrack, () => app.Services.Send(new CoreCommand.Stop())),
            ShortcutCommand.Next => Run(player.HasTrack, () => player.NextCommand.Execute(null)),
            ShortcutCommand.Previous => Run(player.HasTrack, () => player.PreviousCommand.Execute(null)),
            ShortcutCommand.SkipForward => Run(player.HasTrack, () => player.SeekBy(SkipSeconds)),
            ShortcutCommand.SkipBack => Run(player.HasTrack, () => player.SeekBy(-SkipSeconds)),
            ShortcutCommand.VolumeUp => Run(true, () => player.VolumeUpCommand.Execute(null)),
            ShortcutCommand.VolumeDown => Run(true, () => player.VolumeDownCommand.Execute(null)),
            ShortcutCommand.Mute => Run(true, () => player.ToggleMuteCommand.Execute(null)),
            ShortcutCommand.Shuffle => Run(true, () => player.ToggleShuffleCommand.Execute(null)),
            ShortcutCommand.Repeat => Run(true, () => player.CycleRepeatCommand.Execute(null)),
            ShortcutCommand.Like => Run(player.HasTrack && player.CanFavorite, () => player.ToggleFavoriteCommand.Execute(null)),
            ShortcutCommand.NowPlaying => window.ToggleNowPlaying(),
            ShortcutCommand.Lyrics => window.ShowNowPlaying(queue: false),
            ShortcutCommand.Queue => window.ShowNowPlaying(queue: true),
            ShortcutCommand.Translations => Run(app.HasTranslation, () => app.ToggleTranslationsCommand.Execute(null)),
            ShortcutCommand.DesktopLyrics => Run(true, () => app.Services.Send(new CoreCommand.SetSettings(app.Settings with { DesktopLyrics = !app.Settings.DesktopLyrics }))),
            ShortcutCommand.MiniPlayer => window.ToggleMiniPlayer(),
            ShortcutCommand.Refresh => window.RefreshPage(),
            ShortcutCommand.Home => window.OpenPlace("home"),
            ShortcutCommand.ForYou => window.OpenPlace("foryou"),
            ShortcutCommand.Albums => window.OpenPlace("albums"),
            ShortcutCommand.Artists => window.OpenPlace("artists"),
            ShortcutCommand.Songs => window.OpenPlace("songs"),
            ShortcutCommand.Playlists => window.OpenPlace("playlists"),
            ShortcutCommand.Favourites => window.OpenPlace("favorites"),
            ShortcutCommand.Downloads => window.OpenPlace("downloads"),
            ShortcutCommand.Search => window.OpenSearch(),
            ShortcutCommand.Sources => window.OpenPlace("sources"),
            ShortcutCommand.Settings => window.OpenPlace("settings"),
            ShortcutCommand.Back => window.GoBack(),
            _ => false,
        };
    }

    /// <summary>Held down, only these go on; the other repeats are taken and do nothing.</summary>
    public static bool GoesOn(ShortcutCommand command) =>
        command is ShortcutCommand.SkipForward or ShortcutCommand.SkipBack or ShortcutCommand.VolumeUp or ShortcutCommand.VolumeDown;

    private static bool Run(bool can, Action act)
    {
        if (can)
        {
            act();
        }

        return can;
    }
}
