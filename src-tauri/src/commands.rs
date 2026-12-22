use std::path::PathBuf;
use std::sync::Arc;

use chrono::Local;
use tauri::{AppHandle, Manager, State};

use crate::coordinator::AppCoordinator;
use crate::models::{
    AirPlaySettings, AppStateSnapshot, DisplayMode, DisplayStatePayload, SystemDiagnostics,
};
use crate::services::{
    screenshot, tray,
    updater::{self, UpdateCheckResult},
    uxplay,
};

#[tauri::command]
pub fn get_app_state(coord: State<'_, Arc<AppCoordinator>>) -> AppStateSnapshot {
    coord.snapshot()
}

#[tauri::command]
pub fn get_display_state(coord: State<'_, Arc<AppCoordinator>>) -> DisplayStatePayload {
    coord.display_snapshot()
}

#[tauri::command]
pub fn get_logs(coord: State<'_, Arc<AppCoordinator>>) -> Vec<String> {
    coord.get_logs()
}

#[tauri::command]
pub fn get_diagnostic_report(coord: State<'_, Arc<AppCoordinator>>) -> String {
    coord.build_diagnostic_report()
}

#[tauri::command]
pub fn clear_logs(coord: State<'_, Arc<AppCoordinator>>) {
    coord.clear_logs();
}

#[tauri::command]
pub async fn update_settings(
    coord: State<'_, Arc<AppCoordinator>>,
    settings: AirPlaySettings,
) -> Result<AppStateSnapshot, String> {
    coord.update_settings(settings).await
}

#[tauri::command]
pub async fn set_run_at_startup(
    coord: State<'_, Arc<AppCoordinator>>,
    enable: bool,
) -> Result<AppStateSnapshot, String> {
    coord.set_run_at_startup(enable).await
}

#[tauri::command]
pub async fn toggle_receiver(coord: State<'_, Arc<AppCoordinator>>) -> Result<(), String> {
    coord.toggle_receiver().await
}

#[tauri::command]
pub async fn start_receiver(coord: State<'_, Arc<AppCoordinator>>) -> Result<(), String> {
    coord.start_receiver().await
}

#[tauri::command]
pub async fn stop_receiver(coord: State<'_, Arc<AppCoordinator>>) -> Result<(), String> {
    coord.stop_receiver().await;
    Ok(())
}

#[tauri::command]
pub async fn refresh_diagnostics(
    coord: State<'_, Arc<AppCoordinator>>,
) -> Result<SystemDiagnostics, String> {
    Ok(coord.refresh_diagnostics().await)
}

#[tauri::command]
pub async fn download_engine(coord: State<'_, Arc<AppCoordinator>>) -> Result<String, String> {
    coord.download_engine().await
}

#[tauri::command]
pub async fn set_custom_engine_path(
    coord: State<'_, Arc<AppCoordinator>>,
    path: String,
) -> Result<SystemDiagnostics, String> {
    coord.set_custom_engine_path(path).await
}

#[tauri::command]
pub async fn configure_firewall(coord: State<'_, Arc<AppCoordinator>>) -> Result<bool, String> {
    Ok(coord.configure_firewall().await)
}

#[tauri::command]
pub fn open_recordings_folder() -> Result<(), String> {
    let folder = uxplay::get_recordings_folder_path();
    std::process::Command::new("explorer.exe")
        .arg(folder)
        .spawn()
        .map_err(|e| format!("ไม่สามารถเปิดโฟลเดอร์วิดีโอได้: {e}"))?;
    Ok(())
}

#[tauri::command]
pub fn open_bonjour_page() -> Result<(), String> {
    #[cfg(windows)]
    {
        std::process::Command::new("cmd.exe")
            .args(["/C", "start", "", "https://support.apple.com/en-us/106380"])
            .spawn()
            .map_err(|e| format!("ไม่สามารถเปิดเบราว์เซอร์ได้: {e}"))?;
    }
    Ok(())
}

#[tauri::command]
pub fn hide_main_to_tray(app: AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.set_skip_taskbar(true);
        let _ = win.hide();
    }
}

#[tauri::command]
pub fn open_main_window(app: AppHandle) {
    tray::hide_tray_flyout(&app);
    tray::restore_main_window(&app);
}

#[tauri::command]
pub fn hide_tray_flyout(app: AppHandle) {
    tray::hide_tray_flyout(&app);
}

