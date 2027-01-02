using System.Globalization;
using Jellyfesh.Collections;
using Jellyfesh.Core;
using Jellyfesh.Drawing;
using Jellyfesh.Formatting;
using Jellyfesh.Services;
using Jellyfesh.Tests.Support;
using Jellyfesh.ViewModels;
using Xunit;

namespace Jellyfesh.Tests;

public class ViewModelTests
{
    [Fact]
    public void Player_mirrors_slices_and_only_sends_commands()
    {
        using var h = new AppHarness().Started();
        var p = h.App.Player;
        p.Progress.IsActive = true; // the view sets this while the seek bar is visible
        h.Emit(
            new CoreEvent.NowPlaying(new NowPlayingInfo(7, new TrackRef.Library(3), "/m/3.flac", "Sample Song", "Placeholder Artist", "Sample Album", 232_000, new ArtworkRef.File("/cache/a.jpg"), new TrackFormat("flac", 44_100, 2, 232_000_000, true, null))),
            new CoreEvent.Playback(Samples.Playing(84_000_000, h.Clock.Now, durationUs: 232_000_000) with { Volume = 0.64f }),
            new CoreEvent.Queue(QueueState.Initial with { Version = 1, Length = 3, Position = 0, Shuffle = true, Repeat = RepeatMode.All, UpNext = [new QueueItem(8, new TrackRef.Library(4))] }));

        Assert.True(p.HasTrack);
        Assert.Equal("Sample Song", p.Title);
        Assert.Equal("Player_ArtistAlbum", p.Subtitle); // the key localizer returns keys
        Assert.True(p.IsPlaying);
        Assert.Equal(64, p.Volume);
        Assert.True(p.Shuffle);
        Assert.Equal(RepeatMode.All, p.Repeat);
        Assert.True(p.CanGoNext);
        Assert.Equal("Format_Gapless", p.FormatText);
        Assert.StartsWith("file://", p.ArtworkUri, StringComparison.Ordinal);
        Assert.Equal("1:24", p.Progress.PositionText);
        Assert.NotNull(h.Timer.Pending); // playing: the next second is scheduled

        p.PlayPauseCommand.Execute(null);
        p.CycleRepeatCommand.Execute(null);
        p.ToggleShuffleCommand.Execute(null);
        Assert.IsType<CoreCommand.TogglePlayPause>(h.Core.Sent[^3]);
        Assert.Equal(new CoreCommand.SetRepeat(RepeatMode.One), h.Core.Sent[^2]);
        Assert.Equal(new CoreCommand.SetShuffle(false), h.Core.Sent[^1]);
        Assert.True(p.Shuffle); // unchanged until the slice says so
    }

    [Fact]
    public void Volume_echoes_do_not_move_the_slider_back()
    {
        using var h = new AppHarness().Started();
        var p = h.App.Player;
        p.SetVolumeFromUser(30);
        Assert.Equal(new CoreCommand.SetVolume(0.3f), h.Core.Sent[^1]);
        h.Emit(new CoreEvent.Playback(Samples.Paused(0, 0) with { Volume = 0.8f })); // an older value arriving late
        Assert.Equal(30, p.Volume);
    }

    [Fact]
    public void Seeking_clamps_to_the_track()
    {
        using var h = new AppHarness().Started();
        var p = h.App.Player;
        h.Emit(new CoreEvent.Playback(Samples.Paused(10_000_000, h.Clock.Now, durationUs: 100_000_000)));
        p.SeekToFraction(0.5);
        Assert.Equal(new CoreCommand.Seek(50_000), h.Core.Sent[^1]);
        p.SeekBy(-30);
        Assert.Equal(new CoreCommand.Seek(0), h.Core.Sent[^1]);
        p.SeekToUs(500_000_000);
        Assert.Equal(new CoreCommand.Seek(100_000), h.Core.Sent[^1]);
    }

    [Fact]
    public void A_lyric_line_plays_from_there_also_when_paused()
    {
        using var h = new AppHarness().Started();
        h.Emit(new CoreEvent.Playback(Samples.Playing(0, h.Clock.Now)));
        h.Core.Sent.Clear();
        h.App.Player.PlayFromUs(12_345_678);
        Assert.Equal([new CoreCommand.Seek(12_345)], h.Core.Sent);

        h.Emit(new CoreEvent.Playback(Samples.Paused(10_000_000, h.Clock.Now, version: 3)));
        h.Core.Sent.Clear();
        h.App.Player.PlayFromUs(12_345_678);
        Assert.Equal([new CoreCommand.Seek(12_345), new CoreCommand.Play()], h.Core.Sent);
    }

    [Fact]
    public void Devices_offer_the_system_default_first_and_select_by_id()
    {
        using var h = new AppHarness().Started();
        var p = h.App.Player;
        h.Emit(new CoreEvent.Devices(new DevicesState(2, [new DeviceInfo("wasapi:1", "Speakers", true, [48_000]), new DeviceInfo("wasapi:2", "Headphones", false, [44_100])], "wasapi:2")));
        Assert.Equal(3, p.Devices.Count);
        Assert.Null(p.Devices[0].Id);
        Assert.Equal("Headphones", p.SelectedDevice!.Name);
        Assert.DoesNotContain(h.Core.Sent, c => c is CoreCommand.SetOutputDevice); // syncing is not a choice
        p.SelectedDevice = p.Devices[0];
        Assert.Equal(new CoreCommand.SetOutputDevice(null), h.Core.Sent[^1]);
    }

