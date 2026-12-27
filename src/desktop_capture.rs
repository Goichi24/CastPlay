//! Real behind-window Windows Desktop Capture Engine for CastPlay Native Rust.
//!
//! Uses **DXGI Desktop Duplication (`IDXGIOutputDuplication`)** on Windows 10/11 with
//! `SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE)` so CastPlay sees and refracts
//! the REAL live Windows desktop, wallpaper, icons, and windows behind it without any
//! hall-of-mirrors feedback loop and without the yellow Windows.Graphics.Capture border.
//!
//! Key performance & stability design:
//! - Captures the active monitor's desktop surface into a cached RGBA texture ONCE whenever
//!   DWM actually updates the desktop (or when CastPlay moves onto a different monitor).
//! - During window drags & resizes over a static desktop, ZERO DXGI staging readbacks, ZERO
//!   CPU pixel conversions, and ZERO GPU texture uploads occur — `main.rs` simply shifts
//!   screen-space UVs on the already-resident GPU monitor texture at locked 60/120/144/240Hz!
//! - Reuses `Vec<u8>` RGBA pixel buffers via a lock-protected recycle slot (up to 24 MB) to
//!   avoid heap churn across live desktop updates.
//! - Immediately releases `IDXGIOutputDuplication` and blocks on a `Condvar` (0% idle CPU/GPU,
//!   0 wakeups/sec) whenever capture is disabled or the window is hidden to the System Tray.
//! - Automatically recovers from `DXGI_ERROR_ACCESS_LOST` (UAC, sleep/wake, display mode or
//!   resolution change), switches monitors seamlessly on multi-monitor setups, and falls back
//!   to GDI `BitBlt` if DXGI Output Duplication is unavailable.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use rust_glass::Waker;

/// Extra physical pixels sampled around all 4 edges of the client area so
/// glass cards near the window border refract real desktop pixels outside the frame.
pub const CAPTURE_PAD_PX: i32 = 48;

