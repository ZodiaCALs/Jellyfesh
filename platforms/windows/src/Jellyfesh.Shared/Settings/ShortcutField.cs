using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Jellyfesh.Core;
using Jellyfesh.Formatting;

namespace Jellyfesh.Settings;

/// <summary>
/// A row of Customize's Shortcut Keys (ADR-0052; docs/shortcut-keys.md, "The rows of Customize's Shortcut
/// Keys"): a command with its keys as key caps. Chosen, it listens: the keys pressed go to the core
/// (<see cref="Press"/>), which says what comes of them; the changes go into the form's settings, and the
/// whole app tries them. One row listens at a time (<see cref="ShortcutRecorder"/>).
/// </summary>
public sealed partial class ShortcutField : ObservableObject
{
    private readonly ILocalizer _l;
    private readonly ShortcutRecorder _recorder;
    private readonly Func<ShortcutCommand, ShortcutChoice, ShortcutAnswer> _choose;
    private readonly Action<IReadOnlyList<ShortcutChange>> _change;
    private readonly Func<ShortcutCommand, string> _nameOf;
    private IReadOnlyList<ShortcutChange> _replacing = [];

    /// <param name="title">The setting's title: the command's name.</param>
    /// <param name="choose">The core's answer to a key pressed, or to Use Default, with the form's settings.</param>
    /// <param name="change">Puts changes into the form's settings and tries them.</param>
    /// <param name="nameOf">The title of another command's setting.</param>
    internal ShortcutField(
        string title,
        ILocalizer l,
        ShortcutRecorder recorder,
        Func<ShortcutCommand, ShortcutChoice, ShortcutAnswer> choose,
        Action<IReadOnlyList<ShortcutChange>> change,
        Func<ShortcutCommand, string> nameOf)
    {
        Title = title;
        _l = l;
        _recorder = recorder;
        _choose = choose;
        _change = change;
        _nameOf = nameOf;
    }

    public string Title { get; }

    /// <summary>The command with the keys the form's settings give it; none hides the row.</summary>
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(IsShown), nameof(Chords), nameof(HasKey), nameof(ShowsNoKey), nameof(ShowsKeys), nameof(KeysText), nameof(CanReset))]
    private Shortcut? _shortcut;

    /// <summary>The next key pressed is this command's.</summary>
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(ShowsNoKey), nameof(ShowsKeys), nameof(KeysText))]
    private bool _isListening;

    /// <summary>What the line under the row says; empty hides it.</summary>
    [ObservableProperty]
    private string _note = string.Empty;

    /// <summary>Another command has the key: Replace and Cancel.</summary>
    [ObservableProperty]
    private bool _offersReplace;

    /// <summary>The platform has this command: it has a row.</summary>
    public bool IsShown => Shortcut is not null;

    /// <summary>Its keys, each as its key caps, the one to show first.</summary>
    public IReadOnlyList<IReadOnlyList<string>> Chords => [.. (Shortcut?.Chords ?? []).Select(c => KeyCaps.Of(c, _l))];

    public bool HasKey => Shortcut is { Chords.Count: > 0 };

    public bool ShowsKeys => HasKey && !IsListening;

    public bool ShowsNoKey => !HasKey && !IsListening;

    /// <summary>What the button says, for screen readers: the keys, "No Key", or "Press the keys…".</summary>
    public string KeysText => IsListening ? _l.Get("Shortcut_Press")
        : HasKey ? string.Join(", ", Shortcut!.Chords.Select(c => KeyCaps.Text(c, _l)))
        : _l.Get("Shortcut_NoKey");

    /// <summary>Use Default: the keys are not Windows' own.</summary>
    public bool CanReset => Shortcut is { Changed: true };

    /// <summary>The button: the row listens, or, listening, stops.</summary>
    [RelayCommand]
    private void Listen()
    {
        if (IsListening)
        {
            _recorder.Stop();
        }
        else
        {
            _recorder.Start(this);
        }
    }

    [RelayCommand]
    private void Reset()
    {
        _recorder.Stop();
        if (Shortcut is { } shortcut)
        {
            Take(_choose(shortcut.Command, new ShortcutChoice.Reset()));
        }
    }

    [RelayCommand]
    private void Replace()
    {
        var changes = _replacing;
        Quiet();
        _change(changes);
    }

    [RelayCommand]
    private void Cancel() => Quiet();

    internal void Started()
    {
        Quiet();
        IsListening = true;
        Note = _l.Format("Shortcut_PressHint", "Backspace");
    }

    internal void Stopped()
    {
        IsListening = false;
        if (!OffersReplace)
        {
            Note = string.Empty;
        }
    }

    /// <summary>A key pressed while the row listens, Esc and Backspace too: the core says what comes of it.</summary>
    internal void Press(PressedKey key)
    {
        if (Shortcut is { } shortcut)
        {
            Take(_choose(shortcut.Command, new ShortcutChoice.Press(key)));
        }
    }

    private void Take(ShortcutAnswer answer)
    {
        switch (answer)
        {
            case ShortcutAnswer.Done done:
                _recorder.Stop();
                _change(done.Changes);
                break;
            case ShortcutAnswer.InUse used:
                _replacing = used.Changes;
                OffersReplace = true;
                Note = _l.Format("Shortcut_InUse", KeyCaps.Text(used.Chord, _l), _nameOf(used.By));
                _recorder.Stop();
                break;
            case ShortcutAnswer.Refused refused:
                var keys = refused.Chord is { } chord ? KeyCaps.Text(chord, _l) : string.Empty;
                Note = refused.Reason switch
                {
                    ShortcutRefusal.TextEditing => _l.Format("Shortcut_TextEditing", keys),
                    ShortcutRefusal.Navigation => _l.Format("Shortcut_Navigation", keys),
                    ShortcutRefusal.System => _l.Format("Shortcut_System", keys),
                    ShortcutRefusal.App => _l.Format("Shortcut_App", keys),
                    _ => _l.Get("Shortcut_Unknown"),
                };
                break;
            case ShortcutAnswer.Cancelled:
                _recorder.Stop();
                break;
        }
    }

    private void Quiet()
    {
        _replacing = [];
        OffersReplace = false;
        Note = string.Empty;
    }
}

/// <summary>
/// The one row that listens for a key (ShortcutField). While one does, every key press is the row's and the
/// app's own keys are off: the window gives it each press (<see cref="Press"/>) and does nothing else with
/// it. A click elsewhere, the window losing the focus and leaving the page stop it, with nothing changed.
/// </summary>
public sealed class ShortcutRecorder
{
    private ShortcutField? _row;

    public bool IsListening => _row is not null;

    internal void Start(ShortcutField row)
    {
        Stop();
        _row = row;
        row.Started();
    }

    public void Stop()
    {
        var row = _row;
        _row = null;
        row?.Stopped();
    }

    public void Press(PressedKey key) => _row?.Press(key);
}

/// <summary>Keys as the app shows them: the core's caps, of which only Space is a word to translate.</summary>
public static class KeyCaps
{
    public static IReadOnlyList<string> Of(ShortcutChord chord, ILocalizer l)
    {
        ArgumentNullException.ThrowIfNull(chord);
        return [.. chord.Caps.Select(cap => cap == "Space" ? l.Get("Key_Space") : cap)];
    }

    /// <summary>In a sentence, and in a menu: the caps joined by "+".</summary>
    public static string Text(ShortcutChord chord, ILocalizer l) => string.Join("+", Of(chord, l));
}
