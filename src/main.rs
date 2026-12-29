#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod coordinator;
mod desktop_capture;
mod models;
mod services;
mod ui;
mod wallpaper;

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use coordinator::{AppCoordinator, UiCommand};
use desktop_capture::{DesktopCapture, CAPTURE_PAD_PX};
use models::{DisplayMode, GlassMaterialStyle, WindowBounds};
use rust_glass::app::WindowIcon;
use rust_glass::prelude::*;
use services::tray::{NativeTray, TrayAction};
use services::updater::RELAUNCH_ARG;
use ui::{
    cursor_for_resize_edge, detect_resize_edge, home, parse_hex_color, stream_view, GearTabId,
    UiState, COMPACT_SIZE,
};
use wallpaper::WALLPAPERS;

/// Decoded/generated wallpaper pixels delivered asynchronously from a background worker
/// so cold-boot and preset switching never block the GPU UI thread.
enum AsyncWallpaper {
    Preset {
        index: usize,
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    },
    Custom {
        path: String,
        result: Result<(u32, u32, Vec<u8>), String>,
    },
}

/// RAII guard for the Windows Named Mutex ensuring only one CastPlay instance runs per session.
/// Released explicitly right before Auto-Updater relaunches the new binary so zero conflict occurs.
struct SingleInstanceGuard {
    #[cfg(windows)]
    handle: isize,
}

impl SingleInstanceGuard {
    #[cfg(windows)]
    fn acquire_named(mutex_name: &str, retry_window: Duration) -> Option<Self> {
        use windows::core::PCWSTR;
        use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
        use windows::Win32::System::Threading::CreateMutexW;

        let wide: Vec<u16> = mutex_name.encode_utf16().chain(std::iter::once(0)).collect();
        let deadline = Instant::now() + retry_window;

        loop {
            unsafe {
                let Ok(handle) = CreateMutexW(None, false, PCWSTR(wide.as_ptr())) else {
                    // Fail open if OS refuses mutex creation rather than blocking app launch
                    return Some(Self { handle: 0 });
                };
                if GetLastError() != ERROR_ALREADY_EXISTS {
                    return Some(Self {
                        handle: handle.0 as isize,
                    });
                }
                let _ = CloseHandle(handle);
            }

            if Instant::now() >= deadline {
                return None;
            }
            std::thread::sleep(Duration::from_millis(80));
        }
    }

    #[cfg(not(windows))]
    fn acquire_named(_mutex_name: &str, _retry_window: Duration) -> Option<Self> {
        Some(Self {})
    }

    fn acquire_app_instance(is_relaunch: bool) -> Option<Self> {
        // After an Auto-Updater relaunch, allow up to 4s for the previous instance to finish exit.
        let retry = if is_relaunch {
            Duration::from_secs(4)
        } else {
            Duration::ZERO
        };
        Self::acquire_named("Local\\CastPlay_SingleInstance_Mutex_v1", retry)
    }
}

#[cfg(windows)]
impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if self.handle != 0 {
            unsafe {
                let _ = windows::Win32::Foundation::CloseHandle(
                    windows::Win32::Foundation::HANDLE(self.handle as *mut _),
                );
            }
            self.handle = 0;
        }
    }
}

#[cfg(windows)]
fn focus_existing_castplay_window() {
    use windows::core::w;
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
    };
    unsafe {
        if let Ok(hwnd) = FindWindowW(None, w!("CastPlay")) {
            if !hwnd.0.is_null() {
                if IsIconic(hwnd).as_bool() {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                } else {
                    let _ = ShowWindow(hwnd, SW_SHOW);
                }
                let _ = SetForegroundWindow(hwnd);
            }
        }
    }
}

#[cfg(not(windows))]
fn focus_existing_castplay_window() {}

struct CastPlayNativeApp {
    coord: Arc<AppCoordinator>,
    ui_state: UiState,
    tray: Option<NativeTray>,
    instance_guard: Option<SingleInstanceGuard>,
    start_minimized: bool,
    window_visible: bool,

    // Real behind-window Windows Desktop capture (full-monitor cached GPU texture + exact UV shift)
    hwnd_raw: isize,
    capture: Option<DesktopCapture>,
    live_img: Option<ImageId>,
    live_origin_x: i32,
    live_origin_y: i32,
    live_span_w: u32,
    live_span_h: u32,
    live_has_frame: bool,
    bounds_dirty: bool,
    last_bounds_persist_schedule: Instant,

    // Capture-Safe / Custom PNG-JPEG Wallpaper (loaded asynchronously so cold-boot never stalls)
    wallpaper_shown: Option<usize>,
    wallpaper_loading: Option<usize>,
    wallpaper_image: Option<ImageId>,
    custom_wp_loaded_path: String,
    custom_wp_loading_path: String,
    custom_wp_image: Option<ImageId>,
    custom_wp_dims: (u32, u32),
    pending_wallpaper: Arc<Mutex<Option<AsyncWallpaper>>>,
    last_chrome_dark: Option<bool>,

    // Track previous stream visibility for clean auto-close of Settings on new connect
    prev_stream_visible: bool,

    // Window DPI & user-resize tracking (BUG-05), smooth expand/shrink anchor, and free-drag threshold (BUG-07)
    last_ppp: f32,
    programmatic_resize: bool,
    morph_anchor_center: Option<(i32, i32)>,
    bounds_morph: Option<BoundsMorph>,
    pending_bg_drag_origin: Option<Vec2>,
    manual_resize: Option<ManualResizeDrag>,
    manual_drag: Option<ManualWindowDrag>,
}

#[derive(Clone)]
struct BoundsMorph {
    from: WindowBounds,
    to: WindowBounds,
    spring: Spring,
}

#[derive(Clone)]
struct ManualResizeDrag {
    edge: ResizeEdge,
    start_cursor: (i32, i32),
    start_bounds: WindowBounds,
    last_applied: WindowBounds,
}

#[derive(Clone)]
struct ManualWindowDrag {
    /// Fractional grab position inside the window (`0..1`) so if Windows scales the window
    /// when crossing onto a different-DPI monitor, the window stays anchored under the cursor.
    grab_frac_x: f32,
    grab_frac_y: f32,
    last_pos: (i32, i32),
}

impl CastPlayNativeApp {
    fn new(
        coord: Arc<AppCoordinator>,
        instance_guard: SingleInstanceGuard,
        start_minimized: bool,
    ) -> Self {
        Self {
            coord,
            ui_state: UiState::new(),
            tray: None,
            instance_guard: Some(instance_guard),
            start_minimized,
            window_visible: !start_minimized,
            hwnd_raw: 0,
            capture: None,
            live_img: None,
            live_origin_x: 0,
            live_origin_y: 0,
            live_span_w: 1,
            live_span_h: 1,
            live_has_frame: false,
            bounds_dirty: false,
            last_bounds_persist_schedule: Instant::now() - Duration::from_secs(1),
            wallpaper_shown: None,
            wallpaper_loading: None,
            wallpaper_image: None,
            custom_wp_loaded_path: String::new(),
            custom_wp_loading_path: String::new(),
            custom_wp_image: None,
            custom_wp_dims: (0, 0),
            pending_wallpaper: Arc::new(Mutex::new(None)),
            last_chrome_dark: None,
            prev_stream_visible: false,
            last_ppp: 1.0,
            programmatic_resize: false,
            morph_anchor_center: None,
            bounds_morph: None,
            pending_bg_drag_origin: None,
            manual_resize: None,
            manual_drag: None,
        }
    }

    fn show_main_window(&mut self, ctx: &mut Context) {
        self.window_visible = true;
        ctx.show_window();
        if let Some(cap) = &self.capture {
            cap.set_window_visible(true);
            cap.notify_moved();
        }
    }

    fn hide_main_window(&mut self, ctx: &mut Context) {
        self.window_visible = false;
        if let Some(cap) = &self.capture {
            cap.set_window_visible(false);
        }
        ctx.hide_window();
    }

    fn teardown_shell_resources(&mut self) {
        self.window_visible = false;
        self.capture.take();
        self.tray.take();
        self.instance_guard.take();
    }

