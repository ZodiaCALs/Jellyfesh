using Jellyfesh.App.Controls;
using Jellyfesh.Core;
using Jellyfesh.Drawing;
using Jellyfesh.ViewModels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using VirtualKey = Windows.System.VirtualKey;

namespace Jellyfesh.App.Shell;

/// <summary>
/// The smoke test's look at Settings › Appearance › Layout (ADR-0050): the top bar in each of its forms
/// and the icon rail, in both appearances, Compact Home, and what a person does with the bar: a place is
/// chosen by the mouse, words are typed into its field, Esc clears them and goes back, what is between
/// its controls moves the window, and Space plays on a page that a click has opened.
/// </summary>
internal sealed class SmokeLayouts(MainWindow window, SmokeScreenshots shots, SmokeShapes shapes)
{
    public async Task RunAsync()
    {
        Startup.EnterStage("smoke test: the top bar");
        window.ResizeForSmokeTest(1500, 860);
        await SetAsync(s => s with { Navigation = Navigation.TopBar });
        await SmokeTest.UntilAsync(() => window.ShownTopBar is not null, "the top bar shows");
        var bar = window.ShownTopBar!;
        await PictureAsync("albums", "top-bar", TopBarForm.Names);
        if (!shots.ForWords)
        {
            await UseBarAsync(bar);
            if (SmokeDesktop.IsThere && shots.HasSampleMusic)
            {
                await OpenAlbumAsync();
                await SmokeTest.StepAsync("covers and rows the pointer has left", RestAsync);
            }
        }

        window.ResizeForSmokeTest(1100, 760);
        await PictureAsync("home", "top-bar-icons", TopBarForm.Icons);
        window.ResizeForSmokeTest(ShellLayout.WideMinWidth + 16, 700);
        await PictureAsync("settings", "top-bar-narrow", TopBarForm.SmallAlone);
        await shots.SetAppearanceAsync(AppearancePreference.Dark);
        window.ResizeForSmokeTest(1500, 860);
        await PictureAsync("artists", "top-bar-dark", TopBarForm.Names);

        Startup.EnterStage("smoke test: the icon rail");
        await SetAsync(s => s with { Navigation = Navigation.Rail });
        window.ShowSection("home");
        await shots.CaptureAsync(window, "rail-dark");
        await shots.SetAppearanceAsync(AppearancePreference.Light);
        await shapes.CheckAsync(window, "the icon rail");
        await shots.CaptureAsync(window, "rail");
        window.ResizeForSmokeTest(900, ShellLayout.LeastHeight + 40);
        window.ShowSection("songs");
        await shots.CaptureAsync(window, "rail-low");

        Startup.EnterStage("smoke test: Compact Home");
        window.ResizeForSmokeTest(1280, 860);
        await SetAsync(s => s with { Navigation = Navigation.Sidebar, HomeLayout = HomeLayout.Compact });
        window.ShowSection("home");
        await Task.Delay(1500);
        await shapes.CheckAsync(window, "Compact Home");
        CheckCompactHome();
        await shots.CaptureAsync(window, "home-compact");
        await RingAsync("home-compact-focus");
        window.ResizeForSmokeTest(600, 860);
        await Task.Delay(1500);
        CheckCompactHome();
        await shots.CaptureAsync(window, "home-compact-phone");
        window.ResizeForSmokeTest(1280, 860);
        await SetAsync(s => s with { HomeLayout = HomeLayout.Shelves });
        await RingAsync("home-focus");

        await ListNoticesAsync();

        // The group itself, with a look being tried.
        window.ShowSection("settings");
        if (window.ShownPage is Views.SettingsPage settings)
        {
            await SmokeTest.FramesAsync(3);
            settings.ScrollToForSmokeTest("LayoutGroup");
            await shots.CaptureAsync(window, "settings-layout");
        }
    }