    [Fact]
    public async Task Queue_resolves_titles_and_moves_by_playback_order()
    {
        using var h = new AppHarness();
        h.Core.TrackRows.Add(Samples.Track(4, "Second"));
        h.Core.TrackRows.Add(Samples.Track(5, "Third"));
        h.Started();
        var q = h.App.Queue;
        h.Emit(new CoreEvent.Queue(QueueState.Initial with
        {
            Version = 2,
            Length = 4,
            Position = 1,
            Current = new QueueItem(10, new TrackRef.File("/music/First Song.mp3")),
            UpNext = [new QueueItem(11, new TrackRef.Library(4)), new QueueItem(12, new TrackRef.Library(5))],
        }));
        await Poll(() => q.UpNext.All(i => i.Title.Length > 0));
        Assert.Equal("First Song", q.Current!.Title);
        Assert.Equal(new[] { "Second", "Third" }, q.UpNext.Select(i => i.Title));

        var third = q.UpNext[1];
        q.UpNext.Move(1, 0); // what a drag in the list does
        q.CommitDrag(third);
        Assert.Equal(new CoreCommand.MoveInQueue(12, 2), h.Core.Sent[^1]); // after the current entry (index 1)

        // The next slice reorders the same row objects rather than rebuilding them.
        var before = q.UpNext.ToList();
        h.Emit(new CoreEvent.Queue(QueueState.Initial with
        {
            Version = 3,
            Length = 4,
            Position = 1,
            Current = new QueueItem(10, new TrackRef.File("/music/First Song.mp3")),
            UpNext = [new QueueItem(12, new TrackRef.Library(5)), new QueueItem(11, new TrackRef.Library(4))],
        }));
        Assert.Same(before[0], q.UpNext[0]);
        Assert.Same(before[1], q.UpNext[1]);
    }

    [Fact]
    public async Task Albums_page_in_as_rows_are_realised()
    {
        using var h = new AppHarness();
        for (var i = 0; i < 250; i++)
        {
            h.Core.AlbumRows.Add(new Album(i, $"Album {i}", "Artist", 2000 + (i % 20), 10, null));
        }

        h.Core.StatsValue = new LibraryStats(1, 2_500, 250, 1, 0, 0, 0);
        h.Started();
        var albums = h.App.CreateAlbums();
        await albums.LoadAsync();
        var list = albums.Albums!;
        Assert.Equal(250, list.Items.Count); // every placeholder at once
        h.Ui.RunUntil(() => list.Items[0].IsLoaded);
        Assert.Equal("Album 0", list.Items[0].Title);
        Assert.False(list.Items[150].IsLoaded);
        list.Realize(150);
        h.Ui.RunUntil(() => list.Items[150].IsLoaded);
        Assert.Equal("Album 150", list.Items[150].Title);
        Assert.False(list.Items[249].IsLoaded); // page 3 is untouched

        list.Items[3].IsLoaded.ToString();
        albums.PlayCommand.Execute(list.Items[3]);
        Assert.Equal(new CoreCommand.PlayCollection(new Collection.Album(3), 0, false), h.Core.Sent[^1]);
    }

    [Fact]
    public async Task Unknown_counts_grow_a_page_at_a_time()
    {
        var core = new FakeCore();
        for (var i = 0; i < 130; i++)
        {
            core.FavoriteRows.Add(new TrackRow(new TrackRef.Library(i), $"Song {i}", null, null, 1000, null, null, true, false));
        }

        var ui = new QueueDispatcher();
        var list = new PagedList<TrackItem, TrackRow>(null, i => new TrackItem(i), (o, l) => core.Favorites((uint)o, (uint)l), ui, pageSize: 50);
        list.Start();
        ui.RunUntil(() => list.Items.Count == 50);
        list.Realize(30); // near the end of what is loaded
        ui.RunUntil(() => list.Items.Count == 100);
        list.Realize(80);
        ui.RunUntil(() => list.Items.Count == 130);
        Assert.False(list.HasMore);
        await Task.CompletedTask;
    }

    [Fact]
    public async Task Features_not_in_this_build_show_as_not_available()
    {
        using var h = new AppHarness();
        h.Core.FailQueriesWith = new CoreQueryException(CoreQueryError.NotAvailable, "playlists are not available in this build yet");
        h.Started();
        var playlists = h.App.CreatePlaylists();
        await playlists.LoadAsync();
        Assert.True(playlists.IsNotAvailable);
        Assert.False(playlists.IsEmpty);
        Assert.Empty(h.App.Notifications.Items); // not an error
    }

