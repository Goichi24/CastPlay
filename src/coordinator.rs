//! Native Rust `AppCoordinator` — 100% feature-parity port of CastPlay v1.6.0's backend
//! decoupled from Tauri, driving `rust-glass` directly via `Waker` + `UiCommand` queue.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;

use chrono::{Local, Utc};
use image::DynamicImage;
use rust_glass::Waker;
use tokio::runtime::Runtime;
use tokio::sync::{Mutex as AsyncMutex, Notify};
use tokio_util::sync::CancellationToken;

use crate::models::{
    record_recent_device, record_recent_device_duration, AirPlaySettings, AppLanguage,
    AppStateSnapshot, AppThemeMode, DisplayMode, DisplayStatePayload, GlassMaterialStyle,
    ReceiverState, SystemDiagnostics, ToastEvent, WindowBounds,
};
use crate::services::{
    audio_branding,
    diag_log::{self, DiagnosticLogBuffer, DEFAULT_DIAG_LOG_CAPACITY},
    engine_installer,
    feedback::{self, FeedbackCategory, FeedbackSubmitOutcome},
    native_window::{self, VideoLayerMode},
    power_sleep, screenshot,
    settings::SettingsService,
    startup, system_check, tray,
    updater::{self, PreparedRelaunch, UpdateCheckResult, UpdaterProgressEvent},
    uxplay::{ClientDeviceInfo, UxPlayCallbacks, UxPlayService},
};

/// Main-thread UI & Win32 window commands dispatched by background coordinator tasks.
#[derive(Debug, Clone)]
pub enum UiCommand {
    ShowWindow,
    HideWindow,
    ResizeLogical(f32, f32),
    SetAlwaysOnTop(bool),
    SetFullscreen(bool),
    ApplyPhysicalBounds(WindowBounds),
    /// Smoothly animates the window bounds to `WindowBounds` (respects `enable_animations`).
    AnimateBounds(WindowBounds),
    AttachVideo {
        video_hwnd: isize,
        is_fullscreen: bool,
        show_immediately: bool,
    },
    SyncVideoLayout {
        is_fullscreen: bool,
        mode: VideoLayerMode,
    },
    Toast(ToastEvent),
    CopyText(String),
    OpenUrl(String),
    /// Drops capture, tray icon, and single-instance mutex on the main thread, spawns the
    /// prepared updated binary (or silent installer), and exits cleanly.
    FinalizeUpdateAndExit(PreparedRelaunch),
    ExitApp,
}

