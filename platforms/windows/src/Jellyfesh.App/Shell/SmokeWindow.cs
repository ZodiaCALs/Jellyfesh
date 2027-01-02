using System.Runtime.InteropServices;
using Jellyfesh.App.Platform;
using Jellyfesh.Core;
using Jellyfesh.Drawing;
using Jellyfesh.ViewModels;
using Microsoft.UI.Windowing;
using Windows.Graphics;
using VirtualKey = Windows.System.VirtualKey;

namespace Jellyfesh.App.Shell;

/// <summary>
/// The smoke test's look at the window itself (Platform/RoundFrame; docs/windows.md, "The window's
/// corners"), on the desktop and with the desktop's own mouse and keyboard: its corners in both
/// appearances, what each point of it is to Windows, and all a person does with a window: moves it, sizes
/// it by every side and corner, maximises it with a double click, snaps it, opens its menu, points at its
/// buttons and presses them. Its pictures are of the whole screen, or of the corners four times as large.
/// </summary>
internal sealed partial class SmokeWindow(MainWindow window, SmokeScreenshots shots)
{
    /// <summary>Where the window stands on the desktop: clear of its edges, so that all of its shadow shows.</summary>
    private static readonly PixelRect Stand = new(180, 60, 1180, 720);

    private double Scale => window.ContentRoot.XamlRoot.RasterizationScale;

    public async Task RunAsync()
    {
        if (!SmokeDesktop.IsThere)
        {
            AppLog.Write("smoke test: no desktop to move the window on, so its frame is not tried");
            return;
        }

        if (!window.Frame.IsOwn)
        {
            throw new InvalidOperationException("the window has Windows' own frame");
        }

        // CI's machine has these off, a person's has them on: a window is sized as it is dragged, and Windows' own
        // windows cast shadows, which this one must not have beside its own.
        if (Environment.GetEnvironmentVariable("CI") == "true")
        {
            SystemParametersInfo(0x0025, 1, 0, 2);
            SystemParametersInfo(0x1025, 0, 1, 2);
        }

        window.ShowSection("home");
        SmokeDesktop.Raise(window.Handle);
        await StandAsync();
        Listen(window.Handle, 0);
        Listen(FindWindowEx(window.Handle, 0, "InputNonClientPointerSource", 0), 1);
        AppLog.Write($"smoke test: the frame: {SmokeDesktop.Describe(window.Handle)}");
        await SmokeTest.StepAsync("the window's corners", CornersAsync);
        await SmokeTest.StepAsync("what the points of the window are", PointsAsync);
        await SmokeTest.StepAsync("moving the window", MoveAsync);
        await SmokeTest.StepAsync("sizing the window", SizeAsync);
        await SmokeTest.StepAsync("sizing the window, frame by frame", FilmAsync);
        await SmokeTest.StepAsync("the window's buttons", ButtonsAsync);
        await SmokeTest.StepAsync("maximising the window", MaximiseAsync);
        await SmokeTest.StepAsync("snapping the window", SnapAsync);
        await SmokeTest.StepAsync("the window's menu", MenuAsync);
        await SmokeTest.StepAsync("a dialog in the window", DialogAsync);
        await SmokeTest.StepAsync("the start-up error window", ErrorAsync);
        await SmokeTest.StepAsync("high contrast", HighContrastAsync);
        AppLog.Write($"smoke test: the frame's regions were put back {window.RegionsPutBack} times");
        SmokeDesktop.Park();
        window.ResizeForSmokeTest(1280, 860);
        await SmokeTest.FramesAsync(2);
    }

    // ---- what is looked at ----

    private async Task CornersAsync()
    {
        await ScreenAsync("window");
        await CornerPictureAsync("window-corners");
        await shots.SetAppearanceAsync(AppearancePreference.Dark);
        await ScreenAsync("window-dark");
        await CornerPictureAsync("window-corners-dark");
        await shots.SetAppearanceAsync(AppearancePreference.Light);
    }

