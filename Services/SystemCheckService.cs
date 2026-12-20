using System.Diagnostics;
using System.IO;
using System.Net;
using System.Net.NetworkInformation;
using System.Net.Sockets;

namespace AirPlayReceiver.Services;

public record SystemDiagnostics(
    bool EngineFound,
    string EnginePath,
    bool BonjourInstalled,
    bool BonjourRunning,
    string LocalIpAddress,
    string NetworkInterfaceName,
    string PhysicalMacAddress);

public class SystemCheckService
{
    private readonly SettingsService _settingsService;

    public SystemCheckService(SettingsService settingsService)
    {
        _settingsService = settingsService;
    }

    public string? FindUxPlayExecutable(string? customPath = null)
    {
        if (!string.IsNullOrWhiteSpace(customPath) && File.Exists(customPath))
            return customPath;

        var candidates = new List<string>
        {
            Path.Combine(AppContext.BaseDirectory, "engine", "uxplay.exe"),
            Path.Combine(AppContext.BaseDirectory, "uxplay.exe"),
            Path.Combine(_settingsService.DefaultEngineFolder, "uxplay.exe")
        };

        foreach (var path in candidates)
        {
            if (File.Exists(path))
                return path;
        }

        // Recursive search inside local appdata engine folder and app engine folder
        foreach (var root in new[]
        {
            Path.Combine(AppContext.BaseDirectory, "engine"),
            _settingsService.DefaultEngineFolder
        })
        {
            if (Directory.Exists(root))
            {
                try
                {
                    var match = Directory.EnumerateFiles(root, "uxplay.exe", SearchOption.AllDirectories)
                        .FirstOrDefault();
                    if (!string.IsNullOrEmpty(match))
                        return match;
                }
                catch
                {
                    // Ignore inaccessible subdirectories
                }
            }
        }

        // Check PATH
        var pathEnv = Environment.GetEnvironmentVariable("PATH");
        if (!string.IsNullOrWhiteSpace(pathEnv))
        {
            foreach (var dir in pathEnv.Split(Path.PathSeparator, StringSplitOptions.RemoveEmptyEntries))
            {
                try
                {
                    var candidate = Path.Combine(dir.Trim(), "uxplay.exe");
                    if (File.Exists(candidate))
                        return candidate;
                }
                catch
                {
                    // Ignore malformed PATH entries
                }
            }
        }

        return null;
    }

    public SystemDiagnostics RunDiagnostics(string? customEnginePath = null)
    {
        var enginePath = FindUxPlayExecutable(customEnginePath);
        var (bonjourInstalled, bonjourRunning) = CheckBonjour();
        var (ip, nicName, mac) = GetPrimaryNetworkInfo();

        return new SystemDiagnostics(
            EngineFound: !string.IsNullOrEmpty(enginePath),
            EnginePath: enginePath ?? string.Empty,
            BonjourInstalled: bonjourInstalled,
            BonjourRunning: bonjourRunning,
            LocalIpAddress: ip,
            NetworkInterfaceName: nicName,
            PhysicalMacAddress: mac);
    }

