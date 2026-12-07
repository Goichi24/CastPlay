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
}
