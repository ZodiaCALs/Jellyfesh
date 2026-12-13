using Jellyfesh.Core;
using Jellyfesh.Tests.Support;
using Jellyfesh.ViewModels;
using Xunit;

namespace Jellyfesh.Tests;

/// <summary>Settings › Downloads (ADR-0025 §2, ADR-0034; docs/ui.md "Settings").</summary>
public class DownloadSettingsTests
{
    private const string Folder = @"C:\Users\ana\Music\Jellyfesh";

    [Fact]
    public void The_section_shows_the_settings_and_the_folder_in_use()
    {
        using var h = new AppHarness(English.Instance).Started();
        var downloads = new DownloadSettingsViewModel(h.S);
        downloads.Apply(
            AppSettings.Default with { Downloads = DownloadSettings.Default with { Quality = DownloadQuality.Normal, WifiOnly = false, AtOnce = 3 } },
            new DownloadsState(1, Folder, [], 1_500_000_000, null));

        Assert.Equal(Folder, downloads.Folder);
        Assert.Equal(2, downloads.QualityIndex);
        Assert.Equal("{album_artist}/{album}/{track} {title}", downloads.NameTemplate);
        Assert.Equal("Preview: Sample Artist/Night Swim/01 Lantern.flac", downloads.NamePreview);
        Assert.Equal((false, false, false, false, 3d), (downloads.AddMissingTags, downloads.SaveLrcFiles, downloads.SaveCoverImage, downloads.PauseOnMetered, downloads.AtOnce));
        Assert.All(downloads.TagChoices, tag => Assert.True(tag.IsChecked, tag.Key));
        Assert.Equal("1.5 GB", downloads.SpaceUsed);
        Assert.DoesNotContain(h.Core.Sent, c => c is CoreCommand.SetSettings); // no echo
    }

    [Fact]
    public void Each_setting_changes_only_its_own_field()
    {
        using var h = new AppHarness(English.Instance).Started();
        var downloads = new DownloadSettingsViewModel(h.S);
        downloads.Apply(AppSettings.Default, new DownloadsState(1, Folder, [], 0, null));

        downloads.QualityIndex = 1;
        Assert.Equal(DownloadSettings.Default with { Quality = DownloadQuality.High }, Sent(h));
        downloads.AddMissingTags = true;
        Assert.Equal(DownloadSettings.Default with { AddMissingTags = true }, Sent(h));
        downloads.SaveLrcFiles = true;
        Assert.Equal(DownloadSettings.Default with { SaveLrcFiles = true }, Sent(h));
        downloads.SaveCoverImage = true;
        Assert.Equal(DownloadSettings.Default with { SaveCoverImage = true }, Sent(h));
        downloads.TagChoices.Single(t => t.Key == "genre").IsChecked = false;
        Assert.Equal(DownloadSettings.Default with { Tags = DownloadTags.All with { Genre = false } }, Sent(h));
        downloads.TagChoices.Single(t => t.Key == "album_artist").IsChecked = false;
        Assert.Equal(DownloadSettings.Default with { Tags = DownloadTags.All with { AlbumArtist = false } }, Sent(h));
        downloads.PauseOnMetered = false;
        Assert.Equal(DownloadSettings.Default with { WifiOnly = false }, Sent(h));
        downloads.AtOnce = 9; // kept within 1 to 4
        Assert.Equal(DownloadSettings.Default with { AtOnce = 4 }, Sent(h));
    }

