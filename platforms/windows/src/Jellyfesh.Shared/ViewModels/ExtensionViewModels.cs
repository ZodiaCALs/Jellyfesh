using System.Collections.ObjectModel;
using System.Globalization;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Jellyfesh.Core;
using Jellyfesh.Formatting;

namespace Jellyfesh.ViewModels;

/// <summary>
/// An on-device model in Settings › Extensions, where one is also chosen (docs/models.md): AI Lyrics' speech models, and AI
/// Sorting's text models (<see cref="Text"/>). The round mark, "Name · Size", what it is good at, what it needs, and then
/// Download, "Downloading… 35%" with Cancel, or "Ready" with Delete… (which asks first). Which model suits this PC, which
/// is used, and what happens while another downloads are the core's.
/// </summary>
public sealed partial class SpeechModelItem(ShellServices s) : ObservableObject
{
    /// <summary>A text model (AI Sorting): its commands are the text model's.</summary>
    public bool Text { get; init; }

    [ObservableProperty]
    private SpeechModel? _model;

    /// <summary>The model that is used until another one is ready: the row with the round mark.</summary>
    private SpeechModel? _used;

    public string Id => Model?.Id ?? string.Empty;

    private ModelFacts Facts => Model?.Facts ?? new ModelFacts();

    /// <summary>"Base · 142 MB".</summary>
    public string Title => Model is { } m ? s.L.Format("Models_NameSize", m.Name, Sizes.Bytes(m.Bytes, s.L)) : string.Empty;

    /// <summary>What it is good at, or empty.</summary>
    public string NoteText => Facts.Note is { } note ? s.L.Get($"Models_Note_{note}") : string.Empty;

    /// <summary>"99 languages · needs 650 MB of memory", or "English only · …"; empty while the core says neither.</summary>
    public string NeedsText => (Facts.MemoryBytes, Facts.Language, Facts.Languages) switch
    {
        (0, _, _) or (_, null, 0) => string.Empty,
        (var memory, { } language, _) => s.L.Format("Models_OneLanguage", LanguageNames.Of(language), Sizes.Bytes(memory, s.L)),
        (var memory, _, var count) => s.L.Format("Models_Languages", count.ToString(s.L.Culture), Sizes.Bytes(memory, s.L)),
    };

    /// <summary>It suits this PC.</summary>
    public bool IsRecommended => Facts.Recommended;

    /// <summary>A mark to choose it by: a plugin of someone else's may choose its model itself, and then no model has one.</summary>
    public bool CanChoose => _used is not null;

    /// <summary>The round mark is full: the plugin works with this one.</summary>
    public bool IsInUse => Facts.InUse;

    /// <summary>"Downloading… 35%", "Ready", "Stopped at 40%", why it failed, or nothing before a download.</summary>
    public string Status => Model switch
    {
        { State: SpeechModelStatus.Downloading d } => s.L.Format("Models_Downloading", Percent(d.Fraction)),
        { State: SpeechModelStatus.Ready } => s.L.Get("Models_Ready"),
        { State: SpeechModelStatus.Failed f } => f.Message,
        { Facts.KeptBytes: > 0 and var kept, Bytes: > 0 and var all } => s.L.Format("Models_Stopped", Math.Min(99, kept * 100 / all).ToString(s.L.Culture)),
        _ => string.Empty,
    };

    public bool HasFailed => Model?.State is SpeechModelStatus.Failed;

    /// <summary>What <see cref="Status"/> says, unless it is a failure's own words, which have a line of their own.</summary>
    public string Progressing => HasFailed ? string.Empty : Status;

    public string FailureText => HasFailed ? Status : string.Empty;

    /// <summary>Chosen, and used as soon as its download is done.</summary>
    public bool IsNext => Facts.Next;

    public bool IsDownloading => Model?.State is SpeechModelStatus.Downloading;

    public double Progress => Model?.State is SpeechModelStatus.Downloading d ? Math.Clamp(d.Fraction, 0, 1) * 100 : 0;

    public bool CanDownload => Model?.State is SpeechModelStatus.NotDownloaded or SpeechModelStatus.Failed;

    /// <summary>It is here, or a part of it.</summary>
    public bool CanDelete => Model?.State is SpeechModelStatus.Ready || (CanDownload && Facts.KeptBytes > 0);

    /// <summary>What Narrator reads of the row: its name, its line and its state.</summary>
    public string AccessibleName => string.Join(
        ". ",
        new[] { Title, IsRecommended ? s.L.Get("Models_RecommendedLabel") : string.Empty, NoteText.TrimEnd('.', '。'), NeedsText, Status.TrimEnd('.', '。'), IsNext ? s.L.Get("Models_UsedWhenReady") : string.Empty }.Where(part => part.Length > 0));

