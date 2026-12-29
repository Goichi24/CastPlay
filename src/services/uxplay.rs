use std::fs;
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;

use chrono::Local;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::Mutex as AsyncMutex;
use tokio_util::sync::CancellationToken;

use crate::models::{default_device_name, AirPlaySettings, ReceiverState};
use crate::services::audio_branding;
use crate::services::mdns::AirPlayMdnsBroadcaster;

#[cfg(windows)]
use windows::Win32::Foundation::{CloseHandle, HANDLE};
#[cfg(windows)]
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
#[cfg(windows)]
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
    SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};
#[cfg(windows)]
use windows::Win32::System::Threading::{
    OpenProcess, TerminateProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
#[cfg(windows)]
const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

/// Parsed Apple client identity from UxPlay's AirPlay handshake.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ClientDeviceInfo {
    pub display_name: String,
    pub model: String,
    pub model_id: String,
}

/// Callbacks emitted by UxPlayService to Coordinator.
pub struct UxPlayCallbacks {
    pub on_state: Arc<dyn Fn(ReceiverState) + Send + Sync>,
    pub on_log: Arc<dyn Fn(String) + Send + Sync>,
    pub on_device: Arc<dyn Fn(ClientDeviceInfo) + Send + Sync>,
    pub on_audio_session_ready: Arc<dyn Fn(u32) + Send + Sync>,
}

struct ActiveProcess {
    child: Child,
    pid: u32,
    #[cfg(windows)]
    job_handle: isize,
    session_cancel: CancellationToken,
    flags: Arc<SessionFlags>,
}

#[cfg(windows)]
impl Drop for ActiveProcess {
    fn drop(&mut self) {
        if self.job_handle != 0 {
            unsafe {
                let _ = CloseHandle(HANDLE(self.job_handle as *mut _));
            }
            self.job_handle = 0;
        }
    }
}

struct SessionFlags {
    intentional_stop: AtomicBool,
    has_entered_connected: AtomicBool,
    uxplay_socket_initialized: AtomicBool,
    uxplay_dnssd_registered: AtomicBool,
    uxplay_dnssd_failed: AtomicBool,
}

impl SessionFlags {
    fn new() -> Self {
        Self {
            intentional_stop: AtomicBool::new(false),
            has_entered_connected: AtomicBool::new(false),
            uxplay_socket_initialized: AtomicBool::new(false),
            uxplay_dnssd_registered: AtomicBool::new(false),
            uxplay_dnssd_failed: AtomicBool::new(false),
        }
    }
}

/// Manages the external `uxplay.exe` + GStreamer process lifecycle asynchronously using Tokio.
/// Standard Video+Audio AirPlay mirroring only (Audio-Only mode & Now Playing removed in v1.5.0).
pub struct UxPlayService {
    lifecycle_gate: AsyncMutex<()>,
    active: Arc<StdMutex<Option<ActiveProcess>>>,
    snapshot_dir: Arc<StdMutex<Option<PathBuf>>>,
    mdns: AirPlayMdnsBroadcaster,
    callbacks: Arc<UxPlayCallbacks>,
    shutting_down: AtomicBool,
}

impl UxPlayService {
    pub fn new(callbacks: UxPlayCallbacks) -> Self {
        Self {
            lifecycle_gate: AsyncMutex::new(()),
            active: Arc::new(StdMutex::new(None)),
            snapshot_dir: Arc::new(StdMutex::new(None)),
            mdns: AirPlayMdnsBroadcaster::new(),
            callbacks: Arc::new(callbacks),
            shutting_down: AtomicBool::new(false),
        }
    }

    /// Prevents any concurrent background task from spawning a new `uxplay.exe` during app exit.
    pub fn mark_shutting_down(&self) {
        self.shutting_down.store(true, Ordering::SeqCst);
    }

    pub fn process_id(&self) -> Option<u32> {
        let guard = self.active.lock().unwrap_or_else(|e| e.into_inner());
        guard.as_ref().map(|p| p.pid)
    }

    #[cfg(test)]
    pub fn is_running(&self) -> bool {
        self.process_id().is_some()
    }

    pub fn emit_log(&self, message: &str) {
        let ts = Local::now().format("%H:%M:%S");
        (self.callbacks.on_log)(format!("[{ts}] {message}"));
    }

