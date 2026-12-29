using System.Runtime.InteropServices;
using Jellyfesh.Core;
using Jellyfesh.ViewModels;
using Microsoft.UI.Input;
using Microsoft.UI.Xaml.Input;
using Windows.UI.Core;
using VirtualKey = Windows.System.VirtualKey;

namespace Jellyfesh.App.Platform;

/// <summary>Reads a key press as the core takes it (KeyPresses, docs/shortcut-keys.md "Windows").</summary>
internal static partial class Keys
{
    /// <summary>MAPVK_VK_TO_CHAR: what a virtual key types alone on the person's layout.</summary>
    private const uint ToCharacter = 2;

    /// <summary>The press; null for one that is an input method's.</summary>
    public static PressedKey? Read(KeyRoutedEventArgs e)
    {
        var ctrl = IsDown(VirtualKey.Control);
        return KeyPresses.Of(
            (int)e.Key,
            MapVirtualKey((uint)e.Key, ToCharacter),
            ctrl,
            IsDown(VirtualKey.LeftWindows) || IsDown(VirtualKey.RightWindows),
            IsDown(VirtualKey.Menu),
            IsDown(VirtualKey.Shift),
            altGr: ctrl && IsDown(VirtualKey.RightMenu));
    }

    public static bool IsDown(VirtualKey key) => InputKeyboardSource.GetKeyStateForCurrentThread(key).HasFlag(CoreVirtualKeyStates.Down);

    [LibraryImport("user32.dll", EntryPoint = "MapVirtualKeyW")]
    private static partial uint MapVirtualKey(uint code, uint kind);
}
