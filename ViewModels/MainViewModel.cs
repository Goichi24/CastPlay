using System.Collections.Concurrent;
using System.Collections.ObjectModel;
using System.Diagnostics;
using System.IO;
using System.Windows;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Threading;
using AirPlayReceiver.Models;
using AirPlayReceiver.Services;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Microsoft.Win32;
using Wpf.Ui.Appearance;

namespace AirPlayReceiver.ViewModels;

public class MainViewModel : ObservableObject, IDisposable
{
    private readonly SettingsService _settingsService;
    private readonly SystemCheckService _systemCheckService;
    private readonly EngineInstallerService _engineInstallerService;
    private readonly UxPlayService _uxPlayService;
    private readonly AirPlaySettings _settings;
    private string _physicalMacAddress = string.Empty;
    private string _localIpAddress = string.Empty;
    private CancellationTokenSource? _downloadCts;
    private CancellationTokenSource? _settingsRestartCts;
    private readonly object _restartCtsLock = new();
    private readonly SemaphoreSlim _receiverOpLock = new(1, 1);
    private readonly ConcurrentQueue<string> _pendingLogs = new();
    private int _logFlushScheduled;
    private bool _isInitialized;
    private bool _isDisposed;

    public event Action<DisplayMode>? DisplayModeChangeRequested;
    public event Action<bool>? AlwaysOnTopChangeRequested;
    public event Action<int>? VideoRotationChangeRequested;
    public event Action? OpenDisplayWindowRequested;
    public event Action? CloseDisplayWindowRequested;

    public UxPlayService Engine => _uxPlayService;

    private int _selectedNavIndex;
    public int SelectedNavIndex
    {
        get => _selectedNavIndex;
        set => SetProperty(ref _selectedNavIndex, value);
    }

    private ReceiverState _receiverState = ReceiverState.Stopped;
    public ReceiverState ReceiverState
    {
        get => _receiverState;
        set => SetProperty(ref _receiverState, value);
    }

    private string _statusTitle = "ยังไม่เปิดรับสัญญาณ";
    public string StatusTitle
    {
        get => _statusTitle;
        set => SetProperty(ref _statusTitle, value);
    }

    private string _statusSubtitle = "กดปุ่ม \"เริ่มรับสัญญาณ AirPlay\" เพื่อให้ iPhone / iPad มองเห็นคอมพิวเตอร์เครื่องนี้";
    public string StatusSubtitle
    {
        get => _statusSubtitle;
        set => SetProperty(ref _statusSubtitle, value);
    }

    private string _connectedDeviceName = string.Empty;
    public string ConnectedDeviceName
    {
        get => _connectedDeviceName;
        set => SetProperty(ref _connectedDeviceName, value);
    }

    private bool _isReceiverRunning;
    public bool IsReceiverRunning
    {
        get => _isReceiverRunning;
        set => SetProperty(ref _isReceiverRunning, value);
    }

    private bool _isConnected;
    public bool IsConnected
    {
        get => _isConnected;
        set => SetProperty(ref _isConnected, value);
    }

    private bool _isVideoConnected;
    public bool IsVideoConnected
    {
        get => _isVideoConnected;
        set => SetProperty(ref _isVideoConnected, value);
    }

    private bool _isAudioConnected;
    public bool IsAudioConnected
    {
        get => _isAudioConnected;
        set => SetProperty(ref _isAudioConnected, value);
    }

    private string _deviceName = string.Empty;
    public string DeviceName
    {
        get => _deviceName;
        set
        {
            if (SetProperty(ref _deviceName, value))
            {
                SaveSettings();
                ScheduleSettingsRestart(delayMs: 900);
            }
        }
    }

    private bool _isVideoAndAudioMode = true;
    public bool IsVideoAndAudioMode
    {
        get => _isVideoAndAudioMode;
        set => SetProperty(ref _isVideoAndAudioMode, value);
    }

    private bool _isAudioOnlyMode;
    public bool IsAudioOnlyMode
    {
        get => _isAudioOnlyMode;
        set => SetProperty(ref _isAudioOnlyMode, value);
    }

    private bool _isWindowedMode = true;
    public bool IsWindowedMode
    {
        get => _isWindowedMode;
        set => SetProperty(ref _isWindowedMode, value);
    }

    private bool _isFullScreenMode;
    public bool IsFullScreenMode
    {
        get => _isFullScreenMode;
        set => SetProperty(ref _isFullScreenMode, value);
    }

    private string _selectedResolution = "1920x1080";
    public string SelectedResolution
    {
        get => _selectedResolution;
        set
        {
            if (SetProperty(ref _selectedResolution, value))
            {
                SaveSettings();
                ScheduleSettingsRestart();
            }
        }
    }

    private int _selectedFps = 60;
    public int SelectedFps
    {
        get => _selectedFps;
        set
        {
            if (SetProperty(ref _selectedFps, value))
            {
                SaveSettings();
                ScheduleSettingsRestart();
            }
        }
    }

    private bool _enableHevc = false;
    public bool EnableHevc
    {
        get => _enableHevc;
        set
        {
            if (SetProperty(ref _enableHevc, value))
            {
                SaveSettings();
                ScheduleSettingsRestart();
            }
        }
    }

    private bool _smoothBufferMode = true;
    public bool SmoothBufferMode
    {
        get => _smoothBufferMode;
        set
        {
            if (SetProperty(ref _smoothBufferMode, value))
            {
                SaveSettings();
                ScheduleSettingsRestart();
            }
        }
    }