    pub async fn start(
        &self,
        uxplay_exe_path: &Path,
        settings: &AirPlaySettings,
        physical_mac: Option<&str>,
        local_ip: Option<&str>,
        app_data_folder: Option<&Path>,
    ) {
        if self.shutting_down.load(Ordering::SeqCst) {
            return;
        }
        let _gate = self.lifecycle_gate.lock().await;
        if self.shutting_down.load(Ordering::SeqCst) {
            return;
        }
        self.stop_core().await;

        let killed_lingering = tokio::task::spawn_blocking(|| kill_all_lingering_uxplay(1000))
            .await
            .unwrap_or(false);
        if killed_lingering {
            self.emit_log("[CLEANUP] ปิดโปรเซส uxplay.exe ที่ค้างอยู่เรียบร้อยแล้ว");
            tokio::time::sleep(Duration::from_millis(250)).await;
        }

        if !uxplay_exe_path.exists() {
            self.emit_log(&format!(
                "[ERROR] ไม่พบไฟล์ uxplay.exe ที่ {}",
                uxplay_exe_path.display()
            ));
            (self.callbacks.on_state)(ReceiverState::Error);
            return;
        }

        (self.callbacks.on_state)(ReceiverState::Starting);

        let snap_dir = self.prepare_snapshot_dir();
        let args = build_arguments(
            settings,
            physical_mac,
            local_ip,
            snap_dir.as_deref(),
            app_data_folder,
            None,
        );
        let exe_dir = uxplay_exe_path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));

        let mut cmd = Command::new(uxplay_exe_path);
        cmd.args(&args)
            .current_dir(&exe_dir)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());

        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP);

        configure_gstreamer_env(&mut cmd, &exe_dir);

        let exe_name = uxplay_exe_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("uxplay.exe");
        self.emit_log(&format!("[START] {exe_name} {}", args.join(" ")));

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                self.emit_log(&format!("[ERROR] ไม่สามารถเริ่มการทำงานของ UxPlay ได้: {e}"));
                (self.callbacks.on_state)(ReceiverState::Error);
                return;
            }
        };

        let pid = child.id().unwrap_or(0);
        #[cfg(windows)]
        let job_handle = attach_kill_on_close_job(pid);

        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        let session_cancel = CancellationToken::new();
        let flags = Arc::new(SessionFlags::new());

        {
            let mut guard = self.active.lock().unwrap_or_else(|e| e.into_inner());
            *guard = Some(ActiveProcess {
                child,
                pid,
                #[cfg(windows)]
                job_handle,
                session_cancel: session_cancel.clone(),
                flags: flags.clone(),
            });
        }

        let settings_clone = settings.clone();
        let mac_clone = physical_mac.map(ToString::to_string);

        // Spawn stdout reader
        if let Some(out) = stdout {
            let active = self.active.clone();
            let flags = flags.clone();
            let mdns = self.mdns.clone();
            let callbacks = self.callbacks.clone();
            let snap_dir_arc = self.snapshot_dir.clone();
            let s_clone = settings_clone.clone();
            let m_clone = mac_clone.clone();
            tokio::spawn(async move {
                let mut reader = BufReader::new(out).lines();
                while let Ok(Some(line)) = reader.next_line().await {
                    if !is_pid_active(&active, pid) {
                        break;
                    }
                    handle_output_line(
                        &line,
                        pid,
                        &flags,
                        &mdns,
                        &callbacks,
                        &snap_dir_arc,
                        &s_clone,
                        m_clone.as_deref(),
                        &active,
                    );
                }
            });
        }

        // Spawn stderr reader
        if let Some(err) = stderr {
            let active = self.active.clone();
            let flags = flags.clone();
            let mdns = self.mdns.clone();
            let callbacks = self.callbacks.clone();
            let snap_dir_arc = self.snapshot_dir.clone();
            let s_clone = settings_clone.clone();
            let m_clone = mac_clone.clone();
            tokio::spawn(async move {
                let mut reader = BufReader::new(err).lines();
                while let Ok(Some(line)) = reader.next_line().await {
                    if !is_pid_active(&active, pid) {
                        break;
                    }
                    handle_output_line(
                        &line,
                        pid,
                        &flags,
                        &mdns,
                        &callbacks,
                        &snap_dir_arc,
                        &s_clone,
                        m_clone.as_deref(),
                        &active,
                    );
                }
            });
        }

        // Background exit watcher (polls try_wait softly without holding locks during await)
        {
            let active = self.active.clone();
            let flags = flags.clone();
            let mdns = self.mdns.clone();
            let callbacks = self.callbacks.clone();
            let cancel = session_cancel.clone();
            tokio::spawn(async move {
                loop {
                    tokio::select! {
                        _ = cancel.cancelled() => return,
                        _ = tokio::time::sleep(Duration::from_millis(1000)) => {
                            let exited_code = {
                                let mut guard = active.lock().unwrap_or_else(|e| e.into_inner());
                                match guard.as_mut() {
                                    Some(ap) if ap.pid == pid => {
                                        match ap.child.try_wait() {
                                            Ok(Some(status)) => {
                                                let code = status.code().unwrap_or(-1);
                                                *guard = None;
                                                Some(code)
                                            }
                                            Ok(None) => None,
                                            Err(_) => {
                                                *guard = None;
                                                Some(-1)
                                            }
                                        }
                                    }
                                    _ => return,
                                }
                            };

                            if let Some(code) = exited_code {
                                let ts = Local::now().format("%H:%M:%S");
                                (callbacks.on_log)(format!("[{ts}] [EXIT] UxPlay หยุดทำงาน (Exit code: {code})"));
                                mdns.stop();
                                (callbacks.on_device)(ClientDeviceInfo::default());
                                let intentional = flags.intentional_stop.load(Ordering::SeqCst);
                                if !intentional && code != 0 {
                                    (callbacks.on_state)(ReceiverState::Error);
                                } else {
                                    (callbacks.on_state)(ReceiverState::Stopped);
                                }
                                return;
                            }
                        }
                    }
                }
            });
        }

        // Background Volume Mixer WASAPI2 branding watcher (1.5s until branded, then 25s backoff)
        {
            let active = self.active.clone();
            let cancel = session_cancel.clone();
            let callbacks = self.callbacks.clone();
            tokio::spawn(async move {
                let icon_path = audio_branding::get_app_icon_path();
                let mut is_branded = false;
                loop {
                    let wait = if is_branded {
                        Duration::from_secs(25)
                    } else {
                        Duration::from_millis(1500)
                    };
                    tokio::select! {
                        _ = cancel.cancelled() => break,
                        _ = tokio::time::sleep(wait) => {
                            if !is_pid_active(&active, pid) {
                                break;
                            }
                            let icon_clone = icon_path.clone();
                            let ok = tokio::task::spawn_blocking(move || {
                                audio_branding::apply_branding_for_process(pid, "CastPlay", &icon_clone)
                            })
                            .await
                            .unwrap_or(false);
                            if ok {
                                if !is_branded {
                                    (callbacks.on_audio_session_ready)(pid);
                                }
                                is_branded = true;
                            }
                        }
                    }
                }
            });
        }

        // Readiness + DNS-SD Fallback watcher (wait up to 6s for UxPlay 1.74 built-in DNS-SD)
        {
            let active = self.active.clone();
            let flags = flags.clone();
            let mdns = self.mdns.clone();
            let callbacks = self.callbacks.clone();
            let cancel = session_cancel.clone();
            let s_clone = settings_clone.clone();
            let m_clone = mac_clone.clone();

            tokio::spawn(async move {
                const MAX_WAIT_MS: u64 = 5000;
                const STEP_MS: u64 = 60;
                let mut waited = 0u64;

                while waited < MAX_WAIT_MS {
                    tokio::select! {
                        _ = cancel.cancelled() => return,
                        _ = tokio::time::sleep(Duration::from_millis(STEP_MS)) => {}
                    }
                    waited += STEP_MS;

                    if !is_pid_active(&active, pid) {
                        return;
                    }
                    if flags.uxplay_dnssd_failed.load(Ordering::SeqCst)
                        || flags.uxplay_dnssd_registered.load(Ordering::SeqCst)
                        || flags.uxplay_socket_initialized.load(Ordering::SeqCst)
                    {
                        break;
                    }
                }

                if is_pid_active(&active, pid) && !flags.has_entered_connected.load(Ordering::SeqCst)
                {
                    let native_ok = !flags.uxplay_dnssd_failed.load(Ordering::SeqCst)
                        && (flags.uxplay_dnssd_registered.load(Ordering::SeqCst)
                            || flags.uxplay_socket_initialized.load(Ordering::SeqCst));
                    let has_vpn = crate::services::system_check::has_active_virtual_or_vpn_adapter();
                    let has_explicit_nic = !s_clone.preferred_network_interface.trim().is_empty();

                    if !native_ok {
                        try_start_fallback_mdns(
                            &mdns,
                            &s_clone,
                            m_clone.as_deref(),
                            &callbacks,
                            None,
                            "UxPlay built-in DNS-SD ไม่ตอบสนอง",
                        );
                    } else if has_vpn || has_explicit_nic {
                        tokio::select! {
                            _ = cancel.cancelled() => return,
                            _ = tokio::time::sleep(Duration::from_millis(120)) => {}
                        }
                        let dev_name = s_clone.device_name.clone();
                        let live_id = tokio::task::spawn_blocking(move || {
                            crate::services::mdns::probe_uxplay_live_identity(&dev_name, 700)
                        })
                        .await
                        .ok()
                        .flatten();

                        if is_pid_active(&active, pid) && !cancel.is_cancelled() {
                            let reason = if has_explicit_nic {
                                format!(
                                    "ประกาศ mDNS ตรงบนเครือข่ายที่ผู้ใช้เลือก ({}) ด้วยคีย์ UxPlay ตรงกัน",
                                    s_clone.preferred_network_interface
                                )
                            } else {
                                "ตรวจพบ VPN/Virtual Adapter ที่อาจดึง Multicast 5353 ออกผิดการ์ด — ประกาศผ่านการ์ด LAN/Wi-Fi จริงด้วยคีย์ UxPlay ตรงกัน".to_string()
                            };
                            try_start_fallback_mdns(
                                &mdns,
                                &s_clone,
                                m_clone.as_deref(),
                                &callbacks,
                                live_id,
                                &reason,
                            );
                        }
                    } else {
                        let ts = Local::now().format("%H:%M:%S");
                        (callbacks.on_log)(format!(
                            "[{ts}] [mDNS] ใช้ระบบ DNS-SD ในตัวของ UxPlay 1.74 โดยตรง (ไม่เปิด Rust mDNS ซ้อนเพื่อป้องกัน TXT Record ชนกัน)"
                        ));
                    }

                    let ts = Local::now().format("%H:%M:%S");
                    (callbacks.on_log)(format!(
                        "[{ts}] [READY] CastPlay \"{}\" พร้อมรับการเชื่อมต่อจาก iPhone / iPad แล้ว",
                        s_clone.device_name
                    ));
                    (callbacks.on_state)(ReceiverState::WaitingForDevice);
                }
            });
        }
    }

    pub async fn stop(&self) {
        let _gate = self.lifecycle_gate.lock().await;
        self.stop_core().await;
    }

    /// Synchronous immediate stop used on application exit:
    /// 1. Locks out any new spawns via `mark_shutting_down()`.
    /// 2. Signals `uxplay.exe` gracefully (`WM_CLOSE` on video windows + `CTRL_BREAK_EVENT`) and
    ///    broadcasts mDNS Goodbye (TTL=0) so connected iPhones/iPads drop Screen Mirroring cleanly.
    /// 3. Waits briefly (~320ms) for TCP FIN teardown, then force-terminates via Job Object + sweep
    ///    so zero orphan `uxplay.exe` processes can ever remain.
    pub fn stop_immediate_for_exit(&self) {
        self.mark_shutting_down();
        let old = {
            let mut guard = self.active.lock().unwrap_or_else(|e| e.into_inner());
            guard.take()
        };
        if let Some(mut proc) = old {
            proc.flags.intentional_stop.store(true, Ordering::SeqCst);
            proc.session_cancel.cancel();
            request_graceful_uxplay_close(proc.pid);
            self.mdns.stop();
            // Give UxPlay up to 320ms to finish sending AirPlay RTSP/socket FIN & DNS-SD Goodbye
            let deadline = std::time::Instant::now() + Duration::from_millis(320);
            while std::time::Instant::now() < deadline {
                if matches!(proc.child.try_wait(), Ok(Some(_))) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            let _ = proc.child.start_kill();
            drop(proc); // Dropping closes Job Object -> Windows kills entire process tree immediately
        } else {
            self.mdns.stop();
        }
        let _ = kill_all_lingering_uxplay(500);
        self.cleanup_snapshot_dir();
    }

    async fn stop_core(&self) {
        let old = {
            let mut guard = self.active.lock().unwrap_or_else(|e| e.into_inner());
            guard.take()
        };

        if let Some(mut proc) = old {
            proc.flags.intentional_stop.store(true, Ordering::SeqCst);
            proc.session_cancel.cancel();
            let pid = proc.pid;
            let _ = tokio::task::spawn_blocking(move || request_graceful_uxplay_close(pid)).await;
            self.mdns.stop();

            // Wait up to 380ms for graceful AirPlay teardown & DNS-SD Goodbye before force-killing
            let exited_gracefully =
                tokio::time::timeout(Duration::from_millis(380), proc.child.wait())
                    .await
                    .is_ok();
            if !exited_gracefully {
                let _ = proc.child.start_kill();
                let _ = tokio::time::timeout(Duration::from_millis(900), proc.child.wait()).await;
            }
            drop(proc);
        } else {
            self.mdns.stop();
        }

        let _ = tokio::task::spawn_blocking(|| kill_all_lingering_uxplay(800)).await;
        self.cleanup_snapshot_dir();

        (self.callbacks.on_device)(ClientDeviceInfo::default());
        (self.callbacks.on_state)(ReceiverState::Stopped);
    }

    /// Reads the latest complete native-resolution JPEG frame written by GStreamer's tee snapshot branch.
    /// Validates JPEG SOI (FF D8) and EOI (FF D9) markers to skip any in-progress write.
    pub fn try_read_latest_snapshot_bytes(&self) -> Option<Vec<u8>> {
        let dir = {
            let guard = self.snapshot_dir.lock().unwrap_or_else(|e| e.into_inner());
            guard.clone()
        }?;

        if !dir.exists() {
            return None;
        }

        for attempt in 0..3 {
            if let Ok(entries) = fs::read_dir(&dir) {
                let mut candidates: Vec<(std::time::SystemTime, String, PathBuf)> = entries
                    .filter_map(|e| e.ok())
                    .filter_map(|e| {
                        let name = e.file_name().to_string_lossy().to_string();
                        if name.starts_with("frame_") && name.ends_with(".jpg") {
                            let meta = e.metadata().ok()?;
                            if meta.len() >= 1024 {
                                let modified = meta
                                    .modified()
                                    .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
                                return Some((modified, name, e.path()));
                            }
                        }
                        None
                    })
                    .collect();

                candidates.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));

                for (_, _, path) in candidates.into_iter().take(3) {
                    if let Ok(bytes) = fs::read(&path) {
                        if bytes.len() >= 1024
                            && bytes[0] == 0xFF
                            && bytes[1] == 0xD8
                            && bytes[bytes.len() - 2] == 0xFF
                            && bytes[bytes.len() - 1] == 0xD9
                        {
                            return Some(bytes);
                        }
                    }
                }
            }

            if attempt < 2 {
                std::thread::sleep(Duration::from_millis(25));
            }
        }

        None
    }

    fn prepare_snapshot_dir(&self) -> Option<PathBuf> {
        self.cleanup_snapshot_dir();
        let short_id = &uuid::Uuid::new_v4().simple().to_string()[..8];
        let dir = std::env::temp_dir()
            .join("CastPlay_Snapshots")
            .join(short_id);
        if fs::create_dir_all(&dir).is_ok() {
            let mut guard = self.snapshot_dir.lock().unwrap_or_else(|e| e.into_inner());
            *guard = Some(dir.clone());
            Some(dir)
        } else {
            None
        }
    }

    fn cleanup_snapshot_dir(&self) {
        let dir = {
            let mut guard = self.snapshot_dir.lock().unwrap_or_else(|e| e.into_inner());
            guard.take()
        };
        if let Some(path) = dir {
            let _ = fs::remove_dir_all(path);
        }
    }
}

