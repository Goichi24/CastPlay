use std::path::PathBuf;
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;

use chrono::Utc;
use image::DynamicImage;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::{Mutex as AsyncMutex, Notify};
use tokio_util::sync::CancellationToken;

use crate::models::{
    record_recent_device, AirPlaySettings, AppLanguage, AppStateSnapshot, AppThemeMode,
    DisplayMode, DisplayStatePayload, DownloadProgressEvent, ReceiverState, SystemDiagnostics,
    ToastEvent, WindowBounds,
};
use crate::services::{
    audio_branding,
    diag_log::{self, DiagnosticLogBuffer, DEFAULT_DIAG_LOG_CAPACITY},
    engine_installer,
    native_window::{self, VideoLayerMode},
    power_sleep, screenshot,
    settings::SettingsService,
    startup, system_check, tray,
    uxplay::{UxPlayCallbacks, UxPlayService},
};

struct SharedState {
    settings: AirPlaySettings,
    diagnostics: SystemDiagnostics,
    receiver_state: ReceiverState,
    connected_device_name: String,
    run_at_windows_startup: bool,
    is_downloading_engine: bool,
    download_progress: f64,
    download_status: String,
    // Unified Display Mode state (embedded directly inside the main window)
    display_visible: bool,
    display_has_video: bool,
    display_is_paused: bool,
    display_overlay_open: bool,
    was_hidden_before_stream: bool,
    paused_base_frame: Option<DynamicImage>,
    paused_frame_data_url: Option<String>,
    connected_started_at_ms: Option<i64>,
    recording_started_at_ms: Option<i64>,
    stream_muted: bool,
}

pub struct AppCoordinator {
    app: AppHandle,
    pub settings_service: SettingsService,
    state: StdMutex<SharedState>,
    diag_log: DiagnosticLogBuffer,
    pending_logs: StdMutex<Vec<String>>,
    log_notify: Arc<Notify>,
    video_wake: Arc<Notify>,
    uxplay: Arc<UxPlayService>,
    pub video_host: native_window::VideoHostController,
    op_lock: AsyncMutex<()>,
    restart_cancel: StdMutex<Option<CancellationToken>>,
    download_cancel: StdMutex<Option<CancellationToken>>,
    watcher_cancel: StdMutex<Option<CancellationToken>>,
    bounds_save_cancel: StdMutex<Option<CancellationToken>>,
}

impl AppCoordinator {
    pub fn new(app: AppHandle) -> Arc<Self> {
        let settings_service = SettingsService::new();
        let initial_settings = settings_service.load();
        let run_at_startup = startup::is_startup_enabled();

        let shared = SharedState {
            settings: initial_settings,
            diagnostics: SystemDiagnostics::default(),
            receiver_state: ReceiverState::Stopped,
            connected_device_name: String::new(),
            run_at_windows_startup: run_at_startup,
            is_downloading_engine: false,
            download_progress: 0.0,
            download_status: String::new(),
            display_visible: false,
            display_has_video: false,
            display_is_paused: false,
            display_overlay_open: false,
            was_hidden_before_stream: false,
            paused_base_frame: None,
            paused_frame_data_url: None,
            connected_started_at_ms: None,
            recording_started_at_ms: None,
            stream_muted: false,
        };

        // Construct via Arc::new_cyclic so UxPlayService callbacks can hold a Weak<AppCoordinator>
        let coord = Arc::new_cyclic(|weak_self: &std::sync::Weak<Self>| {
            let w_state = weak_self.clone();
            let w_log = weak_self.clone();
            let w_dev = weak_self.clone();
            let w_audio = weak_self.clone();

            let uxplay = Arc::new(UxPlayService::new(UxPlayCallbacks {
                on_state: Arc::new(move |new_state| {
                    if let Some(c) = w_state.upgrade() {
                        c.handle_engine_state_changed(new_state);
                    }
                }),
                on_log: Arc::new(move |line| {
                    if let Some(c) = w_log.upgrade() {
                        c.enqueue_log(line);
                    }
                }),
                on_device: Arc::new(move |device_name| {
                    if let Some(c) = w_dev.upgrade() {
                        c.handle_connected_device_changed(device_name);
                    }
                }),
                on_audio_session_ready: Arc::new(move |pid| {
                    if let Some(c) = w_audio.upgrade() {
                        c.apply_audio_controls_to_pid(pid);
                    }
                }),
            }));

            Self {
                app,
                settings_service,
                state: StdMutex::new(shared),
                diag_log: DiagnosticLogBuffer::new(DEFAULT_DIAG_LOG_CAPACITY),
                pending_logs: StdMutex::new(Vec::new()),
                log_notify: Arc::new(Notify::new()),
                video_wake: Arc::new(Notify::new()),
                uxplay,
                video_host: native_window::VideoHostController::new(),
                op_lock: AsyncMutex::new(()),
                restart_cancel: StdMutex::new(None),
                download_cancel: StdMutex::new(None),
                watcher_cancel: StdMutex::new(None),
                bounds_save_cancel: StdMutex::new(None),
            }
        });

        // Start throttled log batch flusher (100ms cadence, max 60 lines per emit)
        coord.spawn_log_flusher();
        coord.log_event(
            "APP",
            &format!("CastPlay v{} initialized", env!("CARGO_PKG_VERSION")),
        );
        coord
    }

    fn spawn_log_flusher(self: &Arc<Self>) {
        let weak = Arc::downgrade(self);
        let notify = self.log_notify.clone();
        tauri::async_runtime::spawn(async move {
            loop {
                // Zero-CPU idle sleep until at least one log line arrives
                notify.notified().await;
                tokio::time::sleep(Duration::from_millis(100)).await;
                let Some(coord) = weak.upgrade() else {
                    break;
                };
                loop {
                    let batch: Vec<String> = {
                        let mut pend = coord.pending_logs.lock().unwrap_or_else(|e| e.into_inner());
                        if pend.is_empty() {
                            break;
                        }
                        let take_n = pend.len().min(60);
                        pend.drain(..take_n).collect()
                    };

                    let mut sanitized_batch = Vec::with_capacity(batch.len());
                    for line in batch {
                        let clean = coord.diag_log.push_raw(&line);
                        sanitized_batch.push(clean);
                    }

                    let _ = coord.app.emit("engine-logs-batch", &sanitized_batch);
                }
            }
        });
    }

    pub fn log_event(&self, category: &str, message: &str) {
        let ts = chrono::Local::now().format("%H:%M:%S");
        self.enqueue_log(format!("[{ts}] [{category}] {message}"));
    }

