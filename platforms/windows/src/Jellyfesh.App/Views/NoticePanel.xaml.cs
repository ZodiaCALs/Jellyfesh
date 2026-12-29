using System.Numerics;
using Jellyfesh.App.Controls;
using Jellyfesh.App.Shell;
using Jellyfesh.App.Theming;
using Jellyfesh.ViewModels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;

namespace Jellyfesh.App.Views;

/// <summary>
/// One notice at the top of the window: a message of NotificationsViewModel, or a Shuffle that is
/// gathering a list. It comes in from just above its place and fades out; under Reduce Motion it only
/// fades. Narrator says it as it comes.
/// </summary>
public sealed partial class NoticePanel : UserControl
{
    private static readonly Vector3 Above = new(0, -12, 0);

    /// <summary>Counts showing and hiding, so a hide that a new notice overtook collapses nothing.</summary>
    private int _turn;

    public NoticePanel()
    {
        InitializeComponent();
        var dismiss = AppHost.L.Get("Notice_Dismiss");
        AutomationProperties.SetName(DismissButton, dismiss);
        ToolTipService.SetToolTip(DismissButton, dismiss);
    }

    /// <summary>Its button was pressed: Dismiss on a message, Cancel on work.</summary>
    public event EventHandler? ButtonPressed;

    /// <summary>It is on its way in or there (a fading one is not).</summary>
    public bool IsShown { get; private set; }

    /// <summary>Shows a message, its icon by its severity.</summary>
    public void Show(Notification notice)
    {
        Icon.Data = Bind.Glyph(notice.Severity switch
        {
            NotificationSeverity.Success => "IconDone",
            NotificationSeverity.Warning or NotificationSeverity.Error => "IconAlert",
            _ => "IconInfo",
        });
        Fill(notice.Title, notice.Message, working: false);
        Announce(notice.Message.Length > 0 ? $"{notice.Title}. {notice.Message}" : notice.Title, notice.Severity is NotificationSeverity.Warning or NotificationSeverity.Error);
    }

    /// <summary>Shows work under way, a ring and Cancel beside it; again with new words as it goes on.</summary>
    public void ShowWork(string text)
    {
        var came = !IsShown;
        Fill(text, string.Empty, working: true);
        if (came)
        {
            Announce(text, important: false);
        }
    }

    /// <summary>Fades out, then takes no room.</summary>
    public async void Hide()
    {
        if (!IsShown)
        {
            return;
        }

        IsShown = false;
        IsHitTestVisible = false;
        var turn = ++_turn;
        try
        {
            var duration = TokenValues.Duration(1);
            Motion.Fade(this, 0, duration, TokenValues.Exit);
            await Task.Delay(duration);
            if (turn == _turn)
            {
                Visibility = Visibility.Collapsed;
                Ring.IsActive = false;
            }
        }
        catch (Exception e)
        {
            // async void: an exception would end the app.
            AppLog.Write("hiding a notice failed", e);
        }
    }

    private void Fill(string title, string message, bool working)
    {
        TitleText.Text = title;
        TitleText.Visibility = Bind.VisibleIf(title);
        MessageText.Text = message;
        MessageText.Visibility = Bind.VisibleIf(message);
        Icon.Visibility = Bind.Visible(!working);
        Ring.Visibility = Bind.Visible(working);
        Ring.IsActive = working;
        DismissButton.Visibility = Bind.Visible(!working);
        CancelButton.Visibility = Bind.Visible(working);
        if (IsShown)
        {
            return; // new words in a notice that is there
        }

        IsShown = true;
        _turn++;
        IsHitTestVisible = true;
        Visibility = Visibility.Visible;
        var still = AppHost.App.ReduceMotion;
        Motion.Enter(this, still ? Vector3.Zero : Above, TokenValues.Duration(still ? 1 : 2), TokenValues.Fluid);
    }

    private void Announce(string words, bool important)
    {
        if ((FrameworkElementAutomationPeer.FromElement(TitleText) ?? FrameworkElementAutomationPeer.CreatePeerForElement(TitleText)) is { } peer)
        {
            peer.RaiseNotificationEvent(
                AutomationNotificationKind.Other,
                important ? AutomationNotificationProcessing.ImportantAll : AutomationNotificationProcessing.All,
                words,
                "Jellyfesh.Notice");
        }
    }

    private void OnButtonClick(object sender, RoutedEventArgs e) => ButtonPressed?.Invoke(this, EventArgs.Empty);
}
