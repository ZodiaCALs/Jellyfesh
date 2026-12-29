using Jellyfesh.Core;
using Jellyfesh.Settings;
using Jellyfesh.Tests.Support;
using Jellyfesh.ViewModels;
using Xunit;

namespace Jellyfesh.Tests;

/// <summary>
/// The shortcut keys in the app (ADR-0052, docs/shortcut-keys.md): how a press is read, that every command
/// is carried out, where the keys show, and the rows of Customize's Shortcut Keys while one is recorded.
/// Which key is for which command, and what may be recorded, is the core's (its own tests).
/// </summary>
public class ShortcutKeysTests
{
    // ---- reading a press ----

    private static PressedKey? Read(int key, uint character = 0, bool ctrl = false, bool windows = false, bool alt = false, bool shift = false, bool altGr = false) =>
        KeyPresses.Of(key, character, ctrl, windows, alt, shift, altGr);

    [Fact]
    public void A_key_is_what_it_types_alone_or_its_name()
    {
        Assert.Equal(new PressedKey("K", Ctrl: true, Shift: true), Read('K', 'K', ctrl: true, shift: true));
        Assert.Equal(new PressedKey("1", Shift: true), Read('1', '1', shift: true)); // not "!"
        Assert.Equal(new PressedKey(",", Ctrl: true), Read(0xBC, ',', ctrl: true));
        Assert.Equal(new PressedKey("Ö"), Read(0xC0, 'Ö'));
        Assert.Equal(new PressedKey("Space"), Read(0x20, ' '));
        Assert.Equal(new PressedKey("Backspace"), Read(0x08, 8));
        Assert.Equal(new PressedKey("Escape"), Read(0x1B, 27));
        Assert.Equal(new PressedKey("Left", Alt: true), Read(0x25, alt: true));
        Assert.Equal(new PressedKey("F1"), Read(0x70));
        Assert.Equal(new PressedKey("F24"), Read(0x87));
        Assert.Equal(new PressedKey("F4", Alt: true), Read(0x73, alt: true));
    }

    [Fact]
    public void Keys_to_hold_dead_keys_and_input_methods_are_no_keys_of_their_own()
    {
        foreach (var held in new[] { 0x10, 0x11, 0x12, 0x14, 0x5B, 0x5C, 0x90, 0xA0, 0xA1, 0xA2, 0xA3, 0xA4, 0xA5 })
        {
            var press = Read(held);
            Assert.Equal("Shift", press!.Key);
            Assert.True(KeyPresses.IsHeldAlone(press));
        }

        Assert.Equal(string.Empty, Read(0xDC, 0x8000005E)!.Key); // a dead key: ^ on a German keyboard
        Assert.Equal(string.Empty, Read('Q', 'Q', ctrl: true, alt: true, altGr: true)!.Key); // AltGr+Q types @
        Assert.Equal(string.Empty, Read(0xFF)!.Key);
        Assert.Null(Read(KeyPresses.InputMethod));
    }

    [Fact]
    public void Keys_with_something_held_are_seen_before_the_control_and_the_others_after_it()
    {
        foreach (var first in new[] { new PressedKey("K", Ctrl: true), new("Left", Alt: true), new("F5"), new("F12", Shift: true), new("Right", Shift: true), new("Up", Shift: true) })
        {
            Assert.True(KeyPresses.IsSeenFirst(first), first.Key);
        }

        foreach (var after in new[] { new PressedKey("Space"), new("Escape"), new("K"), new("K", Shift: true), new("F"), new("Left"), new("Fr") })
        {
            Assert.False(KeyPresses.IsSeenFirst(after), after.Key);
        }
    }

    // ---- acting on one ----

    private sealed class Window : IShortcutWindow
    {
        public List<string> Done { get; } = [];

        public bool Can { get; set; } = true;

        private bool Do(string what)
        {
            Done.Add(what);
            return Can;
        }

        public bool ToggleNowPlaying() => Do("now playing");

        public bool ShowNowPlaying(bool queue) => Do(queue ? "queue" : "lyrics");

        public bool ToggleMiniPlayer() => Do("mini player");

        public bool RefreshPage() => Do("refresh");

        public bool OpenPlace(string place) => Do(place);

        public bool OpenSearch() => Do("search");

        public bool GoBack() => Do("back");
    }

