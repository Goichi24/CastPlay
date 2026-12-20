using System.Diagnostics;
using System.IO;
using System.Net;
using System.Net.Sockets;
using System.Text.RegularExpressions;
using AirPlayReceiver.Models;

namespace AirPlayReceiver.Services;

public class UxPlayService : IDisposable
{
    private Process? _process;
    private readonly AirPlayMdnsBroadcaster _mdnsBroadcaster = new();
    private readonly object _lock = new();
    private readonly SemaphoreSlim _lifecycleGate = new(1, 1);
    private CancellationTokenSource? _sessionCts;
    private bool _intentionalStop;
    private bool _hasEnteredConnected;
    private volatile bool _uxplaySocketInitialized;
    private volatile bool _uxplayDnsSdRegistered;
    private volatile bool _uxplayDnsSdFailed;
    private AirPlaySettings? _activeSettings;
    private string? _activePhysicalMac;
    private StreamMode _activeStreamMode = StreamMode.VideoAndAudio;
    private string? _snapshotDirectory;
    private string? _metadataDirectory;
    private FileSystemWatcher? _metadataWatcher;
    private CancellationTokenSource? _metadataDebounceCts;
    private bool _isDisposed;

    public event Action<ReceiverState>? StateChanged;
    public event Action<string>? LogReceived;
    public event Action<string>? ConnectedDeviceChanged;
    public event Action<string>? MediaInfoChanged;
    public event Action<NowPlayingInfo?>? NowPlayingChanged;

    public bool IsRunning
    {
        get
        {
            lock (_lock)
            {
                return _process != null && !_process.HasExited;
            }
        }
    }

    public int? ProcessId
    {
        get
        {
            lock (_lock)
            {
                return _process != null && !_process.HasExited ? _process.Id : null;
            }
        }
    }

    public void Start(string uxplayExePath, AirPlaySettings settings, string? physicalMacAddress = null, string? localIpAddress = null, string? appDataFolder = null)
    {
        if (_isDisposed) return;

        _lifecycleGate.Wait();
        try
        {
            StopCore();

            // Ensure no stale / orphaned uxplay.exe processes hold ports 7000-7100
            if (KillAllLingeringUxPlayProcesses())
            {
                Thread.Sleep(250);
            }

            StartCore(uxplayExePath, settings, physicalMacAddress, localIpAddress, appDataFolder);
        }
        finally
        {
            _lifecycleGate.Release();
        }
    }

    public async Task StartAsync(string uxplayExePath, AirPlaySettings settings, string? physicalMacAddress = null, string? localIpAddress = null, string? appDataFolder = null)
    {
        if (_isDisposed) return;

        await _lifecycleGate.WaitAsync().ConfigureAwait(false);
        try
        {
            if (_isDisposed) return;

            await StopCoreAsync().ConfigureAwait(false);

            // Ensure no stale / orphaned uxplay.exe processes hold ports 7000-7100 without blocking UI thread
            bool killedAny = await Task.Run(() => KillAllLingeringUxPlayProcesses()).ConfigureAwait(false);
            if (killedAny)
            {
                await Task.Delay(250).ConfigureAwait(false);
            }

            // Run Disk I/O, Process.Start, and FileSystemWatcher initialization off the UI thread
            await Task.Run(() => StartCore(uxplayExePath, settings, physicalMacAddress, localIpAddress, appDataFolder)).ConfigureAwait(false);
        }
        finally
        {
            ReleaseLifecycleGateSafely();
        }
    }

