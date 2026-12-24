use serde::{de, Deserialize, Deserializer, Serialize};

/// Window display mode for AirPlay video mirroring.
/// Supports deserializing both v1.4.1 integer enums (0 = Windowed, 1 = FullScreen)
/// and v1.5.0 string enums ("Windowed", "FullScreen").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
pub enum DisplayMode {
    #[default]
    Windowed,
    FullScreen,
}

impl<'de> Deserialize<'de> for DisplayMode {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct DisplayModeVisitor;

        impl<'de> de::Visitor<'de> for DisplayModeVisitor {
            type Value = DisplayMode;

            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("0, 1, \"Windowed\", or \"FullScreen\"")
            }

            fn visit_u64<E>(self, v: u64) -> Result<Self::Value, E> {
                Ok(match v {
                    1 => DisplayMode::FullScreen,
                    _ => DisplayMode::Windowed,
                })
            }

            fn visit_i64<E>(self, v: i64) -> Result<Self::Value, E> {
                Ok(match v {
                    1 => DisplayMode::FullScreen,
                    _ => DisplayMode::Windowed,
                })
            }

            fn visit_str<E>(self, v: &str) -> Result<Self::Value, E> {
                Ok(match v.trim().to_ascii_lowercase().as_str() {
                    "fullscreen" | "full_screen" | "1" => DisplayMode::FullScreen,
                    _ => DisplayMode::Windowed,
                })
            }
        }

        deserializer.deserialize_any(DisplayModeVisitor)
    }
}

/// Glass theme & intensity mode.
/// Supports deserializing both v1.4.1 integer enums (0 = System, 1 = Dark, 2 = Light)
/// and string enums ("System", "Dark", "Light").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
pub enum AppThemeMode {
    #[default]
    System,
    Dark,
    Light,
}

impl<'de> Deserialize<'de> for AppThemeMode {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct ThemeVisitor;

        impl<'de> de::Visitor<'de> for ThemeVisitor {
            type Value = AppThemeMode;

            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("0, 1, 2, \"System\", \"Dark\", or \"Light\"")
            }

            fn visit_u64<E>(self, v: u64) -> Result<Self::Value, E> {
                Ok(match v {
                    1 => AppThemeMode::Dark,
                    2 => AppThemeMode::Light,
                    _ => AppThemeMode::System,
                })
            }

            fn visit_i64<E>(self, v: i64) -> Result<Self::Value, E> {
                Ok(match v {
                    1 => AppThemeMode::Dark,
                    2 => AppThemeMode::Light,
                    _ => AppThemeMode::System,
                })
            }

            fn visit_str<E>(self, v: &str) -> Result<Self::Value, E> {
                Ok(match v.trim().to_ascii_lowercase().as_str() {
                    "dark" | "1" => AppThemeMode::Dark,
                    "light" | "2" => AppThemeMode::Light,
                    _ => AppThemeMode::System,
                })
            }
        }

        deserializer.deserialize_any(ThemeVisitor)
    }
}

/// Liquid Glass material preset style (macOS Tahoe / rust-glass inspired).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
pub enum GlassMaterialStyle {
    #[default]
    Regular,
    Clear,
    Frosted,
    Tinted,
}

impl<'de> Deserialize<'de> for GlassMaterialStyle {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct StyleVisitor;

        impl<'de> de::Visitor<'de> for StyleVisitor {
            type Value = GlassMaterialStyle;

            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("\"Regular\", \"Clear\", \"Frosted\", or \"Tinted\"")
            }

            fn visit_str<E>(self, v: &str) -> Result<Self::Value, E> {
                Ok(match v.trim().to_ascii_lowercase().as_str() {
                    "clear" => GlassMaterialStyle::Clear,
                    "frosted" => GlassMaterialStyle::Frosted,
                    "tinted" => GlassMaterialStyle::Tinted,
                    _ => GlassMaterialStyle::Regular,
                })
            }
        }

        deserializer.deserialize_any(StyleVisitor)
    }
}

