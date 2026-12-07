using System.IO;
using System.Runtime.InteropServices;

namespace AirPlayReceiver.Services;

/// <summary>
/// Uses Windows Core Audio API (IAudioSessionManager2 / IAudioSessionControl2)
/// to brand uxplay.exe's audio session in Windows 11 Volume Mixer / Sound Output
/// with the display name "AirPlay Receiver" and the app's blue icon (Assets\app.ico).
/// </summary>
public static class AudioSessionBrandingService
{
    private const int eRender = 0;
    private const uint DEVICE_STATE_ACTIVE = 0x00000001;
    private const uint CLSCTX_ALL = 23;

    private static readonly Guid CLSID_MMDeviceEnumerator = new("BCDE0395-E52F-467C-8E3D-C4579291692E");
    private static readonly Guid IID_IAudioSessionManager2 = new("77AA99A0-1BD6-484F-8BC7-2C654C9A9B6F");

    /// <summary>
    /// Resolves the best available icon path for Volume Mixer (Assets\app.ico, or executable fallback).
    /// </summary>
    public static string GetAppIconPath()
    {
        var icoPath = Path.Combine(AppContext.BaseDirectory, "Assets", "app.ico");
        if (File.Exists(icoPath))
            return icoPath;

        return Environment.ProcessPath ?? string.Empty;
    }

    /// <summary>
    /// Finds any active render audio sessions owned by <paramref name="processId"/>
    /// and updates their DisplayName and IconPath if not already branded.
    /// </summary>
    public static bool ApplyBrandingForProcess(int processId, string displayName = "AirPlay Receiver", string? iconPath = null)
    {
        if (processId <= 0)
            return false;

        iconPath ??= GetAppIconPath();
        bool brandedAny = false;

        IMMDeviceEnumerator? enumerator = null;
        IMMDeviceCollection? collection = null;

        try
        {
            var enumeratorType = Type.GetTypeFromCLSID(CLSID_MMDeviceEnumerator);
            if (enumeratorType == null)
                return false;

            enumerator = Activator.CreateInstance(enumeratorType) as IMMDeviceEnumerator;
            if (enumerator == null)
                return false;

            if (enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE, out collection) != 0 || collection == null)
                return false;

            if (collection.GetCount(out uint deviceCount) != 0)
                return false;

            for (uint d = 0; d < deviceCount; d++)
            {
                IMMDevice? device = null;
                IAudioSessionManager2? sessionManager = null;
                IAudioSessionEnumerator? sessionEnum = null;

                try
                {
                    if (collection.Item(d, out device) != 0 || device == null)
                        continue;

                    var iid = IID_IAudioSessionManager2;
                    if (device.Activate(ref iid, CLSCTX_ALL, IntPtr.Zero, out object mgrObj) != 0)
                        continue;

                    sessionManager = mgrObj as IAudioSessionManager2;
                    if (sessionManager == null)
                        continue;

                    if (sessionManager.GetSessionEnumerator(out sessionEnum) != 0 || sessionEnum == null)
                        continue;

                    if (sessionEnum.GetCount(out int sessionCount) != 0)
                        continue;

                    for (int i = 0; i < sessionCount; i++)
                    {
                        IAudioSessionControl? ctl = null;
                        try
                        {
                            if (sessionEnum.GetSession(i, out ctl) != 0 || ctl == null)
                                continue;

                            if (ctl is not IAudioSessionControl2 ctl2)
                                continue;

                            if (ctl2.GetProcessId(out uint sessionPid) != 0)
                                continue;

                            if (sessionPid != (uint)processId)
                                continue;

                            var eventContext = Guid.Empty;

                            ctl2.GetDisplayName(out string currentName);
                            if (!string.Equals(currentName, displayName, StringComparison.Ordinal))
                            {
                                ctl2.SetDisplayName(displayName, ref eventContext);
                            }

                            if (!string.IsNullOrEmpty(iconPath))
                            {
                                ctl2.GetIconPath(out string currentIcon);
                                if (!string.Equals(currentIcon, iconPath, StringComparison.OrdinalIgnoreCase))
                                {
                                    ctl2.SetIconPath(iconPath, ref eventContext);
                                }
                            }

                            brandedAny = true;
                        }
                        catch
                        {
                            // Ignore transient COM errors for individual sessions
                        }
                        finally
                        {
                            if (ctl != null)
                                Marshal.ReleaseComObject(ctl);
                        }
                    }
                }
                catch
                {
                    // Ignore inaccessible endpoints
                }
                finally
                {
                    if (sessionEnum != null) Marshal.ReleaseComObject(sessionEnum);
                    if (sessionManager != null) Marshal.ReleaseComObject(sessionManager);
                    if (device != null) Marshal.ReleaseComObject(device);
                }
            }
        }
        catch
        {
            // Ignore COM initialization errors
        }
        finally
        {
            if (collection != null) Marshal.ReleaseComObject(collection);
            if (enumerator != null) Marshal.ReleaseComObject(enumerator);
        }