    [Fact]
    public async Task Thumbnails_load_once_and_skip_rows_that_scrolled_away()
    {
        var core = new FakeCore();
        var thumbnails = new ThumbnailService(core, concurrency: 1);
        var first = await thumbnails.GetAsync("abc", 128, TestContext.Current.CancellationToken);
        var again = await thumbnails.GetAsync("abc", 128, TestContext.Current.CancellationToken);
        Assert.Equal("/cache/abc/128.jpg", first);
        Assert.Equal(first, again);
        Assert.Equal(1, core.QueryCount);
        Assert.Equal(256u, ThumbnailService.SizeFor(200));
        Assert.Equal(1024u, ThumbnailService.SizeFor(5000));

        core.FailQueriesWith = new CoreQueryException(CoreQueryError.NotAvailable, "artwork thumbnails are not available in this build yet");
        Assert.Null(await thumbnails.GetAsync("def", 64, TestContext.Current.CancellationToken));
        Assert.True(thumbnails.Unavailable);
        Assert.Null(await thumbnails.GetAsync("ghi", 64, TestContext.Current.CancellationToken));
        Assert.Equal(2, core.QueryCount); // no further calls once unavailable
    }

    [Fact]
    public async Task A_row_realised_before_its_page_loads_its_thumbnail_once_the_page_arrives()
    {
        var core = new FakeCore();
        var thumbnails = new ThumbnailService(core);
        var placeholder = new AlbumItem(0);
        placeholder.RequestArtwork(thumbnails, 120);
        Assert.Null(placeholder.ArtworkUri);
        Assert.Equal(0, core.QueryCount);

        placeholder.Load(new Album(7, "Tides", "Band", 2024, 9, "c0ffee"));
        await Poll(() => placeholder.ArtworkUri is not null);
        Assert.Equal(FileUris.From("/cache/c0ffee/128.jpg"), placeholder.ArtworkUri);
        Assert.StartsWith("file:///", placeholder.ArtworkUri);
        Assert.EndsWith("/cache/c0ffee/128.jpg", placeholder.ArtworkUri);

        // A recycled row forgets the wish, so a late page does not load for it.
        var recycled = new AlbumItem(1);
        recycled.RequestArtwork(thumbnails, 120);
        recycled.CancelArtwork();
        recycled.Load(new Album(8, "Shoals", "Band", 2023, 9, "beef"));
        await Task.Delay(50, TestContext.Current.CancellationToken);
        Assert.Null(recycled.ArtworkUri);
        Assert.Equal(1, core.QueryCount);
    }

    [Fact]
    public async Task Settings_send_modified_copies_and_warn_once_before_allowing_unofficial_plugins()
    {
        using var h = new AppHarness();
        h.Core.State = CoreSnapshot.Initial with { Sources = new SourcesState(1, [Plugin("org.x", PluginBadge.Community)], [], false, CommunityWarning: true) };
        h.Started();
        var settings = h.App.CreateSettings(_ => null);
        Assert.Equal(11, settings.Icons.Count);
        Assert.Equal("automatic", settings.SelectedIcon!.Id);
        Assert.Empty(h.Core.Sent); // reading the slice sends nothing

        settings.ReduceEffects = true;
        Assert.True(h.Core.LastSent<CoreCommand.SetSettings>().Settings.ReduceEffects);
        settings.SelectedIcon = settings.Icons.First(i => i.Id == "lagoon");
        Assert.Equal("lagoon", h.Core.LastSent<CoreCommand.SetSettings>().Settings.AppIcon);

        settings.CrossfadeSeconds = 40; // clamped to the core's range
        Assert.Equal(12_000u, h.Core.LastSent<CoreCommand.SetCrossfade>().Crossfade.DurationMs);

        // Allow Unofficial Plugins (ADR-0033): the first time, its one warning; Cancel leaves it off.
        h.Platform.Confirm = false;
        settings.AllowCommunity = true;
        await Poll(() => !settings.AllowCommunity);
        Assert.Single(h.Platform.Confirmations);
        Assert.DoesNotContain(h.Core.Sent, c => c is CoreCommand.AllowCommunityPlugins);

        // I Understand, Allow: the core turns it on, and every unofficial plugin with it; the
        // setting itself comes back from the core.
        h.Platform.Confirm = true;
        settings.AllowCommunity = true;
        await Poll(() => h.Core.Sent.OfType<CoreCommand.AllowCommunityPlugins>().Any());
        Assert.Equal(2, h.Platform.Confirmations.Count);
        Assert.DoesNotContain(h.Core.Sent.OfType<CoreCommand.SetSettings>(), s => s.Settings.AllowCommunityPlugins);

        // A plugin's own switch asks nothing.
        var plugin = settings.Plugins.Single();
        plugin.IsEnabled = true;
        Assert.Contains(new CoreCommand.SetPluginEnabled("org.x", true), h.Core.Sent);
        Assert.Equal(2, h.Platform.Confirmations.Count);
    }

    [Fact]
    public void Allow_Unofficial_Plugins_asks_nothing_once_its_warning_was_accepted()
    {
        using var h = new AppHarness();
        h.Core.State = CoreSnapshot.Initial with { Sources = new SourcesState(1, [], [], false, CommunityWarning: false) };
        h.Started();
        var settings = h.App.CreateSettings(_ => null);
        settings.AllowCommunity = true;
        Assert.Single(h.Core.Sent.OfType<CoreCommand.AllowCommunityPlugins>());
        Assert.Empty(h.Platform.Confirmations);

        // Off is the setting off: every unofficial plugin stops, keeping its accounts and settings.
        settings.AllowCommunity = false;
        Assert.False(h.Core.LastSent<CoreCommand.SetSettings>().Settings.AllowCommunityPlugins);
        Assert.Empty(h.Platform.Confirmations);
    }

