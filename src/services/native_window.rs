use std::sync::{Arc, Mutex};

use crate::models::{MonitorOption, WindowBounds};

#[derive(Debug, Clone, Copy, Default)]
pub struct WinRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl WinRect {
    pub fn width(self) -> i32 {
        (self.right - self.left).max(0)
    }

    pub fn height(self) -> i32 {
        (self.bottom - self.top).max(0)
    }
}

#[cfg(windows)]
use windows::{
    core::w,
    Win32::Foundation::{BOOL, HWND, LPARAM, POINT, RECT},
    Win32::Graphics::Gdi::{
        ClientToScreen, EnumDisplayMonitors, GetMonitorInfoW, MonitorFromWindow,
        HDC, HMONITOR, MONITORINFO, MONITORINFOEXW, MONITOR_DEFAULTTONEAREST,
    },
    Win32::UI::HiDpi::GetDpiForWindow,
    Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, EnumWindows, GetClassNameW, GetClientRect,
        GetParent, GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId, IsWindow,
        IsWindowVisible, SetParent, SetWindowLongPtrW, SetWindowPos, ShowWindowAsync, GWL_EXSTYLE,
        GWL_STYLE, HWND_TOP, SWP_ASYNCWINDOWPOS, SWP_FRAMECHANGED, SWP_NOACTIVATE,
        SWP_NOZORDER, SWP_SHOWWINDOW, SW_HIDE, SW_SHOW, WS_BORDER, WS_CAPTION, WS_CHILD,
        WS_CLIPCHILDREN, WS_DLGFRAME, WS_EX_CLIENTEDGE, WS_EX_DLGMODALFRAME, WS_EX_STATICEDGE,
        WS_EX_WINDOWEDGE, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU, WS_THICKFRAME,
        WS_VISIBLE,
    },
};

/// Finds a visible top-level GStreamer / Direct3D11 video window owned by `process_id`.
#[cfg(windows)]
pub fn find_video_window_for_process(process_id: u32) -> isize {
    struct SearchCtx {
        target_pid: u32,
        found: isize,
    }

    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam.0 as *mut SearchCtx);
        let mut pid: u32 = 0;
        let _ = GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid != ctx.target_pid {
            return BOOL(1);
        }
        if !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }

        let mut class_buf = [0u16; 128];
        let len = GetClassNameW(hwnd, &mut class_buf);
        let cls = String::from_utf16_lossy(&class_buf[..len as usize]);
        if cls.eq_ignore_ascii_case("ConsoleWindowClass")
            || cls.eq_ignore_ascii_case("IME")
            || cls.eq_ignore_ascii_case("MSCTFIME UI")
        {
            return BOOL(1);
        }

        let mut rect = RECT::default();
        if GetWindowRect(hwnd, &mut rect).is_ok() {
            let w = rect.right - rect.left;
            let h = rect.bottom - rect.top;
            if w > 80 && h > 80 {
                ctx.found = hwnd.0 as isize;
                return BOOL(0);
            }
        }
        BOOL(1)
    }

    let mut ctx = SearchCtx {
        target_pid: process_id,
        found: 0,
    };
    unsafe {
        let _ = EnumWindows(Some(enum_proc), LPARAM(&mut ctx as *mut _ as isize));
    }
    ctx.found
}

#[cfg(not(windows))]
pub fn find_video_window_for_process(_process_id: u32) -> isize {
    0
}

#[cfg(windows)]
pub fn is_valid_window(hwnd_raw: isize) -> bool {
    if hwnd_raw == 0 {
        return false;
    }
    unsafe { IsWindow(HWND(hwnd_raw as *mut _)).as_bool() }
}

#[cfg(not(windows))]
pub fn is_valid_window(_hwnd_raw: isize) -> bool {
    false
}

#[cfg(windows)]
pub fn get_window_dpi_scale(hwnd_raw: isize) -> f64 {
    if hwnd_raw == 0 {
        return 1.0;
    }
    unsafe {
        let dpi = GetDpiForWindow(HWND(hwnd_raw as *mut _));
        if dpi == 0 {
            1.0
        } else {
            (dpi as f64) / 96.0
        }
    }
}

