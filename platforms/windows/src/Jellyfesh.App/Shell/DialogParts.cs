using Jellyfesh.App.Controls;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Windows.Foundation;

namespace Jellyfesh.App.Shell;

/// <summary>
/// What the dialogs built in code share: their buttons and links, each a kind of Styles/Buttons.xaml,
/// and rows of them that go on in a next line when they do not fit.
/// </summary>
internal static class DialogParts
{
    /// <summary>A button with words, of the kind <paramref name="style"/> names.</summary>
    public static Button Button(string text, Action click, string style = "JfPillStyle")
    {
        var button = new Button { Content = text, Style = (Style)Application.Current.Resources[style] };
        button.Click += (_, _) => click();
        return button;
    }

    /// <summary>A page on the website (the Licence Agreement, the Privacy Policy): a small pill Narrator reads as a link.</summary>
    public static HyperlinkButton Link(string text, Action open)
    {
        var link = new HyperlinkButton { Content = text, Style = (Style)Application.Current.Resources["JfSmallPillLinkStyle"] };
        link.Click += (_, _) => open();
        return link;
    }

    /// <summary>
    /// A dialog begins with the focus on <paramref name="first"/>, so that Enter presses it. WinUI gives the focus to the
    /// first thing in a dialog that takes it, a link or Skip, and does so as the dialog's parts load: before Opened or after
    /// it, which differs from one start to the next. So it is led there on its way, each time the dialog is shown.
    /// </summary>
    public static void BeginAt(ContentDialog dialog, Func<Control?> first)
    {
        var begins = true;
        dialog.GettingFocus += (_, e) =>
        {
            if (!begins || first() is not { } wanted || ReferenceEquals(e.NewFocusedElement, wanted))
            {
                return;
            }

            begins = false;
            if (e.FocusState == FocusState.Programmatic && !e.TrySetNewFocusedElement(wanted))
            {
                e.TryCancel(); // WinUI tries the dialog's default button next
            }
        };
        dialog.Opened += (_, _) => first()?.Focus(FocusState.Programmatic);
        dialog.Closed += (_, _) => begins = true;
    }

    /// <summary>How wide a dialog's content is in this window: <paramref name="widest"/>, or what a narrow one leaves beside the sheet's margins (16) and its own (24).</summary>
    public static double WidthIn(Size window, double widest) => Math.Clamp(window.Width - 82, 270, widest);

    /// <summary>A dialog with a width of its own (<paramref name="body"/>'s, <paramref name="fit"/> sets it) fits the window, also one that is sized while it is open.</summary>
    /// <remarks>
    /// WinUI makes the dialog, or the root of its template, as large as the window, with the sheet in its middle, and
    /// follows the window's size only while the dialog is shown the first time: once a question had taken its place, a dialog
    /// that came back was left beside a window that got smaller.
    /// </remarks>
    public static void FollowWindow(ContentDialog dialog, FrameworkElement body, Action<Size> fit)
    {
        var root = AppHost.Window.Content.XamlRoot;
        fit(root.Size);
        dialog.Opened += (_, _) =>
        {
            root.Changed -= OnChanged;
            root.Changed += OnChanged;
            OnChanged(root, null);
        };
        dialog.Closed += (_, _) => root.Changed -= OnChanged;

        void OnChanged(XamlRoot sender, XamlRootChangedEventArgs? e)
        {
            var window = sender.Size;
            for (DependencyObject? around = body; around is not null; around = VisualTreeHelper.GetParent(around))
            {
                if (around is FrameworkElement part && (part.Name == "LayoutRoot" || ReferenceEquals(part, dialog)) && !double.IsNaN(part.Width))
                {
                    (part.Width, part.Height) = (window.Width, window.Height);
                }
            }

            fit(window);
        }
    }

    /// <summary>Buttons or links beside each other, 8 apart.</summary>
    public static WrapPanel Row(params UIElement[] parts)
    {
        var row = new WrapPanel { Spacing = 8 };
        foreach (var part in parts)
        {
            row.Children.Add(part);
        }

        return row;
    }
}