    /// <summary>
    /// The notice of a source's list whose service is busy, and of one that ended early (ADR-0053), clear of
    /// the page's title and the buttons, on a phone's width too. Stand-ins: the sample music has no source.
    /// </summary>
    private async Task ListNoticesAsync()
    {
        Startup.EnterStage("smoke test: a list from a busy source");
        var list = AppHost.App.Gathering;
        list.Apply(new CollectionLoadingUpdate(ulong.MaxValue, 340, 1_200, 10_000, false, false, new ListNotice.Busy("NetEase")));
        await shapes.CheckAsync(window, "a list from a busy source");
        await shots.CaptureAsync(window, "list-busy");
        list.Apply(new CollectionLoadingUpdate(ulong.MaxValue, 340, 1_200, 10_000, true, false, new ListNotice.Busy("NetEase")));
        await shapes.CheckAsync(window, "a list that ended early");
        await shots.CaptureAsync(window, "list-rest");
        window.ResizeForSmokeTest(ShellLayout.LeastWidth, 760);
        list.Apply(new CollectionLoadingUpdate(ulong.MaxValue, 340, 1_200, 10_000, true, false, new ListNotice.Failed("NetEase", "you need to log in")));
        await shots.CaptureAsync(window, "list-rest-phone");
        if (SmokeDesktop.IsThere)
        {
            await SmokeTest.StepAsync("a notice closed with the mouse", DismissAsync);
        }

        list.CloseCommand.Execute(null);
        window.ResizeForSmokeTest(1280, 860);
    }

    /// <summary>The keyboard on the first cover or row of Home: the ring around it shows whole.</summary>
    private async Task RingAsync(string name)
    {
        if (shots.ForWords || window.ShownPage is not JfPage home)
        {
            return;
        }

        // The first that takes it: Home has the rows of its other layout too, hidden.
        Require(Visuals.All<GridViewItem>(home).Any(entry => entry.Focus(FocusState.Keyboard)), "no cover or row of Home takes the keyboard's focus");
        await SmokeTest.FramesAsync(2);
        await shots.CaptureAsync(window, name);
        home.TakeFocus();
    }

    /// <summary>Under the pointer the notice stays, a click on Dismiss closes it, and the next one is not held by a pointer that is gone.</summary>
    private async Task DismissAsync()
    {
        var notice = Visuals.All<Views.NoticePanel>(window.ContentRoot).First(panel => panel.IsShown);
        await SmokeDesktop.PointAtAsync(window, (FrameworkElement)notice.FindName("DismissButton"));
        await SmokeTest.UntilAsync(() => notice.IsHeld, "the pointer on a notice holds it");
        await SmokeDesktop.ClickAsync();
        await SmokeTest.UntilAsync(() => !notice.IsShown, "Dismiss closes it");
        SmokeDesktop.Park();
        await SmokeTest.UntilAsync(() => !notice.IsHeld, "nothing holds it once it is closed");
    }

    /// <summary>Every entry a section of Compact Home holds shows: none stands below its section or beside it.</summary>
    private void CheckCompactHome()
    {
        var shelves = Visuals.All<CompactShelf>(window.ContentRoot).Where(s => s is { ActualWidth: > 0, ActualHeight: > 0 }).ToList();
        Require(shelves.Count > 0, "Compact Home shows no section of small rows");
        foreach (var shelf in shelves)
        {
            Require(shelf.AllShowForSmokeTest, $"a section of Compact Home hides some of its {shelf.Items.Count} rows ({shelf.ActualWidth:0} x {shelf.ActualHeight:0} epx)");
        }
    }

    private async Task PictureAsync(string section, string name, TopBarForm form)
    {
        window.ShowSection(section);
        await SmokeTest.FramesAsync(3);
        await shapes.CheckAsync(window, name);
        if (!shots.ForWords) // longer words fold sooner
        {
            await SmokeTest.UntilAsync(() => window.ShownTopBar?.Form == form, $"the top bar is as {form}");
        }

        await shots.CaptureAsync(window, name);
    }