    fn apply_glass_material(&mut self, ctx: &mut Context, snap: &models::AppStateSnapshot) {
        let s = &snap.settings;
        ctx.theme.dark = snap.effective_dark_mode;
        ctx.theme.adaptive = false;
        ctx.theme.accent = parse_hex_color(&snap.effective_accent_color);
        ctx.theme.glass_enabled = s.enable_glass_effect;
        ctx.theme.accent_settings_icons = s.accent_settings_icons;
        ctx.theme.lens_enabled = s.mini_slider_enabled;
        ctx.theme.lens_lift_scale = 0.75 + (s.mini_slider_lift_scale as f32 / 100.0) * 0.50;
        ctx.theme.droplet_enabled = s.droplet_enabled;
        ctx.theme.reduce_motion = !s.enable_animations;
        ctx.window_animations_enabled = s.enable_animations;
        ctx.clear_color = if snap.effective_dark_mode {
            Color::rgb(0.08, 0.11, 0.16)
        } else {
            Color::rgb(0.91, 0.96, 0.93)
        };
        if self.last_chrome_dark != Some(snap.effective_dark_mode) && self.hwnd_raw != 0 {
            self.last_chrome_dark = Some(snap.effective_dark_mode);
            desktop_capture::apply_window_chrome_theme(self.hwnd_raw, snap.effective_dark_mode);
        }

        // Reset material bases every frame so switching presets or opacity never leaks stale fields
        ctx.theme.regular = Material::REGULAR;
        ctx.theme.thick = Material::THICK;
        ctx.theme.clear = Material::CLEAR;
        ctx.theme.lens = Material::LENS;

        // Seamless 0..100% glass opacity + style + tint mapping.
        // At 0% ("ใสสุด" / Ultra-Clear), craft a refined Liquid Glass Slider Pill finish:
        // crystal-clear transmission with delicate frost sheen and thin luminous specular rim,
        // eliminating washed-out haze and harsh refraction distortion.
        let op = (s.glass_opacity as f32 / 100.0).clamp(0.0, 1.0);
        let tint_norm = (s.glass_tint as f32 / 100.0).clamp(0.0, 1.0);
        let clear_blend = (1.0 - (op / 0.25).clamp(0.0, 1.0)).powf(1.2);
        let (style_blur_mul, style_tint_add, style_refract) = match s.glass_material_style {
            GlassMaterialStyle::Clear => (0.65, -0.08, 19.0),
            GlassMaterialStyle::Regular => (1.00, 0.00, 17.0),
            GlassMaterialStyle::Frosted => (1.50, 0.14, 15.0),
            GlassMaterialStyle::Tinted => (1.18, 0.22, 16.0),
        };

        ctx.theme.glass_tint = (0.08 + op * 0.44 + tint_norm * 0.28 + style_tint_add)
            .clamp(0.04, 0.94)
            * (1.0 - 0.35 * clear_blend);
        ctx.theme.card_opacity = 0.44 + op * 0.50;

        let base_blur = (2.4 + op * 13.5) * style_blur_mul;
        ctx.theme.regular.blur = base_blur.clamp(2.2, 22.0);
        ctx.theme.thick.blur = (base_blur * 1.25 + 1.2).clamp(2.6, 26.0);
        ctx.theme.clear.blur = (base_blur * 0.65).clamp(1.6, 12.0);

        // Smoothly interpolate light/dark luminance ranges & bevel depth toward the crystal
        // Liquid Glass Slider Pill aesthetic when `glass_opacity` approaches 0% ("ใสสุด").
        let lerp_f = |a: f32, b: f32, t: f32| a + (b - a) * t;
        ctx.theme.regular.light_range = (
            lerp_f(Material::REGULAR.light_range.0, 0.08, clear_blend),
            1.0,
        );
        ctx.theme.regular.dark_range = (
            lerp_f(Material::REGULAR.dark_range.0, 0.03, clear_blend),
            lerp_f(Material::REGULAR.dark_range.1, 0.92, clear_blend),
        );
        ctx.theme.regular.depth = lerp_f(13.0, 9.5, clear_blend);
        ctx.theme.regular.refraction = lerp_f(style_refract, 14.5, clear_blend);
        ctx.theme.regular.outer_refraction = lerp_f(3.0, 2.2, clear_blend);
        ctx.theme.regular.rim = lerp_f(0.75, 0.84, clear_blend);
        ctx.theme.regular.rim_width = lerp_f(0.80, 0.64, clear_blend);
        ctx.theme.regular.rim_base = lerp_f(0.34, 0.24, clear_blend);
        ctx.theme.regular.dark_edge = lerp_f(0.22, 0.26, clear_blend);
        ctx.theme.regular.inner_glow = lerp_f(0.16, 0.14, clear_blend);
        ctx.theme.regular.saturation = lerp_f(1.40, 1.12, clear_blend);

        ctx.theme.thick.light_range = (
            lerp_f(Material::THICK.light_range.0, 0.10, clear_blend),
            1.0,
        );
        ctx.theme.thick.dark_range = (
            lerp_f(Material::THICK.dark_range.0, 0.04, clear_blend),
            lerp_f(Material::THICK.dark_range.1, 0.88, clear_blend),
        );
        ctx.theme.thick.depth = lerp_f(22.0, 11.0, clear_blend);
        ctx.theme.thick.refraction = lerp_f(style_refract * 1.08, 15.5, clear_blend);
        ctx.theme.thick.outer_refraction = lerp_f(3.5, 2.4, clear_blend);
        ctx.theme.thick.rim = lerp_f(0.78, 0.86, clear_blend);
        ctx.theme.thick.rim_width = lerp_f(0.80, 0.66, clear_blend);
        ctx.theme.thick.rim_base = lerp_f(0.34, 0.26, clear_blend);
        ctx.theme.thick.dark_edge = lerp_f(0.22, 0.28, clear_blend);
        ctx.theme.thick.inner_glow = lerp_f(0.12, 0.14, clear_blend);
        ctx.theme.thick.saturation = lerp_f(1.45, 1.14, clear_blend);

        // Clean crystal panels (no rainbow on static cards)
        ctx.theme.regular.dispersion = 0.0;
        ctx.theme.clear.dispersion = 0.0;
        ctx.theme.thick.dispersion = 0.0;

        // ── 1) Independent Mini Glass Slider optics (Slider / Toggle / Segmented Pill) ──
        let ms_refr = (s.mini_slider_refraction as f32 / 100.0).clamp(0.0, 1.0);
        let ms_disp = (s.mini_slider_dispersion as f32 / 100.0).clamp(0.0, 1.0);
        let ms_rim = (s.mini_slider_rim_glow as f32 / 100.0).clamp(0.0, 1.0);
        let ms_dark_e = (s.mini_slider_dark_edge as f32 / 100.0).clamp(0.0, 1.0);
        let ms_frost = (s.mini_slider_frost_blur as f32 / 100.0).clamp(0.0, 1.0);
        let ms_liq = (s.mini_slider_liquidity as f32 / 100.0).clamp(0.0, 1.0);

        ctx.theme.lens.refraction = 4.0 + ms_refr * 28.0;
        ctx.theme.lens.depth = 6.0 + ms_refr * 5.0;
        ctx.theme.lens.dispersion = ms_disp * 0.55;
        ctx.theme.lens.corner_dispersion = ms_disp * 0.70;
        ctx.theme.lens.blur = ms_frost * 3.2;
        ctx.theme.lens.light_range = (0.0, 1.0);
        ctx.theme.lens.dark_range = (0.0, 1.0);
        ctx.theme.lens.rim = 0.28 + ms_rim * 0.92;
        ctx.theme.lens.dark_edge = ms_dark_e * 0.92;
        ctx.theme.lens.inner_glow = ms_rim * 0.12;
        ctx.theme.lens.inner_shadow = 0.02;
        ctx.theme.lens.shadow_tint = 0.0;
        ctx.theme.lens.liquidity = ms_liq;

        // ── 2) Independent TabBar Liquid Droplet Lab (12 fine-grained controls) ──
        let disp_t = (s.droplet_dispersion as f32 / 100.0).clamp(0.0, 1.0);
        let cdisp_t = (s.droplet_corner_dispersion as f32 / 100.0).clamp(0.0, 1.0);
        let refr_t = (s.droplet_refraction as f32 / 100.0).clamp(0.0, 1.0);
        let depth_t = (s.droplet_bezel_depth as f32 / 100.0).clamp(0.0, 1.0);
        let pinch_t = (s.droplet_pinch as f32 / 100.0).clamp(0.0, 1.0);
        let warp_t = (s.droplet_icon_warp as f32 / 100.0).clamp(0.0, 1.0);
        let mag_t = (s.droplet_magnify as f32 / 100.0).clamp(0.0, 1.0);
        let rim_t = (s.droplet_rim_glow as f32 / 100.0).clamp(0.0, 1.0);
        let dark_e_t = (s.droplet_dark_edge as f32 / 100.0).clamp(0.0, 1.0);
        let frost_t = (s.droplet_frost_blur as f32 / 100.0).clamp(0.0, 1.0);
        let liq_t = (s.droplet_liquidity as f32 / 100.0).clamp(0.0, 1.0);

        ctx.theme.blob = Material::BLOB;
        ctx.theme.blob.refraction = 4.0 + refr_t * 34.0;
        ctx.theme.blob.depth = 3.5 + depth_t * 11.5;
        ctx.theme.blob.outer_refraction = 0.0;
        ctx.theme.blob.outer_depth = 1.5;
        ctx.theme.blob.pinch = pinch_t * 8.5;
        ctx.theme.blob.pinch_width = 5.0 + pinch_t * 17.0;
        ctx.theme.blob.magnify = 1.0 + mag_t * 0.15;
        ctx.theme.blob.dispersion = disp_t * 1.80;
        ctx.theme.blob.corner_dispersion = cdisp_t * 0.90;
        ctx.theme.blob.saturation = 1.04 + disp_t * 0.20;
        ctx.theme.blob.blur = frost_t * 4.0;
        ctx.theme.blob.light_range = (0.0, 1.0);
        ctx.theme.blob.dark_range = (0.0, 1.0);
        ctx.theme.blob.rim = rim_t * 1.30;
        ctx.theme.blob.rim_width = 0.45 + rim_t * 0.40;
        ctx.theme.blob.rim_base = 0.06 + rim_t * 0.24;
        ctx.theme.blob.dark_edge = dark_e_t * 0.95;
        ctx.theme.blob.inner_glow = rim_t * 0.12;
        ctx.theme.blob.inner_shadow = dark_e_t * 0.06;
        ctx.theme.blob.shadow = 0.14 + dark_e_t * 0.18;
        ctx.theme.blob.shadow_radius = 14.0;
        ctx.theme.blob.shadow_y = 6.0;
        ctx.theme.blob.liquidity = liq_t;

        ctx.theme.blob_labels = Material::BLOB_LABELS;
        ctx.theme.blob_labels.refraction = warp_t * 46.0;
        ctx.theme.blob_labels.depth = 6.0 + warp_t * 16.0;
        ctx.theme.blob_labels.sideways = 0.42;
        ctx.theme.blob_labels.dispersion = disp_t * warp_t * 1.05;
        ctx.theme.blob_labels.corner_dispersion = cdisp_t * 0.60;
        ctx.theme.blob_labels.saturation = 1.04 + warp_t * 0.12;
        ctx.theme.blob_labels.rim = 0.0;
        ctx.theme.blob_labels.rim_width = 0.0;
        ctx.theme.blob_labels.rim_base = 0.0;
        ctx.theme.blob_labels.dark_edge = 0.0;
        ctx.theme.blob_labels.inner_glow = 0.0;
        ctx.theme.blob_labels.inner_shadow = 0.0;

        ctx.theme.regular.liquidity = 0.48;
    }