    private void StartCore(string uxplayExePath, AirPlaySettings settings, string? physicalMacAddress, string? localIpAddress, string? appDataFolder)
    {
        if (!File.Exists(uxplayExePath))
        {
            EmitLog($"[ERROR] ไม่พบไฟล์ uxplay.exe ที่ {uxplayExePath}");
            StateChanged?.Invoke(ReceiverState.Error);
            return;
        }

        _intentionalStop = false;
        _hasEnteredConnected = false;
        _uxplaySocketInitialized = false;
        _uxplayDnsSdRegistered = false;
        _uxplayDnsSdFailed = false;
        _activeSettings = settings;
        _activePhysicalMac = physicalMacAddress;
        _activeStreamMode = settings.StreamMode;
        StateChanged?.Invoke(ReceiverState.Starting);

        string? snapshotDir = settings.StreamMode == StreamMode.AudioOnly ? null : PrepareSnapshotDirectory();
        // Prepare Now Playing metadata directory only in AudioOnly mode so mirroring is unaffected
        string? metadataDir = settings.StreamMode == StreamMode.AudioOnly ? PrepareMetadataDirectory() : null;
        var args = BuildArguments(settings, physicalMacAddress, localIpAddress, snapshotDir, metadataDir, appDataFolder);
        var exeDir = Path.GetDirectoryName(uxplayExePath) ?? AppContext.BaseDirectory;

        var psi = new ProcessStartInfo
        {
            FileName = uxplayExePath,
            Arguments = args,
            WorkingDirectory = exeDir,
            UseShellExecute = false,
            CreateNoWindow = true,
            RedirectStandardOutput = true,
            RedirectStandardError = true
        };

        // Ensure bundled GStreamer / DLL directories are discoverable
        ConfigureGStreamerEnvironment(psi, exeDir);

        EmitLog($"[START] {Path.GetFileName(uxplayExePath)} {args}");

        var proc = new Process
        {
            StartInfo = psi,
            EnableRaisingEvents = true
        };

        proc.OutputDataReceived += (_, e) =>
        {
            if (string.IsNullOrWhiteSpace(e.Data))
                return;

            lock (_lock)
            {
                if (!ReferenceEquals(_process, proc))
                    return;
            }

            HandleOutputLine(e.Data);
        };
        proc.ErrorDataReceived += (_, e) =>
        {
            if (string.IsNullOrWhiteSpace(e.Data))
                return;

            lock (_lock)
            {
                if (!ReferenceEquals(_process, proc))
                    return;
            }

            HandleOutputLine(e.Data);
        };
        proc.Exited += (_, _) =>
        {
            bool intentionalStop;
            lock (_lock)
            {
                // Ignore delayed Exited events from an older process that was already replaced
                if (!ReferenceEquals(_process, proc))
                    return;

                intentionalStop = _intentionalStop;
                _process = null;
            }

            int exitCode = -1;
            try { exitCode = proc.ExitCode; } catch { }
            EmitLog($"[EXIT] UxPlay หยุดทำงาน (Exit code: {exitCode})");
            _mdnsBroadcaster.Stop();
            StopMetadataWatcher();
            ConnectedDeviceChanged?.Invoke(string.Empty);
            MediaInfoChanged?.Invoke(string.Empty);
            NowPlayingChanged?.Invoke(null);

            if (!intentionalStop && exitCode != 0)
                StateChanged?.Invoke(ReceiverState.Error);
            else
                StateChanged?.Invoke(ReceiverState.Stopped);
        };

        CancellationToken sessionToken;
        lock (_lock)
        {
            _process = proc;
            _sessionCts?.Cancel();
            _sessionCts?.Dispose();
            _sessionCts = new CancellationTokenSource();
            sessionToken = _sessionCts.Token;
        }

        try
        {
            proc.Start();
            proc.BeginOutputReadLine();
            proc.BeginErrorReadLine();
            if (!string.IsNullOrWhiteSpace(metadataDir))
                StartMetadataWatcher(metadataDir);

            // Background watcher to brand uxplay.exe's Windows Volume Mixer session
            // as "CastPlay" with Assets\app.ico as soon as WASAPI2 creates it.
            // Once branded, back off polling from 1.5s to 25s to minimize idle COM wakeups.
            var pid = proc.Id;
            _ = Task.Run(async () =>
            {
                var iconPath = AudioSessionBrandingService.GetAppIconPath();
                bool isBranded = false;
                while (!sessionToken.IsCancellationRequested)
                {
                    try
                    {
                        await Task.Delay(isBranded ? 25000 : 1500, sessionToken).ConfigureAwait(false);
                        if (ProcessId != pid)
                            break;

                        if (AudioSessionBrandingService.ApplyBrandingForProcess(pid, "CastPlay", iconPath))
                            isBranded = true;
                    }
                    catch (OperationCanceledException)
                    {
                        break;
                    }
                    catch
                    {
                        // Ignore transient errors
                    }
                }
            }, sessionToken);

            // UxPlay 1.74 has built-in Windows DNS-SD (lib/mdnsd) advertising with its genuine Ed25519
            // public key (pk) and exact TXT records. Initializing both H.264 & H.265 renderers can take
            // ~3-4.5s, so wait up to 6s for UxPlay to report readiness before deciding whether Fallback is needed.
            _ = Task.Run(async () =>
            {
                const int maxWaitMs = 6000;
                const int pollStepMs = 250;
                int waited = 0;

                while (waited < maxWaitMs)
                {
                    try
                    {
                        await Task.Delay(pollStepMs, sessionToken).ConfigureAwait(false);
                    }
                    catch (OperationCanceledException)
                    {
                        return;
                    }

                    waited += pollStepMs;

                    if (!IsRunning || ProcessId != proc.Id)
                        return;

                    if (_uxplayDnsSdFailed || _uxplayDnsSdRegistered || _uxplaySocketInitialized)
                        break;
                }

                if (IsRunning && ProcessId == proc.Id && !_hasEnteredConnected)
                {
                    bool uxplayNativeMdnsOk = !_uxplayDnsSdFailed && (_uxplayDnsSdRegistered || _uxplaySocketInitialized);
                    if (!uxplayNativeMdnsOk)
                    {
                        TryStartFallbackMdnsBroadcaster(settings, physicalMacAddress, reason: "UxPlay built-in DNS-SD ไม่ตอบสนอง");
                    }
                    else
                    {
                        EmitLog("[mDNS] ใช้ระบบ DNS-SD ในตัวของ UxPlay 1.74 โดยตรง (ไม่เปิด C# mDNS ซ้อนเพื่อป้องกัน TXT Record ชนกัน)");
                    }

                    EmitLog($"[READY] CastPlay \"{settings.DeviceName}\" พร้อมรับการเชื่อมต่อจาก iPhone / iPad แล้ว");
                    StateChanged?.Invoke(ReceiverState.WaitingForDevice);
                }
            }, sessionToken);
        }
        catch (Exception ex)
        {
            lock (_lock)
            {
                if (ReferenceEquals(_process, proc))
                    _process = null;
            }
            try { proc.Dispose(); } catch { }
            EmitLog($"[ERROR] ไม่สามารถเริ่มการทำงานของ UxPlay ได้: {ex.Message}");
            StateChanged?.Invoke(ReceiverState.Error);
        }
    }