    /// <summary>Every kind of point, asked as Windows asks for it when the pointer is there.</summary>
    private Task PointsAsync()
    {
        AppLog.Write($"smoke test: a region of the window's own: {GetWindowRgnBox(window.Handle, out var region)} ({region.Left},{region.Top} to {region.Right},{region.Bottom})");
        AppLog.Write($"smoke test: the pointer on Minimise is on {SmokeDesktop.PartAt(window.Handle, ButtonAt(WindowPart.Minimise).X, ButtonAt(WindowPart.Minimise).Y)}");
        var at = Now;
        var (right, bottom) = (at.X + at.Width - 1, at.Y + at.Height - 1);
        var (middle, half) = (at.X + (at.Width / 2), at.Y + (at.Height / 2));
        (int X, int Y, WindowPart Part)[] points =
        [
            (middle, at.Y + 1, WindowPart.Top), (middle, bottom - 1, WindowPart.Bottom), (at.X + 1, half, WindowPart.Left), (right - 1, half, WindowPart.Right),
            (at.X + 1, at.Y + 1, WindowPart.TopLeft), (at.X + 12, at.Y + 12, WindowPart.TopLeft), (right - 12, at.Y + 12, WindowPart.TopRight),
            (at.X + 12, bottom - 12, WindowPart.BottomLeft), (right - 12, bottom - 12, WindowPart.BottomRight), (right, bottom, WindowPart.BottomRight),
            (middle, at.Y + Px(40), WindowPart.Title), (at.X + Px(120), at.Y + Px(20), WindowPart.Title), (middle, half, WindowPart.Content),
            Middle(WindowPart.Minimise), Middle(WindowPart.Maximise), Middle(WindowPart.Close), (right - Px(7), at.Y + Px(44), WindowPart.Close),
        ];
        var wrong = new List<string>();
        foreach (var (x, y, wanted) in points)
        {
            var (part, name, ours) = SmokeDesktop.PartAt(window.Handle, x, y);
            if (part != wanted || !ours)
            {
                wrong.Add($"{x - at.X},{y - at.Y} is {part} of {name}{(ours ? string.Empty : ", another window")}, not {wanted}");
            }
        }

        Require(wrong.Count == 0, $"{string.Join("; ", wrong)}; {SmokeDesktop.Describe(window.Handle)}");
        return Task.CompletedTask;

        (int, int, WindowPart) Middle(WindowPart part)
        {
            var (x, y) = ButtonAt(part);
            return (x, y, part);
        }
    }

    private async Task MoveAsync()
    {
        var before = Now;
        await DragAsync(before.X + (before.Width / 2), before.Y + Px(40), 70, 30);
        await SmokeTest.UntilAsync(() => Near(Now, before with { X = before.X + 70, Y = before.Y + 30 }), "a drag of the title bar moves the window");
        await StandAsync();
    }

    /// <summary>By each side and corner, inwards and by its outermost pixel: what is dragged goes with the pointer, and the rest stays.</summary>
    private async Task SizeAsync()
    {
        foreach (var (part, across, down) in new[]
        {
            (WindowPart.Left, -1, 0), (WindowPart.Right, 1, 0), (WindowPart.Top, 0, -1), (WindowPart.Bottom, 0, 1),
            (WindowPart.TopLeft, -1, -1), (WindowPart.TopRight, 1, -1), (WindowPart.BottomLeft, -1, 1), (WindowPart.BottomRight, 1, 1),
        })
        {
            await StandAsync();
            var before = Now;
            var (x, y) = EdgeAt(part, before);
            await DragAsync(x, y, -across * 60, -down * 40);
            var wanted = new PixelRect(
                before.X + (across < 0 ? 60 : 0), before.Y + (down < 0 ? 40 : 0), before.Width - (across == 0 ? 0 : 60), before.Height - (down == 0 ? 0 : 40));
            await SmokeTest.UntilAsync(() => Near(Now, wanted), $"a drag of its {part} sizes the window: {before} is now {Now}, not {wanted}");
        }

        await StandAsync();
    }

