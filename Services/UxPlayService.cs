using System.Diagnostics;
using System.IO;
using System.Text.RegularExpressions;
using AirPlayReceiver.Models;

namespace AirPlayReceiver.Services;

public class UxPlayService : IDisposable
{
    private Process? _process;
    private readonly AirPlayMdnsBroadcaster _mdnsBroadcaster = new();
    private readonly object _lock = new();
    private CancellationTokenSource? _sessionCts;
    private bool _intentionalStop;
    private bool _hasEnteredConnected;
    private StreamMode _activeStreamMode = StreamMode.VideoAndAudio;

    public event Action<ReceiverState>? StateChanged;
    public event Action<string>? LogReceived;
    public event Action<string>? ConnectedDeviceChanged;
    public event Action<string>? MediaInfoChanged;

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

    public void Start(string uxplayExePath, AirPlaySettings settings, string? physicalMacAddress = null, string? localIpAddress = null)
    {
        Stop();

        // Ensure no stale / orphaned uxplay.exe processes hold ports 7000-7100
        if (KillAllLingeringUxPlayProcesses())
        {
            Thread.Sleep(250);
        }

        if (!File.Exists(uxplayExePath))
        {
            EmitLog($"[ERROR] ไม่พบไฟล์ uxplay.exe ที่ {uxplayExePath}");
            StateChanged?.Invoke(ReceiverState.Error);
            return;
        }

        _intentionalStop = false;
        _hasEnteredConnected = false;
        _activeStreamMode = settings.StreamMode;
        StateChanged?.Invoke(ReceiverState.Starting);

        var args = BuildArguments(settings, physicalMacAddress, localIpAddress);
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
            if (!string.IsNullOrWhiteSpace(e.Data))
                HandleOutputLine(e.Data);
        };
        proc.ErrorDataReceived += (_, e) =>
        {
            if (!string.IsNullOrWhiteSpace(e.Data))
                HandleOutputLine(e.Data);
        };
        proc.Exited += (_, _) =>
        {
            int exitCode = -1;
            try { exitCode = proc.ExitCode; } catch { }
            EmitLog($"[EXIT] UxPlay หยุดทำงาน (Exit code: {exitCode})");
            ConnectedDeviceChanged?.Invoke(string.Empty);
            MediaInfoChanged?.Invoke(string.Empty);

            if (!_intentionalStop && exitCode != 0)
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

            // Background watcher to brand uxplay.exe's Windows Volume Mixer session
            // as "AirPlay Receiver" with Assets\app.ico as soon as WASAPI2 creates it.
            var pid = proc.Id;
            _ = Task.Run(async () =>
            {
                var iconPath = AudioSessionBrandingService.GetAppIconPath();
                while (!sessionToken.IsCancellationRequested)
                {
                    try
                    {
                        await Task.Delay(1500, sessionToken);
                        if (ProcessId != pid)
                            break;

                        AudioSessionBrandingService.ApplyBrandingForProcess(pid, "AirPlay Receiver", iconPath);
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

            // UxPlay's C stdout is block-buffered when redirected on Windows;
            // start our built-in pure C# mDNS broadcaster on the real LAN/Wi-Fi adapter
            // and transition to WaitingForDevice once UxPlay is up.
            _ = Task.Run(async () =>
            {
                try
                {
                    await Task.Delay(1200, sessionToken);
                }
                catch (OperationCanceledException)
                {
                    return;
                }

                if (IsRunning && ProcessId == proc.Id && !_hasEnteredConnected)
                {
                    if (settings.UseFixedPorts)
                    {
                        _mdnsBroadcaster.Start(
                            deviceName: settings.DeviceName,
                            macAddress: physicalMacAddress ?? string.Empty,
                            airPlayPort: 7001,
                            streamMode: settings.StreamMode,
                            log: EmitLog);
                    }

                    EmitLog($"[READY] AirPlay Receiver \"{settings.DeviceName}\" พร้อมรับการเชื่อมต่อจาก iPhone / iPad แล้ว");
                    StateChanged?.Invoke(ReceiverState.WaitingForDevice);
                }
            }, sessionToken);
        }
        catch (Exception ex)
        {
            EmitLog($"[ERROR] ไม่สามารถเริ่มการทำงานของ UxPlay ได้: {ex.Message}");
            StateChanged?.Invoke(ReceiverState.Error);
        }
    }

    public void Stop()
    {
        _mdnsBroadcaster.Stop();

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
                    procToKill.WaitForExit(3000);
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

        KillAllLingeringUxPlayProcesses();

        ConnectedDeviceChanged?.Invoke(string.Empty);
        MediaInfoChanged?.Invoke(string.Empty);
        StateChanged?.Invoke(ReceiverState.Stopped);
    }

    private bool KillAllLingeringUxPlayProcesses()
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
                        p.WaitForExit(2000);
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
                if (AudioSessionBrandingService.ApplyBrandingForProcess(pid.Value, "AirPlay Receiver", iconPath))
                    break;
                await Task.Delay(500);
            }
        });
    }

    private static string BuildArguments(AirPlaySettings settings, string? physicalMacAddress, string? localIpAddress)
    {
        var args = new List<string>();

        var name = string.IsNullOrWhiteSpace(settings.DeviceName)
            ? $"{Environment.MachineName} TV"
            : settings.DeviceName.Replace("\"", "").Trim();

        args.Add($"-n \"{name}\"");
        args.Add("-nh");

        if (!string.IsNullOrWhiteSpace(localIpAddress) && System.Net.IPAddress.TryParse(localIpAddress, out _))
            args.Add($"-i {localIpAddress}");

        if (!string.IsNullOrWhiteSpace(physicalMacAddress))
            args.Add($"-m {physicalMacAddress}");

        if (settings.SmoothBufferMode)
        {
            // Smooth TV / AirConnect-style mode: 150ms pre-buffer queue + 350ms WASAPI2 jitter cushion + 0.35s A/V sync
            args.Add("-as \"queue min-threshold-time=150000000 max-size-time=1000000000 max-size-buffers=0 max-size-bytes=0 ! wasapi2sink buffer-time=350000 latency-time=20000\"");
            args.Add("-al 0.35");
        }
        else
        {
            // Ultra-low-latency Realtime mode (for gaming / instant touch response)
            args.Add("-as \"wasapi2sink buffer-time=80000 latency-time=10000\"");
            args.Add("-al 0.10");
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

            if (!settings.SmoothBufferMode)
                args.Add("-vsync no");

            if (settings.EnableHevc)
            {
                args.Add("-h265");
                args.Add("-vs d3d11videosink");
            }
            else
            {
                // 100% GPU hardware-accelerated Direct3D 11 H.264 pipeline
                args.Add("-vd d3d11h264dec");
                args.Add("-vc d3d11convert");
                args.Add("-vs d3d11videosink");
            }
        }

        if (settings.UseFixedPorts)
            args.Add("-p 7000");

        return string.Join(" ", args);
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

        if (lower.Contains("initialized server socket") || lower.Contains("listening on"))
        {
            // Ignore late-flushed startup lines if a device is already connected
            if (!_hasEnteredConnected)
                StateChanged?.Invoke(ReceiverState.WaitingForDevice);
            return;
        }

        if (lower.Contains("dnssd") && (lower.Contains("error") || lower.Contains("fail") || lower.Contains("not running")))
        {
            EmitLog("[HINT] กรุณาตรวจสอบว่าติดตั้งและเปิดใช้งาน Apple Bonjour Service แล้ว");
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

        // Detect mirroring / video stream start
        if (lower.Contains("raop_rtp_mirror starting") ||
            lower.Contains("starting mirroring") ||
            lower.Contains("video_codec") ||
            lower.Contains("h264") ||
            lower.Contains("h265"))
        {
            if (_activeStreamMode == StreamMode.VideoAndAudio)
            {
                _hasEnteredConnected = true;
                StateChanged?.Invoke(ReceiverState.ConnectedVideo);
                TriggerImmediateAudioBranding();
            }
            return;
        }

        // Detect audio stream start
        if (lower.Contains("raop_rtp_audio") ||
            lower.Contains("audio format") ||
            lower.Contains("aac-eld") ||
            lower.Contains("aac-lc") ||
            lower.Contains("alac"))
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
            ConnectedDeviceChanged?.Invoke(string.Empty);
            MediaInfoChanged?.Invoke(string.Empty);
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
        Stop();
        _mdnsBroadcaster.Dispose();
        GC.SuppressFinalize(this);
    }
}
