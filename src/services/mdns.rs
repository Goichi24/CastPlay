use std::collections::HashSet;
use std::net::{IpAddr, Ipv4Addr};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use mdns_sd::{IfKind, ServiceDaemon, ServiceInfo};
use tokio_util::sync::CancellationToken;

use crate::models::default_device_name;
use crate::services::system_check;

const REANNOUNCE_INTERVAL: Duration = Duration::from_secs(25);
const DEFAULT_MAC: &str = "50:EB:F6:2F:36:DD";
const AIRPLAY_PI: &str = "b08f5a79-db29-4384-b456-a4784d9e6055";
const AIRPLAY_PK: &str = "b07727d6f6cd6e08b58ede525ec3cdeaa252ad9f683feb212ef8a205246554e7";

/// Live AirPlay identity probed directly from the running `uxplay.exe` instance so our
/// physical-LAN `mdns-sd` broadcaster advertises UxPlay's exact genuine Ed25519 `pk`, `pi`,
/// `features`, and SRV `port` with zero TXT-record conflict.
#[derive(Debug, Clone, Default)]
pub struct UxPlayLiveIdentity {
    pub pk: Option<String>,
    pub pi: Option<String>,
    pub features: Option<String>,
    pub port: Option<u16>,
}

/// Probes the local mDNS responder briefly (up to `timeout_ms`) to read UxPlay's own live
/// `_airplay._tcp.local.` TXT properties (`pk`, `pi`, `features`) and port.
pub fn probe_uxplay_live_identity(
    expected_device_name: &str,
    timeout_ms: u64,
) -> Option<UxPlayLiveIdentity> {
    let daemon = ServiceDaemon::new().ok()?;
    let receiver = daemon.browse("_airplay._tcp.local.").ok()?;
    let expected_lower = expected_device_name.trim().to_ascii_lowercase();
    let deadline = std::time::Instant::now() + Duration::from_millis(timeout_ms);
    let mut found: Option<UxPlayLiveIdentity> = None;

    while std::time::Instant::now() < deadline {
        let remaining = deadline.saturating_duration_since(std::time::Instant::now());
        let step = remaining.min(Duration::from_millis(120));
        match receiver.recv_timeout(step) {
            Ok(mdns_sd::ServiceEvent::ServiceResolved(info)) => {
                let fullname_lower = info.get_fullname().to_ascii_lowercase();
                if expected_lower.is_empty() || fullname_lower.starts_with(&expected_lower) {
                    found = Some(UxPlayLiveIdentity {
                        pk: info.get_property_val_str("pk").map(ToString::to_string),
                        pi: info.get_property_val_str("pi").map(ToString::to_string),
                        features: info
                            .get_property_val_str("features")
                            .map(ToString::to_string),
                        port: Some(info.get_port()),
                    });
                    break;
                }
            }
            Ok(_) => {}
            Err(_) => {}
        }
    }

    let _ = daemon.stop_browse("_airplay._tcp.local.");
    let _ = daemon.shutdown();
    found
}

/// Builds AirPlay TXT feature flags matching UxPlay 1.74 specification:
/// - `-pin` mode (`enable_pin && remember_trusted_devices`): `0x5A7FFEE6`
/// - `-pw` mode (`enable_pin && !remember_trusted_devices`) or no-PIN: `0x527FFEE6`
/// - H.265/HEVC enabled: appends `,0x400`
pub fn build_video_feature_flags(
    enable_pin: bool,
    remember_trusted_devices: bool,
    enable_hevc: bool,
) -> String {
    let base = if enable_pin && remember_trusted_devices {
        "0x5A7FFEE6"
    } else {
        "0x527FFEE6"
    };
    if enable_hevc {
        format!("{base},0x400")
    } else {
        base.to_string()
    }
}

struct MdnsInner {
    daemon: Option<ServiceDaemon>,
    service_fullnames: Vec<String>,
    last_ips: Vec<Ipv4Addr>,
    refresh_cancel: Option<CancellationToken>,
}

/// Built-in Rust mDNS / DNS-SD Fallback Broadcaster (`mdns-sd`).
/// Activated ONLY when UxPlay 1.74's internal DNS-SD fails or does not respond,
/// avoiding TXT record conflicts while guaranteeing discovery on physical LAN/Wi-Fi adapters.
#[derive(Clone)]
pub struct AirPlayMdnsBroadcaster {
    inner: Arc<Mutex<MdnsInner>>,
}

impl Default for AirPlayMdnsBroadcaster {
    fn default() -> Self {
        Self::new()
    }
}

