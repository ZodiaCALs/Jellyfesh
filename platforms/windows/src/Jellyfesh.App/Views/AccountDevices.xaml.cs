using Jellyfesh.ViewModels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;

namespace Jellyfesh.App.Views;

/// <summary>An account's devices (AccountDevices.xaml), each with the button its dialog says.</summary>
public sealed partial class AccountDevices : UserControl
{
    private IReadOnlyList<AccountDeviceRow> _rows = [];

    public AccountDevices() => InitializeComponent();

    /// <summary>A device's button was pressed.</summary>
    public event Action<AccountDeviceRow>? Chosen;

    /// <summary>What the button does ("Sign Out").</summary>
    public string Does { get; set; } = string.Empty;

    /// <summary>The devices; the same ones again leave the rows, and the focus in them, as they are.</summary>
    public IReadOnlyList<AccountDeviceRow> Rows
    {
        get => _rows;
        set
        {
            if (!_rows.SequenceEqual(value))
            {
                List.ItemsSource = _rows = value;
            }

            Visibility = Shell.Bind.VisibleIfAny(value.Count);
        }
    }

    private void OnButtonLoaded(object sender, RoutedEventArgs e)
    {
        if (sender is Button { Tag: AccountDeviceRow device } button)
        {
            button.Content = Does;
            AutomationProperties.SetName(button, $"{Does}, {device.Name}");
        }
    }

    private void OnClick(object sender, RoutedEventArgs e)
    {
        if ((sender as FrameworkElement)?.Tag is AccountDeviceRow device)
        {
            Chosen?.Invoke(device);
        }
    }
}
