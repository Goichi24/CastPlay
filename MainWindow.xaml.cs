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

    public MainWindow()
    {
        InitializeComponent();

        _startMinimized = Environment.GetCommandLineArgs()
            .Any(a => a.Equals("--minimized", StringComparison.OrdinalIgnoreCase));

        _viewModel = new MainViewModel();
        DataContext = _viewModel;

        _displayWindow = new DisplayWindow(
            getProcessId: () => _viewModel.Engine.ProcessId,
            onDisplayModeChanged: mode => _viewModel.SyncDisplayModeFromWindow(mode));

        _trayFlyout = new TrayFlyoutWindow(
            dataContext: _viewModel,
            onOpenMain: RestoreMainWindow,
            onExitApp: ExitApplication);

        _trayIconService = new TrayIconService();
        _trayIconService.TrayClicked += () => Dispatcher.Invoke(() => _trayFlyout.ToggleNearTray());
        _trayIconService.TrayDoubleClicked += () => Dispatcher.Invoke(RestoreMainWindow);

        _viewModel.DisplayModeChangeRequested += OnDisplayModeChangeRequested;
        _viewModel.AlwaysOnTopChangeRequested += enabled => _displayWindow.SetAlwaysOnTop(enabled);
        _viewModel.OpenDisplayWindowRequested += OnOpenDisplayWindowRequested;
        _viewModel.CloseDisplayWindowRequested += () => _displayWindow.StopWatchingAndHide();
        _viewModel.PropertyChanged += (_, e) =>
        {
            if (e.PropertyName == nameof(MainViewModel.StatusTitle))
                _trayIconService.UpdateTooltip($"AirPlay Receiver — {_viewModel.StatusTitle}");
        };

        // Watch for UxPlay Direct3D video window directly so DisplayWindow opens
        // immediately on iPhone/iPad Screen Mirroring even when C stdout is buffered.
        _videoWindowWatcher = new DispatcherTimer
        {
            Interval = TimeSpan.FromMilliseconds(350)
        };
        _videoWindowWatcher.Tick += VideoWindowWatcher_Tick;
        _videoWindowWatcher.Start();

        Loaded += MainWindow_Loaded;

        if (_startMinimized)
        {
            ShowInTaskbar = false;
            WindowState = WindowState.Minimized;
        }
    }

    private void MainWindow_Loaded(object sender, RoutedEventArgs e)
    {
        SystemThemeWatcher.Watch(this);
        _viewModel.ApplyTheme();

        _trayIconService.Initialize($"AirPlay Receiver — {_viewModel.StatusTitle}");

        if (_startMinimized)
        {
            Hide();
            if (_viewModel.IsEngineReady)
                _viewModel.StartReceiver();
        }
        else if (_viewModel.AutoStartReceiver && _viewModel.IsEngineReady)
        {
            _viewModel.StartReceiver();
        }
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

    private void ExitApplication()
    {
        _isExiting = true;
        _videoWindowWatcher.Stop();
        _trayIconService.Dispose();
        _trayFlyout.Close();
        _viewModel.StopReceiver();
        _displayWindow.ForceClose();
        _viewModel.Dispose();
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

        _displayWindow.ShowForStream(label, _viewModel.CurrentDisplayMode, _viewModel.AlwaysOnTop);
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

        _videoWindowWatcher.Stop();
        _trayIconService.Dispose();
        _viewModel.StopReceiver();
        _displayWindow.ForceClose();
        _viewModel.Dispose();
    }
}
