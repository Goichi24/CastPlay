#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[allow(dead_code)]
mod coordinator;
#[allow(dead_code)]
mod desktop_capture;
#[allow(dead_code)]
mod models;
#[allow(dead_code)]
mod services;
mod ui;
#[allow(dead_code)]
mod wallpaper;

use std::sync::Arc;

use coordinator::{AppCoordinator, UiCommand};
use desktop_capture::{DesktopCapture, CAPTURE_PAD_PX};
use models::{DisplayMode, GlassMaterialStyle, WindowBounds};
use rust_glass::app::WindowIcon;
use rust_glass::prelude::*;
use services::tray::{NativeTray, TrayAction};
use ui::{
    home, parse_hex_color, stream_view, GearTabId, UiState, COMPACT_SIZE, EXPANDED_SIZE,
};
use wallpaper::WALLPAPERS;

struct CastPlayNativeApp {
    coord: Arc<AppCoordinator>,
    ui_state: UiState,
    tray: Option<NativeTray>,
    start_minimized: bool,

    // Real behind-window Windows Desktop capture
    hwnd_raw: isize,
    capture: Option<DesktopCapture>,
    live_img: Option<ImageId>,
    live_pad_px: i32,
    live_has_frame: bool,

    // Capture-Safe / Custom PNG-JPEG Wallpaper
    wallpaper_shown: Option<usize>,
    wallpaper_image: Option<ImageId>,
    custom_wp_loaded_path: String,
    custom_wp_image: Option<ImageId>,
    custom_wp_dims: (u32, u32),

    // Track previous stream visibility for clean auto-close of Settings on new connect
    prev_stream_visible: bool,
}

impl CastPlayNativeApp {
    fn new(start_minimized: bool) -> Self {
        let coord = AppCoordinator::new();
        Self {
            coord,
            ui_state: UiState::new(),
            tray: None,
            start_minimized,
            hwnd_raw: 0,
            capture: None,
            live_img: None,
            live_pad_px: CAPTURE_PAD_PX,
            live_has_frame: false,
            wallpaper_shown: None,
            wallpaper_image: None,
            custom_wp_loaded_path: String::new(),
            custom_wp_image: None,
            custom_wp_dims: (0, 0),
            prev_stream_visible: false,
        }
    }

