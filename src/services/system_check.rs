use std::fs;
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};

use crate::models::{NetworkAdapterOption, SystemDiagnostics};
use crate::services::settings::SettingsService;

#[cfg(windows)]
use windows::{
    core::{w, PCWSTR},
    Win32::Foundation::{CloseHandle, ERROR_BUFFER_OVERFLOW},
    Win32::NetworkManagement::IpHelper::{
        GetAdaptersAddresses, GAA_FLAG_INCLUDE_GATEWAYS, IP_ADAPTER_ADDRESSES_LH,
    },
    Win32::NetworkManagement::Ndis::IfOperStatusUp,
    Win32::Networking::WinSock::{AF_INET, SOCKADDR_IN},
    Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    },
    Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject},
    Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW},
    Win32::UI::WindowsAndMessaging::SW_HIDE,
};

#[cfg(windows)]
use winreg::{
    enums::{HKEY_CURRENT_USER, KEY_READ},
    RegKey,
};

const IF_TYPE_SOFTWARE_LOOPBACK: u32 = 24;
const IF_TYPE_TUNNEL: u32 = 131;

/// Returns true when the adapter name/description matches a known VPN or virtual adapter.
pub fn is_virtual_or_vpn_adapter(name: &str, description: &str) -> bool {
    let combined = format!("{name} {description}").to_ascii_lowercase();
    const VIRTUAL_KEYWORDS: &[&str] = &[
        "radmin",
        "vpn",
        "zerotier",
        "tailscale",
        "wireguard",
        "hamachi",
        "vmware",
        "virtualbox",
        "vbox",
        "hyper-v",
        "vethernet",
        "wsl",
        "tap-",
        "tun",
        "loopback",
        "bluetooth",
        "pseudo",
        "teredo",
    ];
    VIRTUAL_KEYWORDS.iter().any(|k| combined.contains(k))
}

#[derive(Debug, Clone)]
struct AdapterInfo {
    name: String,
    is_virtual: bool,
    has_gateway: bool,
    ipv4s: Vec<Ipv4Addr>,
    mac: String,
}

#[cfg(windows)]
fn enumerate_up_adapters() -> Vec<AdapterInfo> {
    let mut results = Vec::new();
    unsafe {
        let mut buf_len: u32 = 16 * 1024;
        let mut buffer = vec![0u8; buf_len as usize];

        let mut ret = GetAdaptersAddresses(
            AF_INET.0 as u32,
            GAA_FLAG_INCLUDE_GATEWAYS,
            None,
            Some(buffer.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH),
            &mut buf_len,
        );

        if ret == ERROR_BUFFER_OVERFLOW.0 {
            buffer.resize(buf_len as usize, 0);
            ret = GetAdaptersAddresses(
                AF_INET.0 as u32,
                GAA_FLAG_INCLUDE_GATEWAYS,
                None,
                Some(buffer.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH),
                &mut buf_len,
            );
        }

        if ret != 0 {
            return results;
        }

        let mut current = buffer.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
        while !current.is_null() {
            let adapter = &*current;
            if adapter.OperStatus == IfOperStatusUp
                && adapter.IfType != IF_TYPE_SOFTWARE_LOOPBACK
                && adapter.IfType != IF_TYPE_TUNNEL
            {
                let name = adapter.FriendlyName.to_string().unwrap_or_default();
                let desc = adapter.Description.to_string().unwrap_or_default();
                let is_virtual = is_virtual_or_vpn_adapter(&name, &desc);
                let has_gateway = !adapter.FirstGatewayAddress.is_null();

                let mut ipv4s = Vec::new();
                let mut unicast = adapter.FirstUnicastAddress;
                while !unicast.is_null() {
                    let u = &*unicast;
                    let sa = u.Address.lpSockaddr;
                    if !sa.is_null() && (*sa).sa_family == AF_INET {
                        let sin = &*(sa as *const SOCKADDR_IN);
                        let raw = sin.sin_addr.S_un.S_addr.to_ne_bytes();
                        let ip = Ipv4Addr::new(raw[0], raw[1], raw[2], raw[3]);
                        if !ip.is_loopback()
                            && !(raw[0] == 169 && raw[1] == 254)
                            && !ipv4s.contains(&ip)
                        {
                            ipv4s.push(ip);
                        }
                    }
                    unicast = u.Next;
                }

                let mac = if adapter.PhysicalAddressLength == 6 {
                    let b = &adapter.PhysicalAddress[..6];
                    format!(
                        "{:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}",
                        b[0], b[1], b[2], b[3], b[4], b[5]
                    )
                } else {
                    String::new()
                };

                if !ipv4s.is_empty() {
                    results.push(AdapterInfo {
                        name,
                        is_virtual,
                        has_gateway,
                        ipv4s,
                        mac,
                    });
                }
            }
            current = adapter.Next;
        }
    }
    results
}

