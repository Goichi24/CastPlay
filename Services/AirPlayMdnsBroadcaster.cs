using System.Net;
using System.Net.NetworkInformation;
using System.Net.Sockets;
using AirPlayReceiver.Models;
using Makaretu.Dns;

namespace AirPlayReceiver.Services;

/// <summary>
/// Built-in pure C# mDNS / DNS-SD broadcaster for AirPlay (_airplay._tcp and _raop._tcp).
/// Binds strictly to real physical LAN/Wi-Fi adapters (ignoring VPN/virtual adapters)
/// so iPhone and iPad discover this PC immediately without needing Apple Bonjour installed.
/// Includes periodic re-announce every 25 seconds so iOS devices always discover the receiver
/// even after Wi-Fi toggles or settings changes.
/// </summary>
public sealed class AirPlayMdnsBroadcaster : IDisposable
{
    private const int ReannounceIntervalMs = 25_000;

    private MulticastService? _mdns;
    private ServiceDiscovery? _serviceDiscovery;
    private readonly List<ServiceProfile> _profiles = new();
    private readonly object _lock = new();
    private Timer? _reannounceTimer;
    private List<IPAddress> _lastAddresses = new();

    private string _lastDeviceName = string.Empty;
    private string _lastMacAddress = string.Empty;
    private ushort _lastAirPlayPort = 7001;
    private StreamMode _lastStreamMode = StreamMode.VideoAndAudio;
    private Action<string>? _lastLog;

    public void Start(
        string deviceName,
        string macAddress,
        ushort airPlayPort,
        StreamMode streamMode,
        Action<string>? log = null)
    {
        Stop();

        _lastDeviceName = deviceName;
        _lastMacAddress = macAddress;
        _lastAirPlayPort = airPlayPort;
        _lastStreamMode = streamMode;
        _lastLog = log;

        StartInternal(deviceName, macAddress, airPlayPort, streamMode, log, isPeriodicRefresh: false);
    }

    private void StartInternal(
        string deviceName,
        string macAddress,
        ushort airPlayPort,
        StreamMode streamMode,
        Action<string>? log,
        bool isPeriodicRefresh)
    {
        var ipv4Addresses = GetPhysicalLanIpv4Addresses();

        if (ipv4Addresses.Count == 0)
        {
            log?.Invoke("[mDNS] ไม่พบ IPv4 ของการ์ด LAN/Wi-Fi จริง");
            return;
        }

        var cleanMac = string.IsNullOrWhiteSpace(macAddress) ? "50:EB:F6:2F:36:DD" : macAddress.ToUpperInvariant();
        var compactMac = cleanMac.Replace(":", "").Replace("-", "");
        var cleanName = string.IsNullOrWhiteSpace(deviceName) ? $"{Environment.MachineName} TV" : deviceName.Trim();

        lock (_lock)
        {
            try
            {
                _mdns = new MulticastService(nics => nics.Where(ni =>
                    ni.OperationalStatus == OperationalStatus.Up
                    && ni.NetworkInterfaceType is not NetworkInterfaceType.Loopback
                    and not NetworkInterfaceType.Tunnel
                    && !SystemCheckService.IsVirtualOrVpnAdapter(ni)));

                _mdns.UseIpv6 = false;
                _serviceDiscovery = new ServiceDiscovery(_mdns);
                _lastAddresses = ipv4Addresses;

                // 1. Advertise _airplay._tcp (Screen Mirroring + Video/Audio TV)
                if (streamMode == StreamMode.VideoAndAudio)
                {
                    var airplayProfile = new ServiceProfile(
                        instanceName: cleanName,
                        serviceName: "_airplay._tcp",
                        port: airPlayPort,
                        addresses: ipv4Addresses);

                    airplayProfile.AddProperty("deviceid", cleanMac);
                    airplayProfile.AddProperty("features", "0x527FFEE6");
                    airplayProfile.AddProperty("flags", "0x4");
                    airplayProfile.AddProperty("model", "AppleTV3,2");
                    airplayProfile.AddProperty("pi", "b08f5a79-db29-4384-b456-a4784d9e6055");
                    airplayProfile.AddProperty("pk", "b07727d6f6cd6e08b58ede525ec3cdeaa252ad9f683feb212ef8a205246554e7");
                    airplayProfile.AddProperty("srcvers", "220.68");
                    airplayProfile.AddProperty("vv", "2");

                    _profiles.Add(airplayProfile);
                    _serviceDiscovery.Advertise(airplayProfile);
                }

                // 2. Advertise _raop._tcp (AirPlay Audio / Mirroring RTSP endpoint)
                var raopInstance = $"{compactMac}@{cleanName}";
                var raopProfile = new ServiceProfile(
                    instanceName: raopInstance,
                    serviceName: "_raop._tcp",
                    port: airPlayPort,
                    addresses: ipv4Addresses);

                raopProfile.AddProperty("ch", "2");
                raopProfile.AddProperty("cn", "0,1,2,3");
                raopProfile.AddProperty("da", "true");
                raopProfile.AddProperty("et", "0,3,5");
                raopProfile.AddProperty("ft", streamMode == StreamMode.AudioOnly ? "0x4A7FFFF7" : "0x527FFEE6");
                raopProfile.AddProperty("md", "0,1,2");
                raopProfile.AddProperty("am", "AppleTV3,2");
                raopProfile.AddProperty("pk", "b07727d6f6cd6e08b58ede525ec3cdeaa252ad9f683feb212ef8a205246554e7");
                raopProfile.AddProperty("sf", "0x4");
                raopProfile.AddProperty("sr", "44100");
                raopProfile.AddProperty("ss", "16");
                raopProfile.AddProperty("sv", "false");
                raopProfile.AddProperty("tp", "UDP");
                raopProfile.AddProperty("vn", "65537");
                raopProfile.AddProperty("vs", "220.68");
                raopProfile.AddProperty("vv", "2");

                _profiles.Add(raopProfile);
                _serviceDiscovery.Advertise(raopProfile);

                _mdns.Start();

                foreach (var profile in _profiles)
                    _serviceDiscovery.Announce(profile);

                // RFC 6762 burst: send a quick second announce after 1.5s, then periodic re-announce every 25s
                _reannounceTimer?.Dispose();
                _reannounceTimer = new Timer(OnReannounceTimerTick, null, 1500, ReannounceIntervalMs);

                var prefix = isPeriodicRefresh ? "[mDNS REFRESH]" : "[mDNS]";
                log?.Invoke($"{prefix} ประกาศสัญญาณ AirPlay \"{cleanName}\" บน {string.Join(", ", ipv4Addresses)} พอร์ต {airPlayPort} แล้ว");
            }
            catch (Exception ex)
            {
                log?.Invoke($"[mDNS ERROR] ไม่สามารถเปิด mDNS Broadcaster ได้: {ex.Message}");
            }
        }
    }