    private static (bool Installed, bool Running) CheckBonjour()
    {
        bool dllExists = File.Exists(Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.System), "dnssd.dll"))
                         || File.Exists(@"C:\Program Files\Bonjour\mDNSResponder.exe")
                         || File.Exists(@"C:\Program Files (x86)\Bonjour\mDNSResponder.exe");

        bool serviceRunning = false;
        try
        {
            var procs = Process.GetProcessesByName("mDNSResponder");
            serviceRunning = procs.Length > 0;
            foreach (var p in procs) p.Dispose();
        }
        catch
        {
            // Ignore
        }

        return (dllExists || serviceRunning, serviceRunning);
    }

    public static bool IsVirtualOrVpnAdapter(NetworkInterface ni)
    {
        var combined = $"{ni.Name} {ni.Description}".ToLowerInvariant();
        string[] virtualKeywords =
        [
            "radmin", "vpn", "zerotier", "tailscale", "wireguard", "hamachi",
            "vmware", "virtualbox", "vbox", "hyper-v", "vethernet", "wsl",
            "tap-", "tun", "loopback", "bluetooth", "pseudo", "teredo"
        ];
        return virtualKeywords.Any(k => combined.Contains(k));
    }

    private static string FormatMacAddress(PhysicalAddress addr)
    {
        var bytes = addr.GetAddressBytes();
        if (bytes.Length != 6) return string.Empty;
        return string.Join(":", bytes.Select(b => b.ToString("X2")));
    }

    private static (string Ip, string InterfaceName, string MacAddress) GetPrimaryNetworkInfo()
    {
        try
        {
            var candidates = NetworkInterface.GetAllNetworkInterfaces()
                .Where(ni => ni.OperationalStatus == OperationalStatus.Up
                             && ni.NetworkInterfaceType is not NetworkInterfaceType.Loopback
                             and not NetworkInterfaceType.Tunnel)
                .OrderBy(ni => IsVirtualOrVpnAdapter(ni) ? 1 : 0)
                .ThenBy(ni => ni.GetIPProperties().GatewayAddresses.Count > 0 ? 0 : 1);

            foreach (var ni in candidates)
            {
                var props = ni.GetIPProperties();
                var ipv4 = props.UnicastAddresses
                    .FirstOrDefault(a =>
                    {
                        if (a.Address.AddressFamily != AddressFamily.InterNetwork || IPAddress.IsLoopback(a.Address))
                            return false;
                        var b = a.Address.GetAddressBytes();
                        return !(b.Length == 4 && b[0] == 169 && b[1] == 254);
                    });

                if (ipv4 != null)
                {
                    var mac = FormatMacAddress(ni.GetPhysicalAddress());
                    return (ipv4.Address.ToString(), ni.Name, mac);
                }
            }
        }
        catch
        {
            // Ignore
        }

        return ("ไม่พบการเชื่อมต่อเครือข่าย", "-", string.Empty);
    }

    public static async Task<bool> ConfigureFirewallRulesAsync(string? uxplayExePath = null, CancellationToken cancellationToken = default)
    {
        return await Task.Run(async () =>
        {
            try
            {
                var commands = new List<string>
                {
                    // Clean up legacy v1.1.x firewall rules if present
                    "netsh advfirewall firewall delete rule name=\"AirPlay Receiver TCP\" >nul 2>&1",
                    "netsh advfirewall firewall delete rule name=\"AirPlay Receiver UDP\" >nul 2>&1",
                    "netsh advfirewall firewall delete rule name=\"AirPlay Receiver mDNS\" >nul 2>&1",
                    "netsh advfirewall firewall delete rule name=\"AirPlay Receiver UxPlay\" >nul 2>&1",
                    "netsh advfirewall firewall delete rule name=\"AirPlay Receiver App\" >nul 2>&1",
                    // Replace current CastPlay firewall rules cleanly
                    "netsh advfirewall firewall delete rule name=\"CastPlay TCP\" >nul 2>&1",
                    "netsh advfirewall firewall delete rule name=\"CastPlay UDP\" >nul 2>&1",
                    "netsh advfirewall firewall delete rule name=\"CastPlay mDNS\" >nul 2>&1",
                    "netsh advfirewall firewall add rule name=\"CastPlay TCP\" dir=in action=allow protocol=TCP localport=7000-7005,7100 profile=any",
                    "netsh advfirewall firewall add rule name=\"CastPlay UDP\" dir=in action=allow protocol=UDP localport=6000-6005,7000-7005 profile=any",
                    "netsh advfirewall firewall add rule name=\"CastPlay mDNS\" dir=in action=allow protocol=UDP localport=5353 profile=any"
                };

                if (!string.IsNullOrWhiteSpace(uxplayExePath) && File.Exists(uxplayExePath))
                {
                    commands.Add("netsh advfirewall firewall delete rule name=\"CastPlay UxPlay\" >nul 2>&1");
                    commands.Add($"netsh advfirewall firewall add rule name=\"CastPlay UxPlay\" dir=in action=allow program=\"{uxplayExePath}\" profile=any enable=yes");
                }

                var selfExe = Environment.ProcessPath;
                if (!string.IsNullOrWhiteSpace(selfExe) && File.Exists(selfExe))
                {
                    commands.Add("netsh advfirewall firewall delete rule name=\"CastPlay App\" >nul 2>&1");
                    commands.Add($"netsh advfirewall firewall add rule name=\"CastPlay App\" dir=in action=allow program=\"{selfExe}\" profile=any enable=yes");
                }

                var psi = new ProcessStartInfo
                {
                    FileName = "cmd.exe",
                    Arguments = "/c " + string.Join(" & ", commands),
                    Verb = "runas",
                    UseShellExecute = true,
                    WindowStyle = ProcessWindowStyle.Hidden
                };

                using var proc = Process.Start(psi);
                if (proc == null)
                    return false;

                using var timeoutCts = CancellationTokenSource.CreateLinkedTokenSource(cancellationToken);
                timeoutCts.CancelAfter(TimeSpan.FromSeconds(30));
                try
                {
                    await proc.WaitForExitAsync(timeoutCts.Token);
                }
                catch (OperationCanceledException)
                {
                    return false;
                }

                return proc.ExitCode == 0;
            }
            catch
            {
                return false;
            }
        }, cancellationToken);
    }

    public static void OpenBonjourDownloadPage()
    {
        try
        {
            Process.Start(new ProcessStartInfo
            {
                FileName = "https://support.apple.com/en-us/106380",
                UseShellExecute = true
            });
        }
        catch
        {
            // Ignore
        }
    }
}