#[cfg(not(windows))]
fn enumerate_up_adapters() -> Vec<AdapterInfo> {
    Vec::new()
}

/// Returns true when at least one active (`Up`) virtual or VPN adapter (e.g. Radmin VPN,
/// Tailscale, WireGuard, Hyper-V, WSL) is present on this machine.
/// Windows often assigns a lower multicast route metric to VPN adapters, which causes UxPlay's
/// `0.0.0.0:5353` mDNS socket to transmit out the VPN instead of the physical LAN/Wi-Fi adapter.
pub fn has_active_virtual_or_vpn_adapter() -> bool {
    enumerate_up_adapters().iter().any(|a| a.is_virtual)
}

/// Returns all real physical LAN/Wi-Fi IPv4 addresses (excluding VPN/Virtual/Loopback/APIPA).
pub fn get_physical_lan_ipv4_addresses() -> Vec<Ipv4Addr> {
    let mut ips = Vec::new();
    for adapter in enumerate_up_adapters() {
        if adapter.is_virtual {
            continue;
        }
        for ip in adapter.ipv4s {
            if !ips.contains(&ip) {
                ips.push(ip);
            }
        }
    }
    ips
}

/// Lists all active (`Up`) non-loopback IPv4 network adapters so the user can choose
/// between physical LAN/Wi-Fi and VPN adapters (e.g. Radmin VPN) explicitly.
pub fn list_available_network_adapters() -> Vec<NetworkAdapterOption> {
    let mut adapters = enumerate_up_adapters();
    adapters.sort_by_key(|a| (a.is_virtual, !a.has_gateway, a.name.to_ascii_lowercase()));
    adapters
        .into_iter()
        .filter_map(|a| {
            let ip = a.ipv4s.first()?.to_string();
            Some(NetworkAdapterOption {
                name: a.name,
                ip_address: ip,
                mac_address: a.mac,
                is_virtual: a.is_virtual,
            })
        })
        .collect()
}

/// Resolves the target IPv4 addresses for mDNS advertising.
/// If `preferred_interface` matches an active adapter, binds strictly to that adapter's IPv4;
/// otherwise binds strictly to real physical LAN/Wi-Fi adapters (excluding VPN/Virtual).
pub fn get_target_ipv4_addresses(preferred_interface: &str) -> Vec<Ipv4Addr> {
    let pref = preferred_interface.trim();
    if !pref.is_empty() && !pref.eq_ignore_ascii_case("auto") {
        let adapters = enumerate_up_adapters();
        if let Some(found) = adapters
            .into_iter()
            .find(|a| a.name.eq_ignore_ascii_case(pref))
        {
            return found.ipv4s;
        }
    }
    get_physical_lan_ipv4_addresses()
}

