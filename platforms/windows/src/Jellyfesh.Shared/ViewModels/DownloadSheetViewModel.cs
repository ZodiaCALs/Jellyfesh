using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Jellyfesh.Core;
using Jellyfesh.Formatting;

namespace Jellyfesh.ViewModels;

/// <summary>
/// The Download sheet (ADR-0041; docs/ui.md "Download"): "Download “{name}”" with the Folder and Change…, the Quality,
/// What to Include (Add Missing Tags, the tags written, greyed while they change nothing, Save .lrc Files and Save
/// Cover Image), the File Names preview, Use These Settings Next Time and Don't Ask Again. It starts from Settings ›
/// Downloads; <see cref="Choices"/> go with that download only unless the person keeps them. Don't Ask Again ticks and
/// holds Use These Settings Next Time: without the sheet, later downloads use the settings, so they must be these.
/// </summary>
public sealed partial class DownloadSheetViewModel : ObservableObject
{
    private readonly ShellServices _s;
    private readonly string _folderInUse;
    private bool _useNextTimeChosen;
    private bool _syncing;

    public DownloadSheetViewModel(ShellServices s, DownloadTarget target, string name, DownloadSettings settings, string folderInUse)
    {
        _s = s;
        Target = target;
        _folderInUse = folderInUse.Length > 0 ? folderInUse : settings.Folder ?? string.Empty;
        var first = DownloadChoices.From(settings);
        Title = s.L.Format("DownloadSheet_Title", name);
        QualityIndex = Math.Max(0, DownloadSettingsViewModel.Qualities.ToList().IndexOf(first.Quality));
        AddMissingTags = first.AddMissingTags;
        SaveLrcFiles = first.SaveLrcFiles;
        SaveCoverImage = first.SaveCoverImage;
        Tags = NameWords.Tags(s.L, _ => { });
        foreach (var tag in Tags)
        {
            tag.IsChecked = tag.Of(first.Tags);
        }

        try
        {
            var preview = s.Core.DownloadTemplate(settings.NameTemplate).Preview;
            NamePreview = preview.Length > 0 ? s.L.Format("Downloads_Preview", preview) : string.Empty;
        }
        catch (CoreQueryException)
        {
            NamePreview = string.Empty;
        }
    }

    public DownloadTarget Target { get; }

    /// <summary>"Download “Night Swim”".</summary>
    public string Title { get; }

    /// <summary>"Preview: Album Artist/Album/01 Title.flac", or empty.</summary>
    public string NamePreview { get; }

    public bool HasNamePreview => NamePreview.Length > 0;

    /// <summary>The folder chosen for this download with Change…; null keeps the settings'.</summary>
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(Folder))]
    private string? _chosenFolder;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(TagsApply), nameof(IsOriginal))]
    private int _qualityIndex;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(TagsApply))]
    private bool _addMissingTags;

    [ObservableProperty]
    private bool _saveLrcFiles;

    [ObservableProperty]
    private bool _saveCoverImage;

    /// <summary>Use These Settings Next Time, as shown: ticked while the person ticked it or Don't Ask Again holds it.</summary>
    [ObservableProperty]
    private bool _useNextTime;

    /// <summary>Don't Ask Again.</summary>
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(UseNextTimeEnabled))]
    private bool _dontAskAgain;

    /// <summary>The tags' checkboxes, in the order Settings lists them.</summary>
    public IReadOnlyList<TagChoice> Tags { get; }

    /// <summary>The folder the download goes to: the one chosen here, else the folder in use.</summary>
    public string Folder => ChosenFolder ?? _folderInUse;

    public DownloadQuality Quality => DownloadSettingsViewModel.Qualities[Math.Clamp(QualityIndex, 0, DownloadSettingsViewModel.Qualities.Count - 1)];

    /// <summary>"The file exactly as your server keeps it." shows under Original.</summary>
    public bool IsOriginal => Quality == DownloadQuality.Original;

    /// <summary>Whether the tags' checkboxes change anything, by Settings' rule (ADR-0034 §3).</summary>
    public bool TagsApply => Quality != DownloadQuality.Original || AddMissingTags;

    /// <summary>Whether the person can change Use These Settings Next Time (not while Don't Ask Again holds it).</summary>
    public bool UseNextTimeEnabled => !DontAskAgain;

    /// <summary>What Download sends.</summary>
    public DownloadChoices Choices
    {
        get
        {
            var tags = Tags.Aggregate(DownloadTags.All, (all, tag) => tag.With(all));
            return new DownloadChoices(ChosenFolder, Quality, AddMissingTags, tags, SaveLrcFiles, SaveCoverImage, UseNextTime, DontAskAgain);
        }
    }

    /// <summary>Change…: a folder for this download.</summary>
    [RelayCommand]
    private async Task ChangeFolder()
    {
        if (await _s.Platform.PickFolderAsync() is { Length: > 0 } folder)
        {
            ChosenFolder = folder;
        }
    }

    partial void OnUseNextTimeChanged(bool value)
    {
        if (!_syncing)
        {
            _useNextTimeChosen = value;
        }
    }

    partial void OnDontAskAgainChanged(bool value)
    {
        _syncing = true;
        try
        {
            UseNextTime = value || _useNextTimeChosen;
        }
        finally
        {
            _syncing = false;
        }
    }
}
