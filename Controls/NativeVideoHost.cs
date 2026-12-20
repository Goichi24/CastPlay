using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Interop;
using AirPlayReceiver.Services;

namespace AirPlayReceiver.Controls;

/// <summary>
/// Hosts an external Win32 HWND (UxPlay Direct3D11 / GStreamer video window)
/// seamlessly inside a WPF layout with automatic DPI-aware resizing.
/// </summary>
public class NativeVideoHost : HwndHost
{
    private const int WS_CHILD = 0x40000000;
    private const int WS_VISIBLE = 0x10000000;
    private const int WS_CLIPCHILDREN = 0x02000000;

    private IntPtr _containerHwnd = IntPtr.Zero;
    private IntPtr _embeddedVideoHwnd = IntPtr.Zero;
    private int _lastPixelWidth = 1280;
    private int _lastPixelHeight = 720;

    public bool HasEmbeddedVideo =>
        _embeddedVideoHwnd != IntPtr.Zero && NativeWindowHelper.IsWindow(_embeddedVideoHwnd);

    [DllImport("user32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    private static extern IntPtr CreateWindowEx(
        int dwExStyle,
        string lpClassName,
        string lpWindowName,
        int dwStyle,
        int x, int y, int nWidth, int nHeight,
        IntPtr hWndParent,
        IntPtr hMenu,
        IntPtr hInstance,
        IntPtr lpParam);

    [DllImport("user32.dll", SetLastError = true)]
    private static extern bool DestroyWindow(IntPtr hwnd);

    protected override HandleRef BuildWindowCore(HandleRef hwndParent)
    {
        _containerHwnd = CreateWindowEx(
            0,
            "static",
            string.Empty,
            WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN,
            0, 0,
            _lastPixelWidth,
            _lastPixelHeight,
            hwndParent.Handle,
            IntPtr.Zero,
            IntPtr.Zero,
            IntPtr.Zero);

        return new HandleRef(this, _containerHwnd);
    }

    protected override void DestroyWindowCore(HandleRef hwnd)
    {
        DetachVideoWindow();
        if (_containerHwnd != IntPtr.Zero)
        {
            DestroyWindow(_containerHwnd);
            _containerHwnd = IntPtr.Zero;
        }
    }

    protected override void OnWindowPositionChanged(Rect rcBoundingBox)
    {
        base.OnWindowPositionChanged(rcBoundingBox);

        var source = PresentationSource.FromVisual(this);
        double dpiX = source?.CompositionTarget?.TransformToDevice.M11 ?? 1.0;
        double dpiY = source?.CompositionTarget?.TransformToDevice.M22 ?? 1.0;

        _lastPixelWidth = Math.Max(1, (int)Math.Round(rcBoundingBox.Width * dpiX));
        _lastPixelHeight = Math.Max(1, (int)Math.Round(rcBoundingBox.Height * dpiY));

        if (HasEmbeddedVideo)
        {
            NativeWindowHelper.ResizeEmbeddedWindow(_embeddedVideoHwnd, _lastPixelWidth, _lastPixelHeight);
        }
    }

    public void AttachVideoWindow(IntPtr videoHwnd)
    {
        if (_containerHwnd == IntPtr.Zero || videoHwnd == IntPtr.Zero)
            return;

        _embeddedVideoHwnd = videoHwnd;
        NativeWindowHelper.EmbedWindow(_embeddedVideoHwnd, _containerHwnd, _lastPixelWidth, _lastPixelHeight);
    }

    public void DetachVideoWindow()
    {
        var oldHwnd = _embeddedVideoHwnd;
        var containerHwnd = _containerHwnd;
        _embeddedVideoHwnd = IntPtr.Zero;

        if (oldHwnd != IntPtr.Zero)
        {
            NativeWindowHelper.DetachWindowAsync(oldHwnd, containerHwnd);
        }
    }
}
