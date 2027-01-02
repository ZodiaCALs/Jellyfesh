using System.Collections.ObjectModel;
using Jellyfesh.App.Platform;
using Jellyfesh.App.Shell;
using Jellyfesh.Appearance;
using Jellyfesh.Core;
using Jellyfesh.ViewModels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using VirtualKey = Windows.System.VirtualKey;

namespace Jellyfesh.App.Views;

/// <summary>The lyrics' fonts (FontList.xaml), for the lyrics' menu and for Settings.</summary>
public sealed partial class FontList : UserControl
{
    private readonly ObservableCollection<FontRow> _rows = [];
    private IReadOnlyList<string> _installed = [];
    private bool _showing;

    public FontList()
    {
        InitializeComponent();
        List.ItemsSource = _rows;
    }

    /// <summary>Whose font the list chooses.</summary>
    public LyricsLookViewModel? Model { get; set; }

    /// <summary>The font a row's name is written in: its own, with the typeface's faces after it for what it lacks.</summary>
    public static FontFamily Face(string? value)
    {
        var look = AppHost.App.Look;
        return new FontFamily(value switch
        {
            null or "" => LookRules.FontFamily(look),
            "system" or "rounded" => LookRules.FontFamily(Typeface.System),
            "serif" => LookRules.FontFamily(Typeface.Serif),
            "mono" => LookRules.FontFamily(Typeface.Mono),
            _ when FontChoices.HasOnlySymbols(value) => LookRules.FontFamily(look), // its name would be a row of pictures
            _ => $"{FontChoices.ForXaml(value)}, {LookRules.FontFamily(Typeface.System)}",
        });
    }

    /// <summary>The list as it opens: whole, at the font in use, and ready to be searched.</summary>
    public async void Open()
    {
        Search.Text = string.Empty;
        Fill();
        Search.Focus(FocusState.Programmatic);
        _installed = await SystemFonts.FamiliesAsync();
        Fill();
    }

    private void OnSearchChanged(object sender, TextChangedEventArgs e) => Fill();

    private void Fill()
    {
        if (Model is not { } model)
        {
            return;
        }

        _showing = true;
        _rows.Clear();
        foreach (var row in model.Fonts(_installed, Search.Text))
        {
            _rows.Add(row);
        }

        None.Visibility = Bind.VisibleIfNone(_rows.Count);
        var chosen = _rows.FirstOrDefault(r => r.Value == model.Font);
        List.SelectedItem = chosen;
        _showing = false;
        if (chosen is not null)
        {
            List.UpdateLayout();
            List.ScrollIntoView(chosen, Search.Text.Length == 0 ? ScrollIntoViewAlignment.Leading : ScrollIntoViewAlignment.Default);
        }
    }

    private void OnChosen(object sender, SelectionChangedEventArgs e)
    {
        if (!_showing && List.SelectedItem is FontRow { Value: { } font })
        {
            Model?.ChooseFont(font);
        }
    }

    /// <summary>The heading is no font: nothing goes to it.</summary>
    private void OnRowShown(ListViewBase sender, ContainerContentChangingEventArgs args) =>
        args.ItemContainer.IsEnabled = args.ItemContainer.IsHitTestVisible = args.Item is FontRow { IsHeading: false };

    /// <summary>Down goes from the field into the list.</summary>
    private void OnSearchKeyDown(object sender, KeyRoutedEventArgs e)
    {
        if (e.Key == VirtualKey.Down && _rows.Count > 0)
        {
            var row = List.SelectedItem ?? _rows.FirstOrDefault(r => !r.IsHeading);
            List.ScrollIntoView(row);
            List.UpdateLayout();
            (List.ContainerFromItem(row) as ListViewItem)?.Focus(FocusState.Keyboard);
            e.Handled = true;
        }
    }
}