/// A captured RGBA8 desktop surface covering `[origin_x .. origin_x + span_w]` by
/// `[origin_y .. origin_y + span_h]` in physical Windows screen coordinates.
/// `(width, height)` are the uploaded GPU texture dimensions (1:1 up to 2560×1440,
/// or 2× downsampled on 4K+ monitors to keep readback & VRAM super light).
pub struct CapturedBackdrop {
    pub origin_x: i32,
    pub origin_y: i32,
    pub span_w: u32,
    pub span_h: u32,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct PhysRect {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

struct SharedState {
    latest: Mutex<Option<CapturedBackdrop>>,
    recycle_buf: Mutex<Option<Vec<u8>>>,
    enabled: AtomicBool,
    window_visible: AtomicBool,
    stop: AtomicBool,
    moved_seq: AtomicU64,
    wake_lock: Mutex<()>,
    wake_cv: Condvar,
}

impl SharedState {
    fn wake_worker(&self) {
        let _g = self.wake_lock.lock().unwrap_or_else(|e| e.into_inner());
        self.wake_cv.notify_all();
    }

    fn take_reusable_buffer(&self, needed_len: usize) -> Vec<u8> {
        let mut buf = self
            .recycle_buf
            .lock()
            .ok()
            .and_then(|mut g| g.take())
            .unwrap_or_default();
        if buf.len() != needed_len {
            buf.resize(needed_len, 0);
        }
        buf
    }

    fn return_reusable_buffer(&self, buf: Vec<u8>) {
        // Keep up to 24 MB (~2560x1440 RGBA = 14.7 MB) for zero-allocation full-monitor reuse.
        if buf.capacity() == 0 || buf.capacity() > 24 * 1024 * 1024 {
            return;
        }
        if let Ok(mut g) = self.recycle_buf.lock() {
            *g = Some(buf);
        }
    }

    fn publish_frame(&self, frame: CapturedBackdrop) {
        let old = self
            .latest
            .lock()
            .ok()
            .and_then(|mut slot| slot.replace(frame));
        if let Some(unconsumed) = old {
            self.return_reusable_buffer(unconsumed.rgba);
        }
    }
}

pub struct DesktopCapture {
    hwnd_raw: isize,
    shared: Arc<SharedState>,
    worker: Option<JoinHandle<()>>,
}

impl DesktopCapture {
    /// Starts the background behind-window capture engine for `hwnd_raw`.
    /// When `window_visible` is `false` (e.g. `--minimized`), the worker starts parked with
    /// zero DXGI resources allocated and zero idle wakeups until the window is shown.
    pub fn start(hwnd_raw: isize, waker: Waker, enabled: bool, window_visible: bool) -> Self {
        apply_window_chrome(hwnd_raw);
        set_exclude_from_capture(hwnd_raw, enabled && window_visible);

        let shared = Arc::new(SharedState {
            latest: Mutex::new(None),
            recycle_buf: Mutex::new(None),
            enabled: AtomicBool::new(enabled),
            window_visible: AtomicBool::new(window_visible),
            stop: AtomicBool::new(false),
            moved_seq: AtomicU64::new(1),
            wake_lock: Mutex::new(()),
            wake_cv: Condvar::new(),
        });

        let s = shared.clone();
        let worker = thread::Builder::new()
            .name("castplay-desktop-cap".into())
            .spawn(move || {
                #[cfg(windows)]
                capture_loop(hwnd_raw, s, waker);
                #[cfg(not(windows))]
                let _ = (hwnd_raw, s, waker);
            })
            .ok();

        Self { hwnd_raw, shared, worker }
    }

    /// Toggles live behind-window capture AND `WDA_EXCLUDEFROMCAPTURE`.
    /// Turning this OFF allows screen recording and screen-sharing apps to capture CastPlay normally.
    pub fn set_enabled(&self, enabled: bool) {
        let prev = self.shared.enabled.swap(enabled, Ordering::SeqCst);
        if prev != enabled {
            let visible = self.shared.window_visible.load(Ordering::Acquire);
            set_exclude_from_capture(self.hwnd_raw, enabled && visible);
            if enabled {
                self.notify_moved();
            }
            self.shared.wake_worker();
        }
    }

    /// Immediately pauses DXGI capture (dropping `IDXGIOutputDuplication` and sleeping on a
    /// `Condvar`) when the window is hidden to the System Tray, and resumes instantly on show.
    pub fn set_window_visible(&self, visible: bool) {
        let prev = self.shared.window_visible.swap(visible, Ordering::SeqCst);
        if prev != visible {
            let enabled = self.shared.enabled.load(Ordering::Acquire);
            set_exclude_from_capture(self.hwnd_raw, enabled && visible);
            if visible {
                self.notify_moved();
            } else {
                // Drop any queued backdrop frame while hidden so VRAM/RAM stays minimal.
                if let Ok(mut slot) = self.shared.latest.lock() {
                    if let Some(old) = slot.take() {
                        self.shared.return_reusable_buffer(old.rgba);
                    }
                }
            }
            self.shared.wake_worker();
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.shared.enabled.load(Ordering::Relaxed)
    }

    /// Call whenever the window moves or resizes to trigger an immediate re-crop.
    pub fn notify_moved(&self) {
        self.shared.moved_seq.fetch_add(1, Ordering::Release);
        self.shared.wake_worker();
    }

    /// Takes the newest captured backdrop frame, if one arrived since last poll.
    pub fn take_latest(&self) -> Option<CapturedBackdrop> {
        self.shared.latest.lock().ok().and_then(|mut g| g.take())
    }

    /// Returns a previously consumed RGBA buffer to the capture worker for zero-alloc reuse.
    pub fn recycle_buffer(&self, buf: Vec<u8>) {
        self.shared.return_reusable_buffer(buf);
    }
}

impl Drop for DesktopCapture {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::SeqCst);
        self.shared.wake_worker();
        if let Some(h) = self.worker.take() {
            let _ = h.join();
        }
        set_exclude_from_capture(self.hwnd_raw, false);
    }
}

/// Logical corner radius for CastPlay's deeply rounded iOS 26 / macOS Liquid Glass window.
pub const WINDOW_CORNER_RADIUS_LOGICAL: f32 = 28.0;

#[cfg(windows)]
pub fn apply_window_chrome(hwnd_raw: isize) {
    apply_window_chrome_theme(hwnd_raw, false);
}

#[cfg(windows)]
pub fn apply_window_chrome_theme(hwnd_raw: isize, dark: bool) {
    use windows::Win32::Foundation::{BOOL, HWND};
    use windows::Win32::Graphics::Dwm::{
        DWMNCRP_DISABLED, DWMWA_BORDER_COLOR, DWMWA_NCRENDERING_POLICY,
        DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND,
        DwmExtendFrameIntoClientArea, DwmSetWindowAttribute,
    };
    use windows::Win32::UI::Controls::MARGINS;

    if hwnd_raw == 0 {
        return;
    }
    unsafe {
        let hwnd = HWND(hwnd_raw as *mut _);
        // Disable DWM's 90° non-client frame, shadow, and border color so zero sharp grey
        // corner triangles ever peek behind our deeply rounded 28px SetWindowRgn curve.
        let ncrp = DWMNCRP_DISABLED;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_NCRENDERING_POLICY,
            &ncrp as *const _ as *const _,
            std::mem::size_of_val(&ncrp) as u32,
        );
        let pref = DWMWCP_DONOTROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &pref as *const _ as *const _,
            std::mem::size_of_val(&pref) as u32,
        );
        const DWMWA_COLOR_NONE_VAL: u32 = 0xFFFF_FFFE;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &DWMWA_COLOR_NONE_VAL as *const _ as *const _,
            std::mem::size_of_val(&DWMWA_COLOR_NONE_VAL) as u32,
        );
        let zero_margins = MARGINS {
            cxLeftWidth: 0,
            cxRightWidth: 0,
            cyTopHeight: 0,
            cyBottomHeight: 0,
        };
        let _ = DwmExtendFrameIntoClientArea(hwnd, &zero_margins);

        let dark_val = BOOL(if dark { 1 } else { 0 });
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark_val as *const _ as *const _,
            std::mem::size_of_val(&dark_val) as u32,
        );
    }
}

