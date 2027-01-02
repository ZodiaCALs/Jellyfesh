using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Jellyfesh.Formatting;

namespace Jellyfesh.ViewModels;

/// <summary>
/// Settings › Appearance › Language (ADR-0055): System, then each language by its own name. The choice is this device's,
/// not the core's, and counts from the next start: WinUI reads its words once, when a page is made. Restart Now starts
/// Jellyfesh again.
/// </summary>
public sealed partial class LanguageViewModel : ObservableObject
{
    private readonly ShellServices _s;

    /// <summary>The choice's place in <see cref="AppLanguages.All"/>.</summary>
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(NeedsRestart))]
    private int _index;

    public LanguageViewModel(ShellServices services)
    {
        ArgumentNullException.ThrowIfNull(services);
        _s = services;
        Names = [.. AppLanguages.All.Select(l => l.Name ?? services.L.Get("Language_System"))];
        var chosen = AppLanguages.Chosen(services.Device);
        _index = AppLanguages.All.ToList().FindIndex(l => l.Tag == chosen);
    }

    /// <summary>What the menu lists, in the order of <see cref="AppLanguages.All"/>.</summary>
    public IReadOnlyList<string> Names { get; }

    /// <summary>The choice is not what Jellyfesh is shown in now.</summary>
    public bool NeedsRestart => AppLanguages.Chosen(_s.Device) is { } tag ? tag != _s.L.LanguageTag() : _s.LanguageAtStart is not null;

    /// <summary>Restart Now.</summary>
    [RelayCommand]
    private void Restart() => _s.Platform.Restart();

    partial void OnIndexChanged(int value)
    {
        if (value >= 0) // a menu without a choice says -1
        {
            AppLanguages.Choose(_s.Device, AppLanguages.All[value].Tag);
        }
    }
}