    /// Draws an instant, zero-CPU theme-matched translucent backdrop while DXGI desktop capture
    /// or async wallpaper rendering prepares its first frame — guaranteeing zero white flash and
    /// zero cold-boot UI thread blocking.
    fn draw_fast_fallback_backdrop(&self, ctx: &mut Context, snap: &models::AppStateSnapshot) {
        let screen = ctx.screen.expand(64.0);
        let sw = ctx.screen.width();
        let sh = ctx.screen.height();
        let dark = ctx.theme.dark;
        let accent = parse_hex_color(&snap.effective_accent_color);
        let base = if dark {
            Color::rgb(0.08, 0.11, 0.16)
        } else {
            Color::rgb(0.91, 0.96, 0.93)
        };
        let top_glow = rect(-40.0, -40.0, sw * 0.72, sh * 0.55);
        let bot_glow = rect(sw * 0.35, sh * 0.50, sw * 0.75, sh * 0.62);
        let glow_alpha = if dark { 0.14 } else { 0.12 };

        let mut bg = ctx.background();
        bg.fill(screen, 0.0, base);
        // Subtle ambient corner tint so Liquid Glass panels refract gracefully from frame 1
        bg.fill(top_glow, Corner::Capsule, accent.alpha(glow_alpha));
        bg.fill(
            bot_glow,
            Corner::Capsule,
            Color::rgb(0.06, 0.73, 0.51).alpha(glow_alpha * 0.85),
        );
    }

    fn drain_async_wallpaper(&mut self, ctx: &mut Context) {
        let ready = self
            .pending_wallpaper
            .lock()
            .ok()
            .and_then(|mut slot| slot.take());
        let Some(item) = ready else { return };
        match item {
            AsyncWallpaper::Preset {
                index,
                width,
                height,
                rgba,
            } => {
                self.wallpaper_loading = None;
                if let Some(old) = self.wallpaper_image.take() {
                    ctx.remove_image(old);
                }
                self.wallpaper_image = Some(ctx.add_image(width, height, rgba));
                self.wallpaper_shown = Some(index);
            }
            AsyncWallpaper::Custom { path, result } => {
                self.custom_wp_loading_path.clear();
                if let Some(old) = self.custom_wp_image.take() {
                    ctx.remove_image(old);
                }
                match result {
                    Ok((w, h, rgba)) => {
                        self.custom_wp_image = Some(ctx.add_image(w, h, rgba));
                        self.custom_wp_dims = (w, h);
                        self.custom_wp_loaded_path = path;
                    }
                    Err(_) => {
                        self.custom_wp_loaded_path = path;
                        self.custom_wp_dims = (0, 0);
                    }
                }
            }
        }
    }

    fn sync_and_draw_backdrop(
        &mut self,
        ctx: &mut Context,
        snap: &models::AppStateSnapshot,
        in_live_video_stream: bool,
    ) {
        self.drain_async_wallpaper(ctx);

        // Pause DXGI desktop capture while Direct3D11 video fills the canvas, glass effects are OFF,
        // or the window is hidden — 0% extra capture GPU!
        let want_live = self.window_visible
            && snap.settings.enable_glass_effect
            && snap.settings.live_desktop_refraction
            && !in_live_video_stream;

        if let Some(cap) = &self.capture {
            if let Some(recycled) = ctx.take_recycled_image_buffer() {
                cap.recycle_buffer(recycled);
            }
            if cap.is_enabled() != want_live {
                cap.set_enabled(want_live);
            }
            if want_live {
                if let Some(frame) = cap.take_latest() {
                    self.live_origin_x = frame.origin_x;
                    self.live_origin_y = frame.origin_y;
                    self.live_span_w = frame.span_w.max(1);
                    self.live_span_h = frame.span_h.max(1);
                    let id = *self
                        .live_img
                        .get_or_insert_with(|| ctx.add_image(1, 1, vec![20, 24, 34, 255]));
                    ctx.update_image(id, frame.width, frame.height, frame.rgba);
                    self.live_has_frame = true;
                }
            }
        }

        if in_live_video_stream {
            let full = ctx.screen.expand(64.0);
            // Pure black behind the 6px windowed resize border so it blends seamlessly with video
            ctx.background().fill(full, 0.0, Color::BLACK);
            return;
        }

        let op = (snap.settings.glass_opacity as f32 / 100.0).clamp(0.0, 1.0);

        if want_live {
            if self.live_has_frame {
                if let Some(img) = self.live_img {
                    let ppp = ctx.pixels_per_point.max(0.5);
                    let pad_logical = CAPTURE_PAD_PX as f32 / ppp;
                    let target = ctx.screen.expand(pad_logical);
                    // Compute exact screen-space UV from the window's live physical client rect
                    // into the cached GPU monitor texture -> 0-copy, 0-lag, locked 1:1 drag!
                    // If the window momentarily jumped completely outside the cached monitor texture
                    // (e.g. fast flick onto another monitor before the new frame arrives), fall back
                    // cleanly to the smooth ambient backdrop instead of rendering clamped UV streaks.
                    let uv_opt = if let Some(cr) = desktop_capture::query_client_rect_screen(self.hwnd_raw) {
                        let tex_r = self.live_origin_x.saturating_add(self.live_span_w as i32);
                        let tex_b = self.live_origin_y.saturating_add(self.live_span_h as i32);
                        let win_r = cr.left.saturating_add(cr.width);
                        let win_b = cr.top.saturating_add(cr.height);
                        let overlaps = cr.left < tex_r
                            && win_r > self.live_origin_x
                            && cr.top < tex_b
                            && win_b > self.live_origin_y;
                        if overlaps {
                            Some(compute_desktop_backdrop_uv(
                                self.live_origin_x,
                                self.live_origin_y,
                                self.live_span_w,
                                self.live_span_h,
                                cr.left,
                                cr.top,
                                cr.width,
                                cr.height,
                                CAPTURE_PAD_PX,
                            ))
                        } else {
                            None
                        }
                    } else {
                        Some(rect(0.0, 0.0, 1.0, 1.0))
                    };
                    if let Some(uv) = uv_opt {
                        // Ultra-clean crystal scrim at 0% ("ใสสุด") scaling smoothly with user's 0–100% slider
                        let scrim_alpha = 0.02 + op * 0.64;
                        let scrim = if ctx.theme.dark {
                            Color::rgb(0.06, 0.08, 0.12).alpha(scrim_alpha)
                        } else {
                            Color::rgb(0.95, 0.96, 0.99).alpha(scrim_alpha)
                        };
                        let mut bg = ctx.background();
                        bg.image(target, 0.0, img, uv, Color::WHITE);
                        bg.fill(target, 0.0, scrim);
                        return;
                    } else {
                        self.draw_fast_fallback_backdrop(ctx, snap);
                        return;
                    }
                }
            } else {
                // Waiting for first DXGI frame on cold boot: paint instant lightweight GPU backdrop
                // instead of blocking the UI thread with synchronous CPU wallpaper generation!
                self.draw_fast_fallback_backdrop(ctx, snap);
                return;
            }
        }

        // Custom uploaded PNG / JPEG background wallpaper (loaded asynchronously with aspect-fill cover crop)
        let custom_path = snap.settings.custom_wallpaper_path.trim();
        if !custom_path.is_empty() {
            if self.custom_wp_loaded_path != custom_path
                && self.custom_wp_loading_path != custom_path
            {
                self.custom_wp_loading_path = custom_path.to_string();
                let path_owned = custom_path.to_string();
                let is_en = snap.effective_language == "en";
                let slot = self.pending_wallpaper.clone();
                let waker = ctx.waker();
                let _ = std::thread::Builder::new()
                    .name("castplay-wp-load".into())
                    .spawn(move || {
                        let result = ui::load_custom_wallpaper_rgba(&path_owned, is_en);
                        if let Ok(mut g) = slot.lock() {
                            *g = Some(AsyncWallpaper::Custom {
                                path: path_owned,
                                result,
                            });
                        }
                        if let Some(w) = waker {
                            w.wake();
                        }
                    });
            }
            if let Some(img) = self.custom_wp_image {
                let screen = ctx.screen.expand(64.0);
                let uv = ui::compute_cover_uv(
                    self.custom_wp_dims.0,
                    self.custom_wp_dims.1,
                    screen.width(),
                    screen.height(),
                );
                let scrim_alpha = 0.04 + op * 0.52;
                let scrim = if ctx.theme.dark {
                    Color::rgb(0.05, 0.07, 0.11).alpha(scrim_alpha)
                } else {
                    Color::rgb(0.96, 0.97, 0.99).alpha(scrim_alpha)
                };
                let mut bg = ctx.background();
                bg.image(screen, 0.0, img, uv, Color::WHITE);
                bg.fill(screen, 0.0, scrim);
                return;
            }
            self.draw_fast_fallback_backdrop(ctx, snap);
            return;
        }

        // Built-in procedural wallpaper preset fallback (generated asynchronously at compact
        // 480×320 resolution so smooth gradients upscale identically on GPU without UI stalls)
        let wp_idx = snap
            .settings
            .wallpaper_preset_index
            .min(WALLPAPERS.len() - 1);
        self.ui_state.wallpaper_idx = wp_idx;
        if self.wallpaper_shown != Some(wp_idx) && self.wallpaper_loading != Some(wp_idx) {
            self.wallpaper_loading = Some(wp_idx);
            let render_fn = WALLPAPERS[wp_idx].render;
            let slot = self.pending_wallpaper.clone();
            let waker = ctx.waker();
            let _ = std::thread::Builder::new()
                .name("castplay-wp-gen".into())
                .spawn(move || {
                    let (w, h) = (480, 320);
                    let rgba = render_fn(w, h);
                    if let Ok(mut g) = slot.lock() {
                        *g = Some(AsyncWallpaper::Preset {
                            index: wp_idx,
                            width: w,
                            height: h,
                            rgba,
                        });
                    }
                    if let Some(w) = waker {
                        w.wake();
                    }
                });
        }
        if let Some(img) = self.wallpaper_image {
            let screen = ctx.screen.expand(64.0);
            ctx.background()
                .image(screen, 0.0, img, rect(0.0, 0.0, 1.0, 1.0), Color::WHITE);
        } else {
            self.draw_fast_fallback_backdrop(ctx, snap);
        }
    }