fn is_pid_active(active: &Arc<StdMutex<Option<ActiveProcess>>>, pid: u32) -> bool {
    let guard = active.lock().unwrap_or_else(|e| e.into_inner());
    guard.as_ref().map(|p| p.pid == pid).unwrap_or(false)
}

#[allow(clippy::too_many_arguments)]
fn handle_output_line(
    line: &str,
    pid: u32,
    flags: &Arc<SessionFlags>,
    mdns: &AirPlayMdnsBroadcaster,
    callbacks: &Arc<UxPlayCallbacks>,
    snapshot_dir: &Arc<StdMutex<Option<PathBuf>>>,
    settings: &AirPlaySettings,
    physical_mac: Option<&str>,
    active: &Arc<StdMutex<Option<ActiveProcess>>>,
) {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return;
    }

    let ts = Local::now().format("%H:%M:%S");
    (callbacks.on_log)(format!("[{ts}] {trimmed}"));

    let lower = trimmed.to_ascii_lowercase();

    if lower.contains("register_dnssd")
        && (lower.contains("advertised") || lower.contains("registered"))
    {
        flags.uxplay_dnssd_registered.store(true, Ordering::SeqCst);
        return;
    }

    if lower.contains("initialized server socket") || lower.contains("listening on") {
        flags
            .uxplay_socket_initialized
            .store(true, Ordering::SeqCst);
        if !flags.has_entered_connected.load(Ordering::SeqCst) {
            (callbacks.on_state)(ReceiverState::WaitingForDevice);
        }
        return;
    }

    if (lower.contains("dnssd") || lower.contains("mdns"))
        && (lower.contains("error")
            || lower.contains("fail")
            || lower.contains("not running")
            || lower.contains("unable"))
    {
        flags.uxplay_dnssd_failed.store(true, Ordering::SeqCst);
        let ts2 = Local::now().format("%H:%M:%S");
        (callbacks.on_log)(format!(
            "[{ts2}] [HINT] ระบบ DNS-SD ในตัวของ UxPlay พบปัญหา — กำลังสลับใช้ Rust mDNS Broadcaster สำรอง"
        ));
        try_start_fallback_mdns(
            mdns,
            settings,
            physical_mac,
            callbacks,
            None,
            "พบข้อผิดพลาด DNS-SD จาก UxPlay",
        );
        return;
    }

    // Detect real connected Apple device name & hardware model from UxPlay's handshake line:
    // e.g. `connection request from iPad (iPad13,16) with deviceID = AA:BB:CC:DD:EE:FF`
    if let Some(info) = parse_uxplay_client_info(trimmed) {
        (callbacks.on_device)(info);
    } else if let Some(idx) = lower.find("client ") {
        if lower.contains("accepted") {
            let raw = trimmed[idx + "client ".len()..].trim();
            if !raw.to_ascii_lowercase().contains("socket") && !raw.is_empty() {
                (callbacks.on_device)(ClientDeviceInfo {
                    display_name: raw.to_string(),
                    model: String::new(),
                    model_id: String::new(),
                });
            }
        }
    }

    // Detect mirroring / video stream start (avoid broad "h264"/"h265" false positives)
    if lower.contains("raop_rtp_mirror starting")
        || lower.contains("starting mirroring")
        || lower.contains("begin video")
        || lower.contains("mirroring started")
    {
        flags.has_entered_connected.store(true, Ordering::SeqCst);
        (callbacks.on_state)(ReceiverState::Connected);
        trigger_immediate_audio_branding(pid, callbacks.on_audio_session_ready.clone());
        return;
    }

    // Detect disconnect
    if lower.contains("raop_rtp_mirror_stop")
        || lower.contains("client disconnected")
        || lower.contains("connection closed by peer")
    {
        flags.has_entered_connected.store(false, Ordering::SeqCst);
        clear_snapshot_files(snapshot_dir);
        (callbacks.on_device)(ClientDeviceInfo::default());
        if is_pid_active(active, pid) {
            (callbacks.on_state)(ReceiverState::WaitingForDevice);
        }
    }
}