#[tauri::command]
pub fn exit_application(coord: State<'_, Arc<AppCoordinator>>) {
    coord.shutdown_and_exit();
}

// ==================== DISPLAY WINDOW COMMANDS ====================

#[tauri::command]
pub async fn display_set_mode(
    coord: State<'_, Arc<AppCoordinator>>,
    mode: DisplayMode,
) -> Result<(), String> {
    coord.set_display_mode_from_display(mode).await;
    Ok(())
}

#[tauri::command]
pub async fn display_toggle_always_on_top(
    coord: State<'_, Arc<AppCoordinator>>,
) -> Result<bool, String> {
    Ok(coord.toggle_always_on_top_from_display().await)
}

#[tauri::command]
pub async fn display_toggle_pause(coord: State<'_, Arc<AppCoordinator>>) -> Result<bool, String> {
    coord.toggle_pause().await
}

#[tauri::command]
pub fn display_get_default_screenshot_path() -> String {
    let dir = screenshot::get_downloads_folder_path();
    let name = format!("CastPlay_{}.png", Local::now().format("%Y%m%d_%H%M%S"));
    dir.join(name).to_string_lossy().to_string()
}

#[tauri::command]
pub async fn display_save_screenshot(
    coord: State<'_, Arc<AppCoordinator>>,
    path: String,
) -> Result<(u32, u32), String> {
    coord.capture_and_save_screenshot(PathBuf::from(path)).await
}

#[tauri::command]
pub fn display_hide(coord: State<'_, Arc<AppCoordinator>>) {
    coord.hide_display_window();
}

#[tauri::command]
pub fn display_sync_layout(coord: State<'_, Arc<AppCoordinator>>) {
    coord.sync_display_window_layout();
}

#[tauri::command]
pub fn display_set_overlay_open(coord: State<'_, Arc<AppCoordinator>>, open: bool) {
    coord.set_display_overlay_open(open);
}

#[tauri::command]
pub fn set_glass_opacity_live(
    coord: State<'_, Arc<AppCoordinator>>,
    opacity: u8,
    persist: bool,
) {
    coord.set_glass_opacity_live(opacity, persist);
}

#[tauri::command]
pub fn set_accent_color_live(
    coord: State<'_, Arc<AppCoordinator>>,
    color: String,
    persist: bool,
) {
    coord.set_accent_color_live(color, persist);
}

#[tauri::command]
pub fn set_stream_volume(coord: State<'_, Arc<AppCoordinator>>, volume: u8, persist: bool) {
    coord.set_stream_volume(volume, persist);
}

#[tauri::command]
pub fn toggle_stream_mute(coord: State<'_, Arc<AppCoordinator>>) -> bool {
    coord.toggle_stream_mute()
}

#[tauri::command]
pub fn clear_recent_devices(
    coord: State<'_, Arc<AppCoordinator>>,
) -> Result<AppStateSnapshot, String> {
    coord.clear_recent_devices()
}

#[tauri::command]
pub async fn check_for_updates(
    coord: State<'_, Arc<AppCoordinator>>,
    startup: bool,
) -> Result<UpdateCheckResult, String> {
    let timeout_ms = if startup { 3500 } else { 8000 };
    let res = updater::check_for_updates(timeout_ms).await;
    match &res {
        Ok(info) => {
            coord.log_event(
                "UPDATER",
                &format!(
                    "Checked updates: current=v{}, latest=v{}, available={}, mode={}",
                    info.current_version, info.latest_version, info.update_available, info.update_mode
                ),
            );
        }
        Err(e) => {
            coord.log_event("UPDATER", &format!("Update check skipped/failed: {e}"));
        }
    }
    res
}

#[tauri::command]
pub async fn install_available_update(
    app: AppHandle,
    coord: State<'_, Arc<AppCoordinator>>,
    info: UpdateCheckResult,
) -> Result<(), String> {
    use tauri::Emitter;
    coord.log_event(
        "UPDATER",
        &format!("Applying update v{} (mode={})", info.latest_version, info.update_mode),
    );
    let app_clone = app.clone();
    updater::download_and_apply_update(&info, move |ev| {
        let _ = app_clone.emit("updater-progress", &ev);
    })
    .await?;

    // Cleanly stop receiver & exit so the newly spawned process / silent installer takes over
    coord.shutdown_and_exit();
    Ok(())
}