    [Fact]
    public void The_unofficial_plugins_warning_says_what_the_switch_turns_on_once()
    {
        // The words of docs/ui.md, "Steps that ask first", in the app's English table.
        Assert.Equal("Allow Unofficial Plugins?", English.Instance.Get("Community_Title"));
        Assert.Equal(
            "This turns on every unofficial plugin, those that come with Jellyfesh and any you install from a file.\n"
            + "• They may break the terms of the service they connect to.\n"
            + "• They may stop working at any time.\n"
            + "• Use them for personal use only.\n"
            + "• Downloading from them breaks the service’s terms. Download only songs your account can already play, and keep them for yourself.\n"
            + "• Plugins you install from files are not made or checked by Jellyfesh.",
            English.Instance.Get("Community_Disclosure"));
        Assert.Equal("I Understand, Allow", English.Instance.Get("Community_Accept"));
    }

    [Fact]
    public async Task Library_folders_and_rescans()
    {
        using var h = new AppHarness();
        h.Core.RootRows.Add("/music");
        h.Started();
        var settings = h.App.CreateSettings(_ => null);
        await settings.LoadAsync();
        Assert.Equal(new[] { "/music" }, settings.Folders.Select(f => f.Path));
        Assert.Equal("music", settings.Folders[0].Name);
        await settings.AddFolderCommand.ExecuteAsync(null);
        Assert.Equal(new CoreCommand.AddRoot("/music/new"), h.Core.Sent[^1]);
        settings.RescanCommand.Execute(null);
        Assert.IsType<CoreCommand.Rescan>(h.Core.Sent[^1]);

        // Show in Explorer opens the folder; Remove Folder… asks first, with the folder's name.
        settings.ShowFolderCommand.Execute(settings.Folders[0]);
        Assert.Equal(["/music"], h.Platform.Shown);
        h.Platform.Confirm = false;
        await settings.RemoveFolderCommand.ExecuteAsync(settings.Folders[0]);
        Assert.Equal(("Library_RemoveFolderTitle", "Library_RemoveFolderBody", "Action_RemoveFolder"), h.Platform.Asked[^1]);
        Assert.DoesNotContain(h.Core.Sent, c => c is CoreCommand.RemoveRoot);
        Assert.Single(settings.Folders);
        h.Platform.Confirm = true;
        await settings.RemoveFolderCommand.ExecuteAsync(settings.Folders[0]);
        Assert.Equal(new CoreCommand.RemoveRoot("/music"), h.Core.Sent[^1]);
        Assert.Empty(settings.Folders);

        // A drive has no folder name of its own: the row and the question show the path.
        Assert.Equal("/", new FolderItem("/").Name);
        Assert.Equal("Jazz", new FolderItem("/music/Jazz/").Name);

        // Last Scan: how this session's last scan ended.
        Assert.Equal(string.Empty, settings.LastScanText);
        settings.Activate();
        h.Emit(new CoreEvent.Scan(new ScanStatus.Finished(new ScanReport(12, 3, 1, 40, []))));
        Assert.Equal("Scan_Report", settings.LastScanText);
        h.Emit(new CoreEvent.Scan(new ScanStatus.Failed("the folder is gone")));
        Assert.Equal("the folder is gone", settings.LastScanText);
        settings.Deactivate();
    }

    [Fact]
    public async Task Equalizer_presets_come_from_the_core_with_custom_once_a_band_moves()
    {
        using var h = new AppHarness();
        var bass = h.Core.EqPresetRows[1].Settings;
        h.Core.State = CoreSnapshot.Initial with { Settings = AppSettings.Default with { Eq = h.Core.EqPresetRows[0].Settings with { Enabled = false } } };
        h.Started();
        var settings = h.App.CreateSettings(_ => null);
        Assert.Equal(10, settings.Bands.Count); // the core's band layout, not a copy
        Assert.Equal("31", settings.Bands[0].Label);
        Assert.Equal("16k", settings.Bands[9].Label);
        Assert.Empty(settings.Presets); // until the core answered eq_presets()

        await settings.LoadAsync();
        Assert.Equal(["flat", "bass_boost", "vocal", "treble"], settings.Presets.Select(p => p.Id));
        Assert.Equal(["Eq_Flat", "Eq_BassBoost", "Eq_Vocal", "Eq_Treble"], settings.Presets.Select(p => p.Name));
        Assert.Equal("flat", settings.SelectedPreset?.Id); // flat bands are the Flat preset
        Assert.Empty(h.Core.Sent);

        // Choosing a preset sends the core's settings for it, with the switch as it is.
        settings.SelectedPreset = settings.Presets[1];
        Assert.Equal(bass with { Enabled = false }, h.Core.LastSent<CoreCommand.SetEq>().Eq);
        Assert.Equal(6, settings.Bands[0].GainDb);
        settings.EqEnabled = true;
        Assert.True(h.Core.LastSent<CoreCommand.SetEq>().Eq.Enabled);

        // A band that moves makes it Custom, which is listed only then; its gain goes to the core on the band's own terms.
        settings.Bands[9].GainDb = 3;
        var custom = settings.SelectedPreset!;
        Assert.True(custom.IsCustom);
        Assert.Equal("Eq_Custom", custom.Name);
        Assert.Equal(5, settings.Presets.Count);
        var sent = h.Core.LastSent<CoreCommand.SetEq>().Eq;
        Assert.Equal(bass.Bands[9] with { GainDb = 3f }, sent.Bands[9]);
        Assert.Equal(bass.Bands[0], sent.Bands[0]);
        Assert.Equal("Playback_DecibelValue", settings.EqPreampText); // "+0.0 dB" with the strings

        // Reset to Flat: the core's flat preset; Custom leaves the menu.
        settings.ResetToFlatCommand.Execute(null);
        Assert.Equal(h.Core.EqPresetRows[0].Settings with { Enabled = true }, h.Core.LastSent<CoreCommand.SetEq>().Eq);
        Assert.Equal("flat", settings.SelectedPreset?.Id);
        Assert.Equal(4, settings.Presets.Count);

        // The slice coming back keeps the menu on the preset the bands match.
        settings.Activate();
        h.Emit(new CoreEvent.Settings(AppSettings.Default with { Eq = h.Core.EqPresetRows[3].Settings }));
        settings.Deactivate();
        Assert.Equal(["flat", "bass_boost", "vocal", "treble"], settings.Presets.Select(p => p.Id));
    }