#[cfg(not(windows))]
pub fn get_window_dpi_scale(_hwnd_raw: isize) -> f64 {
    1.0
}

#[cfg(windows)]
pub fn get_monitor_bounds_for_window(hwnd_raw: isize) -> WinRect {
    unsafe {
        let monitor = MonitorFromWindow(HWND(hwnd_raw as *mut _), MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(monitor, &mut info).as_bool() {
            return WinRect {
                left: info.rcMonitor.left,
                top: info.rcMonitor.top,
                right: info.rcMonitor.right,
                bottom: info.rcMonitor.bottom,
            };
        }
    }
    WinRect {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    }
}

/// Compact top toolbar height in Stream Mode (logical px): 6px top margin + 32px pill + 4px gap.
pub const STREAM_TOPBAR_LOGICAL_PX: i32 = 42;

/// Logical pixel inset reserved on left, right, and bottom edges of the Stream Mode
/// Direct3D11 video container in Windowed mode so the parent frameless window always
/// receives mouse hover & drag events across all 8 resize directions (0 in Full Screen).
pub const STREAM_WINDOWED_RESIZE_INSET_LOGICAL_PX: i32 = 6;

/// Physical client-area rectangle for the embedded Direct3D11 video container.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CanvasClientRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Pure calculation of the Direct3D11 video container rect inside the parent window's client area.
/// - In Windowed mode: starts below `top_bar_logical_px` and leaves a `6px` logical resize inset
///   along the left, right, and bottom edges so all 8 frameless resize edges/corners work freely.
/// - In Full Screen mode: fills 100% of the client area with `0px` inset.
pub fn compute_canvas_client_rect_from_dims(
    client_w: i32,
    client_h: i32,
    scale: f64,
    top_bar_logical_px: i32,
    is_fullscreen: bool,
) -> CanvasClientRect {
    let safe_scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    if is_fullscreen {
        return CanvasClientRect {
            x: 0,
            y: 0,
            width: client_w.max(1),
            height: client_h.max(1),
        };
    }

    let top_px = ((top_bar_logical_px.max(0) as f64) * safe_scale).round() as i32;
    let inset_px = ((STREAM_WINDOWED_RESIZE_INSET_LOGICAL_PX as f64) * safe_scale)
        .round()
        .max(1.0) as i32;
    let max_inset_x = ((client_w - 1) / 2).max(0);
    let inset_x = inset_px.min(max_inset_x);
    let avail_h = (client_h - top_px).max(1);
    let inset_bottom = inset_px.min((avail_h - 1).max(0));

    CanvasClientRect {
        x: inset_x,
        y: top_px,
        width: (client_w - inset_x * 2).max(1),
        height: (avail_h - inset_bottom).max(1),
    }
}

/// Computes the physical screen rect of the video canvas region inside the Display window
/// (used for GDI BitBlt screenshot fallback).
#[cfg(windows)]
pub fn get_video_canvas_screen_rect(
    parent_hwnd_raw: isize,
    top_bar_logical_px: i32,
    is_fullscreen: bool,
) -> Option<(i32, i32, i32, i32)> {
    if parent_hwnd_raw == 0 {
        return None;
    }
    let parent = HWND(parent_hwnd_raw as *mut _);
    unsafe {
        let mut rc = RECT::default();
        if GetClientRect(parent, &mut rc).is_err() {
            return None;
        }
        let scale = get_window_dpi_scale(parent_hwnd_raw);
        let canvas = compute_canvas_client_rect_from_dims(
            rc.right - rc.left,
            rc.bottom - rc.top,
            scale,
            top_bar_logical_px,
            is_fullscreen,
        );

        let mut pt = POINT {
            x: canvas.x,
            y: canvas.y,
        };
        if !ClientToScreen(parent, &mut pt).as_bool() {
            return None;
        }
        Some((pt.x, pt.y, canvas.width, canvas.height))
    }
}

#[cfg(not(windows))]
pub fn get_video_canvas_screen_rect(
    _parent_hwnd_raw: isize,
    _top_bar_logical_px: i32,
    _is_fullscreen: bool,
) -> Option<(i32, i32, i32, i32)> {
    None
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoLayerMode {
    /// Visible above WebView2 (`HWND_TOP`) for native 60 FPS GPU Direct3D11 rendering.
    Top,
    /// Hidden (`SW_HIDE`) when Paused or when the Gear Settings overlay is open.
    Hidden,
}

#[derive(Default)]
struct VideoHostInner {
    parent_hwnd: isize,
    container_hwnd: isize,
    embedded_video_hwnd: isize,
    ever_attached_this_session: bool,
    visible: bool,
    top_bar_logical_px: i32,
    is_fullscreen: bool,
    /// Cached last layout `(canvas_rect, mode, video_hwnd)` so periodic watcher ticks
    /// do NOT spam `SetWindowPos` / `ShowWindowAsync` on Direct3D11 every 240ms (prevents DXGI stutter!).
    last_applied: Option<(CanvasClientRect, VideoLayerMode, isize)>,
}

/// Manages embedding `uxplay.exe`'s Direct3D11 video HWND cleanly inside a child Win32 container
/// below the Display window's WebView2 control bar without fighting WebView2 Z-order.
#[derive(Clone, Default)]
pub struct VideoHostController {
    inner: Arc<Mutex<VideoHostInner>>,
}

impl VideoHostController {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(VideoHostInner {
                top_bar_logical_px: STREAM_TOPBAR_LOGICAL_PX,
                ..Default::default()
            })),
        }
    }

    pub fn has_embedded_video(&self) -> bool {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.embedded_video_hwnd != 0 && is_valid_window(guard.embedded_video_hwnd)
    }

    /// Posts `WM_CLOSE` asynchronously to the embedded GStreamer Direct3D11 video window so
    /// UxPlay catches the window-close bus event and gracefully sends an AirPlay RTSP/socket
    /// teardown to the connected iPhone/iPad before process termination.
    #[cfg(windows)]
    pub fn request_close_video_window(&self) -> bool {
        use windows::Win32::Foundation::WPARAM;
        use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};

        let video_hwnd = {
            let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            guard.embedded_video_hwnd
        };
        if video_hwnd != 0 && is_valid_window(video_hwnd) {
            unsafe {
                return PostMessageW(HWND(video_hwnd as *mut _), WM_CLOSE, WPARAM(0), LPARAM(0)).is_ok();
            }
        }
        false
    }

    #[cfg(not(windows))]
    pub fn request_close_video_window(&self) -> bool {
        false
    }

    pub fn has_had_video_and_lost_it(&self) -> bool {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.ever_attached_this_session
            && (guard.embedded_video_hwnd == 0 || !is_valid_window(guard.embedded_video_hwnd))
    }

    pub fn reset_session(&self) {
        self.detach();
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.ever_attached_this_session = false;
    }

    /// Attaches `video_hwnd_raw` into a child container inside `parent_hwnd_raw`.
    /// MUST be called on the Windows Main UI Thread (via `app.run_on_main_thread`) so `CreateWindowExW`
    /// succeeds reliably for `WS_CHILD` windows owned by the Tauri window.
    /// Returns `true` only when embedding actually succeeded.
    #[cfg(windows)]
    pub fn attach(
        &self,
        parent_hwnd_raw: isize,
        video_hwnd_raw: isize,
        top_bar_logical_px: i32,
        is_fullscreen: bool,
        show_immediately: bool,
    ) -> bool {
        if parent_hwnd_raw == 0 || video_hwnd_raw == 0 || !is_valid_window(video_hwnd_raw) {
            return false;
        }

        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if guard.parent_hwnd != parent_hwnd_raw
            && guard.container_hwnd != 0
            && is_valid_window(guard.container_hwnd)
        {
            unsafe {
                let _ = DestroyWindow(HWND(guard.container_hwnd as *mut _));
            }
            guard.container_hwnd = 0;
        }
        guard.parent_hwnd = parent_hwnd_raw;
        guard.top_bar_logical_px = top_bar_logical_px;
        guard.is_fullscreen = is_fullscreen;

        let parent = HWND(parent_hwnd_raw as *mut _);
        let canvas =
            compute_canvas_client_rect(parent_hwnd_raw, top_bar_logical_px, is_fullscreen);

        // Create child container HWND on the Main UI Thread if not yet created
        if guard.container_hwnd == 0 || !is_valid_window(guard.container_hwnd) {
            unsafe {
                if let Ok(container) = CreateWindowExW(
                    Default::default(),
                    w!("static"),
                    w!(""),
                    WS_CHILD | WS_CLIPCHILDREN,
                    canvas.x,
                    canvas.y,
                    canvas.width,
                    canvas.height,
                    parent,
                    None,
                    None,
                    None,
                ) {
                    guard.container_hwnd = container.0 as isize;
                }
            }
        }

        if guard.container_hwnd == 0 {
            return false;
        }

        let container = HWND(guard.container_hwnd as *mut _);
        let child = HWND(video_hwnd_raw as *mut _);

        unsafe {
            // Strip window chrome from GStreamer Direct3D11 window
            let mut style = GetWindowLongPtrW(child, GWL_STYLE) as u32;
            style &= !(WS_POPUP.0
                | WS_CAPTION.0
                | WS_THICKFRAME.0
                | WS_MINIMIZEBOX.0
                | WS_MAXIMIZEBOX.0
                | WS_SYSMENU.0
                | WS_BORDER.0
                | WS_DLGFRAME.0);
            style |= WS_CHILD.0 | WS_VISIBLE.0;
            let _ = SetWindowLongPtrW(child, GWL_STYLE, style as isize);

            let mut ex_style = GetWindowLongPtrW(child, GWL_EXSTYLE) as u32;
            ex_style &= !(WS_EX_DLGMODALFRAME.0
                | WS_EX_WINDOWEDGE.0
                | WS_EX_CLIENTEDGE.0
                | WS_EX_STATICEDGE.0);
            let _ = SetWindowLongPtrW(child, GWL_EXSTYLE, ex_style as isize);

            let _ = SetParent(child, container);
            let _ = ShowWindowAsync(child, SW_SHOW);
            let _ = SetWindowPos(
                child,
                HWND(std::ptr::null_mut()),
                0,
                0,
                canvas.width,
                canvas.height,
                SWP_NOZORDER
                    | SWP_NOACTIVATE
                    | SWP_FRAMECHANGED
                    | SWP_SHOWWINDOW
                    | SWP_ASYNCWINDOWPOS,
            );

            // Position container below the 44px Liquid Glass control bar with 6px resize border inset in Windowed mode
            let _ = SetWindowPos(
                container,
                HWND_TOP,
                canvas.x,
                canvas.y,
                canvas.width,
                canvas.height,
                SWP_NOACTIVATE,
            );
            let _ = ShowWindowAsync(container, if show_immediately { SW_SHOW } else { SW_HIDE });
        }

        guard.embedded_video_hwnd = video_hwnd_raw;
        guard.ever_attached_this_session = true;
        guard.visible = show_immediately;
        guard.last_applied = Some((
            canvas,
            if show_immediately {
                VideoLayerMode::Top
            } else {
                VideoLayerMode::Hidden
            },
            video_hwnd_raw,
        ));
        true
    }

    #[cfg(not(windows))]
    pub fn attach(
        &self,
        _parent_hwnd_raw: isize,
        _video_hwnd_raw: isize,
        _top_bar_logical_px: i32,
        _is_fullscreen: bool,
        _show_immediately: bool,
    ) -> bool {
        false
    }

    #[cfg(windows)]
    pub fn update_layout(&self, parent_hwnd_raw: isize, is_fullscreen: bool, mode: VideoLayerMode) {
        let (parent_raw, container_raw, video_raw, top_bar_logical, prev_applied) = {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            if parent_hwnd_raw != 0 {
                guard.parent_hwnd = parent_hwnd_raw;
            }
            guard.is_fullscreen = is_fullscreen;
            guard.visible = mode != VideoLayerMode::Hidden;
            (
                guard.parent_hwnd,
                guard.container_hwnd,
                guard.embedded_video_hwnd,
                guard.top_bar_logical_px,
                guard.last_applied,
            )
        };

        if container_raw == 0 || !is_valid_window(container_raw) || parent_raw == 0 {
            return;
        }

        let canvas = compute_canvas_client_rect(parent_raw, top_bar_logical, is_fullscreen);

        // Skip redundant Win32 resize/show calls when layout & visibility haven't changed
        // so D3D11 swapchain presents smoothly at full 60 FPS with zero periodic stutter.
        let next_key = (canvas, mode, video_raw);
        if prev_applied == Some(next_key) {
            return;
        }

        {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            guard.last_applied = Some(next_key);
        }

        unsafe {
            let container = HWND(container_raw as *mut _);
            match mode {
                VideoLayerMode::Hidden => {
                    let _ = ShowWindowAsync(container, SW_HIDE);
                }
                VideoLayerMode::Top => {
                    let _ = ShowWindowAsync(container, SW_SHOW);
                    let _ = SetWindowPos(
                        container,
                        HWND_TOP,
                        canvas.x,
                        canvas.y,
                        canvas.width,
                        canvas.height,
                        SWP_NOACTIVATE,
                    );
                }
            }
            if video_raw != 0 && is_valid_window(video_raw) {
                let _ = SetWindowPos(
                    HWND(video_raw as *mut _),
                    HWND(std::ptr::null_mut()),
                    0,
                    0,
                    canvas.width,
                    canvas.height,
                    SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
                );
            }
        }
    }

    #[cfg(not(windows))]
    pub fn update_layout(&self, _parent_hwnd_raw: isize, _is_fullscreen: bool, _mode: VideoLayerMode) {}

    #[cfg(windows)]
    pub fn detach(&self) {
        let (old_video, container) = {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            guard.visible = false;
            guard.last_applied = None;
            let v = guard.embedded_video_hwnd;
            guard.embedded_video_hwnd = 0;
            (v, guard.container_hwnd)
        };

        if container != 0 && is_valid_window(container) {
            unsafe {
                let _ = ShowWindowAsync(HWND(container as *mut _), SW_HIDE);
            }
        }

        if old_video != 0 && is_valid_window(old_video) {
            unsafe {
                let _ = ShowWindowAsync(HWND(old_video as *mut _), SW_HIDE);
            }
            // Detach off the UI thread to prevent cross-process SetParent deadlocks
            std::thread::spawn(move || unsafe {
                let child = HWND(old_video as *mut _);
                if !IsWindow(child).as_bool() {
                    return;
                }
                if container == 0
                    || GetParent(child).map(|h| h.0 as isize).unwrap_or(0) == container
                {
                    let _ = SetParent(child, HWND(std::ptr::null_mut()));
                }
            });
        }
    }

    #[cfg(not(windows))]
    pub fn detach(&self) {}

    #[cfg(windows)]
    pub fn destroy_container(&self) {
        self.detach();
        let container = {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            let c = guard.container_hwnd;
            guard.container_hwnd = 0;
            c
        };
        if container != 0 && is_valid_window(container) {
            unsafe {
                let _ = DestroyWindow(HWND(container as *mut _));
            }
        }
    }

    #[cfg(not(windows))]
    pub fn destroy_container(&self) {}
}