    fn process_ui_commands(&mut self, ctx: &mut Context) -> bool {
        for cmd in self.coord.drain_ui_commands() {
            match cmd {
                UiCommand::ShowWindow => {
                    self.show_main_window(ctx);
                }
                UiCommand::HideWindow => {
                    self.hide_main_window(ctx);
                }
                UiCommand::ResizeLogical(w, h) => {
                    ctx.resize_window(w, h);
                    if let Some(cap) = &self.capture {
                        cap.notify_moved();
                    }
                }
                UiCommand::SetAlwaysOnTop(on) => {
                    ctx.set_always_on_top(on);
                }
                UiCommand::SetFullscreen(on) => {
                    ctx.set_fullscreen(on);
                }
                UiCommand::ApplyPhysicalBounds(b) => {
                    self.bounds_morph = None;
                    self.programmatic_resize = true;
                    apply_physical_bounds_win32(self.hwnd_raw, &b);
                    self.programmatic_resize = false;
                    if let Some(cap) = &self.capture {
                        cap.notify_moved();
                    }
                }
                UiCommand::AnimateBounds(target) => {
                    let animate = self.coord.snapshot().settings.enable_animations;
                    if animate && self.window_visible && self.hwnd_raw != 0 {
                        if let Some(cur) = query_outer_bounds_win32(self.hwnd_raw) {
                            if cur != target {
                                self.bounds_morph = Some(BoundsMorph {
                                    from: cur,
                                    to: target,
                                    spring: Spring::new(0.0),
                                });
                                ctx.request_repaint();
                            }
                        } else {
                            self.programmatic_resize = true;
                            apply_physical_bounds_win32(self.hwnd_raw, &target);
                            self.programmatic_resize = false;
                        }
                    } else {
                        self.bounds_morph = None;
                        self.programmatic_resize = true;
                        apply_physical_bounds_win32(self.hwnd_raw, &target);
                        self.programmatic_resize = false;
                        if let Some(cap) = &self.capture {
                            cap.notify_moved();
                        }
                    }
                }
                UiCommand::AttachVideo {
                    video_hwnd,
                    is_fullscreen,
                    show_immediately,
                } => {
                    if self.hwnd_raw != 0 {
                        let attached = self.coord.video_host.attach(
                            self.hwnd_raw,
                            video_hwnd,
                            services::native_window::STREAM_TOPBAR_LOGICAL_PX,
                            is_fullscreen,
                            show_immediately,
                        );
                        if attached {
                            self.coord.on_video_attached();
                        }
                    }
                }
                UiCommand::SyncVideoLayout { is_fullscreen, mode } => {
                    if self.hwnd_raw != 0 {
                        self.coord
                            .video_host
                            .update_layout(self.hwnd_raw, is_fullscreen, mode);
                    }
                }
                UiCommand::Toast(ev) => {
                    let icon = match ev.kind.as_str() {
                        "success" => Some(Icon::Check),
                        "error" => Some(Icon::Warning),
                        _ => Some(Icon::Info),
                    };
                    ctx.toast(icon, ev.message);
                    if let Some(tab_name) = ev.action_tab {
                        if tab_name == "system" {
                            let next_tab = GearTabId::from_name(&tab_name);
                            self.ui_state.active_tab = next_tab;
                            self.coord.set_last_settings_tab(next_tab.as_name());
                        }
                    }
                }
                UiCommand::CopyText(s) => {
                    ctx.copy_text(s);
                }
                UiCommand::OpenUrl(url) => {
                    ctx.host_commands
                        .push(rust_glass::context::HostCommand::OpenUrl(url));
                }
                UiCommand::FinalizeUpdateAndExit(prepared) => {
                    // Drop capture, NativeTray icon, and Single-Instance Mutex BEFORE spawning
                    // the updated binary so zero ghost tray icons or mutex locks remain!
                    self.teardown_shell_resources();
                    if let Err(err) = services::updater::spawn_prepared_relaunch(&prepared) {
                        eprintln!("CastPlay relaunch failed: {err}");
                    }
                    ctx.close_window();
                    return true;
                }
                UiCommand::ExitApp => {
                    self.teardown_shell_resources();
                    ctx.close_window();
                    return true;
                }
            }
        }
        false
    }

    fn poll_tray(&mut self, ctx: &mut Context, snap: &models::AppStateSnapshot) {
        let actions = {
            let Some(tray) = &mut self.tray else { return };
            let tooltip = self.coord.tray_tooltip();
            tray.update_status(
                &tooltip,
                snap.is_running,
                snap.stream_muted,
                snap.effective_language == "en",
            );
            tray.poll_actions()
        };

        for action in actions {
            match action {
                TrayAction::ShowMain => {
                    self.show_main_window(ctx);
                }
                TrayAction::ToggleReceiver => {
                    let c = self.coord.clone();
                    self.coord.spawn_bg(async move {
                        let _ = c.toggle_receiver().await;
                    });
                }
                TrayAction::ToggleMute => {
                    self.coord.toggle_stream_mute();
                }
                TrayAction::SetVolume(vol) => {
                    self.coord.set_stream_volume(vol, true);
                }
                TrayAction::OpenSettings => {
                    self.show_main_window(ctx);
                    self.ui_state.gear_open = true;
                    self.coord.set_display_overlay_open(true);
                    ctx.request_repaint();
                }
                TrayAction::ExitApp => {
                    self.coord.shutdown_and_exit();
                }
            }
        }
    }
}

impl App for CastPlayNativeApp {
    fn window_created(&mut self, window: &winit::window::Window) {
        #[cfg(windows)]
        {
            use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
            if let Ok(handle) = window.window_handle() {
                if let RawWindowHandle::Win32(h) = handle.as_raw() {
                    self.hwnd_raw = h.hwnd.get();
                    let dark = self.coord.is_effective_dark_mode();
                    self.last_chrome_dark = Some(dark);
                    desktop_capture::apply_window_chrome_theme(self.hwnd_raw, dark);
                }
            }
        }
    }

    fn window_moved(&mut self, _pos: (i32, i32)) {
        if let Some(cap) = &self.capture {
            cap.notify_moved();
        }
        self.bounds_dirty = true;
    }

    fn window_resized(&mut self, size: (u32, u32)) {
        if let Some(cap) = &self.capture {
            cap.notify_moved();
        }
        // Immediately synchronize Direct3D11 video layout during Stream Mode resize (BUG-03)
        if self.hwnd_raw != 0 && self.coord.video_host.has_embedded_video() {
            self.coord.video_host.update_layout(
                self.hwnd_raw,
                self.coord.is_stream_fullscreen(),
                self.coord.current_video_layer_mode(),
            );
        }
        // Remember user-resized Home / Settings dimensions so opening/closing Settings
        // never snaps back over their custom window size (BUG-05)
        if !self.programmatic_resize
            && self.morph_anchor_center.is_none()
            && self.bounds_morph.is_none()
            && !self.prev_stream_visible
            && size.0 >= 320
            && size.1 >= 240
        {
            let scale = query_window_dpi_scale(self.hwnd_raw)
                .unwrap_or(self.last_ppp)
                .max(0.5);
            self.last_ppp = scale;
            let lw = (size.0 as f32 / scale).max(420.0);
            let lh = (size.1 as f32 / scale).max(480.0);
            if self.ui_state.gear_open && self.ui_state.is_expanded_size {
                self.ui_state.settings_logical_size = (lw, lh);
            } else if !self.ui_state.gear_open && !self.ui_state.is_expanded_size {
                self.ui_state.home_logical_size = (lw, lh);
            }
        }
        if !self.programmatic_resize {
            if let Some(bounds) = query_outer_bounds_win32(self.hwnd_raw) {
                self.coord.schedule_persist_window_bounds(bounds);
            }
        }
    }