    [Fact]
    public void Sign_in_shows_a_qr_code_then_fields_and_never_keeps_secrets()
    {
        using var h = new AppHarness().Started();
        var plugin = Plugin("org.sub", PluginBadge.Official);
        var flow = new SignInViewModel(h.S, plugin, AuthMethod.Qr);
        SignInViewModel? finished = null;
        flow.Finished += f => finished = f;
        flow.Begin();
        Assert.Equal(new CoreCommand.BeginLogin("org.sub", AuthMethod.Qr), h.Core.Sent[^1]);
        // The core numbers the flow with the id of the command that started it.
        var mine = h.Core.LastSentId<CoreCommand.BeginLogin>();

        h.Emit(new CoreEvent.Auth(new AuthUpdate("org.sub", mine, new AuthStep.ShowQr("https://login.example/q?c=1", null))));
        Assert.Equal(SignInStage.ShowQr, flow.Stage);
        Assert.NotNull(flow.Qr);

        h.Emit(new CoreEvent.Auth(new AuthUpdate("org.sub", mine, new AuthStep.AskFields([new AuthField("user", "User", false, null), new AuthField("password", "Password", true, null)]))));
        flow.Fields[0].Value = "ana";
        flow.Fields[1].Value = "secret";
        flow.SubmitCommand.Execute(null);
        var submit = h.Core.LastSent<CoreCommand.SubmitLogin>();
        Assert.Equal(mine, submit.Flow);
        Assert.Contains(new KeyValuePair<string, string>("password", "secret"), submit.Fields);
        Assert.Equal(string.Empty, flow.Fields[1].Value);

        h.Emit(new CoreEvent.Auth(new AuthUpdate("org.sub", mine + 1, new AuthStep.Done("other flow")))); // not ours
        Assert.Null(finished);
        h.Emit(new CoreEvent.Auth(new AuthUpdate("org.sub", mine, new AuthStep.Done("ana@music.example"))));
        Assert.Same(flow, finished);
        Assert.Equal("ana@music.example", flow.Account);
    }