#[cfg(not(windows))]
pub fn apply_window_chrome(_hwnd_raw: isize) {}

#[cfg(not(windows))]
pub fn apply_window_chrome_theme(_hwnd_raw: isize, _dark: bool) {}

#[cfg(windows)]
pub fn set_exclude_from_capture(hwnd_raw: isize, exclude: bool) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE, WDA_NONE,
    };

    if hwnd_raw == 0 {
        return;
    }
    unsafe {
        let hwnd = HWND(hwnd_raw as *mut _);
        let affinity = if exclude { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE };
        let _ = SetWindowDisplayAffinity(hwnd, affinity);
    }
}

#[cfg(not(windows))]
pub fn set_exclude_from_capture(_hwnd_raw: isize, _exclude: bool) {}

#[cfg(windows)]
pub fn query_client_rect_screen(hwnd_raw: isize) -> Option<PhysRect> {
    use windows::Win32::Foundation::{HWND, POINT, RECT};
    use windows::Win32::Graphics::Gdi::ClientToScreen;
    use windows::Win32::UI::WindowsAndMessaging::{GetClientRect, IsIconic, IsWindowVisible};

    if hwnd_raw == 0 {
        return None;
    }
    unsafe {
        let hwnd = HWND(hwnd_raw as *mut _);
        if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
            return None;
        }
        let mut cr = RECT::default();
        if GetClientRect(hwnd, &mut cr).is_err() {
            return None;
        }
        let w = cr.right - cr.left;
        let h = cr.bottom - cr.top;
        if w <= 0 || h <= 0 {
            return None;
        }
        let mut tl = POINT { x: 0, y: 0 };
        if !ClientToScreen(hwnd, &mut tl).as_bool() {
            return None;
        }
        Some(PhysRect { left: tl.x, top: tl.y, width: w, height: h })
    }
}

#[cfg(not(windows))]
pub fn query_client_rect_screen(_hwnd_raw: isize) -> Option<PhysRect> {
    None
}

#[cfg(windows)]
struct DxgiOutputSession {
    device: windows::Win32::Graphics::Direct3D11::ID3D11Device,
    context: windows::Win32::Graphics::Direct3D11::ID3D11DeviceContext,
    duplication: windows::Win32::Graphics::Dxgi::IDXGIOutputDuplication,
    monitor_rect: windows::Win32::Foundation::RECT,
    desktop_cache: Option<windows::Win32::Graphics::Direct3D11::ID3D11Texture2D>,
    staging: Option<windows::Win32::Graphics::Direct3D11::ID3D11Texture2D>,
    staging_size: (u32, u32),
    has_frame: bool,
}

#[cfg(windows)]
impl DxgiOutputSession {
    /// Creates a DXGI Output Duplication session for the monitor containing `(cx, cy)`.
    fn open_for_point(cx: i32, cy: i32) -> Option<Self> {
        use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_UNKNOWN, D3D_FEATURE_LEVEL_11_0};
        use windows::Win32::Graphics::Direct3D11::{
            D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION, D3D11CreateDevice,
        };
        use windows::Win32::Graphics::Dxgi::{
            CreateDXGIFactory1, IDXGIFactory1, IDXGIOutput1,
        };
        use windows::core::Interface;