    fn apply_glass_material(&self, ctx: &mut Context, snap: &models::AppStateSnapshot) {
        let s = &snap.settings;
        ctx.theme.dark = snap.effective_dark_mode;
        ctx.theme.adaptive = false;
        ctx.theme.accent = parse_hex_color(&snap.effective_accent_color);

        // Seamless 0..100% glass opacity + style + tint mapping
        let op = (s.glass_opacity as f32 / 100.0).clamp(0.0, 1.0);
        let tint_norm = (s.glass_tint as f32 / 100.0).clamp(0.0, 1.0);
        let (style_blur_mul, style_tint_add, style_refract) = match s.glass_material_style {
            GlassMaterialStyle::Clear => (0.58, -0.08, 22.0),
            GlassMaterialStyle::Regular => (1.00, 0.00, 18.0),
            GlassMaterialStyle::Frosted => (1.55, 0.14, 15.0),
            GlassMaterialStyle::Tinted => (1.20, 0.24, 16.0),
        };

        ctx.theme.glass_tint = (0.12 + op * 0.42 + tint_norm * 0.28 + style_tint_add).clamp(0.05, 0.94);

        let base_blur = (1.8 + op * 14.0) * style_blur_mul;
        ctx.theme.regular.blur = base_blur.clamp(1.0, 22.0);
        ctx.theme.thick.blur = (base_blur * 1.35 + 2.0).clamp(2.0, 28.0);
        ctx.theme.clear.blur = (base_blur * 0.55).clamp(0.8, 12.0);

        ctx.theme.regular.refraction = style_refract;
        ctx.theme.thick.refraction = style_refract * 1.1;
        ctx.theme.lens.refraction = 22.0;

        // Clean crystal panels (no rainbow on static cards), while lifted iPhone BLOB & BLOB_LABELS
        // keep true optical corner chromatic dispersion + pinch + rim-wrap matching real iOS 26!
        ctx.theme.regular.dispersion = 0.0;
        ctx.theme.clear.dispersion = 0.0;
        ctx.theme.thick.dispersion = 0.0;
        ctx.theme.lens.dispersion = 0.22;
        ctx.theme.lens.corner_dispersion = 0.45;

        ctx.theme.blob = Material::BLOB;
        ctx.theme.blob.refraction = 29.0;
        ctx.theme.blob.depth = 10.0;
        ctx.theme.blob.outer_refraction = 3.5;
        ctx.theme.blob.outer_depth = 2.5;
        ctx.theme.blob.pinch = 8.5;
        ctx.theme.blob.pinch_width = 28.0;
        ctx.theme.blob.dispersion = 1.45;
        ctx.theme.blob.corner_dispersion = 0.25;
        ctx.theme.blob.saturation = 1.15;
        ctx.theme.blob.light_range = (0.0, 1.0);
        ctx.theme.blob.dark_range = (0.0, 1.0);
        ctx.theme.blob.liquidity = 0.56;

        ctx.theme.blob_labels = Material::BLOB_LABELS;
        ctx.theme.blob_labels.refraction = 32.0;
        ctx.theme.blob_labels.depth = 20.0;
        ctx.theme.blob_labels.sideways = 0.35;
        ctx.theme.blob_labels.dispersion = 0.38;
        ctx.theme.blob_labels.saturation = 1.22;
        ctx.theme.blob_labels.rim = 0.72;
        ctx.theme.blob_labels.rim_width = 0.75;
        ctx.theme.blob_labels.rim_base = 0.22;
        ctx.theme.blob_labels.dark_edge = 0.18;
        ctx.theme.blob_labels.inner_glow = 0.12;

        // Subtle ~5% crystal frost on slider/toggle droplets for sharp legibility
        ctx.theme.lens.blur = 0.4;
        ctx.theme.lens.light_range = (0.05, 1.0);
        ctx.theme.lens.dark_range = (0.04, 0.96);
        ctx.theme.lens.inner_glow = 0.14;
        ctx.theme.lens.inner_shadow = 0.04;
        ctx.theme.lens.shadow_tint = 0.0;

        ctx.theme.regular.liquidity = 0.48;
        ctx.theme.lens.liquidity = 0.50;
    }