    private bool _alwaysOnTop;
    public bool AlwaysOnTop
    {
        get => _alwaysOnTop;
        set
        {
            if (SetProperty(ref _alwaysOnTop, value))
            {
                SaveSettings();
                AlwaysOnTopChangeRequested?.Invoke(value);
            }
        }
    }

    private bool _useFixedPorts = true;
    public bool UseFixedPorts
    {
        get => _useFixedPorts;
        set
        {
            if (SetProperty(ref _useFixedPorts, value))
            {
                SaveSettings();
                ScheduleSettingsRestart();
            }
        }
    }

    private bool _autoStartReceiver;
    public bool AutoStartReceiver
    {
        get => _autoStartReceiver;
        set { if (SetProperty(ref _autoStartReceiver, value)) SaveSettings(); }
    }

    private bool _runAtWindowsStartup;
    public bool RunAtWindowsStartup
    {
        get => _runAtWindowsStartup;
        set
        {
            if (SetProperty(ref _runAtWindowsStartup, value))
            {
                StartupService.SetStartupEnabled(value);
                if (value && !AutoStartReceiver)
                    AutoStartReceiver = true;
            }
        }
    }

    private int _selectedThemeIndex;
    public int SelectedThemeIndex
    {
        get => _selectedThemeIndex;
        set
        {
            if (SetProperty(ref _selectedThemeIndex, value))
            {
                SaveSettings();
                ApplyTheme();
            }
        }
    }

    // FEAT-01: Prevent Screen Sleep
    private bool _preventScreenSleep = true;
    public bool PreventScreenSleep
    {
        get => _preventScreenSleep;
        set
        {
            if (SetProperty(ref _preventScreenSleep, value))
            {
                SaveSettings();
                UpdateScreenSleepPrevention();
            }
        }
    }

    // FEAT-02: 4-Digit Access PIN Protection
    private bool _enablePinProtection;
    public bool EnablePinProtection
    {
        get => _enablePinProtection;
        set
        {
            if (SetProperty(ref _enablePinProtection, value))
            {
                SaveSettings();
                ScheduleSettingsRestart();
            }
        }
    }

    private string _accessPin = "1234";
    public string AccessPin
    {
        get => _accessPin;
        set
        {
            var digitsOnly = new string((value ?? string.Empty).Where(char.IsDigit).Take(4).ToArray());
            if (SetProperty(ref _accessPin, digitsOnly))
            {
                OnPropertyChanged(nameof(IsAccessPinValid));
                OnPropertyChanged(nameof(IsAccessPinInvalid));
                OnPropertyChanged(nameof(NormalizedAccessPin));

                if (AirPlaySettings.IsValidPin(digitsOnly))
                {
                    SaveSettings();
                    if (EnablePinProtection)
                        ScheduleSettingsRestart(delayMs: 900);
                }
            }
        }
    }

    public bool IsAccessPinValid => AirPlaySettings.IsValidPin(_accessPin);
    public bool IsAccessPinInvalid => !IsAccessPinValid;
    public string NormalizedAccessPin => AirPlaySettings.NormalizePin(_accessPin);

    private bool _rememberTrustedDevices = true;
    public bool RememberTrustedDevices
    {
        get => _rememberTrustedDevices;
        set
        {
            if (SetProperty(ref _rememberTrustedDevices, value))
            {
                SaveSettings();
                if (EnablePinProtection)
                    ScheduleSettingsRestart();
            }
        }
    }

    // FEAT-03: Now Playing Metadata (AirPlay Audio Mode)
    private string _nowPlayingTitle = string.Empty;
    public string NowPlayingTitle
    {
        get => _nowPlayingTitle;
        set => SetProperty(ref _nowPlayingTitle, value);
    }

    private string _nowPlayingArtist = string.Empty;
    public string NowPlayingArtist
    {
        get => _nowPlayingArtist;
        set => SetProperty(ref _nowPlayingArtist, value);
    }

    private string _nowPlayingAlbum = string.Empty;
    public string NowPlayingAlbum
    {
        get => _nowPlayingAlbum;
        set
        {
            if (SetProperty(ref _nowPlayingAlbum, value))
                OnPropertyChanged(nameof(HasNowPlayingAlbum));
        }
    }

    public bool HasNowPlayingAlbum => !string.IsNullOrWhiteSpace(_nowPlayingAlbum);

    private ImageSource? _nowPlayingCoverArt;
    public ImageSource? NowPlayingCoverArt
    {
        get => _nowPlayingCoverArt;
        set
        {
            if (SetProperty(ref _nowPlayingCoverArt, value))
                OnPropertyChanged(nameof(HasNowPlayingCoverArt));
        }
    }

    public bool HasNowPlayingCoverArt => _nowPlayingCoverArt != null;

    private bool _hasNowPlaying;
    public bool HasNowPlaying
    {
        get => _hasNowPlaying;
        set => SetProperty(ref _hasNowPlaying, value);
    }

    // FEAT-04: GPU 90-degree Video Rotation
    private int _videoRotation;
    public int VideoRotation
    {
        get => _videoRotation;
        set
        {
            var normalized = AirPlaySettings.NormalizeRotation(value);
            if (SetProperty(ref _videoRotation, normalized))
            {
                OnPropertyChanged(nameof(SelectedRotationIndex));
                SaveSettings();
                VideoRotationChangeRequested?.Invoke(normalized);
                ScheduleSettingsRestart();
            }
        }
    }

