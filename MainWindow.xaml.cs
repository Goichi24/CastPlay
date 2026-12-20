using System.Collections.Specialized;
using System.ComponentModel;
using System.Windows;
using System.Windows.Threading;
using AirPlayReceiver.Models;
using AirPlayReceiver.Services;
using AirPlayReceiver.ViewModels;
using AirPlayReceiver.Views;
using Wpf.Ui.Appearance;
using Wpf.Ui.Controls;

namespace AirPlayReceiver;

public partial class MainWindow : FluentWindow
{
    private readonly MainViewModel _viewModel;
    private readonly DisplayWindow _displayWindow;
    private readonly TrayIconService _trayIconService;
    private readonly TrayFlyoutWindow _trayFlyout;
    private readonly DispatcherTimer _videoWindowWatcher;
    private readonly bool _startMinimized;
    private bool _isExiting;
    private bool _isCleanedUp;
    private bool _logScrollPending;

    public MainWindow()
    {
        InitializeComponent();

        _startMinimized = Environment.GetCommandLineArgs()
            .Any(a => a.Equals("--minimized", StringComparison.OrdinalIgnoreCase));

        _viewModel = new MainViewModel();
        DataContext = _viewModel;

        _displayWindow = new DisplayWindow(
            getProcessId: () => _viewModel.Engine.ProcessId,
            onDisplayModeChanged: mode => _viewModel.SyncDisplayModeFromWindow(mode),
            onAlwaysOnTopChanged: enabled => _viewModel.SyncAlwaysOnTopFromWindow(enabled),
            onVideoRotationChanged: (degrees, restart) => _viewModel.SyncVideoRotationFromWindow(degrees, restart),
            tryGetNativeFrame: () => _viewModel.Engine.TryReadLatestSnapshotBytes());

        _trayFlyout = new TrayFlyoutWindow(
            dataContext: _viewModel,
            onOpenMain: RestoreMainWindow,
            onExitApp: ExitApplication);

        _trayIconService = new TrayIconService();
        _trayIconService.TrayClicked += () =>
        {
            if (!Dispatcher.HasShutdownStarted && !Dispatcher.HasShutdownFinished)
                Dispatcher.BeginInvoke(() => _trayFlyout.ToggleNearTray());
        };
        _trayIconService.TrayDoubleClicked += () =>
        {
            if (!Dispatcher.HasShutdownStarted && !Dispatcher.HasShutdownFinished)
                Dispatcher.BeginInvoke(RestoreMainWindow);
        };

        _viewModel.DisplayModeChangeRequested += OnDisplayModeChangeRequested;
        _viewModel.AlwaysOnTopChangeRequested += enabled => _displayWindow.SetAlwaysOnTop(enabled);
        _viewModel.VideoRotationChangeRequested += degrees => _displayWindow.SetVideoRotation(degrees);
        _viewModel.OpenDisplayWindowRequested += OnOpenDisplayWindowRequested;
        _viewModel.CloseDisplayWindowRequested += () => _displayWindow.StopWatchingAndHide();
        _viewModel.PropertyChanged += (_, e) =>
        {
            if (e.PropertyName == nameof(MainViewModel.StatusTitle))
                _trayIconService.UpdateTooltip($"CastPlay — {_viewModel.StatusTitle}");

            if (e.PropertyName is nameof(MainViewModel.IsReceiverRunning) or nameof(MainViewModel.IsAudioOnlyMode))
                UpdateVideoWindowWatcherState();
        };

        _viewModel.Logs.CollectionChanged += (_, e) =>
        {
            if (e.Action != NotifyCollectionChangedAction.Add ||
                !EngineLogsListBox.IsVisible ||
                _logScrollPending ||
                Dispatcher.HasShutdownStarted ||
                Dispatcher.HasShutdownFinished)
            {
                return;
            }

            _logScrollPending = true;
            Dispatcher.BeginInvoke(DispatcherPriority.ContextIdle, () =>
            {
                _logScrollPending = false;
                try
                {
                    if (EngineLogsListBox.IsVisible && EngineLogsListBox.Items.Count > 0)
                    {
                        EngineLogsListBox.ScrollIntoView(EngineLogsListBox.Items[^1]);
                    }
                }
                catch
                {
                    // Ignore transient ItemsControl virtualization/layout timing errors
                }
            });
        };

        // Watch for UxPlay Direct3D video window directly so DisplayWindow opens
        // immediately on iPhone/iPad Screen Mirroring even when C stdout is buffered.
        // Started only while receiver is running in Video+Audio mode to eliminate idle polling.
        _videoWindowWatcher = new DispatcherTimer
        {
            Interval = TimeSpan.FromMilliseconds(350)
        };
        _videoWindowWatcher.Tick += VideoWindowWatcher_Tick;

        Loaded += MainWindow_Loaded;

        if (_startMinimized)
        {
            ShowInTaskbar = false;
            WindowState = WindowState.Minimized;
        }
    }

