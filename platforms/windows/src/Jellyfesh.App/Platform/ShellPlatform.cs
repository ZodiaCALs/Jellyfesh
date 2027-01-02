using System.Diagnostics;
using Jellyfesh.App.Controls;
using Jellyfesh.App.Shell;
using Jellyfesh.Formatting;
using Jellyfesh.Services;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.Windows.Storage.Pickers;
using Windows.ApplicationModel.DataTransfer;

namespace Jellyfesh.App.Platform;

/// <summary>
/// Pickers (the Windows App SDK pickers, which take the window id and work unpackaged), dialogs,
/// the browser and the clipboard for the view models.
/// </summary>
internal sealed class ShellPlatform(Window window, ILocalizer l) : IShellPlatform
{
    private ContentDialog? _open;
    private ContentDialog? _guide;
    private bool _steppedAside;

    /// <summary>How many dialogs wait for the guide to have gone: it does not come back before they have been there.</summary>
    private int _coming;
    private int _over;

    /// <summary>The dialog that is open.</summary>
    public ContentDialog? Open => _open;

    /// <summary>A dialog or a file picker is over the window.</summary>
    public bool IsBusy => _over > 0;

    /// <summary>Raised when none is any longer.</summary>
    public event Action? Freed;

    public async Task<string?> PickFolderAsync()
    {
        var picker = new FolderPicker(window.AppWindow.Id) { SuggestedStartLocation = PickerLocationId.MusicLibrary };
        var result = await OverAsync(picker.PickSingleFolderAsync().AsTask);
        return result?.Path;
    }

    public async Task<string?> PickFileAsync(IReadOnlyList<string> extensions)
    {
        var picker = new FileOpenPicker(window.AppWindow.Id) { SuggestedStartLocation = PickerLocationId.Downloads };
        foreach (var ext in extensions)
        {
            picker.FileTypeFilter.Add(ext);
        }

        var result = await OverAsync(picker.PickSingleFileAsync().AsTask);
        return result?.Path;
    }

    public async Task<IReadOnlyList<string>> PickFilesAsync(IReadOnlyList<string> extensions)
    {
        var picker = new FileOpenPicker(window.AppWindow.Id) { SuggestedStartLocation = PickerLocationId.MusicLibrary };
        foreach (var ext in extensions)
        {
            picker.FileTypeFilter.Add(ext);
        }

        if (picker.FileTypeFilter.Count == 0)
        {
            picker.FileTypeFilter.Add("*");
        }

        var results = await OverAsync(picker.PickMultipleFilesAsync().AsTask);
        return results is null ? [] : results.Select(r => r.Path).Where(p => !string.IsNullOrEmpty(p)).ToList();
    }

    /// <summary>A file to save as one of <paramref name="extensions"/> (a playlist as .m3u8 or .csv), the first by default.</summary>
    public async Task<string?> PickSaveFileAsync(string suggestedName, IReadOnlyList<string> extensions)
    {
        var picker = new FileSavePicker(window.AppWindow.Id)
        {
            SuggestedFileName = suggestedName,
            DefaultFileExtension = extensions.Count > 0 ? extensions[0] : string.Empty,
            SuggestedStartLocation = PickerLocationId.MusicLibrary,
        };
        foreach (var extension in extensions)
        {
            picker.FileTypeChoices.Add(l.Get(extension == ".csv" ? "Picker_PlaylistCsv" : "Picker_Playlist"), new List<string> { extension });
        }

        var result = await OverAsync(picker.PickSaveFileAsync().AsTask);
        return result?.Path;
    }

    /// <summary>
    /// Opens web addresses only (sign-in steps and item links come from plugins, so other schemes
    /// are refused), with the app that handles them: the browser, or a service's own app where it
    /// registered for its links (Open in {Service}). Launcher.LaunchUriAsync may be called from
    /// desktop apps while the window is visible; it answers false when nothing was launched.
    /// </summary>
    public async void OpenUrl(string url)
    {
        if (!Uri.TryCreate(url, UriKind.Absolute, out var uri) || (uri.Scheme != Uri.UriSchemeHttps && uri.Scheme != Uri.UriSchemeHttp))
        {
            return;
        }

        try
        {
            if (!await Windows.System.Launcher.LaunchUriAsync(uri))
            {
                AppLog.Write($"nothing opened {uri.Host}", null);
            }
        }
        catch (Exception e)
        {
            // async void: an exception would end the app. The link simply does not open.
            AppLog.Write("opening a link failed", e);
        }
    }

    /// <summary>Explorer at a folder, or at a file's folder with the file selected; nothing for a path that is gone.</summary>
    public void ShowInExplorer(string path)
    {
        if (!Path.IsPathFullyQualified(path))
        {
            return;
        }

        var arguments = Directory.Exists(path) ? $"\"{path}\"" : File.Exists(path) ? $"/select,\"{path}\"" : null;
        if (arguments is not null)
        {
            Process.Start(new ProcessStartInfo("explorer.exe", arguments) { UseShellExecute = false });
        }
    }

    public void Restart() => AppHost.Window.Restart();