/// Application UI language mode.
/// `Auto` detects Windows region/locale (Thailand -> Thai, everywhere else -> English).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AppLanguage {
    #[default]
    Auto,
    #[serde(rename = "th", alias = "Th", alias = "TH")]
    Th,
    #[serde(rename = "en", alias = "En", alias = "EN")]
    En,
}

/// Standard AirPlay Receiver operational state (Audio-Only mode removed in v1.5.0).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ReceiverState {
    #[default]
    Stopped,
    Starting,
    WaitingForDevice,
    Connected,
    Error,
}

impl ReceiverState {
    pub fn is_running(self) -> bool {
        matches!(
            self,
            ReceiverState::Starting | ReceiverState::WaitingForDevice | ReceiverState::Connected
        )
    }
}

pub fn default_device_name() -> String {
    let host = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "Windows".to_string());
    let trimmed = host.trim();
    if trimmed.is_empty() {
        "CastPlay TV".to_string()
    } else {
        format!("{trimmed} TV")
    }
}

fn default_resolution() -> String {
    "1920x1080".to_string()
}

fn default_fps() -> u32 {
    60
}

fn default_true() -> bool {
    true
}

fn default_pin() -> String {
    "1234".to_string()
}

fn default_glass_opacity() -> u8 {
    33
}

fn default_glass_tint() -> u8 {
    30
}

fn default_stream_volume() -> u8 {
    100
}

fn default_one() -> u32 {
    1
}

/// Individual completed mirroring session record for a Recent Device.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub struct DeviceSessionRecord {
    pub connected_at_ms: i64,
    pub duration_sec: u64,
}

/// Entry in the persisted Recent Devices history list (capped at 10).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub struct RecentDeviceEntry {
    pub name: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub model_id: String,
    #[serde(default)]
    pub first_connected_at_ms: i64,
    pub last_connected_at_ms: i64,
    #[serde(default = "default_one")]
    pub connection_count: u32,
    #[serde(default)]
    pub last_duration_sec: u64,
    #[serde(default)]
    pub total_duration_sec: u64,
    #[serde(default)]
    pub sessions: Vec<DeviceSessionRecord>,
}

/// Records or updates a connected Apple device in `list`, sorting newest-first and capping at `max_entries`.
/// Returns `true` if the list was modified.
pub fn record_recent_device(
    list: &mut Vec<RecentDeviceEntry>,
    name: &str,
    model: &str,
    model_id: &str,
    now_ms: i64,
    max_entries: usize,
) -> bool {
    let trimmed = name.trim();
    if trimmed.is_empty() || max_entries == 0 {
        return false;
    }
    let clean_model = model.trim();
    let clean_model_id = model_id.trim();

    if let Some(idx) = list
        .iter()
        .position(|e| e.name.eq_ignore_ascii_case(trimmed))
    {
        let mut existing = list.remove(idx);
        existing.name = trimmed.to_string();
        if !clean_model.is_empty() {
            existing.model = clean_model.to_string();
        }
        if !clean_model_id.is_empty() {
            existing.model_id = clean_model_id.to_string();
        }
        if existing.first_connected_at_ms == 0 {
            existing.first_connected_at_ms = existing.last_connected_at_ms.min(now_ms);
        }
        existing.last_connected_at_ms = now_ms;
        existing.connection_count = existing.connection_count.saturating_add(1);
        list.insert(0, existing);
    } else {
        list.insert(
            0,
            RecentDeviceEntry {
                name: trimmed.to_string(),
                model: clean_model.to_string(),
                model_id: clean_model_id.to_string(),
                first_connected_at_ms: now_ms,
                last_connected_at_ms: now_ms,
                connection_count: 1,
                last_duration_sec: 0,
                total_duration_sec: 0,
                sessions: Vec::new(),
            },
        );
    }

    if list.len() > max_entries {
        list.truncate(max_entries);
    }
    true
}

