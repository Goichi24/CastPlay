using System.Runtime.InteropServices;
using System.Text;

namespace AirPlayReceiver.Services;

public static class NativeWindowHelper
{
    private delegate bool EnumWindowsProc(IntPtr hWnd, IntPtr lParam);

    private const int GWL_STYLE = -16;
    private const int GWL_EXSTYLE = -20;

    private const uint WS_CHILD = 0x40000000;
    private const uint WS_VISIBLE = 0x10000000;
    private const uint WS_POPUP = 0x80000000;
    private const uint WS_CAPTION = 0x00C00000;
    private const uint WS_THICKFRAME = 0x00040000;
    private const uint WS_MINIMIZEBOX = 0x00020000;
    private const uint WS_MAXIMIZEBOX = 0x00010000;
    private const uint WS_SYSMENU = 0x00080000;
    private const uint WS_BORDER = 0x00800000;
    private const uint WS_DLGFRAME = 0x00400000;

    private const uint WS_EX_DLGMODALFRAME = 0x00000001;
    private const uint WS_EX_WINDOWEDGE = 0x00000100;
    private const uint WS_EX_CLIENTEDGE = 0x00000200;
    private const uint WS_EX_STATICEDGE = 0x00020000;

    private const uint SWP_NOZORDER = 0x0004;
    private const uint SWP_NOACTIVATE = 0x0010;
    private const uint SWP_FRAMECHANGED = 0x0020;
    private const uint SWP_SHOWWINDOW = 0x0040;
    private const uint SWP_ASYNCWINDOWPOS = 0x4000;

    private const int SW_HIDE = 0;
    private const int SW_SHOW = 5;
    private const uint MONITOR_DEFAULTTONEAREST = 0x00000002;