    /// <summary>
    /// What a person sees while a side is dragged quickly: the corner beside it, in each of the frames that follow.
    /// The pointer moves and the screen is read on another thread, as neither may wait for the window.
    /// </summary>
    private async Task FilmAsync()
    {
        foreach (var (name, part, step, corner) in new[]
        {
            ("window-sizing-out", WindowPart.Right, 24, WindowPart.TopRight), ("window-sizing-in", WindowPart.Right, -24, WindowPart.TopRight),
            ("window-sizing-left", WindowPart.Left, 24, WindowPart.TopRight), ("window-sizing-below", WindowPart.Bottom, -16, WindowPart.BottomRight),
        })
        {
            await StandAsync(step < 0 ? 0 : 200);
            var before = Now;
            var (x, y) = EdgeAt(part, before);
            var (vertical, frames) = (part == WindowPart.Bottom, new List<(byte[] Pixels, int Width, int Height)>());
            const int side = 150;
            await Task.Run(() =>
            {
                SmokeDesktop.PointAt(x, y);
                Thread.Sleep(60);
                SmokeDesktop.Press(true);
                Thread.Sleep(60);
                for (var i = 1; i <= 12; i++)
                {
                    SmokeDesktop.PointAt(x + (vertical ? 0 : i * step), y + (vertical ? i * step : 0));
                    Thread.Sleep(16);
                    var moved = part == WindowPart.Left ? 0 : i * step;
                    var at = new PixelRect(before.X + before.Width - 90 + (vertical ? 0 : moved), corner == WindowPart.TopRight ? before.Y - 30 : before.Y + before.Height - 90 + moved, side, side);
                    if (SmokeDesktop.Picture(at) is { } frame)
                    {
                        frames.Add(frame);
                    }
                }

                SmokeDesktop.Press(false);
            });
            if (frames.Count > 0)
            {
                var (pixels, width, height) = Sheet(frames, columns: 6, times: 1);
                await shots.SaveAsync(name, pixels, width, height);
            }

            await Task.Delay(200);
        }

        await StandAsync();
    }

    private async Task ButtonsAsync()
    {
        // Each under the pointer; over Maximise Windows shows its Snap Layouts.
        Heard.Clear();
        foreach (var part in new[] { WindowPart.Minimise, WindowPart.Close, WindowPart.Maximise })
        {
            var (x, y) = ButtonAt(part);
            SmokeDesktop.PointAt(x, y);
            await UntilHeardAsync(() => window.Frame.Pointer.Pointed == part, $"the pointer on {part} is seen");
            await Task.Delay(part == WindowPart.Maximise ? 1500 : 900);
            await PictureAsync($"window-button-{part.ToString().ToLowerInvariant()}", TopRight(part == WindowPart.Maximise ? 420 : 260, part == WindowPart.Maximise ? 330 : 130), part == WindowPart.Maximise ? 1 : 3);
        }

        // Pressed and let go elsewhere, nothing happens.
        var (closeX, closeY) = ButtonAt(WindowPart.Close);
        SmokeDesktop.PointAt(closeX, closeY);
        await Task.Delay(150);
        SmokeDesktop.Press(true);
        await Task.Delay(80);
        SmokeDesktop.PointAt(closeX, Now.Y + (Now.Height / 2));
        await Task.Delay(80);
        SmokeDesktop.Press(false);
        SmokeDesktop.Park();
        await SmokeTest.UntilAsync(() => window.Frame.Pointer is (null, null), "a button the pointer has left is at rest");

        await ClickAsync(WindowPart.Maximise);
        await SmokeTest.UntilAsync(() => State == OverlappedPresenterState.Maximized, "a click on Maximise maximises the window");
        await ClickAsync(WindowPart.Maximise);
        await SmokeTest.UntilAsync(() => State == OverlappedPresenterState.Restored, "a click on Restore restores it");
        await ClickAsync(WindowPart.Minimise);
        await SmokeTest.UntilAsync(() => State == OverlappedPresenterState.Minimized, "a click on Minimise minimises it");
        window.BringToFront();
        await SmokeTest.UntilAsync(() => State == OverlappedPresenterState.Restored && window.IsShownForSmokeTest, "it comes back");
        SmokeDesktop.Raise(window.Handle);
        await ScreenAsync("window-back");
    }

