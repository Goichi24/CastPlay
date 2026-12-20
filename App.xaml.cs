using System.IO;
using System.IO.Pipes;
using System.Windows;
using AirPlayReceiver.Services;

namespace AirPlayReceiver;

public partial class App : Application
{
    private const string SingleInstanceMutexName = @"Local\AirPlayReceiver_SingleInstance_Mutex";
    private const string SingleInstancePipeName = @"Local\AirPlayReceiver_SingleInstance_Pipe";

    private Mutex? _singleInstanceMutex;
    private CancellationTokenSource? _pipeCts;

    protected override void OnStartup(StartupEventArgs e)
    {
        _singleInstanceMutex = new Mutex(initiallyOwned: true, SingleInstanceMutexName, out bool createdNew);

        if (!createdNew)
        {
            SignalExistingInstance();
            _singleInstanceMutex.Dispose();
            _singleInstanceMutex = null;
            Shutdown();
            return;
        }

        base.OnStartup(e);

        // Clean up any orphaned %TEMP%\CastPlay_Snapshots and %TEMP%\CastPlay_Metadata folders left behind by previous crashes/force-kills
        _ = Task.Run(() =>
        {
            UxPlayService.CleanupOrphanedSnapshotDirectories();
            UxPlayService.CleanupOrphanedMetadataDirectories();
        });

        _pipeCts = new CancellationTokenSource();
        StartSingleInstancePipeServer(_pipeCts.Token);

        var mainWindow = new MainWindow();
        MainWindow = mainWindow;
        mainWindow.Show();
    }

    private static void SignalExistingInstance()
    {
        try
        {
            using var client = new NamedPipeClientStream(".", SingleInstancePipeName, PipeDirection.Out);
            client.Connect(1500);
            using var writer = new StreamWriter(client) { AutoFlush = true };
            writer.WriteLine("SHOW");
        }
        catch
        {
            // Existing instance may still be starting up or shutting down
        }
    }

    private void StartSingleInstancePipeServer(CancellationToken token)
    {
        _ = Task.Run(async () =>
        {
            while (!token.IsCancellationRequested)
            {
                try
                {
                    await using var server = new NamedPipeServerStream(
                        SingleInstancePipeName,
                        PipeDirection.In,
                        1,
                        PipeTransmissionMode.Byte,
                        PipeOptions.Asynchronous);

                    await server.WaitForConnectionAsync(token);

                    using var reader = new StreamReader(server);
                    var command = await reader.ReadLineAsync(token);

                    if (string.Equals(command, "SHOW", StringComparison.OrdinalIgnoreCase))
                    {
                        if (!Dispatcher.HasShutdownStarted && !Dispatcher.HasShutdownFinished)
                        {
                            _ = Dispatcher.BeginInvoke(() =>
                            {
                                if (MainWindow is MainWindow mw)
                                    mw.RestoreMainWindow();
                            });
                        }
                    }
                }
                catch (OperationCanceledException)
                {
                    break;
                }
                catch
                {
                    // Brief pause before retrying pipe listener on transient errors
                    try { await Task.Delay(250, token); } catch { break; }
                }
            }
        }, token);
    }

    protected override void OnExit(ExitEventArgs e)
    {
        try { _pipeCts?.Cancel(); } catch { }
        try { _pipeCts?.Dispose(); } catch { }

        if (_singleInstanceMutex != null)
        {
            try { _singleInstanceMutex.ReleaseMutex(); } catch { }
            try { _singleInstanceMutex.Dispose(); } catch { }
            _singleInstanceMutex = null;
        }

        base.OnExit(e);
    }
}
