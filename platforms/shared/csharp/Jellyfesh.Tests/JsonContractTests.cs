using System.Collections.Generic;
using System.Text.Json;
using System.Text.Json.Serialization.Metadata;
using Jellyfesh.Ffi;
using Xunit;

namespace Jellyfesh.Tests;

/// <summary>Jellyfesh.Ffi's records read and write tests/contract/ffi-types.json unchanged.</summary>
public class JsonContractTests
{
    [Fact]
    public void EverySampleRoundTrips()
    {
        using JsonDocument contract = Contract.Read("ffi-types.json");
        Assert.Equal(1, contract.RootElement.GetProperty("version").GetInt32());
        var seen = new HashSet<string>();
        int count = 0;
        foreach (JsonElement sample in contract.RootElement.GetProperty("samples").EnumerateArray())
        {
            string name = sample.GetProperty("name").GetString()!;
            JsonElement json = sample.GetProperty("json");
            string written = name switch
            {
                "CoreConfig" => RoundTrip(json, JellyfeshJsonContext.Default.CoreConfig),
                "Command" => RoundTrip(json, JellyfeshJsonContext.Default.Command),
                "Event" => RoundTrip(json, JellyfeshJsonContext.Default.Event),
                "Snapshot" => RoundTrip(json, JellyfeshJsonContext.Default.Snapshot),
                "TrackRef" => RoundTrip(json, JellyfeshJsonContext.Default.TrackRef),
                "TrackQuery" => RoundTrip(json, JellyfeshJsonContext.Default.TrackQuery),
                "Track" => RoundTrip(json, JellyfeshJsonContext.Default.Track),
                "Album" => RoundTrip(json, JellyfeshJsonContext.Default.Album),
                "Artist" => RoundTrip(json, JellyfeshJsonContext.Default.Artist),
                "SearchResults" => RoundTrip(json, JellyfeshJsonContext.Default.SearchResults),
                "LibraryStats" => RoundTrip(json, JellyfeshJsonContext.Default.LibraryStats),
                "LibraryRevisions" => RoundTrip(json, JellyfeshJsonContext.Default.LibraryRevisions),
                "TrackRow" => RoundTrip(json, JellyfeshJsonContext.Default.TrackRow),
                "PlaylistSummary" => RoundTrip(json, JellyfeshJsonContext.Default.PlaylistSummary),
                "PlaylistEntry" => RoundTrip(json, JellyfeshJsonContext.Default.PlaylistEntry),
                "QueueItem" => RoundTrip(json, JellyfeshJsonContext.Default.QueueItem),
                "HistoryEntry" => RoundTrip(json, JellyfeshJsonContext.Default.HistoryEntry),
                "DeviceInfo" => RoundTrip(json, JellyfeshJsonContext.Default.DeviceInfo),
                "EqPreset" => RoundTrip(json, JellyfeshJsonContext.Default.EqPreset),
                "DownloadTemplate" => RoundTrip(json, JellyfeshJsonContext.Default.DownloadTemplate),
                "TemplateEdit" => RoundTrip(json, JellyfeshJsonContext.Default.TemplateEdit),
                "ShortcutRow" => RoundTrip(json, JellyfeshJsonContext.Default.ShortcutRow),
                "ShortcutChoice" => RoundTrip(json, JellyfeshJsonContext.Default.ShortcutChoice),
                "ShortcutAnswer" => RoundTrip(json, JellyfeshJsonContext.Default.ShortcutAnswer),
                _ => throw new Xunit.Sdk.XunitException($"no C# type for sample {name}"),
            };
            using JsonDocument back = JsonDocument.Parse(written);
            Assert.True(Contract.Same(json, back.RootElement), $"{name} changed:\n{json.GetRawText()}\n{written}");
            seen.Add(name);
            count++;
        }
        Assert.True(count > 100, $"only {count} samples");
        Assert.Equal(23, seen.Count);
    }