    [Fact]
    public void Add_a_source_lists_the_presets_of_the_snapshot()
    {
        using var h = new AppHarness();
        var subsonic = Plugin("org.jellyfesh.subsonic", PluginBadge.Official) with { Name = "Subsonic", Icon = "/cache/plugin-icons/sub.png" };
        var signedIn = Navidrome() with { Id = "subsonic", Name = "Subsonic", Account = "ana" };
        h.Core.State = CoreSnapshot.Initial with { Sources = new SourcesState(1, [subsonic], [Navidrome(), signedIn], false) };
        h.Started();
        var settings = h.App.CreateSettings(_ => null);
        settings.Activate();

        Assert.Equal(["Navidrome", "Subsonic"], settings.SourcePresets.Select(p => p.Name));
        var navidrome = settings.SourcePresets[0];
        Assert.Equal(("navidrome", "org.jellyfesh.subsonic"), (navidrome.Id, navidrome.PluginId));
        Assert.Equal("SourcePreset_Navidrome", navidrome.Description);
        Assert.Null(navidrome.AccountLine);
        Assert.Equal("SourcePreset_Navidrome", navidrome.Subtitle);
        Assert.Equal("/cache/plugin-icons/sub.png", navidrome.IconPath); // the matching plugin's icon
        Assert.Equal(FileUris.From("/cache/plugin-icons/sub.png"), navidrome.IconUri);
        Assert.True(navidrome.HasIcon);
        Assert.Equal([AuthMethod.PasswordExchange, AuthMethod.ApiKey], navidrome.AuthMethods);
        Assert.Equal(["SignIn_MethodPassword", "SignIn_MethodApiKey"], navidrome.Methods.Select(m => m.Title));
        Assert.True(navidrome.NeedsAddress);
        Assert.Equal(("https://music.example.com", "http://192.168.1.20:4533"), (navidrome.Address, navidrome.AddressExample));
        Assert.Equal("SourcePreset_Subsonic", settings.SourcePresets[1].Description);
        Assert.Equal("Source_SignedInAs", settings.SourcePresets[1].Subtitle); // the account instead of the description
        Assert.Empty(h.Core.Sent);

        // The strings: a description by id, "Signed in as …" once there is an account.
        var l = new TableLocalizer(new()
        {
            ["SourcePreset_Jellyfin"] = "Your Jellyfin server",
            ["Source_SignedInAs"] = "Signed in as {0}",
            ["Connect_Title"] = "Connect to {0}",
        });
        var jellyfin = new SourcePresetViewModel(Navidrome() with { Id = "jellyfin", Name = "Jellyfin", Plugin = "org.jellyfesh.jellyfin" }, null, l);
        Assert.Equal(("Your Jellyfin server", "Your Jellyfin server", "Connect to Jellyfin"), (jellyfin.Description, jellyfin.Subtitle, jellyfin.ConnectTitle));
        Assert.False(jellyfin.HasIcon); // its plugin has no icon
        Assert.Equal("Signed in as ana", new SourcePresetViewModel(Navidrome() with { Id = "jellyfin", Account = "ana" }, null, l).Subtitle);
        Assert.Equal("Your NetEase Cloud Music account", new SourcePresetViewModel(Navidrome() with { Id = "netease", Name = "NetEase Cloud Music" }, null, English.Instance).Description);

        // A slice without presets empties the list, which hides the section.
        h.Emit(new CoreEvent.Sources(new SourcesState(2, [subsonic], [], false)));
        Assert.Empty(settings.SourcePresets);
        settings.Deactivate();
    }

    [Fact]
    public void Connecting_a_preset_sends_connect_source_and_shows_the_plugins_sign_in()
    {
        using var h = new AppHarness();
        var subsonic = Plugin("org.jellyfesh.subsonic", PluginBadge.Official) with { Name = "Subsonic" };
        h.Core.State = CoreSnapshot.Initial with { Sources = new SourcesState(1, [subsonic], [Navidrome()], false) };
        h.Started();
        var settings = h.App.CreateSettings(_ => null);
        SignInViewModel? flow = null;
        settings.SignInRequested += f => flow = f;

        settings.Connect(settings.SourcePresets[0], "  http://192.168.1.20:4533 \n", AuthMethod.PasswordExchange);
        Assert.Equal(new CoreCommand.ConnectSource("navidrome", "http://192.168.1.20:4533", AuthMethod.PasswordExchange), h.Core.Sent[^1]);
        Assert.NotNull(flow);
        Assert.Equal("org.jellyfesh.subsonic", flow.Plugin.Id);
        Assert.Equal("Navidrome", flow.Name); // "Sign in to Navidrome", not to the plugin
        Assert.Equal(AuthMethod.PasswordExchange, flow.Method);
        Assert.Equal(SignInStage.Starting, flow.Stage);

        // The steps arrive as the plugin's Auth events, as for its own Sign in, numbered with ConnectSource's id.
        var connecting = h.Core.LastSentId<CoreCommand.ConnectSource>();
        h.Emit(new CoreEvent.Auth(new AuthUpdate("org.jellyfesh.subsonic", connecting, new AuthStep.AskFields([new AuthField("username", "User Name", false, null)]))));
        Assert.Equal(SignInStage.AskFields, flow.Stage);
        flow.Fields[0].Value = "ana";
        flow.SubmitCommand.Execute(null);
        Assert.Equal("org.jellyfesh.subsonic", h.Core.LastSent<CoreCommand.SubmitLogin>().Plugin);

        // A connection the core refuses fails that flow, and only its dialog says so.
        settings.Connect(settings.SourcePresets[0], "https://music.example", AuthMethod.ApiKey);
        var refused = flow;
        h.Emit(new CoreEvent.CommandFailed((ulong)h.Core.Sent.Count, "Enter the address of your Navidrome server."));
        Assert.Equal(SignInStage.Failed, refused.Stage);
        Assert.Equal("Enter the address of your Navidrome server.", refused.Message);
        Assert.Empty(h.App.Notifications.Items);
    }

    [Fact]
    public void Connecting_without_a_needed_address_sends_nothing()
    {
        using var h = new AppHarness();
        var jellyfin = Plugin("org.jellyfesh.jellyfin", PluginBadge.Official) with { Name = "Jellyfin" };
        var preset = new SourcePreset("jellyfin", "Jellyfin", "org.jellyfesh.jellyfin", [AuthMethod.Qr, AuthMethod.PasswordExchange], true, null, "http://192.168.1.20:8096", null);
        var hosted = preset with { Id = "hosted", Name = "Hosted", NeedsAddress = false, AddressExample = null };
        h.Core.State = CoreSnapshot.Initial with { Sources = new SourcesState(1, [jellyfin], [preset, hosted], false) };
        h.Started();
        var settings = h.App.CreateSettings(_ => null);
        var requested = 0;
        settings.SignInRequested += _ => requested++;

        settings.Connect(settings.SourcePresets[0], " \t ", AuthMethod.Qr);
        settings.Connect(settings.SourcePresets[0], null, AuthMethod.PasswordExchange);
        Assert.Empty(h.Core.Sent);
        Assert.Equal(0, requested);

        // A service without a server address of its own sends none, whatever was typed.
        settings.Connect(settings.SourcePresets[1], "ignored", AuthMethod.Qr);
        Assert.Equal(new CoreCommand.ConnectSource("hosted", null, AuthMethod.Qr), h.Core.Sent[^1]);
        Assert.Equal(1, requested);
    }

