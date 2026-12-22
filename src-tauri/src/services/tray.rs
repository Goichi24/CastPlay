use std::sync::atomic::{AtomicI64, Ordering};

use chrono::Utc;
use tauri::{
    image::Image,
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager, PhysicalPosition, WebviewWindow,
};

use crate::coordinator::AppCoordinator;
use crate::services::native_window;

static LAST_FLYOUT_BLUR_MS: AtomicI64 = AtomicI64::new(0);

pub fn mark_flyout_blurred() {
    LAST_FLYOUT_BLUR_MS.store(Utc::now().timestamp_millis(), Ordering::SeqCst);
}

pub fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let icon = Image::from_bytes(include_bytes!("../../icons/32x32.png"))
        .or_else(|_| Image::from_bytes(include_bytes!("../../icons/icon.png")))?;

    let _tray = TrayIconBuilder::with_id("castplay-tray")
        .icon(icon)
        .tooltip("CastPlay — ยังไม่เปิดรับสัญญาณ")
        .on_tray_icon_event(|tray, event| {
            let app = tray.app_handle();
            match event {
                TrayIconEvent::Click {
                    button: MouseButton::Left | MouseButton::Right,
                    button_state: MouseButtonState::Up,
                    ..
                } => {
                    toggle_tray_flyout(app);
                }
                TrayIconEvent::DoubleClick {
                    button: MouseButton::Left,
                    ..
                } => {
                    hide_tray_flyout(app);
                    restore_main_window(app);
                }
                _ => {}
            }
        })
        .build(app)?;

    Ok(())
}

pub fn update_tray_tooltip(app: &AppHandle, tooltip: &str) {
    if let Some(tray) = app.tray_by_id("castplay-tray") {
        let _ = tray.set_tooltip(Some(tooltip));
    }
}

pub fn hide_tray_flyout(app: &AppHandle) {
    if let Some(flyout) = app.get_webview_window("tray-flyout") {
        let _ = flyout.hide();
    }
}

pub fn toggle_tray_flyout(app: &AppHandle) {
    let Some(flyout) = app.get_webview_window("tray-flyout") else {
        return;
    };

    if flyout.is_visible().unwrap_or(false) {
        let _ = flyout.hide();
        return;
    }

    // Prevent immediate reopen when the user clicked the tray icon to dismiss it
    let now = Utc::now().timestamp_millis();
    let last_blur = LAST_FLYOUT_BLUR_MS.load(Ordering::SeqCst);
    if now - last_blur < 250 {
        return;
    }

    let (is_dark, glass_opacity) = app
        .try_state::<std::sync::Arc<AppCoordinator>>()
        .map(|c| (c.is_effective_dark_mode(), c.glass_opacity()))
        .unwrap_or((true, 33));

    let _ = flyout.set_background_color(Some(tauri::window::Color(0, 0, 0, 0)));
    apply_backdrop_to_window(&flyout, is_dark, glass_opacity);

    position_flyout_near_cursor(&flyout);
    let _ = flyout.show();
    apply_backdrop_to_window(&flyout, is_dark, glass_opacity);
    position_flyout_near_cursor(&flyout);
    let _ = flyout.set_focus();
}

pub fn restore_main_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.set_skip_taskbar(false);
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_always_on_top(true);
        let _ = win.set_always_on_top(false);
        let _ = win.set_focus();
    }
}

pub fn apply_backdrop_to_window(win: &WebviewWindow, is_dark: bool, glass_opacity: u8) {
    #[cfg(windows)]
    if let Ok(hwnd) = win.hwnd() {
        native_window::apply_liquid_glass_backdrop(hwnd.0 as isize, is_dark, glass_opacity);
    }
}

fn position_flyout_near_cursor(flyout: &WebviewWindow) {
    let (cursor_x, cursor_y, work, monitor) = native_window::get_monitor_work_area_at_cursor();

    #[cfg(windows)]
    let scale = flyout
        .hwnd()
        .map(|h| native_window::get_window_dpi_scale(h.0 as isize))
        .unwrap_or(1.0);
    #[cfg(not(windows))]
    let scale = 1.0;

    let size = flyout
        .outer_size()
        .ok()
        .map(|s| (s.width as i32, s.height as i32))
        .unwrap_or(((256.0 * scale) as i32, (238.0 * scale) as i32));
    let w = size.0.max((240.0 * scale) as i32);
    let h = size.1.max((220.0 * scale) as i32);
    let margin = (12.0 * scale).round() as i32;

    let taskbar_top = work.top > monitor.top;
    let taskbar_left = work.left > monitor.left;
    let taskbar_right = work.right < monitor.right;

    let (target_x, target_y) = if taskbar_left {
        let x = work.left + margin;
        let max_y = (work.bottom - h - margin).max(work.top + margin);
        let y = (cursor_y - h / 2).clamp(work.top + margin, max_y);
        (x, y)
    } else if taskbar_right {
        let x = work.right - w - margin;
        let max_y = (work.bottom - h - margin).max(work.top + margin);
        let y = (cursor_y - h / 2).clamp(work.top + margin, max_y);
        (x, y)
    } else if taskbar_top {
        let max_x = (work.right - w - margin).max(work.left + margin);
        let x = (cursor_x - w / 2).clamp(work.left + margin, max_x);
        let y = work.top + margin;
        (x, y)
    } else {
        // Standard bottom taskbar
        let max_x = (work.right - w - margin).max(work.left + margin);
        let x = (cursor_x - w / 2).clamp(work.left + margin, max_x);
        let y = work.bottom - h - margin;
        (x, y)
    };

    let _ = flyout.set_position(PhysicalPosition::new(target_x, target_y));
}
