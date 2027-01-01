using System.Numerics;
using Jellyfesh.Drawing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Media;

namespace Jellyfesh.App.Controls;

/// <summary>
/// A dialog grows out of the middle of the window and goes back, and the window under it dims (ADR-0056), instead of with the
/// transition WinUI gives it. The dialog shows its content in a popup that it makes when it is asked to show and opens a
/// moment later; that popup gets our movement in its place. It takes clicks and keys from its first frame.
/// </summary>
internal static class Sheets
{
    /// <summary>The names the dialog's template has for the sheet's room and for what dims the window (Styles/Dialogs.xaml).</summary>
    private const string Scrim = "SmokeLayerBackground";

    public static void Follow(ContentDialog dialog)
    {
        dialog.LayoutUpdated += Look;
        dialog.Opened += (_, _) => Dim(dialog);

        void Look(object? sender, object e)
        {
            if (VisualTreeHelper.GetChildrenCount(dialog) > 0 && VisualTreeHelper.GetChild(dialog, 0) is Border { Child: Popup { Child: FrameworkElement sheet } popup })
            {
                dialog.LayoutUpdated -= Look;
                popup.ChildTransitions = null;
                Arm(sheet, dialog);
                sheet.SizeChanged += (_, _) => Arm(sheet, dialog);
            }
        }
    }

    /// <summary>The sheet's room is as large as the window, and the sheet in its middle.</summary>
    private static void Arm(FrameworkElement sheet, ContentDialog dialog)
    {
        var (width, height) = sheet.ActualWidth > 0 ? (sheet.ActualWidth, sheet.ActualHeight) : (dialog.XamlRoot.Size.Width, dialog.XamlRoot.Size.Height);
        Motion.Arm(sheet, Movement.SheetComes(Motion.Moving), Movement.SheetLeaves(Motion.Moving), new Vector3((float)(width / 2), (float)(height / 2), 0));
    }

    private static void Dim(ContentDialog dialog)
    {
        foreach (var popup in VisualTreeHelper.GetOpenPopupsForXamlRoot(dialog.XamlRoot))
        {
            if (popup.Child is FrameworkElement { Name: Scrim } scrim)
            {
                Motion.Come(scrim, Movement.Arrives(Motion.Moving));
            }
        }
    }
}
