using System.ComponentModel;
using Jellyfesh.Core;
using Jellyfesh.ViewModels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Windows.Foundation;
using Windows.UI;

namespace Jellyfesh.App.Controls;

/// <summary>
/// The colours of the words that are sung (ADR-0059), as round swatches: the cover's own, the accent, eight more, and one of the
/// person's own, which opens a picker (<see cref="OwnAsked"/>) and shows all hues until there is one.
/// </summary>
public sealed partial class LyricsColours : UserControl
{
    private static int _made;

    private readonly VariableSizedWrapGrid _all = new() { Orientation = Orientation.Horizontal, ItemWidth = Side, ItemHeight = Side };
    private LyricsLookViewModel? _model;
    private bool _showing;

    /// <summary>A swatch with the room for its ring.</summary>
    private const double Side = 44;

    public LyricsColours()
    {
        IsTabStop = false;
        Content = _all;
    }

    /// <summary>Custom Colour… was chosen, also once more: its swatch, for a picker to open at.</summary>
    public event EventHandler<FrameworkElement>? OwnAsked;

    public LyricsLookViewModel? Model
    {
        get => _model;
        set
        {
            if (_model is not null)
            {
                _model.PropertyChanged -= OnModelChanged;
            }

            _model = value;
            _all.Children.Clear();
            if (value is null)
            {
                return;
            }

            value.PropertyChanged += OnModelChanged;
            var group = $"LyricsColour{++_made}";
            for (var i = 0; i < value.Colours.Count; i++)
            {
                var (index, colour) = (i, value.Colours[i]);
                var swatch = new RadioButton { GroupName = group, Style = (Style)Application.Current.Resources["JfSwatchStyle"], Background = Ink(colour.Colour) };
                AutomationProperties.SetName(swatch, colour.Name);
                ToolTipService.SetToolTip(swatch, colour.Name);
                swatch.Checked += (_, _) =>
                {
                    if (!_showing)
                    {
                        Model?.ChooseColour(index);
                    }
                };
                if (colour.Colour is null)
                {
                    swatch.Click += (_, _) =>
                    {
                        if (Model?.MayChooseWithPro() == true)
                        {
                            OwnAsked?.Invoke(this, swatch);
                        }
                    };
                }

                _all.Children.Add(swatch);
            }

            Show();
        }
    }

    /// <summary>What the picker says, as the setting keeps it.</summary>
    public static uint Rgb(Color colour) => ((uint)colour.R << 16) | ((uint)colour.G << 8) | colour.B;

    public static Color Colour(uint rgb) => Color.FromArgb(255, (byte)(rgb >> 16), (byte)(rgb >> 8), (byte)rgb);

    private void OnModelChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName is nameof(LyricsLookViewModel.ColourIndex) or nameof(LyricsLookViewModel.OwnColour))
        {
            Show();
        }
    }

    private void Show()
    {
        var own = (RadioButton)_all.Children[^1];
        _showing = true;
        ((RadioButton)_all.Children[_model!.ColourIndex]).IsChecked = true;
        _showing = false;
        own.Background = own.IsChecked == true ? new SolidColorBrush(Colour(_model.OwnColour)) : AllHues();
    }

    /// <summary>A swatch's colour: as the line is drawn in it (Controls/LyricsLook).</summary>
    private static Brush Ink(LyricsHighlight? colour) => colour switch
    {
        LyricsHighlight.Custom c => new SolidColorBrush(Colour(c.Rgb)),
        LyricsHighlight.Accent => (Brush)Application.Current.Resources["JfAccentText"],
        LyricsHighlight.Artwork => (Brush)Application.Current.Resources["JfInk90"],
        _ => AllHues(),
    };

    private static LinearGradientBrush AllHues()
    {
        var hues = new LinearGradientBrush { StartPoint = new Point(0, 0), EndPoint = new Point(1, 1) };
        foreach (var (rgb, at) in new[] { (0xFF5A5Fu, 0.0), (0xFFD60Au, 0.3), (0x30D158u, 0.5), (0x5E9EFFu, 0.7), (0xBF5AF2u, 1.0) })
        {
            hues.GradientStops.Add(new GradientStop { Color = Colour(rgb), Offset = at });
        }

        return hues;
    }
}