    pub fn enqueue_log(&self, line: String) {
        {
            let mut pend = self.pending_logs.lock().unwrap_or_else(|e| e.into_inner());
            if pend.len() < 1200 {
                pend.push(line);
            }
        }
        self.log_notify.notify_one();
    }

    pub fn get_logs(&self) -> Vec<String> {
        self.diag_log.snapshot()
    }

    pub fn build_diagnostic_report(&self) -> String {
        let (receiver_state, settings, diagnostics) = {
            let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            (
                guard.receiver_state,
                guard.settings.clone(),
                guard.diagnostics.clone(),
            )
        };
        let mut lines = self.diag_log.snapshot();
        {
            let pend = self.pending_logs.lock().unwrap_or_else(|e| e.into_inner());
            for line in pend.iter() {
                lines.push(diag_log::sanitize_log_line(line));
            }
        }
        diag_log::build_diagnostic_report(receiver_state, &settings, &diagnostics, &lines)
    }

    pub fn clear_logs(&self) {
        {
            let mut pend = self.pending_logs.lock().unwrap_or_else(|e| e.into_inner());
            pend.clear();
        }
        self.diag_log.clear();
        let _ = self.app.emit("engine-logs-cleared", ());
    }

    pub fn is_effective_dark_mode(&self) -> bool {
        let theme = {
            let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.settings.theme
        };
        match theme {
            AppThemeMode::Dark => true,
            AppThemeMode::Light => false,
            AppThemeMode::System => system_check::is_system_dark_mode(),
        }
    }

    pub fn glass_opacity(&self) -> u8 {
        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.settings.glass_opacity.min(100)
    }

    pub fn effective_language(&self) -> String {
        let lang = {
            let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.settings.language
        };
        match lang {
            AppLanguage::Th => "th".to_string(),
            AppLanguage::En => "en".to_string(),
            AppLanguage::Auto => system_check::detect_system_language().to_string(),
        }
    }

    pub fn apply_theme_to_windows(&self) {
        let is_dark = self.is_effective_dark_mode();
        let opacity = self.glass_opacity();
        if let Some(main) = self.app.get_webview_window("main") {
            tray::apply_backdrop_to_window(&main, is_dark, opacity);
        }
        if let Some(flyout) = self.app.get_webview_window("tray-flyout") {
            tray::apply_backdrop_to_window(&flyout, is_dark, opacity);
        }
    }