    /// <param name="used">The model with the round mark, if any has one.</param>
    internal void Update(SpeechModel model, SpeechModel? used)
    {
        _used = used;
        Model = model;
        OnPropertyChanged(string.Empty);
    }

    /// <summary>
    /// The person chooses it: at once when it is here or on its way, else after the question whether to download it. The mark
    /// follows when the core says so.
    /// </summary>
    /// <remarks>It can be run while it runs: the mark would be disabled under its own question, and the focus could not come back to it.</remarks>
    [RelayCommand(AllowConcurrentExecutions = true)]
    private async Task Choose()
    {
        if (Model is not { } m || !CanChoose || IsInUse || IsNext)
        {
            return;
        }

        if (CanDownload)
        {
            var size = Sizes.Bytes(m.Bytes, s.L);
            var body = _used is { State: SpeechModelStatus.Ready } used ? s.L.Format("Models_AskBody", size, used.Name) : s.L.Format("Models_AskBodyFirst", size);
            if (!await s.Platform.ConfirmAsync(s.L.Format("Models_AskTitle", m.Name), body, s.L.Get("AiLyrics_Download"), s.L.Get("Action_Cancel"), deletes: false))
            {
                return;
            }
        }

        s.Send(Text ? new CoreCommand.ChooseTextModel(m.Id) : new CoreCommand.ChooseSpeechModel(m.Id));
    }

    [RelayCommand]
    private void Download()
    {
        if (Model is { } m)
        {
            s.Send(Text ? new CoreCommand.DownloadTextModel(m.Id) : new CoreCommand.DownloadSpeechModel(m.Id));
        }
    }

    [RelayCommand]
    private void Cancel()
    {
        if (Model is { } m)
        {
            s.Send(Text ? new CoreCommand.CancelTextModelDownload(m.Id) : new CoreCommand.CancelSpeechModelDownload(m.Id));
        }
    }

    /// <summary>Delete… asks "Delete the {Model} Model?" first.</summary>
    [RelayCommand]
    private async Task Delete()
    {
        if (Model is { } m && await s.Platform.ConfirmAsync(
                s.L.Format("Models_DeleteTitle", m.Name), s.L.Get("Models_DeleteBody"), s.L.Get("Action_Delete"), s.L.Get("Action_Cancel")))
        {
            s.Send(Text ? new CoreCommand.DeleteTextModel(m.Id) : new CoreCommand.DeleteSpeechModel(m.Id));
        }
    }

    internal static string Percent(float fraction) => $"{Math.Round(Math.Clamp(fraction, 0f, 1f) * 100):0}%";
}

/// <summary>An origin AI Lyrics may send audio to (Sending Audio), with Stop Allowing.</summary>
public sealed partial class AudioConsentItem(ShellServices s, AudioConsent consent) : ObservableObject
{
    public AudioConsent Consent { get; } = consent;

    public string Origin => Consent.Origin;

    [RelayCommand]
    private void StopAllowing() => s.Send(new CoreCommand.RevokeAudioUpload(Consent.Plugin, Consent.Origin));
}

/// <summary>
/// An extension in Settings › Extensions (ADR-0019, ADR-0020): the plugin's own card (Enabled, its
/// settings by group, sign-in, "Version · Author", Uninstall…) and what its kind adds. AI Lyrics
/// (the plugin that makes lyrics) adds its sign-in state ("API Key Added"), On-Device Models and
/// Sending Audio; Customize (the appearance plugin) adds Reset to Defaults. A Pro plugin shows the
/// Pro badge while Pro is inactive.
/// </summary>
public sealed partial class ExtensionViewModel(ShellServices s, PluginViewModel plugin) : ObservableObject
{
    public PluginViewModel Plugin { get; } = plugin;

    public PluginInfo? Info => Plugin.Info;

    /// <summary>The plugin that makes lyrics (capability make_lyrics).</summary>
    public bool IsAiLyrics => Info?.Capabilities.Contains("make_lyrics") ?? false;

    /// <summary>The AI Sorting plugin (the AiSorting slice names it): its text model and Clear Sorting Results (v0.0.10).</summary>
    public bool IsAiSorting { get; private set; }

    /// <summary>The plugin that changes the look (capability appearance).</summary>
    public bool IsCustomize => Info?.Capabilities.Contains("appearance") ?? false;

    /// <summary>The Pro badge: a Pro plugin while Pro is inactive.</summary>
    public bool ShowsProBadge { get; private set; }