fn try_start_fallback_mdns(
    mdns: &AirPlayMdnsBroadcaster,
    settings: &AirPlaySettings,
    physical_mac: Option<&str>,
    callbacks: &Arc<UxPlayCallbacks>,
    live_identity: Option<crate::services::mdns::UxPlayLiveIdentity>,
    reason: &str,
) {
    if (!settings.use_fixed_ports && live_identity.as_ref().and_then(|i| i.port).is_none())
        || mdns.is_running()
    {
        return;
    }

    let ts = Local::now().format("%H:%M:%S");
    (callbacks.on_log)(format!("[{ts}] [mDNS LAN] {reason}"));

    let log_cb = callbacks.on_log.clone();
    mdns.start(
        settings.device_name.clone(),
        physical_mac.unwrap_or_default().to_string(),
        7001,
        settings.enable_hevc,
        settings.enable_pin_protection,
        settings.remember_trusted_devices,
        settings.preferred_network_interface.clone(),
        live_identity,
        move |msg| {
            let ts = Local::now().format("%H:%M:%S");
            (log_cb)(format!("[{ts}] {msg}"));
        },
    );
}

fn trigger_immediate_audio_branding(pid: u32, on_audio_session_ready: Arc<dyn Fn(u32) + Send + Sync>) {
    tokio::spawn(async move {
        let icon_path = audio_branding::get_app_icon_path();
        for _ in 0..8 {
            let ic = icon_path.clone();
            let branded = tokio::task::spawn_blocking(move || {
                audio_branding::apply_branding_for_process(pid, "CastPlay", &ic)
            })
            .await
            .unwrap_or(false);
            if branded {
                (on_audio_session_ready)(pid);
                break;
            }
            tokio::time::sleep(Duration::from_millis(400)).await;
        }
    });
}

fn clear_snapshot_files(snapshot_dir: &Arc<StdMutex<Option<PathBuf>>>) {
    let dir = {
        let guard = snapshot_dir.lock().unwrap_or_else(|e| e.into_inner());
        guard.clone()
    };
    if let Some(path) = dir {
        if let Ok(entries) = fs::read_dir(path) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with("frame_") && name.ends_with(".jpg") {
                    let _ = fs::remove_file(entry.path());
                }
            }
        }
    }
}

