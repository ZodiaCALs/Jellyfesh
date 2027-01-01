using System.Numerics;
using Jellyfesh.Drawing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Shapes;

namespace Jellyfesh.App.Controls;

/// <summary>
/// A dialog grows out of the middle of the window and goes back, and the window under it dims (ADR-0056), instead of with the
/// transition WinUI gives it. The dialog shows in a popup that it makes when it is asked to show and opens a moment later, over
/// another that dims the window; both get our movement in its place. It takes clicks and keys from its first frame.
/// </summary>
internal static class Sheets
{
    /// <summary>To be called as soon as the dialog has been asked to show: its popup is there then, and not open yet.</summary>
    public static void Follow(ContentDialog dialog)
    {
        if (dialog.Parent is not Popup popup)
        {
            return; // in the page itself, where it has WinUI's own way
        }

        popup.ChildTransitions = null;
        Rectangle? dims = null;
        dialog.Loaded += Come;
        dialog.SizeChanged += Sized;
        dialog.Opened += Opened;

        void Come(object sender, RoutedEventArgs e)
        {
            dialog.Loaded -= Come;
            Motion.Enter(dialog, Movement.SheetComes(Motion.Moving), Movement.SheetLeaves(Motion.Moving), Middle());
            Dim();
        }

        void Sized(object sender, SizeChangedEventArgs e) => Dim();

        void Opened(ContentDialog sender, ContentDialogOpenedEventArgs e)
        {
            dialog.Opened -= Opened;
            dialog.SizeChanged -= Sized;
            Dim();
        }

        // What dims the window is the dialog's own once its template is there and it has its size, and something else of WinUI's
        // before; with it the popup gets its transitions again.
        void Dim()
        {
            popup.ChildTransitions = null;
            foreach (var open in VisualTreeHelper.GetOpenPopupsForXamlRoot(dialog.XamlRoot))
            {
                if (open.Child is Rectangle all && !ReferenceEquals(all, dims))
                {
                    dims = all;
                    Motion.Enter(all, Movement.Arrives(Motion.Moving), Movement.Leaves(Motion.Moving), Middle());
                }
            }
        }

        // The dialog is as large as the window, and its sheet in the middle of it.
        Vector3 Middle() => new((float)(dialog.XamlRoot.Size.Width / 2), (float)(dialog.XamlRoot.Size.Height / 2), 0);
    }
}