    [Fact]
    public void Every_command_is_carried_out()
    {
        using var h = new AppHarness().Started();
        h.Emit(
            new CoreEvent.NowPlaying(new NowPlayingInfo(4, new TrackRef.Library(1), "/a.flac", "Harbour Lights", "Glass Harbour", null, 184_000, null, null)),
            new CoreEvent.Playback(PlaybackState.Initial with { Version = 4, Status = PlaybackStatus.Playing }));
        var window = new Window();
        foreach (var command in Enum.GetValues<ShortcutCommand>())
        {
            var before = h.Core.Sent.Count + window.Done.Count;
            var can = command is not (ShortcutCommand.Translations or ShortcutCommand.Like);
            Assert.True(ShortcutActions.Do(command, h.App, window) || !can, $"{command} did nothing");
            Assert.True(h.Core.Sent.Count + window.Done.Count > before || !can, $"{command} asked for nothing");
        }

        Assert.Equal(
            ["now playing", "lyrics", "queue", "mini player", "refresh", "home", "foryou", "albums", "artists", "songs", "playlists", "favorites", "downloads", "search", "sources", "settings", "back"],
            window.Done);
        Assert.Contains(h.Core.Sent, c => c is CoreCommand.Stop);
        Assert.Contains(h.Core.Sent, c => c is CoreCommand.SetSettings { Settings.DesktopLyrics: true });
    }

    [Fact]
    public void A_command_with_nothing_to_do_leaves_the_key()
    {
        using var h = new AppHarness().Started();
        var window = new Window { Can = false };
        Assert.False(ShortcutActions.Do(ShortcutCommand.Back, h.App, window));
        Assert.False(ShortcutActions.Do(ShortcutCommand.PlayPause, h.App, window)); // nothing plays
        Assert.False(ShortcutActions.Do(ShortcutCommand.Translations, h.App, window)); // no song with one
        Assert.True(ShortcutActions.GoesOn(ShortcutCommand.VolumeUp) && ShortcutActions.GoesOn(ShortcutCommand.SkipBack));
        Assert.False(ShortcutActions.GoesOn(ShortcutCommand.PlayPause) || ShortcutActions.GoesOn(ShortcutCommand.Next));
    }

    // ---- where they show ----

    private static ShortcutChord Chord(params string[] caps) => new(string.Join("+", caps), caps, false);

    private static Shortcut Key(ShortcutCommand command, bool changed, params ShortcutChord[] chords) => new(command, ShortcutGroup.Playback, chords, changed);

    [Fact]
    public void Settings_and_the_menu_show_the_keys_the_look_lists()
    {
        using var h = new AppHarness().Started();
        var page = h.App.CreateSettings(_ => null);
        page.Activate();
        h.Emit(new CoreEvent.Look(LookState.Default with
        {
            Version = 7,
            Shortcuts =
            [
                Key(ShortcutCommand.PlayPause, false, Chord("Space"), Chord("Ctrl", "P")),
                Key(ShortcutCommand.Like, false),
                Key(ShortcutCommand.MiniPlayer, true, Chord("Ctrl", "Shift", "M")),
            ],
        }));

        // The commands with a key, each with its first; Space is a word.
        Assert.Equal([("Key_Space", "Shortcut_PlayPause"), ("Ctrl+Shift+M", "Shortcut_MiniPlayer")], page.Shortcuts.Select(s => (s.Keys, s.Action)));
        Assert.Equal("Ctrl+Shift+M", KeyboardShortcuts.MenuText(h.App.Look, ShortcutCommand.MiniPlayer, h.S.L));
        Assert.Equal(string.Empty, KeyboardShortcuts.MenuText(h.App.Look, ShortcutCommand.Like, h.S.L));
        Assert.Equal(string.Empty, KeyboardShortcuts.MenuText(h.App.Look, ShortcutCommand.Refresh, h.S.L));
    }

    // ---- recording one ----

    private const string Plugin = "org.jellyfesh.customize";

    private const string Schema = """
        { "type": "object", "properties": {
          "corners": { "type": "number", "title": "Corners", "minimum": 0, "maximum": 2, "multipleOf": 0.05, "default": 1 },
          "shortcut_like": { "type": "string", "format": "shortcut", "x-jf-command": "like", "title": "Add to Favourites", "default": "", "x-jf-group": "Shortcut Keys" },
          "shortcut_stop": { "type": "string", "format": "shortcut", "x-jf-command": "stop", "title": "Stop", "default": "", "x-jf-group": "Shortcut Keys" },
          "shortcut_other": { "type": "string", "format": "shortcut", "x-jf-command": "other", "title": "Not on Windows", "default": "", "x-jf-group": "Shortcut Keys" } } }
        """;

