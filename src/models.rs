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

pub const DEFAULT_DROPLET_DISPERSION: u8 = 50;
pub const DEFAULT_DROPLET_CORNER_DISPERSION: u8 = 70;
pub const DEFAULT_DROPLET_REFRACTION: u8 = 0;
pub const DEFAULT_DROPLET_BEZEL_DEPTH: u8 = 0;
pub const DEFAULT_DROPLET_PINCH: u8 = 60;
pub const DEFAULT_DROPLET_ICON_WARP: u8 = 50;
pub const DEFAULT_DROPLET_MAGNIFY: u8 = 0;
pub const DEFAULT_DROPLET_RIM_GLOW: u8 = 20;
pub const DEFAULT_DROPLET_DARK_EDGE: u8 = 40;
pub const DEFAULT_DROPLET_FROST_BLUR: u8 = 0;
pub const DEFAULT_DROPLET_SIZE: u8 = 46;
pub const DEFAULT_DROPLET_LIQUIDITY: u8 = 100;

pub const DEFAULT_MINI_SLIDER_REFRACTION: u8 = 55;
pub const DEFAULT_MINI_SLIDER_DISPERSION: u8 = 30;
pub const DEFAULT_MINI_SLIDER_RIM_GLOW: u8 = 65;
pub const DEFAULT_MINI_SLIDER_DARK_EDGE: u8 = 40;
pub const DEFAULT_MINI_SLIDER_FROST_BLUR: u8 = 0;
pub const DEFAULT_MINI_SLIDER_LIQUIDITY: u8 = 65;
pub const DEFAULT_MINI_SLIDER_LIFT_SCALE: u8 = 50;

/// Independent 7-parameter optical profile for Mini Glass Sliders (Slider / Toggle / Segmented Pill).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MiniSliderOptics {
    pub refraction: u8,
    pub dispersion: u8,
    pub rim_glow: u8,
    pub dark_edge: u8,
    pub frost_blur: u8,
    pub liquidity: u8,
    pub lift_scale: u8,
}

impl MiniSliderOptics {
    pub const fn ios26() -> Self {
        Self {
            refraction: DEFAULT_MINI_SLIDER_REFRACTION,
            dispersion: DEFAULT_MINI_SLIDER_DISPERSION,
            rim_glow: DEFAULT_MINI_SLIDER_RIM_GLOW,
            dark_edge: DEFAULT_MINI_SLIDER_DARK_EDGE,
            frost_blur: DEFAULT_MINI_SLIDER_FROST_BLUR,
            liquidity: DEFAULT_MINI_SLIDER_LIQUIDITY,
            lift_scale: DEFAULT_MINI_SLIDER_LIFT_SCALE,
        }
    }

    pub const fn crystal() -> Self {
        Self {
            refraction: 45,
            dispersion: 0,
            rim_glow: 80,
            dark_edge: 28,
            frost_blur: 0,
            liquidity: 45,
            lift_scale: 45,
        }
    }

    pub const fn prism() -> Self {
        Self {
            refraction: 82,
            dispersion: 90,
            rim_glow: 88,
            dark_edge: 50,
            frost_blur: 0,
            liquidity: 65,
            lift_scale: 68,
        }
    }

    pub const fn jelly() -> Self {
        Self {
            refraction: 68,
            dispersion: 45,
            rim_glow: 76,
            dark_edge: 44,
            frost_blur: 0,
            liquidity: 96,
            lift_scale: 78,
        }
    }
}

fn default_mini_slider_refraction() -> u8 {
    DEFAULT_MINI_SLIDER_REFRACTION
}

fn default_mini_slider_dispersion() -> u8 {
    DEFAULT_MINI_SLIDER_DISPERSION
}

fn default_mini_slider_rim_glow() -> u8 {
    DEFAULT_MINI_SLIDER_RIM_GLOW
}

fn default_mini_slider_dark_edge() -> u8 {
    DEFAULT_MINI_SLIDER_DARK_EDGE
}

fn default_mini_slider_frost_blur() -> u8 {
    DEFAULT_MINI_SLIDER_FROST_BLUR
}

fn default_mini_slider_liquidity() -> u8 {
    DEFAULT_MINI_SLIDER_LIQUIDITY
}