/// Cleans up orphaned `%TEMP%\CastPlay_Snapshots` and legacy `%TEMP%\CastPlay_Metadata` folders on startup.
pub fn cleanup_orphaned_temp_directories() {
    if has_running_uxplay() {
        return;
    }
    for folder in ["CastPlay_Snapshots", "CastPlay_Metadata"] {
        let root = std::env::temp_dir().join(folder);
        if root.exists() {
            if let Ok(entries) = fs::read_dir(&root) {
                for entry in entries.flatten() {
                    let _ = fs::remove_dir_all(entry.path());
                }
            }
        }
    }
}

/// Returns the Recordings output directory (`Videos\CastPlay`, falling back to `Downloads\CastPlay`).
pub fn get_recordings_folder_path() -> PathBuf {
    let user_profile = std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);

    let videos = user_profile.join("Videos");
    let base = if videos.exists() {
        videos
    } else {
        user_profile.join("Downloads")
    };

    let target = base.join("CastPlay");
    let _ = fs::create_dir_all(&target);
    target
}

/// Pure, testable CLI argument builder for `uxplay.exe` v1.5.0.
/// Standard Video + Audio AirPlay mode ONLY — never emits `-ca`, `-md`, or `-vs 0`.
pub fn build_arguments(
    settings: &AirPlaySettings,
    physical_mac: Option<&str>,
    local_ip: Option<&str>,
    _snapshot_directory: Option<&Path>,
    app_data_folder: Option<&Path>,
    recordings_dir_override: Option<&Path>,
) -> Vec<String> {
    let mut args = Vec::new();

    let clean_name = if settings.device_name.trim().is_empty() {
        default_device_name()
    } else {
        settings.device_name.replace('"', "").trim().to_string()
    };

    args.push("-n".to_string());
    args.push(clean_name);
    args.push("-nh".to_string());
    // Protect active mirroring session from abrupt second-device hijacks (which race-corrupt
    // GStreamer wasapi2sink audio pipelines under `-nohold`), while still auto-cleaning any dead
    // or dropped sockets within 5 seconds via `-reset 5`.
    args.push("-reset".to_string());
    args.push("5".to_string());

    if let Some(lan_ip) = local_ip.and_then(parse_valid_lan_ipv4) {
        args.push("-i".to_string());
        args.push(lan_ip);
    }

    if let Some(mac) = physical_mac.map(str::trim).filter(|m| !m.is_empty()) {
        args.push("-m".to_string());
        args.push(mac.to_string());
    }

    // 4-Digit Access PIN (0001-9999, never 0000)
    if settings.enable_pin_protection {
        let valid_pin = AirPlaySettings::normalize_pin(&settings.access_pin);
        if settings.remember_trusted_devices {
            if let Some(app_data) = app_data_folder {
                let reg_path = app_data.join("trusted_clients.reg");
                args.push("-pin".to_string());
                args.push(valid_pin);
                args.push("-reg".to_string());
                args.push(reg_path.to_string_lossy().to_string());
            } else {
                args.push("-pw".to_string());
                args.push(valid_pin);
            }
        } else {
            args.push("-pw".to_string());
            args.push(valid_pin);
        }
    }

    // Audio & A/V sync pipeline (v1.7.5 anti-stutter audio-only fix — ZERO video latency impact!):
    // - Smooth Buffer Mode (Default, `smooth_buffer_mode = true`):
    //   • `min-threshold-time=0` eliminates GStreamer queue stall-refill dropouts (120ms threshold previously
    //     paused audio whenever queue dipped by 1ms on Wi-Fi jitter!).
    //   • `max-size-time=1.5s` absorbs large AirPlay audio bursts with zero drops.
    //   • `wasapi2sink` with 260ms ring buffer, 20ms period, `slave-method=skew`, `drift-tolerance=100ms`,
    //     `alignment-threshold=150ms`, `discont-wait=300ms`, `qos=false` prevents ring-buffer resets/clicks.
    // - Fast Realtime Mode (`smooth_buffer_mode = false`):
    //   • Keeps `-vsync no` and `d3d11videosink` 100% untouched for zero-hold ultra-low video latency.
    //   • Removes `leaky=downstream` (which dropped audio bursts) and `low-latency=true` / `processing-deadline=0`
    //     on `wasapi2sink` (which caused ~2.6ms WASAPI period underruns on Realtek/USB/Bluetooth audio drivers).
    //   • Uses clean non-leaky 600ms audio queue + stable 160ms/20ms WASAPI2 ring buffer for stutter-free audio!
    if settings.smooth_buffer_mode {
        args.push("-as".to_string());
        args.push("queue min-threshold-time=0 max-size-time=1500000000 max-size-buffers=0 max-size-bytes=0 ! wasapi2sink buffer-time=260000 latency-time=20000 slave-method=skew drift-tolerance=100000 alignment-threshold=150000000 discont-wait=300000000 continue-on-error=true qos=false enable-last-sample=false".to_string());
        args.push("-al".to_string());
        args.push("0.25".to_string());
    } else {
        args.push("-vsync".to_string());
        args.push("no".to_string());
        args.push("-as".to_string());
        args.push("queue min-threshold-time=0 max-size-time=600000000 max-size-buffers=0 max-size-bytes=0 ! wasapi2sink buffer-time=160000 latency-time=20000 slave-method=skew drift-tolerance=100000 alignment-threshold=120000000 discont-wait=250000000 continue-on-error=true qos=false enable-last-sample=false".to_string());
        args.push("-al".to_string());
        args.push("0.15".to_string());
    }

    // Standard Video + Audio AirPlay mirroring configuration
    let res = if settings.resolution.trim().is_empty() {
        "1920x1080"
    } else {
        settings.resolution.trim()
    };
    let fps = if matches!(settings.fps, 30 | 60) {
        settings.fps
    } else {
        60
    };
    args.push("-s".to_string());
    args.push(format!("{res}@{fps}"));
    args.push("-fps".to_string());
    args.push(fps.to_string());

    // Zero-CPU Native MP4 Recording
    if settings.enable_mp4_recording {
        let rec_dir = recordings_dir_override
            .map(Path::to_path_buf)
            .unwrap_or_else(|| {
                crate::services::screenshot::resolve_output_dir(
                    &settings.custom_save_dir,
                    get_recordings_folder_path(),
                )
                .path
            });
        let stamp = Local::now().format("%Y%m%d_%H%M%S");
        let rec_prefix = rec_dir.join(format!("CastPlay_{stamp}"));
        args.push("-mp4".to_string());
        args.push(rec_prefix.to_string_lossy().to_string());
    }

    if settings.enable_hevc {
        args.push("-h265".to_string());
    }

    args.push("-vd".to_string());
    args.push("decodebin".to_string());
    args.push("-vc".to_string());
    args.push("videoconvert n-threads=0".to_string());
    args.push("-vs".to_string());
    args.push(build_video_sink_argument());

    if settings.use_fixed_ports {
        args.push("-p".to_string());
        args.push("7000".to_string());
    }

    args
}

