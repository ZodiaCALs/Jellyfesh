using System.Collections.ObjectModel;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Jellyfesh.Core;
using Jellyfesh.Formatting;

namespace Jellyfesh.ViewModels;

/// <summary>
/// Settings › Downloads (ADR-0025 §2, ADR-0034, ADR-0041; docs/ui.md "Settings"): Ask Each Time, the folder (Change… and Show in
/// Explorer), Quality, File Names (the name picker: the template's parts as chips with Move Left, Move Right
/// and Remove, buttons that add a part at the end, the core's live preview and what is wrong, Edit as Text
/// and Use Default), Tags (Add Missing Tags and the tags written), Lyrics and Cover Files, Network (Pause on
/// Metered Connections and Downloads at Once) and Space Used with Remove All Downloads… (asks first). The
/// settings are the core's; the slice coming back is the truth. File Names is saved only when the core says
/// it is valid: a draft that is not stays on the page with what is wrong.
/// </summary>
public sealed partial class DownloadSettingsViewModel(ShellServices s) : ObservableObject
{
    /// <summary>The qualities, in the order shown.</summary>
    public static IReadOnlyList<DownloadQuality> Qualities { get; } =
        [DownloadQuality.Original, DownloadQuality.High, DownloadQuality.Normal, DownloadQuality.Low];

    private bool _syncing;
    private string _savedTemplate = string.Empty;
    private ShownTemplate _shown = ShownTemplate.None;
    private IReadOnlyList<NamePart> _chips = [];
    private IReadOnlyList<NameChoice>? _nameChoices;
    private IReadOnlyList<TagChoice>? _tagChoices;

    /// <summary>Ask Each Time (ADR-0041): Download opens the Download sheet first. On by default.</summary>
    [ObservableProperty]
    private bool _askEachTime = true;

