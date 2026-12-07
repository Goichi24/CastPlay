using System.Runtime.InteropServices;
using System.Windows.Interop;

namespace AirPlayReceiver.Services;

/// <summary>
/// Lightweight native Win32 System Tray (Notification Area) icon using Shell_NotifyIcon.
/// Avoids WinForms dependency while supporting high-DPI icons, tooltips, and click events.
/// </summary>
public sealed class TrayIconService : IDisposable
{
    private const int WM_APP = 0x8000;
    private const int WM_TRAYICON = WM_APP + 42;
    private const int WM_LBUTTONUP = 0x0202;
    private const int WM_RBUTTONUP = 0x0205;
    private const int WM_LBUTTONDBLCLK = 0x0203;

    private const uint NIM_ADD = 0x00000000;
    private const uint NIM_MODIFY = 0x00000001;
    private const uint NIM_DELETE = 0x00000002;

    private const uint NIF_MESSAGE = 0x00000001;
    private const uint NIF_ICON = 0x00000002;
    private const uint NIF_TIP = 0x00000004;

    private const uint IMAGE_ICON = 1;
    private const uint LR_LOADFROMFILE = 0x00000010;
    private const uint LR_DEFAULTSIZE = 0x00000040;

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    private struct NOTIFYICONDATA
    {
        public uint cbSize;
        public IntPtr hWnd;
        public uint uID;
        public uint uFlags;
        public uint uCallbackMessage;
        public IntPtr hIcon;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)]
        public string szTip;
    }

    [DllImport("shell32.dll", CharSet = CharSet.Unicode)]
    private static extern bool Shell_NotifyIcon(uint dwMessage, ref NOTIFYICONDATA lpData);

    [DllImport("shell32.dll", CharSet = CharSet.Unicode)]
    private static extern IntPtr ExtractAssociatedIcon(IntPtr hInst, string lpIconPath, out ushort lpiIcon);

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern IntPtr LoadImage(IntPtr hInst, string lpszName, uint uType, int cxDesired, int cyDesired, uint fuLoad);

    [DllImport("user32.dll")]
    private static extern bool DestroyIcon(IntPtr hIcon);

    private HwndSource? _messageWindow;
    private IntPtr _iconHandle = IntPtr.Zero;
    private bool _added;
    private bool _disposed;

    public event Action? TrayClicked;
    public event Action? TrayDoubleClicked;

    public void Initialize(string tooltip)
    {
        if (_added) return;

        var parameters = new HwndSourceParameters("AirPlayReceiverTrayHost")
        {
            Width = 0,
            Height = 0,
            WindowStyle = 0
        };
        _messageWindow = new HwndSource(parameters);
        _messageWindow.AddHook(WndProc);

        _iconHandle = LoadAppIconHandle();

        var data = new NOTIFYICONDATA
        {
            cbSize = (uint)Marshal.SizeOf<NOTIFYICONDATA>(),
            hWnd = _messageWindow.Handle,
            uID = 1,
            uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage = WM_TRAYICON,
            hIcon = _iconHandle,
            szTip = TruncateTooltip(tooltip)
        };

        _added = Shell_NotifyIcon(NIM_ADD, ref data);
    }

    public void UpdateTooltip(string tooltip)
    {
        if (!_added || _messageWindow == null) return;

        var data = new NOTIFYICONDATA
        {
            cbSize = (uint)Marshal.SizeOf<NOTIFYICONDATA>(),
            hWnd = _messageWindow.Handle,
            uID = 1,
            uFlags = NIF_TIP,
            szTip = TruncateTooltip(tooltip)
        };
        Shell_NotifyIcon(NIM_MODIFY, ref data);
    }

    private IntPtr WndProc(IntPtr hwnd, int msg, IntPtr wParam, IntPtr lParam, ref bool handled)
    {
        if (msg == WM_TRAYICON)
        {
            int mouseMsg = lParam.ToInt32() & 0xFFFF;
            if (mouseMsg is WM_LBUTTONUP or WM_RBUTTONUP)
            {
                TrayClicked?.Invoke();
                handled = true;
            }
            else if (mouseMsg == WM_LBUTTONDBLCLK)
            {
                TrayDoubleClicked?.Invoke();
                handled = true;
            }
        }
        return IntPtr.Zero;
    }

    private static IntPtr LoadAppIconHandle()
    {
        var icoFile = System.IO.Path.Combine(AppContext.BaseDirectory, "Assets", "app.ico");
        if (System.IO.File.Exists(icoFile))
        {
            var h = LoadImage(IntPtr.Zero, icoFile, IMAGE_ICON, 32, 32, LR_LOADFROMFILE);
            if (h != IntPtr.Zero) return h;
        }

        var exePath = Environment.ProcessPath;
        if (!string.IsNullOrWhiteSpace(exePath) && System.IO.File.Exists(exePath))
        {
            var h = ExtractAssociatedIcon(IntPtr.Zero, exePath, out _);
            if (h != IntPtr.Zero) return h;
        }

        return IntPtr.Zero;
    }

    private static string TruncateTooltip(string tip)
    {
        if (string.IsNullOrEmpty(tip)) return "AirPlay Receiver";
        return tip.Length > 120 ? tip[..120] : tip;
    }

    public void Dispose()
    {
        if (_disposed) return;
        _disposed = true;

        if (_added && _messageWindow != null)
        {
            var data = new NOTIFYICONDATA
            {
                cbSize = (uint)Marshal.SizeOf<NOTIFYICONDATA>(),
                hWnd = _messageWindow.Handle,
                uID = 1
            };
            Shell_NotifyIcon(NIM_DELETE, ref data);
            _added = false;
        }

        if (_iconHandle != IntPtr.Zero)
        {
            DestroyIcon(_iconHandle);
            _iconHandle = IntPtr.Zero;
        }

        _messageWindow?.RemoveHook(WndProc);
        _messageWindow?.Dispose();
        _messageWindow = null;
    }
}
