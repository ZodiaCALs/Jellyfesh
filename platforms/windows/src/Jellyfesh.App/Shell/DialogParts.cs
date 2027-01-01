using Jellyfesh.App.Controls;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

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
    public static double WidthIn(XamlRoot root, double widest) => Math.Clamp(root.Size.Width - 82, 270, widest);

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