    /// <summary>A double click on the title bar, and in the screen's corner what a person throws the pointer at.</summary>
    private async Task MaximiseAsync()
    {
        await StandAsync();
        Heard.Clear();
        await DoubleClickTitleAsync();
        await UntilHeardAsync(() => State == OverlappedPresenterState.Maximized, "a double click on the title bar maximises the window");
        AppLog.Write($"smoke test: a double click on the title bar: {Told()}");
        await ScreenAsync("window-maximised");
        AppLog.Write($"smoke test: maximised: {SmokeDesktop.Describe(window.Handle)}");
        var screen = SmokeDesktop.Screen;
        var (corner, name, _) = SmokeDesktop.PartAt(window.Handle, screen.Width - 1, 0);
        Require(corner == WindowPart.Close, $"the screen's corner is {corner} of {name}, not Close");
        await DoubleClickTitleAsync();
        await SmokeTest.UntilAsync(() => State == OverlappedPresenterState.Restored && window.Frame.Shown > 0, "a second one restores it, round again");
    }

    private async Task SnapAsync()
    {
        await StandAsync();
        SmokeDesktop.Raise(window.Handle);
        await SmokeDesktop.KeyAsync(VirtualKey.LeftWindows, VirtualKey.Left);
        await SmokeTest.UntilAsync(() => window.Frame.Shown == 0, "Windows and Left snap the window, which is square then");
        await Task.Delay(900);
        AppLog.Write($"smoke test: snapped: {SmokeDesktop.Describe(window.Handle)}");
        await ScreenAsync("window-snapped");
        await SmokeDesktop.KeyAsync(VirtualKey.Escape); // what Windows offers beside it
        await Task.Delay(400);
        var work = Displays.Of(window.AppWindow.Id).Work;
        var at = Now;
        Require(at.X == work.X && at.Y == work.Y && at.Height == work.Height && Math.Abs(at.Width - (work.Width / 2)) <= 1, $"snapped, the window is at {at} in {work}");
        await SmokeDesktop.KeyAsync(VirtualKey.LeftWindows, VirtualKey.Up);
        await Task.Delay(700);
        AppLog.Write($"smoke test: snapped into a quarter: {Now}, corners {window.Frame.Shown}");
        await SmokeDesktop.KeyAsync(VirtualKey.Escape);
        await StandAsync();
        await SmokeTest.UntilAsync(() => window.Frame.Shown > 0, "moved away it is round again");
    }

    private async Task MenuAsync()
    {
        await StandAsync();
        window.Activate();
        await SmokeDesktop.KeyAsync(VirtualKey.Menu, VirtualKey.Space);
        await ScreenAsync("window-menu", 500);
        await SmokeDesktop.KeyAsync(VirtualKey.Escape);
        await Task.Delay(200);
        SmokeDesktop.PointAt(Now.X + (Now.Width / 2), Now.Y + Px(40));
        await Task.Delay(100);
        await SmokeDesktop.ClickAsync(right: true);
        await ScreenAsync("window-menu-title", 500);
        await SmokeDesktop.KeyAsync(VirtualKey.Escape);
        await Task.Delay(200);
        SmokeDesktop.Park();
    }

    private async Task DialogAsync()
    {
        await StandAsync();
        window.ShowWelcomeGuide();
        await SmokeTest.UntilAsync(() => WelcomeDialog.Current is { IsLoaded: true }, "the welcome guide opens");
        await ScreenAsync("window-dialog", 700);
        await CornerPictureAsync("window-dialog-corners");
        var (minimise, _, _) = SmokeDesktop.PartAt(window.Handle, ButtonAt(WindowPart.Minimise).X, ButtonAt(WindowPart.Minimise).Y);
        Require(minimise == WindowPart.Minimise, $"under a dialog Minimise is {minimise}");
        WelcomeDialog.Current?.Hide();
        await SmokeTest.UntilAsync(() => WelcomeDialog.Current is null, "it closes");
        await Task.Delay(300);
    }