    public int SelectedRotationIndex
    {
        get => _videoRotation switch
        {
            90 => 1,
            180 => 2,
            270 => 3,
            _ => 0
        };
        set => VideoRotation = value switch
        {
            1 => 90,
            2 => 180,
            3 => 270,
            _ => 0
        };
    }

    // FEAT-05: Zero-CPU Native MP4 Recording
    private bool _enableMp4Recording;
    public bool EnableMp4Recording
    {
        get => _enableMp4Recording;
        set
        {
            if (SetProperty(ref _enableMp4Recording, value))
            {
                SaveSettings();
                ScheduleSettingsRestart();
            }
        }
    }

    private bool _isEngineReady;
    public bool IsEngineReady
    {
        get => _isEngineReady;
        set => SetProperty(ref _isEngineReady, value);
    }

    private string _enginePathDisplay = "ยังไม่พบ UxPlay Engine";
    public string EnginePathDisplay
    {
        get => _enginePathDisplay;
        set => SetProperty(ref _enginePathDisplay, value);
    }

    private bool _isBonjourReady;
    public bool IsBonjourReady
    {
        get => _isBonjourReady;
        set => SetProperty(ref _isBonjourReady, value);
    }

    private string _bonjourStatusText = "กำลังตรวจสอบ...";
    public string BonjourStatusText
    {
        get => _bonjourStatusText;
        set => SetProperty(ref _bonjourStatusText, value);
    }

    private string _networkInfoText = "-";
    public string NetworkInfoText
    {
        get => _networkInfoText;
        set => SetProperty(ref _networkInfoText, value);
    }

    private bool _isDownloadingEngine;
    public bool IsDownloadingEngine
    {
        get => _isDownloadingEngine;
        set => SetProperty(ref _isDownloadingEngine, value);
    }

    private double _downloadProgress;
    public double DownloadProgress
    {
        get => _downloadProgress;
        set => SetProperty(ref _downloadProgress, value);
    }

    private string _downloadStatusText = string.Empty;
    public string DownloadStatusText
    {
        get => _downloadStatusText;
        set => SetProperty(ref _downloadStatusText, value);
    }

    private string _infoBannerMessage = string.Empty;
    public string InfoBannerMessage
    {
        get => _infoBannerMessage;
        set => SetProperty(ref _infoBannerMessage, value);
    }

    private bool _isInfoBannerVisible;
    public bool IsInfoBannerVisible
    {
        get => _isInfoBannerVisible;
        set => SetProperty(ref _isInfoBannerVisible, value);
    }

    public ObservableCollection<string> Logs { get; } = new();

    public string[] AvailableResolutions { get; } =
    [
        "1920x1080",
        "2560x1440",
        "3840x2160",
        "1280x720"
    ];

    public int[] AvailableFpsOptions { get; } = [60, 30];

    public ICommand SelectVideoAndAudioModeCommand { get; }
    public ICommand SelectAudioOnlyModeCommand { get; }
    public ICommand SelectWindowedModeCommand { get; }
    public ICommand SelectFullScreenModeCommand { get; }
    public ICommand ToggleReceiverCommand { get; }
    public ICommand RestartReceiverCommand { get; }
    public ICommand OpenDisplayWindowCommand { get; }
    public ICommand RefreshDiagnosticsCommand { get; }
    public ICommand DownloadEngineCommand { get; }
    public ICommand BrowseEngineExeCommand { get; }
    public ICommand OpenBonjourInstallCommand { get; }
    public ICommand ConfigureFirewallCommand { get; }
    public ICommand ClearLogsCommand { get; }
    public ICommand CopyLogsCommand { get; }
    public ICommand DismissBannerCommand { get; }
    public ICommand OpenRecordingsFolderCommand { get; }

    public MainViewModel()
    {
        _settingsService = new SettingsService();
        _systemCheckService = new SystemCheckService(_settingsService);
        _engineInstallerService = new EngineInstallerService(_settingsService);
        _uxPlayService = new UxPlayService();

        SelectVideoAndAudioModeCommand = new RelayCommand(SelectVideoAndAudioMode);
        SelectAudioOnlyModeCommand = new RelayCommand(SelectAudioOnlyMode);
        SelectWindowedModeCommand = new RelayCommand(SelectWindowedMode);
        SelectFullScreenModeCommand = new RelayCommand(SelectFullScreenMode);
        ToggleReceiverCommand = new AsyncRelayCommand(ToggleReceiverAsync);
        RestartReceiverCommand = new AsyncRelayCommand(RestartReceiverAsync);
        OpenDisplayWindowCommand = new RelayCommand(OpenDisplayWindow);
        RefreshDiagnosticsCommand = new AsyncRelayCommand(RefreshDiagnosticsAsync);
        DownloadEngineCommand = new AsyncRelayCommand(DownloadEngineAsync);
        BrowseEngineExeCommand = new AsyncRelayCommand(BrowseEngineExeAsync);
        OpenBonjourInstallCommand = new RelayCommand(OpenBonjourInstall);
        ConfigureFirewallCommand = new AsyncRelayCommand(ConfigureFirewallAsync);
        ClearLogsCommand = new RelayCommand(ClearLogs);
        CopyLogsCommand = new RelayCommand(CopyLogs);
        DismissBannerCommand = new RelayCommand(() => IsInfoBannerVisible = false);
        OpenRecordingsFolderCommand = new RelayCommand(OpenRecordingsFolder);

        _settings = _settingsService.Load();
        LoadFromSettings();

        _uxPlayService.StateChanged += OnEngineStateChanged;
        _uxPlayService.LogReceived += OnEngineLogReceived;
        _uxPlayService.ConnectedDeviceChanged += OnConnectedDeviceChanged;
        _uxPlayService.NowPlayingChanged += OnNowPlayingChanged;

        _isInitialized = true;
    }