    fn animate_window(&mut self, dt: f32) -> bool {
        if !self.window_visible || self.hwnd_raw == 0 {
            self.morph_anchor_center = None;
            self.bounds_morph = None;
            return false;
        }

        let animations_on = self.coord.snapshot().settings.enable_animations;

        // 1) Smooth Stream Mode expand / collapse bounds animation
        if let Some(mut bm) = self.bounds_morph.take() {
            if !animations_on {
                self.programmatic_resize = true;
                apply_physical_bounds_win32(self.hwnd_raw, &bm.to);
                self.programmatic_resize = false;
                if let Some(cap) = &self.capture {
                    cap.notify_moved();
                }
                if self.coord.video_host.has_embedded_video() {
                    self.coord.video_host.update_layout(
                        self.hwnd_raw,
                        self.coord.is_stream_fullscreen(),
                        self.coord.current_video_layer_mode(),
                    );
                }
                return false;
            }
            let moving = bm
                .spring
                .step_within(1.0, Tuning::new(0.28, 0.94), dt, 0.0015);
            let t = bm.spring.value.clamp(0.0, 1.0);
            let cur = if moving {
                lerp_window_bounds(&bm.from, &bm.to, t)
            } else {
                bm.to.clone()
            };
            self.programmatic_resize = true;
            apply_physical_bounds_win32(self.hwnd_raw, &cur);
            self.programmatic_resize = false;
            if self.coord.video_host.has_embedded_video() {
                self.coord.video_host.update_layout(
                    self.hwnd_raw,
                    self.coord.is_stream_fullscreen(),
                    self.coord.current_video_layer_mode(),
                );
            }
            if moving {
                self.bounds_morph = Some(bm);
                return true;
            } else {
                if let Some(cap) = &self.capture {
                    cap.notify_moved();
                }
                return false;
            }
        }

        if self.prev_stream_visible {
            self.morph_anchor_center = None;
            return false;
        }

        let target = if self.ui_state.gear_open { 1.0 } else { 0.0 };
        let at_rest = self.morph_anchor_center.is_none()
            && (self.ui_state.gear_morph.value - target).abs() <= 0.001
            && self.ui_state.gear_morph.velocity.abs() <= 0.001;
        if at_rest {
            return false;
        }

        // Capture the window's exact center & starting dimension once when a transition begins
        // (supports reversing cleanly mid-flight if the user clicks Gear / Back rapidly!).
        if self.morph_anchor_center.is_none() {
            if let Some(cur) = query_outer_bounds_win32(self.hwnd_raw) {
                let cx = cur.x + (cur.width as i32) / 2;
                let cy = cur.y + (cur.height as i32) / 2;
                self.morph_anchor_center = Some((cx, cy));
                let scale = self.last_ppp.max(0.5);
                let cur_logical = (
                    (cur.width as f32 / scale).max(420.0),
                    (cur.height as f32 / scale).max(480.0),
                );
                if self.ui_state.gear_open {
                    self.ui_state.home_logical_size = cur_logical;
                } else {
                    self.ui_state.settings_logical_size = cur_logical;
                }
            }
        }

        // If user disabled program animations, snap cleanly to the final centered size in 1 step!
        if !animations_on {
            if let Some((cx, cy)) = self.morph_anchor_center.take() {
                let b = clamp_bounds_to_monitor(
                    self.hwnd_raw,
                    interpolate_window_bounds(
                        (cx, cy),
                        self.ui_state.home_logical_size,
                        self.ui_state.settings_logical_size,
                        target,
                        self.last_ppp,
                    ),
                );
                self.programmatic_resize = true;
                apply_physical_bounds_win32(self.hwnd_raw, &b);
                self.programmatic_resize = false;
            }
            self.ui_state.gear_morph = Spring::new(target);
            self.ui_state.is_expanded_size = self.ui_state.gear_open;
            if let Some(cap) = &self.capture {
                cap.notify_moved();
            }
            return false;
        }

        // Silky critically-damped Apple macOS/iOS spring (fast, fluid, zero awkward wobble!)
        let tuning = if self.ui_state.gear_open {
            Tuning::new(0.28, 0.94)
        } else {
            Tuning::new(0.26, 0.96)
        };
        let moving = self
            .ui_state
            .gear_morph
            .step_within(target, tuning, dt, 0.0015);
        let t = self.ui_state.gear_morph.value.clamp(0.0, 1.0);

        if let Some((cx, cy)) = self.morph_anchor_center {
            let b = clamp_bounds_to_monitor(
                self.hwnd_raw,
                interpolate_window_bounds(
                    (cx, cy),
                    self.ui_state.home_logical_size,
                    self.ui_state.settings_logical_size,
                    t,
                    self.last_ppp,
                ),
            );
            self.programmatic_resize = true;
            apply_physical_bounds_win32(self.hwnd_raw, &b);
            self.programmatic_resize = false;
        }

        if !moving {
            self.ui_state.gear_morph = Spring::new(target);
            self.ui_state.is_expanded_size = self.ui_state.gear_open;
            self.morph_anchor_center = None;
            if let Some(cap) = &self.capture {
                cap.notify_moved();
            }
            if !self.ui_state.gear_open {
                if let Some(bounds) = query_outer_bounds_win32(self.hwnd_raw) {
                    self.coord.schedule_persist_window_bounds(bounds);
                }
            }
            false
        } else {
            self.ui_state.is_expanded_size = t > 0.5;
            true
        }
    }

    fn setup(&mut self, ctx: &mut Context) {
        let snap = self.coord.snapshot();
        ctx.theme.dark = snap.effective_dark_mode;
        ctx.clear_color = if snap.effective_dark_mode {
            Color::rgb(0.08, 0.11, 0.16)
        } else {
            Color::rgb(0.91, 0.96, 0.93)
        };

        // Upload real embedded CastPlay logo into GPU texture
        if let Some((w, h, rgba)) = ui::load_castplay_logo_rgba() {
            self.ui_state.logo_image = Some(ctx.add_image(w, h, rgba));
        }

        // Restore persisted main window bounds BEFORE first GPU render/present so swapchain
        // configures once at the final window dimensions with zero cold-boot resize flash.
        if let Some(saved) = snap.settings.main_window_bounds.as_ref() {
            let monitors = services::native_window::enumerate_monitors();
            if let Some(valid) = services::native_window::validate_or_center_bounds(
                Some(saved),
                &monitors,
                "",
                COMPACT_SIZE.0 as u32,
                COMPACT_SIZE.1 as u32,
            ) {
                self.programmatic_resize = true;
                apply_physical_bounds_win32(self.hwnd_raw, &valid);
                self.programmatic_resize = false;
                let dpi = services::native_window::get_window_dpi_scale(self.hwnd_raw) as f32;
                let scale = dpi.max(0.5);
                self.last_ppp = scale;
                self.ui_state.home_logical_size = (
                    (valid.width as f32 / scale).max(420.0),
                    (valid.height as f32 / scale).max(480.0),
                );
            }
        }

        if query_outer_bounds_win32(self.hwnd_raw).is_some() {
            let dpi = services::native_window::get_window_dpi_scale(self.hwnd_raw) as f32;
            self.last_ppp = dpi.max(0.5);
        }

        // Restore remembered Settings tab & category section from settings.json
        self.ui_state.active_tab = GearTabId::from_name(&snap.settings.last_settings_tab);
        self.ui_state.settings_section =
            ui::SettingsSection::from_name(&snap.settings.last_settings_section);
        // Apply initial animation & glass settings BEFORE cold-boot window reveal so
        // the Open animation & glass mode are honored from frame 1!
        ctx.window_animations_enabled = snap.settings.enable_animations;
        ctx.theme.glass_enabled = snap.settings.enable_glass_effect;
        ctx.theme.reduce_motion = !snap.settings.enable_animations;

        // Initialize Native Windows System Tray INSIDE winit's active Win32 EventLoop (resumed/setup)
        // so Shell_NotifyIconW registers reliably on Windows 10/11 — localized immediately!
        let is_en = snap.effective_language == "en";
        match NativeTray::create(is_en) {
            Ok(mut t) => {
                let tooltip = self.coord.tray_tooltip();
                t.update_status(&tooltip, snap.is_running, snap.stream_muted, is_en);
                let reg = t.is_registered_in_shell();
                self.coord.log_event(
                    "TRAY",
                    &format!("Native Windows System Tray initialized (shell_registered={reg})"),
                );
                self.tray = Some(t);
            }
            Err(e) => {
                self.coord
                    .log_event("TRAY", &format!("System Tray init failed: {e}"));
            }
        }

        if let Some(waker) = ctx.waker() {
            self.coord.bind_window(self.hwnd_raw, waker.clone());
            if let Some(tray) = &mut self.tray {
                tray.start_event_bridge(waker.clone());
            }
            if self.hwnd_raw != 0 {
                self.capture = Some(DesktopCapture::start(
                    self.hwnd_raw,
                    waker,
                    snap.settings.enable_glass_effect && snap.settings.live_desktop_refraction,
                    !self.start_minimized,
                ));
            }
        }

        if self.start_minimized {
            self.coord.log_event(
                "APP",
                "Started with --minimized flag: hiding main window directly to System Tray",
            );
        }

        // Launch non-blocking startup diagnostics, optional auto-start, and deferred update check
        self.coord.start_startup_tasks();
    }