    [Fact]
    public void VariantNamesAndRenamedFields()
    {
        string json = JsonSerializer.Serialize<Command>(new Command.SetRepeat(RepeatMode.One), JellyfeshJsonContext.Default.Command);
        Assert.Equal("""{"type":"SetRepeat","mode":"One"}""", json);
        Event ev = JsonSerializer.Deserialize("""{"type":"CommandFailed","id":3,"error":"nothing to play"}""", JellyfeshJsonContext.Default.Event)!;
        Assert.Equal(new Event.CommandFailed(3, "nothing to play"), ev);
        Collection tracks = JsonSerializer.Deserialize("""{"type":"Tracks","tracks":[{"type":"Library","id":1}]}""", JellyfeshJsonContext.Default.Collection)!;
        Assert.Equal(new TrackRef.Library(1), Assert.IsType<Collection.Tracks>(tracks).Value[0]);
        // The name picker (ADR-0034 §1): a part's own field is Value in C#.
        string add = JsonSerializer.Serialize<TemplateEdit>(new TemplateEdit.Add(new TemplatePart.Field(TemplateField.AlbumArtist)), JellyfeshJsonContext.Default.TemplateEdit);
        Assert.Equal("""{"type":"Add","part":{"type":"Field","field":"AlbumArtist"}}""", add);
        Assert.Equal("""{"type":"Move","from":2,"to":0}""", JsonSerializer.Serialize<TemplateEdit>(new TemplateEdit.Move(2, 0), JellyfeshJsonContext.Default.TemplateEdit));
        // Refresh (ADR-0044): the fields a nested record's name takes are renamed in C#.
        string home = JsonSerializer.Serialize<Command>(new Command.Refresh(new RefreshPage.Home(true)), JellyfeshJsonContext.Default.Command);
        Assert.Equal("""{"type":"Refresh","page":{"type":"Home","for_you":true}}""", home);
        string discover = JsonSerializer.Serialize<Command>(new Command.Refresh(new RefreshPage.Discover("library")), JellyfeshJsonContext.Default.Command);
        Assert.Equal("""{"type":"Refresh","page":{"type":"Discover","source":"library"}}""", discover);
        Event refreshed = JsonSerializer.Deserialize("""{"type":"Refreshed","request":7,"error":"it did not answer"}""", JellyfeshJsonContext.Default.Event)!;
        Assert.Equal(new Event.Refreshed(7, "it did not answer"), refreshed);
        Event loading = JsonSerializer.Deserialize("""{"type":"CollectionLoading","update":{"request":8,"loaded":200,"total":null,"limit":5000,"done":false,"capped":false}}""", JellyfeshJsonContext.Default.Event)!;
        Assert.Equal(200u, Assert.IsType<Event.CollectionLoading>(loading).Update.Loaded);
        Assert.Null(((Event.CollectionLoading)loading).Update.Notice);
        // What a list waits for (v0.1.2, ADR-0053).
        Event waiting = JsonSerializer.Deserialize("""{"type":"CollectionLoading","update":{"request":8,"loaded":340,"total":1200,"limit":5000,"done":false,"capped":false,"notice":{"type":"Busy","service":"Example Source"}}}""", JellyfeshJsonContext.Default.Event)!;
        Assert.Equal(new ListNotice.Busy("Example Source"), Assert.IsType<Event.CollectionLoading>(waiting).Update.Notice);
        // Trying looks (ADR-0046).
        Assert.Equal("""{"type":"KeepTrial"}""", JsonSerializer.Serialize<Command>(new Command.KeepTrial(), JellyfeshJsonContext.Default.Command));
        string tried = JsonSerializer.Serialize<Command>(new Command.TryPluginSettings("org.jellyfesh.customize", "{}"), JellyfeshJsonContext.Default.Command);
        Assert.Equal("""{"type":"TryPluginSettings","id":"org.jellyfesh.customize","settings_json":"{}"}""", tried);
        Event trial = JsonSerializer.Deserialize("""{"type":"Trial","snapshot":{"version":2,"active":true,"changes":["Theme","Plugin"],"plugin":"org.jellyfesh.customize","plugin_settings_json":"{}","needs_pro":true,"keeping":false}}""", JellyfeshJsonContext.Default.Event)!;
        TrialSnapshot snapshot = Assert.IsType<Event.Trial>(trial).Snapshot;
        Assert.Equal(new[] { TrialChange.Theme, TrialChange.Plugin }, snapshot.Changes);
        Assert.True(snapshot.NeedsPro && !snapshot.Keeping);
    }

    private static string RoundTrip<T>(JsonElement json, JsonTypeInfo<T> info)
    {
        T value = json.Deserialize(info)!;
        Assert.NotNull(value);
        return JsonSerializer.Serialize(value, info);
    }
}