        unsafe {
            let factory: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
            let mut fallback = None;

            let mut adapter_idx = 0u32;
            while let Ok(adapter) = factory.EnumAdapters1(adapter_idx) {
                adapter_idx += 1;
                let mut output_idx = 0u32;
                while let Ok(output) = adapter.EnumOutputs(output_idx) {
                    output_idx += 1;
                    let Ok(desc) = output.GetDesc() else { continue };
                    if !desc.AttachedToDesktop.as_bool() {
                        continue;
                    }
                    let r = desc.DesktopCoordinates;
                    let contains = cx >= r.left && cx < r.right && cy >= r.top && cy < r.bottom;
                    if contains {
                        let out1: IDXGIOutput1 = output.cast().ok()?;
                        let mut device = None;
                        let mut context = None;
                        let levels = [D3D_FEATURE_LEVEL_11_0];
                        D3D11CreateDevice(
                            &adapter,
                            D3D_DRIVER_TYPE_UNKNOWN,
                            None,
                            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                            Some(&levels),
                            D3D11_SDK_VERSION,
                            Some(&mut device),
                            None,
                            Some(&mut context),
                        )
                        .ok()?;
                        let device = device?;
                        let context = context?;
                        let duplication = out1.DuplicateOutput(&device).ok()?;
                        return Some(Self {
                            device,
                            context,
                            duplication,
                            monitor_rect: r,
                            desktop_cache: None,
                            staging: None,
                            staging_size: (0, 0),
                            has_frame: false,
                        });
                    } else if fallback.is_none() {
                        fallback = Some((adapter.clone(), output, r));
                    }
                }
            }

            // If window center is momentarily off-screen, attach to first desktop output.
            let (adapter, output, r) = fallback?;
            let out1: IDXGIOutput1 = output.cast().ok()?;
            let mut device = None;
            let mut context = None;
            let levels = [D3D_FEATURE_LEVEL_11_0];
            D3D11CreateDevice(
                &adapter,
                D3D_DRIVER_TYPE_UNKNOWN,
                None,
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&levels),
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )
            .ok()?;
            let device = device?;
            let context = context?;
            let duplication = out1.DuplicateOutput(&device).ok()?;
            Some(Self {
                device,
                context,
                duplication,
                monitor_rect: r,
                desktop_cache: None,
                staging: None,
                staging_size: (0, 0),
                has_frame: false,
            })
        }
    }

    fn contains_point(&self, cx: i32, cy: i32) -> bool {
        let r = self.monitor_rect;
        cx >= r.left && cx < r.right && cy >= r.top && cy < r.bottom
    }

    /// Acquires the next desktop frame from DXGI (if any) and copies it into `desktop_cache`.
    /// Returns `Ok(true)` if a new desktop frame arrived, `Ok(false)` on timeout,
    /// or `Err(())` if the duplication session was lost or monitor dimensions changed.
    fn poll_desktop(&mut self, timeout_ms: u32) -> Result<bool, ()> {
        use windows::Win32::Graphics::Direct3D11::{
            D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT, ID3D11Texture2D,
        };
        use windows::Win32::Graphics::Dxgi::{
            DXGI_ERROR_ACCESS_LOST, DXGI_ERROR_WAIT_TIMEOUT, DXGI_OUTDUPL_FRAME_INFO,
        };
        use windows::core::Interface;

        unsafe {
            let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
            let mut resource = None;
            match self.duplication.AcquireNextFrame(timeout_ms, &mut info, &mut resource) {
                Ok(()) => {
                    let was_first_frame = !self.has_frame;
                    let mut resolution_changed = false;
                    let updated = if let Some(res) = resource {
                        if let Ok(src_tex) = res.cast::<ID3D11Texture2D>() {
                            let mut desc = D3D11_TEXTURE2D_DESC::default();
                            src_tex.GetDesc(&mut desc);
                            let expected_w = (self.monitor_rect.right - self.monitor_rect.left).max(0) as u32;
                            let expected_h = (self.monitor_rect.bottom - self.monitor_rect.top).max(0) as u32;
                            if desc.Width != expected_w || desc.Height != expected_h {
                                // Monitor resolution or scaling changed; reopen session cleanly
                                // so `monitor_rect` DesktopCoordinates stay 100% accurate.
                                resolution_changed = true;
                                false
                            } else {
                                let need_cache = self.desktop_cache.as_ref().is_none_or(|c| {
                                    let mut cd = D3D11_TEXTURE2D_DESC::default();
                                    c.GetDesc(&mut cd);
                                    cd.Width != desc.Width
                                        || cd.Height != desc.Height
                                        || cd.Format != desc.Format
                                });
                                if need_cache {
                                    let cache_desc = D3D11_TEXTURE2D_DESC {
                                        Width: desc.Width,
                                        Height: desc.Height,
                                        MipLevels: 1,
                                        ArraySize: 1,
                                        Format: desc.Format,
                                        SampleDesc: desc.SampleDesc,
                                        Usage: D3D11_USAGE_DEFAULT,
                                        BindFlags: 0,
                                        CPUAccessFlags: 0,
                                        MiscFlags: 0,
                                    };
                                    let mut cache_tex = None;
                                    if self
                                        .device
                                        .CreateTexture2D(&cache_desc, None, Some(&mut cache_tex))
                                        .is_ok()
                                    {
                                        self.desktop_cache = cache_tex;
                                    }
                                }
                                if let Some(cache) = &self.desktop_cache {
                                    self.context.CopyResource(cache, &src_tex);
                                    self.has_frame = true;
                                    true
                                } else {
                                    false
                                }
                            }
                        } else {
                            false
                        }
                    } else {
                        false
                    };
                    let _ = self.duplication.ReleaseFrame();
                    if resolution_changed {
                        return Err(());
                    }
                    // Only report a pixel update if DWM produced new desktop image data
                    // or if this was our very first frame. Mouse-only updates have LastPresentTime == 0.
                    Ok(updated
                        && (info.LastPresentTime != 0
                            || info.TotalMetadataBufferSize > 0
                            || was_first_frame))
                }
                Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => Ok(false),
                Err(e) if e.code() == DXGI_ERROR_ACCESS_LOST => Err(()),
                Err(_) => Err(()),
            }
        }
    }

    /// Copies the cached full-monitor GPU desktop surface into a reusable RGBA buffer.
    /// Runs ONLY when DWM actually updates the desktop or on monitor switch — NEVER per
    /// window drag frame, enabling 0-copy locked 144Hz–240Hz UV-shifted glass dragging!
    fn capture_monitor_to_backdrop(&mut self, shared: &SharedState) -> Option<CapturedBackdrop> {
        use windows::Win32::Graphics::Direct3D11::{
            D3D11_CPU_ACCESS_READ, D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE,
            D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING,
        };
        use windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC;

        let cache = self.desktop_cache.as_ref()?;
        unsafe {
            let mut cdesc = D3D11_TEXTURE2D_DESC::default();
            cache.GetDesc(&mut cdesc);
            let mon_w = cdesc.Width;
            let mon_h = cdesc.Height;
            if mon_w == 0 || mon_h == 0 {
                return None;
            }

            if self.staging.is_none() || self.staging_size != (mon_w, mon_h) {
                let sdesc = D3D11_TEXTURE2D_DESC {
                    Width: mon_w,
                    Height: mon_h,
                    MipLevels: 1,
                    ArraySize: 1,
                    Format: cdesc.Format,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    Usage: D3D11_USAGE_STAGING,
                    BindFlags: 0,
                    CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                    MiscFlags: 0,
                };
                let mut stex = None;
                self.device.CreateTexture2D(&sdesc, None, Some(&mut stex)).ok()?;
                self.staging = stex;
                self.staging_size = (mon_w, mon_h);
            }

            let staging = self.staging.as_ref()?;
            self.context.CopyResource(staging, cache);

            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            self.context.Map(staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped)).ok()?;

            let pitch = mapped.RowPitch as usize;
            let base_ptr = mapped.pData as *const u8;

            // Keep 1:1 native crispness up to 2560x1440; on 4K+ monitors downsample 2x
            // to keep memory (~8 MB) and readback latency ultra-low behind Liquid Glass blur.
            let step: usize = if mon_w > 2560 || mon_h > 1440 { 2 } else { 1 };
            let out_w = (mon_w as usize / step).max(1) as u32;
            let out_h = (mon_h as usize / step).max(1) as u32;

            let needed = (out_w as usize).saturating_mul(out_h as usize).saturating_mul(4);
            let mut rgba = shared.take_reusable_buffer(needed);

            if step == 1 {
                let row_bytes = out_w as usize * 4;
                for y in 0..out_h as usize {
                    let src_row = std::slice::from_raw_parts(base_ptr.add(y * pitch), row_bytes);
                    let dst_row = &mut rgba[y * row_bytes..(y + 1) * row_bytes];
                    bgra_row_to_rgba(src_row, dst_row);
                }
            } else {
                let src_row_bytes = mon_w as usize * 4;
                let dst_row_bytes = out_w as usize * 4;
                for y in 0..out_h as usize {
                    let src_row =
                        std::slice::from_raw_parts(base_ptr.add((y * step) * pitch), src_row_bytes);
                    let dst_row = &mut rgba[y * dst_row_bytes..(y + 1) * dst_row_bytes];
                    bgra_row_to_rgba_step2(src_row, dst_row);
                }
            }

            self.context.Unmap(staging, 0);
            Some(CapturedBackdrop {
                origin_x: self.monitor_rect.left,
                origin_y: self.monitor_rect.top,
                span_w: mon_w,
                span_h: mon_h,
                width: out_w,
                height: out_h,
                rgba,
            })
        }
    }
}

