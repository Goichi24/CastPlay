use std::collections::VecDeque;
use std::sync::Mutex;

use chrono::Local;

use crate::models::{AirPlaySettings, ReceiverState, SystemDiagnostics};

pub const DEFAULT_DIAG_LOG_CAPACITY: usize = 600;

/// Thread-safe bounded ring buffer for CastPlay diagnostic events and UxPlay output.
/// Automatically redacts sensitive user paths and AirPlay access PINs.
pub struct DiagnosticLogBuffer {
    entries: Mutex<VecDeque<String>>,
    capacity: usize,
}

impl DiagnosticLogBuffer {
    pub fn new(capacity: usize) -> Self {
        let cap = capacity.max(1);
        Self {
            entries: Mutex::new(VecDeque::with_capacity(cap)),
            capacity: cap,
        }
    }

    pub fn push_categorized(&self, category: &str, message: &str) -> String {
        let ts = Local::now().format("%H:%M:%S");
        let sanitized = sanitize_log_line(message);
        let formatted = format!("[{ts}] [{category}] {sanitized}");
        self.push_sanitized(formatted.clone());
        formatted
    }

    pub fn push_raw(&self, line: &str) -> String {
        let sanitized = sanitize_log_line(line);
        self.push_sanitized(sanitized.clone());
        sanitized
    }

    fn push_sanitized(&self, line: String) {
        let mut ring = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        ring.push_back(line);
        while ring.len() > self.capacity {
            ring.pop_front();
        }
    }

    pub fn snapshot(&self) -> Vec<String> {
        let ring = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        ring.iter().cloned().collect()
    }

    pub fn clear(&self) {
        let mut ring = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        ring.clear();
    }