    private void TryStartFallbackMdnsBroadcaster(AirPlaySettings? settings, string? physicalMacAddress, string reason)
    {
        if (settings == null || !settings.UseFixedPorts || _mdnsBroadcaster.IsRunning)
            return;

        EmitLog($"[mDNS FALLBACK] {reason} — เปิดใช้งาน C# mDNS Broadcaster สำรอง");
        _mdnsBroadcaster.Start(
            deviceName: settings.DeviceName,
            macAddress: physicalMacAddress ?? string.Empty,
            airPlayPort: 7001,
            streamMode: settings.StreamMode,
            enableHevc: settings.EnableHevc,
            enablePin: settings.EnablePinProtection,
            rememberTrustedDevices: settings.RememberTrustedDevices,
            log: EmitLog);
    }

    public async Task StopAsync()
    {
        if (_isDisposed) return;

        await _lifecycleGate.WaitAsync().ConfigureAwait(false);
        try
        {
            if (_isDisposed) return;
            await StopCoreAsync().ConfigureAwait(false);
        }
        finally
        {
            ReleaseLifecycleGateSafely();
        }
    }

    private async Task StopCoreAsync()
    {
        // Offload all blocking socket/process/disk teardown so even an uncontended await never blocks UI thread
        await Task.Run(async () =>
        {
            _mdnsBroadcaster.Stop();
            StopMetadataWatcher();

            Process? procToKill;
            lock (_lock)
            {
                _intentionalStop = true;
                _sessionCts?.Cancel();
                _sessionCts?.Dispose();
                _sessionCts = null;
                procToKill = _process;
                _process = null;
            }

            if (procToKill != null)
            {
                try
                {
                    if (!procToKill.HasExited)
                    {
                        procToKill.Kill(entireProcessTree: true);
                        using var waitCts = new CancellationTokenSource(2000);
                        try
                        {
                            await procToKill.WaitForExitAsync(waitCts.Token).ConfigureAwait(false);
                        }
                        catch (OperationCanceledException)
                        {
                            // Timed out waiting for exit
                        }
                    }
                }
                catch
                {
                    // Ignore
                }
                finally
                {
                    procToKill.Dispose();
                }
            }

            KillAllLingeringUxPlayProcesses(waitForExitMs: 1000);
            CleanupSnapshotDirectory();
            CleanupMetadataDirectory();
        }).ConfigureAwait(false);

        ConnectedDeviceChanged?.Invoke(string.Empty);
        MediaInfoChanged?.Invoke(string.Empty);
        NowPlayingChanged?.Invoke(null);
        StateChanged?.Invoke(ReceiverState.Stopped);
    }

    public void Stop()
    {
        StopWithTimeout(1500);
    }

    /// <summary>
    /// Stops UxPlay synchronously with a strict timeout so closing the application from the UI thread
    /// can never deadlock on _lifecycleGate or hang waiting on WaitForExit.
    /// </summary>
    public void StopWithTimeout(int timeoutMs = 1500)
    {
        if (_isDisposed) return;

        bool acquired = false;
        try
        {
            acquired = _lifecycleGate.Wait(timeoutMs);
        }
        catch (ObjectDisposedException)
        {
            return;
        }

        if (acquired)
        {
            try
            {
                StopCore(waitForExitMs: Math.Min(400, Math.Max(100, timeoutMs / 3)));
            }
            finally
            {
                ReleaseLifecycleGateSafely();
            }
        }
        else
        {
            // Another async lifecycle operation holds the gate: perform immediate best-effort non-blocking kill
            StopBestEffortNonBlocking();
        }
    }

    private void StopBestEffortNonBlocking()
    {
        try { _mdnsBroadcaster.Stop(); } catch { }
        try { StopMetadataWatcher(); } catch { }

        Process? procToKill;
        lock (_lock)
        {
            _intentionalStop = true;
            try { _sessionCts?.Cancel(); } catch { }
            try { _sessionCts?.Dispose(); } catch { }
            _sessionCts = null;
            procToKill = _process;
            _process = null;
        }

        if (procToKill != null)
        {
            try
            {
                if (!procToKill.HasExited)
                    procToKill.Kill(entireProcessTree: true);
            }
            catch { }
            finally
            {
                try { procToKill.Dispose(); } catch { }
            }
        }

        _ = Task.Run(() =>
        {
            KillAllLingeringUxPlayProcesses(waitForExitMs: 300);
            CleanupSnapshotDirectory();
            CleanupMetadataDirectory();
        });
    }

    private void StopCore(int waitForExitMs = 500)
    {
        _mdnsBroadcaster.Stop();
        StopMetadataWatcher();

        Process? procToKill;
        lock (_lock)
        {
            _intentionalStop = true;
            _sessionCts?.Cancel();
            _sessionCts?.Dispose();
            _sessionCts = null;
            procToKill = _process;
            _process = null;
        }

        if (procToKill != null)
        {
            try
            {
                if (!procToKill.HasExited)
                {
                    procToKill.Kill(entireProcessTree: true);
                    if (waitForExitMs > 0)
                        procToKill.WaitForExit(waitForExitMs);
                }
            }
            catch
            {
                // Ignore
            }
            finally
            {
                procToKill.Dispose();
            }
        }

        KillAllLingeringUxPlayProcesses(waitForExitMs: Math.Min(300, waitForExitMs));
        CleanupSnapshotDirectory();
        CleanupMetadataDirectory();

        ConnectedDeviceChanged?.Invoke(string.Empty);
        MediaInfoChanged?.Invoke(string.Empty);
        NowPlayingChanged?.Invoke(null);
        StateChanged?.Invoke(ReceiverState.Stopped);
    }

