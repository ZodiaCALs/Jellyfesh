using Jellyfesh.Core;
using Jellyfesh.ViewModels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;

namespace Jellyfesh.App.Shell;

/// <summary>
/// AI Sorting's sheet, "Sort “{name}”" (docs/ui.md, "AI Sorting"; ADR-0030): Group By, the text
/// model's download the first time a grouping needs it, "Sorting… 42%" with Cancel, then the groups
/// with their song counts and Sort Playlist and Make a Playlist for Each Group. It follows its view
/// model (SortSheetViewModel), which follows the core. Sort… opens the Pro sheet instead while Pro is
/// inactive.
/// </summary>
internal static class SortDialog
{
    /// <summary>Sort… for a Jellyfesh playlist or a source playlist named <paramref name="name"/>.</summary>
    public static void Open(Collection collection, string name) =>
        AppHost.App.Pro.Require(() => Show(new SortSheetViewModel(AppHost.Services, collection, name)));

    private static async void Show(SortSheetViewModel sheet)
    {
        try
        {
            var l = AppHost.L;
            var resources = Application.Current.Resources;
            var dialog = new ContentDialog { Title = sheet.Title, CloseButtonText = l.Get("PlaylistImport_Done"), DefaultButton = ContentDialogButton.Close };

            // Group By: Language, Singer, Style, Mood.
            var heading = new TextBlock { Text = l.Get("Sorting_GroupBy"), Style = (Style)resources["JfBodyText"], FontWeight = Microsoft.UI.Text.FontWeights.SemiBold };
            var choices = new StackPanel { Orientation = Orientation.Horizontal };
            AutomationProperties.SetName(choices, l.Get("Sorting_GroupBy"));
            foreach (var by in sheet.Facets)
            {
                var choice = new RadioButton { Content = GroupWords.Facet(by, l), GroupName = "SortGroupBy", Style = (Style)resources["JfSegmentStyle"] };
                choice.Checked += (_, _) => sheet.Choose(by);
                choices.Children.Add(choice);
            }

            var segment = new Border { Style = (Style)resources["JfSegmentGroupStyle"], HorizontalAlignment = HorizontalAlignment.Left, Child = choices };

            // The step: the model's download, the grouping's progress, or why it failed.
            var step = new TextBlock { Style = (Style)resources["JfSecondaryBodyText"], TextWrapping = TextWrapping.Wrap };
            var progress = new ProgressBar { Maximum = 100 };
            var download = Button(l.Get("Sorting_Download"), sheet.Download, resources);
            var cancel = Button(l.Get("Action_Cancel"), sheet.Cancel, resources);
            var tryAgain = Button(l.Get("Sorting_TryAgain"), sheet.TryAgain, resources);
            var stepButtons = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8, Children = { download, cancel, tryAgain } };

            // The groups, then what to do with them.
            var groups = new ListView { ItemsSource = sheet.GroupLines, SelectionMode = ListViewSelectionMode.None, MaxHeight = 280 };
            var sortPlaylist = Button(l.Get("Sorting_SortPlaylist"), () =>
            {
                sheet.SortPlaylist();
                dialog.Hide();
            }, resources);
            var makePlaylists = Button(l.Get("Sorting_MakePlaylists"), () =>
            {
                sheet.MakePlaylists();
                dialog.Hide();
            }, resources);
            var actions = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8, Children = { sortPlaylist, makePlaylists } };

            var panel = new StackPanel { Spacing = 12, MinWidth = 360 };
            foreach (var part in new UIElement[] { heading, segment, step, progress, stepButtons, groups, actions })
            {
                panel.Children.Add(part);
            }

            dialog.Content = panel;

            void Follow()
            {
                step.Text = sheet.StepText;
                step.Visibility = Bind.VisibleIf(sheet.StepText);
                progress.Value = sheet.Percent;
                progress.Visibility = Bind.Visible(sheet.IsDownloading || sheet.IsRunning);
                download.Visibility = Bind.Visible(sheet.ShowsDownload);
                cancel.Visibility = Bind.Visible(sheet.IsDownloading || sheet.IsRunning);
                tryAgain.Visibility = Bind.Visible(sheet.HasFailed && sheet.By is not null);
                groups.Visibility = Bind.VisibleIfAny(sheet.GroupLines.Count);
                sortPlaylist.Visibility = Bind.Visible(sheet.CanSortPlaylist);
                makePlaylists.Visibility = Bind.Visible(sheet.CanMakePlaylists);
            }

            sheet.PropertyChanged += (_, _) => Follow();
            sheet.GroupLines.CollectionChanged += (_, _) => Follow();

            // A facet that needs Pro: the Pro sheet, which can only open once this one is closed.
            sheet.ProNeeded += () =>
            {
                dialog.Hide();
                AppHost.App.Pro.OpenSheetCommand.Execute(null);
            };
            Follow();
            await AppHost.Platform.ShowAsync(dialog);
            sheet.Close(); // a grouping still running is cancelled
        }
        catch (Exception e)
        {
            // async void: an exception would end the app.
            AppLog.Write("the Sort sheet failed", e);
        }
    }

    private static Button Button(string text, Action click, ResourceDictionary resources)
    {
        var button = new Button { Content = text, Style = (Style)resources["JfChipButtonStyle"] };
        button.Click += (_, _) => click();
        return button;
    }
}
