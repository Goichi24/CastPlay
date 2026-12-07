using System.ComponentModel;
using System.IO;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Threading;
using AirPlayReceiver.Models;
using AirPlayReceiver.Services;
using Microsoft.Win32;
using Wpf.Ui.Controls;

namespace AirPlayReceiver.Views;

public partial class DisplayWindow : Window
{
    private const int SRCCOPY = 0x00CC0020;
    private static readonly Guid FOLDERID_Downloads = new("374DE290-123F-4565-9164-39C4925E467B");

    [DllImport("user32.dll")]
    private static extern IntPtr GetDC(IntPtr hWnd);

    [DllImport("user32.dll")]
    private static extern int ReleaseDC(IntPtr hWnd, IntPtr hDC);

    [DllImport("gdi32.dll")]
    private static extern IntPtr CreateCompatibleDC(IntPtr hdc);

    [DllImport("gdi32.dll")]
    private static extern IntPtr CreateCompatibleBitmap(IntPtr hdc, int nWidth, int nHeight);

    [DllImport("gdi32.dll")]
    private static extern IntPtr SelectObject(IntPtr hdc, IntPtr hgdiobj);

    [DllImport("gdi32.dll")]
    private static extern bool BitBlt(IntPtr hdcDest, int nXDest, int nYDest, int nWidth, int nHeight,
        IntPtr hdcSrc, int nXSrc, int nYSrc, int dwRop);

    [DllImport("gdi32.dll")]
    private static extern bool DeleteObject(IntPtr hObject);

    [DllImport("gdi32.dll")]
    private static extern bool DeleteDC(IntPtr hdc);

    [DllImport("shell32.dll")]
    private static extern int SHGetKnownFolderPath(ref Guid rfid, uint dwFlags, IntPtr hToken, out IntPtr ppszPath);

    private readonly Func<int?> _getProcessId;
    private readonly Action<DisplayMode> _onDisplayModeChanged;
    private readonly DispatcherTimer _attachTimer;
    private readonly DispatcherTimer _toastTimer;

    private DisplayMode _currentMode = DisplayMode.Windowed;
    private Rect _restoreBounds = new(120, 80, 1120, 680);
    private WindowState _restoreWindowState = WindowState.Normal;
    private bool _allowClose;
    private bool _everAttachedVideoThisSession;
    private bool _isPaused;
    private BitmapSource? _pausedFrame;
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