    private void OnReannounceTimerTick(object? state)
    {
        bool needsRebuild = false;

        lock (_lock)
        {
            if (_serviceDiscovery == null || _mdns == null || _profiles.Count == 0)
                return;

            var currentIps = GetPhysicalLanIpv4Addresses();
            if (currentIps.Count == 0)
                return;

            // If real LAN/Wi-Fi IP addresses changed (e.g., Wi-Fi toggled or reconnected), rebuild cleanly
            if (!AddressListsEqual(currentIps, _lastAddresses))
            {
                needsRebuild = true;
            }
            else
            {
                foreach (var profile in _profiles)
                {
                    try
                    {
                        _serviceDiscovery.Announce(profile);
                    }
                    catch
                    {
                        // Ignore transient multicast send errors
                    }
                }
            }
        }

        if (needsRebuild)
        {
            StopInternal(stopTimer: false);
            StartInternal(_lastDeviceName, _lastMacAddress, _lastAirPlayPort, _lastStreamMode, _lastLog, isPeriodicRefresh: true);
        }
    }

    private static List<IPAddress> GetPhysicalLanIpv4Addresses()
    {
        return NetworkInterface.GetAllNetworkInterfaces()
            .Where(ni => ni.OperationalStatus == OperationalStatus.Up
                         && ni.NetworkInterfaceType is not NetworkInterfaceType.Loopback
                         and not NetworkInterfaceType.Tunnel
                         && !SystemCheckService.IsVirtualOrVpnAdapter(ni))
            .SelectMany(ni => ni.GetIPProperties().UnicastAddresses)
            .Where(a => a.Address.AddressFamily == AddressFamily.InterNetwork && !IPAddress.IsLoopback(a.Address))
            .Select(a => a.Address)
            .Distinct()
            .ToList();
    }

    private static bool AddressListsEqual(List<IPAddress> a, List<IPAddress> b)
    {
        if (a.Count != b.Count) return false;
        var setA = new HashSet<string>(a.Select(ip => ip.ToString()));
        return b.All(ip => setA.Contains(ip.ToString()));
    }

    public void Stop()
    {
        StopInternal(stopTimer: true);
    }

    private void StopInternal(bool stopTimer)
    {
        lock (_lock)
        {
            if (stopTimer)
            {
                try { _reannounceTimer?.Dispose(); } catch { }
                _reannounceTimer = null;
            }

            if (_serviceDiscovery != null)
            {
                foreach (var profile in _profiles)
                {
                    try { _serviceDiscovery.Unadvertise(profile); } catch { }
                }
                try { _serviceDiscovery.Dispose(); } catch { }
                _serviceDiscovery = null;
            }

            _profiles.Clear();

            if (_mdns != null)
            {
                try { _mdns.Stop(); } catch { }
                try { _mdns.Dispose(); } catch { }
                _mdns = null;
            }
        }
    }

    public void Dispose()
    {
        Stop();
    }
}