        return brandedAny;
    }

    #region Core Audio COM Interfaces

    [ComImport]
    [Guid("A95664D2-9614-4F35-A746-DE8DB63617E6")]
    [InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IMMDeviceEnumerator
    {
        [PreserveSig]
        int EnumAudioEndpoints(int dataFlow, uint dwStateMask, out IMMDeviceCollection ppDevices);

        [PreserveSig]
        int GetDefaultAudioEndpoint(int dataFlow, int role, out IMMDevice ppEndpoint);
    }

    [ComImport]
    [Guid("0BD7A1BE-7A1A-44DB-8397-CC5392387B5E")]
    [InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IMMDeviceCollection
    {
        [PreserveSig]
        int GetCount(out uint pcDevices);

        [PreserveSig]
        int Item(uint nDevice, out IMMDevice ppDevice);
    }

    [ComImport]
    [Guid("D666063F-1587-4E43-81F1-B948E807363F")]
    [InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IMMDevice
    {
        [PreserveSig]
        int Activate(ref Guid iid, uint dwClsCtx, IntPtr pActivationParams, [MarshalAs(UnmanagedType.IUnknown)] out object ppInterface);
    }

    [ComImport]
    [Guid("77AA99A0-1BD6-484F-8BC7-2C654C9A9B6F")]
    [InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IAudioSessionManager2
    {
        // IAudioSessionManager methods (vtable slots 3-4)
        [PreserveSig]
        int GetAudioSessionControl(IntPtr AudioSessionGuid, uint StreamFlags, out IntPtr SessionControl);

        [PreserveSig]
        int GetSimpleAudioVolume(IntPtr AudioSessionGuid, uint StreamFlags, out IntPtr AudioVolume);

        // IAudioSessionManager2 methods (vtable slot 5)
        [PreserveSig]
        int GetSessionEnumerator(out IAudioSessionEnumerator SessionEnum);
    }

    [ComImport]
    [Guid("E2F5BB11-0570-40CA-ACDD-3AA01277DEE8")]
    [InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IAudioSessionEnumerator
    {
        [PreserveSig]
        int GetCount(out int SessionCount);

        [PreserveSig]
        int GetSession(int SessionCount, out IAudioSessionControl Session);
    }

    [ComImport]
    [Guid("F4B1A599-7266-4319-A8CA-E70ACB11E8CD")]
    [InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IAudioSessionControl
    {
        [PreserveSig]
        int GetState(out int pRetVal);

        [PreserveSig]
        int GetDisplayName([MarshalAs(UnmanagedType.LPWStr)] out string pRetVal);

        [PreserveSig]
        int SetDisplayName([MarshalAs(UnmanagedType.LPWStr)] string Value, ref Guid EventContext);

        [PreserveSig]
        int GetIconPath([MarshalAs(UnmanagedType.LPWStr)] out string pRetVal);

        [PreserveSig]
        int SetIconPath([MarshalAs(UnmanagedType.LPWStr)] string Value, ref Guid EventContext);

        [PreserveSig]
        int GetGroupingParam(out Guid pRetVal);

        [PreserveSig]
        int SetGroupingParam(ref Guid Override, ref Guid EventContext);

        [PreserveSig]
        int RegisterAudioSessionNotification(IntPtr NewNotifications);

        [PreserveSig]
        int UnregisterAudioSessionNotification(IntPtr NewNotifications);
    }

    [ComImport]
    [Guid("BFB7FF88-7239-4FC9-8FA2-07C950BE9C6D")]
    [InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IAudioSessionControl2
    {
        // IAudioSessionControl methods
        [PreserveSig]
        int GetState(out int pRetVal);

        [PreserveSig]
        int GetDisplayName([MarshalAs(UnmanagedType.LPWStr)] out string pRetVal);

        [PreserveSig]
        int SetDisplayName([MarshalAs(UnmanagedType.LPWStr)] string Value, ref Guid EventContext);

        [PreserveSig]
        int GetIconPath([MarshalAs(UnmanagedType.LPWStr)] out string pRetVal);

        [PreserveSig]
        int SetIconPath([MarshalAs(UnmanagedType.LPWStr)] string Value, ref Guid EventContext);

        [PreserveSig]
        int GetGroupingParam(out Guid pRetVal);

        [PreserveSig]
        int SetGroupingParam(ref Guid Override, ref Guid EventContext);

        [PreserveSig]
        int RegisterAudioSessionNotification(IntPtr NewNotifications);

        [PreserveSig]
        int UnregisterAudioSessionNotification(IntPtr NewNotifications);

        // IAudioSessionControl2 methods
        [PreserveSig]
        int GetSessionIdentifier([MarshalAs(UnmanagedType.LPWStr)] out string pRetVal);

        [PreserveSig]
        int GetSessionInstanceIdentifier([MarshalAs(UnmanagedType.LPWStr)] out string pRetVal);

        [PreserveSig]
        int GetProcessId(out uint pRetVal);

        [PreserveSig]
        int IsSystemSoundsSession();

        [PreserveSig]
        int SetDuckingPreference([MarshalAs(UnmanagedType.Bool)] bool optOut);
    }

    #endregion
}
