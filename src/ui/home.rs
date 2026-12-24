//! CastPlay v1.6.0 Minimal Liquid Glass Home View (`440×540`):
//! - Top `44px` Titlebar: `castplay-logo.png` + `CastPlay` on left, Minimize / Resize / Hide-to-Tray on right.
//! - Optional Discord-style Auto-Updater Banner at top.
//! - Centered `ON / OFF` Status Badge + Large Crystal Liquid Glass Power Orb + Hover/Status Pill.
//! - Bottom-centered circular Glass Gear Button (`Icon::Gear`) to open Settings (`820×620`).

use std::sync::Arc;

use rust_glass::context::Cursor;
use rust_glass::prelude::*;
use rust_glass::widgets::press::PressEffect;

use crate::coordinator::AppCoordinator;
use crate::models::{AppStateSnapshot, ReceiverState};
use crate::ui::{parse_hex_color, tr, GearTabId, UiState, COMPACT_SIZE, EXPANDED_SIZE};

/// Draws the top `44px` frameless titlebar shared by Home & Settings views.
/// (Stream Mode uses its own enriched `44px` toolbar in `stream_view.rs`.)
pub fn draw_standard_titlebar(
    ctx: &mut Context,
    coord: &Arc<AppCoordinator>,
    ui_state: &mut UiState,
    _snap: &AppStateSnapshot,
    in_stream_mode: bool,
    is_en: bool,
    on_drag_started: impl FnOnce(),
) {
    let bar_rect = rect(10.0, 8.0, ctx.screen.width() - 20.0, 38.0);

    Panel::new("castplay_titlebar", bar_rect)
        .corner(19.0)
        .padding(5.0)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.space(4.0);
                // When Settings is open, place the crisp Back button right in the top bar
                // so the floating iPhone TabBar owns the bottom-center cleanly!
                if ui_state.gear_open {
                    let back_lbl = if in_stream_mode {
                        tr(is_en, "กลับสตรีม", "Stream")
                    } else {
                        tr(is_en, "กลับ", "Back")
                    };
                    if ui
                        .add(Button::new(back_lbl).icon(Icon::ChevronLeft).small())
                        .clicked()
                    {
                        ui_state.gear_open = false;
                        coord.set_display_overlay_open(ui_state.disconnect_confirm_open);
                        // Smooth GPU spring collapse runs first; main.rs resizes ONCE back to 440×540 on settle!
                        ui.ctx.request_repaint();
                    }
                    ui.space(4.0);
                }

                // Real CastPlay logo (`18×18`) perfectly vertically centered with `CastPlay`
                if let Some(logo) = ui_state.logo_image {
                    let lr = ui.allocate(vec2(18.0, 18.0));
                    ui.painter()
                        .image(lr, 4.0, logo, rect(0.0, 0.0, 1.0, 1.0), Color::WHITE);
                }
                ui.strong("CastPlay");

                // Right-aligned window controls: Minimize, Resize, Hide-to-Tray
                // Fixed button widths (28px × 3) + tight 6px spacing + 2px right inset = 98px exact,
                // guaranteeing the red Close (×) pill stays 100% cleanly inside the titlebar frame!
                let old_spacing = ui.spacing;
                ui.spacing = 6.0;
                let controls_w = 28.0 * 3.0 + 6.0 * 2.0 + 10.0;
                let spacer = (ui.available_width() - controls_w).max(4.0);
                ui.space(spacer);

                if ui.add(Button::new("").icon(Icon::Minus).small().width(28.0)).clicked() {
                    ui.ctx.minimize_window();
                }

                if ui.add(Button::new("").icon(Icon::Maximize).small().width(28.0)).clicked() {
                    if ui_state.gear_open {
                        ui.ctx.resize_window(EXPANDED_SIZE.0, EXPANDED_SIZE.1);
                    } else if ui_state.is_expanded_size {
                        ui_state.is_expanded_size = false;
                        ui.ctx.resize_window(COMPACT_SIZE.0, COMPACT_SIZE.1);
                    } else {
                        ui_state.is_expanded_size = true;
                        ui.ctx.resize_window(EXPANDED_SIZE.0, EXPANDED_SIZE.1);
                    }
                }

                if ui
                    .add(
                        Button::new("")
                            .icon(Icon::Close)
                            .tinted(Color::RED)
                            .small()
                            .width(28.0),
                    )
                    .clicked()
                {
                    // Exact CastPlay behavior: Close hides cleanly to System Tray & pauses DXGI capture!
                    coord.hide_to_tray();
                    ui.ctx.toast(
                        Some(Icon::Info),
                        tr(
                            is_en,
                            "ซ่อน CastPlay ลง System Tray แล้ว (คลิกขวาที่ไอคอนมุมขวาล่างเพื่อออก)",
                            "CastPlay minimized to System Tray",
                        ),
                    );
                }
                ui.spacing = old_spacing;
            });
        });

    // Trigger native OS window drag when pressing anywhere on the titlebar NOT owned by a button!
    if ctx.input.pressed
        && !ctx.any_active()
        && ctx.input.pointer.is_some_and(|p| bar_rect.contains(p))
    {
        ctx.drag_window();
        on_drag_started();
    }
}

