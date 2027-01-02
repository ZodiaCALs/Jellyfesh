using Jellyfesh.App.Controls;
using Jellyfesh.App.Shell;
using Jellyfesh.App.Theming;
using Jellyfesh.Core;
using Jellyfesh.Drawing;
using Jellyfesh.ViewModels;
using Microsoft.UI.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Windows.Foundation;
using VirtualKey = Windows.System.VirtualKey;

namespace Jellyfesh.App.Views;

/// <summary>The top bar (TopBar.xaml). The window makes its places, tells it what is shown, and does what it asks for.</summary>
public sealed partial class TopBar : UserControl
{
    /// <summary>Back with the gap after it: the bar's fixed part before the mark. The mark's own room is TopBarFit's.</summary>
    private const double BackRoom = TopBarFit.Circle + 6;

    private readonly Dictionary<string, SidebarItem> _places = [];
    private readonly Dictionary<string, double> _widths = [];
    private Func<string, string, SidebarItem>? _make;
    private IReadOnlyList<string> _tags = [];
    private SidebarItem? _settings;
    private readonly string _placeholder;
    private TopBarForm? _form;
    private string? _place;

    public TopBar()
    {
        Search = AppHost.App.Search;
        InitializeComponent();
        _placeholder = Box.PlaceholderText;
    }

    /// <summary>Search's words: the bar's field is Search's own while the bar shows.</summary>
    public SearchViewModel Search { get; }

    /// <summary>The bar has the search field: Customize keeps Search among the places.</summary>
    public bool HasField { get; private set; }

    public event Action? BackRequested;

    public event Action? RefreshRequested;

    public event Action? OpenFilesRequested;

    /// <summary>Words were typed in the field: Search shows them.</summary>
    public event Action? SearchRequested;

    /// <summary>Esc in the empty field: out of it, and back from Search.</summary>
    public event Action? SearchLeft;

    /// <summary>A part of the bar moved, came or went: what the pointer reaches in it follows (TitleRegions).</summary>
    public event Action? PartsMoved;

    /// <summary>How the places show, for the smoke test, one of them, and a place between the controls (a share of the width).</summary>
    internal TopBarForm? Form => _form;

    internal SidebarItem PlaceForSmokeTest(string place) => _places[place];

    internal double EmptyForSmokeTest =>
        (Places.TransformToVisual(this).TransformPoint(new Point(Places.ActualWidth, 0)).X + Field.TransformToVisual(this).TransformPoint(new Point(0, 0)).X) / 2 / ActualWidth;

    /// <summary>What takes the pointer in the bar.</summary>
    internal IEnumerable<FrameworkElement> Parts =>
        [BackButton, .. Places.Children.OfType<FrameworkElement>(), Field, .. Tools.Children.OfType<FrameworkElement>()];

    /// <summary>Makes the places again: the look's order changed. <paramref name="make"/> makes one in a style.</summary>
    internal void Build(LookState look, Func<string, string, SidebarItem> make)
    {
        _make = make;
        _tags = [.. LookRules.SidebarTags(look).Where(tag => tag != "search")];
        HasField = LookRules.SidebarTags(look).Contains("search");
        Field.Visibility = Bind.Visible(HasField);
        _form = null;
        if (_settings is null)
        {
            _settings = make("settings", "JfPlaceCircleStyle");
            ToolTipService.SetToolTip(_settings, _settings.Label);
            Tools.Children.Add(_settings);
        }

        LayOut();
    }

    /// <summary>Marks the place shown; Settings has a button of its own, and Search's field its glass.</summary>
    public void Show(string? place)
    {
        _place = place;
        foreach (var (tag, item) in _places)
        {
            item.IsChecked = tag == place;
        }

        if (_settings is not null)
        {
            _settings.IsChecked = place == "settings";
        }

        Glass.Foreground = (Brush)Application.Current.Resources[place == "search" ? "JfAccentText" : "JfInk70"];
    }

    /// <summary>Whether there is a page to go back to.</summary>
    public bool CanGoBack
    {
        set => BackButton.IsEnabled = value;
    }

    /// <summary>The page's Refresh: there for a page that has one, a ring while the core reloads it.</summary>
    public void ShowRefresh(bool there, bool busy)
    {
        // Without one its place stays, so the field beside it keeps its width.
        RefreshButton.Opacity = there ? 1 : 0;
        RefreshButton.IsEnabled = there;
        RefreshButton.IsHitTestVisible = there;
        RefreshIcon.Visibility = Bind.Visible(!busy);
        RefreshRing.Visibility = Bind.Visible(busy);
        RefreshRing.IsActive = busy;
    }

