using System.Collections.ObjectModel;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Jellyfesh.Core;
using Jellyfesh.Formatting;

namespace Jellyfesh.ViewModels;

/// <summary>
/// An on-device model in Settings › Extensions: AI Lyrics' speech models, or AI Sorting's text model
/// (<see cref="Text"/>, v0.0.10): "Name · Size", then Download, "Downloading… 35%" with Cancel, or
/// "Ready" with Delete… (which asks first).
/// </summary>
public sealed partial class SpeechModelItem(ShellServices s) : ObservableObject
{
    /// <summary>A text model (AI Sorting): its commands are the text model's.</summary>
    public bool Text { get; init; }

    [ObservableProperty]
    private SpeechModel? _model;

    public string Id => Model?.Id ?? string.Empty;

    /// <summary>"Base · 142 MB".</summary>
    public string Title => Model is { } m ? s.L.Format("Models_NameSize", m.Name, Sizes.Bytes(m.Bytes, s.L)) : string.Empty;

    /// <summary>"Downloading… 35%", "Ready", the failure, or nothing before a download.</summary>
    public string Status => Model?.State switch
    {
        SpeechModelStatus.Downloading d => s.L.Format("Models_Downloading", Percent(d.Fraction)),
        SpeechModelStatus.Ready => s.L.Get("Models_Ready"),
        SpeechModelStatus.Failed f => f.Message,
        _ => string.Empty,
    };

    public bool IsDownloading => Model?.State is SpeechModelStatus.Downloading;

    public double Progress => Model?.State is SpeechModelStatus.Downloading d ? Math.Clamp(d.Fraction, 0, 1) * 100 : 0;

    public bool CanDownload => Model?.State is SpeechModelStatus.NotDownloaded or SpeechModelStatus.Failed;

    public bool CanDelete => Model?.State is SpeechModelStatus.Ready;

    internal void Update(SpeechModel model)
    {
        Model = model;
        OnPropertyChanged(string.Empty);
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

    public bool HasConsents => Consents.Count > 0;

    internal void Update(PluginInfo info, CoreSnapshot state)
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
            // The text model, shown as AI Lyrics shows its models.
            SyncModels(state.AiSorting.Models.Select(m => new SpeechModel(m.Id, m.Name, m.Bytes, m.State switch
            {
                TextModelStatus.Downloading d => new SpeechModelStatus.Downloading(d.Fraction),
                TextModelStatus.Ready => new SpeechModelStatus.Ready(),
                TextModelStatus.Failed f => new SpeechModelStatus.Failed(f.Message),
                _ => new SpeechModelStatus.NotDownloaded(),
            })).ToArray(), text: true);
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

    private void SyncModels(IReadOnlyList<SpeechModel> models, bool text = false)
    {
        var byId = Models.Where(m => m.Text == text).ToDictionary(m => m.Id);
        Models.Clear();
        foreach (var model in models)
        {
            var item = byId.TryGetValue(model.Id, out var existing) ? existing : new SpeechModelItem(s) { Text = text };
            item.Update(model);
            Models.Add(item);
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