    pub fn len(&self) -> usize {
        let ring = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        ring.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl Default for DiagnosticLogBuffer {
    fn default() -> Self {
        Self::new(DEFAULT_DIAG_LOG_CAPACITY)
    }
}

/// Redacts sensitive information from log lines:
/// - Replaces the current user's profile directory path with `%USERPROFILE%`.
/// - Masks any AirPlay `-pin XXXX` CLI argument values with `-pin ****`.
pub fn sanitize_log_line(raw: &str) -> String {
    let mut out = raw.to_string();

    if let Ok(profile) = std::env::var("USERPROFILE") {
        let trimmed = profile.trim();
        if !trimmed.is_empty() {
            out = replace_case_insensitive(&out, trimmed, "%USERPROFILE%");
            let slash_variant = trimmed.replace('\\', "/");
            if slash_variant != trimmed {
                out = replace_case_insensitive(&out, &slash_variant, "%USERPROFILE%");
            }
        }
    }

    mask_pin_arguments(&out)
}

fn replace_case_insensitive(haystack: &str, needle: &str, replacement: &str) -> String {
    if needle.is_empty() {
        return haystack.to_string();
    }
    let hay_lower = haystack.to_ascii_lowercase();
    let needle_lower = needle.to_ascii_lowercase();
    let mut result = String::with_capacity(haystack.len());
    let mut last = 0;

    for (idx, _) in hay_lower.match_indices(&needle_lower) {
        if idx < last {
            continue;
        }
        result.push_str(&haystack[last..idx]);
        result.push_str(replacement);
        last = idx + needle.len();
    }
    result.push_str(&haystack[last..]);
    result
}

fn mask_pin_arguments(input: &str) -> String {
    let tokens: Vec<&str> = input.split(' ').collect();
    if tokens.len() < 2 {
        return input.to_string();
    }

    let mut out = Vec::with_capacity(tokens.len());
    let mut i = 0;
    while i < tokens.len() {
        let tok = tokens[i];
        out.push(tok.to_string());
        if tok == "-pin" && i + 1 < tokens.len() {
            let next = tokens[i + 1];
            if !next.is_empty() && next.bytes().all(|b| b.is_ascii_digit()) {
                out.push("****".to_string());
                i += 2;
                continue;
            }
        }
        i += 1;
    }
    out.join(" ")
}

/// Builds a copy-ready plain-text diagnostic report suitable for troubleshooting
/// without exposing private user profile paths, MAC addresses, or PIN codes.
pub fn build_diagnostic_report(
    receiver_state: ReceiverState,
    settings: &AirPlaySettings,
    diagnostics: &SystemDiagnostics,
    log_lines: &[String],
) -> String {
    let version = env!("CARGO_PKG_VERSION");
    let os = std::env::consts::OS;
    let arch = std::env::consts::ARCH;
    let generated_at = Local::now().format("%Y-%m-%d %H:%M:%S");

    let mut report = String::with_capacity(2048);
    report.push_str("=== CastPlay Diagnostic Report ===\n");
    report.push_str(&format!("Generated: {generated_at}\n"));
    report.push_str(&format!("App Version: v{version}\n"));
    report.push_str(&format!("Platform: {os} ({arch})\n"));
    report.push_str(&format!("Receiver State: {receiver_state:?}\n"));
    report.push_str(&format!(
        "Engine Found: {}\n",
        if diagnostics.engine_found { "Yes" } else { "No" }
    ));
    report.push_str(&format!(
        "Bonjour Service: installed={}, running={}\n",
        diagnostics.bonjour_installed, diagnostics.bonjour_running
    ));
    report.push_str(&format!(
        "Network Adapter: {} (available={})\n",
        diagnostics.network_interface_name,
        diagnostics.available_networks.len()
    ));
    report.push_str(&format!(
        "Settings: Display={:?}, Res={}@{}fps, HEVC={}, Smooth={}, FixedPorts={}, PreventSleep={}, PinEnabled={}, Mp4Rec={}\n",
        settings.display_mode,
        settings.resolution,
        settings.fps,
        settings.enable_hevc,
        settings.smooth_buffer_mode,
        settings.use_fixed_ports,
        settings.prevent_screen_sleep,
        settings.enable_pin_protection,
        settings.enable_mp4_recording,
    ));
    report.push_str(&format!("--- Recent Events ({} lines) ---\n", log_lines.len()));

    if log_lines.is_empty() {
        report.push_str("(no diagnostic events recorded yet)\n");
    } else {
        for line in log_lines {
            report.push_str(&sanitize_log_line(line));
            report.push('\n');
        }
    }

    report
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_buffer_enforces_capacity_fifo() {
        let buf = DiagnosticLogBuffer::new(3);
        buf.push_raw("line-1");
        buf.push_raw("line-2");
        buf.push_raw("line-3");
        buf.push_raw("line-4");

        let snap = buf.snapshot();
        assert_eq!(snap, vec!["line-2", "line-3", "line-4"]);
        assert_eq!(buf.len(), 3);

        buf.clear();
        assert!(buf.is_empty());
    }

    #[test]
    fn redacts_pin_and_user_profile_paths() {
        let masked = mask_pin_arguments("[START] uxplay.exe -n MyTV -pin 4829 -s 1920x1080@60");
        assert_eq!(masked, "[START] uxplay.exe -n MyTV -pin **** -s 1920x1080@60");

        let replaced = replace_case_insensitive(
            r"Path: C:\Users\Alice\AppData\Local\CastPlay",
            r"C:\Users\Alice",
            "%USERPROFILE%",
        );
        assert_eq!(replaced, r"Path: %USERPROFILE%\AppData\Local\CastPlay");
    }

    #[test]
    fn diagnostic_report_includes_header_and_redacts_pin() {
        let settings = AirPlaySettings {
            enable_pin_protection: true,
            access_pin: "9876".to_string(),
            ..Default::default()
        };
        let diag = SystemDiagnostics {
            engine_found: true,
            network_interface_name: "Wi-Fi".to_string(),
            physical_mac_address: "AA:BB:CC:DD:EE:FF".to_string(),
            ..Default::default()
        };
        let logs = vec!["[12:00:00] [START] uxplay.exe -pin 9876".to_string()];

        let report =
            build_diagnostic_report(ReceiverState::WaitingForDevice, &settings, &diag, &logs);

        assert!(report.contains("=== CastPlay Diagnostic Report ==="));
        assert!(report.contains("Receiver State: WaitingForDevice"));
        assert!(report.contains("Engine Found: Yes"));
        assert!(report.contains("-pin ****"));
        assert!(!report.contains("9876"));
        assert!(!report.contains("AA:BB:CC:DD:EE:FF"));
    }
}