    fn update(&mut self, ctx: &mut Context, _info: &FrameInfo) {
        if self.process_ui_commands(ctx) {
            return;
        }

        let snap = self.coord.snapshot();

        // Drain native Windows System Tray actions (woken on demand by event-driven callbacks!)
        self.poll_tray(ctx, &snap);

        // If hidden to System Tray, skip backdrop capture & UI layout completely (0% idle GPU!)
        if !self.window_visible {
            if let Some(cap) = &self.capture {
                cap.set_window_visible(false);
            }
            return;
        }

        self.last_ppp = ctx.pixels_per_point.max(0.5);
        if self.bounds_dirty {
            let now = Instant::now();
            if now.saturating_duration_since(self.last_bounds_persist_schedule)
                >= Duration::from_millis(160)
            {
                self.bounds_dirty = false;
                self.last_bounds_persist_schedule = now;
                if let Some(bounds) = query_outer_bounds_win32(self.hwnd_raw) {
                    self.coord.schedule_persist_window_bounds(bounds);
                }
            } else {
                ctx.request_repaint_after(Duration::from_millis(170));
            }
        }
        let disp = self.coord.display_snapshot();
        let is_en = snap.effective_language == "en";

        // Auto-close Settings only on fresh transition into Stream Mode (never while Settings is open)
        if disp.visible && !self.prev_stream_visible {
            self.ui_state.gear_open = false;
            self.ui_state.disconnect_confirm_open = false;
            self.ui_state.disconnect_modal_animating = false;
        } else if !disp.visible {
            self.ui_state.disconnect_confirm_open = false;
            self.ui_state.disconnect_modal_animating = false;
        }
        self.prev_stream_visible = disp.visible;

        let disconnect_overlay =
            self.ui_state.disconnect_confirm_open || self.ui_state.disconnect_modal_animating;
        let in_stream_mode = disp.visible;
        let is_fullscreen =
            in_stream_mode && disp.display_mode == DisplayMode::FullScreen && !self.ui_state.gear_open;
        ctx.window_corner_radius = if is_fullscreen {
            0.0
        } else {
            desktop_capture::WINDOW_CORNER_RADIUS_LOGICAL
        };
        let in_live_video = in_stream_mode
            && !self.ui_state.gear_open
            && !disconnect_overlay
            && !disp.is_paused
            && disp.has_video;

        // Keep Direct3D11 child video HWND synchronized cleanly with window resize / overlay state
        // (including while Disconnect Modal is playing its closing animation, BUG-04)
        self.coord.set_display_gear_open(self.ui_state.gear_open);
        self.coord
            .set_display_overlay_open(self.ui_state.gear_open || disconnect_overlay);
        if in_stream_mode && self.coord.video_host.has_embedded_video() && self.hwnd_raw != 0 {
            self.coord.video_host.update_layout(
                self.hwnd_raw,
                disp.display_mode == DisplayMode::FullScreen,
                self.coord.current_video_layer_mode(),
            );
        }

        // Keep Stream Mode toasts strictly inside y=4..40 so Direct3D11 video at y>=44 NEVER clips them!
        ctx.toast_compact_topbar = in_live_video;

        // Handle keyboard shortcuts (`M`, `Space`/`P`, `S`, `Esc`)
        stream_view::handle_stream_shortcuts(ctx, &self.coord, &mut self.ui_state, &disp);

        self.apply_glass_material(ctx, &snap);
        self.sync_and_draw_backdrop(ctx, &snap, in_live_video);

        // Synchronized smooth spring expand/shrink (`Home ↔ Settings`) is stepped inside
        // `App::animate_window()` right before swapchain configure so every frame renders
        // at the exact OS window dimensions with zero black edge or double-render!
        if self.bounds_morph.is_some() {
            ctx.request_repaint();
        }
        if in_stream_mode {
            self.morph_anchor_center = None;
            self.ui_state.gear_morph = Spring::new(if self.ui_state.gear_open { 1.0 } else { 0.0 });
        } else {
            let morph_target = if self.ui_state.gear_open { 1.0 } else { 0.0 };
            if (self.ui_state.gear_morph.value - morph_target).abs() > 0.001
                || self.morph_anchor_center.is_some()
            {
                ctx.request_repaint();
            }
        }

        // Render active view matching CastPlay Native Rust layout (with silky crossfade morph!)
        let morph_val = self.ui_state.gear_morph.value.clamp(0.0, 1.0);
        let mut start_manual_drag = false;
        if in_stream_mode {
            if self.ui_state.gear_open {
                stream_view::draw_settings_overlay(
                    ctx,
                    &self.coord,
                    &mut self.ui_state,
                    &snap,
                    true,
                );
                home::draw_standard_titlebar(
                    ctx,
                    &self.coord,
                    &mut self.ui_state,
                    &snap,
                    true,
                    is_en,
                    || {
                        start_manual_drag = true;
                    },
                );
            } else {
                stream_view::draw_stream_canvas(ctx, &self.coord, &mut self.ui_state, &disp);
                // Re-sync overlay state right after modal step so video returns the exact frame
                // the closing animation finishes (BUG-04).
                let still_overlay = self.ui_state.gear_open
                    || self.ui_state.disconnect_confirm_open
                    || self.ui_state.disconnect_modal_animating;
                self.coord.set_display_overlay_open(still_overlay);
                if !is_fullscreen {
                    stream_view::draw_stream_topbar(
                        ctx,
                        &self.coord,
                        &mut self.ui_state,
                        &snap,
                        &disp,
                        || {
                            start_manual_drag = true;
                        },
                    );
                }
            }
        } else {
            // Draw Home Power Orb receding smoothly underneath while Settings Liquid Glass Bubble blooms!
            if morph_val < 0.65 {
                home::draw_home_stage(ctx, &self.coord, &mut self.ui_state, &snap, morph_val);
            }
            if self.ui_state.gear_open || morph_val > 0.02 {
                stream_view::draw_settings_overlay(
                    ctx,
                    &self.coord,
                    &mut self.ui_state,
                    &snap,
                    false,
                );
            }
            home::draw_standard_titlebar(
                ctx,
                &self.coord,
                &mut self.ui_state,
                &snap,
                false,
                is_en,
                || {
                    start_manual_drag = true;
                },
            );
        }

        // Smooth non-modal window dragging (works across ALL monitors, negative coords, and mixed DPI
        // without entering Win32's modal WM_SYSCOMMAND loop!).
        if start_manual_drag && !is_fullscreen && self.manual_resize.is_none() {
            if let (Some((cx, cy)), Some(bounds)) = (
                query_cursor_screen_pos(),
                query_outer_bounds_win32(self.hwnd_raw),
            ) {
                let fx = ((cx - bounds.x) as f32 / bounds.width.max(1) as f32).clamp(0.0, 1.0);
                let fy = ((cy - bounds.y) as f32 / bounds.height.max(1) as f32).clamp(0.0, 1.0);
                self.manual_drag = Some(ManualWindowDrag {
                    grab_frac_x: fx,
                    grab_frac_y: fy,
                    last_pos: (bounds.x, bounds.y),
                });
                self.pending_bg_drag_origin = None;
                if let Some(c) = &self.capture {
                    c.notify_moved();
                }
                ctx.request_repaint();
            } else {
                ctx.drag_window();
            }
        }

        if let Some(mut drag) = self.manual_drag.take() {
            if is_fullscreen || !is_left_mouse_button_down() {
                if let Some(bounds) = query_outer_bounds_win32(self.hwnd_raw) {
                    self.coord.schedule_persist_window_bounds(bounds);
                }
            } else {
                if let (Some((cx, cy)), Some(cur)) = (
                    query_cursor_screen_pos(),
                    query_outer_bounds_win32(self.hwnd_raw),
                ) {
                    let nx = cx - (cur.width as f32 * drag.grab_frac_x).round() as i32;
                    let ny = cy - (cur.height as f32 * drag.grab_frac_y).round() as i32;
                    if (nx, ny) != drag.last_pos {
                        drag.last_pos = (nx, ny);
                        apply_physical_pos_win32(self.hwnd_raw, nx, ny);
                        if let Some(c) = &self.capture {
                            c.notify_moved();
                        }
                    }
                }
                self.manual_drag = Some(drag);
                ctx.request_repaint();
            }
            self.pending_bg_drag_origin = None;
        } else if let Some(mut drag) = self.manual_resize.take() {
            if is_fullscreen || !is_left_mouse_button_down() {
                if let Some(bounds) = query_outer_bounds_win32(self.hwnd_raw) {
                    let scale = self.last_ppp.max(0.5);
                    if !in_stream_mode && bounds.width >= 320 && bounds.height >= 240 {
                        let lw = (bounds.width as f32 / scale).max(420.0);
                        let lh = (bounds.height as f32 / scale).max(480.0);
                        if self.ui_state.gear_open {
                            self.ui_state.settings_logical_size = (lw, lh);
                        } else {
                            self.ui_state.home_logical_size = (lw, lh);
                        }
                    }
                    self.coord.schedule_persist_window_bounds(bounds);
                }
            } else {
                ctx.cursor = cursor_for_resize_edge(drag.edge);
                if let Some((cx, cy)) = query_cursor_screen_pos() {
                    let scale = self.last_ppp.max(0.5);
                    let min_w = (420.0 * scale).round() as i32;
                    let min_h = (480.0 * scale).round() as i32;
                    let next = compute_resized_bounds(
                        drag.edge,
                        &drag.start_bounds,
                        cx - drag.start_cursor.0,
                        cy - drag.start_cursor.1,
                        min_w,
                        min_h,
                    );
                    if next != drag.last_applied {
                        drag.last_applied = next.clone();
                        self.programmatic_resize = true;
                        apply_physical_bounds_win32(self.hwnd_raw, &next);
                        self.programmatic_resize = false;
                        if let Some(c) = &self.capture {
                            c.notify_moved();
                        }
                    }
                }
                self.manual_resize = Some(drag);
                ctx.request_repaint();
            }
            self.pending_bg_drag_origin = None;
        } else if !is_fullscreen && !ctx.any_active() && !ctx.any_popup_open() {
            if let Some(pointer) = ctx.input.pointer {
                if let Some(edge) = detect_resize_edge(pointer, ctx.screen) {
                    self.pending_bg_drag_origin = None;
                    ctx.cursor = cursor_for_resize_edge(edge);
                    if ctx.input.pressed {
                        if let (Some(cursor_pos), Some(bounds)) =
                            (query_cursor_screen_pos(), query_outer_bounds_win32(self.hwnd_raw))
                        {
                            self.manual_resize = Some(ManualResizeDrag {
                                edge,
                                start_cursor: cursor_pos,
                                start_bounds: bounds.clone(),
                                last_applied: bounds,
                            });
                            ctx.request_repaint();
                        } else {
                            ctx.drag_resize_window(edge);
                        }
                        if let Some(c) = &self.capture {
                            c.notify_moved();
                        }
                    }
                } else if !in_stream_mode && !self.ui_state.gear_open {
                    if ctx.input.pressed && ctx.screen.contains(pointer) && pointer.y > 48.0 {
                        self.pending_bg_drag_origin = Some(pointer);
                    } else if ctx.input.down {
                        if let Some(origin) = self.pending_bg_drag_origin {
                            if (pointer - origin).length() >= 5.0 {
                                self.pending_bg_drag_origin = None;
                                if let (Some((cx, cy)), Some(bounds)) = (
                                    query_cursor_screen_pos(),
                                    query_outer_bounds_win32(self.hwnd_raw),
                                ) {
                                    let fx = ((cx - bounds.x) as f32 / bounds.width.max(1) as f32)
                                        .clamp(0.0, 1.0);
                                    let fy = ((cy - bounds.y) as f32 / bounds.height.max(1) as f32)
                                        .clamp(0.0, 1.0);
                                    self.manual_drag = Some(ManualWindowDrag {
                                        grab_frac_x: fx,
                                        grab_frac_y: fy,
                                        last_pos: (bounds.x, bounds.y),
                                    });
                                    ctx.request_repaint();
                                } else {
                                    ctx.drag_window();
                                }
                                if let Some(c) = &self.capture {
                                    c.notify_moved();
                                }
                            }
                        }
                    } else {
                        self.pending_bg_drag_origin = None;
                    }
                } else {
                    self.pending_bg_drag_origin = None;
                }
            } else {
                self.pending_bg_drag_origin = None;
            }
        } else {
            self.pending_bg_drag_origin = None;
        }
    }