    [StructLayout(LayoutKind.Sequential)]
    public struct POINT
    {
        public int X;
        public int Y;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct RECT
    {
        public int Left;
        public int Top;
        public int Right;
        public int Bottom;
        public int Width => Right - Left;
        public int Height => Bottom - Top;
    }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Auto)]
    private struct MONITORINFO
    {
        public int cbSize;
        public RECT rcMonitor;
        public RECT rcWork;
        public uint dwFlags;
    }

    [DllImport("user32.dll")]
    private static extern bool EnumWindows(EnumWindowsProc lpEnumFunc, IntPtr lParam);

    [DllImport("user32.dll")]
    private static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint lpdwProcessId);

    [DllImport("user32.dll")]
    public static extern bool IsWindow(IntPtr hWnd);

    [DllImport("user32.dll")]
    private static extern bool IsWindowVisible(IntPtr hWnd);

    [DllImport("user32.dll")]
    private static extern IntPtr GetParent(IntPtr hWnd);

    [DllImport("user32.dll", SetLastError = true)]
    public static extern IntPtr SetParent(IntPtr hWndChild, IntPtr hWndNewParent);

    [DllImport("user32.dll", SetLastError = true)]
    private static extern IntPtr GetWindowLongPtr(IntPtr hWnd, int nIndex);

    [DllImport("user32.dll", SetLastError = true)]
    private static extern IntPtr SetWindowLongPtr(IntPtr hWnd, int nIndex, IntPtr dwNewLong);

    [DllImport("user32.dll", SetLastError = true)]
    public static extern bool SetWindowPos(
        IntPtr hWnd, IntPtr hWndInsertAfter,
        int x, int y, int cx, int cy, uint uFlags);

    [DllImport("user32.dll", SetLastError = true)]
    public static extern bool MoveWindow(IntPtr hWnd, int x, int y, int nWidth, int nHeight, bool bRepaint);

    [DllImport("user32.dll")]
    private static extern bool ShowWindowAsync(IntPtr hWnd, int nCmdShow);

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern int GetClassName(IntPtr hWnd, StringBuilder lpClassName, int nMaxCount);

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern int GetWindowText(IntPtr hWnd, StringBuilder lpString, int nMaxCount);

    [DllImport("user32.dll")]
    private static extern bool GetWindowRect(IntPtr hWnd, out RECT lpRect);

    [DllImport("user32.dll")]
    private static extern bool GetCursorPos(out POINT lpPoint);

    [DllImport("user32.dll")]
    private static extern IntPtr MonitorFromPoint(POINT pt, uint dwFlags);

    [DllImport("user32.dll")]
    private static extern IntPtr MonitorFromWindow(IntPtr hwnd, uint dwFlags);

    [DllImport("user32.dll", CharSet = CharSet.Auto)]
    private static extern bool GetMonitorInfo(IntPtr hMonitor, ref MONITORINFO lpmi);

    /// <summary>
    /// Finds a top-level GStreamer / Direct3D video window owned by the given uxplay process ID.
    /// </summary>
    public static IntPtr FindVideoWindowForProcess(int processId)
    {
        IntPtr found = IntPtr.Zero;

        EnumWindows((hWnd, _) =>
        {
            GetWindowThreadProcessId(hWnd, out uint pid);
            if (pid != (uint)processId)
                return true;

            if (!IsWindowVisible(hWnd))
                return true;

            var className = new StringBuilder(128);
            GetClassName(hWnd, className, className.Capacity);
            var cls = className.ToString();

            // Skip invisible helper or console windows
            if (cls.Equals("ConsoleWindowClass", StringComparison.OrdinalIgnoreCase) ||
                cls.Equals("IME", StringComparison.OrdinalIgnoreCase) ||
                cls.Equals("MSCTFIME UI", StringComparison.OrdinalIgnoreCase))
                return true;

            if (GetWindowRect(hWnd, out var rect) && rect.Width > 80 && rect.Height > 80)
            {
                found = hWnd;
                return false;
            }

            return true;
        }, IntPtr.Zero);

        return found;
    }

    /// <summary>
    /// Strips window chrome and reparents the video HWND into the specified host HWND.
    /// </summary>
    public static void EmbedWindow(IntPtr childHwnd, IntPtr parentHwnd, int width, int height)
    {
        if (childHwnd == IntPtr.Zero || parentHwnd == IntPtr.Zero || !IsWindow(childHwnd))
            return;

        long style = GetWindowLongPtr(childHwnd, GWL_STYLE).ToInt64();
        style &= ~(WS_POPUP | WS_CAPTION | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_SYSMENU | WS_BORDER | WS_DLGFRAME);
        style |= WS_CHILD | WS_VISIBLE;
        SetWindowLongPtr(childHwnd, GWL_STYLE, new IntPtr(style));

        long exStyle = GetWindowLongPtr(childHwnd, GWL_EXSTYLE).ToInt64();
        exStyle &= ~(WS_EX_DLGMODALFRAME | WS_EX_WINDOWEDGE | WS_EX_CLIENTEDGE | WS_EX_STATICEDGE);
        SetWindowLongPtr(childHwnd, GWL_EXSTYLE, new IntPtr(exStyle));

        SetParent(childHwnd, parentHwnd);
        ShowWindowAsync(childHwnd, SW_SHOW);
        SetWindowPos(childHwnd, IntPtr.Zero, 0, 0, Math.Max(1, width), Math.Max(1, height),
            SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_SHOWWINDOW | SWP_ASYNCWINDOWPOS);
    }

    public static void ResizeEmbeddedWindow(IntPtr childHwnd, int width, int height)
    {
        if (childHwnd == IntPtr.Zero || !IsWindow(childHwnd))
            return;

        SetWindowPos(childHwnd, IntPtr.Zero, 0, 0, Math.Max(1, width), Math.Max(1, height),
            SWP_ASYNCWINDOWPOS | SWP_NOZORDER | SWP_NOACTIVATE);
    }

    /// <summary>
    /// Safely detaches a reparented external HWND without blocking the WPF UI thread.
    /// </summary>
    public static void DetachWindowAsync(IntPtr childHwnd, IntPtr expectedParentHwnd)
    {
        if (childHwnd == IntPtr.Zero || !IsWindow(childHwnd))
            return;

        ShowWindowAsync(childHwnd, SW_HIDE);

        _ = Task.Run(() =>
        {
            try
            {
                if (!IsWindow(childHwnd))
                    return;

                if (expectedParentHwnd == IntPtr.Zero || GetParent(childHwnd) == expectedParentHwnd)
                {
                    SetParent(childHwnd, IntPtr.Zero);
                }
            }
            catch
            {
                // Ignore cross-process teardown errors if uxplay.exe already exited
            }
        });
    }

    public static RECT GetCurrentMonitorBounds(IntPtr windowHwnd)
    {
        var monitor = MonitorFromWindow(windowHwnd, MONITOR_DEFAULTTONEAREST);
        var info = new MONITORINFO { cbSize = Marshal.SizeOf<MONITORINFO>() };
        if (GetMonitorInfo(monitor, ref info))
        {
            return info.rcMonitor;
        }
        return new RECT { Left = 0, Top = 0, Right = 1920, Bottom = 1080 };
    }

    public static (POINT Cursor, RECT WorkArea, RECT MonitorBounds) GetMonitorWorkAreaAtCursor()
    {
        GetCursorPos(out var pt);
        var monitor = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        var info = new MONITORINFO { cbSize = Marshal.SizeOf<MONITORINFO>() };
        if (GetMonitorInfo(monitor, ref info))
        {
            return (pt, info.rcWork, info.rcMonitor);
        }

        var fallback = new RECT { Left = 0, Top = 0, Right = 1920, Bottom = 1080 };
        return (pt, fallback, fallback);
    }
}
