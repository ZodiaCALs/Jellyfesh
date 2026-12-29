using Jellyfesh.App.Shell;
using Jellyfesh.App.Theming;
using Jellyfesh.Formatting;
using Jellyfesh.ViewModels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;

namespace Jellyfesh.App.Controls;

/// <summary>
/// Play over the cover of a small row that opens a page (an album in Home's Compact layout, ADR-0050): it
/// looks as the song rows' (<see cref="RowPlayGlyph"/>), on the whole cover while the row is pointed at or
/// has keyboard focus, but it is a button of its own, since choosing the row opens the album.
/// </summary>
public sealed partial class RowPlayButton : Button
{
    private readonly RowHover _row;
    private bool _shown;

    public RowPlayButton()
    {
        Style = (Style)Application.Current.Resources["JfCoverShadeStyle"];
        Opacity = 0;
        IsTabStop = false;
        Content = new StrokeIcon { Data = Bind.Glyph("IconPlay"), Filled = true, Size = 18 };
        ToolTipService.SetToolTip(this, AppHost.L.Get("Menu_Play"));
        _row = new RowHover(this, Update);
        DataContextChanged += (_, _) => Fit();
        Click += OnClick;
    }

    private void Fit()
    {
        Visibility = Bind.Visible(CardActions.CollectionOf(DataContext) is not null);
        AutomationProperties.SetName(this, DataContext is AlbumItem album ? AppHost.L.Format("Card_Play", album.Title) : AppHost.L.Get("Menu_Play"));
    }

    private void OnClick(object sender, RoutedEventArgs e)
    {
        if (CardActions.CollectionOf(DataContext) is { } collection)
        {
            CollectionActions.Play(AppHost.Services, collection);
        }
    }

    private void Update()
    {
        var shown = _row is not null && _row.IsActive;
        if (shown != _shown)
        {
            _shown = shown;
            Motion.Fade(this, shown ? 1 : 0, AppHost.App.ReduceMotion ? TimeSpan.Zero : TokenValues.Duration(1), TokenValues.Fluid);
        }
    }
}