    /// <summary>Where downloads go: the person's folder, or the default one (the Downloads slice).</summary>
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(HasFolder))]
    private string _folder = string.Empty;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(TagsApply))]
    private int _qualityIndex;

    /// <summary>File Names: the template as the picker made it or as typed (Edit as Text).</summary>
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(CanUseDefault))]
    private string _nameTemplate = string.Empty;

    /// <summary>"Preview: Sample Artist/Night Swim/01 Lantern.flac"; empty while File Names has no parts.</summary>
    [ObservableProperty]
    private string _namePreview = string.Empty;

    /// <summary>What keeps File Names from being saved ("A folder has no name: remove the extra /."), or empty.</summary>
    [ObservableProperty]
    private string _nameError = string.Empty;

    /// <summary>What may go wrong though File Names is saved ("Without the title, …"), or empty.</summary>
    [ObservableProperty]
    private string _nameWarning = string.Empty;

    /// <summary>Edit as Text: the template's text field shows, for what the buttons cannot add.</summary>
    [ObservableProperty]
    private bool _editNameAsText;

    /// <summary>Add Missing Tags: original files gain the checked tags they lack (off: kept byte for byte).</summary>
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(TagsApply))]
    private bool _addMissingTags;

    [ObservableProperty]
    private bool _saveLrcFiles;

    /// <summary>Save Cover Image: cover.jpg in each album's folder, or an image named after the song.</summary>
    [ObservableProperty]
    private bool _saveCoverImage;

    /// <summary>Pause on Metered Connections: downloads wait while the connection is metered (the core's wifi_only).</summary>
    [ObservableProperty]
    private bool _pauseOnMetered = true;

    /// <summary>Downloads at Once: 1 to 4.</summary>
    [ObservableProperty]
    private double _atOnce = 2;

    /// <summary>The space the finished downloads take ("1.2 GB").</summary>
    [ObservableProperty]
    private string _spaceUsed = string.Empty;

    public bool HasFolder => Folder.Length > 0;

    /// <summary>File Names' parts as chips, in order.</summary>
    public ObservableCollection<NameChip> NameParts { get; } = [];

    /// <summary>The buttons that add a part at the end: the fields, then the folder break and the separators.</summary>
    public IReadOnlyList<NameChoice> NameChoices => _nameChoices ??= NameWords.Choices(s.L);

    /// <summary>The tags' checkboxes, in the order Settings lists them.</summary>
    public IReadOnlyList<TagChoice> TagChoices => _tagChoices ??= NameWords.Tags(s.L, OnTagChanged);

    /// <summary>
    /// Whether the tags' checkboxes change anything (ADR-0034 §3): converted files always take the checked tags,
    /// originals only with Add Missing Tags on. At Original quality with it off no file gets a tag, so the
    /// checkboxes are greyed, as in Jellyfesh Web.
    /// </summary>
    public bool TagsApply =>
        Qualities[Math.Clamp(QualityIndex, 0, Qualities.Count - 1)] != DownloadQuality.Original || AddMissingTags;

    /// <summary>Use Default shows while File Names is not the core's default.</summary>
    public bool CanUseDefault => NameTemplate.Trim() != DownloadSettings.Default.NameTemplate;

    /// <summary>The settings and the Downloads slice, as they are now.</summary>
    public void Apply(AppSettings settings, DownloadsState downloads)
    {
        var d = settings.Downloads ?? DownloadSettings.Default;
        _syncing = true;
        try
        {
            AskEachTime = d.AskEachTime;
            Folder = downloads.Folder.Length > 0 ? downloads.Folder : d.Folder ?? string.Empty;
            QualityIndex = Math.Max(0, Qualities.ToList().IndexOf(d.Quality));
            if (NameTemplate == _savedTemplate)
            {
                // Not while the person types a new one, nor over a draft that cannot be saved.
                NameTemplate = d.NameTemplate;
            }

            _savedTemplate = d.NameTemplate;
            AddMissingTags = d.AddMissingTags;
            foreach (var tag in TagChoices)
            {
                tag.IsChecked = tag.Of(d.Tags);
            }

            SaveLrcFiles = d.SaveLrcFiles;
            SaveCoverImage = d.SaveCoverImage;
            PauseOnMetered = d.WifiOnly;
            AtOnce = Math.Clamp(d.AtOnce, DownloadSettings.MinAtOnce, DownloadSettings.MaxAtOnce);
            SpaceUsed = DetailsRows.Size(downloads.BytesUsed, s.L);
        }
        finally
        {
            _syncing = false;
        }

        ShowName();
    }

    /// <summary>Change…: asks for a folder, then downloads go there.</summary>
    [RelayCommand]
    private async Task ChangeFolder()
    {
        var folder = await s.Platform.PickFolderAsync();
        if (folder is not null)
        {
            Change(d => d with { Folder = folder });
        }
    }

    [RelayCommand]
    private void ShowFolder()
    {
        if (HasFolder)
        {
            s.Platform.ShowInExplorer(Folder);
        }
    }

    /// <summary>
    /// The person is done with the text field (Enter, or the field lost focus): the template is saved, once,
    /// when the core says it is valid (Enter and then leaving the field save nothing more). The slice coming
    /// back has the final word.
    /// </summary>
    [RelayCommand]
    private void CommitNameTemplate() => SetName(NameTemplate.Trim());

    /// <summary>A button under the chips: its part goes at the end.</summary>
    [RelayCommand]
    private void AddNamePart(NameChoice? choice)
    {
        if (choice is not null)
        {
            EditName(new NameEdit.Add(choice.Part));
        }
    }

    /// <summary>Use Default: File Names goes back to the core's default.</summary>
    [RelayCommand]
    private void UseDefaultName() => SetName(DownloadSettings.Default.NameTemplate);

    /// <summary>Remove All Downloads…: asks first, then every downloaded file is deleted.</summary>
    [RelayCommand]
    private async Task RemoveAll()
    {
        if (await s.Platform.ConfirmAsync(
                s.L.Get("Downloads_RemoveAllTitle"), s.L.Get("Downloads_RemoveAllBody"), s.L.Get("Downloads_RemoveAllConfirm"), s.L.Get("Action_Cancel")))
        {
            s.Send(new CoreCommand.RemoveAllDownloads());
        }
    }

    partial void OnNameTemplateChanged(string value) => ShowName();

    partial void OnQualityIndexChanged(int value)
    {
        if (value >= 0 && value < Qualities.Count)
        {
            Change(d => d with { Quality = Qualities[value] });
        }
    }

    partial void OnAskEachTimeChanged(bool value) => Change(d => d with { AskEachTime = value });

    partial void OnAddMissingTagsChanged(bool value) => Change(d => d with { AddMissingTags = value });

    partial void OnSaveLrcFilesChanged(bool value) => Change(d => d with { SaveLrcFiles = value });

    partial void OnSaveCoverImageChanged(bool value) => Change(d => d with { SaveCoverImage = value });

    partial void OnPauseOnMeteredChanged(bool value) => Change(d => d with { WifiOnly = value });

    partial void OnAtOnceChanged(double value)
    {
        if (!double.IsNaN(value))
        {
            Change(d => d with { AtOnce = (uint)Math.Clamp(Math.Round(value), DownloadSettings.MinAtOnce, DownloadSettings.MaxAtOnce) });
        }
    }

    private void OnTagChanged(TagChoice tag) => Change(d => d with { Tags = tag.With(d.Tags) });

    /// <summary>A chip's menu or an Add button: the core makes the new template.</summary>
    private void EditName(NameEdit edit)
    {
        string next;
        try
        {
            next = s.Core.EditDownloadTemplate(NameTemplate, edit);
        }
        catch (CoreQueryException)
        {
            return; // nothing changes while the core cannot answer
        }

        SetName(next);
    }

    /// <summary>Shows <paramref name="template"/>, and saves it when it is new and the core says it is valid.</summary>
    private void SetName(string template)
    {
        NameTemplate = template;
        if (template != _savedTemplate && _shown.Valid)
        {
            Change(d => d with { NameTemplate = template });
            _savedTemplate = template;
        }
    }

    /// <summary>File Names as the core shows it: the chips, the preview, and what is wrong.</summary>
    private void ShowName()
    {
        try
        {
            _shown = s.Core.DownloadTemplate(NameTemplate);
        }
        catch (CoreQueryException)
        {
            _shown = ShownTemplate.None;
        }

        NamePreview = _shown.Preview.Length > 0 ? s.L.Format("Downloads_Preview", _shown.Preview) : string.Empty;
        var issue = _shown.Issues.Count > 0 ? _shown.Issues[0] : null;
        NameError = issue is { IsError: true } ? NameWords.Issue(issue, s.L) : string.Empty;
        NameWarning = issue is { IsError: false } ? NameWords.Issue(issue, s.L) : string.Empty;
        if (!_chips.SequenceEqual(_shown.Parts))
        {
            _chips = _shown.Parts;
            NameParts.Clear();
            for (var i = 0; i < _chips.Count; i++)
            {
                var (label, name) = NameWords.Chip(_chips[i], s.L);
                NameParts.Add(new NameChip(i, _chips.Count, label, name, EditName));
            }
        }
    }

    private void Change(Func<DownloadSettings, DownloadSettings> edit)
    {
        if (_syncing)
        {
            return;
        }

        var settings = s.Hub.State.Settings;
        var next = edit(settings.Downloads ?? DownloadSettings.Default);
        if (next != settings.Downloads)
        {
            s.Send(new CoreCommand.SetSettings(settings with { Downloads = next }));
        }
    }
}