/// Records the completed duration (in seconds) of a mirroring session for `name`
/// (keeps up to `max_sessions` most recent individual sessions newest-first).
pub fn record_recent_device_duration(
    list: &mut [RecentDeviceEntry],
    name: &str,
    started_at_ms: i64,
    duration_sec: u64,
    max_sessions: usize,
) -> bool {
    let trimmed = name.trim();
    if trimmed.is_empty() || duration_sec == 0 {
        return false;
    }
    let Some(entry) = list
        .iter_mut()
        .find(|e| e.name.eq_ignore_ascii_case(trimmed))
    else {
        return false;
    };

    entry.last_duration_sec = duration_sec;
    entry.total_duration_sec = entry.total_duration_sec.saturating_add(duration_sec);
    if max_sessions > 0 {
        entry.sessions.insert(
            0,
            DeviceSessionRecord {
                connected_at_ms: started_at_ms,
                duration_sec,
            },
        );
        if entry.sessions.len() > max_sessions {
            entry.sessions.truncate(max_sessions);
        }
    }
    true
}

/// Persisted physical window rectangle (position + size) in screen pixels.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub struct WindowBounds {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Connected Windows display monitor descriptor for multi-monitor selection & bounds clamping.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MonitorOption {
    pub id: String,
    pub name: String,
    pub width: i32,
    pub height: i32,
    pub x: i32,
    pub y: i32,
    pub work_x: i32,
    pub work_y: i32,
    pub work_width: i32,
    pub work_height: i32,
    pub is_primary: bool,
}

/// Persistent settings stored at `%LocalAppData%\AirPlayReceiver\settings.json`.
/// Uses PascalCase keys for 100% backward compatibility with CastPlay v1.4.1.
/// Unknown legacy fields such as `StreamMode` are intentionally ignored on load.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase", default)]
pub struct AirPlaySettings {
    #[serde(default = "default_device_name")]
    pub device_name: String,
    #[serde(default)]
    pub display_mode: DisplayMode,
    #[serde(default = "default_resolution")]
    pub resolution: String,
    #[serde(default = "default_fps")]
    pub fps: u32,
    #[serde(default)]
    pub enable_hevc: bool,
    #[serde(default = "default_true")]
    pub smooth_buffer_mode: bool,
    #[serde(default)]
    pub always_on_top: bool,
    #[serde(default = "default_true")]
    pub use_fixed_ports: bool,
    #[serde(default)]
    pub auto_start_receiver: bool,
    #[serde(default)]
    pub theme: AppThemeMode,
    #[serde(default)]
    pub custom_engine_path: String,
    #[serde(default = "default_true")]
    pub prevent_screen_sleep: bool,
    #[serde(default)]
    pub enable_pin_protection: bool,
    #[serde(default = "default_pin")]
    pub access_pin: String,
    #[serde(default = "default_true")]
    pub remember_trusted_devices: bool,
    #[serde(default)]
    pub enable_mp4_recording: bool,
    /// Empty string = Auto (prefer physical LAN/Wi-Fi); otherwise exact adapter FriendlyName.
    #[serde(default)]
    pub preferred_network_interface: String,
    /// Continuous glass opacity slider 0..=100 (0=100% Clear, 33=Normal, 66=Frosted, 100=100% Solid).
    #[serde(default = "default_glass_opacity")]
    pub glass_opacity: u8,
    /// Liquid Glass material optical preset (`Regular`, `Clear`, `Frosted`, `Tinted`).
    #[serde(default)]
    pub glass_material_style: GlassMaterialStyle,
    /// Continuous glass tint intensity 0..=100 (balances clarity & text contrast over wallpapers).
    #[serde(default = "default_glass_tint")]
    pub glass_tint: u8,
    /// UI language preference: Auto (OS region), th, or en.
    #[serde(default)]
    pub language: AppLanguage,
    /// Accent color override: empty string "" = follow Windows System Accent Color;
    /// otherwise normalized "#RRGGBB" uppercase hex string.
    #[serde(default)]
    pub accent_color: String,
    /// Persistent CastPlay stream volume (0..=100) applied to uxplay.exe WASAPI session.
    #[serde(default = "default_stream_volume")]
    pub stream_volume: u8,
    /// Persisted bounds of the main Home window (physical pixels).
    #[serde(default)]
    pub main_window_bounds: Option<WindowBounds>,
    /// Persisted bounds of the Mirror / Display window in Windowed mode (physical pixels).
    #[serde(default)]
    pub display_window_bounds: Option<WindowBounds>,
    /// Empty string "" = Auto (Primary monitor); otherwise Windows display device ID (e.g. `\\.\DISPLAY1`).
    #[serde(default)]
    pub target_monitor: String,
    /// Show notification toast / Windows notification when an Apple device connects or disconnects.
    #[serde(default = "default_true")]
    pub enable_connection_notifications: bool,
    /// Play a subtle Windows system sound when an Apple device connects or disconnects.
    #[serde(default = "default_true")]
    pub enable_connection_sound: bool,
    /// Persisted list of recently connected Apple devices (max 10, newest first).
    #[serde(default)]
    pub recent_devices: Vec<RecentDeviceEntry>,
    /// Automatically check GitHub Releases for updates on startup (max 3.5s non-blocking timeout).
    #[serde(default = "default_true")]
    pub auto_check_updates: bool,
    /// Native Rust real behind-window Windows Desktop refraction (turn OFF for OBS/Discord capture).
    #[serde(default = "default_true")]
    pub live_desktop_refraction: bool,
    /// Built-in wallpaper preset index when Live Desktop Refraction is OFF.
    #[serde(default)]
    pub wallpaper_preset_index: usize,
    /// Optional custom PNG/JPEG background wallpaper file path (empty = use built-in preset).
    #[serde(default)]
    pub custom_wallpaper_path: String,
}