    pub fn set_glass_opacity_live(&self, opacity: u8, persist: bool) {
        let clamped = opacity.min(100);
        let settings_to_save = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.settings.glass_opacity = clamped;
            if persist {
                Some(guard.settings.clone())
            } else {
                None
            }
        };
        self.apply_theme_to_windows();
        if let Some(s) = settings_to_save {
            let _ = self.settings_service.save(&s);
            self.emit_state();
        }
    }

    /// Updates the accent color immediately across Main & Tray Flyout without restarting UxPlay.
    /// Empty string `""` switches back to following the Windows System Accent Color.
    pub fn set_accent_color_live(&self, raw_color: String, persist: bool) {
        let normalized = AirPlaySettings::normalize_hex_color(&raw_color).unwrap_or_default();
        let settings_to_save = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.settings.accent_color = normalized;
            if persist {
                Some(guard.settings.clone())
            } else {
                None
            }
        };
        if let Some(s) = settings_to_save {
            let _ = self.settings_service.save(&s);
        }
        self.emit_state();
    }

    /// Updates CastPlay's AirPlay stream volume (0..=100) live on `uxplay.exe`'s WASAPI session
    /// and syncs across Main Window and Tray Flyout.
    pub fn set_stream_volume(&self, volume: u8, persist: bool) {
        let clamped = volume.min(100);
        let (settings_to_save, unmuted_now) = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.settings.stream_volume = clamped;
            let unmuted = if clamped > 0 && guard.stream_muted {
                guard.stream_muted = false;
                true
            } else {
                false
            };
            let to_save = if persist {
                Some(guard.settings.clone())
            } else {
                None
            };
            (to_save, unmuted)
        };

        if let Some(pid) = self.uxplay.process_id() {
            std::thread::spawn(move || {
                let _ = audio_branding::set_process_audio_volume(pid, clamped);
                if unmuted_now {
                    let _ = audio_branding::set_process_audio_mute(pid, false);
                }
            });
        }

        if let Some(s) = settings_to_save {
            let _ = self.settings_service.save(&s);
        }
        self.emit_state();
        self.emit_display_state();
    }

    /// Toggles temporary audio mute on `uxplay.exe`'s WASAPI session and syncs UI across windows.
    pub fn toggle_stream_mute(&self) -> bool {
        let next_muted = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.stream_muted = !guard.stream_muted;
            guard.stream_muted
        };

        if let Some(pid) = self.uxplay.process_id() {
            std::thread::spawn(move || {
                let _ = audio_branding::set_process_audio_mute(pid, next_muted);
            });
        }

        self.log_event(
            "AUDIO",
            if next_muted {
                "Stream audio muted"
            } else {
                "Stream audio unmuted"
            },
        );
        self.emit_state();
        self.emit_display_state();
        next_muted
    }

    pub fn apply_audio_controls_to_pid(&self, pid: u32) {
        let (vol, muted) = {
            let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            (guard.settings.stream_volume, guard.stream_muted)
        };
        std::thread::spawn(move || {
            let _ = audio_branding::apply_audio_controls_for_process(pid, vol, muted);
        });
    }

    pub fn snapshot(&self) -> AppStateSnapshot {
        let is_dark = self.is_effective_dark_mode();
        let transparency_enabled = system_check::is_windows_transparency_enabled();
        let eff_lang = self.effective_language();
        let sys_accent = system_check::get_windows_system_accent_color();
        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let eff_accent = if guard.settings.accent_color.is_empty() {
            sys_accent.clone()
        } else {
            guard.settings.accent_color.clone()
        };
        AppStateSnapshot {
            receiver_state: guard.receiver_state,
            is_running: guard.receiver_state.is_running(),
            is_connected: guard.receiver_state == ReceiverState::Connected,
            connected_device_name: guard.connected_device_name.clone(),
            settings: guard.settings.clone(),
            run_at_windows_startup: guard.run_at_windows_startup,
            diagnostics: guard.diagnostics.clone(),
            is_downloading_engine: guard.is_downloading_engine,
            download_progress: guard.download_progress,
            download_status: guard.download_status.clone(),
            effective_dark_mode: is_dark,
            windows_transparency_enabled: transparency_enabled,
            effective_language: eff_lang,
            system_accent_color: sys_accent,
            effective_accent_color: eff_accent,
            stream_volume: guard.settings.stream_volume,
            stream_muted: guard.stream_muted,
            connected_started_at_ms: guard.connected_started_at_ms,
            is_recording: guard.settings.enable_mp4_recording && guard.receiver_state.is_running(),
            recording_started_at_ms: guard.recording_started_at_ms,
            app_version: env!("CARGO_PKG_VERSION").to_string(),
        }
    }

    pub fn display_snapshot(&self) -> DisplayStatePayload {
        let is_dark = self.is_effective_dark_mode();
        let eff_lang = self.effective_language();
        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let label = if !guard.connected_device_name.is_empty() {
            guard.connected_device_name.clone()
        } else {
            guard.settings.device_name.clone()
        };
        DisplayStatePayload {
            visible: guard.display_visible,
            device_name: label,
            display_mode: guard.settings.display_mode,
            always_on_top: guard.settings.always_on_top,
            is_recording: guard.settings.enable_mp4_recording && guard.receiver_state.is_running(),
            recording_started_at_ms: guard.recording_started_at_ms,
            has_video: guard.display_has_video,
            is_paused: guard.display_is_paused,
            paused_frame_data_url: guard.paused_frame_data_url.clone(),
            effective_dark_mode: is_dark,
            effective_language: eff_lang,
            stream_volume: guard.settings.stream_volume,
            stream_muted: guard.stream_muted,
            connected_started_at_ms: guard.connected_started_at_ms,
        }
    }

    pub fn emit_state(&self) {
        let snap = self.snapshot();
        let tooltip = match snap.receiver_state {
            ReceiverState::Stopped => "CastPlay — ยังไม่เปิดรับสัญญาณ".to_string(),
            ReceiverState::Starting => "CastPlay — กำลังเริ่มต้น...".to_string(),
            ReceiverState::WaitingForDevice => {
                format!("CastPlay — พร้อมรับสัญญาณ: {}", snap.settings.device_name)
            }
            ReceiverState::Connected => {
                if snap.connected_device_name.is_empty() {
                    "CastPlay — กำลังเชื่อมต่อ AirPlay".to_string()
                } else {
                    format!("CastPlay — เชื่อมต่อกับ {}", snap.connected_device_name)
                }
            }
            ReceiverState::Error => "CastPlay — เกิดข้อผิดพลาด".to_string(),
        };
        tray::update_tray_tooltip(&self.app, &tooltip);
        let _ = self.app.emit("app-state-changed", &snap);
    }

    pub fn emit_display_state(&self) {
        let payload = self.display_snapshot();
        let _ = self.app.emit("display-state-changed", &payload);
    }

    pub fn emit_toast(&self, message: impl Into<String>, kind: &str, action_tab: Option<&str>) {
        let _ = self.app.emit(
            "app-toast",
            ToastEvent {
                message: message.into(),
                kind: kind.to_string(),
                action_tab: action_tab.map(ToString::to_string),
            },
        );
    }

    pub async fn refresh_diagnostics(&self) -> SystemDiagnostics {
        let (custom_path, preferred_nic) = {
            let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            (
                guard.settings.custom_engine_path.clone(),
                guard.settings.preferred_network_interface.clone(),
            )
        };
        let svc = self.settings_service.clone();
        let diag = tokio::task::spawn_blocking(move || {
            system_check::run_diagnostics(&svc, Some(&custom_path), Some(&preferred_nic))
        })
        .await
        .unwrap_or_default();

        {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.diagnostics = diag.clone();
        }
        self.log_event(
            "NET",
            &format!(
                "Diagnostics refreshed: engine={}, adapter={}, bonjour_running={}",
                diag.engine_found, diag.network_interface_name, diag.bonjour_running
            ),
        );
        self.emit_state();
        diag
    }

    pub async fn update_settings(
        self: &Arc<Self>,
        mut new_settings: AirPlaySettings,
    ) -> Result<AppStateSnapshot, String> {
        new_settings.sanitize();

        let (
            needs_restart,
            restart_delay_ms,
            display_mode_changed,
            always_on_top_changed,
            visual_changed,
            sleep_changed,
            nic_changed,
        ) = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let old = &guard.settings;

            let name_changed = old.device_name != new_settings.device_name;
            let pin_changed = old.access_pin != new_settings.access_pin;
            let nic_ch = old.preferred_network_interface != new_settings.preferred_network_interface;
            let engine_args_changed = name_changed
                || nic_ch
                || old.resolution != new_settings.resolution
                || old.fps != new_settings.fps
                || old.enable_hevc != new_settings.enable_hevc
                || old.smooth_buffer_mode != new_settings.smooth_buffer_mode
                || old.use_fixed_ports != new_settings.use_fixed_ports
                || old.enable_pin_protection != new_settings.enable_pin_protection
                || (new_settings.enable_pin_protection
                    && (pin_changed
                        || old.remember_trusted_devices != new_settings.remember_trusted_devices))
                || old.enable_mp4_recording != new_settings.enable_mp4_recording
                || old.custom_engine_path != new_settings.custom_engine_path;

            let delay = if name_changed || pin_changed { 900 } else { 450 };
            let dm_changed = old.display_mode != new_settings.display_mode;
            let aot_changed = old.always_on_top != new_settings.always_on_top;
            let vis_changed = old.theme != new_settings.theme
                || old.glass_opacity != new_settings.glass_opacity;
            let s_changed = old.prevent_screen_sleep != new_settings.prevent_screen_sleep;
            let mon_changed = old.target_monitor != new_settings.target_monitor;

            guard.settings = new_settings.clone();
            let running = guard.receiver_state.is_running();
            (
                running && engine_args_changed,
                delay,
                dm_changed || mon_changed,
                aot_changed,
                vis_changed,
                s_changed,
                nic_ch,
            )
        };

        self.settings_service.save(&new_settings)?;

        if visual_changed {
            self.apply_theme_to_windows();
        }
        if sleep_changed {
            self.update_screen_sleep_prevention();
        }
        if display_mode_changed {
            self.apply_display_mode_to_window(new_settings.display_mode);
        }
        if always_on_top_changed {
            let in_display = {
                let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
                guard.display_visible
            };
            if in_display {
                if let Some(main_win) = self.app.get_webview_window("main") {
                    let _ = main_win.set_always_on_top(new_settings.always_on_top);
                }
            }
        }
        if nic_changed {
            self.refresh_diagnostics().await;
        }

        self.emit_state();
        self.emit_display_state();

        if needs_restart {
            self.schedule_debounced_restart(restart_delay_ms, None);
        }

        Ok(self.snapshot())
    }

    pub async fn set_run_at_startup(self: &Arc<Self>, enable: bool) -> Result<AppStateSnapshot, String> {
        let ok = startup::set_startup_enabled(enable);
        if !ok {
            return Err("ไม่สามารถตั้งค่า Start with Windows ได้".to_string());
        }

        let mut auto_start_updated = None;
        {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.run_at_windows_startup = enable;
            if enable && !guard.settings.auto_start_receiver {
                guard.settings.auto_start_receiver = true;
                auto_start_updated = Some(guard.settings.clone());
            }
        }
        if let Some(s) = auto_start_updated {
            let _ = self.settings_service.save(&s);
        }
        self.emit_state();
        Ok(self.snapshot())
    }

    pub async fn toggle_receiver(self: &Arc<Self>) -> Result<(), String> {
        let running = {
            let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.receiver_state.is_running()
        };
        if running {
            self.stop_receiver().await;
            Ok(())
        } else {
            self.start_receiver().await
        }
    }

    pub async fn start_receiver(self: &Arc<Self>) -> Result<(), String> {
        self.cancel_pending_restart();
        let _guard = self.op_lock.lock().await;
        self.start_receiver_core(CancellationToken::new()).await
    }

    async fn start_receiver_core(
        self: &Arc<Self>,
        cancel: CancellationToken,
    ) -> Result<(), String> {
        if cancel.is_cancelled() {
            return Ok(());
        }

        let diag = self.refresh_diagnostics().await;
        if cancel.is_cancelled() {
            return Ok(());
        }

        if !diag.engine_found || diag.engine_path.is_empty() {
            {
                let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
                guard.receiver_state = ReceiverState::Error;
            }
            self.emit_state();
            self.emit_toast(
                "ยังไม่พบ AirPlay Engine (uxplay.exe) — คลิกเพื่อไปหน้าติดตั้งและระบบ",
                "error",
                Some("system"),
            );
            return Err("ยังไม่พบไฟล์ uxplay.exe".to_string());
        }

        let settings = {
            let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.settings.clone()
        };

        let exe_path = PathBuf::from(&diag.engine_path);
        let mac = if diag.physical_mac_address.is_empty() {
            None
        } else {
            Some(diag.physical_mac_address.as_str())
        };
        let ip = Some(diag.local_ip_address.as_str());

        self.uxplay
            .start(
                &exe_path,
                &settings,
                mac,
                ip,
                Some(self.settings_service.app_data_str()),
            )
            .await;

        self.start_video_window_watcher();
        Ok(())
    }

    pub async fn stop_receiver(self: &Arc<Self>) {
        self.cancel_pending_restart();
        let _guard = self.op_lock.lock().await;
        self.stop_receiver_core().await;
    }

    async fn stop_receiver_core(&self) {
        self.stop_video_window_watcher();
        power_sleep::restore_default();
        self.uxplay.stop().await;
        self.hide_display_window();
    }

    fn cancel_pending_restart(&self) {
        let old = {
            let mut guard = self.restart_cancel.lock().unwrap_or_else(|e| e.into_inner());
            guard.take()
        };
        if let Some(tok) = old {
            tok.cancel();
        }
    }

    pub fn schedule_debounced_restart(
        self: &Arc<Self>,
        delay_ms: u64,
        toast_message: Option<String>,
    ) {
        let token = CancellationToken::new();
        {
            let mut guard = self.restart_cancel.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(prev) = guard.replace(token.clone()) {
                prev.cancel();
            }
        }

        let this = self.clone();
        tauri::async_runtime::spawn(async move {
            if delay_ms > 0 {
                tokio::select! {
                    _ = token.cancelled() => return,
                    _ = tokio::time::sleep(Duration::from_millis(delay_ms)) => {}
                }
            }
            if token.is_cancelled() {
                return;
            }
            let still_running = {
                let guard = this.state.lock().unwrap_or_else(|e| e.into_inner());
                guard.receiver_state.is_running()
            };
            if !still_running {
                return;
            }

            if let Some(msg) = toast_message {
                this.emit_toast(msg, "info", None);
            }

            let _guard = this.op_lock.lock().await;
            if token.is_cancelled() {
                return;
            }

            this.stop_receiver_core().await;

            tokio::select! {
                _ = token.cancelled() => return,
                _ = tokio::time::sleep(Duration::from_millis(300)) => {}
            }
            if token.is_cancelled() {
                return;
            }

            let _ = this.start_receiver_core(token).await;
        });
    }

    pub fn clear_recent_devices(&self) -> Result<AppStateSnapshot, String> {
        let updated = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.settings.recent_devices.clear();
            guard.settings.clone()
        };
        self.settings_service.save(&updated)?;
        self.emit_state();
        Ok(self.snapshot())
    }

    fn notify_connection_event(&self, connected: bool, device_name: &str) {
        let (enable_notif, enable_sound, lang) = {
            let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            (
                guard.settings.enable_connection_notifications,
                guard.settings.enable_connection_sound,
                self.effective_language(),
            )
        };

        if enable_sound {
            play_connection_sound(connected);
        }

        if !enable_notif {
            return;
        }

        let is_en = lang == "en";
        let label = if device_name.trim().is_empty() {
            if is_en { "Apple Device" } else { "อุปกรณ์ Apple" }
        } else {
            device_name.trim()
        };

        let (title, body) = if connected {
            if is_en {
                ("CastPlay — Connected", format!("{label} is now mirroring"))
            } else {
                ("CastPlay — เชื่อมต่อแล้ว", format!("{label} เริ่มสะท้อนหน้าจอแล้ว"))
            }
        } else if is_en {
            ("CastPlay — Disconnected", format!("{label} disconnected"))
        } else {
            ("CastPlay — ตัดการเชื่อมต่อแล้ว", format!("{label} หยุดการสะท้อนหน้าจอแล้ว"))
        };

        self.emit_toast(body.clone(), if connected { "success" } else { "info" }, None);

        // Also send a native Windows notification so the user is alerted even when hidden in Tray
        use tauri_plugin_notification::NotificationExt;
        let _ = self.app.notification().builder().title(title).body(&body).show();
    }

    fn handle_engine_state_changed(self: &Arc<Self>, new_state: ReceiverState) {
        let (should_open_display, should_close_display, just_connected, just_disconnected, dev_snapshot) = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let prev_state = guard.receiver_state;
            let prev_dev = guard.connected_device_name.clone();
            guard.receiver_state = new_state;
            let now_ms = Utc::now().timestamp_millis();
            if new_state == ReceiverState::Connected {
                if guard.connected_started_at_ms.is_none() {
                    guard.connected_started_at_ms = Some(now_ms);
                }
                if guard.settings.enable_mp4_recording && guard.recording_started_at_ms.is_none() {
                    guard.recording_started_at_ms = Some(now_ms);
                }
            } else {
                guard.connected_started_at_ms = None;
                guard.recording_started_at_ms = None;
            }
            (
                new_state == ReceiverState::Connected,
                matches!(new_state, ReceiverState::Stopped | ReceiverState::Error),
                prev_state != ReceiverState::Connected && new_state == ReceiverState::Connected,
                prev_state == ReceiverState::Connected && new_state != ReceiverState::Connected,
                prev_dev,
            )
        };

        self.log_event("APP", &format!("Receiver state -> {new_state:?}"));
        self.update_screen_sleep_prevention();

        if just_connected {
            self.notify_connection_event(true, &dev_snapshot);
        } else if just_disconnected {
            self.notify_connection_event(false, &dev_snapshot);
        }

        if should_open_display {
            self.video_wake.notify_one();
            self.show_display_window();
        } else if should_close_display {
            self.stop_video_window_watcher();
            self.hide_display_window();
        }

        if new_state == ReceiverState::Error {
            self.emit_toast(
                "UxPlay หยุดทำงานผิดปกติ — ตรวจสอบ Log ในหน้าติดตั้งและระบบ",
                "error",
                Some("system"),
            );
        }

        self.emit_state();
        self.emit_display_state();
    }

    fn handle_connected_device_changed(&self, device_name: String) {
        let settings_to_save = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.connected_device_name = device_name.clone();
            if !device_name.trim().is_empty()
                && record_recent_device(
                    &mut guard.settings.recent_devices,
                    &device_name,
                    Utc::now().timestamp_millis(),
                    10,
                )
            {
                Some(guard.settings.clone())
            } else {
                None
            }
        };
        if let Some(s) = settings_to_save {
            let _ = self.settings_service.save(&s);
        }
        self.emit_state();
        self.emit_display_state();
    }

    fn update_screen_sleep_prevention(&self) {
        let (state, setting_enabled) = {
            let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            (guard.receiver_state, guard.settings.prevent_screen_sleep)
        };
        let should_prevent = power_sleep::should_prevent_sleep(state, setting_enabled);
        if power_sleep::set_prevent_sleep(should_prevent) {
            if should_prevent {
                self.log_event(
                    "POWER",
                    "Prevent screen sleep ENABLED (active AirPlay mirroring)",
                );
            } else {
                self.log_event(
                    "POWER",
                    &format!("Prevent screen sleep DISABLED (state={state:?}, setting={setting_enabled})"),
                );
            }
        }
    }

    // ==================== UNIFIED DISPLAY MODE (EMBEDDED IN MAIN WINDOW) ====================

    fn current_video_layer_mode(&self) -> VideoLayerMode {
        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if !guard.display_visible || guard.display_is_paused || guard.display_overlay_open {
            VideoLayerMode::Hidden
        } else {
            VideoLayerMode::Top
        }
    }

    fn start_video_window_watcher(self: &Arc<Self>) {
        self.stop_video_window_watcher();
        let cancel = CancellationToken::new();
        {
            let mut guard = self.watcher_cancel.lock().unwrap_or_else(|e| e.into_inner());
            *guard = Some(cancel.clone());
        }

        let this = self.clone();
        let wake = self.video_wake.clone();
        tauri::async_runtime::spawn(async move {
            loop {
                // Fast 35ms polling when connecting/displaying so video attaches instantly;
                // relaxed 300ms while idle waiting for device (wakes instantly via `wake`),
                // and 500ms once embedded (zero CPU waste during active 60 FPS streaming).
                let is_connecting_or_visible = {
                    let guard = this.state.lock().unwrap_or_else(|e| e.into_inner());
                    guard.display_visible || guard.receiver_state == ReceiverState::Connected
                };
                let poll_ms = if this.video_host.has_embedded_video() {
                    500
                } else if is_connecting_or_visible {
                    35
                } else {
                    300
                };
                tokio::select! {
                    _ = cancel.cancelled() => break,
                    _ = wake.notified() => {}
                    _ = tokio::time::sleep(Duration::from_millis(poll_ms)) => {}
                }
                if cancel.is_cancelled() {
                    break;
                }
                {
                    let Some(pid) = this.uxplay.process_id() else {
                        continue;
                    };

                    let (display_visible, is_fullscreen) = {
                        let guard = this.state.lock().unwrap_or_else(|e| e.into_inner());
                        (
                            guard.display_visible,
                            guard.settings.display_mode == DisplayMode::FullScreen,
                        )
                    };
                    let layer_mode = this.current_video_layer_mode();

                    if !this.video_host.has_embedded_video() {
                        if display_visible && this.video_host.has_had_video_and_lost_it() {
                            this.hide_display_window();
                            continue;
                        }

                        let video_hwnd = native_window::find_video_window_for_process(pid);
                        if video_hwnd != 0 {
                            if !display_visible {
                                this.show_display_window();
                                tokio::time::sleep(Duration::from_millis(15)).await;
                            }

                            let c = this.clone();
                            let (tx, rx) = tokio::sync::oneshot::channel::<bool>();
                            let _ = this.app.run_on_main_thread(move || {
                                let mut attached = false;
                                if let Some(main_win) = c.app.get_webview_window("main") {
                                    #[cfg(windows)]
                                    if let Ok(hwnd) = main_win.hwnd() {
                                        let mode_now = c.current_video_layer_mode();
                                        attached = c.video_host.attach(
                                            hwnd.0 as isize,
                                            video_hwnd,
                                            44,
                                            is_fullscreen,
                                            mode_now != VideoLayerMode::Hidden,
                                        );
                                    }
                                }
                                let _ = tx.send(attached);
                            });

                            if rx.await.unwrap_or(false) {
                                {
                                    let mut guard = this.state.lock().unwrap_or_else(|e| e.into_inner());
                                    guard.display_has_video = true;
                                    if guard.receiver_state != ReceiverState::Connected {
                                        guard.receiver_state = ReceiverState::Connected;
                                        if guard.settings.enable_mp4_recording && guard.recording_started_at_ms.is_none() {
                                            guard.recording_started_at_ms = Some(Utc::now().timestamp_millis());
                                        }
                                    }
                                }
                                this.sync_display_window_layout();
                                this.update_screen_sleep_prevention();
                                this.emit_state();
                                this.emit_display_state();
                            }
                        }
                    } else if display_visible {
                        if let Some(main_win) = this.app.get_webview_window("main") {
                            #[cfg(windows)]
                            if let Ok(hwnd) = main_win.hwnd() {
                                this.video_host.update_layout(hwnd.0 as isize, is_fullscreen, layer_mode);
                            }
                        }
                    }
                }
            }
        });
    }

    fn stop_video_window_watcher(&self) {
        let old = {
            let mut guard = self.watcher_cancel.lock().unwrap_or_else(|e| e.into_inner());
            guard.take()
        };
        if let Some(tok) = old {
            tok.cancel();
        }
    }

    /// Restores the main Home window bounds from `settings.json`, verifying it is visible on
    /// currently connected monitors (auto-centers on primary if the previous monitor was unplugged).
    pub fn restore_main_window_bounds(&self, main_win: &tauri::WebviewWindow) {
        let saved = {
            let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.settings.main_window_bounds.clone()
        };
        let monitors = native_window::enumerate_monitors();
        if let Some(bounds) =
            native_window::validate_or_center_bounds(saved.as_ref(), &monitors, "", 440, 540)
        {
            if saved.is_some() {
                let _ = main_win.set_size(tauri::PhysicalSize::new(bounds.width, bounds.height));
            }
            let _ = main_win.set_position(tauri::PhysicalPosition::new(bounds.x, bounds.y));
        }
    }

    /// Debounced persistence of the main or display window bounds (500ms) when moved or resized.
    pub fn schedule_persist_window_bounds(self: &Arc<Self>, win: &tauri::WebviewWindow) {
        if win.is_minimized().unwrap_or(false)
            || win.is_maximized().unwrap_or(false)
            || win.is_fullscreen().unwrap_or(false)
            || !win.is_visible().unwrap_or(false)
        {
            return;
        }
        let (in_display, overlay_open) = {
            let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            (guard.display_visible, guard.display_overlay_open)
        };
        // Skip saving temporary Gear Settings expanded window size
        if overlay_open {
            return;
        }

        let Ok(pos) = win.outer_position() else {
            return;
        };
        let Ok(size) = win.outer_size() else {
            return;
        };
        if size.width < 320 || size.height < 240 {
            return;
        }

        let bounds = WindowBounds {
            x: pos.x,
            y: pos.y,
            width: size.width,
            height: size.height,
        };

        let token = CancellationToken::new();
        {
            let mut guard = self
                .bounds_save_cancel
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            if let Some(prev) = guard.replace(token.clone()) {
                prev.cancel();
            }
        }

        let this = self.clone();
        tauri::async_runtime::spawn(async move {
            tokio::select! {
                _ = token.cancelled() => return,
                _ = tokio::time::sleep(Duration::from_millis(500)) => {}
            }
            if token.is_cancelled() {
                return;
            }
            let settings_to_save = {
                let mut guard = this.state.lock().unwrap_or_else(|e| e.into_inner());
                if in_display {
                    if guard.settings.display_window_bounds.as_ref() == Some(&bounds) {
                        return;
                    }
                    guard.settings.display_window_bounds = Some(bounds);
                } else {
                    if guard.settings.main_window_bounds.as_ref() == Some(&bounds) {
                        return;
                    }
                    guard.settings.main_window_bounds = Some(bounds);
                }
                guard.settings.clone()
            };
            let _ = this.settings_service.save(&settings_to_save);
        });
    }

    pub fn show_display_window(&self) {
        let (already_visible, mode, always_on_top, saved_display_bounds, target_monitor) = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let already = guard.display_visible;
            guard.display_visible = true;
            guard.display_overlay_open = false;
            (
                already,
                guard.settings.display_mode,
                guard.settings.always_on_top,
                guard.settings.display_window_bounds.clone(),
                guard.settings.target_monitor.clone(),
            )
        };

        if !already_visible {
            let app = self.app.clone();
            let was_hidden = app
                .get_webview_window("main")
                .map(|w| !w.is_visible().unwrap_or(true))
                .unwrap_or(false);
            {
                let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
                guard.was_hidden_before_stream = was_hidden;
            }

            let is_dark = self.is_effective_dark_mode();
            let opacity = self.glass_opacity();
            let monitors = native_window::enumerate_monitors();
            let _ = self.app.run_on_main_thread(move || {
                if let Some(main_win) = app.get_webview_window("main") {
                    let _ = main_win.set_skip_taskbar(false);
                    let _ = main_win.show();
                    let _ = main_win.unminimize();
                    if mode == DisplayMode::FullScreen {
                        if let Some(mon) =
                            native_window::resolve_preferred_monitor(&monitors, &target_monitor)
                        {
                            let _ = main_win.set_fullscreen(false);
                            let _ = main_win
                                .set_position(tauri::PhysicalPosition::new(mon.work_x + 40, mon.work_y + 40));
                        }
                        let _ = main_win.set_fullscreen(true);
                    } else {
                        let _ = main_win.set_fullscreen(false);
                        if !main_win.is_maximized().unwrap_or(false) {
                            if let Some(bounds) = native_window::validate_or_center_bounds(
                                saved_display_bounds.as_ref(),
                                &monitors,
                                &target_monitor,
                                1120,
                                680,
                            ) {
                                let _ = main_win.set_size(tauri::PhysicalSize::new(
                                    bounds.width,
                                    bounds.height,
                                ));
                                let _ = main_win
                                    .set_position(tauri::PhysicalPosition::new(bounds.x, bounds.y));
                            } else {
                                let _ = main_win.set_size(tauri::LogicalSize::new(1120.0, 680.0));
                                let _ = main_win.center();
                            }
                        }
                    }
                    let _ = main_win.set_always_on_top(always_on_top);
                    tray::apply_backdrop_to_window(&main_win, is_dark, opacity);
                    let _ = main_win.set_focus();
                }
            });
        }
        self.emit_display_state();
    }

    pub fn hide_display_window(&self) {
        self.video_host.reset_session();
        let (was_visible, was_hidden_before, overlay_open, saved_main_bounds) = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let prev = guard.display_visible;
            let hidden_before = guard.was_hidden_before_stream;
            let ov = guard.display_overlay_open;
            let main_b = guard.settings.main_window_bounds.clone();
            guard.display_visible = false;
            guard.display_has_video = false;
            guard.display_is_paused = false;
            guard.was_hidden_before_stream = false;
            guard.paused_base_frame = None;
            guard.paused_frame_data_url = None;
            guard.recording_started_at_ms = None;
            (prev, hidden_before, ov, main_b)
        };

        if was_visible {
            let app = self.app.clone();
            let is_dark = self.is_effective_dark_mode();
            let opacity = self.glass_opacity();
            let monitors = native_window::enumerate_monitors();
            let _ = self.app.run_on_main_thread(move || {
                if let Some(main_win) = app.get_webview_window("main") {
                    let _ = main_win.set_fullscreen(false);
                    let _ = main_win.set_always_on_top(false);
                    if was_hidden_before {
                        let _ = main_win.set_skip_taskbar(true);
                        let _ = main_win.hide();
                    } else if !main_win.is_maximized().unwrap_or(false) {
                        if overlay_open {
                            let _ = main_win.set_size(tauri::LogicalSize::new(820.0, 620.0));
                            let _ = main_win.center();
                        } else if let Some(bounds) = native_window::validate_or_center_bounds(
                            saved_main_bounds.as_ref(),
                            &monitors,
                            "",
                            440,
                            540,
                        ) {
                            let _ = main_win
                                .set_size(tauri::PhysicalSize::new(bounds.width, bounds.height));
                            let _ = main_win
                                .set_position(tauri::PhysicalPosition::new(bounds.x, bounds.y));
                        } else {
                            let _ = main_win.set_size(tauri::LogicalSize::new(440.0, 540.0));
                            let _ = main_win.center();
                        }
                    }
                    tray::apply_backdrop_to_window(&main_win, is_dark, opacity);
                }
            });
        }
        self.emit_display_state();
    }

    pub fn set_display_overlay_open(&self, open: bool) {
        {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.display_overlay_open = open;
        }
        self.sync_display_window_layout();
    }

    pub fn apply_display_mode_to_window(&self, mode: DisplayMode) {
        let (in_display, saved_display_bounds, target_monitor) = {
            let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            (
                guard.display_visible,
                guard.settings.display_window_bounds.clone(),
                guard.settings.target_monitor.clone(),
            )
        };
        if !in_display {
            return;
        }
        let is_fullscreen = mode == DisplayMode::FullScreen;
        let layer_mode = self.current_video_layer_mode();
        let app = self.app.clone();
        let vh = self.video_host.clone();
        let is_dark = self.is_effective_dark_mode();
        let opacity = self.glass_opacity();
        let monitors = native_window::enumerate_monitors();
        let _ = self.app.run_on_main_thread(move || {
            if let Some(main_win) = app.get_webview_window("main") {
                if is_fullscreen {
                    let _ = main_win.set_fullscreen(false);
                    if let Some(mon) =
                        native_window::resolve_preferred_monitor(&monitors, &target_monitor)
                    {
                        let _ = main_win.set_position(tauri::PhysicalPosition::new(
                            mon.work_x + 40,
                            mon.work_y + 40,
                        ));
                    }
                    let _ = main_win.set_fullscreen(true);
                } else {
                    let _ = main_win.set_fullscreen(false);
                    if !main_win.is_maximized().unwrap_or(false) {
                        if let Some(bounds) = native_window::validate_or_center_bounds(
                            saved_display_bounds.as_ref(),
                            &monitors,
                            &target_monitor,
                            1120,
                            680,
                        ) {
                            let _ = main_win
                                .set_size(tauri::PhysicalSize::new(bounds.width, bounds.height));
                            let _ = main_win
                                .set_position(tauri::PhysicalPosition::new(bounds.x, bounds.y));
                        } else {
                            let _ = main_win.set_size(tauri::LogicalSize::new(1120.0, 680.0));
                        }
                    }
                }
                tray::apply_backdrop_to_window(&main_win, is_dark, opacity);
                #[cfg(windows)]
                if let Ok(hwnd) = main_win.hwnd() {
                    vh.update_layout(hwnd.0 as isize, is_fullscreen, layer_mode);
                }
            }
        });
    }

    pub fn sync_display_window_layout(&self) {
        let (is_fullscreen, has_video) = {
            let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            (
                guard.settings.display_mode == DisplayMode::FullScreen,
                guard.display_has_video || self.video_host.has_embedded_video(),
            )
        };
        if !has_video {
            return;
        }
        let layer_mode = self.current_video_layer_mode();
        if let Some(main_win) = self.app.get_webview_window("main") {
            #[cfg(windows)]
            if let Ok(hwnd) = main_win.hwnd() {
                self.video_host
                    .update_layout(hwnd.0 as isize, is_fullscreen, layer_mode);
            }
        }
    }

    pub async fn set_display_mode_from_display(self: &Arc<Self>, mode: DisplayMode) {
        let settings = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.settings.display_mode = mode;
            guard.settings.clone()
        };
        let _ = self.settings_service.save(&settings);
        self.apply_display_mode_to_window(mode);
        self.emit_state();
        self.emit_display_state();
    }

    pub async fn toggle_always_on_top_from_display(self: &Arc<Self>) -> bool {
        let (next, settings, in_display) = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.settings.always_on_top = !guard.settings.always_on_top;
            (
                guard.settings.always_on_top,
                guard.settings.clone(),
                guard.display_visible,
            )
        };
        let _ = self.settings_service.save(&settings);
        if in_display {
            if let Some(main_win) = self.app.get_webview_window("main") {
                let _ = main_win.set_always_on_top(next);
            }
        }
        self.emit_state();
        self.emit_display_state();
        next
    }

    pub async fn toggle_pause(self: &Arc<Self>) -> Result<bool, String> {
        let (currently_paused, has_video, is_fullscreen) = {
            let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            (
                guard.display_is_paused,
                guard.display_has_video || self.video_host.has_embedded_video(),
                guard.settings.display_mode == DisplayMode::FullScreen,
            )
        };

        if !has_video {
            return Err("ยังไม่มีภาพให้หยุดชั่วคราว".to_string());
        }

        if currently_paused {
            {
                let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
                guard.display_is_paused = false;
                guard.paused_base_frame = None;
                guard.paused_frame_data_url = None;
            }
            self.sync_display_window_layout();
            self.emit_display_state();
            return Ok(false);
        }

        let captured = self.capture_current_frame_cropped(is_fullscreen).await?;
        let display_img = captured.clone();
        let data_url =
            tokio::task::spawn_blocking(move || screenshot::encode_data_url_jpeg(&display_img))
                .await
                .map_err(|e| e.to_string())??;

        {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.display_is_paused = true;
            guard.paused_base_frame = Some(captured);
            guard.paused_frame_data_url = Some(data_url);
        }

        self.sync_display_window_layout();
        self.emit_display_state();
        Ok(true)
    }

    pub async fn capture_and_save_screenshot(&self, target_path: PathBuf) -> Result<(u32, u32), String> {
        let (is_paused, base_img, is_fullscreen) = {
            let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            (
                guard.display_is_paused,
                guard.paused_base_frame.clone(),
                guard.settings.display_mode == DisplayMode::FullScreen,
            )
        };

        let final_img = if is_paused {
            if let Some(base) = base_img {
                base
            } else {
                self.capture_current_frame_cropped(is_fullscreen).await?
            }
        } else {
            self.capture_current_frame_cropped(is_fullscreen).await?
        };

        tokio::task::spawn_blocking(move || screenshot::save_image_to_path(&final_img, &target_path))
            .await
            .map_err(|e| e.to_string())?
    }

    async fn capture_current_frame_cropped(&self, is_fullscreen: bool) -> Result<DynamicImage, String> {
        let ux = self.uxplay.clone();
        let canvas_rect = self
            .app
            .get_webview_window("main")
            .and_then(|main_win| {
                #[cfg(windows)]
                {
                    main_win.hwnd().ok().and_then(|h| {
                        native_window::get_video_canvas_screen_rect(
                            h.0 as isize,
                            44,
                            is_fullscreen,
                        )
                    })
                }
                #[cfg(not(windows))]
                {
                    None
                }
            });

        tokio::task::spawn_blocking(move || {
            if let Some(jpeg_bytes) = ux.try_read_latest_snapshot_bytes() {
                if let Some(cropped) = screenshot::decode_and_crop_jpeg(&jpeg_bytes) {
                    return Ok(cropped);
                }
            }
            if let Some((x, y, w, h)) = canvas_rect {
                if let Some(raw) = screenshot::capture_screen_region(x, y, w, h) {
                    return Ok(screenshot::auto_crop_black_bars(&raw));
                }
            }
            Err("ไม่สามารถแคปภาพจากหน้าจอได้ในขณะนี้".to_string())
        })
        .await
        .map_err(|e| e.to_string())?
    }

    // ==================== ENGINE DOWNLOAD & FIREWALL ====================

    pub async fn download_engine(self: &Arc<Self>) -> Result<String, String> {
        let cancel = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if guard.is_downloading_engine {
                return Err("กำลังดาวน์โหลด Engine อยู่แล้ว".to_string());
            }
            guard.is_downloading_engine = true;
            guard.download_progress = 0.0;
            guard.download_status = "กำลังเตรียมการดาวน์โหลด...".to_string();
            let c = CancellationToken::new();
            let mut dc = self.download_cancel.lock().unwrap_or_else(|e| e.into_inner());
            *dc = Some(c.clone());
            c
        };
        self.emit_state();

        let this = self.clone();
        let svc = self.settings_service.clone();
        let res = engine_installer::download_and_install(&svc, cancel, move |pct, status| {
            {
                let mut guard = this.state.lock().unwrap_or_else(|e| e.into_inner());
                guard.download_progress = pct;
                guard.download_status = status.clone();
            }
            let _ = this.app.emit(
                "engine-download-progress",
                DownloadProgressEvent {
                    is_downloading: true,
                    percent: pct,
                    status,
                },
            );
        })
        .await;

        {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.is_downloading_engine = false;
            match &res {
                Ok(_) => {
                    guard.download_progress = 100.0;
                    guard.download_status = "ติดตั้ง AirPlay Engine เรียบร้อยแล้ว!".to_string();
                }
                Err(msg) => {
                    guard.download_status = msg.clone();
                }
            }
            let mut dc = self.download_cancel.lock().unwrap_or_else(|e| e.into_inner());
            *dc = None;
        }

        let _ = self.app.emit(
            "engine-download-progress",
            DownloadProgressEvent {
                is_downloading: false,
                percent: if res.is_ok() { 100.0 } else { 0.0 },
                status: match &res {
                    Ok(_) => "ติดตั้ง AirPlay Engine เรียบร้อยแล้ว!".to_string(),
                    Err(e) => e.clone(),
                },
            },
        );

        match res {
            Ok(exe_path) => {
                let exe_str = exe_path.to_string_lossy().to_string();
                let updated_settings = {
                    let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
                    guard.settings.custom_engine_path = exe_str.clone();
                    guard.settings.clone()
                };
                let _ = self.settings_service.save(&updated_settings);
                self.refresh_diagnostics().await;
                self.emit_toast(
                    "ติดตั้ง AirPlay Engine (UxPlay) เรียบร้อยแล้ว! พร้อมเริ่มรับสัญญาณทันที",
                    "success",
                    None,
                );
                Ok(exe_str)
            }
            Err(e) => {
                self.emit_state();
                self.emit_toast(format!("ไม่สามารถดาวน์โหลด Engine ได้: {e}"), "error", None);
                Err(e)
            }
        }
    }

    pub async fn set_custom_engine_path(&self, path: String) -> Result<SystemDiagnostics, String> {
        let p = PathBuf::from(&path);
        if !p.is_file() {
            return Err("ไม่พบไฟล์ uxplay.exe ที่เลือก".to_string());
        }
        let updated = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.settings.custom_engine_path = path;
            guard.settings.clone()
        };
        self.settings_service.save(&updated)?;
        let diag = self.refresh_diagnostics().await;
        self.emit_toast("เลือกไฟล์ uxplay.exe เรียบร้อยแล้ว", "success", None);
        Ok(diag)
    }

    pub async fn configure_firewall(&self) -> bool {
        self.emit_toast(
            "กำลังขอสิทธิ์ผู้ดูแลระบบ (UAC) เพื่อตั้งค่า Windows Firewall...",
            "info",
            None,
        );
        let custom_path = {
            let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.settings.custom_engine_path.clone()
        };
        let exe_path = system_check::find_uxplay_executable(&self.settings_service, Some(&custom_path));
        let ok = system_check::configure_firewall_rules(exe_path).await;
        if ok {
            self.emit_toast(
                "เพิ่มกฎ Windows Firewall สำหรับ AirPlay (TCP/UDP 7000-7100, mDNS 5353) เรียบร้อยแล้ว",
                "success",
                None,
            );
        } else {
            self.emit_toast(
                "ไม่สามารถเพิ่มกฎ Firewall ได้ (อาจมีการยกเลิกสิทธิ์ผู้ดูแลระบบ UAC)",
                "error",
                None,
            );
        }
        ok
    }

    // ==================== CLEAN SHUTDOWN ====================

    pub fn shutdown_and_exit(&self) {
        self.cancel_pending_restart();
        if let Some(dc) = self
            .download_cancel
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
        {
            dc.cancel();
        }
        self.stop_video_window_watcher();
        power_sleep::restore_default();
        self.video_host.destroy_container();
        self.uxplay.stop_immediate_for_exit();
        self.app.exit(0);
    }
}


#[cfg(windows)]
fn play_connection_sound(connected: bool) {
    std::thread::spawn(move || unsafe {
        use windows::Win32::System::Diagnostics::Debug::MessageBeep;
        use windows::Win32::UI::WindowsAndMessaging::{MB_ICONASTERISK, MB_OK};
        let kind = if connected { MB_ICONASTERISK } else { MB_OK };
        let _ = MessageBeep(kind);
    });
}

#[cfg(not(windows))]
fn play_connection_sound(_connected: bool) {}