#[derive(Debug, Clone, Default)]
pub struct UpdateUiState {
    pub checking: bool,
    pub available: Option<UpdateCheckResult>,
    pub installing: bool,
    pub progress_percent: f64,
    pub progress_status: String,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct FeedbackUiState {
    pub sending: bool,
    pub last_success_seq: u64,
    pub last_status_message: Option<String>,
    pub last_is_error: bool,
    pub last_fallback_url: Option<String>,
}

struct SharedState {
    settings: AirPlaySettings,
    diagnostics: SystemDiagnostics,
    receiver_state: ReceiverState,
    connected_device_name: String,
    run_at_windows_startup: bool,
    is_downloading_engine: bool,
    download_progress: f64,
    download_status: String,
    // Unified Display Mode state (embedded directly inside main window)
    display_visible: bool,
    display_has_video: bool,
    display_is_paused: bool,
    display_overlay_open: bool,
    display_gear_open: bool,
    paused_base_frame: Option<DynamicImage>,
    paused_frame_rgba: Option<(u32, u32, Vec<u8>)>,
    connected_started_at_ms: Option<i64>,
    recording_started_at_ms: Option<i64>,
    stream_muted: bool,
    pending_engine_restart: bool,
    update_state: UpdateUiState,
    feedback_state: FeedbackUiState,
}

pub struct AppCoordinator {
    rt: Runtime,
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
    hwnd_raw: AtomicIsize,
    exiting: AtomicBool,
    waker: StdMutex<Option<Waker>>,
    ui_commands: StdMutex<Vec<UiCommand>>,
}

impl AppCoordinator {
    pub fn try_new() -> Result<Arc<Self>, String> {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .thread_name("castplay-rt")
            .build()
            .map_err(|e| format!("failed to start CastPlay Tokio runtime: {e}"))?;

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
            display_gear_open: false,
            paused_base_frame: None,
            paused_frame_rgba: None,
            connected_started_at_ms: None,
            recording_started_at_ms: None,
            stream_muted: false,
            pending_engine_restart: false,
            update_state: UpdateUiState::default(),
            feedback_state: FeedbackUiState::default(),
        };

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
                on_device: Arc::new(move |device_info| {
                    if let Some(c) = w_dev.upgrade() {
                        c.handle_connected_device_changed(device_info);
                    }
                }),
                on_audio_session_ready: Arc::new(move |pid| {
                    if let Some(c) = w_audio.upgrade() {
                        c.apply_audio_controls_to_pid(pid);
                    }
                }),
            }));

            Self {
                rt,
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
                hwnd_raw: AtomicIsize::new(0),
                exiting: AtomicBool::new(false),
                waker: StdMutex::new(None),
                ui_commands: StdMutex::new(Vec::new()),
            }
        });

        coord.spawn_log_flusher();
        coord.log_event(
            "APP",
            &format!("CastPlay Native Rust v{} initialized", env!("CARGO_PKG_VERSION")),
        );
        Ok(coord)
    }

    pub fn hide_to_tray(&self) {
        self.push_ui_command(UiCommand::HideWindow);
    }

    pub fn bind_window(&self, hwnd_raw: isize, waker: Waker) {
        self.hwnd_raw.store(hwnd_raw, Ordering::SeqCst);
        if let Ok(mut w) = self.waker.lock() {
            *w = Some(waker);
        }
    }

    pub fn wake_ui(&self) {
        if let Ok(g) = self.waker.lock() {
            if let Some(w) = g.as_ref() {
                w.wake();
            }
        }
    }

    pub fn push_ui_command(&self, cmd: UiCommand) {
        if let Ok(mut q) = self.ui_commands.lock() {
            q.push(cmd);
        }
        self.wake_ui();
    }

    pub fn drain_ui_commands(&self) -> Vec<UiCommand> {
        self.ui_commands
            .lock()
            .map(|mut q| std::mem::take(&mut *q))
            .unwrap_or_default()
    }

    pub fn spawn_bg<F>(&self, fut: F)
    where
        F: std::future::Future<Output = ()> + Send + 'static,
    {
        self.rt.spawn(fut);
    }

    /// Runs startup diagnostics, optional auto-start receiver, and deferred background update check.
    pub fn start_startup_tasks(self: &Arc<Self>) {
        let this = self.clone();
        self.rt.spawn(async move {
            let _ = this.refresh_diagnostics().await;
            let (auto_start, auto_update) = {
                let g = this.state.lock().unwrap_or_else(|e| e.into_inner());
                (g.settings.auto_start_receiver, g.settings.auto_check_updates)
            };
            if auto_start {
                let _ = this.start_receiver().await;
            }
            if auto_update {
                tokio::time::sleep(Duration::from_millis(2200)).await;
                let _ = this.check_for_updates(true).await;
            }
        });
    }

    fn spawn_log_flusher(self: &Arc<Self>) {
        let weak = Arc::downgrade(self);
        let notify = self.log_notify.clone();
        self.rt.spawn(async move {
            loop {
                notify.notified().await;
                tokio::time::sleep(Duration::from_millis(100)).await;
                let Some(coord) = weak.upgrade() else {
                    break;
                };
                let mut pushed = false;
                loop {
                    let batch: Vec<String> = {
                        let mut pend = coord.pending_logs.lock().unwrap_or_else(|e| e.into_inner());
                        if pend.is_empty() {
                            break;
                        }
                        let take_n = pend.len().min(60);
                        pend.drain(..take_n).collect()
                    };
                    for line in batch {
                        coord.diag_log.push_raw(&line);
                        pushed = true;
                    }
                }
                if pushed {
                    coord.wake_ui();
                }
            }
        });
    }

    // ==================== LOGGING & DIAGNOSTICS ====================

    pub fn log_event(&self, category: &str, message: &str) {
        let ts = Local::now().format("%H:%M:%S");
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
        self.wake_ui();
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
        self.wake_ui();
        diag
    }

    // ==================== STATE SNAPSHOTS & HELPERS ====================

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

    pub fn update_ui_state(&self) -> UpdateUiState {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .update_state
            .clone()
    }

    pub fn feedback_ui_state(&self) -> FeedbackUiState {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .feedback_state
            .clone()
    }

    pub fn is_stream_fullscreen(&self) -> bool {
        let g = self.state.lock().unwrap_or_else(|e| e.into_inner());
        g.display_visible && g.settings.display_mode == DisplayMode::FullScreen
    }

    pub fn build_feedback_diagnostics_summary(&self) -> String {
        let (receiver_state, settings, diagnostics) = {
            let g = self.state.lock().unwrap_or_else(|e| e.into_inner());
            (
                g.receiver_state,
                g.settings.clone(),
                g.diagnostics.clone(),
            )
        };
        let raw = format!(
            "App: CastPlay v{}\nState: {:?}\nEngine Found: {}\nBonjour: installed={}, running={}\nDisplay: {:?}, {}@{}fps, HEVC={}, Smooth={}, LiveDesktop={}, Monitors={}\nNetwork Adapters: {}",
            env!("CARGO_PKG_VERSION"),
            receiver_state,
            diagnostics.engine_found,
            diagnostics.bonjour_installed,
            diagnostics.bonjour_running,
            settings.display_mode,
            settings.resolution,
            settings.fps,
            settings.enable_hevc,
            settings.smooth_buffer_mode,
            settings.live_desktop_refraction,
            diagnostics.available_monitors.len(),
            diagnostics.available_networks.len(),
        );
        feedback::sanitize_diagnostics_summary(&raw)
    }

    pub async fn submit_feedback(
        self: &Arc<Self>,
        category: FeedbackCategory,
        raw_message: String,
        raw_contact: String,
        include_system_info: bool,
    ) {
        let is_en = self.effective_language() == "en";
        let app_version = env!("CARGO_PKG_VERSION");
        let os_info = feedback::collect_os_info();
        let diag_opt = if include_system_info {
            Some(self.build_feedback_diagnostics_summary())
        } else {
            None
        };

        let payload = match feedback::build_feedback_payload(&feedback::FeedbackInput {
            category,
            message: &raw_message,
            contact: &raw_contact,
            app_version,
            os_info: &os_info,
            diagnostics_summary: diag_opt.as_deref(),
            is_en,
        }) {
            Ok(p) => p,
            Err(err) => {
                {
                    let mut g = self.state.lock().unwrap_or_else(|e| e.into_inner());
                    g.feedback_state.last_status_message = Some(err.clone());
                    g.feedback_state.last_is_error = true;
                }
                self.emit_toast(err, "error", None);
                return;
            }
        };

        let fallback_url = feedback::build_github_issue_url(
            category,
            &payload.message,
            app_version,
            &os_info,
            diag_opt.as_deref(),
        );

        {
            let mut g = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if g.feedback_state.sending {
                return;
            }
            g.feedback_state.sending = true;
            g.feedback_state.last_status_message = None;
            g.feedback_state.last_is_error = false;
            g.feedback_state.last_fallback_url = None;
        }
        self.wake_ui();

        let endpoint = feedback::feedback_endpoint_url();
        let outcome = feedback::submit_feedback(endpoint, &payload, fallback_url, is_en).await;

        match outcome {
            FeedbackSubmitOutcome::Sent { issue_number } => {
                let msg = match (issue_number, is_en) {
                    (Some(n), true) => format!("Feedback sent! Thank you (Issue #{n})."),
                    (Some(n), false) => format!("ส่งข้อเสนอแนะเรียบร้อยแล้ว ขอบคุณครับ (Issue #{n})"),
                    (None, true) => "Feedback sent! Thank you for helping improve CastPlay.".to_string(),
                    (None, false) => "ส่งข้อเสนอแนะเรียบร้อยแล้ว ขอบคุณที่ช่วยพัฒนา CastPlay".to_string(),
                };
                {
                    let mut g = self.state.lock().unwrap_or_else(|e| e.into_inner());
                    g.feedback_state.sending = false;
                    g.feedback_state.last_success_seq = g.feedback_state.last_success_seq.saturating_add(1);
                    g.feedback_state.last_status_message = Some(msg.clone());
                    g.feedback_state.last_is_error = false;
                    g.feedback_state.last_fallback_url = None;
                }
                self.log_event("FEEDBACK", &format!("Feedback submitted (issue={issue_number:?})"));
                self.emit_toast(msg, "success", None);
            }
            FeedbackSubmitOutcome::NotConfigured { fallback_url } => {
                let msg = if is_en {
                    "Feedback server is not configured yet — copied your message to clipboard and opened GitHub Issues."
                } else {
                    "ยังไม่ได้ตั้งค่าเซิร์ฟเวอร์รับข้อเสนอแนะ — คัดลอกข้อความของคุณลง Clipboard และเปิดหน้า GitHub Issues ให้แล้ว"
                }
                .to_string();
                {
                    let mut g = self.state.lock().unwrap_or_else(|e| e.into_inner());
                    g.feedback_state.sending = false;
                    g.feedback_state.last_status_message = Some(msg.clone());
                    g.feedback_state.last_is_error = false;
                    g.feedback_state.last_fallback_url = Some(fallback_url.clone());
                }
                self.push_ui_command(UiCommand::CopyText(payload.message));
                self.push_ui_command(UiCommand::OpenUrl(fallback_url));
                self.emit_toast(msg, "info", None);
            }
            FeedbackSubmitOutcome::Failed { error, fallback_url } => {
                let msg = if is_en {
                    format!("{error} — Your message was copied to clipboard. You can also submit via 'Report on GitHub'.")
                } else {
                    format!("{error} — คัดลอกข้อความของคุณลง Clipboard ไว้แล้ว สามารถกดปุ่ม 'Report on GitHub' แทนได้ทันที")
                };
                {
                    let mut g = self.state.lock().unwrap_or_else(|e| e.into_inner());
                    g.feedback_state.sending = false;
                    g.feedback_state.last_status_message = Some(msg.clone());
                    g.feedback_state.last_is_error = true;
                    g.feedback_state.last_fallback_url = Some(fallback_url);
                }
                self.push_ui_command(UiCommand::CopyText(payload.message));
                self.log_event("FEEDBACK", &format!("Feedback submit failed: {error}"));
                self.emit_toast(msg, "error", None);
            }
        }
        self.wake_ui();
    }

    pub fn take_paused_frame_rgba(&self) -> Option<(u32, u32, Vec<u8>)> {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .paused_frame_rgba
            .clone()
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
            pending_engine_restart: guard.pending_engine_restart,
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
            paused_frame_data_url: None,
            effective_dark_mode: is_dark,
            effective_language: eff_lang,
            stream_volume: guard.settings.stream_volume,
            stream_muted: guard.stream_muted,
            connected_started_at_ms: guard.connected_started_at_ms,
        }
    }

    pub fn tray_tooltip(&self) -> String {
        let snap = self.snapshot();
        tray::format_tray_tooltip(
            snap.receiver_state,
            &snap.settings.device_name,
            &snap.connected_device_name,
            snap.effective_language == "en",
        )
    }

    pub fn emit_toast(&self, message: impl Into<String>, kind: &str, action_tab: Option<&str>) {
        self.push_ui_command(UiCommand::Toast(ToastEvent {
            message: message.into(),
            kind: kind.to_string(),
            action_tab: action_tab.map(ToString::to_string),
        }));
    }

    // ==================== LIVE SETTINGS & AUDIO CONTROLS ====================

    pub fn set_glass_style_live(
        &self,
        opacity: u8,
        material_style: GlassMaterialStyle,
        tint: u8,
        persist: bool,
    ) {
        let clamped_op = opacity.min(100);
        let clamped_tint = tint.min(100);
        let to_save = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.settings.glass_opacity = clamped_op;
            guard.settings.glass_material_style = material_style;
            guard.settings.glass_tint = clamped_tint;
            if persist {
                Some(guard.settings.clone())
            } else {
                None
            }
        };
        if let Some(s) = to_save {
            let _ = self.settings_service.save(&s);
        }
        self.wake_ui();
    }

    pub fn set_droplet_optics_live(&self, optics: crate::models::DropletOptics, persist: bool) {
        let to_save = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.settings.droplet_dispersion = optics.dispersion.min(100);
            guard.settings.droplet_corner_dispersion = optics.corner_dispersion.min(100);
            guard.settings.droplet_refraction = optics.refraction.min(100);
            guard.settings.droplet_bezel_depth = optics.bezel_depth.min(100);
            guard.settings.droplet_pinch = optics.pinch.min(100);
            guard.settings.droplet_icon_warp = optics.icon_warp.min(100);
            guard.settings.droplet_magnify = optics.magnify.min(100);
            guard.settings.droplet_rim_glow = optics.rim_glow.min(100);
            guard.settings.droplet_dark_edge = optics.dark_edge.min(100);
            guard.settings.droplet_frost_blur = optics.frost_blur.min(100);
            guard.settings.droplet_size = optics.size.min(100);
            guard.settings.droplet_liquidity = optics.liquidity.min(100);
            if persist {
                Some(guard.settings.clone())
            } else {
                None
            }
        };
        if let Some(s) = to_save {
            let _ = self.settings_service.save(&s);
        }
        self.wake_ui();
    }

    pub fn set_droplet_enabled(&self, enabled: bool) {
        let to_save = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if guard.settings.droplet_enabled == enabled {
                return;
            }
            guard.settings.droplet_enabled = enabled;
            guard.settings.clone()
        };
        let _ = self.settings_service.save(&to_save);
        self.wake_ui();
    }

    pub fn set_mini_slider_optics_live(
        &self,
        optics: crate::models::MiniSliderOptics,
        enabled: bool,
        persist: bool,
    ) {
        let to_save = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.settings.mini_slider_enabled = enabled;
            guard.settings.mini_slider_refraction = optics.refraction.min(100);
            guard.settings.mini_slider_dispersion = optics.dispersion.min(100);
            guard.settings.mini_slider_rim_glow = optics.rim_glow.min(100);
            guard.settings.mini_slider_dark_edge = optics.dark_edge.min(100);
            guard.settings.mini_slider_frost_blur = optics.frost_blur.min(100);
            guard.settings.mini_slider_liquidity = optics.liquidity.min(100);
            guard.settings.mini_slider_lift_scale = optics.lift_scale.min(100);
            if persist {
                Some(guard.settings.clone())
            } else {
                None
            }
        };
        if let Some(s) = to_save {
            let _ = self.settings_service.save(&s);
        }
        self.wake_ui();
    }

    pub fn set_glass_effect_enabled(&self, enabled: bool) {
        let to_save = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if guard.settings.enable_glass_effect == enabled {
                return;
            }
            guard.settings.enable_glass_effect = enabled;
            guard.settings.clone()
        };
        let _ = self.settings_service.save(&to_save);
        self.wake_ui();
    }

    pub fn set_animations_enabled(&self, enabled: bool) {
        let to_save = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if guard.settings.enable_animations == enabled {
                return;
            }
            guard.settings.enable_animations = enabled;
            guard.settings.clone()
        };
        let _ = self.settings_service.save(&to_save);
        self.wake_ui();
    }

    pub fn set_accent_settings_icons(&self, enabled: bool) {
        let to_save = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if guard.settings.accent_settings_icons == enabled {
                return;
            }
            guard.settings.accent_settings_icons = enabled;
            guard.settings.clone()
        };
        let _ = self.settings_service.save(&to_save);
        self.wake_ui();
    }

    pub fn set_last_settings_section(&self, section: &str) {
        let normalized = AirPlaySettings::normalize_settings_section(section);
        let to_save = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if guard.settings.last_settings_section == normalized {
                return;
            }
            guard.settings.last_settings_section = normalized;
            guard.settings.clone()
        };
        let _ = self.settings_service.save(&to_save);
    }

    pub fn set_custom_save_dir(&self, raw_path: String) {
        let is_en = self.effective_language() == "en";
        let trimmed = raw_path.trim();
        let validated = match AirPlaySettings::validate_custom_save_dir(trimmed) {
            Ok(Some(p)) => {
                let res = screenshot::resolve_output_dir(
                    &p.to_string_lossy(),
                    screenshot::get_downloads_folder_path(),
                );
                if res.fell_back {
                    self.emit_toast(
                        if is_en {
                            "Selected folder is not writable — using default save folder.".to_string()
                        } else {
                            "โฟลเดอร์ที่เลือกไม่สามารถเขียนไฟล์ได้ — ใช้โฟลเดอร์เริ่มต้นแทน".to_string()
                        },
                        "warning",
                        None,
                    );
                    return;
                }
                p.to_string_lossy().to_string()
            }
            Ok(None) => String::new(),
            Err(_) => {
                self.emit_toast(
                    if is_en {
                        "Invalid folder path — please choose a valid local folder.".to_string()
                    } else {
                        "พาธโฟลเดอร์ไม่ถูกต้อง — กรุณาเลือกโฟลเดอร์ในเครื่อง".to_string()
                    },
                    "error",
                    None,
                );
                return;
            }
        };

        let to_save = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if guard.settings.custom_save_dir == validated {
                return;
            }
            guard.settings.custom_save_dir = validated;
            guard.settings.clone()
        };
        let _ = self.settings_service.save(&to_save);
        self.wake_ui();
    }

    pub fn set_last_settings_tab(&self, tab_name: &str) {
        let normalized = AirPlaySettings::normalize_settings_tab(tab_name);
        let to_save = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if guard.settings.last_settings_tab == normalized {
                return;
            }
            guard.settings.last_settings_tab = normalized;
            guard.settings.clone()
        };
        let _ = self.settings_service.save(&to_save);
    }

    pub fn resolve_screenshots_dir(&self) -> screenshot::ResolvedOutputDir {
        let custom = {
            let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.settings.custom_save_dir.clone()
        };
        screenshot::resolve_output_dir(&custom, screenshot::get_downloads_folder_path())
    }

    pub fn resolve_recordings_dir(&self) -> screenshot::ResolvedOutputDir {
        let custom = {
            let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.settings.custom_save_dir.clone()
        };
        screenshot::resolve_output_dir(&custom, crate::services::uxplay::get_recordings_folder_path())
    }

    pub fn open_output_folder(&self, prefer_recordings: bool) {
        let is_en = self.effective_language() == "en";
        let resolved = if prefer_recordings {
            self.resolve_recordings_dir()
        } else {
            self.resolve_screenshots_dir()
        };
        if resolved.fell_back {
            self.emit_toast(
                if is_en {
                    "Custom save folder is unavailable — opened default folder instead.".to_string()
                } else {
                    "โฟลเดอร์ที่กำหนดใช้งานไม่ได้ — เปิดโฟลเดอร์เริ่มต้นแทน".to_string()
                },
                "warning",
                None,
            );
        }
        if let Err(err) = screenshot::open_folder_in_explorer(&resolved.path) {
            self.emit_toast(
                if is_en {
                    format!("Unable to open output folder: {err}")
                } else {
                    format!("ไม่สามารถเปิดโฟลเดอร์บันทึกได้: {err}")
                },
                "error",
                None,
            );
        }
    }

    pub fn set_live_desktop_refraction(&self, enabled: bool) {
        let to_save = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if guard.settings.live_desktop_refraction == enabled {
                return;
            }
            guard.settings.live_desktop_refraction = enabled;
            guard.settings.clone()
        };
        let _ = self.settings_service.save(&to_save);
        self.wake_ui();
    }

    pub fn set_wallpaper_preset(&self, preset_index: usize) {
        let to_save = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.settings.wallpaper_preset_index = preset_index;
            guard.settings.custom_wallpaper_path.clear();
            guard.settings.clone()
        };
        let _ = self.settings_service.save(&to_save);
        self.wake_ui();
    }

    pub fn set_custom_wallpaper_path(&self, path: String) {
        let trimmed = path.trim().to_string();
        let is_en = self.effective_language() == "en";
        let to_save = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.settings.custom_wallpaper_path = trimmed.clone();
            if !trimmed.is_empty() {
                // Switch off Live Desktop automatically so the user sees their chosen wallpaper right away
                guard.settings.live_desktop_refraction = false;
            }
            guard.settings.clone()
        };
        let _ = self.settings_service.save(&to_save);
        if !trimmed.is_empty() {
            let fname = std::path::Path::new(&trimmed)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("Wallpaper");
            let msg = if is_en {
                format!("Background wallpaper updated: {fname}")
            } else {
                format!("เปลี่ยนภาพพื้นหลังแล้ว: {fname}")
            };
            self.emit_toast(msg, "success", None);
        }
        self.wake_ui();
    }

    pub fn set_accent_color_live(&self, raw_color: String, persist: bool) {
        let normalized = AirPlaySettings::normalize_hex_color(&raw_color).unwrap_or_default();
        let to_save = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.settings.accent_color = normalized;
            if persist {
                Some(guard.settings.clone())
            } else {
                None
            }
        };
        if let Some(s) = to_save {
            let _ = self.settings_service.save(&s);
        }
        self.wake_ui();
    }

    pub fn set_stream_volume(&self, volume: u8, persist: bool) {
        let clamped = volume.min(100);
        let (to_save, unmuted_now) = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.settings.stream_volume = clamped;
            let unmuted = if clamped > 0 && guard.stream_muted {
                guard.stream_muted = false;
                true
            } else {
                false
            };
            let save = if persist {
                Some(guard.settings.clone())
            } else {
                None
            };
            (save, unmuted)
        };

        if let Some(pid) = self.uxplay.process_id() {
            std::thread::spawn(move || {
                let _ = audio_branding::set_process_audio_volume(pid, clamped);
                if unmuted_now {
                    let _ = audio_branding::set_process_audio_mute(pid, false);
                }
            });
        }
        if let Some(s) = to_save {
            let _ = self.settings_service.save(&s);
        }
        self.wake_ui();
    }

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
        self.wake_ui();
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

    pub async fn update_settings(
        self: &Arc<Self>,
        mut new_settings: AirPlaySettings,
    ) -> Result<AppStateSnapshot, String> {
        new_settings.sanitize();

        let (
            needs_restart,
            deferred_restart,
            restart_delay_ms,
            display_mode_changed,
            always_on_top_changed,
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
            let dm_changed =
                old.display_mode != new_settings.display_mode || old.target_monitor != new_settings.target_monitor;
            let aot_changed = old.always_on_top != new_settings.always_on_top;
            let s_changed = old.prevent_screen_sleep != new_settings.prevent_screen_sleep;

            guard.settings = new_settings.clone();
            let running = guard.receiver_state.is_running();
            let is_connected = guard.receiver_state == ReceiverState::Connected;
            if running && engine_args_changed && is_connected {
                guard.pending_engine_restart = true;
            } else if !running {
                guard.pending_engine_restart = false;
            }
            (
                running && engine_args_changed && !is_connected,
                running && engine_args_changed && is_connected,
                delay,
                dm_changed,
                aot_changed,
                s_changed,
                nic_ch,
            )
        };

        self.settings_service.save(&new_settings)?;

        if sleep_changed {
            self.update_screen_sleep_prevention();
        }
        if display_mode_changed {
            self.apply_display_mode_to_window(new_settings.display_mode);
        }
        if always_on_top_changed {
            let in_display = self
                .state
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .display_visible;
            if in_display {
                self.push_ui_command(UiCommand::SetAlwaysOnTop(new_settings.always_on_top));
            }
        }
        if nic_changed {
            self.refresh_diagnostics().await;
        }

        self.wake_ui();

        if needs_restart {
            let lang = self.effective_language();
            let msg = if lang == "en" {
                "Applying new video/network settings — restarting AirPlay receiver..."
            } else {
                "กำลังรีสตาร์ทตัวรับสัญญาณ AirPlay เพื่อใช้การตั้งค่าใหม่..."
            };
            self.schedule_debounced_restart(restart_delay_ms, Some(msg.to_string()));
        } else if deferred_restart {
            let lang = self.effective_language();
            let msg = if lang == "en" {
                "Saved! New video settings will apply automatically after disconnect (no drop now)."
            } else {
                "บันทึกแล้ว — จะใช้ความละเอียด/FPS ใหม่ทันทีหลังจบการเชื่อมต่อ (ไม่ตัดสตรีมกลางคัน)"
            };
            self.emit_toast(msg, "info", None);
        }

        Ok(self.snapshot())
    }

    pub async fn set_run_at_startup(self: &Arc<Self>, enable: bool) -> Result<AppStateSnapshot, String> {
        let is_en = self.effective_language() == "en";
        let ok = startup::set_startup_enabled(enable);
        if !ok {
            return Err(if is_en {
                "Failed to update Start with Windows setting".to_string()
            } else {
                "ไม่สามารถตั้งค่า Start with Windows ได้".to_string()
            });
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
        self.wake_ui();
        Ok(self.snapshot())
    }

    pub fn clear_recent_devices(&self) -> Result<AppStateSnapshot, String> {
        let updated = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.settings.recent_devices.clear();
            guard.settings.clone()
        };
        self.settings_service.save(&updated)?;
        self.wake_ui();
        Ok(self.snapshot())
    }

    // ==================== RECEIVER LIFECYCLE ====================

    pub async fn toggle_receiver(self: &Arc<Self>) -> Result<(), String> {
        let running = self
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .receiver_state
            .is_running();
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
        if cancel.is_cancelled() || self.exiting.load(Ordering::SeqCst) {
            return Ok(());
        }
        let diag = self.refresh_diagnostics().await;
        if cancel.is_cancelled() {
            return Ok(());
        }

        if !diag.engine_found || diag.engine_path.is_empty() {
            let is_en = self.effective_language() == "en";
            {
                let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
                guard.receiver_state = ReceiverState::Error;
            }
            self.wake_ui();
            self.emit_toast(
                if is_en {
                    "AirPlay Engine (uxplay.exe) not found — open the System tab to download"
                } else {
                    "ยังไม่พบ AirPlay Engine (uxplay.exe) — ไปที่แท็บติดตั้งและระบบเพื่อดาวน์โหลด"
                },
                "error",
                Some("system"),
            );
            return Err(if is_en {
                "uxplay.exe not found".to_string()
            } else {
                "ยังไม่พบไฟล์ uxplay.exe".to_string()
            });
        }

        let settings = self
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .settings
            .clone();

        let exe_path = PathBuf::from(&diag.engine_path);
        let mac = if diag.physical_mac_address.is_empty() {
            None
        } else {
            Some(diag.physical_mac_address.as_str())
        };
        let ip = (!diag.local_ip_address.is_empty()).then_some(diag.local_ip_address.as_str());

        self.uxplay
            .start(
                &exe_path,
                &settings,
                mac,
                ip,
                Some(self.settings_service.app_data_str()),
            )
            .await;

        {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.pending_engine_restart = false;
        }
        self.start_video_window_watcher();
        self.wake_ui();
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
        self.wake_ui();
    }

    fn cancel_pending_restart(&self) {
        let old = self
            .restart_cancel
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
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
        self.rt.spawn(async move {
            if delay_ms > 0 {
                tokio::select! {
                    _ = token.cancelled() => return,
                    _ = tokio::time::sleep(Duration::from_millis(delay_ms)) => {}
                }
            }
            if token.is_cancelled() {
                return;
            }
            let still_running = this
                .state
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .receiver_state
                .is_running();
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
                _ = tokio::time::sleep(Duration::from_millis(650)) => {}
            }
            if token.is_cancelled() {
                return;
            }
            let _ = this.start_receiver_core(token).await;
        });
    }

    pub fn apply_pending_restart_now(self: &Arc<Self>) {
        let should_run = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.pending_engine_restart = false;
            guard.receiver_state.is_running()
        };
        self.wake_ui();
        if should_run {
            let lang = self.effective_language();
            let msg = if lang == "en" {
                "Restarting AirPlay receiver with new video settings..."
            } else {
                "กำลังรีสตาร์ทตัวรับสัญญาณ AirPlay เพื่อใช้การตั้งค่าใหม่..."
            };
            self.schedule_debounced_restart(150, Some(msg.to_string()));
        }
    }

    pub async fn disconnect_active_device(self: &Arc<Self>) {
        self.cancel_pending_restart();
        let _guard = self.op_lock.lock().await;

        let was_running = self
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .receiver_state
            .is_running();

        self.log_event(
            "APP",
            "Disconnecting active AirPlay device — forcing clean RTSP/mDNS teardown",
        );

        // 1. Ask GStreamer D3D11 video window to close first so UxPlay sends a graceful
        //    AirPlay RTSP/socket teardown straight to iPhone / iPad before process exit!
        if self.video_host.request_close_video_window() {
            tokio::time::sleep(Duration::from_millis(80)).await;
        }

        // 2. Immediately trigger the smooth shrink animation back to Home so the user sees
        //    fluid motion the instant they confirm Disconnect (not after waiting for process exit).
        self.hide_display_window();

        // 3. Stop watcher, restore sleep, hard-stop uxplay.exe + broadcast mDNS Goodbye (TTL=0).
        self.stop_receiver_core().await;
        // Cancel any silent recycle that may have been queued by `raop_rtp_mirror_stop` during teardown.
        self.cancel_pending_restart();

        // 4. Keep AirPlay port closed for ~1.05s cooldown so iOS/iPadOS clears Screen Mirroring
        //    100% cleanly and cannot auto-reconnect to the restarted receiver.
        if was_running && !self.exiting.load(Ordering::SeqCst) {
            tokio::time::sleep(Duration::from_millis(1050)).await;
            if !self.exiting.load(Ordering::SeqCst) {
                let _ = self.start_receiver_core(CancellationToken::new()).await;
            }
        }
    }

    /// Used when clicking Close (`×`) while actively mirroring in Stream Mode:
    /// hides the window to System Tray AND cleanly tears down the active AirPlay session so
    /// iPhone / iPad never remains stuck mirroring in the background.
    pub async fn disconnect_and_hide_from_stream(self: &Arc<Self>) {
        self.hide_to_tray();
        self.disconnect_active_device().await;
    }

    // ==================== ENGINE CALLBACKS ====================

    fn notify_connection_event(&self, connected: bool, device_name: &str) {
        let lang = self.effective_language();
        let (enable_notif, enable_sound) = {
            let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            (
                guard.settings.enable_connection_notifications,
                guard.settings.enable_connection_sound,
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
        let body = if connected {
            if is_en {
                format!("{label} is now mirroring")
            } else {
                format!("{label} เริ่มสะท้อนหน้าจอแล้ว")
            }
        } else if is_en {
            format!("{label} disconnected")
        } else {
            format!("{label} หยุดการสะท้อนหน้าจอแล้ว")
        };
        self.emit_toast(body, if connected { "success" } else { "info" }, None);
    }

    fn handle_engine_state_changed(self: &Arc<Self>, new_state: ReceiverState) {
        let (
            should_open_display,
            should_close_display,
            just_connected,
            just_disconnected,
            dev_snapshot,
            duration_settings_to_save,
        ) = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let prev_state = guard.receiver_state;
            let prev_dev = guard.connected_device_name.clone();
            let prev_started = guard.connected_started_at_ms;
            guard.receiver_state = new_state;
            let now_ms = Utc::now().timestamp_millis();
            let mut to_save = None;

            if new_state == ReceiverState::Connected {
                if guard.connected_started_at_ms.is_none() {
                    guard.connected_started_at_ms = Some(now_ms);
                }
                if guard.settings.enable_mp4_recording && guard.recording_started_at_ms.is_none() {
                    guard.recording_started_at_ms = Some(now_ms);
                }
            } else {
                if prev_state == ReceiverState::Connected {
                    if let Some(started_ms) = prev_started {
                        let dur_sec = ((now_ms - started_ms).max(1000) / 1000) as u64;
                        if record_recent_device_duration(
                            &mut guard.settings.recent_devices,
                            &prev_dev,
                            started_ms,
                            dur_sec,
                            5,
                        ) {
                            to_save = Some(guard.settings.clone());
                        }
                    }
                }
                guard.connected_started_at_ms = None;
                guard.recording_started_at_ms = None;
            }
            (
                new_state == ReceiverState::Connected,
                matches!(new_state, ReceiverState::Stopped | ReceiverState::Error),
                prev_state != ReceiverState::Connected && new_state == ReceiverState::Connected,
                prev_state == ReceiverState::Connected && new_state != ReceiverState::Connected,
                prev_dev,
                to_save,
            )
        };

        if let Some(s) = duration_settings_to_save {
            let _ = self.settings_service.save(&s);
        }

        self.log_event("APP", &format!("Receiver state -> {new_state:?}"));
        self.update_screen_sleep_prevention();

        if just_connected {
            self.notify_connection_event(true, &dev_snapshot);
        } else if just_disconnected {
            self.notify_connection_event(false, &dev_snapshot);
            if new_state == ReceiverState::WaitingForDevice {
                // Smoothly collapse Stream Mode back to Home immediately on client-initiated disconnect
                self.hide_display_window();
            }
            let has_pending = {
                let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
                let p = guard.pending_engine_restart;
                if p {
                    guard.pending_engine_restart = false;
                }
                p && new_state == ReceiverState::WaitingForDevice
            };
            if has_pending {
                self.log_event(
                    "APP",
                    "Applying deferred video/network settings after disconnect",
                );
                self.schedule_debounced_restart(450, None);
            } else if new_state == ReceiverState::WaitingForDevice
                && !self.exiting.load(Ordering::SeqCst)
                && self.op_lock.try_lock().is_ok()
            {
                // Silently recycle uxplay.exe after each completed mirroring session so GStreamer's
                // wasapi2sink audio pipeline is ALWAYS 100% fresh on the next device connection
                // (prevents silent-audio wedging across device switches or abrupt drops!).
                self.log_event(
                    "APP",
                    "Refreshing AirPlay audio/video pipeline cleanly for next connection",
                );
                self.schedule_debounced_restart(350, None);
            }
        }

        if should_open_display {
            self.video_wake.notify_one();
            self.show_display_window();
        } else if should_close_display {
            self.stop_video_window_watcher();
            self.hide_display_window();
        }

        if new_state == ReceiverState::Error {
            let is_en = self.effective_language() == "en";
            self.emit_toast(
                if is_en {
                    "UxPlay stopped unexpectedly — check Logs in the System tab"
                } else {
                    "UxPlay หยุดทำงานผิดปกติ — ตรวจสอบ Log ในหน้าติดตั้งและระบบ"
                },
                "error",
                Some("system"),
            );
        }

        self.wake_ui();
    }

    fn handle_connected_device_changed(&self, device_info: ClientDeviceInfo) {
        let settings_to_save = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.connected_device_name = device_info.display_name.clone();
            if !device_info.display_name.trim().is_empty()
                && record_recent_device(
                    &mut guard.settings.recent_devices,
                    &device_info.display_name,
                    &device_info.model,
                    &device_info.model_id,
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
        self.wake_ui();
    }

    fn update_screen_sleep_prevention(&self) {
        let (state, setting_enabled) = {
            let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            (guard.receiver_state, guard.settings.prevent_screen_sleep)
        };
        let should_prevent = power_sleep::should_prevent_sleep(state, setting_enabled);
        if power_sleep::set_prevent_sleep(should_prevent) {
            self.log_event(
                "POWER",
                if should_prevent {
                    "Prevent screen sleep ENABLED (active AirPlay mirroring)"
                } else {
                    "Prevent screen sleep DISABLED"
                },
            );
        }
    }

    // ==================== UNIFIED DIRECT3D11 DISPLAY MODE ====================

    pub fn current_video_layer_mode(&self) -> VideoLayerMode {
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
        self.rt.spawn(async move {
            loop {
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
                        let was_connected = this
                            .state
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .receiver_state
                            == ReceiverState::Connected;
                        if was_connected {
                            this.handle_engine_state_changed(ReceiverState::WaitingForDevice);
                            this.handle_connected_device_changed(ClientDeviceInfo::default());
                        }
                        continue;
                    }

                    let video_hwnd = native_window::find_video_window_for_process(pid);
                    if video_hwnd != 0 {
                        if !display_visible {
                            this.show_display_window();
                            tokio::time::sleep(Duration::from_millis(20)).await;
                        }
                        this.push_ui_command(UiCommand::AttachVideo {
                            video_hwnd,
                            is_fullscreen,
                            show_immediately: layer_mode != VideoLayerMode::Hidden,
                        });
                        // Brief settle wait so main thread processes AttachVideo
                        tokio::time::sleep(Duration::from_millis(40)).await;
                    }
                } else if display_visible {
                    this.push_ui_command(UiCommand::SyncVideoLayout {
                        is_fullscreen,
                        mode: layer_mode,
                    });
                }
            }
        });
    }

    fn stop_video_window_watcher(&self) {
        let old = self
            .watcher_cancel
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        if let Some(tok) = old {
            tok.cancel();
        }
    }

    /// Called on the main Win32 UI thread when `UiCommand::AttachVideo` executes.
    pub fn on_video_attached(&self) {
        {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.display_has_video = true;
            if guard.receiver_state != ReceiverState::Connected {
                guard.receiver_state = ReceiverState::Connected;
                if guard.settings.enable_mp4_recording && guard.recording_started_at_ms.is_none() {
                    guard.recording_started_at_ms = Some(Utc::now().timestamp_millis());
                }
            }
        }
        self.update_screen_sleep_prevention();
        self.sync_display_window_layout();
        self.wake_ui();
    }

    pub fn show_display_window(&self) {
        let (already_visible, mode, always_on_top, saved_display_bounds, target_monitor) = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let already = guard.display_visible;
            guard.display_visible = true;
            guard.display_overlay_open = false;
            guard.display_gear_open = false;
            (
                already,
                guard.settings.display_mode,
                guard.settings.always_on_top,
                guard.settings.display_window_bounds.clone(),
                guard.settings.target_monitor.clone(),
            )
        };

        if !already_visible {
            let monitors = native_window::enumerate_monitors();
            self.push_ui_command(UiCommand::ShowWindow);
            if mode == DisplayMode::FullScreen {
                if let Some(mon) = native_window::resolve_preferred_monitor(&monitors, &target_monitor) {
                    self.push_ui_command(UiCommand::ApplyPhysicalBounds(WindowBounds {
                        x: mon.work_x + 40,
                        y: mon.work_y + 40,
                        width: 1120,
                        height: 680,
                    }));
                }
                self.push_ui_command(UiCommand::SetFullscreen(true));
            } else {
                let dpi = native_window::get_window_dpi_scale(self.hwnd_raw.load(Ordering::Relaxed));
                let def_w = (1120.0 * dpi).round() as u32;
                let def_h = (680.0 * dpi).round() as u32;
                if let Some(bounds) = native_window::validate_or_center_bounds(
                    saved_display_bounds.as_ref(),
                    &monitors,
                    &target_monitor,
                    def_w,
                    def_h,
                ) {
                    self.push_ui_command(UiCommand::AnimateBounds(bounds));
                } else {
                    self.push_ui_command(UiCommand::ResizeLogical(1120.0, 680.0));
                }
            }
            self.push_ui_command(UiCommand::SetAlwaysOnTop(always_on_top));
        }
        self.wake_ui();
    }

    pub fn hide_display_window(&self) {
        self.video_host.reset_session();
        let (was_visible, gear_open, was_fullscreen, saved_main_bounds, was_recording) = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let prev = guard.display_visible;
            let gear = guard.display_gear_open;
            let fs = guard.settings.display_mode == DisplayMode::FullScreen;
            let main_b = guard.settings.main_window_bounds.clone();
            let rec_active = guard.recording_started_at_ms.is_some();
            guard.display_visible = false;
            guard.display_has_video = false;
            guard.display_is_paused = false;
            guard.display_overlay_open = gear;
            guard.paused_base_frame = None;
            guard.paused_frame_rgba = None;
            guard.recording_started_at_ms = None;
            (prev, gear, fs, main_b, rec_active)
        };

        if was_recording {
            let is_en = self.effective_language() == "en";
            let resolved = self.resolve_recordings_dir();
            let folder_display = resolved.path.to_string_lossy().to_string();
            let msg = if is_en {
                format!("Recording saved to {folder_display}")
            } else {
                format!("บันทึกวิดีโอลงโฟลเดอร์ {folder_display} แล้ว")
            };
            self.emit_toast(msg, "info", None);
        }

        if was_visible {
            if was_fullscreen {
                self.push_ui_command(UiCommand::SetFullscreen(false));
            }
            self.push_ui_command(UiCommand::SetAlwaysOnTop(false));
            let monitors = native_window::enumerate_monitors();
            let dpi = native_window::get_window_dpi_scale(self.hwnd_raw.load(Ordering::Relaxed));
            if gear_open {
                let gw = (820.0 * dpi).round() as u32;
                let gh = (620.0 * dpi).round() as u32;
                if let Some(bounds) = native_window::validate_or_center_bounds(None, &monitors, "", gw, gh) {
                    self.push_ui_command(UiCommand::AnimateBounds(bounds));
                } else {
                    self.push_ui_command(UiCommand::ResizeLogical(820.0, 620.0));
                }
            } else {
                let hw = (440.0 * dpi).round() as u32;
                let hh = (540.0 * dpi).round() as u32;
                if let Some(bounds) = native_window::validate_or_center_bounds(
                    saved_main_bounds.as_ref(),
                    &monitors,
                    "",
                    hw,
                    hh,
                ) {
                    self.push_ui_command(UiCommand::AnimateBounds(bounds));
                } else {
                    self.push_ui_command(UiCommand::ResizeLogical(440.0, 540.0));
                }
            }
        }
        self.wake_ui();
    }

    pub fn set_display_gear_open(&self, open: bool) {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.display_gear_open = open;
    }

    pub fn set_display_overlay_open(&self, open: bool) {
        {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if guard.display_overlay_open == open {
                return;
            }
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
        let monitors = native_window::enumerate_monitors();
        if is_fullscreen {
            if let Some(mon) = native_window::resolve_preferred_monitor(&monitors, &target_monitor) {
                self.push_ui_command(UiCommand::ApplyPhysicalBounds(WindowBounds {
                    x: mon.work_x + 40,
                    y: mon.work_y + 40,
                    width: 1120,
                    height: 680,
                }));
            }
            self.push_ui_command(UiCommand::SetFullscreen(true));
        } else {
            self.push_ui_command(UiCommand::SetFullscreen(false));
            if let Some(bounds) = native_window::validate_or_center_bounds(
                saved_display_bounds.as_ref(),
                &monitors,
                &target_monitor,
                1120,
                680,
            ) {
                self.push_ui_command(UiCommand::ApplyPhysicalBounds(bounds));
            } else {
                self.push_ui_command(UiCommand::ResizeLogical(1120.0, 680.0));
            }
        }
        self.sync_display_window_layout();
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
        let mode = self.current_video_layer_mode();
        self.push_ui_command(UiCommand::SyncVideoLayout { is_fullscreen, mode });
    }

    pub async fn set_display_mode_from_display(self: &Arc<Self>, mode: DisplayMode) {
        let settings = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.settings.display_mode = mode;
            guard.settings.clone()
        };
        let _ = self.settings_service.save(&settings);
        self.apply_display_mode_to_window(mode);
        self.wake_ui();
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
            self.push_ui_command(UiCommand::SetAlwaysOnTop(next));
        }
        self.wake_ui();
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
            let is_en = self.effective_language() == "en";
            return Err(if is_en {
                "No video stream to pause yet".to_string()
            } else {
                "ยังไม่มีภาพให้หยุดชั่วคราว".to_string()
            });
        }

        if currently_paused {
            {
                let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
                guard.display_is_paused = false;
                guard.paused_base_frame = None;
                guard.paused_frame_rgba = None;
            }
            self.sync_display_window_layout();
            self.wake_ui();
            return Ok(false);
        }

        let captured = self.capture_current_frame_cropped(is_fullscreen).await?;
        let rgba_img = captured.to_rgba8();
        let (w, h) = rgba_img.dimensions();
        let rgba = rgba_img.into_raw();

        {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.display_is_paused = true;
            guard.paused_base_frame = Some(captured);
            guard.paused_frame_rgba = Some((w, h, rgba));
        }

        self.sync_display_window_layout();
        self.wake_ui();
        Ok(true)
    }

    pub async fn capture_and_save_screenshot(&self, target_path: Option<PathBuf>) -> Result<(u32, u32, PathBuf), String> {
        let is_en = self.effective_language() == "en";
        let path = match target_path {
            Some(p) => p,
            None => {
                let resolved = self.resolve_screenshots_dir();
                if resolved.fell_back {
                    self.emit_toast(
                        if is_en {
                            "Custom save folder is unavailable or read-only — saved to Downloads instead.".to_string()
                        } else {
                            "โฟลเดอร์ที่กำหนดใช้งานไม่ได้หรือไม่สามารถเขียนไฟล์ได้ — บันทึกลง Downloads แทน".to_string()
                        },
                        "warning",
                        None,
                    );
                }
                let name = format!("CastPlay_{}.png", Local::now().format("%Y%m%d_%H%M%S"));
                resolved.path.join(name)
            }
        };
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

        let out_path = path.clone();
        let (w, h) = tokio::task::spawn_blocking(move || {
            screenshot::save_image_to_path(&final_img, &out_path, is_en)
        })
        .await
        .map_err(|e| e.to_string())??;
        Ok((w, h, path))
    }

    async fn capture_current_frame_cropped(&self, is_fullscreen: bool) -> Result<DynamicImage, String> {
        let is_en = self.effective_language() == "en";
        let ux = self.uxplay.clone();
        let hwnd = self.hwnd_raw.load(Ordering::Relaxed);
        let canvas_rect = if hwnd != 0 {
            native_window::get_video_canvas_screen_rect(
                hwnd,
                native_window::STREAM_TOPBAR_LOGICAL_PX,
                is_fullscreen,
            )
        } else {
            None
        };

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
            Err(if is_en {
                "Unable to capture screenshot right now".to_string()
            } else {
                "ไม่สามารถแคปภาพจากหน้าจอได้ในขณะนี้".to_string()
            })
        })
        .await
        .map_err(|e| e.to_string())?
    }

    pub fn schedule_persist_window_bounds(self: &Arc<Self>, bounds: WindowBounds) {
        let (in_display, overlay_open) = {
            let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            (guard.display_visible, guard.display_overlay_open)
        };
        if overlay_open || bounds.width < 320 || bounds.height < 240 {
            return;
        }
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
        self.rt.spawn(async move {
            tokio::select! {
                _ = token.cancelled() => return,
                _ = tokio::time::sleep(Duration::from_millis(500)) => {}
            }
            if token.is_cancelled() {
                return;
            }
            let to_save = {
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
            let _ = this.settings_service.save(&to_save);
        });
    }

    // ==================== ENGINE INSTALLER, FIREWALL & AUTO-UPDATER ====================

    pub async fn download_engine(self: &Arc<Self>) -> Result<String, String> {
        let is_en = self.effective_language() == "en";
        let cancel = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if guard.is_downloading_engine {
                return Err(if is_en {
                    "Engine download is already in progress".to_string()
                } else {
                    "กำลังดาวน์โหลด Engine อยู่แล้ว".to_string()
                });
            }
            guard.is_downloading_engine = true;
            guard.download_progress = 0.0;
            guard.download_status = if is_en {
                "Preparing download..."
            } else {
                "กำลังเตรียมการดาวน์โหลด..."
            }
            .to_string();
            let c = CancellationToken::new();
            *self.download_cancel.lock().unwrap_or_else(|e| e.into_inner()) = Some(c.clone());
            c
        };
        self.wake_ui();

        let this = self.clone();
        let svc = self.settings_service.clone();
        let res = engine_installer::download_and_install(&svc, cancel, is_en, move |pct, status| {
            {
                let mut guard = this.state.lock().unwrap_or_else(|e| e.into_inner());
                guard.download_progress = pct;
                guard.download_status = status;
            }
            this.wake_ui();
        })
        .await;

        {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.is_downloading_engine = false;
            match &res {
                Ok(_) => {
                    guard.download_progress = 100.0;
                    guard.download_status = if is_en {
                        "AirPlay Engine installed successfully!"
                    } else {
                        "ติดตั้ง AirPlay Engine เรียบร้อยแล้ว!"
                    }
                    .to_string();
                }
                Err(msg) => {
                    guard.download_status = msg.clone();
                }
            }
            *self.download_cancel.lock().unwrap_or_else(|e| e.into_inner()) = None;
        }

        match res {
            Ok(exe_path) => {
                let exe_str = exe_path.to_string_lossy().to_string();
                let updated = {
                    let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
                    guard.settings.custom_engine_path = exe_str.clone();
                    guard.settings.clone()
                };
                let _ = self.settings_service.save(&updated);
                self.refresh_diagnostics().await;
                self.emit_toast(
                    if is_en {
                        "AirPlay Engine (UxPlay) installed! Ready to receive mirroring."
                    } else {
                        "ติดตั้ง AirPlay Engine (UxPlay) เรียบร้อยแล้ว! พร้อมเริ่มรับสัญญาณทันที"
                    },
                    "success",
                    None,
                );
                Ok(exe_str)
            }
            Err(e) => {
                self.wake_ui();
                self.emit_toast(
                    if is_en {
                        format!("Engine download failed: {e}")
                    } else {
                        format!("ไม่สามารถดาวน์โหลด Engine ได้: {e}")
                    },
                    "error",
                    None,
                );
                Err(e)
            }
        }
    }

    pub async fn configure_firewall(&self) -> bool {
        let is_en = self.effective_language() == "en";
        self.emit_toast(
            if is_en {
                "Requesting Administrator (UAC) permission to configure Windows Firewall..."
            } else {
                "กำลังขอสิทธิ์ผู้ดูแลระบบ (UAC) เพื่อตั้งค่า Windows Firewall..."
            },
            "info",
            None,
        );
        let custom_path = self
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .settings
            .custom_engine_path
            .clone();
        let exe_path =
            system_check::find_uxplay_executable(&self.settings_service, Some(&custom_path));
        let ok = system_check::configure_firewall_rules(exe_path).await;
        if ok {
            self.emit_toast(
                if is_en {
                    "Windows Firewall rules added for AirPlay (TCP/UDP 7000-7100, mDNS 5353)."
                } else {
                    "เพิ่มกฎ Windows Firewall สำหรับ AirPlay (TCP/UDP 7000-7100, mDNS 5353) เรียบร้อยแล้ว"
                },
                "success",
                None,
            );
        } else {
            self.emit_toast(
                if is_en {
                    "Failed to add Firewall rules (Administrator UAC prompt may have been cancelled)."
                } else {
                    "ไม่สามารถเพิ่มกฎ Firewall ได้ (อาจมีการยกเลิกสิทธิ์ผู้ดูแลระบบ UAC)"
                },
                "error",
                None,
            );
        }
        ok
    }

    pub async fn check_for_updates(&self, startup: bool) -> Result<UpdateCheckResult, String> {
        {
            let mut g = self.state.lock().unwrap_or_else(|e| e.into_inner());
            g.update_state.checking = true;
            g.update_state.last_error = None;
        }
        self.wake_ui();

        let (release_timeout_ms, manifest_timeout_ms) = if startup {
            (3500, 6000)
        } else {
            (8000, 10000)
        };
        let res = updater::check_for_updates(release_timeout_ms, manifest_timeout_ms).await;
        {
            let mut g = self.state.lock().unwrap_or_else(|e| e.into_inner());
            g.update_state.checking = false;
            match &res {
                Ok(info) => {
                    g.update_state.available = Some(info.clone());
                }
                Err(e) => {
                    g.update_state.last_error = Some(e.clone());
                }
            }
        }
        if let Ok(info) = &res {
            self.log_event(
                "UPDATER",
                &format!(
                    "Checked updates: current=v{}, latest=v{}, available={}, mode={}",
                    info.current_version, info.latest_version, info.update_available, info.update_mode
                ),
            );
        }
        self.wake_ui();
        res
    }

    pub async fn install_available_update(self: &Arc<Self>, info: UpdateCheckResult) -> Result<(), String> {
        let is_en = self.effective_language() == "en";
        {
            let mut g = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if g.update_state.installing {
                return Ok(());
            }
            g.update_state.installing = true;
            g.update_state.last_error = None;
            g.update_state.progress_percent = 0.0;
            g.update_state.progress_status = if is_en {
                "Preparing update..."
            } else {
                "กำลังเตรียมอัปเดต..."
            }
            .to_string();
        }
        self.wake_ui();

        let this = self.clone();
        let staged = match updater::download_and_stage_update(&info, move |ev: UpdaterProgressEvent| {
            {
                let mut g = this.state.lock().unwrap_or_else(|e| e.into_inner());
                g.update_state.progress_percent = ev.percent;
                g.update_state.progress_status = ev.message;
            }
            this.wake_ui();
        })
        .await
        {
            Ok(s) => s,
            Err(e) => {
                {
                    let mut g = self.state.lock().unwrap_or_else(|e| e.into_inner());
                    g.update_state.installing = false;
                    g.update_state.last_error = Some(e.clone());
                }
                self.emit_toast(
                    if is_en {
                        format!("Update failed: {e}")
                    } else {
                        format!("อัปเดตไม่สำเร็จ: {e}")
                    },
                    "error",
                    None,
                );
                return Err(e);
            }
        };

        // Stop uxplay.exe, video host, watchers, and power-sleep state BEFORE swapping binary
        // and relaunching so zero child processes or handles linger into the new version.
        self.prepare_backend_for_exit();

        match updater::prepare_staged_update(&staged) {
            Ok(prepared) => {
                self.push_ui_command(UiCommand::FinalizeUpdateAndExit(prepared));
                Ok(())
            }
            Err(e) => {
                {
                    let mut g = self.state.lock().unwrap_or_else(|e| e.into_inner());
                    g.update_state.installing = false;
                    g.update_state.last_error = Some(e.clone());
                }
                self.emit_toast(
                    if is_en {
                        format!("Update failed: {e}")
                    } else {
                        format!("อัปเดตไม่สำเร็จ: {e}")
                    },
                    "error",
                    None,
                );
                Err(e)
            }
        }
    }

    fn prepare_backend_for_exit(&self) {
        self.exiting.store(true, Ordering::SeqCst);
        self.uxplay.mark_shutting_down();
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
        // Gracefully signal the embedded video window first so UxPlay tears down the active
        // AirPlay session cleanly on iPhone / iPad before we destroy containers & exit.
        if self.video_host.request_close_video_window() {
            std::thread::sleep(Duration::from_millis(120));
        }
        self.video_host.destroy_container();
        self.uxplay.stop_immediate_for_exit();
    }

    pub fn shutdown_and_exit(&self) {
        self.prepare_backend_for_exit();
        self.push_ui_command(UiCommand::ExitApp);
    }
}

#[cfg(windows)]
fn play_connection_sound(connected: bool) {
    std::thread::spawn(move || unsafe {
        #[link(name = "winmm")]
        extern "system" {
            fn PlaySoundW(psz_sound: *const u16, hmod: isize, fdw_sound: u32) -> i32;
        }
        const SND_ASYNC: u32 = 0x0001;
        const SND_NODEFAULT: u32 = 0x0002;
        const SND_ALIAS: u32 = 0x0001_0000;
        let alias = if connected {
            "DeviceConnect"
        } else {
            "DeviceDisconnect"
        };
        let wide: Vec<u16> = alias.encode_utf16().chain(std::iter::once(0)).collect();
        let _ = PlaySoundW(wide.as_ptr(), 0, SND_ALIAS | SND_ASYNC | SND_NODEFAULT);
    });
}

#[cfg(not(windows))]
fn play_connection_sound(_connected: bool) {}
