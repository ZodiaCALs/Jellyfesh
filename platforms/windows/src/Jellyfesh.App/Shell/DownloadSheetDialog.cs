using Jellyfesh.Core;
using Jellyfesh.ViewModels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;

namespace Jellyfesh.App.Shell;

/// <summary>
/// The Download sheet, "Download “{name}”" (docs/ui.md, "Download"; ADR-0041): the Folder with Change…, the Quality,
/// What to Include (Add Missing Tags, the tags written, greyed while they change nothing, Save .lrc Files and Save Cover
/// Image), the File Names preview, Use These Settings Next Time and Don't Ask Again, then Cancel and Download (the
/// default button). It follows its view model (DownloadSheetViewModel), which holds the rules.
/// </summary>
internal static class DownloadSheetDialog
{
    /// <summary>Shows the sheet; true for Download.</summary>
    public static async Task<bool> ShowAsync(DownloadSheetViewModel sheet, Func<ContentDialog, Task<ContentDialogResult>> show)
    {
        var l = AppHost.L;
        var resources = Application.Current.Resources;
        var dialog = new ContentDialog
        {
            Title = sheet.Title,
            PrimaryButtonText = l.Get("Menu_Download"),
            CloseButtonText = l.Get("Action_Cancel"),
            DefaultButton = ContentDialogButton.Primary,
        };

        TextBlock Heading(string text) => new()
        {
            Text = text,
            Style = (Style)resources["JfBodyText"],
            FontWeight = Microsoft.UI.Text.FontWeights.SemiBold,
            Margin = new Thickness(0, 8, 0, 0),
        };
        TextBlock Note(string text) => new() { Text = text, Style = (Style)resources["JfSecondaryBodyText"], TextWrapping = TextWrapping.Wrap };

        // Folder, with Change….
        var folder = new TextBlock { Style = (Style)resources["JfBodyText"], TextWrapping = TextWrapping.Wrap, VerticalAlignment = VerticalAlignment.Center };
        var change = new Button { Content = l.Get("DownloadSheet_Change"), Style = (Style)resources["JfChipButtonStyle"] };
        change.Click += (_, _) => sheet.ChangeFolderCommand.Execute(null);
        var folderRow = new Grid { ColumnSpacing = 12 };
        folderRow.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        folderRow.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        Grid.SetColumn(change, 1);
        folderRow.Children.Add(folder);
        folderRow.Children.Add(change);

        // Quality.
        var quality = new ComboBox { MinWidth = 180 };
        foreach (var q in DownloadSettingsViewModel.Qualities)
        {
            quality.Items.Add(QualityName(q, l));
        }

        AutomationProperties.SetName(quality, l.Get("DownloadSheet_Quality"));
        quality.SelectedIndex = sheet.QualityIndex;
        quality.SelectionChanged += (_, _) => sheet.QualityIndex = Math.Max(0, quality.SelectedIndex);
        var originalNote = Note(l.Get("DownloadSheet_OriginalHint"));

        // What to Include.
        var addMissing = new ToggleSwitch { Header = l.Get("DownloadSheet_AddMissing"), IsOn = sheet.AddMissingTags };
        addMissing.Toggled += (_, _) => sheet.AddMissingTags = addMissing.IsOn;
        var tags = new VariableSizedWrapGrid { Orientation = Orientation.Horizontal, ItemWidth = 160 };
        AutomationProperties.SetName(tags, l.Get("DownloadSheet_Tags"));
        var boxes = new List<CheckBox>();
        foreach (var tag in sheet.Tags)
        {
            var box = new CheckBox { Content = tag.Name, IsChecked = tag.IsChecked };
            box.Checked += (_, _) => tag.IsChecked = true;
            box.Unchecked += (_, _) => tag.IsChecked = false;
            tags.Children.Add(box);
            boxes.Add(box);
        }

        var lrc = new ToggleSwitch { Header = l.Get("DownloadSheet_Lrc"), IsOn = sheet.SaveLrcFiles };
        lrc.Toggled += (_, _) => sheet.SaveLrcFiles = lrc.IsOn;
        var cover = new ToggleSwitch { Header = l.Get("DownloadSheet_Cover"), IsOn = sheet.SaveCoverImage };
        cover.Toggled += (_, _) => sheet.SaveCoverImage = cover.IsOn;

        // Use These Settings Next Time and Don't Ask Again.
        var nextTime = new CheckBox { Content = l.Get("DownloadSheet_UseNextTime"), IsChecked = sheet.UseNextTime };
        nextTime.Checked += (_, _) => sheet.UseNextTime = true;
        nextTime.Unchecked += (_, _) => sheet.UseNextTime = false;
        var dontAsk = new CheckBox { Content = l.Get("DownloadSheet_DontAskAgain"), IsChecked = sheet.DontAskAgain };
        dontAsk.Checked += (_, _) => sheet.DontAskAgain = true;
        dontAsk.Unchecked += (_, _) => sheet.DontAskAgain = false;
        var dontAskNote = Note(l.Get("DownloadSheet_DontAskNote"));

        var panel = new StackPanel { Spacing = 8, MinWidth = 420 };
        panel.Children.Add(Heading(l.Get("DownloadSheet_Folder")));
        panel.Children.Add(folderRow);
        panel.Children.Add(Heading(l.Get("DownloadSheet_Quality")));
        panel.Children.Add(quality);
        panel.Children.Add(originalNote);
        panel.Children.Add(Heading(l.Get("DownloadSheet_WhatToInclude")));
        panel.Children.Add(Note(l.Get("DownloadSheet_TagsHint")));
        panel.Children.Add(addMissing);
        panel.Children.Add(Note(l.Get("DownloadSheet_AddMissingHint")));
        panel.Children.Add(tags);
        panel.Children.Add(lrc);
        panel.Children.Add(Note(l.Get("DownloadSheet_LrcHint")));
        panel.Children.Add(cover);
        panel.Children.Add(Note(l.Get("DownloadSheet_CoverHint")));
        if (sheet.HasNamePreview)
        {
            panel.Children.Add(Heading(l.Get("DownloadSheet_FileNames")));
            panel.Children.Add(new TextBlock { Text = sheet.NamePreview, Style = (Style)resources["JfBodyText"], TextWrapping = TextWrapping.Wrap, IsTextSelectionEnabled = true });
        }

        panel.Children.Add(nextTime);
        panel.Children.Add(dontAsk);
        panel.Children.Add(dontAskNote);
        dialog.Content = new ScrollViewer { Content = panel, MaxHeight = 560, VerticalScrollBarVisibility = ScrollBarVisibility.Auto };

        void Follow()
        {
            folder.Text = sheet.Folder;
            originalNote.Visibility = Bind.Visible(sheet.IsOriginal);
            // A panel has no IsEnabled of its own: each checkbox is greyed.
            foreach (var box in boxes)
            {
                box.IsEnabled = sheet.TagsApply;
            }
            nextTime.IsEnabled = sheet.UseNextTimeEnabled;
            if (nextTime.IsChecked != sheet.UseNextTime)
            {
                nextTime.IsChecked = sheet.UseNextTime;
            }

            dontAskNote.Visibility = Bind.Visible(sheet.DontAskAgain);
        }

        sheet.PropertyChanged += (_, _) => Follow();
        Follow();
        return await show(dialog) == ContentDialogResult.Primary;
    }

    private static string QualityName(DownloadQuality quality, Formatting.ILocalizer l) => l.Get(quality switch
    {
        DownloadQuality.High => "DownloadSheet_High",
        DownloadQuality.Normal => "DownloadSheet_Normal",
        DownloadQuality.Low => "DownloadSheet_Low",
        _ => "DownloadSheet_Original",
    });
}
