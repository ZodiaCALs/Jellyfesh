using Jellyfesh.App.Platform;
using Jellyfesh.App.Views;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Windows.Graphics;
using WinRT.Interop;

namespace Jellyfesh.App.Shell;

/// <summary>For the log: which kind of window the pointer reaches, one thing after another changed.</summary>
internal static class SmokeProbe
{
    public static async Task RunAsync(MainWindow window)
    {
        AppLog.Write($"probe: the main window: {SmokeDesktop.Inside(window.Handle)}");
        await SmokeDesktop.PointAtAsync(window, window.ContentRoot, 0.5, 0.5);
        AppLog.Write($"probe: on it: {SmokeDesktop.UnderPointer()}");

        await TryAsync("plain, activated", w => w.Activate());
        await TryAsync("plain, shown", w => w.AppWindow.Show(false));
        await TryAsync("plain, shown and activated", w =>
        {
            w.AppWindow.Show(false);
            w.Activate();
        });
        await TryAsync("tool, activated", w =>
        {
            w.AppWindow.SetPresenter(MiniPlayerWindow.Frameless());
            w.Activate();
        });
        await TryAsync("tool, shown", w =>
        {
            w.AppWindow.SetPresenter(MiniPlayerWindow.Frameless());
            w.AppWindow.Show(false);
        });
        await TryAsync("clear, activated", w =>
        {
            ClearWindow.Make(w);
            w.Activate();
        });
        await TryAsync("clear and tool, activated", w =>
        {
            ClearWindow.Make(w);
            w.AppWindow.SetPresenter(MiniPlayerWindow.Frameless());
            w.Activate();
        });
        await TryAsync("clear and tool, shown", w =>
        {
            ClearWindow.Make(w);
            w.AppWindow.SetPresenter(MiniPlayerWindow.Frameless());
            w.AppWindow.Show(false);
        });
        await TryAsync("the mini player's view, activated", w =>
        {
            w.Content = new MiniPlayerView();
            w.Activate();
        });
        (window.AppWindow.Presenter as OverlappedPresenter)?.Minimize();
        await Task.Delay(600);
        await TryAsync("plain, activated, the main window minimised", w => w.Activate());
        await TryAsync("tool, shown, the main window minimised", w =>
        {
            w.AppWindow.SetPresenter(MiniPlayerWindow.Frameless());
            w.AppWindow.Show(false);
        });
        (window.AppWindow.Presenter as OverlappedPresenter)?.Restore();
        await Task.Delay(600);
    }

    private static async Task TryAsync(string what, Action<Window> make)
    {
        var seen = 0;
        var window = new Window { Content = new Grid { Background = new SolidColorBrush(Microsoft.UI.Colors.SteelBlue) } };
        try
        {
            window.AppWindow.MoveAndResize(new RectInt32(300, 300, 340, 160));
            make(window);
            window.AppWindow.MoveAndResize(new RectInt32(300, 300, 340, 160));
            window.AppWindow.MoveInZOrderAtTop();
            await Task.Delay(500);
            var content = (FrameworkElement)window.Content;
            content.AddHandler(UIElement.PointerMovedEvent, new PointerEventHandler((_, _) => seen++), true);
            content.AddHandler(UIElement.PointerEnteredEvent, new PointerEventHandler((_, _) => seen++), true);
            var handle = WindowNative.GetWindowHandle(window);
            SmokeDesktop.Park();
            await Task.Delay(200);
            await SmokeDesktop.PointAtAsync(handle, content, 0.6, 0.5);
            await SmokeDesktop.PointAtAsync(handle, content, 0.65, 0.6);
            AppLog.Write($"probe: {what}: {seen} pointer events, visible {window.Visible}; {SmokeDesktop.UnderPointer()}; {SmokeDesktop.Inside(handle)}");
            SmokeDesktop.Park();
        }
        catch (Exception e)
        {
            AppLog.Write($"probe: {what} failed", e);
        }
        finally
        {
            window.Close();
            await Task.Delay(200);
        }
    }
}