/// Builds the ultra-low-latency 60 FPS Direct3D11 video sink argument for UxPlay 1.74.
/// - Direct `d3d11videosink` so UxPlay identifies `d3d11videosink_h264`/`d3d11videosink_h265` natively.
/// - `qos=false max-lateness=-1` prevents Wi-Fi jitter (>20ms) from triggering upstream decoder frame drops.
/// - `processing-deadline=0` removes GStreamer's default 20ms sink deadline latency.
pub fn build_video_sink_argument() -> String {
    "d3d11videosink qos=false max-lateness=-1 processing-deadline=0 enable-last-sample=false"
        .to_string()
}

pub fn parse_valid_lan_ipv4(ip_text: &str) -> Option<String> {
    let trimmed = ip_text.trim();
    let ip: Ipv4Addr = trimmed.parse().ok()?;
    if ip.is_loopback() {
        return None;
    }
    let octets = ip.octets();
    if octets[0] == 169 && octets[1] == 254 {
        return None;
    }
    Some(ip.to_string())
}

fn configure_gstreamer_env(cmd: &mut Command, exe_dir: &Path) {
    let existing_path = std::env::var("PATH").unwrap_or_default();
    let mut path_parts: Vec<String> = vec![exe_dir.to_string_lossy().to_string()];

    let parent_dir = exe_dir.parent();
    let mut candidate_bins = vec![exe_dir.join("bin"), exe_dir.join("gstreamer").join("bin")];
    if let Some(p) = parent_dir {
        candidate_bins.push(p.join("bin"));
        candidate_bins.push(p.join("gstreamer").join("bin"));
    }

    for dir in candidate_bins {
        if dir.exists() {
            path_parts.push(dir.to_string_lossy().to_string());
        }
    }

    let joined_path = format!("{};{}", path_parts.join(";"), existing_path);
    cmd.env("PATH", joined_path);

    let mut candidate_plugins = vec![
        exe_dir.join("lib").join("gstreamer-1.0"),
        exe_dir.join("gstreamer-1.0"),
        exe_dir.join("gstreamer").join("lib").join("gstreamer-1.0"),
    ];
    if let Some(p) = parent_dir {
        candidate_plugins.push(p.join("lib").join("gstreamer-1.0"));
        candidate_plugins.push(p.join("gstreamer").join("lib").join("gstreamer-1.0"));
    }

    for plugin_dir in candidate_plugins {
        if plugin_dir.exists() {
            let p_str = plugin_dir.to_string_lossy().to_string();
            cmd.env("GST_PLUGIN_PATH", &p_str);
            cmd.env("GST_PLUGIN_SYSTEM_PATH", &p_str);
            break;
        }
    }
}

#[cfg(windows)]
fn attach_kill_on_close_job(pid: u32) -> isize {
    if pid == 0 {
        return 0;
    }
    unsafe {
        let Ok(job) = CreateJobObjectW(None, None) else {
            return 0;
        };
        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let ok = SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            &info as *const _ as *const _,
            std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        );
        if ok.is_err() {
            let _ = CloseHandle(job);
            return 0;
        }
        if let Ok(proc_handle) = OpenProcess(
            windows::Win32::System::Threading::PROCESS_SET_QUOTA | PROCESS_TERMINATE,
            false,
            pid,
        ) {
            let _ = AssignProcessToJobObject(job, proc_handle);
            let _ = CloseHandle(proc_handle);
        }
        job.0 as isize
    }
}

/// Sends a graceful shutdown cue to `uxplay.exe` (posts `WM_CLOSE` to any GStreamer video windows
/// owned by `pid` + best-effort `CTRL_BREAK_EVENT`) so UxPlay cleanly tears down the active AirPlay
/// RTSP/mirror session and notifies iOS/iPadOS immediately before process termination.
#[cfg(windows)]
fn request_graceful_uxplay_close(pid: u32) {
    use windows::Win32::Foundation::{BOOL, HWND, LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowThreadProcessId, PostMessageW, WM_CLOSE,
    };

    if pid == 0 {
        return;
    }

    unsafe extern "system" fn close_pid_windows(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let target_pid = lparam.0 as u32;
        let mut wpid: u32 = 0;
        let _ = GetWindowThreadProcessId(hwnd, Some(&mut wpid));
        if wpid == target_pid {
            let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
        }
        BOOL(1)
    }

    unsafe {
        let _ = EnumWindows(Some(close_pid_windows), LPARAM(pid as isize));
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GenerateConsoleCtrlEvent(dw_ctrl_event: u32, dw_process_group_id: u32) -> i32;
    }
    const CTRL_BREAK_EVENT: u32 = 1;
    unsafe {
        let _ = GenerateConsoleCtrlEvent(CTRL_BREAK_EVENT, pid);
    }
}

#[cfg(not(windows))]
fn request_graceful_uxplay_close(_pid: u32) {}

#[cfg(windows)]
fn enumerate_uxplay_pids() -> Vec<u32> {
    let mut pids = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return pids;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snap, &mut entry).is_ok() {
            loop {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
                if name.eq_ignore_ascii_case("uxplay.exe") {
                    pids.push(entry.th32ProcessID);
                }
                if Process32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }
    pids
}

#[cfg(not(windows))]
fn enumerate_uxplay_pids() -> Vec<u32> {
    Vec::new()
}

pub fn has_running_uxplay() -> bool {
    !enumerate_uxplay_pids().is_empty()
}

#[cfg(windows)]
pub fn kill_all_lingering_uxplay(wait_ms: u32) -> bool {
    let pids = enumerate_uxplay_pids();
    let mut killed_any = false;
    for pid in pids {
        unsafe {
            if let Ok(h) = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, pid) {
                if TerminateProcess(h, 1).is_ok() {
                    killed_any = true;
                    if wait_ms > 0 {
                        let _ = WaitForSingleObject(h, wait_ms);
                    }
                }
                let _ = CloseHandle(h);
            }
        }
    }
    killed_any
}

#[cfg(not(windows))]
pub fn kill_all_lingering_uxplay(_wait_ms: u32) -> bool {
    false
}

