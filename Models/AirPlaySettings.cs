namespace AirPlayReceiver.Models;

public enum StreamMode
{
    VideoAndAudio,
    AudioOnly
}

public enum DisplayMode
{
    Windowed,
    FullScreen
}

public enum AppThemeMode
{
    System,
    Dark,
    Light
}

public enum ReceiverState
{
    Stopped,
    Starting,
    WaitingForDevice,
    ConnectedVideo,
    ConnectedAudio,
    Error
}

public class AirPlaySettings
{
    public string DeviceName { get; set; } = $"{Environment.MachineName} TV";
    public StreamMode StreamMode { get; set; } = StreamMode.VideoAndAudio;
    public DisplayMode DisplayMode { get; set; } = DisplayMode.Windowed;
    public string Resolution { get; set; } = "1920x1080";
    public int Fps { get; set; } = 60;
    public bool EnableHevc { get; set; } = false;
    public bool SmoothBufferMode { get; set; } = true;
    public bool AlwaysOnTop { get; set; } = false;
    public bool UseFixedPorts { get; set; } = true;
    public bool AutoStartReceiver { get; set; } = false;
    public AppThemeMode Theme { get; set; } = AppThemeMode.System;
    public string CustomEnginePath { get; set; } = string.Empty;

    // v1.4.0 features
    public bool PreventScreenSleep { get; set; } = true;
    public bool EnablePinProtection { get; set; } = false;
    public string AccessPin { get; set; } = "1234";
    public bool RememberTrustedDevices { get; set; } = true;
    public int VideoRotation { get; set; } = 0;
    public bool EnableMp4Recording { get; set; } = false;

    /// <summary>
    /// Validates whether a PIN string is a valid 4-digit code in the range 0001-9999 (0000 is disallowed).
    /// </summary>
    public static bool IsValidPin(string? pin)
    {
        if (string.IsNullOrWhiteSpace(pin))
            return false;

        var trimmed = pin.Trim();
        if (trimmed.Length != 4)
            return false;

        foreach (var ch in trimmed)
        {
            if (ch < '0' || ch > '9')
                return false;
        }

        return int.TryParse(trimmed, out int num) && num >= 1 && num <= 9999;
    }

    /// <summary>
    /// Returns a guaranteed valid 4-digit PIN in 0001-9999, falling back to "1234" if invalid or "0000".
    /// </summary>
    public static string NormalizePin(string? pin)
    {
        return IsValidPin(pin) ? pin!.Trim() : "1234";
    }

    public static int NormalizeRotation(int degrees)
    {
        return degrees switch
        {
            90 => 90,
            180 => 180,
            270 => 270,
            _ => 0
        };
    }
}
