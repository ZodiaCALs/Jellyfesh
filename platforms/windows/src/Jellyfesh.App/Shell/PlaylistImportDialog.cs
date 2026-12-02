using Jellyfesh.ViewModels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace Jellyfesh.App.Shell;

/// <summary>
/// A CSV playlist import's sheet (docs/ui.md v0.0.10, "CSV playlists"): while it searches, "Finding
/// Songs… {done} of {total}" with a bar and Cancel, which keeps the songs found so far and goes on to
/// the result; then "{found} of {total} songs found", the songs not found by title and artist, and
/// Done. It follows the import's view model, which follows the core.
/// </summary>
internal static class PlaylistImportDialog
{
    public static async void Show(PlaylistImportViewModel import)
    {
        try
        {
            var l = AppHost.L;
            var resources = Application.Current.Resources;
            var progressText = new TextBlock { Style = (Style)resources["JfBodyText"] };
            var progress = new ProgressBar { Maximum = 100 };
            var result = new TextBlock { Style = (Style)resources["JfBodyText"], TextWrapping = TextWrapping.Wrap };
            var notFound = new TextBlock { Style = (Style)resources["JfBodyText"], FontWeight = Microsoft.UI.Text.FontWeights.SemiBold, Text = l.Get("PlaylistImport_NotFound") };
            var missing = new ListView { ItemsSource = import.Missing, SelectionMode = ListViewSelectionMode.None, MaxHeight = 280 };
            var panel = new StackPanel { Spacing = 12, MinWidth = 320 };
            foreach (var part in new UIElement[] { progressText, progress, result, notFound, missing })
            {
                panel.Children.Add(part);
            }

            var dialog = new ContentDialog { Content = panel, DefaultButton = ContentDialogButton.Close };

            void Follow()
            {
                var finished = import.IsFinished;
                dialog.Title = import.Name;
                progressText.Text = import.ProgressText;
                progress.Value = import.Percent;
                progressText.Visibility = Bind.Visible(!finished);
                progress.Visibility = Bind.Visible(!finished);
                progress.IsIndeterminate = import.IsCancelling;
                result.Text = import.ResultText;
                result.Visibility = Bind.Visible(finished && import.ResultText.Length > 0);
                notFound.Visibility = Bind.Visible(finished && import.HasMissing);
                missing.Visibility = Bind.Visible(finished && import.HasMissing);
                dialog.CloseButtonText = l.Get(finished ? "PlaylistImport_Done" : "Action_Cancel");
            }

            import.PropertyChanged += (_, _) => Follow();
            dialog.Closing += (_, e) =>
            {
                // While it searches, Cancel (or Esc) stops the search and waits for the result.
                if (!import.IsFinished)
                {
                    e.Cancel = true;
                    import.Cancel();
                }
            };
            Follow();
            await AppHost.Platform.ShowAsync(dialog);
        }
        catch (Exception e)
        {
            // async void: an exception would end the app.
            AppLog.Write("the playlist import's sheet failed", e);
        }
    }
}
