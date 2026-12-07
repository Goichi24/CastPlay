using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using Wpf.Ui.Appearance;

namespace AirPlayReceiver.Views;

public partial class TrayFlyoutWindow : Window
{
    private const int DWMWA_USE_IMMERSIVE_DARK_MODE = 20;
    private const int DWMWA_WINDOW_CORNER_PREFERENCE = 33;
    private const int DWMWA_SYSTEMBACKDROP_TYPE = 38;

    private const int DWMWCP_ROUND = 2;
    private const int DWMSBT_TRANSIENTWINDOW = 3; // Acrylic / Liquid Glass backdrop

    [DllImport("dwmapi.dll", PreserveSig = true)]
    private static extern int DwmSetWindowAttribute(IntPtr hwnd, int attr, ref int attrValue, int attrSize);

    private readonly Action _onOpenMain;
    private readonly Action _onExitApp;
    private DateTime _lastDeactivatedUtc = DateTime.MinValue;

    public TrayFlyoutWindow(object dataContext, Action onOpenMain, Action onExitApp)
    {
        InitializeComponent();
        DataContext = dataContext;
        _onOpenMain = onOpenMain;
        _onExitApp = onExitApp;

        ApplicationThemeManager.Changed += OnApplicationThemeChanged;
        Closed += (_, _) => ApplicationThemeManager.Changed -= OnApplicationThemeChanged;
    }

    protected override void OnSourceInitialized(EventArgs e)
    {
        base.OnSourceInitialized(e);
        ApplyLiquidGlassBackdrop();
    }

    private void OnApplicationThemeChanged(ApplicationTheme currentTheme, Color systemAccent)
    {
        Dispatcher.Invoke(ApplyLiquidGlassBackdrop);
    }

    private void ApplyLiquidGlassBackdrop()
    {
        var isDark = ApplicationThemeManager.GetAppTheme() == ApplicationTheme.Dark;

        // Subtle luminous glass surface & border (rgba(255,255,255,0.18) in Dark, frosted glass in Light)
        if (isDark)
        {
            GlassRootBorder.Background = new SolidColorBrush(Color.FromArgb(0x28, 0x1A, 0x1C, 0x22));
            GlassRootBorder.BorderBrush = new SolidColorBrush(Color.FromArgb(0x2E, 0xFF, 0xFF, 0xFF)); // rgba(255,255,255,0.18)
            StartupCardBorder.Background = new SolidColorBrush(Color.FromArgb(0x1A, 0xFF, 0xFF, 0xFF));
            StartupCardBorder.BorderBrush = new SolidColorBrush(Color.FromArgb(0x24, 0xFF, 0xFF, 0xFF));
        }
        else
        {
            GlassRootBorder.Background = new SolidColorBrush(Color.FromArgb(0x40, 0xFF, 0xFF, 0xFF));
            GlassRootBorder.BorderBrush = new SolidColorBrush(Color.FromArgb(0x38, 0x00, 0x00, 0x00));
            StartupCardBorder.Background = new SolidColorBrush(Color.FromArgb(0x30, 0xFF, 0xFF, 0xFF));
            StartupCardBorder.BorderBrush = new SolidColorBrush(Color.FromArgb(0x1E, 0x00, 0x00, 0x00));
        }

        var hwnd = new WindowInteropHelper(this).Handle;
        if (hwnd == IntPtr.Zero)
            return;

        // Ensure WPF's HwndTarget background is fully transparent so DWM Acrylic shines through
        if (HwndSource.FromHwnd(hwnd)?.CompositionTarget is HwndTarget target)
        {
            target.BackgroundColor = Colors.Transparent;
        }

        int darkMode = isDark ? 1 : 0;
        _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, ref darkMode, sizeof(int));

        int cornerPreference = DWMWCP_ROUND;
        _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, ref cornerPreference, sizeof(int));

        int backdropType = DWMSBT_TRANSIENTWINDOW;
        _ = DwmSetWindowAttribute(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, ref backdropType, sizeof(int));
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
        ApplyLiquidGlassBackdrop();
        PositionBottomRight();
        Activate();
    }

    private void PositionBottomRight()
    {
        var workArea = SystemParameters.WorkArea;
        UpdateLayout();
        double w = ActualWidth > 0 ? ActualWidth : Width;
        double h = ActualHeight > 0 ? ActualHeight : 330;
        Left = workArea.Right - w - 12;
        Top = workArea.Bottom - h - 12;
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