impl Default for AirPlaySettings {
    fn default() -> Self {
        Self {
            device_name: default_device_name(),
            display_mode: DisplayMode::Windowed,
            resolution: default_resolution(),
            fps: default_fps(),
            enable_hevc: false,
            smooth_buffer_mode: true,
            always_on_top: false,
            use_fixed_ports: true,
            auto_start_receiver: false,
            theme: AppThemeMode::System,
            custom_engine_path: String::new(),
            prevent_screen_sleep: true,
            enable_pin_protection: false,
            access_pin: default_pin(),
            remember_trusted_devices: true,
            enable_mp4_recording: false,
            preferred_network_interface: String::new(),
            glass_opacity: default_glass_opacity(),
            glass_material_style: GlassMaterialStyle::Regular,
            glass_tint: default_glass_tint(),
            language: AppLanguage::Auto,
            accent_color: String::new(),
            stream_volume: default_stream_volume(),
            main_window_bounds: None,
            display_window_bounds: None,
            target_monitor: String::new(),
            enable_connection_notifications: true,
            enable_connection_sound: true,
            recent_devices: Vec::new(),
            auto_check_updates: true,
            live_desktop_refraction: true,
            wallpaper_preset_index: 0,
            custom_wallpaper_path: String::new(),
        }
    }
}

impl AirPlaySettings {
    /// Validates whether a PIN string is a valid 4-digit code in the range 0001-9999 (0000 is disallowed).
    pub fn is_valid_pin(pin: &str) -> bool {
        let trimmed = pin.trim();
        if trimmed.len() != 4 || !trimmed.bytes().all(|b| b.is_ascii_digit()) {
            return false;
        }
        matches!(trimmed.parse::<u32>(), Ok(1..=9999))
    }

    /// Returns a guaranteed valid 4-digit PIN in 0001-9999, falling back to "1234" if invalid or "0000".
    pub fn normalize_pin(pin: &str) -> String {
        if Self::is_valid_pin(pin) {
            pin.trim().to_string()
        } else {
            "1234".to_string()
        }
    }

