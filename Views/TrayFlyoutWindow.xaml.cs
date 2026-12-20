using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using AirPlayReceiver.Services;
using Wpf.Ui.Appearance;

namespace AirPlayReceiver.Views;

public partial class TrayFlyoutWindow : Window
{
    private const int DWMWA_USE_IMMERSIVE_DARK_MODE = 20;
    private const int DWMWA_WINDOW_CORNER_PREFERENCE = 33;
    private const int DWMWA_SYSTEMBACKDROP_TYPE = 38;

    private const int DWMWCP_ROUND = 2;
    private const int DWMSBT_TRANSIENTWINDOW = 3; // Acrylic / Liquid Glass backdrop

    private static readonly SolidColorBrush DarkGlassBgBrush = CreateFrozenBrush(Color.FromArgb(0x28, 0x1A, 0x1C, 0x22));
    private static readonly SolidColorBrush DarkGlassBorderBrush = CreateFrozenBrush(Color.FromArgb(0x2E, 0xFF, 0xFF, 0xFF));
    private static readonly SolidColorBrush DarkCardBgBrush = CreateFrozenBrush(Color.FromArgb(0x1A, 0xFF, 0xFF, 0xFF));
    private static readonly SolidColorBrush DarkCardBorderBrush = CreateFrozenBrush(Color.FromArgb(0x24, 0xFF, 0xFF, 0xFF));

    private static readonly SolidColorBrush LightGlassBgBrush = CreateFrozenBrush(Color.FromArgb(0x40, 0xFF, 0xFF, 0xFF));
    private static readonly SolidColorBrush LightGlassBorderBrush = CreateFrozenBrush(Color.FromArgb(0x38, 0x00, 0x00, 0x00));
    private static readonly SolidColorBrush LightCardBgBrush = CreateFrozenBrush(Color.FromArgb(0x30, 0xFF, 0xFF, 0xFF));
    private static readonly SolidColorBrush LightCardBorderBrush = CreateFrozenBrush(Color.FromArgb(0x1E, 0x00, 0x00, 0x00));

    private static SolidColorBrush CreateFrozenBrush(Color color)
    {
        var brush = new SolidColorBrush(color);
        brush.Freeze();
        return brush;
    }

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
        if (!Dispatcher.HasShutdownStarted && !Dispatcher.HasShutdownFinished)
            Dispatcher.BeginInvoke(ApplyLiquidGlassBackdrop);
    }

    private void ApplyLiquidGlassBackdrop()
    {
        var isDark = ApplicationThemeManager.GetAppTheme() == ApplicationTheme.Dark;

        // Subtle luminous glass surface & border (rgba(255,255,255,0.18) in Dark, frosted glass in Light)
        if (isDark)
        {
            GlassRootBorder.Background = DarkGlassBgBrush;
            GlassRootBorder.BorderBrush = DarkGlassBorderBrush;
            StartupCardBorder.Background = DarkCardBgBrush;
            StartupCardBorder.BorderBrush = DarkCardBorderBrush;
            NowPlayingCardBorder.Background = DarkCardBgBrush;
            NowPlayingCardBorder.BorderBrush = DarkCardBorderBrush;
        }
        else
        {
            GlassRootBorder.Background = LightGlassBgBrush;
            GlassRootBorder.BorderBrush = LightGlassBorderBrush;
            StartupCardBorder.Background = LightCardBgBrush;
            StartupCardBorder.BorderBrush = LightCardBorderBrush;
            NowPlayingCardBorder.Background = LightCardBgBrush;
            NowPlayingCardBorder.BorderBrush = LightCardBorderBrush;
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

        PositionNearCursorWorkArea();
        Show();
        ApplyLiquidGlassBackdrop();
        PositionNearCursorWorkArea();
        Activate();
    }

    private void PositionNearCursorWorkArea()
    {
        UpdateLayout();
        double w = ActualWidth > 0 ? ActualWidth : Width;
        double h = ActualHeight > 0 ? ActualHeight : 330;

        var source = PresentationSource.FromVisual(this);
        double dpiX = source?.CompositionTarget?.TransformToDevice.M11 ?? 1.0;
        double dpiY = source?.CompositionTarget?.TransformToDevice.M22 ?? 1.0;

        var (cursor, workRect, monitorRect) = NativeWindowHelper.GetMonitorWorkAreaAtCursor();

        double workLeft = workRect.Left / dpiX;
        double workTop = workRect.Top / dpiY;
        double workRight = workRect.Right / dpiX;
        double workBottom = workRect.Bottom / dpiY;
        double cursorX = cursor.X / dpiX;
        double cursorY = cursor.Y / dpiY;

        const double margin = 12;

        // Detect taskbar edge on the target monitor so the flyout opens cleanly adjacent to it
        bool taskbarTop = workRect.Top > monitorRect.Top;
        bool taskbarLeft = workRect.Left > monitorRect.Left;
        bool taskbarRight = workRect.Right < monitorRect.Right;

        double targetLeft;
        double targetTop;

        if (taskbarLeft)
        {
            targetLeft = workLeft + margin;
            targetTop = Math.Clamp(cursorY - (h / 2), workTop + margin, Math.Max(workTop + margin, workBottom - h - margin));
        }
        else if (taskbarRight)
        {
            targetLeft = workRight - w - margin;
            targetTop = Math.Clamp(cursorY - (h / 2), workTop + margin, Math.Max(workTop + margin, workBottom - h - margin));
        }
        else if (taskbarTop)
        {
            targetLeft = Math.Clamp(cursorX - (w / 2), workLeft + margin, Math.Max(workLeft + margin, workRight - w - margin));
            targetTop = workTop + margin;
        }
        else
        {
            // Standard bottom taskbar: anchor near the clicked tray icon horizontally, clamped inside work area
            targetLeft = Math.Clamp(cursorX - (w / 2), workLeft + margin, Math.Max(workLeft + margin, workRight - w - margin));
            targetTop = workBottom - h - margin;
        }

        Left = targetLeft;
        Top = targetTop;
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