    private void ReleaseLifecycleGateSafely()
    {
        try
        {
            _lifecycleGate.Release();
        }
        catch (ObjectDisposedException)
        {
            // Already disposed during shutdown
        }
    }

    private bool KillAllLingeringUxPlayProcesses(int waitForExitMs = 1000)
    {
        bool killedAny = false;
        try
        {
            foreach (var p in Process.GetProcessesByName("uxplay"))
            {
                try
                {
                    if (!p.HasExited)
                    {
                        p.Kill(entireProcessTree: true);
                        if (waitForExitMs > 0)
                            p.WaitForExit(waitForExitMs);
                        killedAny = true;
                    }
                }
                catch
                {
                    // Ignore already-exited or inaccessible processes
                }
                finally
                {
                    p.Dispose();
                }
            }
        }
        catch
        {
            // Ignore enumeration errors
        }

        if (killedAny)
            EmitLog("[CLEANUP] ปิดโปรเซส uxplay.exe ที่ค้างอยู่เรียบร้อยแล้ว");

        return killedAny;
    }

    private void TriggerImmediateAudioBranding()
    {
        var pid = ProcessId;
        if (pid == null)
            return;

        _ = Task.Run(async () =>
        {
            var iconPath = AudioSessionBrandingService.GetAppIconPath();
            for (int attempt = 0; attempt < 4; attempt++)
            {
                if (AudioSessionBrandingService.ApplyBrandingForProcess(pid.Value, "CastPlay", iconPath))
                    break;
                await Task.Delay(500);
            }
        });
    }

    /// <summary>
    /// Reads the latest complete native-resolution JPEG frame written by GStreamer's tee snapshot branch.
    /// Uses FileShare.ReadWrite and validates JPEG SOI/EOI markers so WPF never reads a partial/locked frame.
    /// </summary>
    public byte[]? TryReadLatestSnapshotBytes()
    {
        var dir = _snapshotDirectory;
        if (string.IsNullOrWhiteSpace(dir) || !Directory.Exists(dir))
            return null;

        for (int attempt = 0; attempt < 3; attempt++)
        {
            try
            {
                var files = new DirectoryInfo(dir)
                    .GetFiles("frame_*.jpg")
                    .OrderByDescending(f => f.LastWriteTimeUtc)
                    .ThenByDescending(f => f.Name, StringComparer.Ordinal)
                    .Take(3)
                    .ToList();

                foreach (var file in files)
                {
                    if (file.Length < 1024)
                        continue;

                    try
                    {
                        using var fs = new FileStream(
                            file.FullName,
                            FileMode.Open,
                            FileAccess.Read,
                            FileShare.ReadWrite | FileShare.Delete);

                        if (fs.Length < 1024)
                            continue;

                        var buffer = new byte[fs.Length];
                        int totalRead = 0;
                        while (totalRead < buffer.Length)
                        {
                            int n = fs.Read(buffer, totalRead, buffer.Length - totalRead);
                            if (n <= 0)
                                break;
                            totalRead += n;
                        }

                        if (totalRead < 1024)
                            continue;

                        // Verify valid JPEG SOI (FF D8) and EOI (FF D9) markers to skip any in-progress write
                        if (buffer[0] == 0xFF && buffer[1] == 0xD8 &&
                            buffer[totalRead - 2] == 0xFF && buffer[totalRead - 1] == 0xD9)
                        {
                            if (totalRead == buffer.Length)
                                return buffer;

                            var trimmed = new byte[totalRead];
                            Buffer.BlockCopy(buffer, 0, trimmed, 0, totalRead);
                            return trimmed;
                        }
                    }
                    catch (IOException)
                    {
                        // File may be mid-write by GStreamer; try next most recent frame
                    }
                }
            }
            catch
            {
                // Ignore transient directory enumeration errors
            }

            if (attempt < 2)
                Thread.Sleep(25);
        }

        return null;
    }

    /// <summary>
    /// Cleans up orphaned %TEMP%\CastPlay_Snapshots subdirectories left behind by force-kills or crashes.
    /// Runs safely only when no uxplay.exe instance is currently active.
    /// </summary>
    public static void CleanupOrphanedSnapshotDirectories()
    {
        try
        {
            var running = Process.GetProcessesByName("uxplay");
            bool anyRunning = running.Length > 0;
            foreach (var p in running) p.Dispose();
            if (anyRunning)
                return;

            var root = Path.Combine(Path.GetTempPath(), "CastPlay_Snapshots");
            if (!Directory.Exists(root))
                return;

            foreach (var subDir in Directory.GetDirectories(root))
            {
                try { Directory.Delete(subDir, recursive: true); } catch { }
            }
        }
        catch
        {
            // Ignore cleanup errors
        }
    }

