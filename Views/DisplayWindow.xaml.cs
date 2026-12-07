using System.ComponentModel;
using System.Windows;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Threading;
using AirPlayReceiver.Models;
using AirPlayReceiver.Services;

namespace AirPlayReceiver.Views;

public partial class DisplayWindow : Window
{
    private readonly Func<int?> _getProcessId;
    private readonly Action<DisplayMode> _onDisplayModeChanged;
    private readonly DispatcherTimer _attachTimer;

    private DisplayMode _currentMode = DisplayMode.Windowed;
    private Rect _restoreBounds = new(120, 80, 1120, 680);
    private WindowState _restoreWindowState = WindowState.Normal;
    private bool _allowClose;
    private bool _everAttachedVideoThisSession;
    private Window? _fullScreenHintOverlay;

    public bool HasHadVideoAndLostIt() => _everAttachedVideoThisSession && !VideoHost.HasEmbeddedVideo;

    public DisplayWindow(Func<int?> getProcessId, Action<DisplayMode> onDisplayModeChanged)
    {
        InitializeComponent();
        _getProcessId = getProcessId;
        _onDisplayModeChanged = onDisplayModeChanged;

        _attachTimer = new DispatcherTimer
        {
            Interval = TimeSpan.FromMilliseconds(220)
        };
        _attachTimer.Tick += AttachTimer_Tick;
    }

    public void ShowForStream(string deviceName, DisplayMode mode, bool alwaysOnTop)
    {
        HeaderTitleText.Text = string.IsNullOrWhiteSpace(deviceName)
            ? "AirPlay Display — กำลังรับสัญญาณภาพและเสียง"
            : $"AirPlay Display — {deviceName}";

        SetAlwaysOnTop(alwaysOnTop);

        if (!IsVisible)
            Show();

        if (WindowState == WindowState.Minimized)
            WindowState = WindowState.Normal;

        Activate();
        ApplyDisplayMode(mode, notifyParent: false);

        _attachTimer.Start();
    }

    public void StopWatchingAndHide()
    {
        _attachTimer.Stop();
        CloseFullScreenOverlay();
        _everAttachedVideoThisSession = false;
        VideoHost.DetachVideoWindow();
        VideoHost.Visibility = Visibility.Collapsed;
        WaitingPlaceholder.Visibility = Visibility.Visible;

        if (_currentMode == DisplayMode.FullScreen)
            ApplyDisplayMode(DisplayMode.Windowed, notifyParent: false);

        if (IsVisible)
            Hide();
    }

    public void ForceClose()
    {
        _allowClose = true;
        _attachTimer.Stop();
        CloseFullScreenOverlay();
        Close();
    }

    public void SetAlwaysOnTop(bool enabled)
    {
        Topmost = enabled;
        PinButtonText.Text = enabled ? "ปักหมุดอยู่" : "ปักหมุดด้านบน";
    }

    public void ApplyDisplayMode(DisplayMode mode, bool notifyParent = true)
    {
        if (_currentMode == mode && IsVisible)
        {
            if (mode == DisplayMode.FullScreen)
                ShowFullScreenOverlayHint();
            return;
        }

        _currentMode = mode;

        if (mode == DisplayMode.FullScreen)
        {
            // Save windowed bounds before entering fullscreen
            _restoreWindowState = WindowState;
            if (WindowState == WindowState.Normal)
                _restoreBounds = new Rect(Left, Top, Width, Height);

            TopBarRow.Height = new GridLength(0);
            TopControlBar.Visibility = Visibility.Collapsed;
            ModeBadgeText.Text = "Full Screen";

            WindowState = WindowState.Normal;
            WindowStyle = WindowStyle.None;
            ResizeMode = ResizeMode.NoResize;

            var hwnd = new WindowInteropHelper(this).Handle;
            var bounds = NativeWindowHelper.GetCurrentMonitorBounds(hwnd);
            var source = PresentationSource.FromVisual(this);
            double dpiX = source?.CompositionTarget?.TransformToDevice.M11 ?? 1.0;
            double dpiY = source?.CompositionTarget?.TransformToDevice.M22 ?? 1.0;

            Left = bounds.Left / dpiX;
            Top = bounds.Top / dpiY;
            Width = bounds.Width / dpiX;
            Height = bounds.Height / dpiY;

            ShowFullScreenOverlayHint();
        }
        else
        {
            CloseFullScreenOverlay();

            WindowStyle = WindowStyle.SingleBorderWindow;
            ResizeMode = ResizeMode.CanResize;
            TopBarRow.Height = new GridLength(44);
            TopControlBar.Visibility = Visibility.Visible;
            ModeBadgeText.Text = "Windowed Mode";

            Left = _restoreBounds.Left;
            Top = _restoreBounds.Top;
            Width = _restoreBounds.Width;
            Height = _restoreBounds.Height;
            WindowState = _restoreWindowState;
        }

        if (notifyParent)
            _onDisplayModeChanged(mode);
    }

    private void AttachTimer_Tick(object? sender, EventArgs e)
    {
        if (VideoHost.HasEmbeddedVideo)
            return;

        var pid = _getProcessId();
        if (pid == null)
            return;

        var videoHwnd = NativeWindowHelper.FindVideoWindowForProcess(pid.Value);
        if (videoHwnd != IntPtr.Zero)
        {
            _everAttachedVideoThisSession = true;
            WaitingPlaceholder.Visibility = Visibility.Collapsed;
            VideoHost.Visibility = Visibility.Visible;
            VideoHost.UpdateLayout();
            VideoHost.AttachVideoWindow(videoHwnd);
        }
    }

