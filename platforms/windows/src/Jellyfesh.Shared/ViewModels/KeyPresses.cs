using Jellyfesh.Core;

namespace Jellyfesh.ViewModels;

/// <summary>
/// A key as Windows reports it, in the core's words (ADR-0052; docs/shortcut-keys.md, "Reading a key press"):
/// what the key is, not what it means. Windows names letters and digits by what they are on the person's
/// layout, so a key's character is the one of its virtual key alone.
/// </summary>
public static class KeyPresses
{
    /// <summary>VK_PROCESSKEY: the press belongs to an input method.</summary>
    public const int InputMethod = 229;

    /// <summary>The top bit of MapVirtualKey's answer: a dead key.</summary>
    private const uint Dead = 0x8000_0000;

    /// <summary>The names of the keys that type nothing, by virtual key.</summary>
    private static readonly Dictionary<int, string> Names = new()
    {
        [0x08] = "Backspace", [0x09] = "Tab", [0x0D] = "Enter", [0x1B] = "Escape", [0x20] = "Space",
        [0x21] = "PageUp", [0x22] = "PageDown", [0x23] = "End", [0x24] = "Home",
        [0x25] = "Left", [0x26] = "Up", [0x27] = "Right", [0x28] = "Down", [0x2D] = "Insert", [0x2E] = "Delete",
    };

    /// <summary>Keys that are only held with others: Shift, Ctrl, Alt with their left and right ones, the Windows keys, Caps Lock and Num Lock.</summary>
    private static bool IsHeld(int key) => key is 0x10 or 0x11 or 0x12 or 0x14 or 0x5B or 0x5C or 0x90 or (>= 0xA0 and <= 0xA5);

    /// <summary>The press; null for one that is an input method's and is left alone.</summary>
    /// <param name="key">The virtual key.</param>
    /// <param name="character">What MapVirtualKey says it types (MAPVK_VK_TO_CHAR): 0 for nothing, the top bit for a dead key.</param>
    /// <param name="altGr">The right Alt and Ctrl are held: a character is being typed.</param>
    public static PressedKey? Of(int key, uint character, bool ctrl, bool windows, bool alt, bool shift, bool altGr)
    {
        if (key == InputMethod)
        {
            return null;
        }

        var name = IsHeld(key) ? "Shift"
            : altGr ? string.Empty
            : Names.TryGetValue(key, out var known) ? known
            : key is >= 0x70 and <= 0x87 ? $"F{key - 0x6F}"
            : (character & Dead) != 0 || (character & 0xFFFF) < 0x20 ? string.Empty
            : ((char)(character & 0xFFFF)).ToString();
        return new(name, ctrl, windows, alt, shift);
    }

    /// <summary>Only a key to hold is down: nothing to look up.</summary>
    public static bool IsHeldAlone(PressedKey press)
    {
        ArgumentNullException.ThrowIfNull(press);
        return press.Key == "Shift";
    }

    /// <summary>
    /// The app sees these before the focused control: keys with Ctrl, Alt or the Windows key, the F keys, and
    /// the arrows with Shift. The rest are the control's first (Space presses a button, Esc closes a menu, a
    /// list searches as you type), and the app takes what it leaves.
    /// </summary>
    public static bool IsSeenFirst(PressedKey press)
    {
        ArgumentNullException.ThrowIfNull(press);
        return press.Ctrl || press.Alt || press.Cmd
            || (press.Key.Length > 1 && press.Key[0] == 'F' && char.IsAsciiDigit(press.Key[1]))
            || (press.Shift && press.Key is ("Left" or "Right" or "Up" or "Down"));
    }
}