    private void LoadFromSettings()
    {
        _deviceName = _settings.DeviceName;
        _isVideoAndAudioMode = _settings.StreamMode == StreamMode.VideoAndAudio;
        _isAudioOnlyMode = _settings.StreamMode == StreamMode.AudioOnly;
        _isWindowedMode = _settings.DisplayMode == DisplayMode.Windowed;
        _isFullScreenMode = _settings.DisplayMode == DisplayMode.FullScreen;
        _selectedResolution = _settings.Resolution;
        _selectedFps = _settings.Fps;
        _enableHevc = _settings.EnableHevc;
        _smoothBufferMode = _settings.SmoothBufferMode;
        _alwaysOnTop = _settings.AlwaysOnTop;
        _useFixedPorts = _settings.UseFixedPorts;
        _autoStartReceiver = _settings.AutoStartReceiver;
        _runAtWindowsStartup = StartupService.IsStartupEnabled();
        _selectedThemeIndex = (int)_settings.Theme;
        _preventScreenSleep = _settings.PreventScreenSleep;
        _enablePinProtection = _settings.EnablePinProtection;
        _accessPin = AirPlaySettings.NormalizePin(_settings.AccessPin);
        _rememberTrustedDevices = _settings.RememberTrustedDevices;
        _videoRotation = AirPlaySettings.NormalizeRotation(_settings.VideoRotation);
        _enableMp4Recording = _settings.EnableMp4Recording;
    }

    public void SaveSettings()
    {
        _settings.DeviceName = string.IsNullOrWhiteSpace(DeviceName) ? $"{Environment.MachineName} TV" : DeviceName.Trim();
        _settings.StreamMode = IsAudioOnlyMode ? StreamMode.AudioOnly : StreamMode.VideoAndAudio;
        _settings.DisplayMode = IsFullScreenMode ? DisplayMode.FullScreen : DisplayMode.Windowed;
        _settings.Resolution = SelectedResolution;
        _settings.Fps = SelectedFps;
        _settings.EnableHevc = EnableHevc;
        _settings.SmoothBufferMode = SmoothBufferMode;
        _settings.AlwaysOnTop = AlwaysOnTop;
        _settings.UseFixedPorts = UseFixedPorts;
        _settings.AutoStartReceiver = AutoStartReceiver;
        _settings.Theme = (AppThemeMode)SelectedThemeIndex;
        _settings.PreventScreenSleep = PreventScreenSleep;
        _settings.EnablePinProtection = EnablePinProtection;
        _settings.AccessPin = AirPlaySettings.NormalizePin(AccessPin);
        _settings.RememberTrustedDevices = RememberTrustedDevices;
        _settings.VideoRotation = AirPlaySettings.NormalizeRotation(VideoRotation);
        _settings.EnableMp4Recording = EnableMp4Recording;
        _settingsService.Save(_settings);
    }

    public void ApplyTheme()
    {
        var theme = (AppThemeMode)SelectedThemeIndex;
        switch (theme)
        {
            case AppThemeMode.Dark:
                ApplicationThemeManager.Apply(ApplicationTheme.Dark);
                break;
            case AppThemeMode.Light:
                ApplicationThemeManager.Apply(ApplicationTheme.Light);
                break;
            default:
                ApplicationThemeManager.ApplySystemTheme();
                break;
        }
    }

    private void SelectVideoAndAudioMode()
    {
        if (IsVideoAndAudioMode) return;
        IsVideoAndAudioMode = true;
        IsAudioOnlyMode = false;
        SaveSettings();

        if (IsReceiverRunning)
        {
            ScheduleSettingsRestart(delayMs: 120, bannerMessage: "กำลังสลับเป็นโหมด ภาพและเสียง (Video + Audio)...");
        }
    }

    private void SelectAudioOnlyMode()
    {
        if (IsAudioOnlyMode) return;
        IsAudioOnlyMode = true;
        IsVideoAndAudioMode = false;
        SaveSettings();

        CloseDisplayWindowRequested?.Invoke();

        if (IsReceiverRunning)
        {
            ScheduleSettingsRestart(delayMs: 120, bannerMessage: "กำลังสลับเป็นโหมด เสียงอย่างเดียว (Audio Only)...");
        }
    }

    private void SelectWindowedMode()
    {
        IsWindowedMode = true;
        IsFullScreenMode = false;
        SaveSettings();
        DisplayModeChangeRequested?.Invoke(DisplayMode.Windowed);
    }

    private void SelectFullScreenMode()
    {
        IsFullScreenMode = true;
        IsWindowedMode = false;
        SaveSettings();
        DisplayModeChangeRequested?.Invoke(DisplayMode.FullScreen);
    }