    [Fact]
    public void File_Names_preview_as_you_type_and_are_sent_when_you_are_done()
    {
        using var h = new AppHarness(English.Instance).Started();
        var downloads = new DownloadSettingsViewModel(h.S);
        downloads.Apply(AppSettings.Default, new DownloadsState(1, Folder, [], 0, null));

        downloads.NameTemplate = "{artist}/{title}";
        Assert.Equal("Preview: Sample Artist/Lantern.flac", downloads.NamePreview);
        Assert.DoesNotContain(h.Core.Sent, c => c is CoreCommand.SetSettings);

        // A slice for another reason does not undo what is being typed.
        downloads.Apply(AppSettings.Default with { ShowLyricsBar = false }, new DownloadsState(2, Folder, [], 0, null));
        Assert.Equal("{artist}/{title}", downloads.NameTemplate);

        downloads.CommitNameTemplateCommand.Execute(null);
        Assert.Equal(DownloadSettings.Default with { NameTemplate = "{artist}/{title}" }, Sent(h));
        var count = h.Core.Sent.Count;
        downloads.CommitNameTemplateCommand.Execute(null); // unchanged since: nothing more
        downloads.Apply(AppSettings.Default with { Downloads = DownloadSettings.Default with { NameTemplate = "{artist}/{title}" } }, new DownloadsState(3, Folder, [], 0, null));
        downloads.CommitNameTemplateCommand.Execute(null);
        Assert.Equal(count, h.Core.Sent.Count);
    }

    [Fact]
    public void Each_tag_has_its_checkbox_in_order()
    {
        using var h = new AppHarness(English.Instance).Started();
        var downloads = new DownloadSettingsViewModel(h.S);
        downloads.Apply(
            AppSettings.Default with { Downloads = DownloadSettings.Default with { Tags = DownloadTags.All with { Cover = false, Lyrics = false } } },
            new DownloadsState(1, Folder, [], 0, null));

        Assert.Equal(
            ["Title", "Artist", "Album", "Album Artist", "Track Number", "Disc Number", "Year", "Genre", "Cover", "Lyrics"],
            downloads.TagChoices.Select(t => t.Name));
        Assert.Equal(
            ["title", "artist", "album", "album_artist", "track", "disc", "year", "genre", "cover", "lyrics"],
            downloads.TagChoices.Select(t => t.Key));
        Assert.Equal(["cover", "lyrics"], downloads.TagChoices.Where(t => !t.IsChecked).Select(t => t.Key));
        Assert.DoesNotContain(h.Core.Sent, c => c is CoreCommand.SetSettings); // no echo
    }

    [Fact]
    public void The_name_picker_shows_the_cores_parts_and_saves_only_valid_names()
    {
        using var h = new AppHarness(English.Instance).Started();
        NamePart album = new NamePart.Field(NameField.Album), title = new NamePart.Field(NameField.Title), year = new NamePart.Field(NameField.Year);
        h.Core.Templates["{album}/{title}"] = new([album, new NamePart.Folder(), title], [], true, "Night Swim/Lantern.flac");
        h.Core.Templates["{album}/{title}/"] = new([album, new NamePart.Folder(), title, new NamePart.Folder()], [new NameIssue.EndsWithFolder()], false, string.Empty);
        h.Core.Templates["{album}/{title}/{year}"] = new([album, new NamePart.Folder(), title, new NamePart.Folder(), year], [], true, "Night Swim/Lantern/2024.flac");
        var saved = AppSettings.Default with { Downloads = DownloadSettings.Default with { NameTemplate = "{album}/{title}" } };
        h.Emit(new CoreEvent.Settings(saved));
        var downloads = new DownloadSettingsViewModel(h.S);
        downloads.Apply(saved, new DownloadsState(1, Folder, [], 0, null));

        Assert.Equal(["Album", "/", "Title"], downloads.NameParts.Select(c => c.Label));
        Assert.Equal(["Album", "Folder", "Title"], downloads.NameParts.Select(c => c.Name));
        Assert.Equal("Preview: Night Swim/Lantern.flac", downloads.NamePreview);
        Assert.Equal((string.Empty, string.Empty), (downloads.NameError, downloads.NameWarning));
        Assert.False(downloads.NameParts[0].MoveLeftCommand.CanExecute(null));
        Assert.True(downloads.NameParts[0].MoveRightCommand.CanExecute(null));
        Assert.False(downloads.NameParts[2].MoveRightCommand.CanExecute(null));
        Assert.True(downloads.CanUseDefault);

        // A folder break at the end: shown with what is wrong, and not saved.
        h.Core.EditTemplate = (_, _) => "{album}/{title}/";
        downloads.AddNamePartCommand.Execute(downloads.NameChoices.Single(c => c.Name == "Folder"));
        Assert.Equal(("{album}/{title}", (NameEdit)new NameEdit.Add(new NamePart.Folder())), h.Core.TemplateEdits[^1]);
        Assert.Equal("{album}/{title}/", downloads.NameTemplate);
        Assert.Equal(["Album", "/", "Title", "/"], downloads.NameParts.Select(c => c.Label));
        Assert.Equal("The name ends with a folder: add a part after the last /.", downloads.NameError);
        Assert.Equal(string.Empty, downloads.NamePreview);
        Assert.DoesNotContain(h.Core.Sent, c => c is CoreCommand.SetSettings);

        // A slice for another reason keeps the draft.
        downloads.Apply(saved, new DownloadsState(2, Folder, [], 0, null));
        Assert.Equal("{album}/{title}/", downloads.NameTemplate);

        // The year after it: valid, and saved.
        h.Core.EditTemplate = (_, _) => "{album}/{title}/{year}";
        downloads.AddNamePartCommand.Execute(downloads.NameChoices.Single(c => c.Name == "Year"));
        Assert.Equal(DownloadSettings.Default with { NameTemplate = "{album}/{title}/{year}" }, Sent(h));
        Assert.Equal(string.Empty, downloads.NameError);
        Assert.Equal("Preview: Night Swim/Lantern/2024.flac", downloads.NamePreview);

        // A chip's menu: Move Left and Remove are the core's edits of that part.
        h.Core.EditTemplate = (template, _) => template;
        downloads.NameParts[4].MoveLeftCommand.Execute(null);
        Assert.Equal((NameEdit)new NameEdit.Move(4, 3), h.Core.TemplateEdits[^1].Edit);
        downloads.NameParts[1].RemoveCommand.Execute(null);
        Assert.Equal((NameEdit)new NameEdit.Remove(1), h.Core.TemplateEdits[^1].Edit);

        // Use Default.
        downloads.UseDefaultNameCommand.Execute(null);
        Assert.Equal(DownloadSettings.Default, Sent(h));
        Assert.False(downloads.CanUseDefault);
    }