#[inline]
fn bgra_row_to_rgba(src: &[u8], dst: &mut [u8]) {
    for (s, d) in src.as_chunks::<4>().0.iter().zip(dst.as_chunks_mut::<4>().0.iter_mut()) {
        d[0] = s[2];
        d[1] = s[1];
        d[2] = s[0];
        d[3] = 255;
    }
}

#[inline]
fn bgra_row_to_rgba_step2(src: &[u8], dst: &mut [u8]) {
    let src_px = src.as_chunks::<4>().0;
    for (i, d) in dst.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let s = src_px[i * 2];
        d[0] = s[2];
        d[1] = s[1];
        d[2] = s[0];
        d[3] = 255;
    }
}

/// GDI fallback (`GetDC(NULL)` + `BitBlt`) capturing the monitor containing `client_rect`.
/// On Windows 10 2004+ / Windows 11, `WDA_EXCLUDEFROMCAPTURE` excludes CastPlay from `BitBlt` too.
#[cfg(windows)]
fn capture_gdi_rect(src_x: i32, src_y: i32, cap_w: i32, cap_h: i32, shared: &SharedState) -> Option<CapturedBackdrop> {
    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC,
        DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC, SRCCOPY, SelectObject,
    };

    let cap_w = cap_w.max(1);
    let cap_h = cap_h.max(1);
    unsafe {
        let screen_dc = GetDC(None);
        if screen_dc.is_invalid() {
            return None;
        }
        let mem_dc = CreateCompatibleDC(screen_dc);
        if mem_dc.is_invalid() {
            ReleaseDC(None, screen_dc);
            return None;
        }
        let bmp = CreateCompatibleBitmap(screen_dc, cap_w, cap_h);
        if bmp.is_invalid() {
            let _ = DeleteDC(mem_dc);
            ReleaseDC(None, screen_dc);
            return None;
        }
        let old = SelectObject(mem_dc, bmp);
        let ok = BitBlt(mem_dc, 0, 0, cap_w, cap_h, screen_dc, src_x, src_y, SRCCOPY).is_ok();

        let mut result = None;
        if ok {
            let mut bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: cap_w,
                    biHeight: -cap_h, // top-down DIB
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let needed = (cap_w as usize).saturating_mul(cap_h as usize).saturating_mul(4);
            let mut buf = shared.take_reusable_buffer(needed);
            let lines = GetDIBits(
                mem_dc,
                bmp,
                0,
                cap_h as u32,
                Some(buf.as_mut_ptr() as *mut _),
                &mut bmi,
                DIB_RGB_COLORS,
            );
            if lines > 0 {
                for px in buf.as_chunks_mut::<4>().0 {
                    px.swap(0, 2);
                    px[3] = 255;
                }
                result = Some(CapturedBackdrop {
                    origin_x: src_x,
                    origin_y: src_y,
                    span_w: cap_w as u32,
                    span_h: cap_h as u32,
                    width: cap_w as u32,
                    height: cap_h as u32,
                    rgba: buf,
                });
            } else {
                shared.return_reusable_buffer(buf);
            }
        }

        SelectObject(mem_dc, old);
        let _ = DeleteObject(bmp);
        let _ = DeleteDC(mem_dc);
        ReleaseDC(None, screen_dc);
        result
    }
}

