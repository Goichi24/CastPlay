use std::fs;
use std::path::{Path, PathBuf};

use crate::models::{default_device_name, AirPlaySettings};

/// Manages persistent AirPlaySettings at `%LocalAppData%\AirPlayReceiver\settings.json`
/// for full backward compatibility with CastPlay v1.4.1.
#[derive(Debug, Clone)]
pub struct SettingsService {
    pub app_data_folder: PathBuf,
    pub settings_file_path: PathBuf,
    pub default_engine_folder: PathBuf,
}

impl SettingsService {
    pub fn new() -> Self {
        let local_app_data = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| std::env::temp_dir());
        let app_data_folder = local_app_data.join("AirPlayReceiver");
        Self::with_base_dir(app_data_folder)
    }

    pub fn with_base_dir(app_data_folder: PathBuf) -> Self {
        let settings_file_path = app_data_folder.join("settings.json");
        let default_engine_folder = app_data_folder.join("engine");
        let _ = fs::create_dir_all(&app_data_folder);
        Self {
            app_data_folder,
            settings_file_path,
            default_engine_folder,
        }
    }

    pub fn load(&self) -> AirPlaySettings {
        if !self.settings_file_path.exists() {
            return AirPlaySettings::default();
        }
        match fs::read_to_string(&self.settings_file_path) {
            Ok(raw) => Self::deserialize_settings(&raw),
            Err(_) => AirPlaySettings::default(),
        }
    }

    /// Parses settings JSON cleanly, migrating v1.4.1 schemas (including integer enums and
    /// removed legacy fields like `StreamMode`) without failing or resetting user preferences.
    pub fn deserialize_settings(json_text: &str) -> AirPlaySettings {
        let cleaned = json_text.trim_start_matches('\u{feff}');
        match serde_json::from_str::<AirPlaySettings>(cleaned) {
            Ok(mut loaded) => {
                if loaded.device_name.trim().is_empty() {
                    loaded.device_name = default_device_name();
                }
                loaded.sanitize();
                loaded
            }
            Err(_) => AirPlaySettings::default(),
        }
    }

    pub fn save(&self, settings: &AirPlaySettings) -> Result<(), String> {
        let mut clean = settings.clone();
        clean.sanitize();

        fs::create_dir_all(&self.app_data_folder)
            .map_err(|e| format!("ไม่สามารถสร้างโฟลเดอร์ตั้งค่าได้: {e}"))?;

        let serialized = serde_json::to_string_pretty(&clean)
            .map_err(|e| format!("ไม่สามารถแปลงข้อมูลตั้งค่าเป็น JSON ได้: {e}"))?;

        // Atomic write via temp file to avoid corrupting settings.json on sudden power loss
        let tmp_path = self.settings_file_path.with_extension("json.tmp");
        fs::write(&tmp_path, serialized)
            .map_err(|e| format!("ไม่สามารถเขียนไฟล์ตั้งค่าชั่วคราวได้: {e}"))?;
        if let Err(_) = fs::rename(&tmp_path, &self.settings_file_path) {
            // Fallback for Windows if rename over existing fails
            fs::copy(&tmp_path, &self.settings_file_path)
                .map_err(|e| format!("ไม่สามารถบันทึกไฟล์ตั้งค่าได้: {e}"))?;
            let _ = fs::remove_file(&tmp_path);
        }

        Ok(())
    }

    pub fn trusted_clients_reg_path(&self) -> PathBuf {
        self.app_data_folder.join("trusted_clients.reg")
    }

    pub fn app_data_str(&self) -> &Path {
        &self.app_data_folder
    }
}

impl Default for SettingsService {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{AppThemeMode, DisplayMode};

    #[test]
    fn migrates_v1_4_1_json_with_stream_mode_and_integer_enums() {
        let v141_json = r#"{
            "DeviceName": "Goichi Living Room TV",
            "StreamMode": 1,
            "DisplayMode": 1,
            "Resolution": "2560x1440",
            "Fps": 30,
            "EnableHevc": true,
            "SmoothBufferMode": false,
            "AlwaysOnTop": true,
            "UseFixedPorts": true,
            "AutoStartReceiver": true,
            "Theme": 2,
            "CustomEnginePath": "C:\\Tools\\uxplay.exe",
            "PreventScreenSleep": false,
            "EnablePinProtection": true,
            "AccessPin": "4829",
            "RememberTrustedDevices": false,
            "VideoRotation": 270,
            "EnableMp4Recording": true
        }"#;

