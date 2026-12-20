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
    private bool _lastEnableHevc;
    private bool _lastEnablePin;
    private bool _lastRememberTrustedDevices = true;
    private Action<string>? _lastLog;

    public bool IsRunning
    {
        get
        {
            lock (_lock)
            {
                return _mdns != null && _profiles.Count > 0;
            }
        }
    }

    public void Start(
        string deviceName,
        string macAddress,
        ushort airPlayPort,
        StreamMode streamMode,
        bool enableHevc = false,
        bool enablePin = false,
        bool rememberTrustedDevices = true,
        Action<string>? log = null)
    {
        Stop();

        _lastDeviceName = deviceName;
        _lastMacAddress = macAddress;
        _lastAirPlayPort = airPlayPort;
        _lastStreamMode = streamMode;
        _lastEnableHevc = enableHevc;
        _lastEnablePin = enablePin;
        _lastRememberTrustedDevices = rememberTrustedDevices;
        _lastLog = log;

        StartInternal(deviceName, macAddress, airPlayPort, streamMode, enableHevc, enablePin, rememberTrustedDevices, log, isPeriodicRefresh: false);
    }

    private static string BuildVideoFeatureFlags(bool enablePin, bool rememberTrustedDevices, bool enableHevc)
    {
        // Per UxPlay 1.74 specification:
        // -pin mode (EnablePinProtection && RememberTrustedDevices) uses 0x5A7FFEE6.
        // -pw mode  (EnablePinProtection && !RememberTrustedDevices) and no-PIN mode use 0x527FFEE6.
        // -h265 appends ,0x400 (high 32-bit HEVC feature flag, matching UxPlay's 0x4005A7FFEE6 / 0x400527FFEE6).
        bool usePinRegistrationFlags = enablePin && rememberTrustedDevices;
        var baseFlags = usePinRegistrationFlags ? "0x5A7FFEE6" : "0x527FFEE6";
        return enableHevc ? $"{baseFlags},0x400" : baseFlags;
    }

    private void StartInternal(
        string deviceName,
        string macAddress,
        ushort airPlayPort,
        StreamMode streamMode,
        bool enableHevc,
        bool enablePin,
        bool rememberTrustedDevices,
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

                var videoFeatureFlags = BuildVideoFeatureFlags(enablePin, rememberTrustedDevices, enableHevc);

                // 1. Advertise _airplay._tcp (Screen Mirroring + Video/Audio TV)
                if (streamMode == StreamMode.VideoAndAudio)
                {
                    var airplayProfile = new ServiceProfile(
                        instanceName: cleanName,
                        serviceName: "_airplay._tcp",
                        port: airPlayPort,
                        addresses: ipv4Addresses);

                    airplayProfile.AddProperty("deviceid", cleanMac);
                    airplayProfile.AddProperty("features", videoFeatureFlags);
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
                raopProfile.AddProperty("ft", streamMode == StreamMode.AudioOnly ? "0x4A7FFFF7" : videoFeatureFlags);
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
            StartInternal(_lastDeviceName, _lastMacAddress, _lastAirPlayPort, _lastStreamMode, _lastEnableHevc, _lastEnablePin, _lastRememberTrustedDevices, _lastLog, isPeriodicRefresh: true);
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
            .Where(a =>
            {
                if (a.Address.AddressFamily != AddressFamily.InterNetwork || IPAddress.IsLoopback(a.Address))
                    return false;
                var b = a.Address.GetAddressBytes();
                return !(b.Length == 4 && b[0] == 169 && b[1] == 254);
            })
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