    /// <summary>The window a failed start shows: in the same shape, moved by its upper part.</summary>
    private async Task ErrorAsync()
    {
        await StandAsync();
        var details = string.Join("\n", "While opening the main window: this is the smoke test's own text.", "It stands where the failure's details are.");
        var error = StartupErrorWindow.Make(details);
        try
        {
            error.Activate();
            await Task.Delay(900);
            await ScreenAsync("window-error");
            var before = error.AppWindow.Position;
            await DragAsync(before.X + (error.AppWindow.Size.Width / 2), before.Y + Px(14), -50, 30);
            await SmokeTest.UntilAsync(() => error.AppWindow.Position is var now && Math.Abs(now.X - before.X + 50) <= 3 && Math.Abs(now.Y - before.Y - 30) <= 3, "a drag of its upper part moves it");
        }
        finally
        {
            error.Close();
        }

        await SmokeTest.FramesAsync(2);
    }

    /// <summary>Windows' own frame and buttons with high contrast, and the app's again without it. Only on CI, never on a person's desk.</summary>
    private async Task HighContrastAsync()
    {
        if (Environment.GetEnvironmentVariable("CI") != "true")
        {
            return;
        }

        try
        {
            SetHighContrast(true);
            await SmokeTest.UntilAsync(() => !window.Frame.IsOwn, "with high contrast the window has Windows' own frame", 15);
            await StandAsync();
            await ScreenAsync("window-high-contrast", 1500);
            AppLog.Write($"smoke test: high contrast: {SmokeDesktop.Describe(window.Handle)}");
        }
        finally
        {
            SetHighContrast(false);
        }

        await SmokeTest.UntilAsync(() => window.Frame.IsOwn && window.Frame.Shown > 0, "without it the app's again", 15);
        await Task.Delay(1500);
        await StandAsync();
        await ScreenAsync("window-after-high-contrast");
        await CornerPictureAsync("window-corners-after-high-contrast");
    }

    // ---- how it is done ----

    private OverlappedPresenterState? State => (window.AppWindow.Presenter as OverlappedPresenter)?.State;

    private PixelRect Now
    {
        get
        {
            var (at, size) = (window.AppWindow.Position, window.AppWindow.Size);
            return new(at.X, at.Y, size.Width, size.Height);
        }
    }

    private int Px(double length) => (int)Math.Round(length * Scale);

    private static bool Near(PixelRect a, PixelRect b) =>
        Math.Abs(a.X - b.X) <= 3 && Math.Abs(a.Y - b.Y) <= 3 && Math.Abs(a.Width - b.Width) <= 3 && Math.Abs(a.Height - b.Height) <= 3;

    /// <summary>The window on its stand, <paramref name="less"/> narrower.</summary>
    private async Task StandAsync(int less = 0)
    {
        SmokeDesktop.Park();
        Win32.ShowWindow(window.Handle, Win32.SW_RESTORE); // from snapped too, which the window's presenter calls restored
        window.AppWindow.MoveAndResize(new RectInt32(Stand.X, Stand.Y, Stand.Width - less, Stand.Height));
        await SmokeTest.FramesAsync(3);
        await Task.Delay(150);
    }

    /// <summary>A point of a side or of a corner's arc, on the screen.</summary>
    private (int X, int Y) EdgeAt(WindowPart part, PixelRect at)
    {
        var arc = Px(12);
        var (left, top, right, bottom) = (at.X + 2, at.Y + 2, at.X + at.Width - 3, at.Y + at.Height - 3);
        return part switch
        {
            WindowPart.Left => (left, at.Y + (at.Height / 2)),
            WindowPart.Right => (right, at.Y + (at.Height / 2)),
            WindowPart.Top => (at.X + (at.Width / 2), top),
            WindowPart.Bottom => (at.X + (at.Width / 2), bottom),
            WindowPart.TopLeft => (at.X + arc, at.Y + arc),
            WindowPart.TopRight => (at.X + at.Width - 1 - arc, at.Y + arc),
            WindowPart.BottomLeft => (at.X + arc, at.Y + at.Height - 1 - arc),
            _ => (at.X + at.Width - 1 - arc, at.Y + at.Height - 1 - arc),
        };
    }