    public void SyncDisplayModeFromWindow(DisplayMode mode)
    {
        IsWindowedMode = mode == DisplayMode.Windowed;
        IsFullScreenMode = mode == DisplayMode.FullScreen;
        SaveSettings();
    }

    public void SyncAlwaysOnTopFromWindow(bool enabled)
    {
        if (SetProperty(ref _alwaysOnTop, enabled, nameof(AlwaysOnTop)))
        {
            SaveSettings();
        }
    }

    public void SyncVideoRotationFromWindow(int degrees, bool restartEngine)
    {
        var normalized = AirPlaySettings.NormalizeRotation(degrees);
        if (SetProperty(ref _videoRotation, normalized, nameof(VideoRotation)))
        {
            OnPropertyChanged(nameof(SelectedRotationIndex));
            SaveSettings();
        }

        if (restartEngine && IsReceiverRunning)
        {
            ScheduleSettingsRestart(delayMs: 150, bannerMessage: $"กำลังปรับมุมหมุนภาพเป็น {normalized}°...");
        }
    }

    private void UpdateScreenSleepPrevention()
    {
        bool shouldPrevent = ReceiverState == ReceiverState.ConnectedVideo && PreventScreenSleep;
        PowerSleepService.SetPreventSleep(shouldPrevent);
    }

    private void OpenRecordingsFolder()
    {
        try
        {
            var folder = UxPlayService.GetRecordingsFolderPath();
            Process.Start(new ProcessStartInfo("explorer.exe", $"\"{folder}\"")
            {
                UseShellExecute = true
            });
        }
        catch (Exception ex)
        {
            ShowBanner($"ไม่สามารถเปิดโฟลเดอร์วิดีโอได้: {ex.Message}");
        }
    }

    private CancellationToken ResetRestartCancellationToken()
    {
        lock (_restartCtsLock)
        {
            _settingsRestartCts?.Cancel();
            _settingsRestartCts?.Dispose();
            _settingsRestartCts = new CancellationTokenSource();
            return _settingsRestartCts.Token;
        }
    }

    private void CancelPendingRestart()
    {
        lock (_restartCtsLock)
        {
            _settingsRestartCts?.Cancel();
            _settingsRestartCts?.Dispose();
            _settingsRestartCts = null;
        }
    }

    private async Task ToggleReceiverAsync()
    {
        try
        {
            if (IsReceiverRunning)
                await StopReceiverAsync();
            else
                await StartReceiverAsync();
        }
        catch (OperationCanceledException)
        {
            // Superseded by another receiver operation
        }
        catch (Exception ex)
        {
            ShowBanner($"เกิดข้อผิดพลาดในการสลับสถานะตัวรับสัญญาณ: {ex.Message}");
        }
    }

    public async Task StartReceiverAsync()
    {
        if (_isDisposed) return;

        CancelPendingRestart();
        await _receiverOpLock.WaitAsync();
        try
        {
            await StartReceiverCoreAsync(CancellationToken.None);
        }
        catch (OperationCanceledException)
        {
            // Cancelled
        }
        catch (Exception ex)
        {
            ShowBanner($"ไม่สามารถเริ่มรับสัญญาณได้: {ex.Message}");
        }
        finally
        {
            ReleaseReceiverOpLockSafely();
        }
    }

    private async Task StartReceiverCoreAsync(CancellationToken cancellationToken)
    {
        if (_isDisposed || cancellationToken.IsCancellationRequested)
            return;

        SaveSettings();
        await RefreshDiagnosticsAsync();

        if (cancellationToken.IsCancellationRequested)
            return;

        if (!IsEngineReady)
        {
            ShowBanner("ยังไม่ได้ติดตั้ง AirPlay Engine (UxPlay) — ไปที่แท็บ \"ติดตั้งและระบบ\" เพื่อดาวน์โหลดอัตโนมัติในคลิกเดียว");
            SelectedNavIndex = 2;
            return;
        }

        IsInfoBannerVisible = false;

        var customPath = _settings.CustomEnginePath;
        var exePath = await Task.Run(() => _systemCheckService.FindUxPlayExecutable(customPath), cancellationToken);
        if (string.IsNullOrEmpty(exePath) || cancellationToken.IsCancellationRequested)
            return;

        await _uxPlayService.StartAsync(exePath, _settings, _physicalMacAddress, _localIpAddress, _settingsService.AppDataFolder);
    }

    public async Task StopReceiverAsync()
    {
        if (_isDisposed) return;

        CancelPendingRestart();
        await _receiverOpLock.WaitAsync();
        try
        {
            await StopReceiverCoreAsync();
        }
        catch (OperationCanceledException)
        {
            // Cancelled
        }
        catch (Exception ex)
        {
            ShowBanner($"ไม่สามารถหยุดรับสัญญาณได้: {ex.Message}");
        }
        finally
        {
            ReleaseReceiverOpLockSafely();
        }
    }

    private async Task StopReceiverCoreAsync()
    {
        PowerSleepService.RestoreDefault();
        await _uxPlayService.StopAsync();
        CloseDisplayWindowRequested?.Invoke();
    }

    public void StopReceiver()
    {
        CancelPendingRestart();
        PowerSleepService.RestoreDefault();
        _uxPlayService.StopWithTimeout(1500);
        CloseDisplayWindowRequested?.Invoke();
    }