    private async void MainWindow_Loaded(object sender, RoutedEventArgs e)
    {
        SystemThemeWatcher.Watch(this);
        _viewModel.ApplyTheme();

        _trayIconService.Initialize($"CastPlay — {_viewModel.StatusTitle}");

        await _viewModel.RefreshDiagnosticsAsync();

        if (_isExiting || _isCleanedUp)
            return;

        if (_startMinimized)
        {
            Hide();
            if (_viewModel.IsEngineReady)
                await _viewModel.StartReceiverAsync();
        }
        else if (_viewModel.AutoStartReceiver && _viewModel.IsEngineReady)
        {
            await _viewModel.StartReceiverAsync();
        }
    }

    private void UpdateVideoWindowWatcherState()
    {
        bool shouldWatch = _viewModel.IsReceiverRunning && !_viewModel.IsAudioOnlyMode;
        if (shouldWatch && !_videoWindowWatcher.IsEnabled)
            _videoWindowWatcher.Start();
        else if (!shouldWatch && _videoWindowWatcher.IsEnabled)
            _videoWindowWatcher.Stop();
    }

    public void RestoreMainWindow()
    {
        ShowInTaskbar = true;
        if (!IsVisible)
            Show();
        if (WindowState == WindowState.Minimized)
            WindowState = WindowState.Normal;

        // Reliably bring window to foreground even when hidden in Tray or behind another app
        Topmost = true;
        Topmost = false;
        Activate();
        Focus();
    }

    private void CleanupForExit()
    {
        if (_isCleanedUp)
            return;
        _isCleanedUp = true;

        PowerSleepService.RestoreDefault();
        _videoWindowWatcher.Stop();
        _trayIconService.Dispose();
        try { _trayFlyout.Close(); } catch { }
        _viewModel.StopReceiver();
        _displayWindow.ForceClose();
        _viewModel.Dispose();
    }

    private void ExitApplication()
    {
        _isExiting = true;
        CleanupForExit();
        Application.Current.Shutdown();
    }

    private void VideoWindowWatcher_Tick(object? sender, EventArgs e)
    {
        if (!_viewModel.IsReceiverRunning || _viewModel.IsAudioOnlyMode)
            return;

        var pid = _viewModel.Engine.ProcessId;
        if (pid == null)
            return;

        if (!_displayWindow.IsVisible)
        {
            var videoHwnd = NativeWindowHelper.FindVideoWindowForProcess(pid.Value);
            if (videoHwnd != IntPtr.Zero)
            {
                OnOpenDisplayWindowRequested();
            }
        }
        else if (_displayWindow.HasHadVideoAndLostIt())
        {
            _displayWindow.StopWatchingAndHide();
        }
    }

    private void OnOpenDisplayWindowRequested()
    {
        if (_viewModel.IsAudioOnlyMode)
            return;

        var label = string.IsNullOrWhiteSpace(_viewModel.ConnectedDeviceName)
            ? _viewModel.DeviceName
            : _viewModel.ConnectedDeviceName;

        _displayWindow.ShowForStream(
            label,
            _viewModel.CurrentDisplayMode,
            _viewModel.AlwaysOnTop,
            _viewModel.VideoRotation,
            _viewModel.EnableMp4Recording);
    }

    private void OnDisplayModeChangeRequested(DisplayMode mode)
    {
        if (_displayWindow.IsVisible)
        {
            _displayWindow.ApplyDisplayMode(mode, notifyParent: false);
        }
    }

    private void FluentWindow_Closing(object? sender, CancelEventArgs e)
    {
        if (!_isExiting)
        {
            // Minimize to System Tray instead of quitting so AirPlay keeps running
            e.Cancel = true;
            ShowInTaskbar = false;
            Hide();
            return;
        }

        CleanupForExit();
    }
}