/// Maps Apple hardware model identifiers (e.g. `iPad13,16`, `iPhone16,2`) to readable marketing names.
pub fn friendly_apple_model(model: &str) -> Option<&'static str> {
    match model.trim() {
        // iPad Air
        "iPad11,3" | "iPad11,4" => Some("iPad Air 3"),
        "iPad13,1" | "iPad13,2" => Some("iPad Air 4"),
        "iPad13,16" | "iPad13,17" => Some("iPad Air 5"),
        "iPad14,8" | "iPad14,9" => Some("iPad Air 11\" (M2)"),
        "iPad14,10" | "iPad14,11" => Some("iPad Air 13\" (M2)"),
        "iPad15,3" | "iPad15,4" => Some("iPad Air 11\" (M3)"),
        "iPad15,5" | "iPad15,6" => Some("iPad Air 13\" (M3)"),

        // iPad (standard)
        "iPad7,11" | "iPad7,12" => Some("iPad 7"),
        "iPad11,6" | "iPad11,7" => Some("iPad 8"),
        "iPad12,1" | "iPad12,2" => Some("iPad 9"),
        "iPad13,18" | "iPad13,19" => Some("iPad 10"),
        "iPad15,7" | "iPad15,8" => Some("iPad (A16)"),

        // iPad mini
        "iPad11,1" | "iPad11,2" => Some("iPad mini 5"),
        "iPad14,1" | "iPad14,2" => Some("iPad mini 6"),
        "iPad16,1" | "iPad16,2" => Some("iPad mini (A17 Pro)"),

        // iPad Pro
        "iPad8,1" | "iPad8,2" | "iPad8,3" | "iPad8,4" => Some("iPad Pro 11\" (1st gen)"),
        "iPad8,5" | "iPad8,6" | "iPad8,7" | "iPad8,8" => Some("iPad Pro 12.9\" (3rd gen)"),
        "iPad8,9" | "iPad8,10" => Some("iPad Pro 11\" (2nd gen)"),
        "iPad8,11" | "iPad8,12" => Some("iPad Pro 12.9\" (4th gen)"),
        "iPad13,4" | "iPad13,5" | "iPad13,6" | "iPad13,7" => Some("iPad Pro 11\" (M1)"),
        "iPad13,8" | "iPad13,9" | "iPad13,10" | "iPad13,11" => Some("iPad Pro 12.9\" (M1)"),
        "iPad14,3" | "iPad14,4" => Some("iPad Pro 11\" (M2)"),
        "iPad14,5" | "iPad14,6" => Some("iPad Pro 12.9\" (M2)"),
        "iPad16,3" | "iPad16,4" => Some("iPad Pro 11\" (M4)"),
        "iPad16,5" | "iPad16,6" => Some("iPad Pro 13\" (M4)"),

        // iPhone
        "iPhone12,1" => Some("iPhone 11"),
        "iPhone12,3" => Some("iPhone 11 Pro"),
        "iPhone12,5" => Some("iPhone 11 Pro Max"),
        "iPhone12,8" => Some("iPhone SE (2nd gen)"),
        "iPhone13,1" => Some("iPhone 12 mini"),
        "iPhone13,2" => Some("iPhone 12"),
        "iPhone13,3" => Some("iPhone 12 Pro"),
        "iPhone13,4" => Some("iPhone 12 Pro Max"),
        "iPhone14,4" => Some("iPhone 13 mini"),
        "iPhone14,5" => Some("iPhone 13"),
        "iPhone14,2" => Some("iPhone 13 Pro"),
        "iPhone14,3" => Some("iPhone 13 Pro Max"),
        "iPhone14,6" => Some("iPhone SE (3rd gen)"),
        "iPhone14,7" => Some("iPhone 14"),
        "iPhone14,8" => Some("iPhone 14 Plus"),
        "iPhone15,2" => Some("iPhone 14 Pro"),
        "iPhone15,3" => Some("iPhone 14 Pro Max"),
        "iPhone15,4" => Some("iPhone 15"),
        "iPhone15,5" => Some("iPhone 15 Plus"),
        "iPhone16,1" => Some("iPhone 15 Pro"),
        "iPhone16,2" => Some("iPhone 15 Pro Max"),
        "iPhone17,3" => Some("iPhone 16"),
        "iPhone17,4" => Some("iPhone 16 Plus"),
        "iPhone17,1" => Some("iPhone 16 Pro"),
        "iPhone17,2" => Some("iPhone 16 Pro Max"),
        "iPhone17,5" => Some("iPhone 16e"),
        "iPhone18,1" => Some("iPhone 17 Pro"),
        "iPhone18,2" => Some("iPhone 17 Pro Max"),
        "iPhone18,3" => Some("iPhone 17"),
        "iPhone18,4" => Some("iPhone 17 Air"),
        _ => None,
    }
}

/// Parses UxPlay's `connection request from <DeviceName> (<ModelId>) with deviceID = ...` line
/// into structured `ClientDeviceInfo` (display_name, friendly model, raw model_id).
pub fn parse_uxplay_client_info(line: &str) -> Option<ClientDeviceInfo> {
    let lower = line.to_ascii_lowercase();
    let prefix = "connection request from ";
    let start = lower.find(prefix)? + prefix.len();
    let rest = line[start..].trim();
    let before_dev_id = match rest.to_ascii_lowercase().find(" with deviceid") {
        Some(pos) => rest[..pos].trim(),
        None => rest,
    };
    if before_dev_id.is_empty() {
        return None;
    }

    // Check for trailing "(ModelId)" such as "iPad (iPad13,16)"
    if let (Some(open), Some(close)) = (before_dev_id.rfind('('), before_dev_id.rfind(')')) {
        if close > open {
            let raw_name = before_dev_id[..open].trim();
            let raw_model = before_dev_id[open + 1..close].trim();
            let friendly_model = friendly_apple_model(raw_model);

            if let Some(model_label) = friendly_model {
                let name_lower = raw_name.to_ascii_lowercase();
                let display_name = if raw_name.is_empty()
                    || matches!(name_lower.as_str(), "ipad" | "iphone" | "mac" | "ipod")
                {
                    model_label.to_string()
                } else if name_lower.contains(&model_label.to_ascii_lowercase()) {
                    raw_name.to_string()
                } else {
                    format!("{raw_name} ({model_label})")
                };
                return Some(ClientDeviceInfo {
                    display_name,
                    model: model_label.to_string(),
                    model_id: raw_model.to_string(),
                });
            }

            let display_name = if !raw_name.is_empty() {
                let name_lower = raw_name.to_ascii_lowercase();
                if matches!(name_lower.as_str(), "ipad" | "iphone" | "mac") && !raw_model.is_empty()
                {
                    format!("{raw_name} ({raw_model})")
                } else {
                    raw_name.to_string()
                }
            } else {
                raw_model.to_string()
            };
            return Some(ClientDeviceInfo {
                display_name,
                model: raw_model.to_string(),
                model_id: raw_model.to_string(),
            });
        }
    }

    Some(ClientDeviceInfo {
        display_name: before_dev_id.to_string(),
        model: String::new(),
        model_id: String::new(),
    })
}