    private async Task RestartReceiverAsync()
    {
        if (_isDisposed) return;

        var token = ResetRestartCancellationToken();
        try
        {
            await RestartReceiverCoreAsync(token);
        }
        catch (OperationCanceledException)
        {
            // Superseded by a newer setting change or stop command
        }
        catch (Exception ex)
        {
            ShowBanner($"ไม่สามารถรีสตาร์ทตัวรับสัญญาณได้: {ex.Message}");
        }
    }

    private async Task RestartReceiverCoreAsync(CancellationToken token)
    {
        await _receiverOpLock.WaitAsync(token);
        try
        {
            if (token.IsCancellationRequested || _isDisposed)
                return;

            await StopReceiverCoreAsync();
            await Task.Delay(300, token);

            if (token.IsCancellationRequested || _isDisposed)
                return;

            await StartReceiverCoreAsync(token);
        }
        finally
        {
            ReleaseReceiverOpLockSafely();
        }
    }

    private void ScheduleSettingsRestart(int delayMs = 450, string? bannerMessage = null)
    {
        if (!_isInitialized || !IsReceiverRunning || _isDisposed)
            return;

        var token = ResetRestartCancellationToken();
        _ = ExecuteDebouncedRestartAsync(delayMs, bannerMessage, token);
    }

    private async Task ExecuteDebouncedRestartAsync(int delayMs, string? bannerMessage, CancellationToken token)
    {
        try
        {
            if (delayMs > 0)
                await Task.Delay(delayMs, token);

            if (token.IsCancellationRequested || !IsReceiverRunning || _isDisposed)
                return;

            ShowBanner(bannerMessage ?? "กำลังนำการตั้งค่าใหม่ไปใช้และประกาศสัญญาณ AirPlay ใหม่...");
            await RestartReceiverCoreAsync(token);
        }
        catch (OperationCanceledException)
        {
            // Debounced by a newer setting change
        }
        catch (Exception ex)
        {
            ShowBanner($"ไม่สามารถนำการตั้งค่าใหม่ไปใช้ได้: {ex.Message}");
        }
    }

    private void ReleaseReceiverOpLockSafely()
    {
        try
        {
            _receiverOpLock.Release();
        }
        catch (ObjectDisposedException)
        {
            // Already disposed during shutdown
        }
    }

    private void OpenDisplayWindow()
    {
        if (IsAudioOnlyMode)
        {
            ShowBanner("ขณะนี้อยู่ในโหมดเสียงอย่างเดียว (Audio Only) จึงไม่มีหน้าต่างแสดงภาพ");
            return;
        }
        OpenDisplayWindowRequested?.Invoke();
    }

    public async Task RefreshDiagnosticsAsync()
    {
        try
        {
            var customPath = _settings.CustomEnginePath;
            var diag = await Task.Run(() => _systemCheckService.RunDiagnostics(customPath));
            ApplyDiagnostics(diag);
        }
        catch (Exception ex)
        {
            ShowBanner($"ไม่สามารถตรวจสอบสถานะระบบได้: {ex.Message}");
        }
    }

    public void RefreshDiagnostics()
    {
        var diag = _systemCheckService.RunDiagnostics(_settings.CustomEnginePath);
        ApplyDiagnostics(diag);
    }

    private void ApplyDiagnostics(SystemDiagnostics diag)
    {
        RunOnUiIfNeeded(() =>
        {
            IsEngineReady = diag.EngineFound;
            EnginePathDisplay = diag.EngineFound ? diag.EnginePath : "ยังไม่พบไฟล์ uxplay.exe";

            // UxPlay 1.74+ uses built-in Windows DNS-SD/mDNS natively (no separate Bonjour install required)
            IsBonjourReady = true;
            BonjourStatusText = diag.BonjourRunning
                ? "พร้อมใช้งาน (Apple Bonjour Service กำลังทำงาน)"
                : "พร้อมใช้งานในตัว (Windows Built-in mDNS — ไม่ต้องติดตั้ง Bonjour เพิ่ม)";

            NetworkInfoText = $"{diag.LocalIpAddress} ({diag.NetworkInterfaceName})";
            _physicalMacAddress = diag.PhysicalMacAddress;
            _localIpAddress = diag.LocalIpAddress;
        });
    }

    private async Task DownloadEngineAsync()
    {
        if (IsDownloadingEngine) return;

        IsDownloadingEngine = true;
        DownloadProgress = 0;
        DownloadStatusText = "กำลังเตรียมการดาวน์โหลด...";
        _downloadCts = new CancellationTokenSource();

        try
        {
            var progress = new Progress<(double Percent, string Status)>(p =>
            {
                DownloadProgress = p.Percent;
                DownloadStatusText = p.Status;
            });

            var exePath = await _engineInstallerService.DownloadAndInstallAsync(progress, _downloadCts.Token);
            _settings.CustomEnginePath = exePath;
            SaveSettings();
            await RefreshDiagnosticsAsync();
            ShowBanner("ติดตั้ง AirPlay Engine (UxPlay) เรียบร้อยแล้ว! พร้อมเริ่มรับสัญญาณทันที");
        }
        catch (OperationCanceledException)
        {
            DownloadStatusText = "ยกเลิกการดาวน์โหลดแล้ว";
        }
        catch (Exception ex)
        {
            DownloadStatusText = $"ดาวน์โหลดไม่สำเร็จ: {ex.Message}";
            ShowBanner($"ไม่สามารถดาวน์โหลด Engine ได้: {ex.Message}");
        }
        finally
        {
            IsDownloadingEngine = false;
            _downloadCts?.Dispose();
            _downloadCts = null;
        }
    }

