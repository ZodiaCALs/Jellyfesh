using Jellyfesh.Core;
using Jellyfesh.Tests.Support;
using Jellyfesh.ViewModels;
using Xunit;

namespace Jellyfesh.Tests;

/// <summary>
/// v0.2.0: On-Device Models (docs/models.md), where the model of AI Lyrics and of AI Sorting is chosen: what a row says of a
/// model, what choosing one asks and sends, and that the rows stay while a download goes on. Which models there are, which
/// suits this PC and which is used are the core's.
/// </summary>
public sealed class ModelsTests
{
    private const string AiLyrics = "org.jellyfesh.ai-lyrics";
    private const string AiSorting = "org.jellyfesh.ai-sorting";

    private static SpeechModel Model(string id, string name, ulong bytes, SpeechModelStatus state, ModelFacts facts) => new(id, name, bytes, state) { Facts = facts };

    private static readonly SpeechModel Base = Model("base", "Base", 147_951_465, new SpeechModelStatus.Ready(), new ModelFacts(Note: ModelNote.Quick, MemoryBytes: 388_000_000, Languages: 99, InUse: true));
    private static readonly SpeechModel English_ = Model("base-en", "Base English", 147_964_211, new SpeechModelStatus.NotDownloaded(), new ModelFacts(Note: ModelNote.QuickEnglish, MemoryBytes: 388_000_000, Languages: 1, Language: "en"));
    private static readonly SpeechModel Small = Model("small-q8", "Small Compact", 190_000_000, new SpeechModelStatus.NotDownloaded(), new ModelFacts(KeptBytes: 76_000_000, Note: ModelNote.Light, MemoryBytes: 650_000_000, Languages: 99, Recommended: true));

    private static PluginInfo Plugin(string id, params string[] capabilities) =>
        new(id, id, "1.0.0", "Jellyfesh", PluginBadge.Official, false, capabilities, [], true, null, "{}", "{}", null, Kind: PluginKind.Extension);

    private static (AppHarness H, SettingsViewModel Settings) App(IReadOnlyList<SpeechModel> speech, IReadOnlyList<TextModelState>? text = null)
    {
        var h = new AppHarness(English.Instance);
        h.Core.State = CoreSnapshot.Initial with
        {
            Sources = new SourcesState(1, [Plugin(AiLyrics, "make_lyrics"), Plugin(AiSorting, "sort_songs")], [], false),
            AiLyrics = AiLyricsState.Initial with { Version = 1, Models = speech },
            AiSorting = AiSortingState.Initial with { Version = 1, Plugin = AiSorting, Models = text ?? [] },
        };
        h.Started();
        var settings = h.App.CreateSettings(_ => null);
        settings.Activate();
        return (h, settings);
    }

    [Fact]
    public void A_row_says_what_a_model_is_good_at_and_needs()
    {
        var (h, settings) = App([Base, English_, Small]);
        using var _ = h;
        var extension = settings.Extensions[0];
        Assert.Equal("Larger models recognise singing better and take longer.", extension.ModelsText);
        var (used, english, small) = (extension.Models[0], extension.Models[1], extension.Models[2]);
        Assert.Equal(("Base · 148 MB", "Quick, for a phone or an older computer.", "99 languages · needs 388 MB of memory", "Ready"), (used.Title, used.NoteText, used.NeedsText, used.Status));
        Assert.True(used is { IsInUse: true, CanChoose: true, CanDelete: true, CanDownload: false, IsRecommended: false });
        Assert.Equal(("English only · needs 388 MB of memory", ""), (english.NeedsText, english.Status));
        Assert.True(english is { IsInUse: false, CanDownload: true, CanDelete: false });

        // An interrupted download goes on from where it stopped, or goes with Delete….
        Assert.Equal("Stopped at 40%", small.Status);
        Assert.True(small is { IsRecommended: true, CanDownload: true, CanDelete: true });
        Assert.Equal("Small Compact · 190 MB. Recommended for this device. More exact than Base, and light enough for a phone. 99 languages · needs 650 MB of memory. Stopped at 40%", small.AccessibleName);
    }

    [Fact]
    public void Every_note_has_its_line()
    {
        var notes = Enum.GetValues<ModelNote>();
        var l = English.Instance;
        Assert.Equal(notes.Length, notes.Select(n => l.Get($"Models_Note_{n}")).Distinct().Count());
        Assert.DoesNotContain(notes, n => l.Get($"Models_Note_{n}").StartsWith("Models_", StringComparison.Ordinal));
    }

