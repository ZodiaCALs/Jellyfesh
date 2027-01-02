using Jellyfesh.App.Platform;
using Jellyfesh.App.Shell;
using Jellyfesh.Drawing;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Media;
using Windows.Foundation;

namespace Jellyfesh.App.Views;

/// <summary>The title bar's buttons for the window (CaptionButtons.xaml). They do what the frame does with them, and look as it says.</summary>
public sealed partial class CaptionButtons : UserControl
{
    /// <summary>A button's width, and what is between two of them.</summary>
    public const double Side = 32;

    /// <inheritdoc cref="Side"/>
    public const double Between = 4;

    private readonly (WindowPart Part, Button Button)[] _buttons;
    private readonly DispatcherQueueTimer _hover;
    private RoundFrame? _frame;
    private ToolTip? _tip;
    private bool? _maximised;

    public CaptionButtons()
    {
        InitializeComponent();
        _buttons = [(WindowPart.Minimise, MinimiseButton), (WindowPart.Maximise, MaximiseButton), (WindowPart.Close, CloseButton)];
        Call(MinimiseButton, "Window_Minimise");
        Call(CloseButton, "Window_Close");
        _hover = DispatcherQueue.CreateTimer();
        _hover.IsRepeating = false;
        _hover.Interval = TimeSpan.FromMilliseconds(600);
        _hover.Tick += (_, _) => ShowTip();
        ShowMaximised(false);
    }

    /// <summary>How much of the title bar's end the buttons take, their distance from the window's edge included.</summary>
    public double Room => (3 * Side) + (2 * Between) + Buttons.Margin.Right;

    /// <summary>The frame whose buttons these are.</summary>
    internal void Follow(RoundFrame frame)
    {
        _frame = frame;
        frame.PointerChanged += OnPointer;
        frame.Changed += () => ShowMaximised(frame.IsMaximised);
    }

    /// <summary>
    /// Where the buttons stand: <paramref name="strip"/> high from the window's top, their middle
    /// <paramref name="middle"/> below it, clear of a corner of this radius.
    /// </summary>
    public void Place(double strip, double middle, double radius)
    {
        Height = strip;
        Buttons.Margin = new Thickness(0, middle - (Side / 2), WindowOutline.ButtonInset(radius, Side, middle), 0);
    }

    /// <summary>The window is the active one or not: its buttons step back as Windows' do.</summary>
    public void ShowActive(bool active)
    {
        var ink = (Brush)Application.Current.Resources[active ? "JfInk90" : "JfInk50"];
        foreach (var (_, button) in _buttons)
        {
            button.Foreground = ink;
        }
    }

    /// <summary>Each button with all of the title bar that is its own, as the window's content has it.</summary>
    internal IEnumerable<(WindowPart Part, Rect Place)> Places(UIElement root)
    {
        if (Visibility != Visibility.Visible || ActualHeight <= 0)
        {
            yield break;
        }

        var strip = TransformToVisual(root).TransformBounds(new Rect(0, 0, ActualWidth, ActualHeight));
        foreach (var (part, button) in _buttons)
        {
            var at = button.TransformToVisual(root).TransformBounds(new Rect(0, 0, Side, Side));
            var end = part == WindowPart.Close ? strip.Right : at.Right + (Between / 2);
            var start = at.Left - (Between / 2);
            yield return (part, new Rect(start, strip.Top, Math.Max(0, end - start), strip.Height));
        }
    }

    /// <summary>A button, for the smoke test to point at.</summary>
    internal FrameworkElement ButtonForSmokeTest(WindowPart part) => _buttons.First(b => b.Part == part).Button;

    private static void Call(Button button, string key) => AutomationProperties.SetName(button, AppHost.L.Get(key));

    private void ShowMaximised(bool maximised)
    {
        if (maximised != _maximised)
        {
            _maximised = maximised;
            MaximiseIcon.Data = Bind.Glyph(maximised ? "IconRestore" : "IconMaximise");
            Call(MaximiseButton, maximised ? "Window_Restore" : "Window_Maximise");
        }
    }

    private void OnPointer()
    {
        var (pointed, pressed) = _frame!.Pointer;
        foreach (var (part, button) in _buttons)
        {
            var state = pressed == part ? "Pressed" : pointed == part && pressed is null ? "PointerOver" : "Normal";
            VisualStateManager.GoToState(button, state, useTransitions: false);
        }

        Tip(null);
        _hover.Stop();
        if (pointed is WindowPart.Minimise or WindowPart.Close && pressed is null)
        {
            _hover.Start(); // over Maximise Windows shows its Snap Layouts
        }
    }

    private void ShowTip()
    {
        if (_frame?.Pointer.Pointed is { } part)
        {
            Tip(_buttons.FirstOrDefault(b => b.Part == part).Button);
        }
    }

    /// <summary>
    /// The name of the button the pointer rests on, or of none: XAML does not see the pointer there, so its tooltips
    /// do not open by themselves. One opened by hand has to belong to its button, or WinUI fails.
    /// </summary>
    private void Tip(Button? button)
    {
        try
        {
            if (_tip is not null)
            {
                _tip.IsOpen = false;
                _tip = null;
            }

            if (button is not null)
            {
                if (ToolTipService.GetToolTip(button) is not ToolTip tip)
                {
                    tip = new ToolTip { Placement = PlacementMode.Bottom };
                    ToolTipService.SetToolTip(button, tip);
                }

                tip.Content = AutomationProperties.GetName(button);
                tip.IsOpen = true;
                _tip = tip;
            }
        }
        catch (Exception e)
        {
            // A timer's failure would end the app, for a tooltip.
            AppLog.Write("a tooltip of the window's buttons does not open", e);
        }
    }

    // Pressed by a screen reader; the pointer's presses come from the frame.
    private void OnMinimiseClick(object sender, RoutedEventArgs e) => _frame?.Press(WindowPart.Minimise);

    private void OnMaximiseClick(object sender, RoutedEventArgs e) => _frame?.Press(WindowPart.Maximise);

    private void OnCloseClick(object sender, RoutedEventArgs e) => _frame?.Press(WindowPart.Close);
}
