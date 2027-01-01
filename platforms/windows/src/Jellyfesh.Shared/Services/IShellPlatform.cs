namespace Jellyfesh.Services;

/// <summary>Platform actions view models ask for; the app implements them with WinUI and Win32.</summary>
public interface IShellPlatform
{
    /// <summary>A folder the person picked, or null.</summary>
    Task<string?> PickFolderAsync();

    /// <summary>A file to open with one of <paramref name="extensions"/> (".m3u8"), or null.</summary>
    Task<string?> PickFileAsync(IReadOnlyList<string> extensions);

    /// <summary>
    /// Files to open, in the order picked; empty when cancelled. With no <paramref name="extensions"/>
    /// any file can be picked.
    /// </summary>
    Task<IReadOnlyList<string>> PickFilesAsync(IReadOnlyList<string> extensions);

    /// <summary>A file to save, or null.</summary>
    Task<string?> PickSaveFileAsync(string suggestedName, IReadOnlyList<string> extensions);

    /// <summary>Opens a web address in the default browser (sign-in flows, links).</summary>
    void OpenUrl(string url);

    /// <summary>Show in Explorer: opens a folder, or the folder of a file with the file selected.</summary>
    void ShowInExplorer(string path);

    void CopyText(string text);

    /// <summary>
    /// Asks a yes/no question with a localised title and body; true for the primary answer. One that
    /// <paramref name="deletes"/> or removes something says so in the danger colour; any other is the
    /// question's main action.
    /// </summary>
    Task<bool> ConfirmAsync(string title, string body, string primary, string secondary, bool deletes = true);

    /// <summary>Asks for one line of text (a playlist name), or null when cancelled.</summary>
    Task<string?> PromptTextAsync(string title, string initial, string primary);

    /// <summary>Restart Now (Settings › Appearance › Language): closes Jellyfesh as ever and opens it again where it was.</summary>
    void Restart();

    /// <summary>Shows the Download sheet (ADR-0041) over <paramref name="sheet"/>; true for its Download.</summary>
    Task<bool> ShowDownloadSheetAsync(ViewModels.DownloadSheetViewModel sheet);
}