pub fn get_primary_network_info(preferred_interface: &str) -> (String, String, String) {
    let mut adapters = enumerate_up_adapters();
    adapters.sort_by_key(|a| (a.is_virtual, !a.has_gateway));

    let pref = preferred_interface.trim();
    if !pref.is_empty() && !pref.eq_ignore_ascii_case("auto") {
        if let Some(matched) = adapters
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case(pref))
        {
            if let Some(ip) = matched.ipv4s.first() {
                return (ip.to_string(), matched.name.clone(), matched.mac.clone());
            }
        }
    }

    if let Some(best) = adapters.first() {
        if let Some(ip) = best.ipv4s.first() {
            return (ip.to_string(), best.name.clone(), best.mac.clone());
        }
    }
    (
        "ไม่พบการเชื่อมต่อเครือข่าย".to_string(),
        "-".to_string(),
        String::new(),
    )
}

pub fn find_uxplay_executable(
    settings_service: &SettingsService,
    custom_path: Option<&str>,
) -> Option<PathBuf> {
    if let Some(cp) = custom_path.map(str::trim).filter(|s| !s.is_empty()) {
        let p = PathBuf::from(cp);
        if p.is_file() {
            return Some(p);
        }
    }

    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."));

    let mut direct_candidates = vec![
        exe_dir.join("engine").join("uxplay.exe"),
        exe_dir.join("uxplay.exe"),
        settings_service.default_engine_folder.join("uxplay.exe"),
    ];

    // Dev workspace convenience fallback (publish/win-x64/engine/uxplay.exe)
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    direct_candidates.push(
        manifest_dir
            .join("publish")
            .join("win-x64")
            .join("engine")
            .join("uxplay.exe"),
    );
    if let Some(we) = manifest_dir
        .parent()
        .map(|p| p.join("publish").join("win-x64").join("engine").join("uxplay.exe"))
    {
        direct_candidates.push(we);
    }

    for candidate in direct_candidates {
        if candidate.is_file() {
            return Some(candidate);
        }
    }

    // Recursive search inside app engine folder and default AppData engine folder
    for root in [
        exe_dir.join("engine"),
        settings_service.default_engine_folder.clone(),
    ] {
        if let Some(found) = find_file_recursive(&root, "uxplay.exe", 5) {
            return Some(found);
        }
    }

    // Search PATH
    if let Some(path_env) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_env) {
            let candidate = dir.join("uxplay.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    None
}

fn find_file_recursive(root: &Path, filename: &str, max_depth: usize) -> Option<PathBuf> {
    if max_depth == 0 || !root.is_dir() {
        return None;
    }
    let entries = fs::read_dir(root).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if name.eq_ignore_ascii_case(filename) {
                    return Some(path);
                }
            }
        } else if path.is_dir() {
            if let Some(found) = find_file_recursive(&path, filename, max_depth - 1) {
                return Some(found);
            }
        }
    }
    None
}

pub fn check_bonjour() -> (bool, bool) {
    let sys_dir = std::env::var_os("WINDIR")
        .map(|w| PathBuf::from(w).join("System32").join("dnssd.dll"))
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows\System32\dnssd.dll"));

    let dll_exists = sys_dir.exists()
        || Path::new(r"C:\Program Files\Bonjour\mDNSResponder.exe").exists()
        || Path::new(r"C:\Program Files (x86)\Bonjour\mDNSResponder.exe").exists();

    let running = is_process_running("mDNSResponder.exe");
    (dll_exists || running, running)
}