        _toastTimer = new DispatcherTimer
        {
            Interval = TimeSpan.FromSeconds(2.8)
        };
        _toastTimer.Tick += (_, _) =>
        {
            _toastTimer.Stop();
            ToastBadgeBorder.Visibility = Visibility.Collapsed;
        };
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
        ResumeFromPause(restoreVideoVisibility: false);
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
        _toastTimer.Stop();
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
            ModeBadgeText.Text = _isPaused ? "Paused (Full Screen)" : "Full Screen";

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
            ModeBadgeText.Text = _isPaused ? "Paused" : "Windowed Mode";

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
            if (!_isPaused)
                VideoHost.Visibility = Visibility.Visible;
            VideoHost.UpdateLayout();
            VideoHost.AttachVideoWindow(videoHwnd);
        }
    }

    private async Task TogglePauseAsync()
    {
        if (!VideoHost.HasEmbeddedVideo)
        {
            ShowToast("ยังไม่มีภาพให้หยุดชั่วคราว");
            return;
        }

        if (_isPaused)
        {
            ResumeFromPause(restoreVideoVisibility: true);
            return;
        }

        // Hide FullScreen hint overlay momentarily so it is not captured in the frozen frame
        CloseFullScreenOverlay();

        // Capture at full high-res monitor quality + auto-crop black bars so both the frozen display
        // AND any screenshot taken while paused are razor-sharp and match the exact iPhone/iPad screen!
        var rawFrame = await CaptureHighResVideoBitmapAsync();
        var frame = rawFrame != null ? AutoCropBlackBars(rawFrame) : null;
        if (frame == null)
        {
            ShowToast("ไม่สามารถหยุดภาพได้ในขณะนี้");
            return;
        }

        _isPaused = true;
        _pausedFrame = frame;
        PausedFrameImage.Source = frame;
        VideoHost.Visibility = Visibility.Collapsed;
        PausedOverlayContainer.Visibility = Visibility.Visible;

        PauseButton.Appearance = ControlAppearance.Primary;
        PauseButtonIcon.Symbol = SymbolRegular.Play20;
        PauseButtonText.Text = "เล่นต่อ";
        LiveStatusDot.Fill = new SolidColorBrush(Color.FromRgb(0xF5, 0x9E, 0x0B));
        ModeBadgeText.Text = _currentMode == DisplayMode.FullScreen ? "Paused (Full Screen)" : "Paused";
    }

    private void ResumeFromPause(bool restoreVideoVisibility)
    {
        _isPaused = false;
        _pausedFrame = null;
        PausedFrameImage.Source = null;
        PausedOverlayContainer.Visibility = Visibility.Collapsed;

        if (restoreVideoVisibility && VideoHost.HasEmbeddedVideo)
            VideoHost.Visibility = Visibility.Visible;

        PauseButton.Appearance = ControlAppearance.Secondary;
        PauseButtonIcon.Symbol = SymbolRegular.Pause20;
        PauseButtonText.Text = "หยุดภาพ";
        LiveStatusDot.Fill = new SolidColorBrush(Color.FromRgb(0x22, 0xC5, 0x5E));
        ModeBadgeText.Text = _currentMode == DisplayMode.FullScreen ? "Full Screen" : "Windowed Mode";
    }

    private async Task CaptureAndSaveScreenshotAsync()
    {
        BitmapSource? captured;

        if (_isPaused && _pausedFrame != null)
        {
            // Use the frozen frame and auto-crop black pillarbox/letterbox bars
            captured = AutoCropBlackBars(_pausedFrame);
        }
        else if (VideoHost.HasEmbeddedVideo)
        {
            CloseFullScreenOverlay();
            var raw = await CaptureHighResVideoBitmapAsync();
            captured = raw != null ? AutoCropBlackBars(raw) : null;
        }
        else
        {
            ShowToast("ยังไม่มีภาพสำหรับแคปหน้าจอ");
            return;
        }

        if (captured == null)
        {
            ShowToast("ไม่สามารถแคปภาพได้");
            return;
        }

        var downloadsDir = GetDownloadsFolderPath();
        var defaultFileName = $"AirPlay_{DateTime.Now:yyyy-MM-dd_HH-mm-ss}.png";

        var dialog = new SaveFileDialog
        {
            Title = "บันทึกภาพแคปหน้าจอ AirPlay",
            InitialDirectory = downloadsDir,
            FileName = defaultFileName,
            DefaultExt = ".png",
            Filter = "PNG Image (*.png)|*.png|JPEG Image (*.jpg)|*.jpg"
        };

        if (dialog.ShowDialog(this) != true)
            return;

        try
        {
            BitmapEncoder encoder = Path.GetExtension(dialog.FileName).Equals(".jpg", StringComparison.OrdinalIgnoreCase)
                || Path.GetExtension(dialog.FileName).Equals(".jpeg", StringComparison.OrdinalIgnoreCase)
                ? new JpegBitmapEncoder { QualityLevel = 95 }
                : new PngBitmapEncoder();

            encoder.Frames.Add(BitmapFrame.Create(captured));

            using var stream = new FileStream(dialog.FileName, FileMode.Create, FileAccess.Write);
            encoder.Save(stream);

            ShowToast($"บันทึกแล้ว ({captured.PixelWidth}×{captured.PixelHeight})");
        }
        catch (Exception ex)
        {
            System.Windows.MessageBox.Show(
                this,
                $"ไม่สามารถบันทึกภาพได้:\n{ex.Message}",
                "AirPlay Receiver",
                System.Windows.MessageBoxButton.OK,
                MessageBoxImage.Error);
        }
    }

    /// <summary>
    /// If the display window is currently in a small windowed size, briefly expands it to full monitor
    /// resolution for ~160ms so GStreamer D3D11 renders the iPhone/iPad frame at full crispness before capturing,
    /// then immediately restores the previous window size and position.
    /// </summary>
    private async Task<BitmapSource?> CaptureHighResVideoBitmapAsync()
    {
        var hwnd = new WindowInteropHelper(this).Handle;
        var bounds = NativeWindowHelper.GetCurrentMonitorBounds(hwnd);
        var source = PresentationSource.FromVisual(this);
        double dpiX = source?.CompositionTarget?.TransformToDevice.M11 ?? 1.0;
        double dpiY = source?.CompositionTarget?.TransformToDevice.M22 ?? 1.0;

        double currentPixelW = VideoCanvasGrid.ActualWidth * dpiX;
        double currentPixelH = VideoCanvasGrid.ActualHeight * dpiY;

        bool needsTemporaryExpand = _currentMode == DisplayMode.Windowed
            && (currentPixelW < bounds.Width * 0.90 || currentPixelH < bounds.Height * 0.90);

        if (!needsTemporaryExpand)
            return CaptureVideoCanvasBitmap();

        var savedState = WindowState;
        var savedBounds = WindowState == WindowState.Normal
            ? new Rect(Left, Top, Width, Height)
            : _restoreBounds;

        try
        {
            TopBarRow.Height = new GridLength(0);
            TopControlBar.Visibility = Visibility.Collapsed;
            WindowState = WindowState.Normal;
            WindowStyle = WindowStyle.None;
            ResizeMode = ResizeMode.NoResize;

            Left = bounds.Left / dpiX;
            Top = bounds.Top / dpiY;
            Width = bounds.Width / dpiX;
            Height = bounds.Height / dpiY;
            UpdateLayout();

            // Allow d3d11videosink a few frames to render at full monitor resolution
            await Task.Delay(170);

            return CaptureVideoCanvasBitmap();
        }
        finally
        {
            WindowStyle = WindowStyle.SingleBorderWindow;
            ResizeMode = ResizeMode.CanResize;
            TopBarRow.Height = new GridLength(44);
            TopControlBar.Visibility = Visibility.Visible;

            Left = savedBounds.Left;
            Top = savedBounds.Top;
            Width = savedBounds.Width;
            Height = savedBounds.Height;
            WindowState = savedState;
            UpdateLayout();
        }
    }

    /// <summary>
    /// Automatically detects and crops pure black pillarbox / letterbox bars around the iPhone / iPad video frame
    /// so screenshots match the exact screen dimensions of the mirrored device.
    /// </summary>
    private static BitmapSource AutoCropBlackBars(BitmapSource source)
    {
        try
        {
            var bgra = source.Format == PixelFormats.Bgra32
                ? source
                : new FormatConvertedBitmap(source, PixelFormats.Bgra32, null, 0);

            int width = bgra.PixelWidth;
            int height = bgra.PixelHeight;
            if (width < 64 || height < 64)
                return source;

            int stride = width * 4;
            var pixels = new byte[height * stride];
            bgra.CopyPixels(pixels, stride, 0);

            const byte threshold = 8;

            bool IsColumnNonBlack(int x)
            {
                int offset = x * 4;
                for (int y = 0; y < height; y += 2)
                {
                    int idx = y * stride + offset;
                    if (pixels[idx] > threshold || pixels[idx + 1] > threshold || pixels[idx + 2] > threshold)
                        return true;
                }
                return false;
            }

            int left = 0;
            while (left < width && !IsColumnNonBlack(left))
                left++;

            if (left >= width)
                return source; // Entire frame is black; do not crop

            int right = width - 1;
            while (right > left && !IsColumnNonBlack(right))
                right--;

            bool IsRowNonBlack(int y)
            {
                int rowStart = y * stride;
                for (int x = left; x <= right; x += 2)
                {
                    int idx = rowStart + x * 4;
                    if (pixels[idx] > threshold || pixels[idx + 1] > threshold || pixels[idx + 2] > threshold)
                        return true;
                }
                return false;
            }

            int top = 0;
            while (top < height && !IsRowNonBlack(top))
                top++;

            int bottom = height - 1;
            while (bottom > top && !IsRowNonBlack(bottom))
                bottom--;

            int cropWidth = right - left + 1;
            int cropHeight = bottom - top + 1;

            // Only apply crop if it meaningfully trims black bars and leaves a valid screen region
            if (cropWidth < 100 || cropHeight < 100 || (cropWidth == width && cropHeight == height))
                return source;

            var cropped = new CroppedBitmap(source, new Int32Rect(left, top, cropWidth, cropHeight));
            cropped.Freeze();
            return cropped;
        }
        catch
        {
            return source;
        }
    }

    private BitmapSource? CaptureVideoCanvasBitmap()
    {
        try
        {
            var source = PresentationSource.FromVisual(VideoCanvasGrid);
            double dpiX = source?.CompositionTarget?.TransformToDevice.M11 ?? 1.0;
            double dpiY = source?.CompositionTarget?.TransformToDevice.M22 ?? 1.0;

            var topLeft = VideoCanvasGrid.PointToScreen(new Point(0, 0));
            int x = (int)Math.Round(topLeft.X);
            int y = (int)Math.Round(topLeft.Y);
            int width = Math.Max(1, (int)Math.Round(VideoCanvasGrid.ActualWidth * dpiX));
            int height = Math.Max(1, (int)Math.Round(VideoCanvasGrid.ActualHeight * dpiY));

            IntPtr screenDc = GetDC(IntPtr.Zero);
            if (screenDc == IntPtr.Zero)
                return null;

            IntPtr memDc = IntPtr.Zero;
            IntPtr hBitmap = IntPtr.Zero;
            IntPtr oldBitmap = IntPtr.Zero;

            try
            {
                memDc = CreateCompatibleDC(screenDc);
                hBitmap = CreateCompatibleBitmap(screenDc, width, height);
                oldBitmap = SelectObject(memDc, hBitmap);

                if (!BitBlt(memDc, 0, 0, width, height, screenDc, x, y, SRCCOPY))
                    return null;

                var bmpSource = Imaging.CreateBitmapSourceFromHBitmap(
                    hBitmap,
                    IntPtr.Zero,
                    Int32Rect.Empty,
                    BitmapSizeOptions.FromEmptyOptions());
                bmpSource.Freeze();
                return bmpSource;
            }
            finally
            {
                if (oldBitmap != IntPtr.Zero && memDc != IntPtr.Zero)
                    SelectObject(memDc, oldBitmap);
                if (hBitmap != IntPtr.Zero)
                    DeleteObject(hBitmap);
                if (memDc != IntPtr.Zero)
                    DeleteDC(memDc);
                ReleaseDC(IntPtr.Zero, screenDc);
            }
        }
        catch
        {
            return null;
        }
    }

    private static string GetDownloadsFolderPath()
    {
        try
        {
            var folderId = FOLDERID_Downloads;
            if (SHGetKnownFolderPath(ref folderId, 0, IntPtr.Zero, out IntPtr outPath) == 0 && outPath != IntPtr.Zero)
            {
                try
                {
                    var path = Marshal.PtrToStringUni(outPath);
                    if (!string.IsNullOrWhiteSpace(path) && Directory.Exists(path))
                        return path;
                }
                finally
                {
                    Marshal.FreeCoTaskMem(outPath);
                }
            }
        }
        catch
        {
            // Fallback below
        }

        var fallback = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile), "Downloads");
        return Directory.Exists(fallback) ? fallback : Environment.GetFolderPath(Environment.SpecialFolder.MyPictures);
    }

    private void ShowToast(string message)
    {
        ToastBadgeText.Text = message;
        ToastBadgeBorder.Visibility = Visibility.Visible;
        _toastTimer.Stop();
        _toastTimer.Start();
    }

    private async void PauseButton_Click(object sender, RoutedEventArgs e)
    {
        await TogglePauseAsync();
    }

    private async void ScreenshotButton_Click(object sender, RoutedEventArgs e)
    {
        await CaptureAndSaveScreenshotAsync();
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
        else if (e.Key == Key.Space || e.Key == Key.P)
        {
            _ = TogglePauseAsync();
            e.Handled = true;
        }
        else if (e.Key == Key.S)
        {
            _ = CaptureAndSaveScreenshotAsync();
            e.Handled = true;
        }
    }

    private void Window_Closing(object? sender, CancelEventArgs e)
    {
        if (!_allowClose)
        {
            e.Cancel = true;
            ResumeFromPause(restoreVideoVisibility: false);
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

        var normalBg = new SolidColorBrush(Color.FromArgb(225, 24, 24, 30));
        var hoverBg = new SolidColorBrush(Color.FromArgb(245, 44, 44, 54));
        var borderBrush = new SolidColorBrush(Color.FromArgb(95, 255, 255, 255));

        var icon = new SymbolIcon
        {
            Symbol = SymbolRegular.FullScreenMinimize20,
            FontSize = 14,
            Foreground = Brushes.White,
            VerticalAlignment = VerticalAlignment.Center,
            Margin = new Thickness(0, 0, 7, 0)
        };

        var label = new System.Windows.Controls.TextBlock
        {
            Text = "Space: หยุดภาพ • S: แคปภาพ • Esc/F11",
            Foreground = Brushes.White,
            FontSize = 11.5,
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

        const double pillWidth = 286;
        const double pillHeight = 34;

        var overlay = new Window
        {
            WindowStyle = WindowStyle.None,
            ResizeMode = ResizeMode.NoResize,
            AllowsTransparency = true,
            Background = Brushes.Transparent,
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

        var hideTimer = new DispatcherTimer { Interval = TimeSpan.FromSeconds(3.8) };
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