    fn sync_and_draw_backdrop(
        &mut self,
        ctx: &mut Context,
        snap: &models::AppStateSnapshot,
        in_live_video_stream: bool,
    ) {
        // Pause DXGI desktop capture while Direct3D11 video fills the canvas so 60 FPS mirroring
        // uses 0% extra capture GPU!
        let want_live = snap.settings.live_desktop_refraction && !in_live_video_stream;

        if let Some(cap) = &self.capture {
            if cap.is_enabled() != want_live {
                cap.set_enabled(want_live);
            }
            if want_live {
                if let Some(frame) = cap.take_latest() {
                    self.live_pad_px = frame.pad_px;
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
            ctx.background()
                .fill(full, 0.0, Color::rgb(0.05, 0.06, 0.09));
            return;
        }

        let op = (snap.settings.glass_opacity as f32 / 100.0).clamp(0.0, 1.0);

        if want_live && self.live_has_frame {
            if let Some(img) = self.live_img {
                let pad_logical = self.live_pad_px as f32 / ctx.pixels_per_point.max(0.5);
                let target = ctx.screen.expand(pad_logical);
                // Base ~5% subtle frost scrim scaling smoothly with user's 0–100% transparency slider
                let scrim_alpha = 0.05 + op * 0.62;
                let scrim = if ctx.theme.dark {
                    Color::rgb(0.06, 0.08, 0.12).alpha(scrim_alpha)
                } else {
                    Color::rgb(0.95, 0.96, 0.99).alpha(scrim_alpha)
                };
                let mut bg = ctx.background();
                bg.image(target, 0.0, img, rect(0.0, 0.0, 1.0, 1.0), Color::WHITE);
                bg.fill(target, 0.0, scrim);
                return;
            }
        }

        // Custom uploaded PNG / JPEG background wallpaper (with aspect-fill cover crop!)
        let custom_path = snap.settings.custom_wallpaper_path.trim();
        if !custom_path.is_empty() {
            if self.custom_wp_loaded_path != custom_path {
                if let Some(old) = self.custom_wp_image.take() {
                    ctx.remove_image(old);
                }
                match ui::load_custom_wallpaper_rgba(custom_path) {
                    Ok((w, h, rgba)) => {
                        self.custom_wp_image = Some(ctx.add_image(w, h, rgba));
                        self.custom_wp_dims = (w, h);
                        self.custom_wp_loaded_path = custom_path.to_string();
                    }
                    Err(_) => {
                        self.custom_wp_loaded_path = custom_path.to_string();
                        self.custom_wp_dims = (0, 0);
                    }
                }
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
        }

        // Built-in procedural wallpaper preset fallback
        let wp_idx = snap
            .settings
            .wallpaper_preset_index
            .min(WALLPAPERS.len() - 1);
        self.ui_state.wallpaper_idx = wp_idx;
        if self.wallpaper_shown != Some(wp_idx) {
            if let Some(old) = self.wallpaper_image.take() {
                ctx.remove_image(old);
            }
            let preset = &WALLPAPERS[wp_idx];
            let (w, h) = (1200, 800);
            let pixels = (preset.render)(w, h);
            self.wallpaper_image = Some(ctx.add_image(w, h, pixels));
            self.wallpaper_shown = Some(wp_idx);
        }
        if let Some(img) = self.wallpaper_image {
            let screen = ctx.screen.expand(64.0);
            ctx.background()
                .image(screen, 0.0, img, rect(0.0, 0.0, 1.0, 1.0), Color::WHITE);
        }
    }

    fn process_ui_commands(&mut self, ctx: &mut Context) {
        for cmd in self.coord.drain_ui_commands() {
            match cmd {
                UiCommand::ShowWindow => {
                    ctx.show_window();
                    if let Some(cap) = &self.capture {
                        cap.notify_moved();
                    }
                }
                UiCommand::HideWindow => {
                    ctx.hide_window();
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
                    apply_physical_bounds_win32(self.hwnd_raw, &b);
                    if let Some(cap) = &self.capture {
                        cap.notify_moved();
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
                            44,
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
                            self.ui_state.active_tab = GearTabId::from_name(&tab_name);
                        }
                    }
                }
                UiCommand::ExitApp => {
                    ctx.close_window();
                }
            }
        }
    }

    fn poll_tray(&mut self, ctx: &mut Context, snap: &models::AppStateSnapshot) {
        let Some(tray) = &mut self.tray else { return };
        let tooltip = self.coord.tray_tooltip();
        tray.update_status(
            &tooltip,
            snap.is_running,
            snap.stream_muted,
            snap.effective_language == "en",
        );

        for action in tray.poll_actions() {
            match action {
                TrayAction::ShowMain => {
                    ctx.show_window();
                    if let Some(cap) = &self.capture {
                        cap.notify_moved();
                    }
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
                    ctx.show_window();
                    self.ui_state.gear_open = true;
                    self.ui_state.active_tab = GearTabId::Settings;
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
                    desktop_capture::apply_window_chrome(self.hwnd_raw);
                }
            }
        }
    }

    fn window_moved(&mut self, _pos: (i32, i32)) {
        if let Some(cap) = &self.capture {
            cap.notify_moved();
        }
        if let Some(bounds) = query_outer_bounds_win32(self.hwnd_raw) {
            self.coord.schedule_persist_window_bounds(bounds);
        }
    }

    fn setup(&mut self, ctx: &mut Context) {
        // Upload real embedded CastPlay logo into GPU texture
        if let Some((w, h, rgba)) = ui::load_castplay_logo_rgba() {
            self.ui_state.logo_image = Some(ctx.add_image(w, h, rgba));
        }

        // Initialize Native Windows System Tray INSIDE winit's active Win32 EventLoop (resumed/setup)
        // so Shell_NotifyIconW registers reliably on Windows 10/11!
        match NativeTray::create() {
            Ok(t) => {
                let reg = t.is_registered_in_shell();
                self.coord.log_event(
                    "TRAY",
                    &format!("Native Windows System Tray initialized (shell_registered={reg})"),
                );
                self.tray = Some(t);
            }
            Err(e) => {
                self.coord.log_event("TRAY", &format!("System Tray init failed: {e}"));
            }
        }

        if let Some(waker) = ctx.waker() {
            self.coord.bind_window(self.hwnd_raw, waker.clone());
            if let Some(tray) = &mut self.tray {
                tray.start_event_bridge(waker.clone());
            }
            let snap = self.coord.snapshot();
            if self.hwnd_raw != 0 {
                self.capture = Some(DesktopCapture::start(
                    self.hwnd_raw,
                    waker,
                    snap.settings.live_desktop_refraction,
                ));
            }
        }

        // Restore persisted main window bounds safely across multi-monitor setups
        let snap = self.coord.snapshot();
        if let Some(saved) = snap.settings.main_window_bounds.as_ref() {
            let monitors = services::native_window::enumerate_monitors();
            if let Some(valid) = services::native_window::validate_or_center_bounds(
                Some(saved),
                &monitors,
                "",
                COMPACT_SIZE.0 as u32,
                COMPACT_SIZE.1 as u32,
            ) {
                apply_physical_bounds_win32(self.hwnd_raw, &valid);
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
        self.process_ui_commands(ctx);

        let snap = self.coord.snapshot();
        let disp = self.coord.display_snapshot();
        let is_en = snap.effective_language == "en";

        // Drain native Windows System Tray actions (woken on demand by zero-GPU background bridge!)
        self.poll_tray(ctx, &snap);

        // Auto-close Settings only on fresh transition into Stream Mode (never while Settings is open)
        if disp.visible && !self.prev_stream_visible {
            self.ui_state.gear_open = false;
            self.ui_state.disconnect_confirm_open = false;
        } else if !disp.visible {
            self.ui_state.disconnect_confirm_open = false;
        }
        self.prev_stream_visible = disp.visible;

        let in_stream_mode = disp.visible;
        let is_fullscreen =
            in_stream_mode && disp.display_mode == DisplayMode::FullScreen && !self.ui_state.gear_open;
        let in_live_video = in_stream_mode
            && !self.ui_state.gear_open
            && !self.ui_state.disconnect_confirm_open
            && !disp.is_paused
            && disp.has_video;

        // Keep Direct3D11 child video HWND synchronized cleanly with window resize / overlay state
        self.coord
            .set_display_overlay_open(self.ui_state.gear_open || self.ui_state.disconnect_confirm_open);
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

        // iOS 26 Spring Bubble Morph (100% GPU-driven, ZERO per-frame SwapChain resize = ZERO black void!):
        // - Opening Gear: resize Win32 window ONCE centered to `820×620`, then spring-bloom Settings UI
        //   outward smoothly at full GPU framerate!
        // - Closing (`< Back`): spring-collapse Settings UI inward inside GPU first, then snap ONCE to `440×540`!
        if !in_stream_mode {
            if self.ui_state.gear_open && !self.ui_state.is_expanded_size {
                self.ui_state.is_expanded_size = true;
                resize_centered_once(self.hwnd_raw, EXPANDED_SIZE, ctx.pixels_per_point);
                if let Some(cap) = &self.capture {
                    cap.notify_moved();
                }
            }

            let morph_target = if self.ui_state.gear_open { 1.0 } else { 0.0 };
            let tuning = if self.ui_state.gear_open {
                // Organic, fluid Apple iOS 26 spring (smooth gentle overshoot, never stiff!)
                ctx.tuning(Tuning::new(0.48, 0.80))
            } else {
                ctx.tuning(Tuning::new(0.36, 0.88))
            };
            let morph_moving =
                self.ui_state
                    .gear_morph
                    .step_within(morph_target, tuning, ctx.dt, 0.002);
            if morph_moving {
                ctx.request_repaint();
            }

            // Once closing collapse finishes melting back into the Gear orb, snap window ONCE to `440×540`
            if !self.ui_state.gear_open
                && self.ui_state.is_expanded_size
                && self.ui_state.gear_morph.value <= 0.025
            {
                self.ui_state.is_expanded_size = false;
                self.ui_state.gear_morph = Spring::new(0.0);
                resize_centered_once(self.hwnd_raw, COMPACT_SIZE, ctx.pixels_per_point);
                if let Some(cap) = &self.capture {
                    cap.notify_moved();
                }
            }
        } else {
            self.ui_state.gear_morph = Spring::new(if self.ui_state.gear_open { 1.0 } else { 0.0 });
        }

        // Render active view matching CastPlay v1.6.0 exact layout (with silky crossfade morph!)
        let morph_val = self.ui_state.gear_morph.value.clamp(0.0, 1.0);
        if in_stream_mode {
            if self.ui_state.gear_open {
                stream_view::draw_settings_overlay(
                    ctx,
                    &self.coord,
                    &mut self.ui_state,
                    &snap,
                    true,
                );
                let cap = &self.capture;
                home::draw_standard_titlebar(
                    ctx,
                    &self.coord,
                    &mut self.ui_state,
                    &snap,
                    true,
                    is_en,
                    || {
                        if let Some(c) = cap {
                            c.notify_moved();
                        }
                    },
                );
            } else {
                stream_view::draw_stream_canvas(ctx, &self.coord, &mut self.ui_state, &disp);
                if !is_fullscreen {
                    let cap = &self.capture;
                    stream_view::draw_stream_topbar(
                        ctx,
                        &self.coord,
                        &mut self.ui_state,
                        &snap,
                        &disp,
                        || {
                            if let Some(c) = cap {
                                c.notify_moved();
                            }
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
            let cap = &self.capture;
            home::draw_standard_titlebar(
                ctx,
                &self.coord,
                &mut self.ui_state,
                &snap,
                false,
                is_en,
                || {
                    if let Some(c) = cap {
                        c.notify_moved();
                    }
                },
            );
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
            let c = self.coord.clone();
            std::thread::spawn(move || match ui::load_custom_wallpaper_rgba(&p) {
                Ok(_) => c.set_custom_wallpaper_path(p),
                Err(err) => c.emit_toast(err, "error", None),
            });
        }
    }

    fn close_requested(&mut self, ctx: &mut Context) -> bool {
        // Clicking native close (Alt+F4 or taskbar close) cleanly shuts down UxPlay & exits
        self.coord.shutdown_and_exit();
        ctx.close_window();
        true
    }
}

fn resize_centered_once(hwnd_raw: isize, logical: (f32, f32), ppp: f32) {
    let scale = ppp.max(0.5);
    let pw = (logical.0 * scale).round().max(320.0) as u32;
    let ph = (logical.1 * scale).round().max(320.0) as u32;
    if let Some(cur) = query_outer_bounds_win32(hwnd_raw) {
        let cx = cur.x + (cur.width as i32) / 2;
        let cy = cur.y + (cur.height as i32) / 2;
        let b = clamp_bounds_to_monitor(
            hwnd_raw,
            WindowBounds {
                x: cx - (pw as i32) / 2,
                y: cy - (ph as i32) / 2,
                width: pw,
                height: ph,
            },
        );
        apply_physical_bounds_win32(hwnd_raw, &b);
    }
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

fn parse_start_minimized<I, S>(args: I) -> bool
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    args.into_iter()
        .skip(1)
        .any(|arg| arg.as_ref().eq_ignore_ascii_case("--minimized"))
}

fn main() {
    services::updater::cleanup_old_binary();
    services::uxplay::cleanup_orphaned_temp_directories();

    let start_minimized = parse_start_minimized(std::env::args());

    let options = Options {
        title: "CastPlay".into(),
        size: COMPACT_SIZE,
        min_size: (420.0, 480.0),
        decorations: false,
        // Use the primary High-Performance GPU driving the user's monitor (144Hz/240Hz ready);
        // idle GPU usage remains 0% because rust-glass only renders on input/animation.
        low_power: false,
        // When launched via Windows Startup Registry (`CastPlay.exe --minimized`),
        // keep the main window hidden directly in the System Tray with zero flash.
        visible: !start_minimized,
        icon: load_window_icon(),
        ..Default::default()
    };

    if let Err(e) = run(options, CastPlayNativeApp::new(start_minimized)) {
        eprintln!("CastPlay Native Rust error: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::parse_start_minimized;

    #[test]
    fn parses_minimized_cli_flag() {
        assert!(!parse_start_minimized(["CastPlay.exe"]));
        assert!(!parse_start_minimized(["CastPlay.exe", "--other"]));
        assert!(parse_start_minimized(["CastPlay.exe", "--minimized"]));
        assert!(parse_start_minimized(["CastPlay.exe", "--MINIMIZED"]));
        assert!(parse_start_minimized([
            "CastPlay.exe",
            "--foo",
            "--minimized"
        ]));
    }
}