/// Captures a tight virtual-desktop region around `client_rect` across ALL monitors seamlessly
/// (eliminates edge-clamping glitch stripes while dragging CastPlay across monitor boundaries).
#[cfg(windows)]
fn capture_gdi_window_region(client_rect: PhysRect, shared: &SharedState) -> Option<CapturedBackdrop> {
    let pad = CAPTURE_PAD_PX * 3;
    capture_gdi_rect(
        client_rect.left - pad,
        client_rect.top - pad,
        client_rect.width + pad * 2,
        client_rect.height + pad * 2,
        shared,
    )
}

#[cfg(windows)]
fn capture_gdi_fallback(client_rect: PhysRect, shared: &SharedState) -> Option<CapturedBackdrop> {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
    };

    let cx = client_rect.left + client_rect.width / 2;
    let cy = client_rect.top + client_rect.height / 2;
    let (src_x, src_y, cap_w, cap_h) = unsafe {
        let hmon = MonitorFromPoint(POINT { x: cx, y: cy }, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(hmon, &mut info).as_bool() {
            let r = info.rcMonitor;
            (r.left, r.top, (r.right - r.left).max(1), (r.bottom - r.top).max(1))
        } else {
            (
                client_rect.left - CAPTURE_PAD_PX,
                client_rect.top - CAPTURE_PAD_PX,
                (client_rect.width + CAPTURE_PAD_PX * 2).max(1),
                (client_rect.height + CAPTURE_PAD_PX * 2).max(1),
            )
        }
    };

    capture_gdi_rect(src_x, src_y, cap_w, cap_h, shared)
}