    fn file_dropped(&mut self, _ctx: &mut Context, path: &std::path::Path) {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();
        if matches!(ext.as_str(), "png" | "jpg" | "jpeg") {
            let p = path.to_string_lossy().to_string();
            let is_en = self.coord.effective_language() == "en";
            let c = self.coord.clone();
            std::thread::spawn(move || match ui::load_custom_wallpaper_rgba(&p, is_en) {
                Ok(_) => c.set_custom_wallpaper_path(p),
                Err(err) => c.emit_toast(err, "error", None),
            });
        }
    }

    fn close_requested(&mut self, ctx: &mut Context) -> bool {
        // Clicking native close (Alt+F4 or taskbar close) cleanly shuts down UxPlay, Tray & exits
        self.coord.shutdown_and_exit();
        self.teardown_shell_resources();
        ctx.close_window();
        true
    }
}

/// Computes normalized UV coordinates inside a cached full-monitor desktop texture covering
/// `[tex_origin_x .. tex_origin_x + tex_span_w, tex_origin_y .. tex_origin_y + tex_span_h]`
/// that align 1:1 with the window's live physical client rect expanded by `pad_px`.
#[allow(clippy::too_many_arguments)]
fn compute_desktop_backdrop_uv(
    tex_origin_x: i32,
    tex_origin_y: i32,
    tex_span_w: u32,
    tex_span_h: u32,
    client_x: i32,
    client_y: i32,
    client_w: i32,
    client_h: i32,
    pad_px: i32,
) -> Rect {
    let sw = tex_span_w.max(1) as f32;
    let sh = tex_span_h.max(1) as f32;
    let x0 = (client_x - pad_px - tex_origin_x) as f32;
    let y0 = (client_y - pad_px - tex_origin_y) as f32;
    let w = (client_w + pad_px * 2).max(1) as f32;
    let h = (client_h + pad_px * 2).max(1) as f32;
    rect(x0 / sw, y0 / sh, w / sw, h / sh)
}

/// Linearly interpolates two physical [`WindowBounds`] rectangles (used for smooth Stream expand/collapse).
fn lerp_window_bounds(from: &WindowBounds, to: &WindowBounds, t: f32) -> WindowBounds {
    let k = t.clamp(0.0, 1.0);
    let lx = from.x as f32 + (to.x - from.x) as f32 * k;
    let ly = from.y as f32 + (to.y - from.y) as f32 * k;
    let lw = from.width as f32 + (to.width as f32 - from.width as f32) * k;
    let lh = from.height as f32 + (to.height as f32 - from.height as f32) * k;
    WindowBounds {
        x: lx.round() as i32,
        y: ly.round() as i32,
        width: lw.round().max(320.0) as u32,
        height: lh.round().max(240.0) as u32,
    }
}

/// Interpolates centered physical [`WindowBounds`] smoothly between `home_logical` (`t = 0.0`)
/// and `settings_logical` (`t = 1.0`) around `anchor_center`.
fn interpolate_window_bounds(
    anchor_center: (i32, i32),
    home_logical: (f32, f32),
    settings_logical: (f32, f32),
    t: f32,
    ppp: f32,
) -> WindowBounds {
    let k = t.clamp(0.0, 1.0);
    let scale = ppp.max(0.5);
    let lw = home_logical.0 + (settings_logical.0 - home_logical.0) * k;
    let lh = home_logical.1 + (settings_logical.1 - home_logical.1) * k;
    let pw = (lw * scale).round().max(320.0) as u32;
    let ph = (lh * scale).round().max(320.0) as u32;
    WindowBounds {
        x: anchor_center.0 - (pw as i32) / 2,
        y: anchor_center.1 - (ph as i32) / 2,
        width: pw,
        height: ph,
    }
}

/// Computes new physical [`WindowBounds`] for an 8-way non-modal resize drag with minimum-size clamping.
fn compute_resized_bounds(
    edge: ResizeEdge,
    start: &WindowBounds,
    dx: i32,
    dy: i32,
    min_w: i32,
    min_h: i32,
) -> WindowBounds {
    let mut left = start.x;
    let mut top = start.y;
    let mut right = start.x + start.width as i32;
    let mut bottom = start.y + start.height as i32;
    let min_w = min_w.max(120);
    let min_h = min_h.max(120);

    match edge {
        ResizeEdge::West | ResizeEdge::NorthWest | ResizeEdge::SouthWest => {
            left = (start.x + dx).min(right - min_w);
        }
        ResizeEdge::East | ResizeEdge::NorthEast | ResizeEdge::SouthEast => {
            right = (right + dx).max(left + min_w);
        }
        ResizeEdge::North | ResizeEdge::South => {}
    }
    match edge {
        ResizeEdge::North | ResizeEdge::NorthWest | ResizeEdge::NorthEast => {
            top = (start.y + dy).min(bottom - min_h);
        }
        ResizeEdge::South | ResizeEdge::SouthWest | ResizeEdge::SouthEast => {
            bottom = (bottom + dy).max(top + min_h);
        }
        ResizeEdge::East | ResizeEdge::West => {}
    }

    WindowBounds {
        x: left,
        y: top,
        width: (right - left).max(min_w) as u32,
        height: (bottom - top).max(min_h) as u32,
    }
}

#[cfg(windows)]
fn query_cursor_screen_pos() -> Option<(i32, i32)> {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
    unsafe {
        let mut pt = POINT::default();
        if GetCursorPos(&mut pt).is_ok() {
            Some((pt.x, pt.y))
        } else {
            None
        }
    }
}

#[cfg(not(windows))]
fn query_cursor_screen_pos() -> Option<(i32, i32)> {
    None
}

#[cfg(windows)]
fn is_left_mouse_button_down() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
    unsafe { (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000) != 0 }
}

#[cfg(not(windows))]
fn is_left_mouse_button_down() -> bool {
    false
}

#[cfg(windows)]
fn query_window_dpi_scale(hwnd_raw: isize) -> Option<f32> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::HiDpi::GetDpiForWindow;
    if hwnd_raw == 0 {
        return None;
    }
    let dpi = unsafe { GetDpiForWindow(HWND(hwnd_raw as *mut _)) };
    if dpi > 0 {
        Some(dpi as f32 / 96.0)
    } else {
        None
    }
}

#[cfg(not(windows))]
fn query_window_dpi_scale(_hwnd_raw: isize) -> Option<f32> {
    None
}

#[cfg(windows)]
fn clamp_bounds_to_monitor(hwnd_raw: isize, mut b: WindowBounds) -> WindowBounds {
    let mon = services::native_window::get_monitor_bounds_for_window(hwnd_raw);
    let mw = mon.width();
    let mh = mon.height();
    if mw > 0 && mh > 0 {
        let max_x = mon.right - b.width as i32;
        let max_y = mon.bottom - b.height as i32;
        b.x = b.x.clamp(mon.left, max_x.max(mon.left));
        b.y = b.y.clamp(mon.top, max_y.max(mon.top));
    }
    b
}

#[cfg(not(windows))]
fn clamp_bounds_to_monitor(_hwnd_raw: isize, b: WindowBounds) -> WindowBounds {
    b
}