/// Convenience wrapper returning just the formatted display label.
#[cfg(test)]
pub fn parse_uxplay_client_identity(line: &str) -> Option<String> {
    parse_uxplay_client_info(line).map(|info| info.display_name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_real_apple_device_name_and_model_from_uxplay_log() {
        assert_eq!(
            parse_uxplay_client_identity(
                "connection request from iPad (iPad13,16) with deviceID = AA:BB:CC:DD:EE:FF"
            ),
            Some("iPad Air 5".to_string())
        );
        assert_eq!(
            parse_uxplay_client_identity(
                "connection request from Goichi's iPad (iPad13,16) with deviceID = AA:BB:CC:DD:EE:FF"
            ),
            Some("Goichi's iPad (iPad Air 5)".to_string())
        );
        assert_eq!(
            parse_uxplay_client_identity(
                "connection request from iPhone (iPhone16,2) with deviceID = 11:22:33:44:55:66"
            ),
            Some("iPhone 15 Pro Max".to_string())
        );
        assert_eq!(
            parse_uxplay_client_identity("Accepted IPv4 client on socket 548, port 7000"),
            None
        );
    }

    #[test]
    fn cli_builder_excludes_audio_only_flags_and_metadata() {
        let s = AirPlaySettings {
            device_name: "Desk TV".into(),
            resolution: "1920x1080".into(),
            fps: 60,
            enable_hevc: true,
            enable_pin_protection: true,
            access_pin: "4321".into(),
            remember_trusted_devices: true,
            use_fixed_ports: true,
            ..Default::default()
        };

        let args = build_arguments(
            &s,
            Some("AA:BB:CC:DD:EE:FF"),
            Some("192.168.1.50"),
            Some(Path::new("C:\\Temp\\snap")),
            Some(Path::new("C:\\AppData\\AirPlayReceiver")),
            None,
        );

        // Must never emit Audio-Only or Now Playing flags
        assert!(!args.iter().any(|a| a == "-ca"));
        assert!(!args.iter().any(|a| a == "-md"));
        assert!(!args.iter().any(|a| a == "-vsync"));
        assert!(!args.windows(2).any(|w| w[0] == "-vs" && w[1] == "0"));

        // Must emit standard Video + Audio flags accurately (no `-nohold` so active sessions aren't hijacked)
        assert!(args.windows(2).any(|w| w == ["-n", "Desk TV"]));
        assert!(args.contains(&"-nh".to_string()));
        assert!(!args.contains(&"-nohold".to_string()));
        assert!(args.windows(2).any(|w| w == ["-reset", "5"]));
        assert!(args.windows(2).any(|w| w == ["-i", "192.168.1.50"]));
        assert!(args.windows(2).any(|w| w == ["-m", "AA:BB:CC:DD:EE:FF"]));
        assert!(args.windows(2).any(|w| w == ["-pin", "4321"]));
        assert!(args
            .windows(2)
            .any(|w| w[0] == "-reg" && w[1].ends_with("trusted_clients.reg")));
        assert!(args.windows(2).any(|w| w == ["-s", "1920x1080@60"]));
        assert!(args.windows(2).any(|w| w == ["-fps", "60"]));
        assert!(args.contains(&"-h265".to_string()));
        assert!(args.windows(2).any(|w| w == ["-vd", "decodebin"]));
        assert!(args.windows(2).any(|w| w == ["-vc", "videoconvert n-threads=0"]));
        assert!(args.windows(2).any(|w| w == ["-p", "7000"]));
        assert!(args.windows(2).any(|w| {
            w[0] == "-vs"
                && w[1]
                    == "d3d11videosink qos=false max-lateness=-1 processing-deadline=0 enable-last-sample=false"
        }));
    }

    #[test]
    fn cli_builder_pw_mode_and_mp4_recording() {
        let s = AirPlaySettings {
            enable_pin_protection: true,
            access_pin: "0000".into(), // must normalize to 1234
            remember_trusted_devices: false,
            enable_mp4_recording: true,
            smooth_buffer_mode: false,
            use_fixed_ports: false,
            ..Default::default()
        };

        let args = build_arguments(
            &s,
            None,
            Some("169.254.1.2"), // APIPA must be ignored
            None,
            None,
            Some(Path::new("C:\\Videos\\CastPlay")),
        );

        assert!(!args.iter().any(|a| a == "-i"));
        assert!(args.windows(2).any(|w| w == ["-pw", "1234"]));
        assert!(!args.iter().any(|a| a == "-pin"));
        assert!(args
            .windows(2)
            .any(|w| w[0] == "-mp4" && w[1].contains("CastPlay_")));
        assert!(args.windows(2).any(|w| w == ["-vsync", "no"]));
        assert!(args.windows(2).any(|w| w == ["-al", "0.15"]));
        assert!(args.windows(2).any(|w| {
            w[0] == "-as"
                && w[1].contains("buffer-time=160000")
                && w[1].contains("alignment-threshold=120000000")
                && !w[1].contains("leaky=downstream")
                && !w[1].contains("low-latency=true")
        }));
        assert!(!args.iter().any(|a| a == "-p"));
        assert!(args.windows(2).any(|w| {
            w[0] == "-vs"
                && w[1]
                    == "d3d11videosink qos=false max-lateness=-1 processing-deadline=0 enable-last-sample=false"
        }));
    }

    #[tokio::test]
    async fn lifecycle_start_stop_5_rounds_and_zero_orphan_processes() {
        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let local_engine = manifest_dir
            .join("publish")
            .join("win-x64")
            .join("engine")
            .join("uxplay.exe");
        let engine_path = if local_engine.is_file() {
            local_engine
        } else {
            manifest_dir
                .parent()
                .unwrap()
                .join("publish")
                .join("win-x64")
                .join("engine")
                .join("uxplay.exe")
        };

        if !engine_path.is_file() {
            // Skip live process test only if uxplay.exe is not bundled in workspace
            return;
        }

        let states = Arc::new(StdMutex::new(Vec::<ReceiverState>::new()));
        let states_cb = states.clone();

        let svc = UxPlayService::new(UxPlayCallbacks {
            on_state: Arc::new(move |st| {
                states_cb.lock().unwrap().push(st);
            }),
            on_log: Arc::new(|_| {}),
            on_device: Arc::new(|_| {}),
            on_audio_session_ready: Arc::new(|_| {}),
        });

        let mut settings = AirPlaySettings {
            device_name: "CastPlay QA Test".into(),
            ..Default::default()
        };

        // 5 consecutive start/stop cycles verifying no deadlock or lingering process
        for round in 0..5 {
            settings.fps = if round % 2 == 0 { 60 } else { 30 };
            svc.start(&engine_path, &settings, None, None, None).await;
            assert!(
                svc.is_running(),
                "UxPlay should be running in round {}",
                round + 1
            );
            tokio::time::sleep(Duration::from_millis(350)).await;
            svc.stop().await;
            assert!(
                !svc.is_running(),
                "UxPlay should be stopped after round {}",
                round + 1
            );
        }

        // Simulate immediate app exit while running -> must leave zero orphan uxplay.exe
        svc.start(&engine_path, &settings, None, None, None).await;
        assert!(svc.is_running());
        tokio::time::sleep(Duration::from_millis(250)).await;
        svc.stop_immediate_for_exit();
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert!(
            !has_running_uxplay(),
            "No orphan uxplay.exe processes should remain after exit"
        );
    }
}