    /// <summary>The mouse and the keyboard in the bar, as a person uses it.</summary>
    private async Task UseBarAsync(Views.TopBar bar)
    {
        if (!SmokeDesktop.IsThere)
        {
            AppLog.Write("smoke test: no desktop to point and click on, so the top bar is not used");
            return;
        }

        // A click on a place opens it: the bar's controls take the pointer in the title bar.
        await SmokeDesktop.PointAtAsync(window, bar.PlaceForSmokeTest("songs"));
        await SmokeDesktop.ClickAsync();
        await SmokeTest.UntilAsync(() => window.Section == "songs", "a click on Songs in the top bar opens it");

        // What is between them moves the window.
        var before = window.AppWindow.Position;
        await SmokeDesktop.PointAtAsync(window.Handle, bar, across: bar.EmptyForSmokeTest);
        await SmokeDesktop.DragAsync(20);
        await SmokeTest.UntilAsync(() => window.AppWindow.Position.Y != before.Y, "a drag on the top bar moves the window");
        window.AppWindow.Move(before);

        // Words typed in its field open Search with the results; Esc clears them, and again goes back.
        window.ShowSearch();
        await SmokeTest.FramesAsync(2);
        await SmokeDesktop.KeyAsync(VirtualKey.L);
        await SmokeDesktop.KeyAsync(VirtualKey.I);
        await SmokeTest.UntilAsync(() => window.Section == "search" && bar.Search.HasResults, "words typed in the top bar open Search with results");
        SmokeDesktop.Park();
        await shots.CaptureAsync(window, "top-bar-search");
        await SmokeDesktop.KeyAsync(VirtualKey.Escape);
        Require(bar.Search.Query.Length == 0 && window.Section == "search", "Esc did not clear the top bar's field");
        await SmokeDesktop.KeyAsync(VirtualKey.Escape);
        await SmokeTest.UntilAsync(() => window.Section == "songs", "Esc in the empty field goes back");
    }

    /// <summary>
    /// A click on an album opens its page, which takes the focus the album had: Space plays and pauses there, and
    /// does not press Back.
    /// </summary>
    private async Task OpenAlbumAsync()
    {
        window.ShowSection("albums");
        await SmokeTest.FramesAsync(3);
        var album = Visuals.All<GridViewItem>(window.ShownPage!).First(card => card is { ActualWidth: > 0, Content: AlbumItem { IsLoaded: true } });
        await SmokeDesktop.PointAtAsync(window, album, 0.3, 0.2);
        await SmokeDesktop.ClickAsync();
        await SmokeTest.UntilAsync(() => window.ShownPage is Views.AlbumPage { IsLoaded: true }, "a click on an album opens it");
        SmokeDesktop.Park();
        await SmokeTest.FramesAsync(3);
        var player = AppHost.App.Player;
        var played = player.IsPlaying;
        foreach (var plays in new[] { !played, played })
        {
            await SmokeDesktop.KeyAsync(VirtualKey.Space);
            await SmokeTest.UntilAsync(() => player.IsPlaying == plays, $"Space {(plays ? "plays" : "pauses")} on the page of an album");
            Require(window.ShownPage is Views.AlbumPage, "Space left the album's page");
        }
    }