    [Fact]
    public void Connect_dialog_waits_for_an_address_and_offers_password_exchange_first()
    {
        var preset = new SourcePresetViewModel(Navidrome() with { AuthMethods = [AuthMethod.ApiKey, AuthMethod.PasswordExchange] }, null, KeyLocalizer.Instance);
        var connect = new ConnectSourceViewModel(preset);
        Assert.Equal("Connect_Title", connect.Title);
        Assert.Equal("https://music.example.com", connect.Address); // the address set now
        Assert.Equal("http://192.168.1.20:4533", connect.AddressExample);
        Assert.Equal(AuthMethod.PasswordExchange, connect.Primary?.Method);
        Assert.Equal([AuthMethod.ApiKey], connect.Others.Select(m => m.Method));
        Assert.True(connect.HasOthers);
        Assert.True(connect.CanConnect);

        var changes = new List<string?>();
        connect.PropertyChanged += (_, e) => changes.Add(e.PropertyName);
        connect.Address = "  ";
        Assert.False(connect.CanConnect);
        Assert.Contains(nameof(ConnectSourceViewModel.CanConnect), changes);
        Assert.False(connect.Choose(AuthMethod.PasswordExchange));
        Assert.Null(connect.Chosen);

        connect.Address = "http://192.168.1.20:4533";
        Assert.True(connect.Choose(AuthMethod.ApiKey));
        Assert.Equal(AuthMethod.ApiKey, connect.Chosen);

        // Without password exchange the first way is the primary button.
        var qrOnly = new ConnectSourceViewModel(new SourcePresetViewModel(Navidrome() with { AuthMethods = [AuthMethod.Qr] }, null, KeyLocalizer.Instance));
        Assert.Equal(AuthMethod.Qr, qrOnly.Primary?.Method);
        Assert.False(qrOnly.HasOthers);
    }

    [Fact]
    public async Task Search_answers_from_the_library_then_shows_the_merged_source_results()
    {
        using var h = new AppHarness();
        h.Core.TrackRows.Add(Samples.Track(1, "Harbour Lights"));
        var sub = Plugin("org.sub", PluginBadge.Official) with { Enabled = true, Searchable = true };
        var jelly = Plugin("org.jelly", PluginBadge.Official) with { Name = "Jelly", Enabled = true, Searchable = true };
        h.Core.State = CoreSnapshot.Initial with { Sources = new SourcesState(1, [sub, jelly], [], false) };
        h.Started();
        var search = h.App.Search;
        search.Activate();
        search.Query = "harbour";
        await search.SubmitCommand.ExecuteAsync(null);
        Assert.Single(search.Tracks);
        var request = h.Core.LastSent<CoreCommand.Search>();
        Assert.Equal("harbour", request.Query);
        Assert.True(search.IsSearchingSources);

        // From Your Sources: every source searched has its section from the start, "Searching…" (the web's).
        Assert.Equal(["Sub", "Jelly"], search.OnlineGroups.Select(g => g.Name));
        Assert.All(search.OnlineGroups, g => Assert.True(g.IsSearching && g.IsShown));
        Assert.True(search.HasOnlineResults);
        var id = (ulong)h.Core.Sent.Count;

        // The library answers first; its rows stay in the library section.
        var library = new SourceItem("library", ItemKind.Track, "1", "Harbour Lights", "Band", null, 180_000, null, true, null,
            new TrackRef.Library(1), []);
        h.Emit(new CoreEvent.SearchResults(new SearchUpdate(id, "harbour", "library", [library], null, false)));
        Assert.All(search.OnlineGroups, g => Assert.False(g.HasTracks || g.HasEntries));

        // Each update is one source's section (its rows less what an earlier section shows).
        var live = Live("org.sub", []);
        h.Emit(new CoreEvent.SearchResults(new SearchUpdate(id, "harbour", "org.sub", [live], null, false)));
        var first = Assert.Single(search.OnlineGroups[0].Tracks);
        Assert.Empty(first.Origin); // its group names its source; no other has it
        Assert.False(search.OnlineGroups[0].IsSearching);
        Assert.True(search.OnlineGroups[1].IsSearching);

        // Jelly's answer changes earlier sections: the core sends them again right before its own.
        var merged = Live("org.sub", ["org.jelly"]);
        var withLibrary = library with { AlsoIn = ["org.jelly"] };
        var album = new SourceItem("org.jelly", ItemKind.Album, "a7", "Harbour", "Band", null, null, null, true, null, null, []);
        h.Emit(
            new CoreEvent.SearchResults(new SearchUpdate(id, "harbour", "library", [withLibrary], null, false)),
            new CoreEvent.SearchResults(new SearchUpdate(id, "harbour", "org.sub", [merged], null, false)),
            new CoreEvent.SearchResults(new SearchUpdate(id, "harbour", "org.jelly", [album], "slow", true)));

        // From Your Sources: one group per source, each item under the source that gave it.
        Assert.Equal(["Sub", "Jelly"], search.OnlineGroups.Select(g => g.Name));
        var only = Assert.Single(search.OnlineGroups[0].Tracks);
        Assert.Equal("Search_AlsoIn", only.Origin); // "Also in Jelly" (SourceBrowseTests checks the words)
        Assert.Empty(search.OnlineGroups[0].Entries);
        Assert.Equal("Harbour", Assert.Single(search.OnlineGroups[1].Entries).Title);
        Assert.False(search.OnlineGroups[1].HasTracks);
        Assert.Equal("Search_AlsoIn", search.Tracks[0].Origin);
        Assert.Equal("slow", search.OnlineGroups[1].Error); // shown as "This Source Did Not Answer"
        Assert.True(search.OnlineGroups[1].IsShown);
        Assert.False(search.IsSearchingSources);

        // A source that answered with nothing has no section; the others keep theirs.
        h.Emit(new CoreEvent.SearchResults(new SearchUpdate(id, "harbour", "org.sub", [], null, true)));
        Assert.False(search.OnlineGroups[0].IsShown);
        Assert.Equal("Harbour", Assert.Single(search.OnlineGroups[1].Entries).Title);

        // A failure of the search command is the page's to show, not a generic error.
        search.Query = "tide";
        await search.SubmitCommand.ExecuteAsync(null);
        var next = (ulong)h.Core.Sent.Count;
        h.Emit(new CoreEvent.SearchResults(new SearchUpdate(id, "harbour", "org.sub", [live], null, true))); // an old request
        Assert.All(search.OnlineGroups, g => Assert.False(g.HasTracks || g.HasEntries));
        h.Emit(new CoreEvent.CommandFailed(next, "sources are not available in this build yet"));
        Assert.True(search.SourcesNotAvailable);
        Assert.All(search.OnlineGroups, g => Assert.False(g.IsShown)); // not an error of each source
        Assert.False(search.HasOnlineResults);
        Assert.Empty(h.App.Notifications.Items);
        search.Deactivate();

        static SourceItem Live(string source, string[] alsoIn) =>
            new(source, ItemKind.Track, "t9", "Harbour (live)", "Band", null, 200_000, null, true, null,
                new TrackRef.Source(new SourceTrack(source, "t9", "Harbour (live)", "Band", null, 200_000, null, null)), alsoIn);
    }