    private async Task BrowseEngineExeAsync()
    {
        var dialog = new OpenFileDialog
        {
            Title = "เลือกไฟล์ uxplay.exe",
            Filter = "UxPlay Executable (uxplay.exe)|uxplay.exe|Executable (*.exe)|*.exe"
        };

        if (dialog.ShowDialog() == true && File.Exists(dialog.FileName))
        {
            _settings.CustomEnginePath = dialog.FileName;
            SaveSettings();
            await RefreshDiagnosticsAsync();
            ShowBanner("เลือกไฟล์ uxplay.exe เรียบร้อยแล้ว");
        }
    }

    private void OpenBonjourInstall()
    {
        SystemCheckService.OpenBonjourDownloadPage();
        ShowBanner("เปิดหน้าดาวน์โหลด Apple Bonjour Print Services แล้ว — หลังติดตั้งเสร็จให้กด \"ตรวจสอบระบบอีกครั้ง\"");
    }

    private async Task ConfigureFirewallAsync()
    {
        try
        {
            ShowBanner("กำลังขอสิทธิ์ผู้ดูแลระบบ (UAC) เพื่อตั้งค่า Windows Firewall...");
            var customPath = _settings.CustomEnginePath;
            var exePath = await Task.Run(() => _systemCheckService.FindUxPlayExecutable(customPath));
            var ok = await SystemCheckService.ConfigureFirewallRulesAsync(exePath);
            ShowBanner(ok
                ? "เพิ่มกฎ Windows Firewall สำหรับ AirPlay (TCP/UDP 7000-7100, mDNS 5353) เรียบร้อยแล้ว"
                : "ไม่สามารถเพิ่มกฎ Firewall ได้ (อาจมีการยกเลิกสิทธิ์ผู้ดูแลระบบ UAC)");
        }
        catch (Exception ex)
        {
            ShowBanner($"เกิดข้อผิดพลาดในการตั้งค่า Firewall: {ex.Message}");
        }
    }

    private void ClearLogs()
    {
        while (_pendingLogs.TryDequeue(out _)) { }
        Logs.Clear();
    }

    private void CopyLogs()
    {
        try
        {
            Clipboard.SetText(string.Join(Environment.NewLine, Logs));
            ShowBanner("คัดลอก Log ไปยังคลิปบอร์ดแล้ว");
        }
        catch
        {
            // Ignore clipboard errors
        }
    }

    private void ShowBanner(string message)
    {
        RunOnUiIfNeeded(() =>
        {
            InfoBannerMessage = message;
            IsInfoBannerVisible = true;
        });
    }

    private static void RunOnUiNonBlocking(Action action, DispatcherPriority priority = DispatcherPriority.Normal)
    {
        var dispatcher = Application.Current?.Dispatcher;
        if (dispatcher == null || dispatcher.HasShutdownStarted || dispatcher.HasShutdownFinished)
            return;

        dispatcher.BeginInvoke(priority, action);
    }

    private static void RunOnUiIfNeeded(Action action)
    {
        var dispatcher = Application.Current?.Dispatcher;
        if (dispatcher == null || dispatcher.HasShutdownStarted || dispatcher.HasShutdownFinished)
            return;

        if (dispatcher.CheckAccess())
            action();
        else
            dispatcher.BeginInvoke(DispatcherPriority.Normal, action);
    }

    private void OnEngineStateChanged(ReceiverState state)
    {
        RunOnUiNonBlocking(() =>
        {
            ReceiverState = state;
            IsReceiverRunning = state is ReceiverState.Starting
                or ReceiverState.WaitingForDevice
                or ReceiverState.ConnectedVideo
                or ReceiverState.ConnectedAudio;

            IsConnected = state is ReceiverState.ConnectedVideo or ReceiverState.ConnectedAudio;
            IsVideoConnected = state == ReceiverState.ConnectedVideo;
            IsAudioConnected = state == ReceiverState.ConnectedAudio;

            UpdateScreenSleepPrevention();

            if (state is ReceiverState.Stopped or ReceiverState.WaitingForDevice or ReceiverState.Error or ReceiverState.ConnectedVideo)
            {
                ClearNowPlaying();
            }

            switch (state)
            {
                case ReceiverState.Stopped:
                    StatusTitle = "ยังไม่เปิดรับสัญญาณ";
                    StatusSubtitle = "กดปุ่ม \"เริ่มรับสัญญาณ AirPlay\" เพื่อให้ iPhone / iPad มองเห็นคอมพิวเตอร์เครื่องนี้";
                    CloseDisplayWindowRequested?.Invoke();
                    break;

                case ReceiverState.Starting:
                    StatusTitle = "กำลังเริ่มต้น CastPlay...";
                    StatusSubtitle = $"กำลังประกาศชื่ออุปกรณ์ \"{DeviceName}\" บนเครือข่าย Wi-Fi";
                    break;

                case ReceiverState.WaitingForDevice:
                    StatusTitle = $"พร้อมรับสัญญาณ: {DeviceName}";
                    StatusSubtitle = IsAudioOnlyMode
                        ? $"เปิด Control Center บน iPhone / iPad → AirPlay Audio → เลือก \"{DeviceName}\" (เสียงอย่างเดียว)"
                        : $"เปิด Control Center บน iPhone / iPad → Screen Mirroring → เลือก \"{DeviceName}\"";
                    break;

                case ReceiverState.ConnectedVideo:
                    StatusTitle = "กำลังเชื่อมต่อภาพและเสียง (Screen Mirroring)";
                    StatusSubtitle = string.IsNullOrEmpty(ConnectedDeviceName)
                        ? "กำลังแสดงหน้าจอจาก iPhone / iPad — สามารถสลับ Windowed / Full Screen ได้ตลอดเวลา"
                        : $"เชื่อมต่อกับ {ConnectedDeviceName} — สลับ Windowed / Full Screen ได้ทันที";
                    OpenDisplayWindowRequested?.Invoke();
                    break;

                case ReceiverState.ConnectedAudio:
                    StatusTitle = "กำลังรับสัญญาณเสียง (AirPlay Audio)";
                    StatusSubtitle = string.IsNullOrEmpty(ConnectedDeviceName)
                        ? "กำลังเล่นเสียงจาก iPhone / iPad ผ่านลำโพงคอมพิวเตอร์"
                        : $"กำลังเล่นเสียงจาก {ConnectedDeviceName} ผ่านลำโพงคอมพิวเตอร์";
                    break;

                case ReceiverState.Error:
                    StatusTitle = "เกิดข้อผิดพลาดในการทำงาน";
                    StatusSubtitle = "ตรวจสอบแท็บ \"ติดตั้งและระบบ\" เพื่อดูรายละเอียด Log หรือสถานะ Bonjour";
                    CloseDisplayWindowRequested?.Invoke();
                    break;
            }
        });
    }

