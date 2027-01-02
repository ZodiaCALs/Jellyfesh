using Jellyfesh.App.Shell;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Markup;
using Windows.Foundation;

namespace Jellyfesh.App.Controls;

/// <summary>
/// A field under its name, with a line on what goes in it: for fields that stand together and are more than a TextBox with
/// a header (a password with its eye). Narrator reads the name and the line with the field.
/// </summary>
[ContentProperty(Name = nameof(Field))]
public sealed partial class LabelledField : StackPanel
{
    private readonly TextBlock _label = new() { Style = (Style)Application.Current.Resources["JfBodyText"] };
    private readonly TextBlock _note = new() { Style = (Style)Application.Current.Resources["JfNoteText"], Margin = new Thickness(0, 6, 0, 0), Visibility = Visibility.Collapsed };
    private FrameworkElement? _field;

    public LabelledField()
    {
        AutomationProperties.SetAccessibilityView(_label, Microsoft.UI.Xaml.Automation.Peers.AccessibilityView.Raw);
        AutomationProperties.SetAccessibilityView(_note, Microsoft.UI.Xaml.Automation.Peers.AccessibilityView.Raw);
        Children.Add(_label);
        Children.Add(_note);
    }

    public FrameworkElement? Field
    {
        get => _field;
        set
        {
            if (_field is not null)
            {
                Children.Remove(_field);
            }

            _field = value;
            if (value is not null)
            {
                value.Margin = new Thickness(0, 6, 0, 0);
                Children.Insert(1, value);
                Describe(_label.Text, _note.Text);
            }
        }
    }

    public string Label
    {
        get => _label.Text;
        set => Describe(_label.Text = value, _note.Text);
    }

    /// <summary>What goes in it; nothing: the line is not there.</summary>
    public string? Note
    {
        get => _note.Text;
        set
        {
            _note.Text = value ?? string.Empty;
            _note.Visibility = Bind.VisibleIf(value);
            Describe(_label.Text, _note.Text);
        }
    }

    private void Describe(string label, string note)
    {
        if (_field is PasswordField password)
        {
            password.Describe(label, note);
        }
        else if (_field is not null)
        {
            AutomationProperties.SetName(_field, label);
            AutomationProperties.SetHelpText(_field, note);
        }
    }
}

/// <summary>
/// A password (docs/ui.md, "Accounts"): a PasswordBox with an eye at its end that shows what was typed and hides it again.
/// WinUI's own eye shows it only while it is held down, and no key reaches it. What is typed is in the box and where
/// <see cref="Changed"/> takes it.
/// </summary>
public sealed partial class PasswordField : Grid
{
    /// <summary>The eye's side, and how far it stands from the field's end.</summary>
    private const double Eye = 28;
    private const double EyeMargin = 4;

    private readonly PasswordBox _box = new() { PasswordRevealMode = PasswordRevealMode.Hidden };
    private readonly StrokeIcon _icon = new();
    private readonly Button _eye;

    public PasswordField()
    {
        _box.Padding = new Thickness(12, 7, Eye + (2 * EyeMargin), 8); // what is typed ends before the eye
        _box.PasswordChanged += (_, _) => Changed?.Invoke(_box.Password);
        _eye = new Button
        {
            Style = (Style)Application.Current.Resources["JfSmallCircleStyle"],
            Content = _icon,
            Margin = new Thickness(0, 0, EyeMargin, 0),
            HorizontalAlignment = HorizontalAlignment.Right,
            VerticalAlignment = VerticalAlignment.Center,
            AllowFocusOnInteraction = false, // a click leaves the keyboard in the field
        };
        _eye.Click += (_, _) => Show(_box.PasswordRevealMode == PasswordRevealMode.Hidden);
        Children.Add(_box);
        Children.Add(_eye);
        Show(false);
    }

    /// <summary>What was typed has changed.</summary>
    public event Action<string>? Changed;

    public string Password
    {
        get => _box.Password;
        set
        {
            if (_box.Password != value)
            {
                _box.Password = value;
            }
        }
    }

    /// <summary>The field itself, for the focus.</summary>
    public Control Box => _box;

    internal void Describe(string label, string note)
    {
        AutomationProperties.SetName(_box, label);
        AutomationProperties.SetHelpText(_box, note);
    }

    private void Show(bool shown)
    {
        _box.PasswordRevealMode = shown ? PasswordRevealMode.Visible : PasswordRevealMode.Hidden;
        _icon.Data = Bind.Glyph(shown ? "IconEyeOff" : "IconEye");
        var does = AppHost.L.Get(shown ? "Account_HidePassword" : "Account_ShowPassword");
        AutomationProperties.SetName(_eye, does);
        ToolTipService.SetToolTip(_eye, does);
    }
}