/// <summary>A part of File Names as a chip; its menu moves it left or right, or removes it.</summary>
public sealed partial class NameChip
{
    private readonly int _count;
    private readonly Action<NameEdit> _edit;

    public NameChip(int index, int count, string label, string name, Action<NameEdit> edit)
    {
        Index = index;
        Label = label;
        Name = name;
        _count = count;
        _edit = edit;
    }

    public int Index { get; }

    /// <summary>What the chip shows: "Album", "/", "␣", or typed text in quotes.</summary>
    public string Label { get; }

    /// <summary>Its name for Narrator and the tooltip: "Album", "Folder", "Space".</summary>
    public string Name { get; }

    public bool CanMoveLeft => Index > 0;

    public bool CanMoveRight => Index + 1 < _count;

    [RelayCommand(CanExecute = nameof(CanMoveLeft))]
    private void MoveLeft() => _edit(new NameEdit.Move(Index, Index - 1));

    [RelayCommand(CanExecute = nameof(CanMoveRight))]
    private void MoveRight() => _edit(new NameEdit.Move(Index, Index + 1));

    [RelayCommand]
    private void Remove() => _edit(new NameEdit.Remove(Index));
}

/// <summary>A button that adds a part at the end of File Names: "Artist", or "/  Folder" with its name.</summary>
public sealed record NameChoice(NamePart Part, string Label, string Name);

/// <summary>A tag's checkbox under Settings › Downloads › Tags.</summary>
public sealed partial class TagChoice : ObservableObject
{
    private readonly Func<DownloadTags, bool> _get;
    private readonly Func<DownloadTags, bool, DownloadTags> _set;
    private readonly Action<TagChoice> _changed;

    [ObservableProperty]
    private bool _isChecked = true;

    internal TagChoice(string key, string name, Func<DownloadTags, bool> get, Func<DownloadTags, bool, DownloadTags> set, Action<TagChoice> changed)
    {
        Key = key;
        Name = name;
        _get = get;
        _set = set;
        _changed = changed;
    }

    /// <summary>The tag's name in the core's settings ("album_artist").</summary>
    public string Key { get; }

    public string Name { get; }

    internal bool Of(DownloadTags tags) => _get(tags);

    internal DownloadTags With(DownloadTags tags) => _set(tags, IsChecked);

    partial void OnIsCheckedChanged(bool value) => _changed(this);
}

