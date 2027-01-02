using System.ComponentModel;
using Jellyfesh.Core;
using Jellyfesh.ViewModels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Windows.UI.Text;

namespace Jellyfesh.App.Controls;

/// <summary>The weights the lyrics can have, side by side, each "Aa" in its own (ADR-0059): Regular, Medium, Semibold, Bold, Heavy.</summary>
public sealed partial class LyricsWeights : UserControl
{
    private static int _made;

    private readonly Dictionary<LyricsWeight, RadioButton> _segments = [];
    private LyricsLookViewModel? _model;
    private bool _showing;

    public LyricsWeights()
    {
        IsTabStop = false;
        var group = $"LyricsWeight{++_made}"; // the menu and Settings each have a row
        var row = new Grid();
        foreach (var weight in LyricsLookViewModel.Weights)
        {
            var segment = new RadioButton
            {
                GroupName = group,
                Style = (Style)Application.Current.Resources["JfSegmentStyle"],
                Content = "Aa",
                FontWeight = new FontWeight { Weight = LookRules.LyricsFontWeight(LookState.Default with { LyricsWeight = weight }) },
            };
            segment.Checked += (_, _) =>
            {
                if (!_showing)
                {
                    Model?.ChooseWeight(weight);
                }
            };
            Grid.SetColumn(segment, row.ColumnDefinitions.Count);
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            row.Children.Add(segment);
            _segments[weight] = segment;
        }

        Content = new Border { Style = (Style)Application.Current.Resources["JfSegmentTrackStyle"], Child = row };
    }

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
            if (value is null)
            {
                return;
            }

            value.PropertyChanged += OnModelChanged;
            foreach (var (weight, segment) in _segments)
            {
                var name = value.WeightNames[LyricsLookViewModel.Weights.ToList().IndexOf(weight)];
                AutomationProperties.SetName(segment, name);
                ToolTipService.SetToolTip(segment, name);
            }

            Show();
        }
    }

    private void OnModelChanged(object? sender, PropertyChangedEventArgs e)
    {
        // Told also when a choice was not taken (without Jellyfesh Pro): it goes back.
        if (e.PropertyName == nameof(LyricsLookViewModel.Weight))
        {
            Show();
        }
    }

    private void Show()
    {
        _showing = true;
        _segments[_model!.Weight].IsChecked = true;
        _showing = false;
    }
}
