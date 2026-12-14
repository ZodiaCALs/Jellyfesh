using Jellyfesh.Core;
using Jellyfesh.Tests.Support;
using Jellyfesh.ViewModels;
using Xunit;

namespace Jellyfesh.Tests;

/// <summary>
/// The Download sheet (ADR-0041): Download asks first while Ask Each Time is on, the sheet starts from Settings ›
/// Downloads, its choices go with that download, and Don't Ask Again holds Use These Settings Next Time.
/// </summary>
public class DownloadSheetTests
{
    private static readonly DownloadTarget Album = new DownloadTarget.Collection("org.jellyfin", "a1", ItemKind.Album);

    private static AppHarness Harness(DownloadSettings? downloads = null)
    {
        var h = new AppHarness(English.Instance);
        h.Core.State = CoreSnapshot.Initial with
        {
            Settings = AppSettings.Default with { Downloads = downloads ?? DownloadSettings.Default },
            Downloads = DownloadsState.Initial with { Folder = "C:\\Users\\ann\\Music\\Jellyfesh" },
        };
        h.Started();
        return h;
    }

    [Fact]
    public void Download_asks_first_and_sends_the_sheets_choices()
    {
        Assert.True(DownloadSettings.Default.AskEachTime);
        using var h = Harness();
        h.Platform.InDownloadSheet = sheet =>
        {
            sheet.QualityIndex = 1; // High
            sheet.SaveCoverImage = true;
        };
        DownloadActions.DownloadAsync(h.S, Album, "Night Swim").GetAwaiter().GetResult();
        var shown = Assert.Single(h.Platform.DownloadSheets);
        Assert.Equal("Download “Night Swim”", shown.Title);
        Assert.Equal("C:\\Users\\ann\\Music\\Jellyfesh", shown.Folder);
        Assert.Equal(
            new CoreCommand.Download(Album, DownloadChoices.From(DownloadSettings.Default) with { Quality = DownloadQuality.High, SaveCoverImage = true }),
            h.Core.Sent[^1]);
    }

    [Fact]
    public void Without_Ask_Each_Time_Download_goes_at_once_and_Cancel_sends_nothing()
    {
        using (var h = Harness(DownloadSettings.Default with { AskEachTime = false }))
        {
            DownloadActions.DownloadAsync(h.S, Album, "Night Swim").GetAwaiter().GetResult();
            Assert.Empty(h.Platform.DownloadSheets);
            Assert.Equal(new CoreCommand.Download(Album), h.Core.Sent[^1]);
        }

        using var cancelled = Harness();
        cancelled.Platform.DownloadSheetAnswer = false;
        var before = cancelled.Core.Sent.Count;
        DownloadActions.DownloadAsync(cancelled.S, Album, "Night Swim").GetAwaiter().GetResult();
        Assert.Single(cancelled.Platform.DownloadSheets);
        Assert.Equal(before, cancelled.Core.Sent.Count);
    }

    [Fact]
    public void The_sheet_starts_from_the_settings_and_greys_the_tags_while_they_change_nothing()
    {
        using var h = Harness();
        var settings = DownloadSettings.Default with { SaveLrcFiles = true, Tags = DownloadTags.All with { Genre = false } };
        var sheet = new DownloadSheetViewModel(h.S, Album, "Night Swim", settings, "/music/Jellyfesh");
        Assert.Equal(DownloadChoices.From(settings), sheet.Choices);
        Assert.Equal(DownloadQuality.Original, sheet.Quality);
        Assert.True(sheet.IsOriginal);
        Assert.False(sheet.TagsApply); // an original without Add Missing Tags
        sheet.AddMissingTags = true;
        Assert.True(sheet.TagsApply);
        sheet.AddMissingTags = false;
        sheet.QualityIndex = 2; // Normal: a converted file takes the tags
        Assert.True(sheet.TagsApply);
        Assert.False(sheet.Choices.Tags.Genre);

        // Change…: a folder for this download only.
        h.Platform.Folder = "/media/usb/Music";
        sheet.ChangeFolderCommand.Execute(null);
        Assert.Equal("/media/usb/Music", sheet.Folder);
        Assert.Equal("/media/usb/Music", sheet.Choices.Folder);
    }

    [Fact]
    public void Dont_Ask_Again_holds_Use_These_Settings_Next_Time()
    {
        using var h = Harness();
        var sheet = new DownloadSheetViewModel(h.S, Album, "Night Swim", DownloadSettings.Default, "/music/Jellyfesh");
        Assert.False(sheet.UseNextTime);
        Assert.True(sheet.UseNextTimeEnabled);
        sheet.DontAskAgain = true;
        Assert.True(sheet.UseNextTime);
        Assert.False(sheet.UseNextTimeEnabled);
        Assert.True(sheet.Choices is { UseNextTime: true, DontAskAgain: true });
        // Unticked again, Use These Settings Next Time is as the person left it.
        sheet.DontAskAgain = false;
        Assert.False(sheet.UseNextTime);
        sheet.UseNextTime = true;
        sheet.DontAskAgain = true;
        sheet.DontAskAgain = false;
        Assert.True(sheet.UseNextTime);
    }
}
