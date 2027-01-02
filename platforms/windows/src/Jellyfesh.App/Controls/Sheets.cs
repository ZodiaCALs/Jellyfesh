using System.Numerics;
using Jellyfesh.App.Shell;
using Jellyfesh.Drawing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Shapes;

namespace Jellyfesh.App.Controls;

/// <summary>
/// A dialog's sheet grows out of the middle of the window and goes back, and the window under it dims (ADR-0056), instead of
/// with the transition WinUI gives it. The dialog shows in a popup that it makes when it is asked to show and opens a moment later, over
/// another that dims the window; both get our movement in its place. It takes clicks and keys from its first frame.
/// </summary>
internal static class Sheets
{
    /// <summary>To be called as soon as the dialog has been asked to show, each time.</summary>
    public static void Follow(ContentDialog dialog)
    {
        FrameworkElement? sheet = null;
        Rectangle? dims = null;
        dialog.Loading += Opens;
        dialog.Loaded += Come;
        dialog.SizeChanged += Sized;
        dialog.Opened += Opened;
        dialog.Closing += Go;
        dialog.Closed += Closed;

        // Its popup is open and nothing is laid out yet: what WinUI would play is set up with the first layout.
        void Opens(FrameworkElement sender, object e)
        {
            dialog.Loading -= Opens;
            if (!TakeOver())
            {
                AppLog.Write("a dialog's popup was not found: it comes and goes in WinUI's own way too");
            }
        }

        void Come(object sender, RoutedEventArgs e)
        {
            dialog.Loaded -= Come;
            sheet = Visuals.Named(dialog, "BackgroundElement");
            if (sheet is not null)
            {
                Motion.Enter(sheet, Movement.SheetComes(Motion.Moving), () => new((float)(sheet.ActualWidth / 2), (float)(sheet.ActualHeight / 2), 0));
            }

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
            TakeOver();
            foreach (var open in VisualTreeHelper.GetOpenPopupsForXamlRoot(dialog.XamlRoot))
            {
                if (open.Child is Rectangle all && !ReferenceEquals(all, dims))
                {
                    dims = all;
                    Motion.Enter(all, Movement.Arrives(Motion.Moving), () => default);
                }
            }
        }

        // The popup takes WinUI's transitions away; the dialog does not say which it is in, and only one is open at a time.
        bool TakeOver()
        {
            if (VisualTreeHelper.GetOpenPopupsForXamlRoot(dialog.XamlRoot).FirstOrDefault(open => open.Child is ContentDialog) is not { } popup)
            {
                return false;
            }

            popup.ChildTransitions = null;
            return true;
        }

        // The dialog is asked to close: it does once its sheet has gone, a tenth of a second later.
        void Go(ContentDialog sender, ContentDialogClosingEventArgs e)
        {
            if (e.Cancel || sheet is null || Motion.Moving is Moving.Nothing)
            {
                return;
            }

            var wait = e.GetDeferral();
            var closes = false;
            try
            {
                Motion.Centre(sheet);
                Motion.Go(sheet, Movement.SheetLeaves(Motion.Moving), Close, new(0, 0, sheet.Translation.Z));
                if (dims is not null)
                {
                    Motion.Go(dims, Movement.Leaves(Motion.Moving), () => { });
                }
            }
            catch (Exception failure) when (Motion.IsRefusal(failure))
            {
                AppLog.Write("a dialog closes at once", failure);
                Close();
                return;
            }

            // Nothing moves in a window that is minimised, and a sign-in may end in the browser meanwhile.
            var limit = dialog.DispatcherQueue.CreateTimer();
            limit.Interval = TimeSpan.FromMilliseconds(400 * Motion.Slowed);
            limit.IsRepeating = false;
            limit.Tick += (_, _) => Close();
            limit.Start();

            void Close()
            {
                if (!closes)
                {
                    closes = true;
                    wait.Complete();
                }
            }
        }

        void Closed(ContentDialog sender, ContentDialogClosedEventArgs e)
        {
            dialog.Loading -= Opens; // also one that was closed before it opened
            dialog.Loaded -= Come;
            dialog.SizeChanged -= Sized;
            dialog.Opened -= Opened;
            dialog.Closing -= Go;
            dialog.Closed -= Closed;
            foreach (var part in new FrameworkElement?[] { sheet, dims })
            {
                if (part is not null)
                {
                    (part.Opacity, part.Scale) = (1, Vector3.One); // whole again, should it be shown another time
                }
            }
        }
    }
}