    /// <summary>AI Lyrics' sign-in: "API Key Added" while its online key is kept.</summary>
    public string KeyStatus => IsAiLyrics && Info?.Account is not null ? s.L.Get("AiLyrics_KeyAdded") : string.Empty;

    public ObservableCollection<SpeechModelItem> Models { get; } = [];

    public ObservableCollection<AudioConsentItem> Consents { get; } = [];

    public bool HasModels => Models.Count > 0;

    /// <summary>The line under On-Device Models.</summary>
    public string ModelsText => !HasModels ? string.Empty : s.L.Get(IsAiSorting ? "Models_HintText" : "Models_HintSpeech");

    public bool HasConsents => Consents.Count > 0;

    public void Update(PluginInfo info, CoreSnapshot state)
    {
        Plugin.Update(info, state.Trial);
        ShowsProBadge = info.RequiresPro && !state.Pro.Active;
        IsAiSorting = state.AiSorting.Plugin == info.Id;
        if (IsAiLyrics)
        {
            SyncModels(state.AiLyrics.Models);
            SyncConsents(state.AiLyrics.Consents.Where(c => c.Plugin == info.Id));
        }
        else if (IsAiSorting)
        {
            // The text models, shown as AI Lyrics shows its models.
            SyncModels(state.AiSorting.Models.Select(m => new SpeechModel(m.Id, m.Name, m.Bytes, m.State switch
            {
                TextModelStatus.Downloading d => new SpeechModelStatus.Downloading(d.Fraction),
                TextModelStatus.Ready => new SpeechModelStatus.Ready(),
                TextModelStatus.Failed f => new SpeechModelStatus.Failed(f.Message),
                _ => new SpeechModelStatus.NotDownloaded(),
            })
            {
                Facts = m.Facts,
            }).ToArray(), text: true);
            Consents.Clear();
        }
        else
        {
            Models.Clear();
            Consents.Clear();
        }

        OnPropertyChanged(string.Empty);
    }

    /// <summary>Reset to Defaults: the schema's defaults (Customize), tried like any change of its settings (ADR-0046).</summary>
    [RelayCommand]
    private void ResetToDefaults()
    {
        if (Info is not { } info)
        {
            return;
        }

        if (TrialRules.TriesSettings(info))
        {
            Plugin.ForgetEdits();
            s.Send(new CoreCommand.TryPluginSettings(info.Id, "{}"));
        }
        else
        {
            s.Send(new CoreCommand.ResetPluginSettings(info.Id));
        }
    }

    /// <summary>Clear Sorting Results: what AI Sorting kept on this device goes.</summary>
    [RelayCommand]
    private void ClearSortingResults() => s.Send(new CoreCommand.ClearSortingResults());

    /// <summary>The models there are. The same ones in the same order stay the same rows: a download that goes on takes no focus away.</summary>
    private void SyncModels(IReadOnlyList<SpeechModel> models, bool text = false)
    {
        if (!Models.Select(m => m.Id).SequenceEqual(models.Select(m => m.Id)))
        {
            Models.Clear();
            foreach (var _ in models)
            {
                Models.Add(new SpeechModelItem(s) { Text = text });
            }
        }

        var used = models.FirstOrDefault(m => m.Facts.InUse);
        for (var i = 0; i < models.Count; i++)
        {
            Models[i].Update(models[i], used);
        }
    }

    private void SyncConsents(IEnumerable<AudioConsent> consents)
    {
        Consents.Clear();
        foreach (var consent in consents)
        {
            Consents.Add(new AudioConsentItem(s, consent));
        }
    }
}

/// <summary>Sizes in the person's units: "142 MB", "1.6 GB".</summary>
public static class Sizes
{
    public static string Bytes(ulong bytes, ILocalizer l)
    {
        const double Mb = 1_000_000, Gb = 1_000_000_000;
        return bytes >= Gb
            ? l.Format("Size_GB", (bytes / Gb).ToString("0.#", l.Culture))
            : l.Format("Size_MB", Math.Max(1, Math.Round(bytes / Mb)).ToString("0", l.Culture));
    }
}

/// <summary>Languages as this PC names them in the app's language: "English", "英語".</summary>
public static class LanguageNames
{
    /// <param name="tag">A BCP 47 tag; one that Windows does not know is its own name.</param>
    public static string Of(string tag)
    {
        try
        {
            return CultureInfo.GetCultureInfo(tag).DisplayName;
        }
        catch (CultureNotFoundException)
        {
            return tag;
        }
    }
}