    public void CopyText(string text)
    {
        var package = new DataPackage();
        package.SetText(text);
        Clipboard.SetContent(package);
    }

    public async Task<bool> ConfirmAsync(string title, string body, string primary, string secondary, bool deletes = true)
    {
        var dialog = new ContentDialog
        {
            Title = title,
            Content = new TextBlock { Text = body, TextWrapping = TextWrapping.Wrap },
            PrimaryButtonText = primary,
            PrimaryButtonStyle = (Style)Application.Current.Resources[deletes ? "JfDangerPillStyle" : "JfAccentPillStyle"],
            CloseButtonText = secondary,
            DefaultButton = ContentDialogButton.Close, // Enter never deletes or allows by itself
        };
        return await ShowAsync(dialog) == ContentDialogResult.Primary;
    }

    public Task<bool> ShowDownloadSheetAsync(Jellyfesh.ViewModels.DownloadSheetViewModel sheet) => DownloadSheetDialog.ShowAsync(sheet, ShowAsync);

    public async Task<string?> PromptTextAsync(string title, string initial, string primary)
    {
        var box = new TextBox { Text = initial, SelectionStart = 0, SelectionLength = initial.Length };
        Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(box, title);
        var dialog = new ContentDialog
        {
            Title = title,
            Content = box,
            PrimaryButtonText = primary,
            CloseButtonText = l.Get("Action_Cancel"),
            DefaultButton = ContentDialogButton.Primary,
        };
        return await ShowAsync(dialog) == ContentDialogResult.Primary ? box.Text : null;
    }

    /// <summary>
    /// Shows a dialog over the window in the app's own look (Styles/Dialogs.xaml); only one
    /// ContentDialog may be open at a time. Its action is the one accent fill when Enter presses it;
    /// a dialog that says otherwise (a question that deletes, the welcome guide) has set its styles.
    /// </summary>
    public async Task<ContentDialogResult> ShowAsync(ContentDialog dialog)
    {
        if (window.Content?.XamlRoot is not { } root)
        {
            return ContentDialogResult.None;
        }

        if (_open is not null)
        {
            if (_guide is null || _open != _guide)
            {
                return ContentDialogResult.None;
            }

            // The guide gives its place to what was opened from it (ShowGuideAsync), however long it takes to go: one that came
            // back in between would have the click do nothing.
            _steppedAside = true;
            _coming++;
            _guide.Hide();
            var guide = _guide;
            for (var i = 0; i < 250 && _open == guide; i++)
            {
                await Task.Delay(20);
            }

            _coming--; // and from here to where it is the one that is open nothing else runs
            if (_open is not null)
            {
                return ContentDialogResult.None; // another was asked for at the same time (a double click) and has the place
            }
        }

        var resources = Application.Current.Resources;
        dialog.XamlRoot = root;
        dialog.Style = (Style)resources["JfDialogStyle"];
        if (dialog.DefaultButton == ContentDialogButton.Primary && dialog.ReadLocalValue(ContentDialog.PrimaryButtonStyleProperty) == DependencyProperty.UnsetValue)
        {
            dialog.PrimaryButtonStyle = (Style)resources["JfAccentPillStyle"];
        }

        // In the app's own theme: a popup has Windows', and WinUI's controls in it (a field, a switch) its accent.
        Theming.ThemeBrushes.ApplyToControls(dialog.Resources);
        var page = (FrameworkElement)window.Content;
        void Follow(FrameworkElement sender, object args) => dialog.RequestedTheme = sender.ActualTheme;
        Follow(page, page);
        page.ActualThemeChanged += Follow;
        _open = dialog;
        Presses.Follow(dialog);
        try
        {
            return await OverAsync(() =>
            {
                var shown = dialog.ShowAsync().AsTask();
                Sheets.Follow(dialog);
                return shown;
            });
        }
        finally
        {
            page.ActualThemeChanged -= Follow;
            _open = null;
        }
    }

    /// <summary>
    /// Shows a dialog that others are opened from (the plugin guide: a sign-in, a warning; Your Account: the
    /// question before Delete Account). It steps aside while one of them shows, as WinUI has one dialog at a
    /// time, and comes back as it was; it is over once the person closes it, or <paramref name="isOver"/> says
    /// so while another has its place.
    /// </summary>
    public Task ShowGuideAsync(ContentDialog guide, Func<bool>? isOver = null) => OverAsync(async () =>
    {
        _guide = guide;
        try
        {
            do
            {
                _steppedAside = false;
                await ShowAsync(guide);
                while (_steppedAside)
                {
                    await Task.Delay(150); // one may follow another: how to sign in, then the sign-in
                    if (_open is null && _coming == 0)
                    {
                        break;
                    }
                }
            }
            while (_steppedAside && isOver?.Invoke() != true);
        }
        finally
        {
            _guide = null;
        }

        return true;
    });

    private async Task<T> OverAsync<T>(Func<Task<T>> show)
    {
        _over++;
        try
        {
            return await show();
        }
        finally
        {
            if (--_over == 0)
            {
                Freed?.Invoke();
            }
        }
    }
}