    private (int X, int Y) ButtonAt(WindowPart part)
    {
        var button = window.ButtonsForSmokeTest.ButtonForSmokeTest(part);
        var at = button.TransformToVisual(null).TransformPoint(new Windows.Foundation.Point(button.ActualWidth / 2, button.ActualHeight / 2));
        var origin = new Win32.Point();
        ClientToScreen(window.Handle, ref origin);
        return (origin.X + Px(at.X), origin.Y + Px(at.Y));
    }

    private static async Task DragAsync(int x, int y, int across, int down)
    {
        SmokeDesktop.PointAt(x, y);
        await Task.Delay(120);
        await SmokeDesktop.DragAsync(across, down);
        SmokeDesktop.Park();
    }

    private async Task ClickAsync(WindowPart part)
    {
        var (x, y) = ButtonAt(part);
        SmokeDesktop.PointAt(x, y);
        await Task.Delay(150);
        await SmokeDesktop.ClickAsync();
        SmokeDesktop.Park();
        await Task.Delay(500);
    }

    private async Task DoubleClickTitleAsync()
    {
        SmokeDesktop.PointAt(Now.X + (Now.Width / 2), Math.Max(0, Now.Y) + Px(40));
        await Task.Delay(120);
        await Task.Run(() =>
        {
            // As quickly as a hand, which does not wait for the window.
            foreach (var down in new[] { true, false, true, false })
            {
                SmokeDesktop.Press(down);
                Thread.Sleep(50);
            }
        });
        SmokeDesktop.Park();
        await Task.Delay(500);
    }

    // ---- its pictures ----

    private Task ScreenAsync(string name, int settle = 600) => shots.CaptureScreenAsync(name, settle);

    private PixelRect TopRight(int width, int height) => new(Now.X + Now.Width - width + 40, Now.Y - 20, width, height);

    /// <summary>The four corners as they are on the screen, four times as large.</summary>
    private async Task CornerPictureAsync(string name)
    {
        await Task.Delay(300);
        const int side = 96;
        var (at, out_) = (Now, 32);
        PixelRect[] corners =
        [
            new(at.X - out_, at.Y - out_, side, side), new(at.X + at.Width + out_ - side, at.Y - out_, side, side),
            new(at.X - out_, at.Y + at.Height + out_ - side, side, side), new(at.X + at.Width + out_ - side, at.Y + at.Height + out_ - side, side, side),
        ];
        var pictures = corners.Select(SmokeDesktop.Picture).OfType<(byte[] Pixels, int Width, int Height)>().ToList();
        if (pictures.Count == corners.Length)
        {
            var (pixels, width, height) = Sheet(pictures, columns: 2, times: 4);
            await shots.SaveAsync(name, pixels, width, height);
        }
    }

    private async Task PictureAsync(string name, PixelRect part, int times)
    {
        if (SmokeDesktop.Picture(part) is { } picture)
        {
            var (pixels, width, height) = Sheet([picture], columns: 1, times);
            await shots.SaveAsync(name, pixels, width, height);
        }
    }

    /// <summary>Pictures of one size side by side, each pixel <paramref name="times"/> as large, with a line between them.</summary>
    internal static (byte[] Pixels, int Width, int Height) Sheet(IReadOnlyList<(byte[] Pixels, int Width, int Height)> pictures, int columns, int times)
    {
        const int line = 4;
        var (_, w, h) = pictures[0];
        var rows = (pictures.Count + columns - 1) / columns;
        var (width, height) = ((((w * times) + line) * columns) - line, (((h * times) + line) * rows) - line);
        var sheet = new uint[width * height];
        Array.Fill(sheet, 0xFFFF00FF);
        for (var i = 0; i < pictures.Count; i++)
        {
            var from = MemoryMarshal.Cast<byte, uint>(pictures[i].Pixels);
            var (left, top) = (i % columns * ((w * times) + line), i / columns * ((h * times) + line));
            for (var y = 0; y < h * times; y++)
            {
                for (var x = 0; x < w * times; x++)
                {
                    sheet[((top + y) * width) + left + x] = from[(y / times * w) + (x / times)];
                }
            }
        }

        return (MemoryMarshal.AsBytes(sheet.AsSpan()).ToArray(), width, height);
    }