    [Fact]
    public void Notifications_show_failures_and_scan_results_once()
    {
        using var h = new AppHarness().Started();
        h.Emit(new CoreEvent.CommandFailed(42, "nothing to play"), new CoreEvent.CommandFailed(42, "nothing to play"));
        Assert.Single(h.App.Notifications.Items);
        h.Emit(new CoreEvent.Scan(new ScanStatus.Finished(new ScanReport(3, 1, 0, 9, []))));
        Assert.Equal(NotificationSeverity.Success, h.App.Notifications.Items[^1].Severity);
    }

    [Fact]
    public void Appearance_follows_the_setting_and_the_system()
    {
        using var h = new AppHarness().Started();
        var changes = 0;
        h.App.ThemeChanged += () => changes++;
        h.App.SetSystemPreferences(isDark: true, standsStill: false);
        Assert.Equal(Core.Appearance.Dark, h.App.Appearance);
        Assert.Equal("steel", h.App.AppIcon);
        h.Emit(new CoreEvent.Settings(AppSettings.Default with { Appearance = AppearancePreference.Light, ReduceEffects = true }));
        Assert.Equal(Core.Appearance.Light, h.App.Appearance);
        Assert.Equal("ice", h.App.AppIcon);
        Assert.True(h.App.ReduceMotion);
        Assert.Equal(WordLight.Line, h.App.Lyrics.Style.Light); // less is to move: the whole line lights at once
        Assert.Equal(h.App.WordStyle, h.App.LyricsBar.Style);
        Assert.Equal(2, changes);
    }

    private static PluginInfo Plugin(string id, PluginBadge badge) =>
        new(id, "Sub", "1.0.0", "Someone", badge, false, ["search", "browse"], [AuthMethod.Qr, AuthMethod.PasswordExchange], false, null, "{}", "{}", null);

    /// <summary>Navidrome as tests/contract/ffi-types.json offers it.</summary>
    private static SourcePreset Navidrome() =>
        new("navidrome", "Navidrome", "org.jellyfesh.subsonic", [AuthMethod.PasswordExchange, AuthMethod.ApiKey], true, "https://music.example.com", "http://192.168.1.20:4533", null);

    private static async Task Poll(Func<bool> condition)
    {
        for (var i = 0; i < 500 && !condition(); i++)
        {
            await Task.Delay(5);
        }

        Assert.True(condition());
    }

    private sealed class TableLocalizer(Dictionary<string, string> table) : ILocalizer
    {
        public CultureInfo Culture => CultureInfo.InvariantCulture;

        public string Get(string key) => table.TryGetValue(key, out var value) ? value : key;
    }
}
