using System.ComponentModel;
using Jellyfesh.App.Controls;
using Jellyfesh.App.Shell;
using Jellyfesh.Drawing;
using Jellyfesh.ViewModels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using VirtualKey = Windows.System.VirtualKey;

namespace Jellyfesh.App.Views;

/// <summary>What the lyrics' menu shows (LyricsLookMenu.xaml); Now Playing opens it in a flyout at the place Drawing/LyricsLookPlace says.</summary>
public sealed partial class LyricsLookMenu : UserControl
{
    private FrameworkElement _page;
    private bool _syncing;

    public LyricsLookMenu()
    {
        ViewModel = AppHost.App.LyricsLook;
        InitializeComponent();
        _page = RowsPage;
        Fonts.Model = Weights.Model = Colours.Model = ViewModel;
        Colours.OwnAsked += OnOwnColourAsked;
        AutomationProperties.SetName(this, AppHost.L.Get("LyricsLook_Title"));
        ViewModel.PropertyChanged += OnModelChanged;
        ShowAlign();
        NameFont();
    }

    public LyricsLookViewModel ViewModel { get; }

    /// <summary>The menu as it opens: its rows from the first, as wide as it may be and as high as they need.</summary>
    public void Open(LyricsLookPlace place)
    {
        Width = place.Width;
        MaxHeight = place.Most;
        foreach (var page in new FrameworkElement[] { RowsPage, FontsPage, ColourPage })
        {
            page.Visibility = Bind.Visible(ReferenceEquals(page, RowsPage));
        }

        _page = RowsPage;
        RowsPage.ChangeView(null, 0, null, disableAnimation: true);
    }

    /// <summary>The page it shows, for the smoke test.</summary>
    internal void ShowFontsForSmokeTest() => OnFontClick(this, new RoutedEventArgs());

    /// <summary>One page takes the place of another, from the side it is further on.</summary>
    private void Go(FrameworkElement to)
    {
        var further = !ReferenceEquals(to, RowsPage);
        if (further)
        {
            // As high as the rows were, so that only its contents change.
            FontsPage.Height = Math.Max(RowsPage.ActualHeight, Math.Min(MaxHeight, 240));
        }

        Motion.Swap(_page, Movement.SectionLeaves(Motion.Moving, further), to, Movement.SectionComes(Motion.Moving, further));
        _page.Visibility = Visibility.Collapsed;
        to.Visibility = Visibility.Visible;
        _page = to;
    }

    private void OnFontClick(object sender, RoutedEventArgs e)
    {
        Go(FontsPage);
        Fonts.Open();
    }

    private void OnOwnColourAsked(object? sender, FrameworkElement swatch)
    {
        Picker.Color = LyricsColours.Colour(ViewModel.OwnColour);
        Go(ColourPage);
    }

    private void OnOwnColourChanged(ColorPicker sender, ColorChangedEventArgs args) => ViewModel.ChooseOwnColour(LyricsColours.Rgb(args.NewColor));

    private void OnBackClick(object sender, RoutedEventArgs e)
    {
        var from = _page;
        Go(RowsPage);
        if (ReferenceEquals(from, FontsPage))
        {
            FontButton.Focus(FocusState.Programmatic);
        }
    }

    private void OnSizeDoubleTapped(object sender, DoubleTappedRoutedEventArgs e) => ViewModel.ResetSize();

    private void OnAlignChecked(object sender, RoutedEventArgs e)
    {
        if (!_syncing)
        {
            ViewModel.AlignIndex = ReferenceEquals(sender, AlignCentre) ? 1 : 0;
        }
    }

    /// <summary>Up and Down go from row to row; what a row has for them (a slider's value) is Left's and Right's too.</summary>
    private void OnRowsKeyDown(object sender, KeyRoutedEventArgs e)
    {
        if (e.Key is VirtualKey.Up or VirtualKey.Down)
        {
            FocusManager.TryMoveFocus(
                e.Key == VirtualKey.Down ? FocusNavigationDirection.Next : FocusNavigationDirection.Previous,
                new FindNextElementOptions { SearchRoot = Rows });
            e.Handled = true;
        }
    }

    private void OnModelChanged(object? sender, PropertyChangedEventArgs e)
    {
        switch (e.PropertyName)
        {
            case nameof(LyricsLookViewModel.AlignIndex):
                ShowAlign();
                break;
            case nameof(LyricsLookViewModel.FontTitle):
                NameFont();
                break;
        }
    }

    private void ShowAlign()
    {
        _syncing = true;
        (ViewModel.AlignIndex == 1 ? AlignCentre : AlignStart).IsChecked = true;
        _syncing = false;
    }

    /// <summary>For Narrator: what the button chooses, and what is chosen.</summary>
    private void NameFont() => AutomationProperties.SetName(FontButton, $"{AppHost.L.Get("LyricsLook_Font")}, {ViewModel.FontTitle}");
}
