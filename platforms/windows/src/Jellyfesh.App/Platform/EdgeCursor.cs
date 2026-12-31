using Jellyfesh.Drawing;
using Microsoft.UI.Input;

namespace Jellyfesh.App.Platform;

/// <summary>The cursor over an edge that a window of the app's own glass is sized by (the mini player, Desktop Lyrics).</summary>
internal static class EdgeCursor
{
    /// <summary>The arrows of that side or corner; null, the usual cursor, for none.</summary>
    public static InputCursor? Of(MiniEdge? edge) => edge switch
    {
        null => null,
        { Horizontal: 0 } => InputSystemCursor.Create(InputSystemCursorShape.SizeNorthSouth),
        { Vertical: 0 } => InputSystemCursor.Create(InputSystemCursorShape.SizeWestEast),
        { } corner => InputSystemCursor.Create(corner.Horizontal == corner.Vertical ? InputSystemCursorShape.SizeNorthwestSoutheast : InputSystemCursorShape.SizeNortheastSouthwest),
    };
}