    [Fact]
    public void Typed_names_are_saved_when_valid_and_say_what_is_wrong()
    {
        using var h = new AppHarness(English.Instance).Started();
        h.Core.Templates["{artist}"] = new([new NamePart.Field(NameField.Artist)], [new NameIssue.NoTitle()], true, "Sample Artist.flac");
        h.Core.Templates["{genre}"] = new([new NamePart.Text("{genre}")], [new NameIssue.UnknownField("genre")], false, string.Empty);
        var downloads = new DownloadSettingsViewModel(h.S);
        downloads.Apply(AppSettings.Default, new DownloadsState(1, Folder, [], 0, null));

        downloads.NameTemplate = "{genre}";
        downloads.CommitNameTemplateCommand.Execute(null);
        Assert.Equal("Jellyfesh doesn’t know {genre}.", downloads.NameError);
        Assert.Equal(["“{genre}”"], downloads.NameParts.Select(c => c.Label));
        Assert.DoesNotContain(h.Core.Sent, c => c is CoreCommand.SetSettings);

        downloads.NameTemplate = " ";
        downloads.CommitNameTemplateCommand.Execute(null);
        Assert.Equal("Add at least one part.", downloads.NameError);
        Assert.DoesNotContain(h.Core.Sent, c => c is CoreCommand.SetSettings);

        // A warning: shown, and the name is saved.
        downloads.NameTemplate = "{artist}";
        downloads.CommitNameTemplateCommand.Execute(null);
        Assert.Equal((string.Empty, "Without the title, songs may get the same name."), (downloads.NameError, downloads.NameWarning));
        Assert.Equal(DownloadSettings.Default with { NameTemplate = "{artist}" }, Sent(h));
    }

    [Fact]
    public void The_add_buttons_offer_every_field_then_the_folder_and_separators()
    {
        using var h = new AppHarness(English.Instance).Started();
        var downloads = new DownloadSettingsViewModel(h.S);
        Assert.Equal(
            ["Artist", "Album Artist", "Album", "Title", "Track Number", "Disc Number", "Year", "Source", "/  Folder", "␣  Space", "-  Dash", ".  Dot"],
            downloads.NameChoices.Select(c => c.Label));
        Assert.Equal("Dash", downloads.NameChoices[10].Name);
        Assert.Equal(new NamePart.Separator(NameSeparator.Dot), downloads.NameChoices[^1].Part);
    }

