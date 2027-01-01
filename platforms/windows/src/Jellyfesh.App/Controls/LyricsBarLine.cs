using System.ComponentModel;
using Jellyfesh.App.Shell;
using Jellyfesh.App.Theming;
using Jellyfesh.Core;
using Jellyfesh.Drawing;
using Jellyfesh.ViewModels;
using Microsoft.UI.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;

namespace Jellyfesh.App.Controls;

/// <summary>
/// One line of the lyrics bar (the player bar, the mini player, the line under Now Playing's cover,
/// Desktop Lyrics): on one row, with its translation under it when Show Translations is on. Its text is a
/// <see cref="SungText"/>, as in Now Playing, so it stays still while it is sung: a word-timed line fills
/// word by word in the highlight colour (<see cref="ApplySweep"/>), any other shows whole. It stays until
/// the next one begins, and dims in a long pause as Now Playing's does. It keeps to its column
/// (docs/ui.md, v0.0.9): a line that is lit as a whole and the translation end with "…", a word-filled
/// one that is too long fades out at its end.
/// </summary>
public sealed partial class LyricsBarLine : StackPanel
{
    public static readonly DependencyProperty LineProperty =
        DependencyProperty.Register(nameof(Line), typeof(LyricLineViewModel), typeof(LyricsBarLine), new PropertyMetadata(null, (d, e) => ((LyricsBarLine)d).OnLineChanged((LyricLineViewModel?)e.OldValue)));

    public static readonly DependencyProperty LineFontSizeProperty =
        DependencyProperty.Register(nameof(LineFontSize), typeof(double), typeof(LyricsBarLine), new PropertyMetadata(13.0, (d, _) => ((LyricsBarLine)d).ApplyType()));

    public static readonly DependencyProperty DimProperty =
        DependencyProperty.Register(nameof(Dim), typeof(bool), typeof(LyricsBarLine), new PropertyMetadata(false, (d, _) => ((LyricsBarLine)d).OnDimChanged()));

    private readonly SungText _text = new() { OneRow = true };
    private readonly TextBlock _translation = new() { TextWrapping = TextWrapping.NoWrap, TextTrimming = TextTrimming.CharacterEllipsis, Visibility = Visibility.Collapsed };
    private Brush? _highlight;
    private Brush? _onCover;
    private SolidColorBrush? _faintWhite;
    private SweepState? _sweep;
    private double _lineHeight;
    private string? _font;
    private Windows.UI.Text.FontWeight _weight = FontWeights.SemiBold;

    public LyricsBarLine()
    {
        AutomationProperties.SetAccessibilityView(_translation, AccessibilityView.Raw);
        Children.Add(_text);
        Children.Add(_translation);
        ApplyType();
        Loaded += (_, _) =>
        {
            AppHost.App.PropertyChanged += OnAppChanged;
            _text.Edge = LyricsLook.Edge(AppHost.App.Settings.LyricsGradual);
            ApplyLook();
        };
        Unloaded += (_, _) => AppHost.App.PropertyChanged -= OnAppChanged;
    }

    /// <summary>The bar's line (LyricsBarPresenter.Line or Next), or null for none.</summary>
    public LyricLineViewModel? Line
    {
        get => (LyricLineViewModel?)GetValue(LineProperty);
        set => SetValue(LineProperty, value);
    }

    public double LineFontSize
    {
        get => (double)GetValue(LineFontSizeProperty);
        set => SetValue(LineFontSizeProperty, value);
    }

    /// <summary>The line's height in ems, where its room is measured by it (the mini player); 0 is the type's own.</summary>
    public double LineHeight
    {
        get => _lineHeight;
        set
        {
            _lineHeight = value;
            ApplyType();
        }
    }

    /// <summary>Desktop Lyrics' next line: quieter, not swept, and only its own words, so that the window has room for both lines.</summary>
    public bool Dim
    {
        get => (bool)GetValue(DimProperty);
        set => SetValue(DimProperty, value);
    }

    /// <summary>The colour sung words light up in: the look's own colour (ADR-0020), or the accent when null.</summary>
    public Brush? Highlight
    {
        get => _highlight;
        set
        {
            if (!ReferenceEquals(_highlight, value))
            {
                _highlight = value;
                ApplyInk(TimeSpan.Zero);
            }
        }
    }

    /// <summary>Over a cover: the line's ink there (white), whatever the theme's is; null on the theme's own surfaces.</summary>
    public Brush? OnCover
    {
        get => _onCover;
        set
        {
            _onCover = value;
            ApplyInk(TimeSpan.Zero);
        }
    }

    /// <summary>Shows how much of the line is sung (LyricsBarPresenter.Sweep); null lights it as a whole.</summary>
    public void ApplySweep(SweepState? sweep)
    {
        _sweep = sweep;
        ApplyInk(TimeSpan.Zero);
    }