    /// <summary>
    /// What shows under the pointer goes with it: on the album whose click has left the page, on covers it only
    /// crossed, and on a row whose menu was closed elsewhere.
    /// </summary>
    private async Task RestAsync()
    {
        window.ShowSection("albums");
        await SmokeTest.FramesAsync(3);
        var tiles = Visuals.All<AlbumTile>(window.ShownPage!).Where(tile => tile.ActualWidth > 0).ToList();
        await SmokeTest.UntilAsync(() => tiles.TrueForAll(tile => !tile.IsActiveForSmokeTest), "the album that was clicked is at rest when its page is back");
        await SmokeDesktop.CrossAsync(window, tiles);
        SmokeDesktop.Park();
        await SmokeTest.UntilAsync(() => tiles.TrueForAll(tile => !tile.IsActiveForSmokeTest), "a cover the pointer only crossed is at rest");

        window.ShowSection("songs");
        await SmokeTest.FramesAsync(3);
        var row = Visuals.All<SongRow>(window.ShownPage!).First(r => r is { ActualWidth: > 0, Item.IsLoaded: true });
        Require(!Visuals.All<RowMoreButton>(row).Any(), "a row makes its More before anyone points at it");
        await SmokeDesktop.PointAtAsync(window, row, across: 0.3);
        RowMoreButton? made = null;
        await SmokeTest.UntilAsync(() => (made = Visuals.All<RowMoreButton>(row).FirstOrDefault()) is { IsShownForSmokeTest: true }, "a row under the pointer shows More");
        var more = made!;
        await SmokeDesktop.PointAtAsync(window, more);
        Require(more.IsShownForSmokeTest, "a row's More goes when the pointer comes to it");
        await SmokeDesktop.ClickAsync();
        bool MenuIsOpen() => Microsoft.UI.Xaml.Media.VisualTreeHelper.GetOpenPopupsForXamlRoot(window.ContentRoot.XamlRoot).Any(popup => popup.Child is MenuFlyoutPresenter);
        await SmokeTest.UntilAsync(MenuIsOpen, "a click on More opens the row's menu");
        await SmokeDesktop.PointAtAsync(window, window.ShownPage!, 0.5, 0.05);
        await SmokeDesktop.ClickAsync();
        await SmokeTest.UntilAsync(() => !MenuIsOpen(), "a click elsewhere closes it");
        SmokeDesktop.Park();
        await SmokeTest.UntilAsync(() => !more.IsShownForSmokeTest, "More goes from the row that the pointer has left");

        // The heart is the song's, and a click on it is not one on the row; a click on the artist's name opens their page.
        var player = AppHost.App.Player;
        var playing = player.TrackKey;
        var heart = Visuals.All<RowHeartButton>(row).First();
        foreach (var on in new[] { !row.Item!.IsFavorite, row.Item.IsFavorite })
        {
            await SmokeDesktop.PointAtAsync(window, heart);
            await SmokeDesktop.ClickAsync();
            await SmokeTest.UntilAsync(() => row.Item!.IsFavorite == on, $"a click on a song's heart {(on ? "gives" : "takes")} it");
        }

        Require(player.TrackKey == playing, "a click on a song's heart played the song");
        var artist = Visuals.All<TextBlock>(row).First(text => text.Text == row.Item!.Subtitle);
        await SmokeDesktop.PointAtAsync(window, artist);
        await SmokeTest.UntilAsync(() => artist.TextDecorations == Windows.UI.Text.TextDecorations.Underline, "an artist's name under the pointer is underlined");
        await SmokeDesktop.ClickAsync();
        await SmokeTest.UntilAsync(() => window.ShownPage is Views.ArtistPage, "a click on an artist's name opens their page");
        Require(player.TrackKey == playing, "a click on an artist's name played the song");
        SmokeDesktop.Park();
    }

    /// <summary>Changes the settings, and waits until the core has them.</summary>
    private static async Task SetAsync(Func<AppSettings, AppSettings> change)
    {
        var wanted = change(AppHost.App.Settings);
        AppHost.Services.Send(new CoreCommand.SetSettings(wanted));
        await SmokeTest.UntilAsync(
            () => AppHost.App.Settings.Navigation == wanted.Navigation && AppHost.App.Settings.HomeLayout == wanted.HomeLayout,
            "the settings change");
        await Task.Delay(400);
    }

    private static void Require(bool holds, string otherwise)
    {
        if (!holds)
        {
            throw new InvalidOperationException(otherwise);
        }
    }
}
