using CommunityToolkit.Mvvm.ComponentModel;
using Jellyfesh.Core;
using Jellyfesh.Formatting;

namespace Jellyfesh.ViewModels;

/// <summary>
/// Radio's words (docs/ui.md, "Radio"; ADR-0035), from the core's Radio slice. The core picks the
/// songs and keeps the queue filled; the app says what For You's card says and offers, when the
/// player bar, Now Playing's More and the queue say "Playing from Radio" with Stop Radio, and how
/// the core's refusals read.
/// </summary>
public static class RadioWords
{
    /// <summary>The line under the card's title.</summary>
    public static string Line(RadioState radio, ILocalizer l) =>
        radio.On ? l.Get("Radio_Playing") : radio.Seeds > 0 ? l.Get("Radio_About") : l.Get("Radio_LikeFirst");

    /// <summary>The card offers Start Radio: Radio is off and there is something to start from.</summary>
    public static bool OffersStart(RadioState radio) => !radio.On && radio.Seeds > 0;

    /// <summary>The card, the player bar, More and the queue offer Stop Radio while Radio plays.</summary>
    public static bool Playing(RadioState radio) => radio.On;

    /// <summary>The core's refusals of Start Radio in the app's words; null for any other message.</summary>
    public static string? Refusal(string message, ILocalizer l) => message switch
    {
        "Like a few songs, then start Radio." => l.Get("Radio_LikeFirst"),
        "You're offline, and none of your liked songs is on this device." => l.Get("Radio_Offline"),
        _ => null,
    };
}

/// <summary>Radio as the views show it: For You's card, the player bar's glyph, More and the queue.</summary>
public sealed partial class RadioViewModel : ObservableObject
{
    private readonly ShellServices _s;

    [ObservableProperty]
    private string _line = string.Empty;

    [ObservableProperty]
    private bool _offersStart;

    [ObservableProperty]
    private bool _isPlaying;

    public RadioViewModel(ShellServices services)
    {
        _s = services;
        Update(RadioState.Off);
    }

    /// <summary>"Radio".</summary>
    public string Title => _s.L.Get("Radio_Title");

    public string StartLabel => _s.L.Get("Radio_Start");

    public string StopLabel => _s.L.Get("Radio_Stop");

    public string PlayingLabel => _s.L.Get("Radio_Playing");

    /// <summary>The Radio slice changed (UI thread).</summary>
    public void Update(RadioState radio)
    {
        Line = RadioWords.Line(radio, _s.L);
        OffersStart = RadioWords.OffersStart(radio);
        IsPlaying = RadioWords.Playing(radio);
    }

    /// <summary>Start Radio; when the core cannot, a notification says why in the app's words.</summary>
    public void Start() =>
        _s.Send(new CoreCommand.StartRadio(), message => _s.Notifications.Info(Title, RadioWords.Refusal(message, _s.L) ?? message));

    /// <summary>Stop Radio: its songs still to come leave the queue.</summary>
    public void Stop() => _s.Send(new CoreCommand.StopRadio());
}