    /// Normalizes a user-provided hex color (`#RGB`, `RGB`, `#RRGGBB`, `RRGGBB`) to `"#RRGGBB"`.
    /// Returns `None` for empty or invalid input (empty means "follow Windows System Accent Color").
    pub fn normalize_hex_color(raw: &str) -> Option<String> {
        let trimmed = raw.trim().trim_start_matches('#');
        if trimmed.len() == 6 && trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Some(format!("#{}", trimmed.to_ascii_uppercase()));
        }
        if trimmed.len() == 3 && trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
            let b = trimmed.as_bytes();
            let expanded = format!(
                "#{}{}{}{}{}{}",
                b[0] as char,
                b[0] as char,
                b[1] as char,
                b[1] as char,
                b[2] as char,
                b[2] as char
            );
            return Some(expanded.to_ascii_uppercase());
        }
        None
    }

    /// Sanitizes loaded or updated settings in place.
    pub fn sanitize(&mut self) {
        if self.device_name.trim().is_empty() {
            self.device_name = default_device_name();
        } else {
            self.device_name = self.device_name.trim().to_string();
        }

        if !matches!(
            self.resolution.as_str(),
            "1280x720" | "1920x1080" | "2560x1440" | "3840x2160"
        ) {
            self.resolution = default_resolution();
        }

        if !matches!(self.fps, 30 | 60) {
            self.fps = 60;
        }

        self.access_pin = Self::normalize_pin(&self.access_pin);
        self.glass_opacity = self.glass_opacity.min(100);
        self.glass_tint = self.glass_tint.min(100);
        self.preferred_network_interface = self.preferred_network_interface.trim().to_string();
        self.accent_color = Self::normalize_hex_color(&self.accent_color).unwrap_or_default();
        self.stream_volume = self.stream_volume.min(100);
        self.target_monitor = self.target_monitor.trim().to_string();
        if self.recent_devices.len() > 10 {
            self.recent_devices.truncate(10);
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkAdapterOption {
    pub name: String,
    pub ip_address: String,
    pub mac_address: String,
    pub is_virtual: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemDiagnostics {
    pub engine_found: bool,
    pub engine_path: String,
    pub bonjour_installed: bool,
    pub bonjour_running: bool,
    pub local_ip_address: String,
    pub network_interface_name: String,
    pub physical_mac_address: String,
    pub available_networks: Vec<NetworkAdapterOption>,
    #[serde(default)]
    pub available_monitors: Vec<MonitorOption>,
}

impl Default for SystemDiagnostics {
    fn default() -> Self {
        Self {
            engine_found: false,
            engine_path: String::new(),
            bonjour_installed: false,
            bonjour_running: false,
            local_ip_address: "ไม่พบการเชื่อมต่อเครือข่าย".to_string(),
            network_interface_name: "-".to_string(),
            physical_mac_address: String::new(),
            available_networks: Vec::new(),
            available_monitors: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStateSnapshot {
    pub receiver_state: ReceiverState,
    pub is_running: bool,
    pub is_connected: bool,
    pub connected_device_name: String,
    pub settings: AirPlaySettings,
    pub run_at_windows_startup: bool,
    pub diagnostics: SystemDiagnostics,
    pub is_downloading_engine: bool,
    pub download_progress: f64,
    pub download_status: String,
    pub effective_dark_mode: bool,
    pub windows_transparency_enabled: bool,
    pub effective_language: String,
    pub system_accent_color: String,
    pub effective_accent_color: String,
    pub stream_volume: u8,
    pub stream_muted: bool,
    pub connected_started_at_ms: Option<i64>,
    pub is_recording: bool,
    pub recording_started_at_ms: Option<i64>,
    pub app_version: String,
    pub pending_engine_restart: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DisplayStatePayload {
    pub visible: bool,
    pub device_name: String,
    pub display_mode: DisplayMode,
    pub always_on_top: bool,
    pub is_recording: bool,
    pub recording_started_at_ms: Option<i64>,
    pub has_video: bool,
    pub is_paused: bool,
    pub paused_frame_data_url: Option<String>,
    pub effective_dark_mode: bool,
    pub effective_language: String,
    pub stream_volume: u8,
    pub stream_muted: bool,
    pub connected_started_at_ms: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToastEvent {
    pub message: String,
    pub kind: String, // "info" | "success" | "error"
    pub action_tab: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgressEvent {
    pub is_downloading: bool,
    pub percent: f64,
    pub status: String,
}