    private void ToggleFullScreenButton_Click(object sender, RoutedEventArgs e)
    {
        var next = _currentMode == DisplayMode.FullScreen
            ? DisplayMode.Windowed
            : DisplayMode.FullScreen;
        ApplyDisplayMode(next);
    }

    private void PinButton_Click(object sender, RoutedEventArgs e)
    {
        SetAlwaysOnTop(!Topmost);
    }

    private void Window_KeyDown(object sender, KeyEventArgs e)
    {
        if (e.Key == Key.F11)
        {
            var next = _currentMode == DisplayMode.FullScreen
                ? DisplayMode.Windowed
                : DisplayMode.FullScreen;
            ApplyDisplayMode(next);
            e.Handled = true;
        }
        else if (e.Key == Key.Escape && _currentMode == DisplayMode.FullScreen)
        {
            ApplyDisplayMode(DisplayMode.Windowed);
            e.Handled = true;
        }
    }

    private void Window_Closing(object? sender, CancelEventArgs e)
    {
        if (!_allowClose)
        {
            e.Cancel = true;
            if (_currentMode == DisplayMode.FullScreen)
                ApplyDisplayMode(DisplayMode.Windowed);
            Hide();
        }
    }

    /// <summary>
    /// Displays a compact Windows 11 pill in the top-right corner for 3.5 seconds
    /// when entering Full Screen, with a clickable "สลับเป็น Windowed Mode" action.
    /// </summary>
    private void ShowFullScreenOverlayHint()
    {
        CloseFullScreenOverlay();

        var normalBg = new System.Windows.Media.SolidColorBrush(System.Windows.Media.Color.FromArgb(225, 24, 24, 30));
        var hoverBg = new System.Windows.Media.SolidColorBrush(System.Windows.Media.Color.FromArgb(245, 44, 44, 54));
        var borderBrush = new System.Windows.Media.SolidColorBrush(System.Windows.Media.Color.FromArgb(95, 255, 255, 255));

        var icon = new Wpf.Ui.Controls.SymbolIcon
        {
            Symbol = Wpf.Ui.Controls.SymbolRegular.FullScreenMinimize20,
            FontSize = 14,
            Foreground = System.Windows.Media.Brushes.White,
            VerticalAlignment = VerticalAlignment.Center,
            Margin = new Thickness(0, 0, 7, 0)
        };

        var label = new System.Windows.Controls.TextBlock
        {
            Text = "Windowed Mode (Esc / F11)",
            Foreground = System.Windows.Media.Brushes.White,
            FontSize = 12,
            FontWeight = FontWeights.SemiBold,
            VerticalAlignment = VerticalAlignment.Center
        };

        var contentPanel = new System.Windows.Controls.StackPanel
        {
            Orientation = System.Windows.Controls.Orientation.Horizontal,
            HorizontalAlignment = HorizontalAlignment.Center,
            VerticalAlignment = VerticalAlignment.Center
        };
        contentPanel.Children.Add(icon);
        contentPanel.Children.Add(label);

        var pillBorder = new System.Windows.Controls.Border
        {
            CornerRadius = new CornerRadius(17),
            Background = normalBg,
            BorderBrush = borderBrush,
            BorderThickness = new Thickness(1),
            Padding = new Thickness(12, 0, 12, 0),
            Cursor = Cursors.Hand,
            Child = contentPanel
        };

        pillBorder.MouseEnter += (_, _) => pillBorder.Background = hoverBg;
        pillBorder.MouseLeave += (_, _) => pillBorder.Background = normalBg;
        pillBorder.MouseLeftButtonUp += (_, _) => ApplyDisplayMode(DisplayMode.Windowed);

        const double pillWidth = 224;
        const double pillHeight = 34;

        var overlay = new Window
        {
            WindowStyle = WindowStyle.None,
            ResizeMode = ResizeMode.NoResize,
            AllowsTransparency = true,
            Background = System.Windows.Media.Brushes.Transparent,
            SizeToContent = SizeToContent.Manual,
            Width = pillWidth,
            Height = pillHeight,
            MinWidth = pillWidth,
            MinHeight = pillHeight,
            WindowStartupLocation = WindowStartupLocation.Manual,
            ShowInTaskbar = false,
            ShowActivated = false,
            Topmost = true,
            Owner = this,
            Content = pillBorder
        };

        void PositionTopRight()
        {
            overlay.Left = Left + ActualWidth - pillWidth - 18;
            overlay.Top = Top + 14;
        }

        overlay.Loaded += (_, _) => PositionTopRight();

        _fullScreenHintOverlay = overlay;
        PositionTopRight();
        overlay.Show();

        var hideTimer = new DispatcherTimer { Interval = TimeSpan.FromSeconds(3.5) };
        hideTimer.Tick += (_, _) =>
        {
            hideTimer.Stop();
            CloseFullScreenOverlay();
        };
        hideTimer.Start();
    }

    private void CloseFullScreenOverlay()
    {
        if (_fullScreenHintOverlay != null)
        {
            try { _fullScreenHintOverlay.Close(); } catch { }
            _fullScreenHintOverlay = null;
        }
    }
}