    [Theory]
    [InlineData(true)]
    [InlineData(false)]
    public async Task Choosing_one_that_is_not_here_asks_whether_to_download_it(bool agrees)
    {
        var (h, settings) = App([Base, English_, Small]);
        using var _ = h;
        h.Platform.Confirm = agrees;
        var models = settings.Extensions[0].Models;
        await models[0].ChooseCommand.ExecuteAsync(null); // it is the one in use
        Assert.Empty(h.Platform.Asked);
        await models[2].ChooseCommand.ExecuteAsync(null);
        Assert.Equal(("Download the Small Compact Model?", "190 MB. Base is used until it is ready.", "Download"), Assert.Single(h.Platform.Asked));
        Assert.Equal(agrees ? [new CoreCommand.ChooseSpeechModel("small-q8")] : [], h.Core.Sent.Where(c => c is CoreCommand.ChooseSpeechModel));
        Assert.False(models[2].IsInUse); // the mark moves when the core has
    }

    [Fact]
    public async Task One_that_is_here_or_on_its_way_is_chosen_at_once_and_the_first_says_that_it_is_downloaded_once()
    {
        var (h, settings) = App([Base with { State = new SpeechModelStatus.NotDownloaded() }, English_ with { State = new SpeechModelStatus.Ready() }, Small with { State = new SpeechModelStatus.Downloading(0.35f) }]);
        using var _ = h;
        var models = settings.Extensions[0].Models;
        await models[1].ChooseCommand.ExecuteAsync(null);
        await models[2].ChooseCommand.ExecuteAsync(null);
        Assert.Equal([new CoreCommand.ChooseSpeechModel("base-en"), new CoreCommand.ChooseSpeechModel("small-q8")], h.Core.Sent.TakeLast(2));
        Assert.Empty(h.Platform.Asked);
        Assert.Equal("Downloading… 35%", models[2].Status);

        h.Emit(new CoreEvent.AiLyrics(AiLyricsState.Initial with { Version = 2, Models = [Base with { State = new SpeechModelStatus.NotDownloaded() }, English_, Small] }));
        await models[1].ChooseCommand.ExecuteAsync(null);
        Assert.Equal("148 MB, downloaded once.", Assert.Single(h.Platform.Asked).Body); // the one in use is not here either
    }

    [Fact]
    public void The_rows_stay_while_a_download_goes_on_and_say_what_comes_next()
    {
        var (h, settings) = App([Base, English_, Small]);
        using var _ = h;
        var models = settings.Extensions[0].Models;
        var rows = models.ToArray();
        var changes = 0;
        models.CollectionChanged += (_, _) => changes++;
        h.Emit(new CoreEvent.AiLyrics(AiLyricsState.Initial with { Version = 2, Models = [Base, English_, Small with { State = new SpeechModelStatus.Downloading(0.41f), Facts = Small.Facts with { Next = true, KeptBytes = 0 } }] }));
        Assert.Equal(0, changes); // no row goes from under the focus
        Assert.Same(rows[2], models[2]);
        Assert.True(models[2] is { IsNext: true, IsInUse: false, IsDownloading: true });
        Assert.EndsWith("Downloading… 41%. Used when it is ready", models[2].AccessibleName, StringComparison.Ordinal);

        // A failure has a line of its own, in the core's words.
        h.Emit(new CoreEvent.AiLyrics(AiLyricsState.Initial with { Version = 3, Models = [Base, English_, Small with { State = new SpeechModelStatus.Failed("The disk is full.") }] }));
        Assert.Equal(("The disk is full.", ""), (models[2].FailureText, models[2].Progressing));
        Assert.True(models[2] is { CanDownload: true, CanDelete: true });

        h.Emit(new CoreEvent.AiLyrics(AiLyricsState.Initial with { Version = 4, Models = [Base] }));
        Assert.Equal(["base"], models.Select(m => m.Id));
    }

    [Fact]
    public async Task Text_models_are_chosen_like_speech_models_and_a_plugin_that_chooses_its_own_shows_no_marks()
    {
        var facts = new ModelFacts(Note: ModelNote.Texts, MemoryBytes: 240_000_000, Languages: 12);
        var (h, settings) = App([Base with { Facts = Base.Facts with { InUse = false } }], [new TextModelState("granite", "Granite Multilingual", 70_000_000, new TextModelStatus.Ready()) { Facts = facts with { InUse = true } }, new TextModelState("other", "Other", 90_000_000, new TextModelStatus.NotDownloaded()) { Facts = facts }]);
        using var _ = h;
        Assert.False(settings.Extensions[0].Models[0].CanChoose); // no model of AI Lyrics has the mark
        await settings.Extensions[0].Models[0].ChooseCommand.ExecuteAsync(null);

        var sorting = settings.Extensions[1];
        Assert.Equal("The text model reads titles and lyrics, for Mood and for guessed styles.", sorting.ModelsText);
        Assert.Equal("Small and quick, for moods and guessed styles.", sorting.Models[0].NoteText);
        await sorting.Models[1].ChooseCommand.ExecuteAsync(null);
        Assert.Equal([new CoreCommand.ChooseTextModel("other")], h.Core.Sent.Where(c => c is CoreCommand.ChooseTextModel or CoreCommand.ChooseSpeechModel));
    }
}