/// <summary>The name picker's and the tags' words, the same in every app (docs/translations.md).</summary>
public static class NameWords
{
    private static readonly NameField[] Fields =
        [NameField.Artist, NameField.AlbumArtist, NameField.Album, NameField.Title, NameField.Track, NameField.Disc, NameField.Year, NameField.Source];

    public static string Field(NameField field, ILocalizer l) => l.Get(field switch
    {
        NameField.Artist => "Downloads_FieldArtist",
        NameField.AlbumArtist => "Downloads_FieldAlbumArtist",
        NameField.Album => "Downloads_FieldAlbum",
        NameField.Title => "Downloads_FieldTitle",
        NameField.Track => "Downloads_FieldTrack",
        NameField.Disc => "Downloads_FieldDisc",
        NameField.Year => "Downloads_FieldYear",
        _ => "Downloads_FieldSource",
    });

    /// <summary>What a part's chip shows, and its name for Narrator.</summary>
    public static (string Label, string Name) Chip(NamePart part, ILocalizer l) => part switch
    {
        NamePart.Field f => (Field(f.Value, l), Field(f.Value, l)),
        NamePart.Folder => ("/", l.Get("Downloads_PartFolder")),
        NamePart.Separator { Value: NameSeparator.Space } => ("␣", l.Get("Downloads_PartSpace")),
        NamePart.Separator { Value: NameSeparator.Dash } => ("-", l.Get("Downloads_PartDash")),
        NamePart.Separator => (".", l.Get("Downloads_PartDot")),
        NamePart.Text t => ("“" + t.Value + "”", t.Value),
        _ => ("?", string.Empty),
    };

    /// <summary>What is wrong with a template, in words.</summary>
    public static string Issue(NameIssue issue, ILocalizer l) => issue switch
    {
        NameIssue.UnknownField u => l.Format("Downloads_IssueUnknownField", "{" + u.Name + "}"),
        NameIssue.Unclosed => l.Get("Downloads_IssueUnclosed"),
        NameIssue.EmptyFolder => l.Get("Downloads_IssueEmptyFolder"),
        NameIssue.EndsWithFolder => l.Get("Downloads_IssueEndsWithFolder"),
        NameIssue.NoTitle => l.Get("Downloads_IssueNoTitle"),
        _ => l.Get("Downloads_IssueEmpty"),
    };

    /// <summary>The Add buttons: the fields, then the folder break and the separators.</summary>
    public static IReadOnlyList<NameChoice> Choices(ILocalizer l) =>
    [
        .. Fields.Select(f => new NameChoice(new NamePart.Field(f), Field(f, l), Field(f, l))),
        Mark(new NamePart.Folder(), l),
        Mark(new NamePart.Separator(NameSeparator.Space), l),
        Mark(new NamePart.Separator(NameSeparator.Dash), l),
        Mark(new NamePart.Separator(NameSeparator.Dot), l),
    ];

    /// <summary>The tags' checkboxes: title, artist, album, album artist, track and disc numbers, year, genre, cover, lyrics.</summary>
    public static IReadOnlyList<TagChoice> Tags(ILocalizer l, Action<TagChoice> changed) =>
    [
        new("title", Field(NameField.Title, l), t => t.Title, (t, on) => t with { Title = on }, changed),
        new("artist", Field(NameField.Artist, l), t => t.Artist, (t, on) => t with { Artist = on }, changed),
        new("album", Field(NameField.Album, l), t => t.Album, (t, on) => t with { Album = on }, changed),
        new("album_artist", Field(NameField.AlbumArtist, l), t => t.AlbumArtist, (t, on) => t with { AlbumArtist = on }, changed),
        new("track", Field(NameField.Track, l), t => t.Track, (t, on) => t with { Track = on }, changed),
        new("disc", Field(NameField.Disc, l), t => t.Disc, (t, on) => t with { Disc = on }, changed),
        new("year", Field(NameField.Year, l), t => t.Year, (t, on) => t with { Year = on }, changed),
        new("genre", l.Get("Downloads_TagGenre"), t => t.Genre, (t, on) => t with { Genre = on }, changed),
        new("cover", l.Get("Downloads_TagCover"), t => t.Cover, (t, on) => t with { Cover = on }, changed),
        new("lyrics", l.Get("Downloads_TagLyrics"), t => t.Lyrics, (t, on) => t with { Lyrics = on }, changed),
    ];

    private static NameChoice Mark(NamePart part, ILocalizer l)
    {
        var (symbol, name) = Chip(part, l);
        return new NameChoice(part, symbol + "  " + name, name);
    }
}