    /// <summary>
    /// Cleans up orphaned %TEMP%\CastPlay_Metadata subdirectories left behind by force-kills or crashes.
    /// Runs safely only when no uxplay.exe instance is currently active.
    /// </summary>
    public static void CleanupOrphanedMetadataDirectories()
    {
        try
        {
            var running = Process.GetProcessesByName("uxplay");
            bool anyRunning = running.Length > 0;
            foreach (var p in running) p.Dispose();
            if (anyRunning)
                return;

            var root = Path.Combine(Path.GetTempPath(), "CastPlay_Metadata");
            if (!Directory.Exists(root))
                return;

            foreach (var subDir in Directory.GetDirectories(root))
            {
                try { Directory.Delete(subDir, recursive: true); } catch { }
            }
        }
        catch
        {
            // Ignore cleanup errors
        }
    }

    /// <summary>
    /// Returns the Recordings output directory (Videos\CastPlay, falling back to Downloads\CastPlay).
    /// </summary>
    public static string GetRecordingsFolderPath()
    {
        var videos = Environment.GetFolderPath(Environment.SpecialFolder.MyVideos);
        var baseDir = !string.IsNullOrWhiteSpace(videos) && Directory.Exists(videos)
            ? videos
            : Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile), "Downloads");

        var target = Path.Combine(baseDir, "CastPlay");
        try { Directory.CreateDirectory(target); } catch { }
        return target;
    }

    private string? PrepareMetadataDirectory()
    {
        CleanupMetadataDirectory();
        try
        {
            var dir = Path.Combine(Path.GetTempPath(), "CastPlay_Metadata", Guid.NewGuid().ToString("N")[..8]);
            Directory.CreateDirectory(dir);
            _metadataDirectory = dir;
            return dir;
        }
        catch
        {
            _metadataDirectory = null;
            return null;
        }
    }

    private void StartMetadataWatcher(string? metadataDir)
    {
        StopMetadataWatcher();
        if (string.IsNullOrWhiteSpace(metadataDir) || !Directory.Exists(metadataDir))
            return;

        try
        {
            var watcher = new FileSystemWatcher(metadataDir)
            {
                NotifyFilter = NotifyFilters.LastWrite | NotifyFilters.FileName | NotifyFilters.Size | NotifyFilters.CreationTime,
                IncludeSubdirectories = false,
                EnableRaisingEvents = true
            };

            FileSystemEventHandler onChanged = (_, _) => ScheduleMetadataRead();
            RenamedEventHandler onRenamed = (_, _) => ScheduleMetadataRead();

            watcher.Changed += onChanged;
            watcher.Created += onChanged;
            watcher.Renamed += onRenamed;

            _metadataWatcher = watcher;
        }
        catch
        {
            // Ignore watcher init errors
        }
    }

    private void StopMetadataWatcher()
    {
        try
        {
            _metadataDebounceCts?.Cancel();
            _metadataDebounceCts?.Dispose();
            _metadataDebounceCts = null;
        }
        catch { }

        if (_metadataWatcher != null)
        {
            try
            {
                _metadataWatcher.EnableRaisingEvents = false;
                _metadataWatcher.Dispose();
            }
            catch { }
            _metadataWatcher = null;
        }
    }

    private void ScheduleMetadataRead()
    {
        CancellationToken token;
        lock (_lock)
        {
            _metadataDebounceCts?.Cancel();
            _metadataDebounceCts?.Dispose();
            _metadataDebounceCts = new CancellationTokenSource();
            token = _metadataDebounceCts.Token;
        }

        _ = Task.Run(async () =>
        {
            try
            {
                await Task.Delay(180, token);
                if (token.IsCancellationRequested)
                    return;

                var info = TryReadCurrentNowPlaying();
                if (info != null && info.HasAnyMetadata)
                {
                    NowPlayingChanged?.Invoke(info);
                }
            }
            catch (OperationCanceledException)
            {
                // Debounced
            }
            catch
            {
                // Ignore transient metadata read errors
            }
        }, token);
    }

    private NowPlayingInfo? TryReadCurrentNowPlaying()
    {
        var dir = _metadataDirectory;
        if (string.IsNullOrWhiteSpace(dir) || !Directory.Exists(dir))
            return null;

        string title = string.Empty;
        string artist = string.Empty;
        string album = string.Empty;
        byte[]? coverArtBytes = null;

        var mdPath = Path.Combine(dir, "metadata.txt");
        if (File.Exists(mdPath))
        {
            for (int attempt = 0; attempt < 3; attempt++)
            {
                try
                {
                    using var fs = new FileStream(mdPath, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete);
                    using var reader = new StreamReader(fs);
                    string? line;
                    while ((line = reader.ReadLine()) != null)
                    {
                        if (line.StartsWith("Title: ", StringComparison.OrdinalIgnoreCase))
                            title = line["Title: ".Length..].Trim();
                        else if (line.StartsWith("Artist: ", StringComparison.OrdinalIgnoreCase))
                            artist = line["Artist: ".Length..].Trim();
                        else if (line.StartsWith("Album: ", StringComparison.OrdinalIgnoreCase))
                            album = line["Album: ".Length..].Trim();
                    }
                    break;
                }
                catch (IOException)
                {
                    Thread.Sleep(30);
                }
                catch
                {
                    break;
                }
            }
        }

        var caPath = Path.Combine(dir, "coverart.jpg");
        if (File.Exists(caPath))
        {
            for (int attempt = 0; attempt < 3; attempt++)
            {
                try
                {
                    using var fs = new FileStream(caPath, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete);
                    if (fs.Length > 128)
                    {
                        using var ms = new MemoryStream((int)fs.Length);
                        fs.CopyTo(ms);
                        coverArtBytes = ms.ToArray();
                    }
                    break;
                }
                catch (IOException)
                {
                    Thread.Sleep(30);
                }
                catch
                {
                    break;
                }
            }
        }

        return new NowPlayingInfo
        {
            Title = title,
            Artist = artist,
            Album = album,
            CoverArtBytes = coverArtBytes
        };
    }

    private void ClearMetadataFiles()
    {
        var dir = _metadataDirectory;
        if (string.IsNullOrWhiteSpace(dir) || !Directory.Exists(dir))
            return;

        try
        {
            foreach (var file in Directory.GetFiles(dir))
            {
                try { File.Delete(file); } catch { }
            }
        }
        catch { }
    }

    private void CleanupMetadataDirectory()
    {
        var dir = _metadataDirectory;
        _metadataDirectory = null;
        if (string.IsNullOrWhiteSpace(dir))
            return;

        try
        {
            if (Directory.Exists(dir))
                Directory.Delete(dir, recursive: true);
        }
        catch
        {
            // Ignore locked temp files on exit
        }
    }

    private string? PrepareSnapshotDirectory()
    {
        CleanupSnapshotDirectory();
        try
        {
            var dir = Path.Combine(Path.GetTempPath(), "CastPlay_Snapshots", Guid.NewGuid().ToString("N")[..8]);
            Directory.CreateDirectory(dir);
            _snapshotDirectory = dir;
            return dir;
        }
        catch
        {
            _snapshotDirectory = null;
            return null;
        }
    }

    private void ClearSnapshotFiles()
    {
        var dir = _snapshotDirectory;
        if (string.IsNullOrWhiteSpace(dir) || !Directory.Exists(dir))
            return;

        try
        {
            foreach (var file in Directory.GetFiles(dir, "frame_*.jpg"))
            {
                try { File.Delete(file); } catch { }
            }
        }
        catch { }
    }

    private void CleanupSnapshotDirectory()
    {
        var dir = _snapshotDirectory;
        _snapshotDirectory = null;
        if (string.IsNullOrWhiteSpace(dir))
            return;

        try
        {
            if (Directory.Exists(dir))
                Directory.Delete(dir, recursive: true);
        }
        catch
        {
            // Ignore locked temp files on exit
        }
    }

    private static string BuildArguments(
        AirPlaySettings settings,
        string? physicalMacAddress,
        string? localIpAddress,
        string? snapshotDirectory,
        string? metadataDirectory,
        string? appDataFolder)
    {
        var args = new List<string>();

        var name = string.IsNullOrWhiteSpace(settings.DeviceName)
            ? $"{Environment.MachineName} TV"
            : settings.DeviceName.Replace("\"", "").Trim();

        args.Add($"-n \"{name}\"");
        args.Add("-nh");

        // Direct UxPlay 1.74's internal lib/mdnsd to advertise on the real physical LAN/Wi-Fi IPv4 adapter
        // instead of VPN/virtual adapters (e.g., Radmin VPN, Tailscale, WSL). TCP still listens on 0.0.0.0.
        if (IsValidLanIpv4(localIpAddress, out var lanIp))
            args.Add($"-i {lanIp}");

        if (!string.IsNullOrWhiteSpace(physicalMacAddress))
            args.Add($"-m {physicalMacAddress}");

        // FEAT-02: 4-Digit Access PIN Protection (0001-9999 only, never 0000)
        if (settings.EnablePinProtection)
        {
            var validPin = AirPlaySettings.NormalizePin(settings.AccessPin);
            if (settings.RememberTrustedDevices && !string.IsNullOrWhiteSpace(appDataFolder))
            {
                var regPath = Path.Combine(appDataFolder, "trusted_clients.reg");
                args.Add($"-pin {validPin}");
                args.Add($"-reg \"{regPath}\"");
            }
            else
            {
                args.Add($"-pw {validPin}");
            }
        }

        // FEAT-03: Now Playing metadata & cover art — pass only in AudioOnly mode so mirroring is never affected
        if (settings.StreamMode == StreamMode.AudioOnly && !string.IsNullOrWhiteSpace(metadataDirectory))
        {
            var coverArtPath = Path.Combine(metadataDirectory, "coverart.jpg");
            var metadataPath = Path.Combine(metadataDirectory, "metadata.txt");
            args.Add($"-ca \"{coverArtPath}\"");
            args.Add($"-md \"{metadataPath}\"");
        }

        if (settings.SmoothBufferMode)
        {
            // Smooth TV / AirConnect-style mode: 150ms pre-buffer queue + 350ms WASAPI2 jitter cushion + 0.35s A/V sync
            args.Add("-as \"queue min-threshold-time=150000000 max-size-time=1000000000 max-size-buffers=0 max-size-bytes=0 ! wasapi2sink buffer-time=350000 latency-time=20000\"");
            args.Add("-al 0.35");
        }
        else
        {
            // FIX-AUDIO: Realtime mode — NEVER pass -vsync no (which forces wasapi2sink sync=false and causes audio stutter/overflow).
            // Use a 45ms pre-buffer queue + WASAPI2 low-latency mode with 0.12s audio latency.
            args.Add("-as \"queue min-threshold-time=45000000 max-size-time=500000000 max-size-buffers=0 max-size-bytes=0 ! wasapi2sink low-latency=true buffer-time=160000 latency-time=20000\"");
            args.Add("-al 0.12");
        }

        if (settings.StreamMode == StreamMode.AudioOnly)
        {
            // Disable video sink completely for Audio-Only AirPlay mode
            args.Add("-vs 0");
        }
        else
        {
            var res = string.IsNullOrWhiteSpace(settings.Resolution) ? "1920x1080" : settings.Resolution;
            var fps = settings.Fps is 30 or 60 ? settings.Fps : 60;
            args.Add($"-s {res}@{fps}");
            args.Add($"-fps {fps}");

            // FEAT-05: Zero-CPU Native MP4 Recording
            if (settings.EnableMp4Recording)
            {
                var recDir = GetRecordingsFolderPath();
                var recPrefix = Path.Combine(recDir, $"CastPlay_{DateTime.Now:yyyyMMdd_HHmmss}");
                args.Add($"-mp4 \"{recPrefix}\"");
            }

            // FEAT-04: Standard UxPlay rotation flags (-r R, -f I, -r L) so videoflip negotiates cleanly before videoscale & d3d11videosink
            switch (AirPlaySettings.NormalizeRotation(settings.VideoRotation))
            {
                case 90:
                    args.Add("-r R");
                    break;
                case 180:
                    args.Add("-f I");
                    break;
                case 270:
                    args.Add("-r L");
                    break;
            }

            string videoSinkArg = BuildVideoSinkArgument(snapshotDirectory);

            if (settings.EnableHevc)
                args.Add("-h265");

            // Use decodebin + videoconvert for maximum compatibility:
            // - decodebin auto-selects D3D11 GPU hardware decode (d3d11h264dec/d3d11h265dec) when supported
            //   and seamlessly falls back to software decode (avdec_h264/avdec_h265) when unavailable.
            // - videoconvert negotiates cleanly with UxPlay's built-in videoscale & videoflip (avoiding
            //   d3d11convert + videoscale Caps Negotiation errors on D3D11Memory).
            args.Add("-vd decodebin");
            args.Add("-vc videoconvert");
            args.Add($"-vs {videoSinkArg}");
        }

        if (settings.UseFixedPorts)
            args.Add("-p 7000");

        return string.Join(" ", args);
    }

    private static bool IsValidLanIpv4(string? ipText, out string normalizedIp)
    {
        normalizedIp = string.Empty;
        if (string.IsNullOrWhiteSpace(ipText))
            return false;

        if (!IPAddress.TryParse(ipText.Trim(), out var ip) ||
            ip.AddressFamily != AddressFamily.InterNetwork ||
            IPAddress.IsLoopback(ip))
        {
            return false;
        }

        // Skip APIPA link-local (169.254.x.x)
        var bytes = ip.GetAddressBytes();
        if (bytes.Length == 4 && bytes[0] == 169 && bytes[1] == 254)
            return false;

        normalizedIp = ip.ToString();
        return true;
    }

    private static string BuildVideoSinkArgument(string? snapshotDirectory)
    {
        const string sinkElement = "d3d11videosink";

        if (string.IsNullOrWhiteSpace(snapshotDirectory))
            return sinkElement;

        // GStreamer tee branch (system-memory compatible with decodebin ! videoconvert ! videoscale):
        //  - Prefix with `identity` because UxPlay 1.74 injects `name=<first>_h264` immediately after the first element in `-vs`.
        //  - Branch 1 (snapshot): leaky low-overhead native-res ring (max 1 fps, 2 rolling JPEGs at quality 92, sync=false async=false).
        //  - Branch 2 (display): Direct3D 11 video rendering via `d3d11videosink`.
        var gstLocation = snapshotDirectory.Replace('\\', '/').TrimEnd('/') + "/frame_%06d.jpg";
        return $"\"identity ! tee name=snaptee ! queue leaky=downstream max-size-buffers=1 max-size-bytes=0 max-size-time=0 ! videorate drop-only=true max-rate=1 ! videoconvert ! jpegenc quality=92 ! multifilesink location=\\\"{gstLocation}\\\" max-files=2 sync=false async=false snaptee. ! queue ! {sinkElement}\"";
    }

    private static void ConfigureGStreamerEnvironment(ProcessStartInfo psi, string exeDir)
    {
        var existingPath = Environment.GetEnvironmentVariable("PATH") ?? string.Empty;
        var pathParts = new List<string> { exeDir };

        // Common portable bundle layouts (uxplay-studio, uxplay-windows, uxplay-desktop, MSYS2)
        var parentDir = Directory.GetParent(exeDir)?.FullName;
        var candidateBinDirs = new[]
        {
            Path.Combine(exeDir, "bin"),
            Path.Combine(exeDir, "gstreamer", "bin"),
            parentDir != null ? Path.Combine(parentDir, "bin") : string.Empty,
            parentDir != null ? Path.Combine(parentDir, "gstreamer", "bin") : string.Empty
        };

        foreach (var dir in candidateBinDirs)
        {
            if (!string.IsNullOrEmpty(dir) && Directory.Exists(dir))
                pathParts.Add(dir);
        }

        psi.Environment["PATH"] = string.Join(Path.PathSeparator, pathParts) + Path.PathSeparator + existingPath;

        var candidatePluginDirs = new[]
        {
            Path.Combine(exeDir, "lib", "gstreamer-1.0"),
            Path.Combine(exeDir, "gstreamer-1.0"),
            Path.Combine(exeDir, "gstreamer", "lib", "gstreamer-1.0"),
            parentDir != null ? Path.Combine(parentDir, "lib", "gstreamer-1.0") : string.Empty,
            parentDir != null ? Path.Combine(parentDir, "gstreamer", "lib", "gstreamer-1.0") : string.Empty
        };

        foreach (var pluginDir in candidatePluginDirs)
        {
            if (!string.IsNullOrEmpty(pluginDir) && Directory.Exists(pluginDir))
            {
                psi.Environment["GST_PLUGIN_PATH"] = pluginDir;
                psi.Environment["GST_PLUGIN_SYSTEM_PATH"] = pluginDir;
                break;
            }
        }
    }

    private void HandleOutputLine(string line)
    {
        EmitLog(line);

        var lower = line.ToLowerInvariant();

        if (lower.Contains("register_dnssd") && (lower.Contains("advertised") || lower.Contains("registered")))
        {
            _uxplayDnsSdRegistered = true;
            if (!_uxplayDnsSdFailed && _mdnsBroadcaster.IsRunning)
                _mdnsBroadcaster.Stop();
            return;
        }

        if (lower.Contains("initialized server socket") || lower.Contains("listening on"))
        {
            _uxplaySocketInitialized = true;
            if (!_uxplayDnsSdFailed && _mdnsBroadcaster.IsRunning)
                _mdnsBroadcaster.Stop();
            // Ignore late-flushed startup lines if a device is already connected
            if (!_hasEnteredConnected)
                StateChanged?.Invoke(ReceiverState.WaitingForDevice);
            return;
        }

        if ((lower.Contains("dnssd") || lower.Contains("mdns")) &&
            (lower.Contains("error") || lower.Contains("fail") || lower.Contains("not running") || lower.Contains("unable")))
        {
            _uxplayDnsSdFailed = true;
            EmitLog("[HINT] ระบบ DNS-SD ในตัวของ UxPlay พบปัญหา — กำลังสลับใช้ C# mDNS Broadcaster สำรอง");
            TryStartFallbackMdnsBroadcaster(_activeSettings, _activePhysicalMac, reason: "พบข้อผิดพลาด DNS-SD จาก UxPlay");
            return;
        }

        // Detect device name if printed (ignore raw socket/port strings)
        var clientMatch = Regex.Match(line, @"Accepted\s+.*client\s+(.+)", RegexOptions.IgnoreCase);
        if (clientMatch.Success)
        {
            var raw = clientMatch.Groups[1].Value.Trim();
            ConnectedDeviceChanged?.Invoke(raw.Contains("socket", StringComparison.OrdinalIgnoreCase) ? "iPhone / iPad" : raw);
        }
        else if (lower.Contains("client ") && lower.Contains("connected"))
        {
            ConnectedDeviceChanged?.Invoke("iPhone / iPad");
        }

        // Detect genuine mirroring / video stream start only (never match broad "h264"/"h265"
        // which causes false positives on GStreamer startup & pipeline log messages).
        if (lower.Contains("raop_rtp_mirror starting") ||
            lower.Contains("starting mirroring") ||
            lower.Contains("begin video") ||
            lower.Contains("mirroring started"))
        {
            if (_activeStreamMode == StreamMode.VideoAndAudio)
            {
                _hasEnteredConnected = true;
                StateChanged?.Invoke(ReceiverState.ConnectedVideo);
                TriggerImmediateAudioBranding();
            }
            return;
        }

        // Ignore GStreamer startup pipeline/format banner lines when detecting audio stream start
        bool isStartupPipelineLine = lower.Contains("gstreamer ") || lower.StartsWith("audio format ");
        if (!isStartupPipelineLine &&
            (lower.Contains("raop_rtp_audio") ||
             lower.Contains("begin audio") ||
             lower.Contains("starting audio") ||
             lower.Contains("aac-eld") ||
             lower.Contains("aac-lc") ||
             lower.Contains("alac")))
        {
            if (_activeStreamMode == StreamMode.AudioOnly)
            {
                _hasEnteredConnected = true;
                StateChanged?.Invoke(ReceiverState.ConnectedAudio);
                TriggerImmediateAudioBranding();
            }
            else if (lower.Contains("aac-lc") || lower.Contains("alac"))
            {
                _hasEnteredConnected = true;
                StateChanged?.Invoke(ReceiverState.ConnectedAudio);
                TriggerImmediateAudioBranding();
            }
            return;
        }

        // Detect genuine mirror/client disconnect (avoid closing on transient RTSP TEARDOWN during handshake)
        if (lower.Contains("raop_rtp_mirror_stop") ||
            lower.Contains("client disconnected") ||
            lower.Contains("connection closed by peer"))
        {
            _hasEnteredConnected = false;
            ClearSnapshotFiles();
            ClearMetadataFiles();
            ConnectedDeviceChanged?.Invoke(string.Empty);
            MediaInfoChanged?.Invoke(string.Empty);
            NowPlayingChanged?.Invoke(null);
            if (IsRunning)
                StateChanged?.Invoke(ReceiverState.WaitingForDevice);
        }
    }

    private void EmitLog(string message)
    {
        LogReceived?.Invoke($"[{DateTime.Now:HH:mm:ss}] {message}");
    }

    public void Dispose()
    {
        if (_isDisposed) return;

        Stop();
        _isDisposed = true;
        _mdnsBroadcaster.Dispose();
        _lifecycleGate.Dispose();
        GC.SuppressFinalize(this);
    }
}