#[cfg(windows)]
fn is_process_running(exe_name: &str) -> bool {
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return false;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut found = false;
        if Process32FirstW(snap, &mut entry).is_ok() {
            loop {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
                if name.eq_ignore_ascii_case(exe_name) {
                    found = true;
                    break;
                }
                if Process32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
        found
    }
}

#[cfg(not(windows))]
fn is_process_running(_exe_name: &str) -> bool {
    false
}

pub fn run_diagnostics(
    settings_service: &SettingsService,
    custom_engine_path: Option<&str>,
    preferred_network_interface: Option<&str>,
) -> SystemDiagnostics {
    let engine = find_uxplay_executable(settings_service, custom_engine_path);
    let (bonjour_installed, bonjour_running) = check_bonjour();
    let pref = preferred_network_interface.unwrap_or("");
    let (local_ip, nic_name, mac) = get_primary_network_info(pref);
    let available_networks = list_available_network_adapters();
    let available_monitors = crate::services::native_window::enumerate_monitors();

    SystemDiagnostics {
        engine_found: engine.is_some(),
        engine_path: engine
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default(),
        bonjour_installed,
        bonjour_running,
        local_ip_address: local_ip,
        network_interface_name: nic_name,
        physical_mac_address: mac,
        available_networks,
        available_monitors,
    }
}

/// Auto-detects the default language from Windows Locale & Region (Geo Nation):
/// Returns `"th"` if the OS locale/region is Thailand (Locale `th-*`, `*-TH`, or Geo Nation `227`);
/// returns `"en"` for all other regions.
#[cfg(windows)]
pub fn detect_system_language() -> &'static str {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok(intl) = hkcu.open_subkey_with_flags(r"Control Panel\International", KEY_READ) {
        if let Ok(locale) = intl.get_value::<String, _>("LocaleName") {
            let lower = locale.trim().to_ascii_lowercase();
            if lower.starts_with("th") || lower.ends_with("-th") {
                return "th";
            }
        }
    }
    if let Ok(geo) = hkcu.open_subkey_with_flags(r"Control Panel\International\Geo", KEY_READ) {
        // Windows official GeoID for Thailand is 227 ("227")
        if let Ok(nation) = geo.get_value::<String, _>("Nation") {
            if nation.trim() == "227" {
                return "th";
            }
        }
    }
    "en"
}

#[cfg(not(windows))]
pub fn detect_system_language() -> &'static str {
    "en"
}

/// Detects whether Windows Apps are currently in Dark Mode.
#[cfg(windows)]
pub fn is_system_dark_mode() -> bool {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let Ok(key) = hkcu.open_subkey_with_flags(
        r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
        KEY_READ,
    ) else {
        return true;
    };
    let apps_use_light: u32 = key.get_value("AppsUseLightTheme").unwrap_or(0);
    apps_use_light == 0
}

#[cfg(not(windows))]
pub fn is_system_dark_mode() -> bool {
    true
}

/// Detects whether Windows "Transparency effects" is enabled in Settings > Personalization > Colors.
/// Returns `true` by default on stock Windows 10/11.
#[cfg(windows)]
pub fn is_windows_transparency_enabled() -> bool {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let Ok(key) = hkcu.open_subkey_with_flags(
        r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
        KEY_READ,
    ) else {
        return true;
    };
    let val: u32 = key.get_value("EnableTransparency").unwrap_or(1);
    val != 0
}

#[cfg(not(windows))]
pub fn is_windows_transparency_enabled() -> bool {
    true
}

