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