#[cfg(windows)]
fn apply_physical_pos_win32(hwnd_raw: isize, x: i32, y: i32) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER,
    };
    if hwnd_raw == 0 {
        return;
    }
    unsafe {
        let _ = SetWindowPos(
            HWND(hwnd_raw as *mut _),
            None,
            x,
            y,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

#[cfg(not(windows))]
fn apply_physical_pos_win32(_hwnd_raw: isize, _x: i32, _y: i32) {}

#[cfg(windows)]
fn apply_physical_bounds_win32(hwnd_raw: isize, b: &WindowBounds) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, SWP_NOACTIVATE, SWP_NOZORDER,
    };
    if hwnd_raw == 0 || b.width < 320 || b.height < 240 {
        return;
    }
    unsafe {
        let _ = SetWindowPos(
            HWND(hwnd_raw as *mut _),
            None,
            b.x,
            b.y,
            b.width as i32,
            b.height as i32,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

#[cfg(not(windows))]
fn apply_physical_bounds_win32(_hwnd_raw: isize, _b: &WindowBounds) {}

#[cfg(windows)]
fn query_outer_bounds_win32(hwnd_raw: isize) -> Option<WindowBounds> {
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowRect, IsIconic, IsWindowVisible, IsZoomed,
    };
    if hwnd_raw == 0 {
        return None;
    }
    unsafe {
        let hwnd = HWND(hwnd_raw as *mut _);
        if !IsWindowVisible(hwnd).as_bool()
            || IsIconic(hwnd).as_bool()
            || IsZoomed(hwnd).as_bool()
        {
            return None;
        }
        let mut r = RECT::default();
        if GetWindowRect(hwnd, &mut r).is_err() {
            return None;
        }
        let w = (r.right - r.left).max(0) as u32;
        let h = (r.bottom - r.top).max(0) as u32;
        if w < 320 || h < 240 {
            return None;
        }
        Some(WindowBounds {
            x: r.left,
            y: r.top,
            width: w,
            height: h,
        })
    }
}

#[cfg(not(windows))]
fn query_outer_bounds_win32(_hwnd_raw: isize) -> Option<WindowBounds> {
    None
}

fn load_window_icon() -> Option<WindowIcon> {
    let (width, height, rgba) = ui::load_castplay_logo_rgba()?;
    Some(WindowIcon { width, height, rgba })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CliFlags {
    start_minimized: bool,
    is_relaunch: bool,
}

fn parse_cli_flags<I, S>(args: I) -> CliFlags
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut flags = CliFlags {
        start_minimized: false,
        is_relaunch: false,
    };
    for arg in args.into_iter().skip(1) {
        let s = arg.as_ref();
        if s.eq_ignore_ascii_case("--minimized") {
            flags.start_minimized = true;
        } else if s.eq_ignore_ascii_case(RELAUNCH_ARG) {
            flags.is_relaunch = true;
        }
    }
    flags
}

fn main() {
    let cli = parse_cli_flags(std::env::args());

    // Prevent duplicate CastPlay instances while permitting clean Auto-Updater relaunches
    let Some(instance_guard) = SingleInstanceGuard::acquire_app_instance(cli.is_relaunch) else {
        focus_existing_castplay_window();
        return;
    };

    // Run startup filesystem cleanup asynchronously so cold-boot window creation never blocks
    // on %TEMP% directory scans or locked file retries.
    let _ = std::thread::Builder::new()
        .name("castplay-startup-cleanup".into())
        .spawn(|| {
            services::updater::cleanup_old_binary();
            services::uxplay::cleanup_orphaned_temp_directories();
        });

    let coord = match AppCoordinator::try_new() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("CastPlay initialization error: {e}");
            std::process::exit(1);
        }
    };

    let options = Options {
        title: "CastPlay".into(),
        size: COMPACT_SIZE,
        min_size: (420.0, 480.0),
        decorations: false,
        maximizable: false,
        corner_radius: desktop_capture::WINDOW_CORNER_RADIUS_LOGICAL,
        // Use the primary High-Performance GPU driving the user's monitor (144Hz/240Hz ready);
        // idle GPU usage remains 0% because rust-glass only renders on input/animation.
        low_power: false,
        // When launched via Windows Startup Registry (`CastPlay.exe --minimized`),
        // keep the main window hidden directly in the System Tray with zero flash.
        visible: !cli.start_minimized,
        icon: load_window_icon(),
        ..Default::default()
    };

    if let Err(e) = run(
        options,
        CastPlayNativeApp::new(coord, instance_guard, cli.start_minimized),
    ) {
        eprintln!("CastPlay Native Rust error: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_minimized_and_relaunch_cli_flags() {
        assert_eq!(
            parse_cli_flags(["CastPlay.exe"]),
            CliFlags {
                start_minimized: false,
                is_relaunch: false,
            }
        );
        assert_eq!(
            parse_cli_flags(["CastPlay.exe", "--minimized"]),
            CliFlags {
                start_minimized: true,
                is_relaunch: false,
            }
        );
        assert_eq!(
            parse_cli_flags(["CastPlay.exe", "--RELAUNCH", "--MINIMIZED"]),
            CliFlags {
                start_minimized: true,
                is_relaunch: true,
            }
        );
    }

    #[test]
    fn single_instance_mutex_blocks_duplicate_until_released() {
        let name = format!("Local\\CastPlay_Test_Mutex_{}", uuid::Uuid::new_v4());
        let first = SingleInstanceGuard::acquire_named(&name, Duration::ZERO);
        assert!(first.is_some(), "first acquisition should succeed");

        let duplicate = SingleInstanceGuard::acquire_named(&name, Duration::ZERO);
        assert!(duplicate.is_none(), "second acquisition should be blocked");

        // Releasing the guard (as Auto-Updater does before relaunch) unblocks the next instance
        drop(first);
        let after_release = SingleInstanceGuard::acquire_named(&name, Duration::from_millis(200));
        assert!(after_release.is_some(), "re-acquisition after drop should succeed");
    }

    #[test]
    fn detects_all_resize_edges_corners_and_interior_accurately() {
        let screen = rect(0.0, 0.0, 820.0, 620.0);

        // 4 corners
        assert_eq!(detect_resize_edge(vec2(3.0, 3.0), screen), Some(ResizeEdge::NorthWest));
        assert_eq!(detect_resize_edge(vec2(816.0, 4.0), screen), Some(ResizeEdge::NorthEast));
        assert_eq!(detect_resize_edge(vec2(5.0, 616.0), screen), Some(ResizeEdge::SouthWest));
        assert_eq!(detect_resize_edge(vec2(815.0, 615.0), screen), Some(ResizeEdge::SouthEast));

        // 4 edges
        assert_eq!(detect_resize_edge(vec2(400.0, 3.0), screen), Some(ResizeEdge::North));
        assert_eq!(detect_resize_edge(vec2(400.0, 616.0), screen), Some(ResizeEdge::South));
        assert_eq!(detect_resize_edge(vec2(3.0, 300.0), screen), Some(ResizeEdge::West));
        assert_eq!(detect_resize_edge(vec2(816.0, 300.0), screen), Some(ResizeEdge::East));

        // Interior empty area -> None (eligible for free window drag)
        assert_eq!(detect_resize_edge(vec2(100.0, 100.0), screen), None);
        assert_eq!(detect_resize_edge(vec2(410.0, 310.0), screen), None);

        // Cursor mapping
        assert_eq!(cursor_for_resize_edge(ResizeEdge::West), rust_glass::context::Cursor::ResizeHorizontal);
        assert_eq!(cursor_for_resize_edge(ResizeEdge::North), rust_glass::context::Cursor::ResizeVertical);
        assert_eq!(cursor_for_resize_edge(ResizeEdge::NorthWest), rust_glass::context::Cursor::ResizeNwSe);
        assert_eq!(cursor_for_resize_edge(ResizeEdge::NorthEast), rust_glass::context::Cursor::ResizeNeSw);
    }

    #[test]
    fn desktop_backdrop_uv_maps_window_client_rect_one_to_one_on_monitor() {
        // 1920x1080 monitor at (0, 0), window at (480, 270) size 440x540, pad 48
        let uv = compute_desktop_backdrop_uv(0, 0, 1920, 1080, 480, 270, 440, 540, 48);
        assert!((uv.min.x - (432.0 / 1920.0)).abs() < 1e-5);
        assert!((uv.min.y - (222.0 / 1080.0)).abs() < 1e-5);
        assert!((uv.width() - (536.0 / 1920.0)).abs() < 1e-5);
        assert!((uv.height() - (636.0 / 1080.0)).abs() < 1e-5);

        // Secondary monitor shifted right at x=1920, window moved +100px right
        let uv2 = compute_desktop_backdrop_uv(1920, 0, 2560, 1440, 2120, 100, 800, 600, 48);
        assert!((uv2.min.x - (152.0 / 2560.0)).abs() < 1e-5);
        assert!((uv2.min.y - (52.0 / 1440.0)).abs() < 1e-5);
    }

    #[test]
    fn interpolates_centered_window_bounds_smoothly_between_home_and_settings() {
        let home = (440.0, 540.0);
        let settings = (820.0, 620.0);
        let anchor = (960, 540);

        let b0 = interpolate_window_bounds(anchor, home, settings, 0.0, 1.0);
        assert_eq!((b0.width, b0.height), (440, 540));
        assert_eq!(b0.x + (b0.width as i32) / 2, anchor.0);
        assert_eq!(b0.y + (b0.height as i32) / 2, anchor.1);

        let b_mid = interpolate_window_bounds(anchor, home, settings, 0.5, 1.0);
        assert_eq!((b_mid.width, b_mid.height), (630, 580));
        assert_eq!(b_mid.x + (b_mid.width as i32) / 2, anchor.0);
        assert_eq!(b_mid.y + (b_mid.height as i32) / 2, anchor.1);

        let b1 = interpolate_window_bounds(anchor, home, settings, 1.0, 1.0);
        assert_eq!((b1.width, b1.height), (820, 620));
        assert_eq!(b1.x + (b1.width as i32) / 2, anchor.0);
        assert_eq!(b1.y + (b1.height as i32) / 2, anchor.1);
    }

    #[test]
    fn computes_eight_way_manual_resize_bounds_with_min_size_clamping() {
        let start = WindowBounds {
            x: 200,
            y: 150,
            width: 600,
            height: 500,
        };
        // Drag SouthEast outward
        let se = compute_resized_bounds(ResizeEdge::SouthEast, &start, 80, 40, 420, 480);
        assert_eq!((se.x, se.y, se.width, se.height), (200, 150, 680, 540));

        // Drag NorthWest inward past minimum size -> right & bottom stay pinned, clamped to min_w/min_h
        let nw = compute_resized_bounds(ResizeEdge::NorthWest, &start, 400, 300, 420, 480);
        assert_eq!(nw.x + nw.width as i32, 800);
        assert_eq!(nw.y + nw.height as i32, 650);
        assert_eq!((nw.width, nw.height), (420, 480));
    }
}