    private static readonly ShortcutChord CtrlK = Chord("Ctrl", "K");

    /// <summary>Customize's form with its two rows here; Stop has Ctrl+K while the settings say so.</summary>
    private static PluginViewModel Form(AppHarness h) => Page(h).Form;

    private static (SettingsViewModel Page, PluginViewModel Form) Page(AppHarness h)
    {
        h.Core.ShortcutRows = (_, settings) =>
        [
            new("shortcut_like", settings.Contains("shortcut_like") ? Key(ShortcutCommand.Like, true, CtrlK) : Key(ShortcutCommand.Like, false)),
            new("shortcut_stop", settings.Contains("shortcut_stop\":\"None") ? Key(ShortcutCommand.Stop, true) : Key(ShortcutCommand.Stop, false, CtrlK)),
        ];
        var page = h.App.CreateSettings(_ => null);
        page.Activate();
        h.Emit(new CoreEvent.Sources(SourcesState.Initial with
        {
            Version = 3,
            Plugins = [new(Plugin, "Customize", "0.1.2", "Jellyfesh", PluginBadge.Official, false, ["appearance"], [], true, null, Schema, "{}", null, Kind: PluginKind.Extension, RequiresPro: true)],
        }));
        return (page, Assert.Single(page.Extensions).Plugin);
    }

    private static ShortcutField Row(PluginViewModel form, string setting) => form.Form!.Fields.Single(f => f.Name == setting).Shortcut!;

    [Fact]
    public void A_row_shows_its_keys_and_one_the_core_has_no_row_for_is_not_shown()
    {
        using var h = new AppHarness(English.Instance).Started();
        var form = Form(h);
        var (like, stop) = (Row(form, "shortcut_like"), Row(form, "shortcut_stop"));
        Assert.False(Row(form, "shortcut_other").IsShown);
        Assert.True(like is { IsShown: true, ShowsNoKey: true, ShowsKeys: false, CanReset: false, Note: null });
        Assert.True(stop is { IsShown: true, ShowsNoKey: false, ShowsKeys: true });
        Assert.Equal(["Ctrl", "K"], Assert.Single(stop.Chords));
        Assert.Equal(("No Key", "Ctrl+K"), (like.KeysText, stop.KeysText));
        Assert.True(form.Form!.Fields[1].StartsGroup);
    }

    [Fact]
    public void A_key_pressed_while_a_row_listens_goes_to_the_core_and_its_changes_are_tried()
    {
        using var h = new AppHarness(English.Instance).Started();
        var form = Form(h);
        var like = Row(form, "shortcut_like");
        var press = new PressedKey("K", Ctrl: true);

        like.ListenCommand.Execute(null);
        Assert.True(like.IsListening && h.S.Recorder.IsListening);
        Assert.Equal(("Press the keys…", "Esc cancels, Backspace removes the key."), (like.KeysText, like.Note));

        // Only keys to hold are down: it goes on listening.
        h.Core.ShortcutAnswers = (_, _, _) => new ShortcutAnswer.Waiting();
        h.S.Recorder.Press(new PressedKey("Shift", Ctrl: true));
        Assert.True(like.IsListening);

        h.Core.ShortcutAnswers = (_, _, _) => new ShortcutAnswer.Done([new("shortcut_like", "Ctrl+K")]);
        h.S.Recorder.Press(press);
        Assert.Equal(("{\"corners\":1}", ShortcutCommand.Like, new ShortcutChoice.Press(press)), h.Core.ShortcutChoices[^1]);
        Assert.False(like.IsListening || h.S.Recorder.IsListening);
        Assert.Null(like.Note);
        Assert.Equal("{\"corners\":1,\"shortcut_like\":\"Ctrl\\u002BK\"}", h.Core.LastSent<CoreCommand.TryPluginSettings>().SettingsJson);
        Assert.True(like is { HasKey: true, CanReset: true });

        // Use Default, which the core answers too.
        h.Core.ShortcutAnswers = (_, _, _) => new ShortcutAnswer.Done([new("shortcut_like", "")]);
        like.ResetCommand.Execute(null);
        Assert.IsType<ShortcutChoice.Reset>(h.Core.ShortcutChoices[^1].Choice);
        Assert.Equal("{\"corners\":1}", h.Core.LastSent<CoreCommand.TryPluginSettings>().SettingsJson);
        Assert.False(like.HasKey);
    }