impl AirPlayMdnsBroadcaster {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(MdnsInner {
                daemon: None,
                service_fullnames: Vec::new(),
                last_ips: Vec::new(),
                refresh_cancel: None,
            })),
        }
    }

    pub fn is_running(&self) -> bool {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.daemon.is_some() && !guard.service_fullnames.is_empty()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn start<F>(
        &self,
        device_name: String,
        mac_address: String,
        airplay_port: u16,
        enable_hevc: bool,
        enable_pin: bool,
        remember_trusted_devices: bool,
        preferred_network_interface: String,
        live_identity: Option<UxPlayLiveIdentity>,
        log: F,
    ) where
        F: Fn(String) + Send + Sync + 'static,
    {
        self.stop();

        let log_arc: Arc<dyn Fn(String) + Send + Sync> = Arc::new(log);
        let cancel = CancellationToken::new();

        self.start_internal(
            &device_name,
            &mac_address,
            airplay_port,
            enable_hevc,
            enable_pin,
            remember_trusted_devices,
            &preferred_network_interface,
            live_identity.as_ref(),
            &log_arc,
            false,
        );

        {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            guard.refresh_cancel = Some(cancel.clone());
        }

        // Spawn periodic IP-change monitor & refresh loop (every 25s)
        let this = self.clone();
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = cancel.cancelled() => break,
                    _ = tokio::time::sleep(REANNOUNCE_INTERVAL) => {
                        let current_ips = system_check::get_target_ipv4_addresses(&preferred_network_interface);
                        if current_ips.is_empty() {
                            continue;
                        }
                        let needs_rebuild = {
                            let guard = this.inner.lock().unwrap_or_else(|e| e.into_inner());
                            if guard.daemon.is_none() {
                                break;
                            }
                            !ip_lists_equal(&current_ips, &guard.last_ips)
                        };

                        if needs_rebuild {
                            this.stop_daemon_only();
                            this.start_internal(
                                &device_name,
                                &mac_address,
                                airplay_port,
                                enable_hevc,
                                enable_pin,
                                remember_trusted_devices,
                                &preferred_network_interface,
                                live_identity.as_ref(),
                                &log_arc,
                                true,
                            );
                        }
                    }
                }
            }
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn start_internal(
        &self,
        device_name: &str,
        mac_address: &str,
        airplay_port: u16,
        enable_hevc: bool,
        enable_pin: bool,
        remember_trusted_devices: bool,
        preferred_network_interface: &str,
        live_identity: Option<&UxPlayLiveIdentity>,
        log: &Arc<dyn Fn(String) + Send + Sync>,
        is_refresh: bool,
    ) {
        let ipv4_addresses = system_check::get_target_ipv4_addresses(preferred_network_interface);
        if ipv4_addresses.is_empty() {
            log("[mDNS] ไม่พบ IPv4 ของการ์ด LAN/Wi-Fi จริง".to_string());
            return;
        }

        let clean_mac = if mac_address.trim().is_empty() {
            DEFAULT_MAC.to_string()
        } else {
            mac_address.trim().to_ascii_uppercase()
        };
        let compact_mac = clean_mac.replace([':', '-'], "");
        let clean_name = if device_name.trim().is_empty() {
            default_device_name()
        } else {
            device_name.trim().to_string()
        };

        let host_label = clean_name
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
            .collect::<String>();
        let host_name = if host_label.is_empty() {
            "castplay.local.".to_string()
        } else {
            format!("{host_label}.local.")
        };

        let daemon = match ServiceDaemon::new() {
            Ok(d) => d,
            Err(e) => {
                log(format!("[mDNS ERROR] ไม่สามารถเปิด Rust mDNS Daemon ได้: {e}"));
                return;
            }
        };

        // Bind strictly to real physical LAN/Wi-Fi IPv4 interfaces (sets IP_MULTICAST_IF & ignores VPN/Virtual)
        let _ = daemon.disable_interface(IfKind::All);
        for ip in &ipv4_addresses {
            let _ = daemon.enable_interface(IfKind::Addr(IpAddr::V4(*ip)));
        }

        let effective_port = live_identity
            .and_then(|id| id.port)
            .filter(|&p| p > 0)
            .unwrap_or(airplay_port);
        let feature_flags = live_identity
            .and_then(|id| id.features.clone())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                build_video_feature_flags(enable_pin, remember_trusted_devices, enable_hevc)
            });
        let pi_val = live_identity
            .and_then(|id| id.pi.as_deref())
            .filter(|s| !s.is_empty())
            .unwrap_or(AIRPLAY_PI);
        let pk_val = live_identity
            .and_then(|id| id.pk.as_deref())
            .filter(|s| !s.is_empty())
            .unwrap_or(AIRPLAY_PK);

        let ip_addrs: Vec<IpAddr> = ipv4_addresses.iter().copied().map(IpAddr::V4).collect();

        let pw_val = if enable_pin && !remember_trusted_devices {
            "true"
        } else {
            "false"
        };

        let airplay_props = [
            ("deviceid", clean_mac.as_str()),
            ("features", feature_flags.as_str()),
            ("pw", pw_val),
            ("flags", "0x4"),
            ("model", "AppleTV3,2"),
            ("pi", pi_val),
            ("pk", pk_val),
            ("srcvers", "220.68"),
            ("vv", "2"),
        ];

        let mut registered = Vec::new();

        match ServiceInfo::new(
            "_airplay._tcp.local.",
            &clean_name,
            &host_name,
            ip_addrs.as_slice(),
            effective_port,
            &airplay_props[..],
        ) {
            Ok(info) => {
                let fullname = info.get_fullname().to_string();
                if let Err(e) = daemon.register(info) {
                    log(format!("[mDNS ERROR] ลงทะเบียน _airplay._tcp ไม่สำเร็จ: {e}"));
                } else {
                    registered.push(fullname);
                }
            }
            Err(e) => log(format!("[mDNS ERROR] สร้าง _airplay._tcp ServiceInfo ไม่สำเร็จ: {e}")),
        }

        let raop_instance = format!("{compact_mac}@{clean_name}");
        let raop_props = [
            ("ch", "2"),
            ("cn", "0,1,2,3"),
            ("da", "true"),
            ("et", "0,3,5"),
            ("ft", feature_flags.as_str()),
            ("md", "0,1,2"),
            ("am", "AppleTV3,2"),
            ("pk", pk_val),
            ("pw", pw_val),
            ("rhd", "5.6.0.0"),
            ("sf", "0x4"),
            ("sr", "44100"),
            ("ss", "16"),
            ("sv", "false"),
            ("tp", "UDP"),
            ("txtvers", "1"),
            ("vn", "65537"),
            ("vs", "220.68"),
            ("vv", "2"),
        ];

        match ServiceInfo::new(
            "_raop._tcp.local.",
            &raop_instance,
            &host_name,
            ip_addrs.as_slice(),
            effective_port,
            &raop_props[..],
        ) {
            Ok(info) => {
                let fullname = info.get_fullname().to_string();
                if let Err(e) = daemon.register(info) {
                    log(format!("[mDNS ERROR] ลงทะเบียน _raop._tcp ไม่สำเร็จ: {e}"));
                } else {
                    registered.push(fullname);
                }
            }
            Err(e) => log(format!("[mDNS ERROR] สร้าง _raop._tcp ServiceInfo ไม่สำเร็จ: {e}")),
        }

        let ips_str = ipv4_addresses
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", ");

        {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            guard.daemon = Some(daemon);
            guard.service_fullnames = registered;
            guard.last_ips = ipv4_addresses;
        }

        let prefix = if is_refresh { "[mDNS REFRESH]" } else { "[mDNS]" };
        let key_tag = if live_identity.and_then(|i| i.pk.as_ref()).is_some() {
            "synced-pk"
        } else {
            "fallback-pk"
        };
        log(format!(
            "{prefix} ประกาศสัญญาณ AirPlay \"{clean_name}\" บน {ips_str} พอร์ต {effective_port} แล้ว (flags: {feature_flags}, {key_tag})"
        ));
    }

    fn stop_daemon_only(&self) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(daemon) = guard.daemon.take() {
            let mut receivers = Vec::new();
            for fullname in guard.service_fullnames.drain(..) {
                if let Ok(rx) = daemon.unregister(&fullname) {
                    receivers.push(rx);
                }
            }
            // Wait briefly for mdns-sd to actually transmit Goodbye (TTL=0) packets on LAN/Wi-Fi
            // so iOS/iPadOS clears stale entries instead of showing duplicate PC names on restart.
            for rx in receivers {
                let _ = rx.recv_timeout(Duration::from_millis(200));
            }
            std::thread::sleep(Duration::from_millis(60));
            let _ = daemon.shutdown();
        }
        guard.last_ips.clear();
    }

    pub fn stop(&self) {
        let cancel = {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            guard.refresh_cancel.take()
        };
        if let Some(token) = cancel {
            token.cancel();
        }
        self.stop_daemon_only();
    }
}

fn ip_lists_equal(a: &[Ipv4Addr], b: &[Ipv4Addr]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let set_a: HashSet<Ipv4Addr> = a.iter().copied().collect();
    b.iter().all(|ip| set_a.contains(ip))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feature_flags_match_uxplay_1_74_spec() {
        // No PIN, H.264
        assert_eq!(build_video_feature_flags(false, true, false), "0x527FFEE6");
        // No PIN, HEVC
        assert_eq!(
            build_video_feature_flags(false, true, true),
            "0x527FFEE6,0x400"
        );
        // -pin mode (PIN + remember trusted devices), H.264
        assert_eq!(build_video_feature_flags(true, true, false), "0x5A7FFEE6");
        // -pin mode + HEVC
        assert_eq!(
            build_video_feature_flags(true, true, true),
            "0x5A7FFEE6,0x400"
        );
        // -pw mode (PIN without remembering trusted devices), H.264
        assert_eq!(build_video_feature_flags(true, false, false), "0x527FFEE6");
        // -pw mode + HEVC
        assert_eq!(
            build_video_feature_flags(true, false, true),
            "0x527FFEE6,0x400"
        );
    }
}
