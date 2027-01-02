using System.Diagnostics;
using Jellyfesh.App.Platform;
using Jellyfesh.App.Theming;
using Jellyfesh.Appearance;
using Jellyfesh.Drawing;
using Jellyfesh.Formatting;
using Jellyfesh.Services;
using Microsoft.UI.Text;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Windows.Graphics;
using Windows.UI.ViewManagement;
using WinRT.Interop;

namespace Jellyfesh.App.Shell;

/// <summary>
/// What a failed start shows (Startup.Fail): why Jellyfesh could not start, the details, and the
/// log file to send with a report, with Open Log Folder. A small window built in code, so it needs
/// none of the app's styles, in the main window's shape where Windows lets it have one (RoundFrame)
/// and in Windows' own frame otherwise; a message box when even that cannot open. The words fall back
/// to English when the string tables cannot be read (no Jellyfesh.pri).
/// </summary>
internal static class StartupErrorWindow
{
    private static readonly Dictionary<string, string> English = new(StringComparer.Ordinal)
    {
        ["Startup_FailedTitle"] = "Jellyfesh Could Not Start",
        ["Startup_FailedBody"] = "Something went wrong while Jellyfesh was starting. The details are below; please send the log file with your report.",
        ["Startup_LogFile"] = "Log File",
        ["Startup_OpenLogFolder"] = "Open Log Folder",
        ["Action_Close"] = "Close",
        ["Startup_NotAnswering"] = "Jellyfesh is already running but isn't answering. End Jellyfesh in Task Manager, then start it again.",
    };

    /// <summary>Shows the window; Jellyfesh exits when it closes. False when the window could not be made.</summary>
    public static bool TryShow(string details)
    {
        try
        {
            var window = Make(details);
            window.Closed += (_, _) => Startup.Exit(ExitCodes.StartupFailed);
            window.Activate();
            return true;
        }
        catch (Exception e)
        {
            AppLog.Write("the start-up error window could not open", e);
            return false;
        }
    }

    /// <summary>The window, not yet shown (the smoke test takes its picture).</summary>
    internal static Window Make(string details)
    {
        var l = Strings();
        var window = new Window { Title = "Jellyfesh" };

        // The details take what room there is; the rest is as high as its words.
        var content = new Grid { Padding = new Thickness(32, 28, 32, 28), RowSpacing = 12 };
        Add(content, new TextBlock { Text = Text(l, "Startup_FailedTitle"), FontSize = 20, FontWeight = FontWeights.Bold, TextWrapping = TextWrapping.Wrap });
        Add(content, new TextBlock { Text = Text(l, "Startup_FailedBody"), TextWrapping = TextWrapping.Wrap });
        Add(content, new TextBox { Text = details, IsReadOnly = true, AcceptsReturn = true, TextWrapping = TextWrapping.Wrap, MinHeight = 64, CornerRadius = Round }, fills: true);
        Add(content, new TextBlock { Text = Text(l, "Startup_LogFile"), FontWeight = FontWeights.SemiBold });
        Add(content, new TextBox { Text = AppLog.FilePath, IsReadOnly = true, CornerRadius = Round });

        var open = new Button { Content = Text(l, "Startup_OpenLogFolder"), MinHeight = 32, CornerRadius = Capsule };
        open.Click += (_, _) => OpenLogFolder();
        var close = new Button { Content = Text(l, "Action_Close"), MinHeight = 32, CornerRadius = Capsule };
        close.Click += (_, _) => window.Close();
        Add(content, new StackPanel { Orientation = Orientation.Horizontal, HorizontalAlignment = HorizontalAlignment.Right, Margin = new Thickness(0, 8, 0, 0), Spacing = 8, Children = { open, close } });
        window.Content = content;
        try
        {
            Shape(window, content);
        }
        catch (Exception e)
        {
            AppLog.Write("the start-up error window has Windows' own frame", e);
        }

        return window;
    }

    private static readonly CornerRadius Round = new(12);
    private static readonly CornerRadius Capsule = new(16);