    [Fact]
    public void A_key_another_command_has_is_replaced_only_when_the_person_says_so()
    {
        using var h = new AppHarness(English.Instance).Started();
        var form = Form(h);
        var (like, stop) = (Row(form, "shortcut_like"), Row(form, "shortcut_stop"));
        h.Core.ShortcutAnswers = (_, _, _) => new ShortcutAnswer.InUse(CtrlK, ShortcutCommand.Stop, [new("shortcut_like", "Ctrl+K"), new("shortcut_stop", "None")]);
        var tries = h.Core.Sent.Count;

        like.ListenCommand.Execute(null);
        h.S.Recorder.Press(new PressedKey("K", Ctrl: true));
        Assert.False(like.IsListening);
        Assert.True(like.OffersReplace);
        Assert.Equal("Ctrl+K is used for Stop.", like.Note); // the title of the other command's setting
        like.CancelCommand.Execute(null);
        Assert.True(like is { OffersReplace: false, Note: null });
        Assert.Equal(tries, h.Core.Sent.Count);

        like.ListenCommand.Execute(null);
        h.S.Recorder.Press(new PressedKey("K", Ctrl: true));
        like.ReplaceCommand.Execute(null);

        // Both changes in one try; the other row shows that its key is gone.
        Assert.Equal(tries + 1, h.Core.Sent.Count);
        Assert.Equal("{\"corners\":1,\"shortcut_like\":\"Ctrl\\u002BK\",\"shortcut_stop\":\"None\"}", h.Core.LastSent<CoreCommand.TryPluginSettings>().SettingsJson);
        Assert.True(like.HasKey);
        Assert.True(stop.ShowsNoKey);
    }

    [Fact]
    public void A_key_it_cannot_have_says_why_and_it_goes_on_listening()
    {
        using var h = new AppHarness(English.Instance).Started();
        var like = Row(Form(h), "shortcut_like");
        like.ListenCommand.Execute(null);
        foreach (var (reason, words) in new[]
                 {
                     (ShortcutRefusal.TextEditing, "Ctrl+K is for editing text."), (ShortcutRefusal.Navigation, "Ctrl+K is for moving around in Jellyfesh."),
                     (ShortcutRefusal.System, "Your system uses Ctrl+K."), (ShortcutRefusal.App, "Jellyfesh uses Ctrl+K for something else."), (ShortcutRefusal.UnknownKey, "Jellyfesh can’t use this key."),
                 })
        {
            h.Core.ShortcutAnswers = (_, _, _) => new ShortcutAnswer.Refused(reason == ShortcutRefusal.UnknownKey ? null : CtrlK, reason);
            h.S.Recorder.Press(new PressedKey("K", Ctrl: true));
            Assert.Equal(words, like.Note);
            Assert.True(like.IsListening);
        }

        // Esc: it stops, with nothing changed.
        h.Core.ShortcutAnswers = (_, _, _) => new ShortcutAnswer.Cancelled();
        h.S.Recorder.Press(new PressedKey("Escape"));
        Assert.True(like is { IsListening: false, Note: null });
        Assert.DoesNotContain(h.Core.Sent, c => c is CoreCommand.TryPluginSettings);
    }

    [Fact]
    public void One_row_listens_at_a_time_and_a_click_elsewhere_stops_it()
    {
        using var h = new AppHarness(English.Instance).Started();
        var (page, form) = Page(h);
        var (like, stop) = (Row(form, "shortcut_like"), Row(form, "shortcut_stop"));
        like.ListenCommand.Execute(null);
        stop.ListenCommand.Execute(null);
        Assert.False(like.IsListening);
        Assert.Null(like.Note);
        Assert.True(stop.IsListening);
        h.S.Recorder.Stop();
        Assert.False(stop.IsListening || h.S.Recorder.IsListening);
        h.S.Recorder.Press(new PressedKey("K")); // nobody listens
        Assert.Empty(h.Core.ShortcutChoices);

        // Leaving the section or the page stops it too.
        like.ListenCommand.Execute(null);
        page.Leave();
        Assert.False(like.IsListening || h.S.Recorder.IsListening);
    }
}