#[cfg(windows)]
fn compute_canvas_client_rect(
    parent_hwnd_raw: isize,
    top_bar_logical_px: i32,
    is_fullscreen: bool,
) -> CanvasClientRect {
    let parent = HWND(parent_hwnd_raw as *mut _);
    let mut rc = RECT::default();
    unsafe {
        let _ = GetClientRect(parent, &mut rc);
    }
    let scale = get_window_dpi_scale(parent_hwnd_raw);
    compute_canvas_client_rect_from_dims(
        rc.right - rc.left,
        rc.bottom - rc.top,
        scale,
        top_bar_logical_px,
        is_fullscreen,
    )
}


/// Enumerates all active Windows display monitors with physical bounds, work area, and primary flag.
#[cfg(windows)]
pub fn enumerate_monitors() -> Vec<MonitorOption> {
    const MONITORINFOF_PRIMARY: u32 = 1;

    unsafe extern "system" fn enum_proc(
        hmon: HMONITOR,
        _hdc: HDC,
        _rect: *mut RECT,
        lparam: LPARAM,
    ) -> BOOL {
        let list = &mut *(lparam.0 as *mut Vec<MonitorOption>);
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(hmon, &mut info.monitorInfo as *mut MONITORINFO).as_bool() {
            let end = info
                .szDevice
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(info.szDevice.len());
            let device_id = String::from_utf16_lossy(&info.szDevice[..end]);
            let rc = info.monitorInfo.rcMonitor;
            let work = info.monitorInfo.rcWork;
            let is_primary = (info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY) != 0;
            let w = (rc.right - rc.left).max(1);
            let h = (rc.bottom - rc.top).max(1);
            let idx = list.len() + 1;
            list.push(MonitorOption {
                id: device_id,
                name: format!("Display {idx} ({w}×{h})"),
                width: w,
                height: h,
                x: rc.left,
                y: rc.top,
                work_x: work.left,
                work_y: work.top,
                work_width: (work.right - work.left).max(1),
                work_height: (work.bottom - work.top).max(1),
                is_primary,
            });
        }
        BOOL(1)
    }

    let mut monitors: Vec<MonitorOption> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            HDC::default(),
            None,
            Some(enum_proc),
            LPARAM(&mut monitors as *mut _ as isize),
        );
    }

    // Sort primary monitor first, then left-to-right
    monitors.sort_by_key(|m| (!m.is_primary, m.x, m.y));
    for (idx, m) in monitors.iter_mut().enumerate() {
        m.name = format!("Display {} ({}×{})", idx + 1, m.width, m.height);
    }
    monitors
}