        let loaded = SettingsService::deserialize_settings(v141_json);
        assert_eq!(loaded.device_name, "Goichi Living Room TV");
        assert_eq!(loaded.display_mode, DisplayMode::FullScreen);
        assert_eq!(loaded.resolution, "2560x1440");
        assert_eq!(loaded.fps, 30);
        assert!(loaded.enable_hevc);
        assert!(!loaded.smooth_buffer_mode);
        assert!(loaded.always_on_top);
        assert!(loaded.use_fixed_ports);
        assert!(loaded.auto_start_receiver);
        assert_eq!(loaded.theme, AppThemeMode::Light);
        assert_eq!(loaded.custom_engine_path, "C:\\Tools\\uxplay.exe");
        assert!(!loaded.prevent_screen_sleep);
        assert!(loaded.enable_pin_protection);
        assert_eq!(loaded.access_pin, "4829");
        assert!(!loaded.remember_trusted_devices);
        assert!(loaded.enable_mp4_recording);
        assert_eq!(loaded.stream_volume, 100);
        assert_eq!(loaded.main_window_bounds, None);
        assert_eq!(loaded.display_window_bounds, None);
        assert_eq!(loaded.target_monitor, "");
        assert!(loaded.enable_connection_notifications);
        assert!(loaded.enable_connection_sound);
        assert!(loaded.recent_devices.is_empty());
        assert_eq!(loaded.glass_material_style, crate::models::GlassMaterialStyle::Regular);
        assert_eq!(loaded.glass_tint, 30);
    }

    #[test]
    fn recent_devices_dedups_increments_and_caps_at_ten() {
        use crate::models::{record_recent_device, RecentDeviceEntry};

        let mut list: Vec<RecentDeviceEntry> = Vec::new();
        for i in 1..=12 {
            assert!(record_recent_device(
                &mut list,
                &format!("iPhone {i}"),
                "iPhone 15 Pro",
                "iPhone16,1",
                i * 1000,
                10
            ));
        }
        assert_eq!(list.len(), 10);
        assert_eq!(list[0].name, "iPhone 12");
        assert_eq!(list[0].model, "iPhone 15 Pro");
        assert_eq!(list[0].model_id, "iPhone16,1");
        assert_eq!(list[9].name, "iPhone 3");

        // Reconnecting existing device moves to top and increments count
        assert!(record_recent_device(
            &mut list,
            "iphone 5",
            "iPhone 15 Pro",
            "iPhone16,1",
            99_000,
            10
        ));
        assert_eq!(list.len(), 10);
        assert_eq!(list[0].name, "iphone 5");
        assert_eq!(list[0].connection_count, 2);
        assert_eq!(list[0].last_connected_at_ms, 99_000);
        assert_eq!(list[0].first_connected_at_ms, 5000);

        // Blank names are ignored
        assert!(!record_recent_device(&mut list, "   ", "", "", 100_000, 10));

        // Recording session duration updates last, total, and capped session history
        use crate::models::record_recent_device_duration;
        assert!(record_recent_device_duration(&mut list, "iphone 5", 99_000, 125, 5));
        assert!(record_recent_device_duration(&mut list, "iphone 5", 250_000, 3661, 5));
        assert_eq!(list[0].last_duration_sec, 3661);
        assert_eq!(list[0].total_duration_sec, 3786);
        assert_eq!(list[0].sessions.len(), 2);
        assert_eq!(list[0].sessions[0].duration_sec, 3661);
    }

    #[test]
    fn pin_validation_and_normalization_rules() {
        assert!(!AirPlaySettings::is_valid_pin("0000"));
        assert!(!AirPlaySettings::is_valid_pin("123"));
        assert!(!AirPlaySettings::is_valid_pin("12345"));
        assert!(!AirPlaySettings::is_valid_pin("12a4"));
        assert!(!AirPlaySettings::is_valid_pin(""));
        assert!(AirPlaySettings::is_valid_pin("0001"));
        assert!(AirPlaySettings::is_valid_pin("1234"));
        assert!(AirPlaySettings::is_valid_pin("9999"));
        assert!(AirPlaySettings::is_valid_pin(" 0420 "));

        assert_eq!(AirPlaySettings::normalize_pin("0000"), "1234");
        assert_eq!(AirPlaySettings::normalize_pin("abcd"), "1234");
        assert_eq!(AirPlaySettings::normalize_pin("0001"), "0001");
        assert_eq!(AirPlaySettings::normalize_pin("9999"), "9999");
    }

    #[test]
    fn accent_color_normalization_and_dwm_conversion_rules() {
        assert_eq!(
            AirPlaySettings::normalize_hex_color("#38bdf8"),
            Some("#38BDF8".to_string())
        );
        assert_eq!(
            AirPlaySettings::normalize_hex_color("ff4d8d"),
            Some("#FF4D8D".to_string())
        );
        assert_eq!(
            AirPlaySettings::normalize_hex_color("#0af"),
            Some("#00AAFF".to_string())
        );
        assert_eq!(AirPlaySettings::normalize_hex_color(""), None);
        assert_eq!(AirPlaySettings::normalize_hex_color("not-a-hex"), None);
        assert_eq!(
            crate::services::system_check::abgr_dword_to_hex(0xFFD77800),
            "#0078D7"
        );
        assert_eq!(
            crate::services::system_check::argb_dword_to_hex(0xFF38BDF8),
            "#38BDF8"
        );
    }

    #[test]
    fn saves_and_reloads_roundtrip_without_stream_mode() {
        let dir = std::env::temp_dir().join(format!("castplay_test_{}", uuid::Uuid::new_v4()));
        let svc = SettingsService::with_base_dir(dir.clone());
        let mut s = AirPlaySettings::default();
        s.device_name = "Studio PC".into();
        s.access_pin = "0000".into(); // should normalize to 1234
        s.display_mode = DisplayMode::FullScreen;
        s.theme = AppThemeMode::Dark;
        s.glass_material_style = crate::models::GlassMaterialStyle::Frosted;
        s.glass_tint = 150; // should clamp to 100

        svc.save(&s).expect("save should succeed");
        let raw = fs::read_to_string(&svc.settings_file_path).unwrap();
        assert!(!raw.contains("StreamMode"));
        assert!(!raw.contains("VideoRotation"));
        assert!(raw.contains("GlassMaterialStyle"));
        assert!(raw.contains("GlassTint"));

        let reloaded = svc.load();
        assert_eq!(reloaded.device_name, "Studio PC");
        assert_eq!(reloaded.access_pin, "1234");
        assert_eq!(reloaded.display_mode, DisplayMode::FullScreen);
        assert_eq!(reloaded.theme, AppThemeMode::Dark);
        assert_eq!(reloaded.glass_material_style, crate::models::GlassMaterialStyle::Frosted);
        assert_eq!(reloaded.glass_tint, 100);

        let _ = fs::remove_dir_all(&dir);
    }
}