fn default_mini_slider_lift_scale() -> u8 {
    DEFAULT_MINI_SLIDER_LIFT_SCALE
}

/// Complete 12-parameter fine-grained Liquid Glass Droplet Lab profile (each 0..=100).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DropletOptics {
    pub dispersion: u8,
    pub corner_dispersion: u8,
    pub refraction: u8,
    pub bezel_depth: u8,
    pub pinch: u8,
    pub icon_warp: u8,
    pub magnify: u8,
    pub rim_glow: u8,
    pub dark_edge: u8,
    pub frost_blur: u8,
    pub size: u8,
    pub liquidity: u8,
}

impl DropletOptics {
    pub const fn ios26() -> Self {
        Self {
            dispersion: DEFAULT_DROPLET_DISPERSION,
            corner_dispersion: DEFAULT_DROPLET_CORNER_DISPERSION,
            refraction: DEFAULT_DROPLET_REFRACTION,
            bezel_depth: DEFAULT_DROPLET_BEZEL_DEPTH,
            pinch: DEFAULT_DROPLET_PINCH,
            icon_warp: DEFAULT_DROPLET_ICON_WARP,
            magnify: DEFAULT_DROPLET_MAGNIFY,
            rim_glow: DEFAULT_DROPLET_RIM_GLOW,
            dark_edge: DEFAULT_DROPLET_DARK_EDGE,
            frost_blur: DEFAULT_DROPLET_FROST_BLUR,
            size: DEFAULT_DROPLET_SIZE,
            liquidity: DEFAULT_DROPLET_LIQUIDITY,
        }
    }

    pub const fn crystal() -> Self {
        Self {
            dispersion: 0,
            corner_dispersion: 0,
            refraction: 50,
            bezel_depth: 28,
            pinch: 18,
            icon_warp: 45,
            magnify: 30,
            rim_glow: 82,
            dark_edge: 30,
            frost_blur: 0,
            size: 40,
            liquidity: 45,
        }
    }

    pub const fn prism() -> Self {
        Self {
            dispersion: 85,
            corner_dispersion: 45,
            refraction: 78,
            bezel_depth: 52,
            pinch: 48,
            icon_warp: 82,
            magnify: 55,
            rim_glow: 88,
            dark_edge: 52,
            frost_blur: 0,
            size: 62,
            liquidity: 65,
        }
    }

    pub const fn jelly() -> Self {
        Self {
            dispersion: 45,
            corner_dispersion: 35,
            refraction: 68,
            bezel_depth: 44,
            pinch: 38,
            icon_warp: 70,
            magnify: 72,
            rim_glow: 78,
            dark_edge: 45,
            frost_blur: 0,
            size: 75,
            liquidity: 95,
        }
    }
}

fn default_droplet_dispersion() -> u8 {
    DEFAULT_DROPLET_DISPERSION
}

fn default_droplet_corner_dispersion() -> u8 {
    DEFAULT_DROPLET_CORNER_DISPERSION
}

fn default_droplet_refraction() -> u8 {
    DEFAULT_DROPLET_REFRACTION
}

fn default_droplet_bezel_depth() -> u8 {
    DEFAULT_DROPLET_BEZEL_DEPTH
}

fn default_droplet_pinch() -> u8 {
    DEFAULT_DROPLET_PINCH
}

fn default_droplet_icon_warp() -> u8 {
    DEFAULT_DROPLET_ICON_WARP
}

fn default_droplet_magnify() -> u8 {
    DEFAULT_DROPLET_MAGNIFY
}

fn default_droplet_rim_glow() -> u8 {
    DEFAULT_DROPLET_RIM_GLOW
}

fn default_droplet_dark_edge() -> u8 {
    DEFAULT_DROPLET_DARK_EDGE
}

fn default_droplet_frost_blur() -> u8 {
    DEFAULT_DROPLET_FROST_BLUR
}

fn default_droplet_size() -> u8 {
    DEFAULT_DROPLET_SIZE
}

fn default_droplet_liquidity() -> u8 {
    DEFAULT_DROPLET_LIQUIDITY
}

fn default_stream_volume() -> u8 {
    100
}

fn default_one() -> u32 {
    1
}