    private void OnConnectedDeviceChanged(string name)
    {
        RunOnUiNonBlocking(() =>
        {
            ConnectedDeviceName = name;
        });
    }

    private void OnNowPlayingChanged(NowPlayingInfo? info)
    {
        ImageSource? decodedCover = null;
        if (info?.CoverArtBytes is { Length: > 0 } bytes)
        {
            try
            {
                using var ms = new MemoryStream(bytes);
                var bmp = new BitmapImage();
                bmp.BeginInit();
                bmp.CacheOption = BitmapCacheOption.OnLoad;
                bmp.StreamSource = ms;
                bmp.EndInit();
                bmp.Freeze();
                decodedCover = bmp;
            }
            catch
            {
                // Ignore corrupt/partial artwork
            }
        }

        RunOnUiNonBlocking(() =>
        {
            if (info == null || !info.HasAnyMetadata)
            {
                ClearNowPlaying();
                return;
            }

            NowPlayingTitle = string.IsNullOrWhiteSpace(info.Title) ? "กำลังเล่นเสียงผ่าน AirPlay" : info.Title;
            NowPlayingArtist = string.IsNullOrWhiteSpace(info.Artist) ? ConnectedDeviceName : info.Artist;
            NowPlayingAlbum = info.Album;
            NowPlayingCoverArt = decodedCover;
            HasNowPlaying = true;
        });
    }

    private void ClearNowPlaying()
    {
        NowPlayingTitle = string.Empty;
        NowPlayingArtist = string.Empty;
        NowPlayingAlbum = string.Empty;
        NowPlayingCoverArt = null;
        HasNowPlaying = false;
    }

    private void OnEngineLogReceived(string line)
    {
        _pendingLogs.Enqueue(line);

        if (Interlocked.CompareExchange(ref _logFlushScheduled, 1, 0) == 0)
        {
            var dispatcher = Application.Current?.Dispatcher;
            if (dispatcher == null || dispatcher.HasShutdownStarted || dispatcher.HasShutdownFinished)
            {
                Interlocked.Exchange(ref _logFlushScheduled, 0);
                return;
            }

            dispatcher.BeginInvoke(DispatcherPriority.Background, FlushPendingLogs);
        }
    }

    private void FlushPendingLogs()
    {
        try
        {
            const int maxPerBatch = 60;
            int processed = 0;
            while (processed < maxPerBatch && _pendingLogs.TryDequeue(out var line))
            {
                Logs.Add(line);
                processed++;
            }

            while (Logs.Count > 400)
                Logs.RemoveAt(0);
        }
        finally
        {
            Interlocked.Exchange(ref _logFlushScheduled, 0);

            if (!_pendingLogs.IsEmpty && !_isDisposed && Interlocked.CompareExchange(ref _logFlushScheduled, 1, 0) == 0)
            {
                var dispatcher = Application.Current?.Dispatcher;
                if (dispatcher == null || dispatcher.HasShutdownStarted || dispatcher.HasShutdownFinished)
                    Interlocked.Exchange(ref _logFlushScheduled, 0);
                else
                    dispatcher.BeginInvoke(DispatcherPriority.Background, FlushPendingLogs);
            }
        }
    }

    public DisplayMode CurrentDisplayMode => IsFullScreenMode ? DisplayMode.FullScreen : DisplayMode.Windowed;

    public void Dispose()
    {
        if (_isDisposed) return;
        _isDisposed = true;

        PowerSleepService.RestoreDefault();
        CancelPendingRestart();
        _downloadCts?.Cancel();
        _downloadCts?.Dispose();
        _uxPlayService.Dispose();
        _receiverOpLock.Dispose();
        GC.SuppressFinalize(this);
    }
}