    private void OnAppChanged(object? sender, PropertyChangedEventArgs e)
    {
        switch (e.PropertyName)
        {
            case nameof(AppViewModel.Settings):
                // Gradual Change (ADR-0051): one line has no more of it than the soft edge of a word.
                _text.Edge = LyricsLook.Edge(AppHost.App.Settings.LyricsGradual);
                break;
            case nameof(AppViewModel.Look):
                ApplyLook();
                break;
            case nameof(AppViewModel.WordStyle):
                ApplyInk(TimeSpan.Zero);
                break;
        }
    }

    /// <summary>The lyrics' font and weight (ADR-0059); how large the line is stays the bar's.</summary>
    private void ApplyLook()
    {
        var (font, weight) = (LookRules.LyricsFontFamily(AppHost.App.Look), LyricsLook.BarWeight(AppHost.App.Look));
        if (font != _font || weight.Weight != _weight.Weight)
        {
            (_font, _weight) = (font, weight);
            _text.SetFont(new FontFamily(font));
            _translation.FontFamily = new FontFamily(font);
            ApplyType();
        }
    }

    private void OnLineChanged(LyricLineViewModel? old)
    {
        if (old is not null)
        {
            old.PropertyChanged -= OnLinePropertyChanged;
        }

        // The sweep the bar last told of was the line before's.
        _sweep = null;
        if (Line is not { } line)
        {
            _text.Shown = LyricText.Of(string.Empty, []);
            _translation.Visibility = Visibility.Collapsed;
            AutomationProperties.SetName(this, string.Empty);
            return;
        }

        line.PropertyChanged += OnLinePropertyChanged;
        _text.Shown = line.Shown;
        _translation.Text = line.Translation ?? string.Empty;
        FlowDirection = line.Direction == Core.TextDirection.Rtl ? FlowDirection.RightToLeft : FlowDirection.LeftToRight;
        AutomationProperties.SetName(this, line.IsInstrumental ? AppHost.L.Get("Sorting_Instrumental") : line.Text);
        ShowTranslation();
        ApplyInk(TimeSpan.Zero);
    }

    private void OnLinePropertyChanged(object? sender, PropertyChangedEventArgs e)
    {
        switch (e.PropertyName)
        {
            case nameof(LyricLineViewModel.TranslationVisible):
                ShowTranslation();
                break;
            case nameof(LyricLineViewModel.IsActive):
                ApplyInk(LyricsLook.Change(gradual: false, Motion.Moving)); // it dims in a long pause
                break;
        }
    }

    /// <summary>Only the line's own words, without its translation: the mini player has one row for them.</summary>
    public bool OnlyWords { get; set; }

    private void OnDimChanged()
    {
        ShowTranslation();
        ApplyInk(TimeSpan.Zero);
    }

    private void ShowTranslation() => _translation.Visibility = Bind.Visible(!Dim && !OnlyWords && Line is { TranslationVisible: true });

    private void ApplyType()
    {
        _text.SetType(LineFontSize, _weight, LineHeight, TextAlignment.Start);
        _translation.FontSize = Math.Max(10, Math.Round(LineFontSize * 0.8));
        ApplyInk(TimeSpan.Zero);
    }

    /// <summary>
    /// The line being sung in the highlight colour over ink-70, or in ink-90 when it is lit as a whole; ink-30
    /// once it is over in a long pause, as in Now Playing; Desktop Lyrics' next line in ink-50.
    /// </summary>
    private void ApplyInk(TimeSpan change)
    {
        if (Line is not { } line)
        {
            return;
        }

        var res = Application.Current.Resources;
        var (style, moment) = (AppHost.App.WordStyle, AppHost.App.LyricsBar.Moment);
        var words = line.HasWords && style.Light != WordLight.Line && _sweep is { } told && told.Line == line.Index ? _sweep : null;
        if (_onCover is { } white)
        {
            if (words is { } over)
            {
                _text.Show(line, over, moment, style, white, _faintWhite ??= new SolidColorBrush(Windows.UI.Color.FromArgb(158, 255, 255, 255)), change); // ink-70 in the dark
            }
            else
            {
                _text.Show(white, change);
            }

            return;
        }

        var quiet = Dim ? "JfInk50" : line.IsActive ? null : "JfInk30";
        _translation.Foreground = (Brush)res[quiet ?? "JfInk70"];
        if (quiet is not null)
        {
            _text.Show((Brush)res[quiet], change);
        }
        else if (words is { } sweep)
        {
            _text.Show(line, sweep, moment, style, _highlight ?? (Brush)res["JfAccentText"], (Brush)res["JfInk70"], change);
        }
        else
        {
            _text.Show((Brush)res["JfInk90"], change);
        }
    }
}
