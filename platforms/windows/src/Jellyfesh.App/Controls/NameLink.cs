using Microsoft.UI.Input;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;

namespace Jellyfesh.App.Controls;

/// <summary>
/// An artist's or an album's name that opens its page (docs/ui.md v0.0.10, "Song rows" and "The
/// player bar"): plain text with no Tab stop (the song menu and More have Go to Album and Go to
/// Artist), underlined while the pointer is over it (Styles/Controls.xaml, JfNameLinkStyle). A name
/// without a page, or one the layout leaves as text (phones), is not hit-testable, so a click on it
/// is a click on its row or the bar. A touch screen's tap falls through the same way: names are not
/// links on touch screens. Narrator can still invoke it. Now Playing's names (ADR-0038 §3) have
/// nothing under them to fall through to: they are Tab stops and take taps (<see cref="OpensOnTouch"/>).
/// </summary>
public sealed partial class NameLink : Button
{
    public static readonly DependencyProperty TextProperty =
        DependencyProperty.Register(nameof(Text), typeof(string), typeof(NameLink), new PropertyMetadata(string.Empty, (d, e) => AutomationProperties.SetName(d, e.NewValue as string ?? string.Empty)));

    public static readonly DependencyProperty HasPageProperty =
        DependencyProperty.Register(nameof(HasPage), typeof(bool), typeof(NameLink), new PropertyMetadata(true, (d, _) => ((NameLink)d).Update()));

    public static readonly DependencyProperty LinksShownProperty =
        DependencyProperty.Register(nameof(LinksShown), typeof(bool), typeof(NameLink), new PropertyMetadata(true, (d, _) => ((NameLink)d).Update()));

    public NameLink()
    {
        Style = (Style)Application.Current.Resources["JfNameLinkStyle"];
        IsTabStop = false;
        UseSystemFocusVisuals = false;
        Update();
    }

    public string Text
    {
        get => (string)GetValue(TextProperty);
        set => SetValue(TextProperty, value);
    }

    /// <summary>The name has a page (bound from the row or the player).</summary>
    public bool HasPage
    {
        get => (bool)GetValue(HasPageProperty);
        set => SetValue(HasPageProperty, value);
    }

    /// <summary>The layout makes names links (not in the phones' layout).</summary>
    public bool LinksShown
    {
        get => (bool)GetValue(LinksShownProperty);
        set => SetValue(LinksShownProperty, value);
    }

    /// <summary>It opens a page now.</summary>
    public bool IsLink => HasPage && LinksShown;

    /// <summary>A tap on a touch screen opens the page too (Now Playing, where no row lies under the name).</summary>
    public bool OpensOnTouch { get; set; }

    /// <summary>The hand while the pointer is over a link: set as the pointer enters, when the element is live.</summary>
    protected override void OnPointerEntered(PointerRoutedEventArgs e)
    {
        base.OnPointerEntered(e);
        if (IsLink && e.Pointer.PointerDeviceType != PointerDeviceType.Touch)
        {
            ProtectedCursor ??= InputSystemCursor.Create(InputSystemCursorShape.Hand);
        }
    }

    protected override void OnPointerPressed(PointerRoutedEventArgs e)
    {
        // A tap on a touch screen is the row's (or the bar's): leave it unhandled for them.
        if (e.Pointer.PointerDeviceType == PointerDeviceType.Touch && !OpensOnTouch)
        {
            return;
        }

        base.OnPointerPressed(e);
    }

    private void Update()
    {
        var link = IsLink;
        IsHitTestVisible = link;
        IsEnabled = link;
    }
}
