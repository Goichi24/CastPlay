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

    private static readonly SolidColorBrush PausedDotBrush = CreateFrozenBrush(Color.FromRgb(0xF5, 0x9E, 0x0B));
    private static readonly SolidColorBrush LiveDotBrush = CreateFrozenBrush(Color.FromRgb(0x22, 0xC5, 0x5E));
    private static readonly SolidColorBrush OverlayNormalBgBrush = CreateFrozenBrush(Color.FromArgb(225, 24, 24, 30));
    private static readonly SolidColorBrush OverlayHoverBgBrush = CreateFrozenBrush(Color.FromArgb(245, 44, 44, 54));
    private static readonly SolidColorBrush OverlayBorderBrush = CreateFrozenBrush(Color.FromArgb(95, 255, 255, 255));

    private static SolidColorBrush CreateFrozenBrush(Color color)
    {
        var brush = new SolidColorBrush(color);
        brush.Freeze();
        return brush;
    }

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
    private readonly Action<bool>? _onAlwaysOnTopChanged;
    private readonly Action<int, bool>? _onVideoRotationChanged;
    private readonly Func<byte[]?>? _tryGetNativeFrame;
    private readonly DispatcherTimer _attachTimer;
    private readonly DispatcherTimer _toastTimer;
    private readonly DispatcherTimer _recTimer;

    private DisplayMode _currentMode = DisplayMode.Windowed;
    private Rect _restoreBounds = new(120, 80, 1120, 680);
    private WindowState _restoreWindowState = WindowState.Normal;
    private bool _allowClose;
    private bool _everAttachedVideoThisSession;
    private bool _isPaused;
    private BitmapSource? _pausedBaseFrame;
    private BitmapSource? _pausedFrame;
    private int _currentRotation;
    private int _activeStreamRotation;
    private bool _isRecording;
    private DateTime _recordingStartUtc;
    private Window? _fullScreenHintOverlay;
    private DispatcherTimer? _fullScreenOverlayTimer;
    private bool _isCapturingFrame;

    public bool HasHadVideoAndLostIt() => _everAttachedVideoThisSession && !VideoHost.HasEmbeddedVideo;

    public DisplayWindow(
        Func<int?> getProcessId,
        Action<DisplayMode> onDisplayModeChanged,
        Action<bool>? onAlwaysOnTopChanged = null,
        Action<int, bool>? onVideoRotationChanged = null,
        Func<byte[]?>? tryGetNativeFrame = null)
    {
        InitializeComponent();
        _getProcessId = getProcessId;
        _onDisplayModeChanged = onDisplayModeChanged;
        _onAlwaysOnTopChanged = onAlwaysOnTopChanged;
        _onVideoRotationChanged = onVideoRotationChanged;
        _tryGetNativeFrame = tryGetNativeFrame;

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

        _recTimer = new DispatcherTimer
        {
            Interval = TimeSpan.FromSeconds(1)
        };
        _recTimer.Tick += RecTimer_Tick;
    }

    public void ShowForStream(string deviceName, DisplayMode mode, bool alwaysOnTop, int videoRotation = 0, bool isRecording = false)
    {
        HeaderTitleText.Text = string.IsNullOrWhiteSpace(deviceName)
            ? "CastPlay Display — กำลังรับสัญญาณภาพและเสียง"
            : $"CastPlay Display — {deviceName}";

        SetAlwaysOnTop(alwaysOnTop);
        SetVideoRotation(videoRotation);
        _activeStreamRotation = _currentRotation;
        SetRecordingIndicator(isRecording);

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
        SetRecordingIndicator(false);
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
        _recTimer.Stop();
        CloseFullScreenOverlay();
        Close();
    }

    public void SetAlwaysOnTop(bool enabled)
    {
        Topmost = enabled;
        PinButtonText.Text = enabled ? "ปักหมุดอยู่" : "ปักหมุดด้านบน";
    }

    public void SetVideoRotation(int degrees)
    {
        _currentRotation = AirPlaySettings.NormalizeRotation(degrees);
        RotateButtonText.Text = _currentRotation == 0 ? "หมุน 90°" : $"หมุน ({_currentRotation}°)";

        if (_isPaused && _pausedBaseFrame != null)
        {
            _pausedFrame = ApplyRotation(_pausedBaseFrame, _currentRotation);
            PausedFrameImage.Source = _pausedFrame;
        }
    }

    private void SetRecordingIndicator(bool isRecording)
    {
        _isRecording = isRecording;
        if (isRecording)
        {
            if (!_recTimer.IsEnabled)
            {
                _recordingStartUtc = DateTime.UtcNow;
                RecBadgeText.Text = "● REC 00:00";
                RecBadgeBorder.Visibility = Visibility.Visible;
                _recTimer.Start();
            }
        }
        else
        {
            _recTimer.Stop();
            RecBadgeBorder.Visibility = Visibility.Collapsed;
            RecBadgeText.Text = "● REC 00:00";
        }
    }

    private void RecTimer_Tick(object? sender, EventArgs e)
    {
        if (!_isRecording)
        {
            _recTimer.Stop();
            return;
        }

        var elapsed = DateTime.UtcNow - _recordingStartUtc;
        RecBadgeText.Text = elapsed.TotalHours >= 1
            ? $"● REC {(int)elapsed.TotalHours:00}:{elapsed.Minutes:00}:{elapsed.Seconds:00}"
            : $"● REC {elapsed.Minutes:00}:{elapsed.Seconds:00}";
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
            // Save windowed bounds before entering fullscreen (guard against NaN before initial layout)
            _restoreWindowState = WindowState;
            if (WindowState == WindowState.Normal &&
                !double.IsNaN(Left) && !double.IsNaN(Top) &&
                !double.IsNaN(Width) && !double.IsNaN(Height) &&
                Width > 0 && Height > 0)
            {
                _restoreBounds = new Rect(Left, Top, Width, Height);
            }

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

            double targetLeft = bounds.Left / dpiX;
            double targetTop = bounds.Top / dpiY;
            double targetWidth = bounds.Width / dpiX;
            double targetHeight = bounds.Height / dpiY;

            Left = targetLeft;
            Top = targetTop;
            Width = targetWidth;
            Height = targetHeight;

            ShowFullScreenOverlayHint(targetLeft, targetTop, targetWidth);
        }
        else
        {
            CloseFullScreenOverlay();

            WindowStyle = WindowStyle.SingleBorderWindow;
            ResizeMode = ResizeMode.CanResize;
            TopBarRow.Height = new GridLength(44);
            TopControlBar.Visibility = Visibility.Visible;
            ModeBadgeText.Text = _isPaused ? "Paused" : "Windowed Mode";

            if (!double.IsNaN(_restoreBounds.Left) && !double.IsNaN(_restoreBounds.Top) &&
                _restoreBounds.Width > 0 && _restoreBounds.Height > 0)
            {
                Left = _restoreBounds.Left;
                Top = _restoreBounds.Top;
                Width = _restoreBounds.Width;
                Height = _restoreBounds.Height;
            }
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

        if (_isCapturingFrame)
            return;

        _isCapturingFrame = true;
        try
        {
            // Hide FullScreen hint overlay momentarily so it is not captured in the frozen frame
            CloseFullScreenOverlay();

            // Capture and auto-crop off the UI thread so disk I/O, Thread.Sleep, and pixel loops never freeze the window
            var (cropped, isNativeUnrotated) = await CaptureAndCropFrameAsync();
            if (!IsVisible || !VideoHost.HasEmbeddedVideo || _isPaused)
                return;

            if (cropped == null)
            {
                ShowToast("ไม่สามารถหยุดภาพได้ในขณะนี้");
                return;
            }

            // Store unrotated 0-degree base frame so pressing R while paused rotates smoothly from 0 deg
            _pausedBaseFrame = isNativeUnrotated ? cropped : ApplyRotation(cropped, (360 - _currentRotation) % 360);
            var displayFrame = isNativeUnrotated ? ApplyRotation(_pausedBaseFrame, _currentRotation) : cropped;

            _isPaused = true;
            _pausedFrame = displayFrame;
            PausedFrameImage.Source = displayFrame;
            VideoHost.Visibility = Visibility.Collapsed;
            PausedOverlayContainer.Visibility = Visibility.Visible;

            PauseButton.Appearance = ControlAppearance.Primary;
            PauseButtonIcon.Symbol = SymbolRegular.Play20;
            PauseButtonText.Text = "เล่นต่อ";
            LiveStatusDot.Fill = PausedDotBrush;
            ModeBadgeText.Text = _currentMode == DisplayMode.FullScreen ? "Paused (Full Screen)" : "Paused";
        }
        finally
        {
            _isCapturingFrame = false;
        }
    }

    private void ResumeFromPause(bool restoreVideoVisibility)
    {
        bool needsRotationRestart = _isPaused && restoreVideoVisibility && _currentRotation != _activeStreamRotation;

        _isPaused = false;
        _pausedBaseFrame = null;
        _pausedFrame = null;
        PausedFrameImage.Source = null;
        PausedOverlayContainer.Visibility = Visibility.Collapsed;

        if (restoreVideoVisibility && VideoHost.HasEmbeddedVideo)
            VideoHost.Visibility = Visibility.Visible;

        PauseButton.Appearance = ControlAppearance.Secondary;
        PauseButtonIcon.Symbol = SymbolRegular.Pause20;
        PauseButtonText.Text = "หยุดภาพ";
        LiveStatusDot.Fill = LiveDotBrush;
        ModeBadgeText.Text = _currentMode == DisplayMode.FullScreen ? "Full Screen" : "Windowed Mode";

        if (needsRotationRestart)
        {
            _activeStreamRotation = _currentRotation;
            _onVideoRotationChanged?.Invoke(_currentRotation, true);
        }
    }

    private void RotateVideo90()
    {
        var nextRotation = (_currentRotation + 90) % 360;
        _currentRotation = nextRotation;
        RotateButtonText.Text = _currentRotation == 0 ? "หมุน 90°" : $"หมุน ({_currentRotation}°)";

        if (_isPaused && _pausedBaseFrame != null)
        {
            // 0ms instant rotation while paused via TransformedBitmap without restarting stream
            _pausedFrame = ApplyRotation(_pausedBaseFrame, _currentRotation);
            PausedFrameImage.Source = _pausedFrame;
            ShowToast($"หมุนภาพชั่วคราวเป็น {_currentRotation}°");
            _onVideoRotationChanged?.Invoke(_currentRotation, false);
            return;
        }

        _activeStreamRotation = _currentRotation;
        ShowToast($"กำลังหมุนภาพ GPU เป็น {_currentRotation}°...");
        _onVideoRotationChanged?.Invoke(_currentRotation, true);
    }

    private static BitmapSource ApplyRotation(BitmapSource source, int degrees)
    {
        var normalized = AirPlaySettings.NormalizeRotation(degrees);
        if (normalized == 0)
            return source;

        var rotated = new TransformedBitmap(source, new RotateTransform(normalized));
        rotated.Freeze();
        return rotated;
    }

    private async Task CaptureAndSaveScreenshotAsync()
    {
        if (_isCapturingFrame)
            return;

        BitmapSource? captured;

        if (_isPaused && _pausedFrame != null)
        {
            // Reuse the already-cropped and rotated frozen frame without running AutoCropBlackBars a second time
            captured = _pausedFrame;
        }
        else if (VideoHost.HasEmbeddedVideo)
        {
            _isCapturingFrame = true;
            try
            {
                CloseFullScreenOverlay();
                var (cropped, isNativeUnrotated) = await CaptureAndCropFrameAsync();
                captured = cropped != null
                    ? (isNativeUnrotated ? ApplyRotation(cropped, _currentRotation) : cropped)
                    : null;
            }
            finally
            {
                _isCapturingFrame = false;
            }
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
        var defaultFileName = $"CastPlay_{DateTime.Now:yyyyMMdd_HHmmss}.png";

        var dialog = new SaveFileDialog
        {
            Title = "บันทึกภาพแคปหน้าจอ CastPlay",
            InitialDirectory = downloadsDir,
            FileName = defaultFileName,
            DefaultExt = ".png",
            Filter = "PNG Image (*.png)|*.png|JPEG Image (*.jpg)|*.jpg"
        };

        if (dialog.ShowDialog(this) != true)
            return;

        var targetPath = dialog.FileName;
        var isJpeg = Path.GetExtension(targetPath).Equals(".jpg", StringComparison.OrdinalIgnoreCase)
                     || Path.GetExtension(targetPath).Equals(".jpeg", StringComparison.OrdinalIgnoreCase);

        try
        {
            await Task.Run(() =>
            {
                BitmapEncoder encoder = isJpeg
                    ? new JpegBitmapEncoder { QualityLevel = 95 }
                    : new PngBitmapEncoder();

                encoder.Frames.Add(BitmapFrame.Create(captured));

                using var stream = new FileStream(targetPath, FileMode.Create, FileAccess.Write);
                encoder.Save(stream);
            });

            ShowToast($"บันทึกแล้ว ({captured.PixelWidth}×{captured.PixelHeight})");
        }
        catch (Exception ex)
        {
            System.Windows.MessageBox.Show(
                this,
                $"ไม่สามารถบันทึกภาพได้:\n{ex.Message}",
                "CastPlay",
                System.Windows.MessageBoxButton.OK,
                MessageBoxImage.Error);
        }
    }

    /// <summary>
    /// Captures and auto-crops the current native-resolution frame (or canvas fallback)
    /// completely off the UI thread so disk I/O and pixel scanning never stall WPF rendering.
    /// </summary>
    private async Task<(BitmapSource? Frame, bool IsNativeUnrotated)> CaptureAndCropFrameAsync()
    {
        var canvasRect = TryGetVideoCanvasScreenRect();

        return await Task.Run(() =>
        {
            var (raw, isNativeUnrotated) = CaptureNativeOrCanvasBitmap(canvasRect);
            if (raw == null)
                return ((BitmapSource?)null, isNativeUnrotated);

            var cropped = AutoCropBlackBars(raw);
            return ((BitmapSource?)cropped, isNativeUnrotated);
        });
    }

    private (int X, int Y, int Width, int Height)? TryGetVideoCanvasScreenRect()
    {
        try
        {
            if (VideoCanvasGrid.ActualWidth <= 0 || VideoCanvasGrid.ActualHeight <= 0)
                return null;

            var source = PresentationSource.FromVisual(VideoCanvasGrid);
            double dpiX = source?.CompositionTarget?.TransformToDevice.M11 ?? 1.0;
            double dpiY = source?.CompositionTarget?.TransformToDevice.M22 ?? 1.0;

            var topLeft = VideoCanvasGrid.PointToScreen(new Point(0, 0));
            int x = (int)Math.Round(topLeft.X);
            int y = (int)Math.Round(topLeft.Y);
            int width = Math.Max(1, (int)Math.Round(VideoCanvasGrid.ActualWidth * dpiX));
            int height = Math.Max(1, (int)Math.Round(VideoCanvasGrid.ActualHeight * dpiY));
            return (x, y, width, height);
        }
        catch
        {
            return null;
        }
    }

    /// <summary>
    /// Captures the full native-resolution iPhone/iPad frame directly from the GStreamer tee snapshot branch
    /// without ever resizing, moving, or flickering DisplayWindow. Falls back to the current canvas bitmap
    /// (also without resizing) if the first native snapshot frame has not arrived yet.
    /// </summary>
    private (BitmapSource? Frame, bool IsNativeUnrotated) CaptureNativeOrCanvasBitmap((int X, int Y, int Width, int Height)? canvasRect)
    {
        try
        {
            var jpegBytes = _tryGetNativeFrame?.Invoke();
            if (jpegBytes != null && jpegBytes.Length > 0)
            {
                using var ms = new MemoryStream(jpegBytes);
                var bmp = new BitmapImage();
                bmp.BeginInit();
                bmp.CacheOption = BitmapCacheOption.OnLoad;
                bmp.StreamSource = ms;
                bmp.EndInit();
                bmp.Freeze();
                // UxPlay 1.74 standard rotation flags (-r R / -f I / -r L) insert videoflip BEFORE snaptee,
                // so the captured native JPEG already reflects the active stream rotation.
                return (bmp, false);
            }
        }
        catch
        {
            // Fall back to direct canvas capture below
        }

        return (canvasRect.HasValue ? CaptureScreenRegionBitmap(canvasRect.Value) : null, false);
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

            // Trim pillarbox / letterbox bars symmetrically (min of left/right and top/bottom)
            // so pure-black Dark Mode content on one edge of an iPhone screen is never sliced off.
            int rightMargin = width - 1 - right;
            int bottomMargin = height - 1 - bottom;
            int symX = Math.Min(left, rightMargin);
            int symY = Math.Min(top, bottomMargin);

            int cropWidth = width - (symX * 2);
            int cropHeight = height - (symY * 2);

            // Only apply crop if it meaningfully trims symmetric black bars and leaves a valid screen region
            if (cropWidth < 100 || cropHeight < 100 || (symX == 0 && symY == 0))
                return source;

            var cropped = new CroppedBitmap(source, new Int32Rect(symX, symY, cropWidth, cropHeight));
            cropped.Freeze();
            return cropped;
        }
        catch
        {
            return source;
        }
    }

    private static BitmapSource? CaptureScreenRegionBitmap((int X, int Y, int Width, int Height) rect)
    {
        try
        {
            int x = rect.X;
            int y = rect.Y;
            int width = Math.Max(1, rect.Width);
            int height = Math.Max(1, rect.Height);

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

    private void PauseButton_Click(object sender, RoutedEventArgs e)
    {
        _ = TogglePauseAsync();
    }

    private void ScreenshotButton_Click(object sender, RoutedEventArgs e)
    {
        _ = CaptureAndSaveScreenshotAsync();
    }

    private void RotateButton_Click(object sender, RoutedEventArgs e)
    {
        RotateVideo90();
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
        bool next = !Topmost;
        SetAlwaysOnTop(next);
        _onAlwaysOnTopChanged?.Invoke(next);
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
        else if (e.Key == Key.R)
        {
            RotateVideo90();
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
    private void ShowFullScreenOverlayHint(double? targetLeft = null, double? targetTop = null, double? targetWidth = null)
    {
        CloseFullScreenOverlay();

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
            Text = "Space: หยุดภาพ • S: แคปภาพ • R: หมุนภาพ • Esc/F11",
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
            Background = OverlayNormalBgBrush,
            BorderBrush = OverlayBorderBrush,
            BorderThickness = new Thickness(1),
            Padding = new Thickness(12, 0, 12, 0),
            Cursor = Cursors.Hand,
            Child = contentPanel
        };

        pillBorder.MouseEnter += (_, _) => pillBorder.Background = OverlayHoverBgBrush;
        pillBorder.MouseLeave += (_, _) => pillBorder.Background = OverlayNormalBgBrush;
        pillBorder.MouseLeftButtonUp += (_, _) => ApplyDisplayMode(DisplayMode.Windowed);

        const double pillWidth = 344;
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
            double anchorLeft = targetLeft ?? Left;
            double anchorTop = targetTop ?? Top;
            double anchorWidth = targetWidth ?? (Width > 0 && !double.IsNaN(Width) ? Width : ActualWidth);
            overlay.Left = anchorLeft + anchorWidth - pillWidth - 18;
            overlay.Top = anchorTop + 14;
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
        _fullScreenOverlayTimer = hideTimer;
        hideTimer.Start();
    }

    private void CloseFullScreenOverlay()
    {
        if (_fullScreenOverlayTimer != null)
        {
            try { _fullScreenOverlayTimer.Stop(); } catch { }
            _fullScreenOverlayTimer = null;
        }

        if (_fullScreenHintOverlay != null)
        {
            try { _fullScreenHintOverlay.Close(); } catch { }
            _fullScreenHintOverlay = null;
        }
    }
}