/// Draws the Minimal Liquid Glass Home Stage (`440×540`) matching CastPlay v1.6.0.
/// `morph_out` (`0.0` = full Home, `1.0` = fully expanded into Settings) drives a silky iOS
/// recede + fade-out while the Settings Liquid Glass Bubble blooms out of the Gear button!
pub fn draw_home_stage(
    ctx: &mut Context,
    coord: &Arc<AppCoordinator>,
    ui_state: &mut UiState,
    snap: &AppStateSnapshot,
    morph_out: f32,
) {
    let m = morph_out.clamp(0.0, 1.0);
    let fade = (1.0 - smoothstep_f(0.0, 0.58, m)).clamp(0.0, 1.0);
    if fade <= 0.005 {
        return;
    }
    let recede = 1.0 - 0.12 * smoothstep_f(0.0, 0.75, m);
    let interactive = m < 0.08;

    let is_en = snap.effective_language == "en";
    let accent = parse_hex_color(&snap.effective_accent_color);
    let is_on = snap.is_running;
    let is_connected = snap.is_connected;
    let has_error = snap.receiver_state == ReceiverState::Error || !snap.diagnostics.engine_found;

    // Anchor Home geometry around the center of the window (using COMPACT_SIZE box) so even when
    // the window expands to 820×620 centered, the Power Orb stays in the EXACT same screen spot!
    let c_win = ctx.screen.center();
    let home_w = COMPACT_SIZE.0 - 40.0;
    let home_h = (COMPACT_SIZE.1 - 74.0).min(ctx.screen.height() - 74.0);
    let area = Rect::from_center_size(vec2(c_win.x, c_win.y + 18.0), vec2(home_w, home_h));

    region(ctx, "home_stage", area, |ui| {
        ui.opacity = fade;
        ui.enabled = interactive;
        // Optional Discord-style Auto-Updater Banner at top of Home
        let upd = coord.update_ui_state();
        if let Some(info) = &upd.available {
            if info.update_available
                && info.update_mode != "none"
                && !ui_state.update_banner_dismissed
            {
                ui.card(|ui| {
                    ui.spacing = 6.0;
                    ui.horizontal(|ui| {
                        let msg = if upd.installing {
                            upd.progress_status.clone()
                        } else if is_en {
                            format!("Update v{} available", info.latest_version)
                        } else {
                            format!("มีอัปเดตใหม่ v{}", info.latest_version)
                        };
                        ui.strong(&msg);
                        if !upd.installing {
                            let sp = (ui.available_width() - 138.0).max(4.0);
                            ui.space(sp);
                            if ui
                                .add(
                                    Button::new(tr(is_en, "อัปเดต", "Install"))
                                        .prominent()
                                        .small(),
                                )
                                .clicked()
                            {
                                let c = coord.clone();
                                let i = info.clone();
                                coord.spawn_bg(async move {
                                    let _ = c.install_available_update(i).await;
                                });
                            }
                            if ui
                                .add(Button::new(tr(is_en, "ไว้ก่อน", "Later")).small())
                                .clicked()
                            {
                                ui_state.update_banner_dismissed = true;
                            }
                        }
                    });
                    if upd.installing {
                        ui.add(ProgressBar::new((upd.progress_percent / 100.0) as f32));
                    }
                });
                ui.space(6.0);
            }
        }

        let center_x = ui.max_rect.center().x;
        let stage_cy = ui.max_rect.center().y - 24.0;

        // 1. ON / OFF Status Badge right above the Power Orb (elastic gel press & drag like Back!)
        let badge_w = 88.0;
        let badge_h = 28.0;
        let badge_rect = rect(
            center_x - badge_w * 0.5,
            stage_cy - 122.0,
            badge_w,
            badge_h,
        );
        let badge_id = Id::new("home_onoff_badge");
        let badge_resp = ui.interact(badge_id, badge_rect, Sense::Drag);
        if badge_resp.hovered {
            ui.ctx.cursor = Cursor::Pointer;
        }
        let badge_gel = PressEffect::update(ui.ctx, &badge_resp, 1.25);
        let draw_badge = badge_gel.rect;

        let mut badge_glass = Glass::new(draw_badge, Corner::Capsule, ui.ctx.theme.regular);
        badge_glass.material.dispersion = 0.0;
        badge_glass.material.blur = 4.0;
        if is_on {
            badge_glass.material.tint = Some(accent.alpha(0.22));
        }
        badge_gel.apply(&mut badge_glass);
        ui.ctx.prepare_glass(badge_id, &mut badge_glass, true);
        ui.painter().glass(&badge_glass);

        let dot_color = if is_connected {
            Color::GREEN
        } else if is_on {
            accent
        } else if has_error {
            Color::RED
        } else {
            Color::gray(0.55)
        };
        let dot_rect = rect(draw_badge.min.x + 15.0, draw_badge.center().y - 4.0, 8.0, 8.0);
        ui.painter().fill(dot_rect, Corner::Capsule, dot_color);

        let badge_text = if is_on { "ON" } else { "OFF" };
        let badge_style = TextStyle::new(12.5).weight(Weight::Bold);
        let badge_layout = ui.layout_text(badge_text, &badge_style);
        let badge_txt_rect = rect(
            draw_badge.min.x + 24.0,
            draw_badge.min.y,
            draw_badge.width() - 28.0,
            draw_badge.height(),
        );
        let txt_col = if ui.ctx.theme.dark {
            Color::WHITE
        } else {
            Color::gray(0.08)
        };
        ui.painter()
            .text_centered(badge_txt_rect, &badge_layout, txt_col, badge_gel.scale);

        if badge_resp.clicked() && interactive {
            let c = coord.clone();
            coord.spawn_bg(async move {
                let _ = c.toggle_receiver().await;
            });
        }

        // 2. Large Crystal Liquid Glass Power Orb (elastic rubber-band gel press & drag!)
        let orb_size = 160.0;
        let orb_rect = rect(
            center_x - orb_size * 0.5,
            stage_cy - orb_size * 0.5,
            orb_size,
            orb_size,
        );
        let orb_id = Id::new("home_power_orb");
        let orb_resp = ui.interact(orb_id, orb_rect, Sense::Drag);
        if orb_resp.hovered {
            ui.ctx.cursor = Cursor::Pointer;
        }

        let orb_gel = PressEffect::update(ui.ctx, &orb_resp, 1.45);
        let draw_orb = Rect::from_center_size(orb_gel.rect.center(), orb_gel.rect.size() * recede);

        // Subtle breathing outer glow ring when receiver is ON (runs at full native monitor Hz
        // via tile dirty-rect partial redraw; 0% idle GPU when OFF or minimized/hidden)
        if is_on {
            let breath = 0.5 + 0.5 * (ui.ctx.time as f32 * 2.2).sin();
            let halo = draw_orb.expand(7.0 + 4.0 * breath);
            ui.painter()
                .fill(halo, Corner::Capsule, accent.alpha(0.11 + 0.08 * breath));
            ui.ctx.request_repaint();
        }

        let mut orb_glass = Glass::new(draw_orb, Corner::Capsule, ui.ctx.theme.regular);
        orb_glass.material.refraction = 24.0;
        orb_glass.material.depth = 18.0;
        orb_glass.material.blur = if is_on { 3.2 } else { 5.0 };
        orb_glass.material.dispersion = 0.0;
        orb_glass.material.rim = 1.15;
        orb_glass.material.inner_glow = 0.24;
        orb_glass.material.tint = if is_on {
            Some(accent.alpha(0.28))
        } else if has_error {
            Some(Color::RED.alpha(0.14))
        } else {
            Some(Color::white(if ui.ctx.theme.dark { 0.08 } else { 0.16 }))
        };
        orb_gel.apply(&mut orb_glass);
        ui.ctx.prepare_glass(orb_id, &mut orb_glass, true);
        ui.painter().glass(&orb_glass);

        // Crisp Lucide Power Icon strictly centered inside the elastic Orb
        let icon_col = if is_on {
            Color::WHITE
        } else if ui.ctx.theme.dark {
            Color::white(0.88)
        } else {
            Color::gray(0.14)
        };
        ui.painter()
            .icon(draw_orb.center(), 54.0 * orb_gel.scale * recede, Icon::Power, icon_col);

        if orb_resp.clicked() && interactive {
            let c = coord.clone();
            coord.spawn_bg(async move {
                let _ = c.toggle_receiver().await;
            });
        }

        // 3. Status Pill below the Power Orb (also responds elastically to press & pull!)
        let status_text = match snap.receiver_state {
            ReceiverState::Connected => {
                if !snap.connected_device_name.is_empty() {
                    if is_en {
                        format!("Connected: {}", snap.connected_device_name)
                    } else {
                        format!("กำลังเชื่อมต่อ: {}", snap.connected_device_name)
                    }
                } else {
                    tr(is_en, "กำลังเชื่อมต่อ AirPlay", "Connected via AirPlay").to_string()
                }
            }
            ReceiverState::Starting => {
                tr(is_en, "กำลังเริ่มต้นตัวรับสัญญาณ...", "Starting AirPlay receiver...").to_string()
            }
            ReceiverState::WaitingForDevice => {
                if is_en {
                    format!("Ready: {}", snap.settings.device_name)
                } else {
                    format!("พร้อมรับสัญญาณ: {}", snap.settings.device_name)
                }
            }
            ReceiverState::Error => {
                tr(is_en, "เกิดข้อผิดพลาด — ตรวจสอบในหน้าติดตั้งและระบบ", "Engine error — check System tab").to_string()
            }
            ReceiverState::Stopped => {
                if !snap.diagnostics.engine_found {
                    tr(is_en, "ยังไม่พบ uxplay.exe — กดปุ่มเฟืองเพื่อติดตั้ง", "Engine missing — open Settings to install").to_string()
                } else if is_en {
                    format!("Off • {}", snap.settings.device_name)
                } else {
                    format!("ปิดอยู่ • {}", snap.settings.device_name)
                }
            }
        };

        let st_style = TextStyle::new(12.5).weight(Weight::Medium);
        let st_layout = ui.layout_text(&status_text, &st_style);
        let pill_w = (st_layout.size.x + 36.0).clamp(140.0, ui.max_rect.width() - 8.0);
        let pill_rect = rect(center_x - pill_w * 0.5, orb_rect.max.y + 22.0, pill_w, 30.0);
        let pill_id = Id::new("home_status_pill");
        let pill_resp = ui.interact(pill_id, pill_rect, Sense::Drag);
        let pill_gel = PressEffect::update(ui.ctx, &pill_resp, 1.15);
        let draw_pill = pill_gel.rect;
        let mut pill_glass = Glass::new(draw_pill, Corner::Capsule, ui.ctx.theme.regular);
        pill_glass.material.dispersion = 0.0;
        pill_glass.material.blur = 4.5;
        pill_gel.apply(&mut pill_glass);
        ui.ctx.prepare_glass(pill_id, &mut pill_glass, true);
        ui.painter().glass(&pill_glass);

        let pdot = rect(draw_pill.min.x + 12.0, draw_pill.center().y - 3.5, 7.0, 7.0);
        ui.painter().fill(pdot, Corner::Capsule, dot_color);
        let ptxt = rect(
            draw_pill.min.x + 22.0,
            draw_pill.min.y,
            draw_pill.width() - 28.0,
            draw_pill.height(),
        );
        ui.painter()
            .text_centered(ptxt, &st_layout, txt_col, pill_gel.scale);

        // 4. Bottom-centered Circular Glass Gear Button (elastic gel press & drag like Back!)
        let gear_size = 48.0;
        let gear_rect = rect(
            center_x - gear_size * 0.5,
            ui.max_rect.max.y - gear_size - 6.0,
            gear_size,
            gear_size,
        );
        let gear_id = Id::new("home_gear_btn");
        let gear_resp = ui.interact(gear_id, gear_rect, Sense::Drag);
        if gear_resp.hovered {
            ui.ctx.cursor = Cursor::Pointer;
        }
        let gear_gel = PressEffect::update(ui.ctx, &gear_resp, 1.35);
        let draw_gear = gear_gel.rect;
        let mut g_glass = Glass::new(draw_gear, Corner::Capsule, ui.ctx.theme.regular);
        g_glass.material.dispersion = 0.0;
        g_glass.material.blur = 4.0;
        gear_gel.apply(&mut g_glass);
        ui.ctx.prepare_glass(gear_id, &mut g_glass, true);
        ui.painter().glass(&g_glass);
        ui.painter()
            .icon(draw_gear.center(), 22.0 * gear_gel.scale, Icon::Gear, txt_col);

        if gear_resp.clicked() && interactive {
            ui_state.gear_open = true;
            ui_state.active_tab = GearTabId::Settings;
            // main.rs resizes ONCE cleanly to 820×620 centered and runs GPU spring bloom (zero black void)!
            ui.ctx.request_repaint();
        }
    });

    // Also allow dragging the compact Home window from any empty glass area outside the Orb & Gear!
    if interactive
        && ctx.input.pressed
        && !ctx.any_active()
        && ctx.input.pointer.is_some_and(|p| ctx.screen.contains(p) && p.y > 48.0)
    {
        ctx.drag_window();
    }
}

#[inline]
fn smoothstep_f(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