    [Fact]
    public async Task The_folder_changes_and_shows_and_Remove_All_asks_first()
    {
        using var h = new AppHarness(English.Instance).Started();
        var downloads = new DownloadSettingsViewModel(h.S);
        downloads.Apply(AppSettings.Default, new DownloadsState(1, Folder, [], 0, null));

        h.Platform.Folder = null; // cancelled
        await downloads.ChangeFolderCommand.ExecuteAsync(null);
        Assert.DoesNotContain(h.Core.Sent, c => c is CoreCommand.SetSettings);
        h.Platform.Folder = @"D:\Music";
        await downloads.ChangeFolderCommand.ExecuteAsync(null);
        Assert.Equal(DownloadSettings.Default with { Folder = @"D:\Music" }, Sent(h));

        downloads.ShowFolderCommand.Execute(null);
        Assert.Equal([Folder], h.Platform.Shown);

        h.Platform.Confirm = false;
        await downloads.RemoveAllCommand.ExecuteAsync(null);
        Assert.DoesNotContain(h.Core.Sent, c => c is CoreCommand.RemoveAllDownloads);
        h.Platform.Confirm = true;
        await downloads.RemoveAllCommand.ExecuteAsync(null);
        Assert.Equal(new CoreCommand.RemoveAllDownloads(), h.Core.Sent[^1]);
        Assert.Equal(("Remove All Downloads?", "Every downloaded file is deleted from this device.", "Remove All"), h.Platform.Asked[^1]);
    }

    [Fact]
    public void The_tags_are_greyed_while_they_change_nothing()
    {
        using var h = new AppHarness(English.Instance).Started();
        var downloads = new DownloadSettingsViewModel(h.S);
        downloads.Apply(AppSettings.Default, new DownloadsState(1, Folder, [], 0, null));
        // Original quality with Add Missing Tags off: original files stay byte for byte.
        Assert.False(downloads.TagsApply);

        var changed = new List<string?>();
        downloads.PropertyChanged += (_, e) => changed.Add(e.PropertyName);
        downloads.AddMissingTags = true;
        Assert.True(downloads.TagsApply);
        Assert.Contains(nameof(DownloadSettingsViewModel.TagsApply), changed);
        downloads.AddMissingTags = false;
        Assert.False(downloads.TagsApply);

        changed.Clear();
        downloads.QualityIndex = 1; // High: converted files take the checked tags
        Assert.True(downloads.TagsApply);
        Assert.Contains(nameof(DownloadSettingsViewModel.TagsApply), changed);

        // The settings coming back decide too.
        downloads.Apply(
            AppSettings.Default with { Downloads = DownloadSettings.Default with { Quality = DownloadQuality.Low } },
            new DownloadsState(1, Folder, [], 0, null));
        Assert.True(downloads.TagsApply);
        downloads.Apply(AppSettings.Default, new DownloadsState(1, Folder, [], 0, null));
        Assert.False(downloads.TagsApply);
        downloads.Apply(
            AppSettings.Default with { Downloads = DownloadSettings.Default with { AddMissingTags = true } },
            new DownloadsState(1, Folder, [], 0, null));
        Assert.True(downloads.TagsApply);
    }

    [Fact]
    public void Settings_follow_the_downloads_slice()
    {
        using var h = new AppHarness(English.Instance).Started();
        var settings = h.App.CreateSettings(_ => null);
        settings.Activate();
        h.Ui.RunAll();
        h.Emit(new CoreEvent.Downloads(new DownloadsState(1, Folder, [], 42_000_000, null)));
        Assert.Equal((Folder, "42 MB"), (settings.Downloads.Folder, settings.Downloads.SpaceUsed));
        settings.Deactivate();
    }

    private static DownloadSettings? Sent(AppHarness h) => Assert.IsType<CoreCommand.SetSettings>(h.Core.Sent[^1]).Settings.Downloads;
}