fn default_wallpaper_preset_index() -> usize {
    crate::wallpaper::DEFAULT_WALLPAPER_PRESET_INDEX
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
    /// Liquid Glass Droplet Lab: chromatic rainbow dispersion 0..=100 (35 = iOS 26 default).
    #[serde(default = "default_droplet_dispersion")]
    pub droplet_dispersion: u8,
    /// Liquid Glass Droplet Lab: corner prism concentration 0..=100 (35 = iOS 26 default).
    #[serde(default = "default_droplet_corner_dispersion")]
    pub droplet_corner_dispersion: u8,
    /// Liquid Glass Droplet Lab: bezel lens refraction strength 0..=100 (60 = iOS 26 default).
    #[serde(default = "default_droplet_refraction")]
    pub droplet_refraction: u8,
    /// Liquid Glass Droplet Lab: refracting bezel width 0..=100 (35 = iOS 26 default).
    #[serde(default = "default_droplet_bezel_depth")]
    pub droplet_bezel_depth: u8,
    /// Liquid Glass Droplet Lab: top/bottom meniscus edge pinch 0..=100 (30 = iOS 26 default).
    #[serde(default = "default_droplet_pinch")]
    pub droplet_pinch: u8,
    /// Liquid Glass Droplet Lab: icon & label rim warp strength 0..=100 (60 = iOS 26 default).
    #[serde(default = "default_droplet_icon_warp")]
    pub droplet_icon_warp: u8,
    /// Liquid Glass Droplet Lab: convex lens magnification 0..=100 (40 = 1.06x iOS 26 default).
    #[serde(default = "default_droplet_magnify")]
    pub droplet_magnify: u8,
    /// Liquid Glass Droplet Lab: specular rim brightness 0..=100 (72 = iOS 26 default).
    #[serde(default = "default_droplet_rim_glow")]
    pub droplet_rim_glow: u8,
    /// Liquid Glass Droplet Lab: dark refractive contact edge 0..=100 (42 = iOS 26 default).
    #[serde(default = "default_droplet_dark_edge")]
    pub droplet_dark_edge: u8,
    /// Liquid Glass Droplet Lab: inner droplet frost/blur 0..=100 (0 = 100% crystal clear).
    #[serde(default = "default_droplet_frost_blur")]
    pub droplet_frost_blur: u8,
    /// Liquid Glass Droplet Lab: lifted droplet size / protrusion 0..=100 (45 = 70pt iOS 26 default).
    #[serde(default = "default_droplet_size")]
    pub droplet_size: u8,
    /// Liquid Glass Droplet Lab: elastic jelly bounce / liquidity 0..=100 (55 = iOS 26 default).
    #[serde(default = "default_droplet_liquidity")]
    pub droplet_liquidity: u8,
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
    /// Native Rust real behind-window Windows Desktop refraction (turn OFF for screen capture apps).
    #[serde(default = "default_true")]
    pub live_desktop_refraction: bool,
    /// Built-in wallpaper preset index when Live Desktop Refraction is OFF.
    #[serde(default = "default_wallpaper_preset_index")]
    pub wallpaper_preset_index: usize,
    /// Optional custom PNG/JPEG background wallpaper file path (empty = use built-in preset).
    #[serde(default)]
    pub custom_wallpaper_path: String,
    /// Optional custom output folder for both Screenshots and MP4 Recordings (empty = OS defaults).
    #[serde(default)]
    pub custom_save_dir: String,
    /// Last active Settings tab ("settings", "guide", "system", "about", "licenses").
    #[serde(default)]
    pub last_settings_tab: String,
    /// Last active Settings category ("performance" or "appearance").
    #[serde(default)]
    pub last_settings_section: String,
    /// Master toggle for all GPU Liquid Glass effects (default: true; turn OFF for 100% max FPS).
    #[serde(default = "default_true")]
    pub enable_glass_effect: bool,
    /// Master toggle for window open/minimize/close/expand animations (default: true).
    #[serde(default = "default_true")]
    pub enable_animations: bool,
    /// Tint all Settings row icons with the user's chosen Accent Color instead of default icon colors.
    #[serde(default)]
    pub accent_settings_icons: bool,
    /// Independent toggle for the floating TabBar Liquid Droplet effect (default: true).
    #[serde(default = "default_true")]
    pub droplet_enabled: bool,
    /// Independent toggle for Mini Glass Sliders (Slider / Toggle / Segmented Pill) (default: true).
    #[serde(default = "default_true")]
    pub mini_slider_enabled: bool,
    /// Mini Glass Slider: edge refraction strength 0..=100.
    #[serde(default = "default_mini_slider_refraction")]
    pub mini_slider_refraction: u8,
    /// Mini Glass Slider: chromatic rainbow dispersion 0..=100.
    #[serde(default = "default_mini_slider_dispersion")]
    pub mini_slider_dispersion: u8,
    /// Mini Glass Slider: specular rim highlight brightness 0..=100.
    #[serde(default = "default_mini_slider_rim_glow")]
    pub mini_slider_rim_glow: u8,
    /// Mini Glass Slider: dark refractive contact edge 0..=100.
    #[serde(default = "default_mini_slider_dark_edge")]
    pub mini_slider_dark_edge: u8,
    /// Mini Glass Slider: inner frost/blur 0..=100.
    #[serde(default = "default_mini_slider_frost_blur")]
    pub mini_slider_frost_blur: u8,
    /// Mini Glass Slider: elastic jelly liquidity 0..=100.
    #[serde(default = "default_mini_slider_liquidity")]
    pub mini_slider_liquidity: u8,
    /// Mini Glass Slider: lifted size / protrusion scale 0..=100 (50 = 1.00x default).
    #[serde(default = "default_mini_slider_lift_scale")]
    pub mini_slider_lift_scale: u8,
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
            droplet_dispersion: default_droplet_dispersion(),
            droplet_corner_dispersion: default_droplet_corner_dispersion(),
            droplet_refraction: default_droplet_refraction(),
            droplet_bezel_depth: default_droplet_bezel_depth(),
            droplet_pinch: default_droplet_pinch(),
            droplet_icon_warp: default_droplet_icon_warp(),
            droplet_magnify: default_droplet_magnify(),
            droplet_rim_glow: default_droplet_rim_glow(),
            droplet_dark_edge: default_droplet_dark_edge(),
            droplet_frost_blur: default_droplet_frost_blur(),
            droplet_size: default_droplet_size(),
            droplet_liquidity: default_droplet_liquidity(),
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
            wallpaper_preset_index: default_wallpaper_preset_index(),
            custom_wallpaper_path: String::new(),
            custom_save_dir: String::new(),
            last_settings_tab: String::new(),
            last_settings_section: String::new(),
            enable_glass_effect: true,
            enable_animations: true,
            accent_settings_icons: false,
            droplet_enabled: true,
            mini_slider_enabled: true,
            mini_slider_refraction: default_mini_slider_refraction(),
            mini_slider_dispersion: default_mini_slider_dispersion(),
            mini_slider_rim_glow: default_mini_slider_rim_glow(),
            mini_slider_dark_edge: default_mini_slider_dark_edge(),
            mini_slider_frost_blur: default_mini_slider_frost_blur(),
            mini_slider_liquidity: default_mini_slider_liquidity(),
            mini_slider_lift_scale: default_mini_slider_lift_scale(),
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

    /// Validates a user-provided custom output directory path.
    /// Returns `Ok(None)` for empty input (use OS defaults), `Ok(Some(PathBuf))` for a safe
    /// absolute path, or `Err(...)` for null-bytes, control characters, or relative paths.
    pub fn validate_custom_save_dir(raw: &str) -> Result<Option<std::path::PathBuf>, &'static str> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Ok(None);
        }
        if trimmed.chars().any(|c| c == '\0' || c.is_control()) {
            return Err("invalid_chars");
        }
        let path = std::path::Path::new(trimmed);
        if !path.is_absolute() {
            return Err("relative_path");
        }
        // Reject Windows device namespace prefixes (\\.\ or \\?\) for safety
        if trimmed.starts_with(r"\\.\") || trimmed.starts_with(r"\\?\") {
            return Err("device_prefix");
        }
        Ok(Some(path.to_path_buf()))
    }

    /// Normalizes a persisted Settings tab name to one of the known tab identifiers.
    pub fn normalize_settings_tab(raw: &str) -> String {
        match raw.trim().to_ascii_lowercase().as_str() {
            "settings" | "guide" | "system" | "about" | "licenses" => {
                raw.trim().to_ascii_lowercase()
            }
            _ => String::new(),
        }
    }

    /// Normalizes a persisted Settings category section ("performance" or "appearance").
    pub fn normalize_settings_section(raw: &str) -> String {
        match raw.trim().to_ascii_lowercase().as_str() {
            "performance" | "appearance" => raw.trim().to_ascii_lowercase(),
            _ => String::new(),
        }
    }

    /// Returns `true` when Fast Realtime Mode (ultra-low video latency) is active.
    /// Smooth Buffer is the default main mode (`smooth_buffer_mode == true`).
    pub fn is_fast_realtime_mode(&self) -> bool {
        !self.smooth_buffer_mode
    }

    /// Sets Fast Realtime Mode (inverts underlying `smooth_buffer_mode` for full settings.json compatibility).
    pub fn set_fast_realtime_mode(&mut self, enabled: bool) {
        self.smooth_buffer_mode = !enabled;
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
        self.droplet_dispersion = self.droplet_dispersion.min(100);
        self.droplet_corner_dispersion = self.droplet_corner_dispersion.min(100);
        self.droplet_refraction = self.droplet_refraction.min(100);
        self.droplet_bezel_depth = self.droplet_bezel_depth.min(100);
        self.droplet_pinch = self.droplet_pinch.min(100);
        self.droplet_icon_warp = self.droplet_icon_warp.min(100);
        self.droplet_magnify = self.droplet_magnify.min(100);
        self.droplet_rim_glow = self.droplet_rim_glow.min(100);
        self.droplet_dark_edge = self.droplet_dark_edge.min(100);
        self.droplet_frost_blur = self.droplet_frost_blur.min(100);
        self.droplet_size = self.droplet_size.min(100);
        self.droplet_liquidity = self.droplet_liquidity.min(100);
        self.mini_slider_refraction = self.mini_slider_refraction.min(100);
        self.mini_slider_dispersion = self.mini_slider_dispersion.min(100);
        self.mini_slider_rim_glow = self.mini_slider_rim_glow.min(100);
        self.mini_slider_dark_edge = self.mini_slider_dark_edge.min(100);
        self.mini_slider_frost_blur = self.mini_slider_frost_blur.min(100);
        self.mini_slider_liquidity = self.mini_slider_liquidity.min(100);
        self.mini_slider_lift_scale = self.mini_slider_lift_scale.min(100);
        self.preferred_network_interface = self.preferred_network_interface.trim().to_string();
        self.accent_color = Self::normalize_hex_color(&self.accent_color).unwrap_or_default();
        self.stream_volume = self.stream_volume.min(100);
        self.target_monitor = self.target_monitor.trim().to_string();
        self.custom_save_dir = match Self::validate_custom_save_dir(&self.custom_save_dir) {
            Ok(Some(p)) => p.to_string_lossy().to_string(),
            _ => String::new(),
        };
        self.last_settings_tab = Self::normalize_settings_tab(&self.last_settings_tab);
        self.last_settings_section = Self::normalize_settings_section(&self.last_settings_section);
        if self.recent_devices.len() > 10 {
            self.recent_devices.truncate(10);
        }
    }

    pub fn mini_slider_optics(&self) -> MiniSliderOptics {
        MiniSliderOptics {
            refraction: self.mini_slider_refraction,
            dispersion: self.mini_slider_dispersion,
            rim_glow: self.mini_slider_rim_glow,
            dark_edge: self.mini_slider_dark_edge,
            frost_blur: self.mini_slider_frost_blur,
            liquidity: self.mini_slider_liquidity,
            lift_scale: self.mini_slider_lift_scale,
        }
    }

    pub fn droplet_optics(&self) -> DropletOptics {
        DropletOptics {
            dispersion: self.droplet_dispersion,
            corner_dispersion: self.droplet_corner_dispersion,
            refraction: self.droplet_refraction,
            bezel_depth: self.droplet_bezel_depth,
            pinch: self.droplet_pinch,
            icon_warp: self.droplet_icon_warp,
            magnify: self.droplet_magnify,
            rim_glow: self.droplet_rim_glow,
            dark_edge: self.droplet_dark_edge,
            frost_blur: self.droplet_frost_blur,
            size: self.droplet_size,
            liquidity: self.droplet_liquidity,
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
            local_ip_address: String::new(),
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
