using System.Runtime.InteropServices;

namespace AirPlayReceiver.Services;

/// <summary>
/// Prevents Windows from turning off the display or entering sleep while active video mirroring is running.
/// Uses Win32 SetThreadExecutionState instead of UxPlay's -scrsv (which is unsupported on Windows).
/// </summary>
public static class PowerSleepService
{
    [Flags]
    private enum EXECUTION_STATE : uint
    {
        ES_SYSTEM_REQUIRED = 0x00000001,
        ES_DISPLAY_REQUIRED = 0x00000002,
        ES_CONTINUOUS = 0x80000000
    }

    [DllImport("kernel32.dll", CharSet = CharSet.Auto, SetLastError = true)]
    private static extern EXECUTION_STATE SetThreadExecutionState(EXECUTION_STATE esFlags);

    private static readonly object _lock = new();
    private static bool _isPreventingSleep;

    public static void SetPreventSleep(bool prevent)
    {
        lock (_lock)
        {
            if (prevent == _isPreventingSleep)
                return;

            try
            {
                if (prevent)
                {
                    SetThreadExecutionState(
                        EXECUTION_STATE.ES_CONTINUOUS |
                        EXECUTION_STATE.ES_SYSTEM_REQUIRED |
                        EXECUTION_STATE.ES_DISPLAY_REQUIRED);
                }
                else
                {
                    SetThreadExecutionState(EXECUTION_STATE.ES_CONTINUOUS);
                }

                _isPreventingSleep = prevent;
            }
            catch
            {
                // Ignore Win32 call errors on unsupported environments
            }
        }
    }

    public static void RestoreDefault()
    {
        lock (_lock)
        {
            try
            {
                SetThreadExecutionState(EXECUTION_STATE.ES_CONTINUOUS);
            }
            catch
            {
                // Ignore
            }
            finally
            {
                _isPreventingSleep = false;
            }
        }
    }
}