    /// <summary>The library is being scanned: a ring, whose tooltip and name say how far it is.</summary>
    public void ShowScan(bool scanning, string words)
    {
        if (scanning != Scan.IsActive)
        {
            Scan.IsActive = scanning;
            Scan.Visibility = Bind.Visible(scanning);
            LayOut();
        }

        ToolTipService.SetToolTip(Scan, scanning ? words : null);
        Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(Scan, words);
    }

    /// <summary>The app's mark (another app icon was chosen).</summary>
    public Uri MarkIcon
    {
        set => MarkImage.Source = new BitmapImage(value);
    }

    /// <summary>The Search key: the focus goes into the field, its words chosen, so typing replaces them.</summary>
    public void FocusField()
    {
        Box.Focus(FocusState.Programmatic);
        Box.SelectAll();
    }

    private void OnSizeChanged(object sender, SizeChangedEventArgs e) => LayOut();

    /// <summary>The places and the field for the bar's width; the places are made again when their form changes.</summary>
    private void LayOut()
    {
        if (_make is null || _settings is null || ActualWidth <= 0)
        {
            return;
        }

        var tools = (3 * TopBarFit.Circle) + (2 * TopBarFit.Gap) + 8;
        var scan = Scan.IsActive ? 24 : 0;
        var room = ActualWidth - 20 - BackRoom - tools - scan;
        var fit = TopBarFit.For(room, [.. _tags.Select(NameWidth)], HasField);
        if (fit.Form != _form)
        {
            _form = fit.Form;
            MarkFrame.Visibility = Bind.Visible(fit.Form != TopBarForm.SmallAlone);
            Places.Children.Clear();
            _places.Clear();
            foreach (var tag in _tags)
            {
                var named = fit.Form == TopBarForm.Names;
                var item = _make(tag, named ? "JfPlacePillStyle" : "JfPlaceCircleStyle");
                item.FontFamily = FontFamily;
                if (!named)
                {
                    ToolTipService.SetToolTip(item, item.Label);
                    item.Width = item.Height = fit.Form == TopBarForm.Icons ? TopBarFit.Circle : TopBarFit.SmallCircle;
                }

                Places.Children.Add(item);
                _places[tag] = item;
            }

            Show(_place);
        }

        // A field too narrow for its placeholder says "Search", never a part of it.
        Field.Width = Math.Max(0, fit.Field);
        Box.PlaceholderText = WordsWidth(_placeholder, FontWeights.Normal) + Box.Padding.Left + Box.Padding.Right + 2 <= fit.Field ? _placeholder : AppHost.L.Get(MainWindow.PlaceName("search"));
        PartsMoved?.Invoke();
    }

    /// <summary>How wide a place's name is while its place is shown (semibold, in the look's face).</summary>
    private double NameWidth(string tag) => WordsWidth(AppHost.L.Get(MainWindow.PlaceName(tag)), FontWeights.SemiBold);

    private double WordsWidth(string words, Windows.UI.Text.FontWeight weight)
    {
        if (!_widths.TryGetValue(words, out var width))
        {
            var block = new TextBlock { Text = words, FontSize = LookResources.Type(13), FontWeight = weight, FontFamily = FontFamily };
            block.Measure(new Size(double.PositiveInfinity, double.PositiveInfinity));
            width = _widths[words] = Math.Ceiling(block.DesiredSize.Width);
        }

        return width;
    }

    /// <summary>Another face, or another text size: the words are measured again.</summary>
    internal void NamesChanged(FontFamily face)
    {
        FontFamily = face;
        _widths.Clear();
        _form = null;
        LayOut();
    }

    private void OnBackClick(object sender, RoutedEventArgs e) => BackRequested?.Invoke();

    private void OnRefreshClick(object sender, RoutedEventArgs e) => RefreshRequested?.Invoke();

    private void OnOpenFilesClick(object sender, RoutedEventArgs e) => OpenFilesRequested?.Invoke();

    private void OnBoxTextChanged(object sender, TextChangedEventArgs e)
    {
        if (Box.FocusState != FocusState.Unfocused && !string.IsNullOrWhiteSpace(Box.Text))
        {
            SearchRequested?.Invoke();
        }
    }

    private void OnBoxKeyDown(object sender, KeyRoutedEventArgs e)
    {
        if (e.Key == VirtualKey.Enter)
        {
            if (!string.IsNullOrWhiteSpace(Box.Text))
            {
                SearchRequested?.Invoke();
                Search.SubmitCommand.Execute(null);
            }

            e.Handled = true;
        }
        else if (e.Key == VirtualKey.Escape)
        {
            // Esc clears the words; without any it goes back, as anywhere else.
            if (Box.Text.Length > 0)
            {
                Box.Text = string.Empty;
            }
            else
            {
                SearchLeft?.Invoke();
            }

            e.Handled = true;
        }
    }
}
