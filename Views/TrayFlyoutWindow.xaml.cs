using System.Windows;
using System.Windows.Input;

namespace AirPlayReceiver.Views;

public partial class TrayFlyoutWindow : Window
{
    private readonly Action _onOpenMain;
    private readonly Action _onExitApp;
    private DateTime _lastDeactivatedUtc = DateTime.MinValue;

    public TrayFlyoutWindow(object dataContext, Action onOpenMain, Action onExitApp)
    {
        InitializeComponent();
        DataContext = dataContext;
        _onOpenMain = onOpenMain;
        _onExitApp = onExitApp;
    }

    public void ToggleNearTray()
    {
        if (IsVisible)
        {
            Hide();
            return;
        }

        // Prevent immediate reopen if the click that hid it was on the tray icon itself
        if ((DateTime.UtcNow - _lastDeactivatedUtc).TotalMilliseconds < 250)
            return;

        PositionBottomRight();
        Show();
        PositionBottomRight();
        Activate();
    }

    private void PositionBottomRight()
    {
        var workArea = SystemParameters.WorkArea;
        UpdateLayout();
        double w = ActualWidth > 0 ? ActualWidth : Width;
        double h = ActualHeight > 0 ? ActualHeight : 330;
        Left = workArea.Right - w - 4;
        Top = workArea.Bottom - h - 4;
    }

    private void Window_Deactivated(object? sender, EventArgs e)
    {
        _lastDeactivatedUtc = DateTime.UtcNow;
        if (IsVisible)
            Hide();
    }

    private void Window_KeyDown(object sender, KeyEventArgs e)
    {
        if (e.Key == Key.Escape)
        {
            Hide();
            e.Handled = true;
        }
    }

    private void OpenMainButton_Click(object sender, RoutedEventArgs e)
    {
        Hide();
        _onOpenMain();
    }

    private void ExitAppButton_Click(object sender, RoutedEventArgs e)
    {
        Hide();
        _onExitApp();
    }
}