    /// <summary>A picture a whole number of times smaller, each of its pixels the mean of those it stands for.</summary>
    internal static (byte[] Pixels, int Width, int Height) Smaller((byte[] Pixels, int Width, int Height) picture, int times)
    {
        if (times <= 1)
        {
            return picture;
        }

        var (width, height) = (picture.Width / times, picture.Height / times);
        var small = new byte[width * height * 4];
        for (var y = 0; y < height; y++)
        {
            for (var x = 0; x < width; x++)
            {
                for (var channel = 0; channel < 4; channel++)
                {
                    var sum = 0;
                    for (var row = 0; row < times; row++)
                    {
                        for (var column = 0; column < times; column++)
                        {
                            sum += picture.Pixels[((((((y * times) + row) * picture.Width) + (x * times) + column) * 4) + channel)];
                        }
                    }

                    small[(((y * width) + x) * 4) + channel] = (byte)(sum / (times * times));
                }
            }
        }

        return (small, width, height);
    }

    private static void Require(bool holds, string otherwise)
    {
        if (!holds)
        {
            throw new InvalidOperationException(otherwise);
        }
    }

    private static unsafe void SetHighContrast(bool on)
    {
        var contrast = new HighContrast { Size = (uint)sizeof(HighContrast), Flags = on ? 1u : 0u };
        if (!SystemParametersInfo(0x0043, contrast.Size, ref contrast, 2))
        {
            AppLog.Write($"smoke test: high contrast is not turned {(on ? "on" : "off")} (error {Marshal.GetLastPInvokeError()})");
        }
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct HighContrast
    {
        public uint Size;
        public uint Flags;
        public nint Scheme;
    }

    // ---- what Windows tells the window, for the log of a step that fails ----

    private static readonly List<string> Heard = [];

    private static string Told() => Heard.Count == 0 ? "nothing" : string.Join(", ", Heard.Take(120));

    private static async Task UntilHeardAsync(Func<bool> done, string what)
    {
        try
        {
            await SmokeTest.UntilAsync(done, what);
        }
        catch (InvalidOperationException e)
        {
            throw new InvalidOperationException($"{e.Message}; the window was told: {Told()}");
        }
    }

    private static unsafe void Listen(nint window, nuint which)
    {
        if (window != 0)
        {
            Win32.SetWindowSubclass(window, &OnTold, 9, which);
        }
    }

    [UnmanagedCallersOnly]
    private static nint OnTold(nint window, uint message, nint wParam, nint lParam, nuint id, nuint which)
    {
        var answer = Win32.DefSubclassProc(window, message, wParam, lParam);
        if (message is (>= 0x00A0 and <= 0x00A9) or 0x0112 or 0x0231 or 0x0232 or (>= 0x0240 and <= 0x0257) or (>= 0x02A0 and <= 0x02A3) or 0x0084)
        {
            var said = $"{(which == 0 ? string.Empty : "below: ")}{message:X4} {wParam:X} = {answer:X}";
            if (Heard.Count == 0 || !Heard[^1].StartsWith(said, StringComparison.Ordinal))
            {
                Heard.Add(said);
            }
        }

        return answer;
    }

    [LibraryImport("user32.dll", EntryPoint = "FindWindowExW", StringMarshalling = StringMarshalling.Utf16)]
    private static partial nint FindWindowEx(nint parent, nint after, string kind, nint title);

    [LibraryImport("user32.dll")]
    private static partial int GetWindowRgnBox(nint window, out Win32.Bounds bounds);

    [LibraryImport("user32.dll", EntryPoint = "SystemParametersInfoW")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool SystemParametersInfo(uint action, uint size, nint value, uint change);

    [LibraryImport("user32.dll", EntryPoint = "SystemParametersInfoW", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool SystemParametersInfo(uint action, uint size, ref HighContrast contrast, uint change);

    [LibraryImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool ClientToScreen(nint window, ref Win32.Point point);
}