#[cfg(windows)]
fn rect_straddles_monitor(rect: PhysRect, mon: windows::Win32::Foundation::RECT) -> bool {
    rect.left - CAPTURE_PAD_PX < mon.left
        || rect.left + rect.width + CAPTURE_PAD_PX > mon.right
        || rect.top - CAPTURE_PAD_PX < mon.top
        || rect.top + rect.height + CAPTURE_PAD_PX > mon.bottom
}

#[cfg(windows)]
fn capture_loop(hwnd_raw: isize, shared: Arc<SharedState>, waker: Waker) {
    let mut session: Option<DxgiOutputSession> = None;
    let mut published_for_session = false;
    let mut last_moved_seq: u64 = 0;
    let mut dxgi_retry_at = Instant::now();
    let mut dxgi_backoff_ms: u64 = 250;
    let mut last_gdi_at = Instant::now() - Duration::from_secs(1);
    let mut last_publish_at = Instant::now() - Duration::from_secs(1);
    let mut last_tick = Instant::now();
    let mut recent_move_until = Instant::now();

    while !shared.stop.load(Ordering::Acquire) {
        // Park with ZERO CPU wakeups whenever capture is disabled or the window is hidden in tray!
        if !shared.enabled.load(Ordering::Acquire) || !shared.window_visible.load(Ordering::Acquire) {
            session = None;
            published_for_session = false;
            dxgi_backoff_ms = 250;
            let guard = shared.wake_lock.lock().unwrap_or_else(|e| e.into_inner());
            if !shared.stop.load(Ordering::Acquire)
                && (!shared.enabled.load(Ordering::Acquire)
                    || !shared.window_visible.load(Ordering::Acquire))
            {
                drop(shared.wake_cv.wait(guard));
            }
            last_tick = Instant::now();
            continue;
        }

        let Some(rect) = query_client_rect_screen(hwnd_raw) else {
            // Window was minimized via OS taskbar or momentarily not yet revealed during cold-boot:
            // release DXGI duplication immediately so DWM does zero extra work, then sleep briefly.
            session = None;
            published_for_session = false;
            dxgi_backoff_ms = 250;
            let guard = shared.wake_lock.lock().unwrap_or_else(|e| e.into_inner());
            let _ = shared.wake_cv.wait_timeout(guard, Duration::from_millis(45));
            last_tick = Instant::now();
            continue;
        };

        // Detect wake from Windows Sleep / Hibernate (>3s gap while active) and proactively
        // recreate DXGI duplication instead of waiting on a stale handle.
        let now = Instant::now();
        if now.saturating_duration_since(last_tick) > Duration::from_secs(3) {
            session = None;
            published_for_session = false;
            dxgi_retry_at = now;
            dxgi_backoff_ms = 250;
        }
        last_tick = now;

        let cx = rect.left + rect.width / 2;
        let cy = rect.top + rect.height / 2;

        // If user dragged CastPlay onto another monitor, immediately seed the new monitor's
        // backdrop via fast GDI BitBlt BEFORE reopening DXGI (eliminates the 100–250ms stale
        // monitor / UV-clamp glitch while DXGI reinitializes on the destination monitor).
        if let Some(s) = &session {
            if !s.contains_point(cx, cy) {
                session = None;
                published_for_session = false;
                if let Some(backdrop) = capture_gdi_window_region(rect, &shared) {
                    last_gdi_at = Instant::now();
                    last_publish_at = last_gdi_at;
                    shared.publish_frame(backdrop);
                    waker.wake();
                }
            }
        }

        if session.is_none() && now >= dxgi_retry_at {
            if let Some(s) = DxgiOutputSession::open_for_point(cx, cy) {
                session = Some(s);
                published_for_session = false;
                dxgi_backoff_ms = 250;
            } else {
                dxgi_retry_at = now + Duration::from_millis(dxgi_backoff_ms);
                dxgi_backoff_ms = (dxgi_backoff_ms * 2).min(2000);
            }
        }

        let cur_moved = shared.moved_seq.load(Ordering::Acquire);
        if cur_moved != last_moved_seq {
            last_moved_seq = cur_moved;
            recent_move_until = now + Duration::from_millis(250);
        }

        // While the window straddles two monitors (e.g. halfway across a multi-monitor seam),
        // single-monitor DXGI textures cannot cover both monitors at once and would clamp UVs.
        // Seamlessly bridge the crossing with a fast virtual-desktop GDI region capture!
        let straddling = session
            .as_ref()
            .is_some_and(|s| rect_straddles_monitor(rect, s.monitor_rect));
        if straddling {
            published_for_session = false;
            if Instant::now() >= last_gdi_at + Duration::from_millis(16) {
                last_gdi_at = Instant::now();
                if let Some(backdrop) = capture_gdi_window_region(rect, &shared) {
                    last_publish_at = last_gdi_at;
                    shared.publish_frame(backdrop);
                    waker.wake();
                }
            } else {
                let guard = shared.wake_lock.lock().unwrap_or_else(|e| e.into_inner());
                let _ = shared.wake_cv.wait_timeout(guard, Duration::from_millis(12));
            }
            continue;
        }

        if let Some(s) = &mut session {
            // Since the full monitor surface is cached in GPU VRAM, dragging the window over a
            // static desktop requires ZERO DXGI readbacks and ZERO texture uploads!
            // Poll at 16ms so live videos behind the window stay responsive while idle CPU ~0%.
            match s.poll_desktop(16) {
                Ok(desktop_updated) => {
                    let need_first = !published_for_session && s.has_frame;
                    // While actively dragging, throttle live background-video re-uploads to ~15 FPS
                    // so PCIe bandwidth never contends with 144Hz–240Hz UV-shifted window dragging.
                    let min_interval = if now < recent_move_until {
                        Duration::from_millis(66)
                    } else {
                        Duration::from_millis(16)
                    };
                    if (need_first || (desktop_updated && now >= last_publish_at + min_interval))
                        && s.has_frame
                    {
                        if let Some(backdrop) = s.capture_monitor_to_backdrop(&shared) {
                            published_for_session = true;
                            last_publish_at = Instant::now();
                            shared.publish_frame(backdrop);
                            waker.wake();
                        }
                    } else if !s.has_frame
                        && !published_for_session
                        && Instant::now() >= last_gdi_at + Duration::from_millis(24)
                    {
                        // Before DXGI delivers its very first desktop update (completely static
                        // desktop at launch or after switching monitors), seed ONE full-monitor
                        // frame via GDI immediately!
                        last_gdi_at = Instant::now();
                        if let Some(backdrop) = capture_gdi_fallback(rect, &shared) {
                            published_for_session = true;
                            last_publish_at = Instant::now();
                            shared.publish_frame(backdrop);
                            waker.wake();
                        }
                    }
                }
                Err(()) => {
                    // DXGI_ERROR_ACCESS_LOST (UAC, display change, sleep) — recover cleanly.
                    session = None;
                    published_for_session = false;
                    dxgi_retry_at = Instant::now() + Duration::from_millis(dxgi_backoff_ms);
                    dxgi_backoff_ms = (dxgi_backoff_ms * 2).min(2000);
                }
            }
        } else {
            // GDI BitBlt full-monitor fallback (0 work during drags; refreshes at ~3 FPS when still).
            let interval = if !published_for_session {
                Duration::from_millis(40)
            } else {
                Duration::from_millis(320)
            };
            if Instant::now() >= last_gdi_at + interval {
                last_gdi_at = Instant::now();
                if let Some(backdrop) = capture_gdi_fallback(rect, &shared) {
                    published_for_session = true;
                    last_publish_at = Instant::now();
                    shared.publish_frame(backdrop);
                    waker.wake();
                }
            } else {
                let guard = shared.wake_lock.lock().unwrap_or_else(|e| e.into_inner());
                let _ = shared.wake_cv.wait_timeout(guard, Duration::from_millis(24));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bgra_row_converts_to_opaque_rgba_accurately() {
        let bgra = [10u8, 20, 30, 0, 200, 150, 100, 128];
        let mut rgba = [0u8; 8];
        bgra_row_to_rgba(&bgra, &mut rgba);
        assert_eq!(rgba, [30, 20, 10, 255, 100, 150, 200, 255]);
    }

    #[test]
    fn shared_state_reuses_recycled_pixel_buffer_without_reallocation() {
        let shared = SharedState {
            latest: Mutex::new(None),
            recycle_buf: Mutex::new(None),
            enabled: AtomicBool::new(true),
            window_visible: AtomicBool::new(true),
            stop: AtomicBool::new(false),
            moved_seq: AtomicU64::new(0),
            wake_lock: Mutex::new(()),
            wake_cv: Condvar::new(),
        };

        let first = shared.take_reusable_buffer(4096);
        let ptr = first.as_ptr();
        shared.return_reusable_buffer(first);

        let second = shared.take_reusable_buffer(4096);
        assert_eq!(second.len(), 4096);
        assert_eq!(second.as_ptr(), ptr, "buffer backing allocation should be reused");
    }
}