/// Converts a Windows DWM `AccentColor` DWORD (`0xAABBGGRR`) into `"#RRGGBB"`.
pub fn abgr_dword_to_hex(val: u32) -> String {
    let r = val & 0xFF;
    let g = (val >> 8) & 0xFF;
    let b = (val >> 16) & 0xFF;
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// Converts a Windows DWM `ColorizationColor` DWORD (`0xAARRGGBB`) into `"#RRGGBB"`.
pub fn argb_dword_to_hex(val: u32) -> String {
    let r = (val >> 16) & 0xFF;
    let g = (val >> 8) & 0xFF;
    let b = val & 0xFF;
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// Reads the user's current Windows System Accent Color from the DWM Registry.
/// Falls back to CastPlay's signature sky-blue (`#38BDF8`) if unavailable.
#[cfg(windows)]
pub fn get_windows_system_accent_color() -> String {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok(dwm) = hkcu.open_subkey_with_flags(r"Software\Microsoft\Windows\DWM", KEY_READ) {
        if let Ok(abgr) = dwm.get_value::<u32, _>("AccentColor") {
            let hex = abgr_dword_to_hex(abgr);
            if hex != "#000000" {
                return hex;
            }
        }
        if let Ok(argb) = dwm.get_value::<u32, _>("ColorizationColor") {
            let hex = argb_dword_to_hex(argb);
            if hex != "#000000" {
                return hex;
            }
        }
    }
    "#38BDF8".to_string()
}

#[cfg(not(windows))]
pub fn get_windows_system_accent_color() -> String {
    "#38BDF8".to_string()
}

/// Requests UAC elevation to configure Windows Firewall rules for CastPlay (TCP/UDP 7000-7100, mDNS 5353).
#[cfg(windows)]
pub async fn configure_firewall_rules(uxplay_exe_path: Option<PathBuf>) -> bool {
    tokio::task::spawn_blocking(move || {
        let mut commands = vec![
            r#"netsh advfirewall firewall delete rule name="AirPlay Receiver TCP" >nul 2>&1"#.to_string(),
            r#"netsh advfirewall firewall delete rule name="AirPlay Receiver UDP" >nul 2>&1"#.to_string(),
            r#"netsh advfirewall firewall delete rule name="AirPlay Receiver mDNS" >nul 2>&1"#.to_string(),
            r#"netsh advfirewall firewall delete rule name="AirPlay Receiver UxPlay" >nul 2>&1"#.to_string(),
            r#"netsh advfirewall firewall delete rule name="AirPlay Receiver App" >nul 2>&1"#.to_string(),
            r#"netsh advfirewall firewall delete rule name="CastPlay TCP" >nul 2>&1"#.to_string(),
            r#"netsh advfirewall firewall delete rule name="CastPlay UDP" >nul 2>&1"#.to_string(),
            r#"netsh advfirewall firewall delete rule name="CastPlay mDNS" >nul 2>&1"#.to_string(),
            r#"netsh advfirewall firewall add rule name="CastPlay TCP" dir=in action=allow protocol=TCP localport=7000-7005,7100 profile=any"#.to_string(),
            r#"netsh advfirewall firewall add rule name="CastPlay UDP" dir=in action=allow protocol=UDP localport=6000-6005,7000-7005 profile=any"#.to_string(),
            r#"netsh advfirewall firewall add rule name="CastPlay mDNS" dir=in action=allow protocol=UDP localport=5353 profile=any"#.to_string(),
        ];

        if let Some(ux) = uxplay_exe_path.filter(|p| p.exists()) {
            commands.push(r#"netsh advfirewall firewall delete rule name="CastPlay UxPlay" >nul 2>&1"#.to_string());
            commands.push(format!(
                r#"netsh advfirewall firewall add rule name="CastPlay UxPlay" dir=in action=allow program="{}" profile=any enable=yes"#,
                ux.display()
            ));
        }

        if let Ok(self_exe) = std::env::current_exe() {
            if self_exe.exists() {
                commands.push(r#"netsh advfirewall firewall delete rule name="CastPlay App" >nul 2>&1"#.to_string());
                commands.push(format!(
                    r#"netsh advfirewall firewall add rule name="CastPlay App" dir=in action=allow program="{}" profile=any enable=yes"#,
                    self_exe.display()
                ));
            }
        }

        let params = format!("/c {}", commands.join(" & "));
        let params_w: Vec<u16> = params.encode_utf16().chain(std::iter::once(0)).collect();

        unsafe {
            let mut sei = SHELLEXECUTEINFOW {
                cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
                fMask: SEE_MASK_NOCLOSEPROCESS,
                lpVerb: w!("runas"),
                lpFile: w!("cmd.exe"),
                lpParameters: PCWSTR(params_w.as_ptr()),
                nShow: SW_HIDE.0,
                ..Default::default()
            };

            if ShellExecuteExW(&mut sei).is_err() {
                return false;
            }

            if !sei.hProcess.is_invalid() {
                let _ = WaitForSingleObject(sei.hProcess, 30_000);
                let mut exit_code: u32 = 1;
                let _ = GetExitCodeProcess(sei.hProcess, &mut exit_code);
                let _ = CloseHandle(sei.hProcess);
                return exit_code == 0;
            }
            true
        }
    })
    .await
    .unwrap_or(false)
}

#[cfg(not(windows))]
pub async fn configure_firewall_rules(_uxplay_exe_path: Option<PathBuf>) -> bool {
    false
}