#[cfg(not(windows))]
pub fn enumerate_monitors() -> Vec<MonitorOption> {
    Vec::new()
}

/// Selects the preferred monitor: exact `target_monitor_id` match if connected,
/// otherwise the primary monitor, otherwise the first available monitor.
pub fn resolve_preferred_monitor<'a>(
    monitors: &'a [MonitorOption],
    target_monitor_id: &str,
) -> Option<&'a MonitorOption> {
    let trimmed = target_monitor_id.trim();
    if !trimmed.is_empty() {
        if let Some(m) = monitors.iter().find(|m| m.id.eq_ignore_ascii_case(trimmed)) {
            return Some(m);
        }
    }
    monitors
        .iter()
        .find(|m| m.is_primary)
        .or_else(|| monitors.first())
}

fn rect_intersects_monitor_work_area(bounds: &WindowBounds, mon: &MonitorOption) -> bool {
    let left = bounds.x;
    let top = bounds.y;
    let right = bounds.x.saturating_add(bounds.width as i32);
    let bottom = bounds.y.saturating_add(bounds.height as i32);

    let mon_right = mon.work_x.saturating_add(mon.work_width);
    let mon_bottom = mon.work_y.saturating_add(mon.work_height);

    let overlap_w = right.min(mon_right) - left.max(mon.work_x);
    let overlap_h = bottom.min(mon_bottom) - top.max(mon.work_y);

    // Require at least 100×60 px visible inside the monitor's work area so the titlebar is reachable
    overlap_w >= 100 && overlap_h >= 60
}