    private static void Add(Grid content, FrameworkElement row, bool fills = false)
    {
        Grid.SetRow(row, content.RowDefinitions.Count);
        content.RowDefinitions.Add(new RowDefinition { Height = fills ? new GridLength(1, GridUnitType.Star) : GridLength.Auto });
        content.Children.Add(row);
    }

    /// <summary>In the middle of the screen, with the main window's corners, edge and shadow, moved by its upper part.</summary>
    private static void Shape(Window window, Grid content)
    {
        var area = DisplayArea.GetFromWindowId(window.AppWindow.Id, DisplayAreaFallback.Primary).WorkArea;
        var scale = Win32.GetDpiForWindow(WindowNative.GetWindowHandle(window)) / 96.0;
        var (width, height) = ((int)Math.Min(area.Width, 600 * scale), (int)Math.Min(area.Height, 500 * scale));
        window.AppWindow.MoveAndResize(new RectInt32(area.X + ((area.Width - width) / 2), area.Y + ((area.Height - height) / 2), width, height));
        if (new AccessibilitySettings().HighContrast)
        {
            return;
        }

        var dark = Application.Current.RequestedTheme == ApplicationTheme.Dark;
        var colours = dark ? FallbackTheme.Value.Dark : FallbackTheme.Value.Light;
        content.Background = ThemeBrushes.Of(colours, "JfCloud");
        content.BorderBrush = ThemeBrushes.Of(colours, "JfGlassEdge");
        content.BorderThickness = new Thickness(1);
        if (window.AppWindow.Presenter is OverlappedPresenter presenter)
        {
            presenter.IsMaximizable = false;
        }

        var frame = new RoundFrame(window) { Radius = WindowOutline.Radius(TokenValues.Number("Radius.2xl")), Dark = dark, Colour = ThemeBrushes.Rgb(colours, "JfCloud") };
        window.Closed += (_, _) => frame.Dispose();
        frame.Changed += () => content.CornerRadius = new CornerRadius(frame.Shown);
        content.Loaded += (_, _) => frame.ShowShadow();
        frame.Use(own: true);
        _ = new TitleRegions(window, content, frame, () => 64, () => [], () => []);
    }

    /// <summary>The same in a message box, which needs nothing but Windows (for failures before or inside XAML's start).</summary>
    public static void ShowMessageBox(string details)
    {
        var l = Strings();
        var text = $"{Text(l, "Startup_FailedBody")}\n\n{details}\n\n{Text(l, "Startup_LogFile")}: {AppLog.FilePath}";
        Show(Text(l, "Startup_FailedTitle"), text);
    }

    /// <summary>A second start found a Jellyfesh that does not take it (hung or shutting down).</summary>
    public static void ShowNotAnswering() => Show("Jellyfesh", Text(Strings(), "Startup_NotAnswering"));

    private static void Show(string title, string text)
    {
        try
        {
            _ = Win32.MessageBox(0, text, title, Win32.MB_OK | Win32.MB_ICONERROR | Win32.MB_SETFOREGROUND);
        }
        catch (Exception e)
        {
            AppLog.Write("the message box could not open", e);
        }
    }

    private static ILocalizer? Strings()
    {
        try
        {
            return new ResourceLocalizer();
        }
        catch (Exception)
        {
            return null;
        }
    }

    /// <summary>The string from the tables, or English when they cannot be read (the localizer then returns the key).</summary>
    private static string Text(ILocalizer? l, string key)
    {
        var value = l?.Get(key);
        return string.IsNullOrEmpty(value) || value == key ? English[key] : value;
    }

    private static void OpenLogFolder()
    {
        try
        {
            var file = AppLog.FilePath;
            var arguments = File.Exists(file) ? $"/select,\"{file}\"" : $"\"{AppLog.Folder}\"";
            Process.Start(new ProcessStartInfo("explorer.exe", arguments) { UseShellExecute = false });
        }
        catch (Exception e)
        {
            AppLog.Write("the log folder could not open", e);
        }
    }
}
