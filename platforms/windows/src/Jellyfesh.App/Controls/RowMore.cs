using Jellyfesh.App.Shell;
using Microsoft.UI.Xaml.Controls;

namespace Jellyfesh.App.Controls;

/// <summary>
/// The place of a row's More button at its end (<see cref="RowMoreButton"/>). The button is made when the row is first pointed
/// at or has the keyboard's focus, which few rows of a long list ever are: it is eight elements, as many as the rest of the row
/// (docs/windows.md, "Long lists"). Its room is there before, so nothing moves when it comes.
/// </summary>
public sealed partial class RowMore : Grid
{
    private readonly RowHover _row;
    private RowMoreButton? _button;

    public RowMore()
    {
        MinWidth = 28;
        _row = new RowHover(this, Update);
    }

    private void Update()
    {
        if (_row.IsActive && _button is null)
        {
            _button = new RowMoreButton { PointedAtFirst = _row.IsPointed };
            Children.Add(_button);
        }
        else if (!_row.IsActive && _button is not null)
        {
            _button.PointedAtFirst = false; // the pointer only crossed the row, and was gone before it was there
        }
    }
}