fn center_on_monitor(mon: &MonitorOption, width: u32, height: u32) -> WindowBounds {
    let clamped_w = (width as i32).min(mon.work_width).max(320) as u32;
    let clamped_h = (height as i32).min(mon.work_height).max(240) as u32;
    let x = mon.work_x + ((mon.work_width - clamped_w as i32) / 2).max(0);
    let y = mon.work_y + ((mon.work_height - clamped_h as i32) / 2).max(0);
    WindowBounds {
        x,
        y,
        width: clamped_w,
        height: clamped_h,
    }
}

/// Validates saved window bounds against currently connected monitors.
/// If the saved bounds are missing or would appear off-screen (e.g. a secondary monitor was unplugged),
/// automatically recovers by centering `(default_w, default_h)` on the target or primary monitor.
pub fn validate_or_center_bounds(
    saved: Option<&WindowBounds>,
    monitors: &[MonitorOption],
    target_monitor_id: &str,
    default_w: u32,
    default_h: u32,
) -> Option<WindowBounds> {
    let preferred = resolve_preferred_monitor(monitors, target_monitor_id)?;

    if let Some(b) = saved {
        if b.width >= 320 && b.height >= 240 {
            let explicit_target = !target_monitor_id.trim().is_empty();
            let valid_on_screen = if explicit_target {
                rect_intersects_monitor_work_area(b, preferred)
            } else {
                monitors
                    .iter()
                    .any(|m| rect_intersects_monitor_work_area(b, m))
            };

            if valid_on_screen {
                // Clamp dimensions if larger than monitor work area
                let host = monitors
                    .iter()
                    .find(|m| rect_intersects_monitor_work_area(b, m))
                    .unwrap_or(preferred);
                let w = (b.width as i32).min(host.work_width).max(320) as u32;
                let h = (b.height as i32).min(host.work_height).max(240) as u32;
                return Some(WindowBounds {
                    x: b.x,
                    y: b.y,
                    width: w,
                    height: h,
                });
            }
        }
    }

    Some(center_on_monitor(preferred, default_w, default_h))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_monitors() -> Vec<MonitorOption> {
        vec![
            MonitorOption {
                id: r"\\.\DISPLAY1".to_string(),
                name: "Display 1 (1920×1080)".to_string(),
                width: 1920,
                height: 1080,
                x: 0,
                y: 0,
                work_x: 0,
                work_y: 0,
                work_width: 1920,
                work_height: 1040,
                is_primary: true,
            },
            MonitorOption {
                id: r"\\.\DISPLAY2".to_string(),
                name: "Display 2 (2560×1440)".to_string(),
                width: 2560,
                height: 1440,
                x: 1920,
                y: 0,
                work_x: 1920,
                work_y: 0,
                work_width: 2560,
                work_height: 1400,
                is_primary: false,
            },
        ]
    }

    #[test]
    fn preserves_valid_bounds_on_secondary_monitor() {
        let monitors = sample_monitors();
        let saved = WindowBounds {
            x: 2100,
            y: 120,
            width: 1120,
            height: 680,
        };
        let resolved = validate_or_center_bounds(Some(&saved), &monitors, "", 1120, 680).unwrap();
        assert_eq!(resolved, saved);
    }

    #[test]
    fn recovers_offscreen_window_when_monitor_unplugged() {
        let single_primary = vec![sample_monitors().remove(0)];
        let unplugged_saved = WindowBounds {
            x: 2200,
            y: 120,
            width: 1120,
            height: 680,
        };
        let resolved =
            validate_or_center_bounds(Some(&unplugged_saved), &single_primary, "", 1120, 680)
                .unwrap();
        assert_eq!(resolved.width, 1120);
        assert_eq!(resolved.height, 680);
        assert_eq!(resolved.x, (1920 - 1120) / 2);
        assert_eq!(resolved.y, (1040 - 680) / 2);
    }

    #[test]
    fn moves_to_explicit_target_monitor_when_saved_bounds_are_on_other_screen() {
        let monitors = sample_monitors();
        let saved_on_primary = WindowBounds {
            x: 200,
            y: 100,
            width: 1120,
            height: 680,
        };
        let resolved = validate_or_center_bounds(
            Some(&saved_on_primary),
            &monitors,
            r"\\.\DISPLAY2",
            1120,
            680,
        )
        .unwrap();
        assert_eq!(resolved.x, 1920 + (2560 - 1120) / 2);
        assert_eq!(resolved.y, (1400 - 680) / 2);
    }

    #[test]
    fn canvas_client_rect_reserves_resize_border_in_windowed_mode_and_zero_in_fullscreen() {
        // 100% DPI windowed (1120x680, 44px topbar) -> 6px left/right/bottom inset
        let win_100 = compute_canvas_client_rect_from_dims(1120, 680, 1.0, 44, false);
        assert_eq!(win_100.x, 6);
        assert_eq!(win_100.y, 44);
        assert_eq!(win_100.width, 1120 - 12);
        assert_eq!(win_100.height, 680 - 44 - 6);

        // 150% DPI windowed -> 9px physical inset, 66px topbar
        let win_150 = compute_canvas_client_rect_from_dims(1680, 1020, 1.5, 44, false);
        assert_eq!(win_150.x, 9);
        assert_eq!(win_150.y, 66);
        assert_eq!(win_150.width, 1680 - 18);
        assert_eq!(win_150.height, 1020 - 66 - 9);

        // Fullscreen -> 0px inset, 100% edge-to-edge
        let fs = compute_canvas_client_rect_from_dims(1920, 1080, 1.5, 44, true);
        assert_eq!(
            fs,
            CanvasClientRect {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
            }
        );
    }
}
