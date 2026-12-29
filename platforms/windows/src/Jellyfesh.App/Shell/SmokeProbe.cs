using System.Runtime.InteropServices;
using Jellyfesh.App.Platform;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Windows.Graphics;
using WinRT.Interop;

namespace Jellyfesh.App.Shell;

/// <summary>For the log: what the pointer's messages reach, in the app's window, in a plain second one and in the mini player.</summary>
internal static partial class SmokeProbe
{
    private static readonly SortedDictionary<(nuint Window, uint Message), int> Heard = [];
    private static int _main;

    public static async Task RunAsync(MainWindow window)
    {
        window.ContentRoot.AddHandler(UIElement.PointerMovedEvent, new PointerEventHandler((_, _) => _main++), true);
        Listen(window.Handle, 10);
        AppLog.Write($"probe: before: {State()}");
        await PointAsync("the main window", window.Handle, window.ContentRoot);
        await PlainAsync("a plain window");
        await PlainAsync("a plain window, content set later", later: true);
        await PointAsync("the main window again", window.Handle, window.ContentRoot);
        window.AppWindow.Hide();
        await Task.Delay(500);
        await PlainAsync("a plain window, the main one hidden");
        window.AppWindow.Show();
        await Task.Delay(500);
    }

    /// <summary>The mini player's own window, with its Play button in the pointer's way.</summary>
    public static async Task MiniAsync(MiniPlayerWindow mini)
    {
        Listen(mini.Handle, 30);
        var player = AppHost.App.Player;
        var played = player.IsPlaying;
        var play = Visuals.All<Button>(mini.View).First(b => b.Name == "PlayButton");
        await PointAsync("the mini player's Play", mini.Handle, play);
        AppLog.Write($"probe: the song {(played ? "played" : "was paused")} before the click and now {(player.IsPlaying ? "plays" : "is paused")}");
    }

    private static string State() =>
        $"capture {GetCapture():X}, active {GetActiveWindow():X}, in front {GetForegroundWindow():X}, buttons {GetAsyncKeyState(1):X} {GetAsyncKeyState(2):X}";

    private static async Task PlainAsync(string what, bool later = false)
    {
        var content = new Grid { Background = new SolidColorBrush(Microsoft.UI.Colors.SteelBlue) };
        var window = new Window();
        try
        {
            if (!later)
            {
                window.Content = content;
            }

            window.AppWindow.MoveAndResize(new RectInt32(300, 300, 340, 160));
            window.Activate();
            await Task.Delay(700);
            if (later)
            {
                window.Content = content;
                await Task.Delay(300);
            }

            var handle = WindowNative.GetWindowHandle(window);
            Listen(handle, 20);
            await PointAsync(what, handle, content);
        }
        catch (Exception e)
        {
            AppLog.Write($"probe: {what} failed", e);
        }
        finally
        {
            window.Close();
            await Task.Delay(300);
        }
    }

    private static async Task PointAsync(string what, nint handle, FrameworkElement content)
    {
        var seen = new Dictionary<string, int>();
        foreach (var (name, routed) in new[] { ("entered", UIElement.PointerEnteredEvent), ("moved", UIElement.PointerMovedEvent), ("pressed", UIElement.PointerPressedEvent), ("released", UIElement.PointerReleasedEvent) })
        {
            content.AddHandler(routed, new PointerEventHandler((_, _) => seen[name] = seen.GetValueOrDefault(name) + 1), true);
        }

        async Task StepAsync(string step, Func<Task> act)
        {
            Heard.Clear();
            seen.Clear();
            _main = 0;
            await act();
            await Task.Delay(400);
            var events = seen.Count == 0 ? "nothing" : string.Join(", ", seen.Select(s => $"{s.Key} {s.Value}"));
            AppLog.Write($"probe: {what}, {step}: {events} there, moved {_main} in the main window; {State()}; heard {string.Join(", ", Heard.Select(h => $"{h.Key.Window}:{h.Key.Message:X}x{h.Value}"))}");
        }

        SmokeDesktop.Park();
        await Task.Delay(300);
        await StepAsync("the cursor put there", () => SmokeDesktop.PointAtAsync(handle, content, 0.5, 0.5));
        AppLog.Write($"probe: {what}: {SmokeDesktop.UnderPointer()}");
        await StepAsync("moved by a mouse", async () =>
        {
            for (var i = 0; i < 6; i++)
            {
                Send(MouseMove, i % 2 == 0 ? 2 : -2, 0);
                await Task.Delay(30);
            }
        });
        await StepAsync("clicked by a mouse", async () =>
        {
            Send(MouseLeftDown, 0, 0);
            await Task.Delay(80);
            Send(MouseLeftUp, 0, 0);
        });
        SmokeDesktop.Park();
        await Task.Delay(200);
    }

    /// <summary>Counts the messages of a window and those in it: 10, 20 and 30 the windows, 11, 21 and 31 what stands in them, 12, 22 and 32 in those.</summary>
    private static unsafe void Listen(nint window, nuint number)
    {
        Win32.SetWindowSubclass(window, &OnMessage, 77, number);
        for (var child = GetWindow(window, 5); child != 0; child = GetWindow(child, 2))
        {
            Listen(child, number + 1);
        }
    }

    [UnmanagedCallersOnly]
    private static nint OnMessage(nint hwnd, uint message, nint wParam, nint lParam, nuint id, nuint number)
    {
        Heard[(number, message)] = Heard.GetValueOrDefault((number, message)) + 1;
        return Win32.DefSubclassProc(hwnd, message, wParam, lParam);
    }

    private const uint MouseMove = 0x0001;
    private const uint MouseLeftDown = 0x0002;
    private const uint MouseLeftUp = 0x0004;

    private static unsafe void Send(uint what, int x, int y)
    {
        var input = new Input { Mouse = new MouseInput { X = x, Y = y, What = what } };
        var sent = SendInput(1, &input, sizeof(Input));
        if (sent != 1)
        {
            AppLog.Write($"probe: SendInput sent {sent}, error {Marshal.GetLastPInvokeError()}");
        }
    }

    /// <summary>INPUT with a MOUSEINPUT, whose pointer-sized member aligns it.</summary>
    [StructLayout(LayoutKind.Sequential)]
    private struct Input
    {
        public uint Type;
        public MouseInput Mouse;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct MouseInput
    {
        public int X;
        public int Y;
        public uint Data;
        public uint What;
        public uint Time;
        public nint More;
    }

    [LibraryImport("user32.dll", SetLastError = true)]
    private static unsafe partial uint SendInput(uint count, Input* inputs, int size);

    [LibraryImport("user32.dll")]
    private static partial nint GetWindow(nint window, uint which);

    [LibraryImport("user32.dll")]
    private static partial nint GetCapture();

    [LibraryImport("user32.dll")]
    private static partial nint GetActiveWindow();

    [LibraryImport("user32.dll")]
    private static partial nint GetForegroundWindow();

    [LibraryImport("user32.dll")]
    private static partial short GetAsyncKeyState(int key);
}
