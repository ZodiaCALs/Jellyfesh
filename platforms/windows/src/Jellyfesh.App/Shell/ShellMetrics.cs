using System.ComponentModel;
using Jellyfesh.App.Theming;
using Jellyfesh.ViewModels;
using Microsoft.UI.Xaml;

namespace Jellyfesh.App.Shell;

/// <summary>
/// The layout's measures for pages to bind to (<see cref="ShellLayout"/> in WinUI's types): the
/// content's gutters and top, the room below a page's last row, so that it scrolls clear of the
/// floating player and phone tabs, and the page titles' size. One per window; the window changes it
/// with its width and with whether something plays.
/// </summary>
public sealed partial class ShellMetrics : INotifyPropertyChanged
{
    /// <summary>The settings' cards at the app's own text size, and that text.</summary>
    private const double Column = 704;
    private const double BodySize = 14;

    private ShellLayout _layout = ShellLayout.Initial;

    public event PropertyChangedEventHandler? PropertyChanged;

    /// <summary>The layout these measures come from.</summary>
    public ShellLayout Layout => _layout;

    /// <summary>The padding of a page whose title stays: the gutters and the top; what scrolls below it pads its own end.</summary>
    public Thickness PagePadding => new(_layout.PageGutter, _layout.PageTop, _layout.PageGutter, 0);

    /// <summary>What scrolls below such a title goes on to the page's sides, so that nothing of it is cut off there and its bar stands at the window's edge.</summary>
    public Thickness Bleed => new(-_layout.PageGutter, 0, -_layout.PageGutter, 0);

    /// <summary>Its content's own padding: the gutters again, and at its end room for the floating capsules and the fade above them.</summary>
    public Thickness EndPadding => new(_layout.PageGutter, 0, _layout.PageGutter, _layout.BottomPadding);

    /// <summary>The padding of the albums' page, a grid whose last column has its distance from the next beyond the gutter: the gutters.</summary>
    public Thickness ListPagePadding => new(_layout.PageGutter, 0, _layout.PageGutter, 0);

    /// <summary>That grid's own: the top, so that it scrolls out under what is above the page, and its end.</summary>
    public Thickness ListPadding => new(0, _layout.PageTop, 0, _layout.BottomPadding);

    /// <summary>A scrolled page's padding all round: the gutters, the top and the room at its end.</summary>
    public Thickness ScrollPadding => new(_layout.PageGutter, _layout.PageTop, _layout.PageGutter, _layout.BottomPadding);

    /// <summary>Page titles: 48 epx from 900 epx wide, 30.4 below (type.text-h1, text-h2), in the look's text size.</summary>
    public double TitleSize => _layout.TitleSize;

    /// <summary>How wide a page of settings is at most: the reading measure, and wider with larger text, the look's or Windows'.</summary>
    public double ColumnWidth => Column * Math.Max(1, _layout.TextSize * (TextScale.Shown(BodySize) / BodySize));

    /// <summary>Search has its own field on its page, unless the top bar's stands for it (ADR-0050): there is one.</summary>
    public bool OwnSearchField { get; private set; } = true;

    internal void Set(ShellLayout layout, bool searchInBar)
    {
        if (layout == _layout && OwnSearchField == !searchInBar)
        {
            return;
        }

        _layout = layout;
        OwnSearchField = !searchInBar;
        PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(string.Empty)); // every measure
    }
}
