using Jellyfesh.Core;
using Jellyfesh.Interop;
using Jellyfesh.Tests.Support;
using Jellyfesh.ViewModels;
using Xunit;
using F = Jellyfesh.Ffi;

namespace Jellyfesh.Tests;

/// <summary>
/// Radio (ADR-0035; docs/ui.md "Radio"): the slice as the views show it (For You's card, the player
/// bar, More and the queue), the commands, the core's refusals in the app's words, the FFI mapping,
/// and AI Sorting's Not Sorted group.
/// </summary>
public class RadioTests
{
    [Fact]
    public void The_card_asks_for_liked_songs_then_starts_and_stops()
    {
        var l = English.Instance;
        Assert.Equal("Like a few songs, then start Radio.", RadioWords.Line(RadioState.Off, l));
        Assert.False(RadioWords.OffersStart(RadioState.Off));
        var ready = new RadioState(1, false, 3, false);
        Assert.Equal("Songs like your favourites, from your library and your sources.", RadioWords.Line(ready, l));
        Assert.True(RadioWords.OffersStart(ready));
        Assert.False(RadioWords.Playing(ready));
        var on = ready with { Version = 2, On = true };
        Assert.Equal("Playing from Radio", RadioWords.Line(on, l));
        Assert.False(RadioWords.OffersStart(on));
        Assert.True(RadioWords.Playing(on));
    }

    [Fact]
    public void Radio_follows_the_slice_and_sends_its_commands()
    {
        using var h = new AppHarness(English.Instance).Started();
        Assert.False(h.App.Radio.IsPlaying);
        h.Emit(new CoreEvent.Radio(new RadioState(4, true, 2, false)));
        Assert.True(h.App.Radio.IsPlaying);
        Assert.Equal("Playing from Radio", h.App.Radio.Line);
        h.Emit(new CoreEvent.Radio(new RadioState(3, false, 2, false))); // older: dropped
        Assert.True(h.App.Radio.IsPlaying);

        h.App.Radio.Stop();
        Assert.IsType<CoreCommand.StopRadio>(h.Core.Sent[^1]);
        h.App.Radio.Start();
        Assert.IsType<CoreCommand.StartRadio>(h.Core.Sent[^1]);
    }

    [Fact]
    public void The_cores_refusals_read_in_the_apps_words()
    {
        using var h = new AppHarness(English.Instance).Started();
        h.App.Radio.Start();
        h.Emit(new CoreEvent.CommandFailed((ulong)h.Core.Sent.Count, "Like a few songs, then start Radio."));
        var notice = Assert.Single(h.App.Notifications.Items);
        Assert.Equal(("Radio", "Like a few songs, then start Radio."), (notice.Title, notice.Message));

        h.App.Radio.Start();
        h.Emit(new CoreEvent.CommandFailed((ulong)h.Core.Sent.Count, "You're offline, and none of your liked songs is on this device."));
        Assert.Equal("You're offline, and none of your liked songs is on this device.", h.App.Notifications.Items[^1].Message);
        Assert.Null(RadioWords.Refusal("the queue is empty", English.Instance));
    }

    [Fact]
    public void The_slice_event_and_commands_map_through_the_ffi()
    {
        var e = Assert.IsType<CoreEvent.Radio>(FfiMapping.ToModel(new F.Event.Radio(new F.RadioSnapshot(5, true, 7, true))));
        Assert.Equal(new RadioState(5, true, 7, true), e.State);
        Assert.IsType<F.Command.StartRadio>(FfiMapping.ToFfi(new CoreCommand.StartRadio()));
        Assert.IsType<F.Command.StopRadio>(FfiMapping.ToFfi(new CoreCommand.StopRadio()));
    }

    [Fact]
    public void Songs_kept_out_of_ai_are_not_sorted_and_say_why()
    {
        var l = English.Instance;
        var group = new SongGroup("not-sorted", "Spotify", [new GroupedSong(0, new TrackRef.Library(1), 1, GroupBasis.Source, 1f)]);
        foreach (var by in new[] { GroupBy.Language, GroupBy.Singer, GroupBy.Style, GroupBy.Mood })
        {
            Assert.Equal("Not Sorted", GroupWords.Name(by, group, l));
        }

        Assert.Equal("Spotify doesn't allow its songs to be used with AI.", GroupWords.Reason(group, l));
        Assert.Null(GroupWords.Reason(new SongGroup("ja", null, []), l));
    }
}
