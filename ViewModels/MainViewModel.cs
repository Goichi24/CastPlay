using System.Collections.ObjectModel;
using System.IO;
using System.Windows;
using System.Windows.Input;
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
    private bool _isInitialized;

    public event Action<DisplayMode>? DisplayModeChangeRequested;
    public event Action<bool>? AlwaysOnTopChangeRequested;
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
        ToggleReceiverCommand = new RelayCommand(ToggleReceiver);
        RestartReceiverCommand = new RelayCommand(RestartReceiver);
        OpenDisplayWindowCommand = new RelayCommand(OpenDisplayWindow);
        RefreshDiagnosticsCommand = new RelayCommand(RefreshDiagnostics);
        DownloadEngineCommand = new AsyncRelayCommand(DownloadEngineAsync);
        BrowseEngineExeCommand = new RelayCommand(BrowseEngineExe);
        OpenBonjourInstallCommand = new RelayCommand(OpenBonjourInstall);
        ConfigureFirewallCommand = new RelayCommand(ConfigureFirewall);
        ClearLogsCommand = new RelayCommand(() => Logs.Clear());
        CopyLogsCommand = new RelayCommand(CopyLogs);
        DismissBannerCommand = new RelayCommand(() => IsInfoBannerVisible = false);

        _settings = _settingsService.Load();
        LoadFromSettings();

        _uxPlayService.StateChanged += OnEngineStateChanged;
        _uxPlayService.LogReceived += OnEngineLogReceived;
        _uxPlayService.ConnectedDeviceChanged += OnConnectedDeviceChanged;

        RefreshDiagnostics();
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
            ShowBanner("กำลังสลับเป็นโหมด ภาพและเสียง (Video + Audio)...");
            RestartReceiver();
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
            ShowBanner("กำลังสลับเป็นโหมด เสียงอย่างเดียว (Audio Only)...");
            RestartReceiver();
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

    private void ToggleReceiver()
    {
        if (IsReceiverRunning)
            StopReceiver();
        else
            StartReceiver();
    }

    public void StartReceiver()
    {
        SaveSettings();
        RefreshDiagnostics();

        if (!IsEngineReady)
        {
            ShowBanner("ยังไม่ได้ติดตั้ง AirPlay Engine (UxPlay) — ไปที่แท็บ \"ติดตั้งและระบบ\" เพื่อดาวน์โหลดอัตโนมัติในคลิกเดียว");
            SelectedNavIndex = 2;
            return;
        }

        IsInfoBannerVisible = false;

        var exePath = _systemCheckService.FindUxPlayExecutable(_settings.CustomEnginePath)!;
        _uxPlayService.Start(exePath, _settings, _physicalMacAddress, _localIpAddress);
    }

    public void StopReceiver()
    {
        _uxPlayService.Stop();
        CloseDisplayWindowRequested?.Invoke();
    }

    private void RestartReceiver()
    {
        _ = RestartReceiverAsync();
    }

    private async Task RestartReceiverAsync()
    {
        StopReceiver();
        await Task.Delay(350);
        StartReceiver();
    }

    private void ScheduleSettingsRestart(int delayMs = 450)
    {
        if (!_isInitialized || !IsReceiverRunning)
            return;

        _settingsRestartCts?.Cancel();
        _settingsRestartCts?.Dispose();
        _settingsRestartCts = new CancellationTokenSource();
        var token = _settingsRestartCts.Token;

        _ = Task.Run(async () =>
        {
            try
            {
                await Task.Delay(delayMs, token);
                if (token.IsCancellationRequested)
                    return;

                await Application.Current.Dispatcher.InvokeAsync(async () =>
                {
                    if (token.IsCancellationRequested || !IsReceiverRunning)
                        return;

                    ShowBanner("กำลังนำการตั้งค่าใหม่ไปใช้และประกาศสัญญาณ AirPlay ใหม่...");
                    await RestartReceiverAsync();
                });
            }
            catch (OperationCanceledException)
            {
                // Debounced by a newer setting change
            }
        }, token);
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

    public void RefreshDiagnostics()
    {
        var diag = _systemCheckService.RunDiagnostics(_settings.CustomEnginePath);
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
            RefreshDiagnostics();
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

    private void BrowseEngineExe()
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
            RefreshDiagnostics();
            ShowBanner("เลือกไฟล์ uxplay.exe เรียบร้อยแล้ว");
        }
    }

    private void OpenBonjourInstall()
    {
        SystemCheckService.OpenBonjourDownloadPage();
        ShowBanner("เปิดหน้าดาวน์โหลด Apple Bonjour Print Services แล้ว — หลังติดตั้งเสร็จให้กด \"ตรวจสอบระบบอีกครั้ง\"");
    }

    private void ConfigureFirewall()
    {
        var ok = SystemCheckService.ConfigureFirewallRules(_systemCheckService.FindUxPlayExecutable(_settings.CustomEnginePath));
        ShowBanner(ok
            ? "เพิ่มกฎ Windows Firewall สำหรับ AirPlay (TCP/UDP 7000-7100, mDNS 5353) เรียบร้อยแล้ว"
            : "ไม่สามารถเพิ่มกฎ Firewall ได้ (อาจมีการยกเลิกสิทธิ์ผู้ดูแลระบบ UAC)");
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
        InfoBannerMessage = message;
        IsInfoBannerVisible = true;
    }

    private void OnEngineStateChanged(ReceiverState state)
    {
        Application.Current?.Dispatcher.Invoke(() =>
        {
            ReceiverState = state;
            IsReceiverRunning = state is ReceiverState.Starting
                or ReceiverState.WaitingForDevice
                or ReceiverState.ConnectedVideo
                or ReceiverState.ConnectedAudio;

            IsConnected = state is ReceiverState.ConnectedVideo or ReceiverState.ConnectedAudio;
            IsVideoConnected = state == ReceiverState.ConnectedVideo;
            IsAudioConnected = state == ReceiverState.ConnectedAudio;

            switch (state)
            {
                case ReceiverState.Stopped:
                    StatusTitle = "ยังไม่เปิดรับสัญญาณ";
                    StatusSubtitle = "กดปุ่ม \"เริ่มรับสัญญาณ AirPlay\" เพื่อให้ iPhone / iPad มองเห็นคอมพิวเตอร์เครื่องนี้";
                    CloseDisplayWindowRequested?.Invoke();
                    break;

                case ReceiverState.Starting:
                    StatusTitle = "กำลังเริ่มต้น AirPlay Receiver...";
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
        Application.Current?.Dispatcher.Invoke(() =>
        {
            ConnectedDeviceName = name;
        });
    }

    private void OnEngineLogReceived(string line)
    {
        Application.Current?.Dispatcher.Invoke(() =>
        {
            Logs.Add(line);
            while (Logs.Count > 400)
                Logs.RemoveAt(0);
        });
    }

    public DisplayMode CurrentDisplayMode => IsFullScreenMode ? DisplayMode.FullScreen : DisplayMode.Windowed;

    public void Dispose()
    {
        _settingsRestartCts?.Cancel();
        _settingsRestartCts?.Dispose();
        _downloadCts?.Cancel();
        _uxPlayService.Dispose();
        GC.SuppressFinalize(this);
    }
}
