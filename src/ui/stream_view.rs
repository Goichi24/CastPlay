//! CastPlay v1.6.0 Unified Stream Mode (`44px` Top Bar + Embedded Direct3D11 Video Host
//! + Paused Frame Preview + Disconnect Confirmation Modal + Keyboard Shortcuts).

use std::sync::Arc;

use rust_glass::input::Key;
use rust_glass::prelude::*;

use crate::coordinator::AppCoordinator;
use crate::models::{AppStateSnapshot, DisplayMode, DisplayStatePayload};
use crate::ui::{detect_resize_edge, format_elapsed_clock, tr, GearTabId, UiState, COMPACT_SIZE};

const DISCONNECT_MODAL_ID: &str = "disconnect_confirm_modal";

/// Handles Stream Mode keyboard shortcuts (`M`, `Space`/`P`, `S`, `F11`/`Esc`).
pub fn handle_stream_shortcuts(
    ctx: &mut Context,
    coord: &Arc<AppCoordinator>,
    ui_state: &mut UiState,
    disp: &DisplayStatePayload,
) {
    if !disp.visible || ui_state.gear_open || ui_state.disconnect_confirm_open {
        if ctx.input.take_key(Key::Escape) {
            if ui_state.disconnect_confirm_open {
                ui_state.disconnect_confirm_open = false;
                // Keep display_overlay_open active until modal's closing spring animation finishes.
            } else if ui_state.gear_open {
                ui_state.gear_open = false;
                coord.set_display_overlay_open(ui_state.disconnect_modal_animating);
            }
        }
        return;
    }

    if ctx.input.take_key(Key::Char('m')) {
        let muted = coord.toggle_stream_mute();
        let is_en = disp.effective_language == "en";
        ctx.toast(
            Some(if muted { Icon::VolumeMute } else { Icon::Volume }),
            if muted {
                tr(is_en, "ปิดเสียงสตรีมแล้ว", "Stream muted")
            } else {
                tr(is_en, "เปิดเสียงสตรีมแล้ว", "Stream unmuted")
            },
        );
    }

    if ctx.input.take_key(Key::Space) || ctx.input.take_key(Key::Char('p')) {
        let c = coord.clone();
        coord.spawn_bg(async move {
            let _ = c.toggle_pause().await;
        });
    }

    if ctx.input.take_key(Key::Char('s')) {
        trigger_screenshot(coord, disp.effective_language == "en");
    }

    if ctx.input.take_key(Key::F11) {
        let next = if disp.display_mode == DisplayMode::FullScreen {
            DisplayMode::Windowed
        } else {
            DisplayMode::FullScreen
        };
        let c = coord.clone();
        coord.spawn_bg(async move {
            c.set_display_mode_from_display(next).await;
        });
    }

    if ctx.input.take_key(Key::Escape) && disp.display_mode == DisplayMode::FullScreen {
        let c = coord.clone();
        coord.spawn_bg(async move {
            c.set_display_mode_from_display(DisplayMode::Windowed).await;
        });
    }
}

fn trigger_screenshot(coord: &Arc<AppCoordinator>, is_en: bool) {
    let c = coord.clone();
    coord.spawn_bg(async move {
        match c.capture_and_save_screenshot(None).await {
            Ok((w, h, path)) => {
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("CastPlay.png");
                let msg = if is_en {
                    format!("Screenshot saved ({w}×{h}): {name} — click Folder icon to open")
                } else {
                    format!("บันทึกภาพหน้าจอแล้ว ({w}×{h}): {name} — กดปุ่มโฟลเดอร์เพื่อเปิดดู")
                };
                c.emit_toast(msg, "success", None);
            }
            Err(e) => {
                c.emit_toast(e, "error", None);
            }
        }
    });
}

/// Draws CastPlay v1.7.5's sleek, compact Stream Mode Top Toolbar concentric with the 28px rounded window corners.
pub fn draw_stream_topbar(
    ctx: &mut Context,
    coord: &Arc<AppCoordinator>,
    ui_state: &mut UiState,
    snap: &AppStateSnapshot,
    disp: &DisplayStatePayload,
    on_drag_started: impl FnOnce(),
) {
    let is_en = disp.effective_language == "en";
    // Concentric floating glass pill (`y = 5..37`, radius 16px, 12px horizontal inset) fits
    // mathematically inside the 28px outer window curve with zero corner overflow!
    let bar_rect = rect(12.0, 5.0, (ctx.screen.width() - 24.0).max(240.0), 32.0);
    let mut bar_mat = ctx.theme.regular;
    bar_mat.shadow_radius = 6.0;
    bar_mat.shadow_y = 2.0;
    bar_mat.shadow = 0.14;

    Panel::new("stream_topbar", bar_rect)
        .corner(Corner::Capsule)
        .material(bar_mat)
        .padding(0.0)
        .show(ctx, |ui| {
            let cy = bar_rect.center().y;
            let is_dark = ui.ctx.theme.dark;
            let text_primary = if is_dark { Color::WHITE } else { Color::gray(0.08) };
            let text_muted = if is_dark {
                Color::white(0.70)
            } else {
                Color::gray(0.36)
            };
            let divider_col = if is_dark {
                Color::white(0.14)
            } else {
                Color::black(0.12)
            };

            // Symmetric compact inner band centered strictly inside the 32px capsule pill
            // (y = 9..33 -> 4px top & bottom breathing room, 10px left, 6px right concentric with 16px cap)
            let inner = rect(
                bar_rect.min.x + 10.0,
                bar_rect.min.y + 4.0,
                (bar_rect.width() - 16.0).max(200.0),
                24.0,
            );
            let bar_w = bar_rect.width();
            let compact_labels = bar_w < 740.0;
            let compact_vol_pct = bar_w < 610.0;
            let hide_vol_slider = bar_w < 490.0;

            // Flush debounced scroll-wheel volume persistence once scrolling pauses
            if let Some(deadline) = ui_state.volume_scroll_persist_at {
                let now = std::time::Instant::now();
                if now >= deadline {
                    ui_state.volume_scroll_persist_at = None;
                    coord.set_stream_volume(disp.stream_volume, true);
                } else {
                    ui.ctx.request_repaint_after(deadline - now);
                }
            }

            // ── Right Controls Cluster (compact 24pt buttons flush inside capsule) ──
            let mut right_used_w = if compact_labels { 290.0f32 } else { 470.0f32 };
            let mut folder_tooltip_anchor: Option<Rect> = None;
            ui.in_rect("stream_bar_right", inner, |ui| {
                ui.horizontal_right(|ui| {
                    let start_x = ui.cursor.x;
                    ui.spacing = if compact_labels { 3.0 } else { 4.5 };

                    // 1) WASAPI2 Mute (M) + compact Volume Slider + % readout + Scroll Wheel ±5%
                    let vol_cluster_x0 = ui.cursor.x;
                    let mute_icon = if disp.stream_muted || disp.stream_volume == 0 {
                        Icon::VolumeMute
                    } else {
                        Icon::Volume
                    };
                    let mute_btn = if disp.stream_muted {
                        Button::new("")
                            .icon(mute_icon)
                            .tinted(Color::ORANGE)
                            .compact()
                            .width(24.0)
                    } else {
                        Button::new("").icon(mute_icon).compact().width(24.0)
                    };
                    if ui.add(mute_btn).clicked() {
                        coord.toggle_stream_mute();
                    }

                    if !hide_vol_slider {
                        let mut vol = if disp.stream_muted {
                            0.0
                        } else {
                            disp.stream_volume as f32
                        };
                        let slider_w = if compact_vol_pct { 48.0 } else { 62.0 };
                        let vr = ui.add(Slider::new(&mut vol, 0.0..=100.0).width(slider_w).scale(0.68));
                        if vr.changed() || vr.released {
                            ui_state.volume_scroll_persist_at = None;
                            coord.set_stream_volume(vol.round().clamp(0.0, 100.0) as u8, vr.released);
                        }
                    }

                    if !compact_vol_pct {
                        let vol_txt = format!(
                            "{}%",
                            if disp.stream_muted { 0 } else { disp.stream_volume }
                        );
                        let vol_style = TextStyle::new(11.0).weight(Weight::Medium);
                        let vol_layout = ui.layout_text(&vol_txt, &vol_style);
                        let vol_rect = ui.allocate(vec2(30.0, 18.0));
                        ui.painter()
                            .text_centered(vol_rect, &vol_layout, text_muted, 1.0);
                    }
                    let vol_cluster_rect = rect(
                        vol_cluster_x0,
                        inner.min.y,
                        (ui.cursor.x - vol_cluster_x0).max(24.0),
                        inner.height(),
                    );
                    if ui.ctx.input.scroll.y.abs() > 0.01
                        && ui
                            .ctx
                            .input
                            .pointer
                            .is_some_and(|p| vol_cluster_rect.contains(p))
                    {
                        let step: i32 = if ui.ctx.input.scroll.y > 0.0 { 5 } else { -5 };
                        let base = if disp.stream_muted {
                            0i32
                        } else {
                            disp.stream_volume as i32
                        };
                        let next = (base + step).clamp(0, 100) as u8;
                        coord.set_stream_volume(next, false);
                        let deadline =
                            std::time::Instant::now() + std::time::Duration::from_millis(400);
                        ui_state.volume_scroll_persist_at = Some(deadline);
                        ui.ctx
                            .request_repaint_after(std::time::Duration::from_millis(410));
                    }

                    // Subtle vertical divider between Audio & Stream Controls
                    let div1 = ui.allocate(vec2(4.0, 14.0));
                    ui.painter().fill(
                        rect(div1.center().x - 0.5, div1.min.y, 1.0, div1.height()),
                        0.5,
                        divider_col,
                    );

                    // 2) Pause / Resume
                    let pause_btn = if disp.is_paused {
                        if compact_labels {
                            Button::new("")
                                .icon(Icon::Play)
                                .tinted(Color::ORANGE)
                                .compact()
                                .width(24.0)
                        } else {
                            Button::new(tr(is_en, "เล่นต่อ", "Resume"))
                                .icon(Icon::Play)
                                .tinted(Color::ORANGE)
                                .compact()
                                .width(66.0)
                        }
                    } else if compact_labels {
                        Button::new("").icon(Icon::Pause).compact().width(24.0)
                    } else {
                        Button::new(tr(is_en, "พัก", "Pause"))
                            .icon(Icon::Pause)
                            .compact()
                            .width(56.0)
                    };
                    if ui.add(pause_btn).clicked() {
                        let c = coord.clone();
                        coord.spawn_bg(async move {
                            let _ = c.toggle_pause().await;
                        });
                    }

                    // 3) Auto-Crop Screenshot
                    let snap_btn = if compact_labels {
                        Button::new("").icon(Icon::Camera).compact().width(24.0)
                    } else {
                        Button::new(tr(is_en, "แคป", "Snap"))
                            .icon(Icon::Camera)
                            .compact()
                            .width(56.0)
                    };
                    if ui.add(snap_btn).clicked() {
                        trigger_screenshot(coord, is_en);
                    }

                    // 3b) One-click Open Output Folder (Screenshots / Recordings)
                    let folder_resp =
                        ui.add(Button::new("").icon(Icon::Folder).compact().width(24.0));
                    if folder_resp.hovered {
                        folder_tooltip_anchor = Some(folder_resp.rect);
                    }
                    if folder_resp.clicked() {
                        coord.open_output_folder(disp.is_recording);
                    }

                    // 4) Always on Top Pin
                    let pin_btn = if disp.always_on_top {
                        Button::new("").icon(Icon::Pin).prominent().compact().width(24.0)
                    } else {
                        Button::new("").icon(Icon::Pin).compact().width(24.0)
                    };
                    if ui.add(pin_btn).clicked() {
                        let c = coord.clone();
                        coord.spawn_bg(async move {
                            let _ = c.toggle_always_on_top_from_display().await;
                        });
                    }

                    // 5) Fullscreen F11
                    let fs_btn = if compact_labels {
                        Button::new("")
                            .icon(Icon::Maximize)
                            .prominent()
                            .compact()
                            .width(24.0)
                    } else {
                        Button::new("F11")
                            .icon(Icon::Maximize)
                            .prominent()
                            .compact()
                            .width(50.0)
                    };
                    if ui.add(fs_btn).clicked() {
                        let next_mode = if disp.display_mode == DisplayMode::FullScreen {
                            DisplayMode::Windowed
                        } else {
                            DisplayMode::FullScreen
                        };
                        let c = coord.clone();
                        coord.spawn_bg(async move {
                            c.set_display_mode_from_display(next_mode).await;
                        });
                    }

                    // 6) Gear Settings overlay
                    if ui.add(Button::new("").icon(Icon::Gear).compact().width(24.0)).clicked() {
                        ui_state.gear_open = true;
                        coord.set_display_overlay_open(true);
                    }

                    // 7) Red Disconnect Button -> Confirmation Modal
                    if ui
                        .add(
                            Button::new("")
                                .icon(Icon::LogOut)
                                .tinted(Color::RED)
                                .compact()
                                .width(24.0),
                        )
                        .clicked()
                    {
                        ui_state.disconnect_confirm_open = true;
                        ui_state.disconnect_modal_animating = true;
                        coord.set_display_overlay_open(true);
                    }

                    // Subtle vertical divider between Stream Controls & Window Controls
                    let div2 = ui.allocate(vec2(4.0, 14.0));
                    ui.painter().fill(
                        rect(div2.center().x - 0.5, div2.min.y, 1.0, div2.height()),
                        0.5,
                        divider_col,
                    );

                    // 8) Minimize & Close/Disconnect-to-Tray (flush inside capsule)
                    if ui.add(Button::new("").icon(Icon::Minus).compact().width(24.0)).clicked() {
                        ui.ctx.minimize_window();
                    }
                    if ui
                        .add(
                            Button::new("")
                                .icon(Icon::Close)
                                .tinted(Color::RED)
                                .compact()
                                .width(24.0),
                        )
                        .clicked()
                    {
                        let c = coord.clone();
                        coord.spawn_bg(async move {
                            c.disconnect_and_hide_from_stream().await;
                        });
                    }

                    right_used_w = (ui.cursor.x - start_x).max(180.0);
                });
            });

            // ── Left Brand + Connected Device + Live Clock + Pulsing REC Dot ──
            let left_max_x = (inner.max.x - right_used_w - 10.0).max(inner.min.x + 76.0);
            let old_clip = ui.clip;
            ui.clip = ui.clip.intersect(rect(bar_rect.min.x, bar_rect.min.y, left_max_x - bar_rect.min.x, bar_rect.height()));

            let mut x = inner.min.x;

            // CastPlay Logo (`16×16`)
            if let Some(logo) = ui_state.logo_image {
                let lr = rect(x, cy - 8.0, 16.0, 16.0);
                ui.painter()
                    .image(lr, 4.0, logo, rect(0.0, 0.0, 1.0, 1.0), Color::WHITE);
                x += 22.0;
            }

            // Brand Name ("CastPlay")
            let brand_style = TextStyle::new(12.5).weight(Weight::Bold);
            let brand_layout = ui.layout_text("CastPlay", &brand_style);
            let brand_rect = rect(x, cy - 9.5, brand_layout.size.x + 2.0, 19.0);
            ui.painter()
                .text_centered(brand_rect, &brand_layout, text_primary, 1.0);
            x += brand_layout.size.x + 8.0;

            // Live Connection Status Dot (`7×7`)
            let dot_col = if disp.is_paused {
                Color::ORANGE
            } else {
                Color::GREEN
            };
            ui.painter()
                .fill(rect(x, cy - 3.5, 7.0, 7.0), Corner::Capsule, dot_col);
            x += 12.0;

            // Real Device Model Name
            if !disp.device_name.is_empty() {
                let dev_style = TextStyle::new(12.0).weight(Weight::Medium);
                let dev_layout = ui.layout_text(&disp.device_name, &dev_style);
                let dev_rect = rect(x, cy - 9.5, dev_layout.size.x + 2.0, 19.0);
                ui.painter()
                    .text_centered(dev_rect, &dev_layout, text_primary.alpha(0.92), 1.0);
                x += dev_layout.size.x + 8.0;
            }

            // Live Elapsed Timer Pill (`00:32`)
            if let Some(started) = disp.connected_started_at_ms.or(snap.connected_started_at_ms) {
                let clock_txt = format_elapsed_clock(started);
                let clk_style = TextStyle::new(11.0).weight(Weight::Medium);
                let clk_layout = ui.layout_text(&clock_txt, &clk_style);
                let pill_w = clk_layout.size.x + 12.0;
                let pill_rect = rect(x, cy - 9.0, pill_w, 18.0);
                let pill_bg = if is_dark {
                    Color::white(0.08)
                } else {
                    Color::black(0.06)
                };
                ui.painter().fill(pill_rect, Corner::Capsule, pill_bg);
                ui.painter()
                    .text_centered(pill_rect, &clk_layout, text_muted, 1.0);
                x += pill_w + 6.0;
                ui.ctx
                    .request_repaint_after(std::time::Duration::from_secs(1));
            }

            // Pulsing Red REC Dot
            if disp.is_recording {
                let pulse = 0.55 + 0.45 * (ui.ctx.time as f32 * 4.0).sin().abs();
                ui.painter().fill(
                    rect(x, cy - 4.0, 8.0, 8.0),
                    Corner::Capsule,
                    Color::RED.alpha(pulse),
                );
                ui.ctx
                    .request_repaint_after(std::time::Duration::from_millis(33));
            }

            ui.clip = old_clip;

            // Localized hover tooltip for Open Output Folder button
            if let Some(anchor) = folder_tooltip_anchor {
                let tip_txt = tr(
                    is_en,
                    "เปิดโฟลเดอร์บันทึก",
                    "Open Output Folder",
                );
                let tip_style = TextStyle::new(10.5).weight(Weight::Medium);
                let tip_layout = ui.layout_text(tip_txt, &tip_style);
                let tip_w = tip_layout.size.x + 12.0;
                let tip_h = 18.0;
                let tip_x = (anchor.center().x - tip_w * 0.5)
                    .clamp(bar_rect.min.x + 8.0, (bar_rect.max.x - tip_w - 8.0).max(bar_rect.min.x + 8.0));
                let tip_rect = rect(tip_x, bar_rect.max.y - tip_h - 1.0, tip_w, tip_h);
                let tip_bg = if is_dark {
                    Color::rgb(0.11, 0.13, 0.18).alpha(0.92)
                } else {
                    Color::rgb(0.97, 0.98, 1.0).alpha(0.94)
                };
                ui.painter().fill(tip_rect, 6.0, tip_bg);
                ui.painter().text_centered(tip_rect, &tip_layout, text_primary, 1.0);
            }
        });

    // Trigger smooth non-modal window drag when pressing anywhere in the top 42px stream strip not owned by a control
    let drag_band = rect(0.0, 0.0, ctx.screen.width(), crate::services::native_window::STREAM_TOPBAR_LOGICAL_PX as f32);
    if ctx.input.pressed
        && !ctx.any_active()
        && !ctx.any_popup_open()
        && ctx.input.pointer.is_some_and(|p| {
            drag_band.contains(p) && detect_resize_edge(p, ctx.screen).is_none()
        })
    {
        on_drag_started();
    }
}

/// Draws the Stream Mode canvas area below the `44px` top bar (paused frame preview, connecting
/// indicator while Direct3D11 attaches, and the `"จะออกใช่ไหม?"` / `"Are you sure?"` modal).
pub fn draw_stream_canvas(
    ctx: &mut Context,
    coord: &Arc<AppCoordinator>,
    ui_state: &mut UiState,
    disp: &DisplayStatePayload,
) {
    let is_en = disp.effective_language == "en";
    let top_offset = if disp.display_mode == DisplayMode::FullScreen {
        0.0
    } else {
        crate::services::native_window::STREAM_TOPBAR_LOGICAL_PX as f32
    };
    let canvas_rect = Rect {
        min: vec2(0.0, top_offset),
        max: ctx.screen.max,
    };

    // Sync paused frame GPU image if paused
    if disp.is_paused {
        if !ui_state.paused_image_loaded {
            if let Some((w, h, rgba)) = coord.take_paused_frame_rgba() {
                let id = *ui_state
                    .paused_image
                    .get_or_insert_with(|| ctx.add_image(1, 1, vec![0, 0, 0, 255]));
                ctx.update_image(id, w, h, rgba);
                ui_state.paused_image_loaded = true;
            }
        }
        if let Some(img) = ui_state.paused_image {
            let full_c = canvas_rect;
            ctx.background().fill(full_c, 0.0, Color::BLACK);
            ctx.background()
                .image(full_c, 0.0, img, rect(0.0, 0.0, 1.0, 1.0), Color::WHITE);
        }

        // Sleek floating glass Paused Control Pill centered near bottom (exact v1.6.0 UX!)
        let pill_w = 340.0f32.min(ctx.screen.width() - 32.0);
        let pill_rect = rect(
            ctx.screen.center().x - pill_w * 0.5,
            ctx.screen.max.y - 62.0,
            pill_w,
            42.0,
        );
        Panel::new("paused_control_pill", pill_rect)
            .corner(21.0)
            .padding(6.0)
            .show(ctx, |ui| {
                let inner_r = ui.max_rect;
                ui.in_rect("paused_pill_left", inner_r, |ui| {
                    ui.horizontal(|ui| {
                        ui.space(6.0);
                        ui.strong(tr(is_en, "หยุดภาพชั่วคราว", "Paused"));
                    });
                });
                ui.in_rect("paused_pill_right", inner_r, |ui| {
                    ui.horizontal_right(|ui| {
                        ui.spacing = 6.0;
                        if ui
                            .add(
                                Button::new(tr(is_en, "เล่นต่อ", "Resume"))
                                    .icon(Icon::Play)
                                    .prominent()
                                    .small(),
                            )
                            .clicked()
                        {
                            let c = coord.clone();
                            coord.spawn_bg(async move {
                                let _ = c.toggle_pause().await;
                            });
                        }
                        if ui
                            .add(
                                Button::new(tr(is_en, "แคปภาพ", "Snap"))
                                    .icon(Icon::Camera)
                                    .small(),
                            )
                            .clicked()
                        {
                            trigger_screenshot(coord, is_en);
                        }
                    });
                });
            });
    } else {
        ui_state.paused_image_loaded = false;
        if !disp.has_video {
            region(ctx, "stream_waiting", canvas_rect, |ui| {
                let c = ui.max_rect.center();
                let box_r = Rect::from_center_size(c, vec2(320.0, 120.0));
                ui.in_rect("wait_box", box_r, |ui| {
                    ui.card(|ui| {
                        ui.spacing = 6.0;
                        ui.subheading(tr(
                            is_en,
                            "กำลังเชื่อมต่อภาพจากอุปกรณ์ Apple...",
                            "Connecting video stream...",
                        ));
                        ui.caption(tr(
                            is_en,
                            "คีย์ลัด: F11 เต็มจอ • Space พักภาพ • S แคปภาพ • M ปิดเสียง",
                            "Shortcuts: F11 Fullscreen • Space Pause • S Snap • M Mute",
                        ));
                    });
                });
            });
        }
    }

    // Fullscreen floating exit pill (top-center, clickable to return to Windowed)
    if disp.display_mode == DisplayMode::FullScreen && !ui_state.disconnect_confirm_open && !disp.has_video {
        let hint_w = 270.0;
        let hint_rect = rect(ctx.screen.center().x - hint_w * 0.5, 16.0, hint_w, 34.0);
        Panel::new("fullscreen_exit_hint", hint_rect)
            .corner(17.0)
            .padding(4.0)
            .show(ctx, |ui| {
                if ui
                    .add(
                        Button::new(tr(
                            is_en,
                            "กด F11 หรือ Esc เพื่อออกจากเต็มจอ",
                            "Press F11 or Esc to exit Full Screen",
                        ))
                        .small()
                        .width(ui.available_width()),
                    )
                    .clicked()
                {
                    let c = coord.clone();
                    coord.spawn_bg(async move {
                        c.set_display_mode_from_display(DisplayMode::Windowed).await;
                    });
                }
            });
    }

    // Disconnect confirmation modal ("จะออกใช่ไหม?" / "Are you sure?")
    // Always call `alert(...)` even after `disconnect_confirm_open` turns false so `modal()`
    // plays its full spring closing animation before Direct3D11 video resumes on top (BUG-04).
    let modal_id = Id::new(DISCONNECT_MODAL_ID);
    let title = tr(is_en, "จะออกใช่ไหม?", "Are you sure?");
    let msg = tr(
        is_en,
        "ต้องการยกเลิกการเชื่อมต่ออุปกรณ์นี้ใช่หรือไม่? (CastPlay จะยังเปิดรอรับการเชื่อมต่อครั้งถัดไป)",
        "Disconnect the currently mirroring device? (CastPlay stays ready for the next connection.)",
    );
    let buttons = if is_en {
        ["Cancel", "Disconnect"]
    } else {
        ["ยกเลิก", "ตัดการเชื่อมต่อ"]
    };
    if let Some(choice) = alert(
        ctx,
        modal_id,
        &mut ui_state.disconnect_confirm_open,
        title,
        msg,
        &buttons,
    ) {
        if choice == 1 {
            let c = coord.clone();
            coord.spawn_bg(async move {
                c.disconnect_active_device().await;
            });
        }
    }
    ui_state.disconnect_modal_animating = ui_state.disconnect_confirm_open
        || rust_glass::widgets::dialog::modal_is_visible(ctx, modal_id);
}

#[inline]
fn smoothstep_f(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Draws the Settings Overlay with a silky Apple iOS 26 Liquid Glass Bubble Morph:
/// - The bubble physically blooms out of the bottom-center Gear orb (`48×48` → full sheet)
/// - Settings cards lay out at their stable final width (ZERO text reflow jitter!), revealed
///   smoothly inside a GPU SDF rounded-rect mask with soft opacity crossfade & upward float
/// - The bottom-center floating iPhone `TabBar` glides smoothly up with choreographed stagger!
pub fn draw_settings_overlay(
    ctx: &mut Context,
    coord: &Arc<AppCoordinator>,
    ui_state: &mut UiState,
    snap: &AppStateSnapshot,
    in_stream_mode: bool,
) {
    let is_en = snap.effective_language == "en";

    let raw_t = if in_stream_mode {
        1.0
    } else {
        ui_state.gear_morph.value
    };
    let morph_t = raw_t.clamp(0.0, 1.0);
    let animating = !in_stream_mode && (raw_t < 0.992 || ui_state.gear_morph.velocity.abs() > 0.02);

    // Bubble rect expands organically out of the actual Gear button position -> full Settings sheet (BUG-05)
    let gear_origin = ui_state
        .last_gear_offset_from_center
        .map(|off| ctx.screen.center() + off)
        .unwrap_or_else(|| {
            let home_h = (COMPACT_SIZE.1 - 74.0).min((ctx.screen.height() - 74.0).max(320.0));
            vec2(
                ctx.screen.center().x,
                ctx.screen.center().y + 18.0 + home_h * 0.5 - 30.0,
            )
        });
    let full_sheet = Rect {
        min: vec2(12.0, 48.0),
        max: vec2(ctx.screen.max.x - 12.0, ctx.screen.max.y - 6.0),
    };
    let bubble_t = raw_t.clamp(0.0, 1.025);
    let bubble_center = gear_origin.lerp(full_sheet.center(), bubble_t.min(1.0));
    let bubble_size = vec2(48.0, 48.0).lerp(full_sheet.size(), bubble_t);
    let bubble_rect = Rect::from_center_size(bubble_center, bubble_size.max(vec2(48.0, 48.0)));
    let bubble_radius = 24.0 + (1.0 - morph_t) * 14.0;

    // Subtle Liquid Glass morph shell behind the revealing sheet while blooming/collapsing
    if animating && morph_t > 0.01 {
        let shell_presence = (smoothstep_f(0.0, 0.22, morph_t) * (1.0 - smoothstep_f(0.55, 1.0, morph_t))).clamp(0.0, 0.92);
        if shell_presence > 0.01 {
            let shell_layer = ctx.layer(Id::new("gear_morph_shell"), Order::Content);
            let mut shell = Glass::new(bubble_rect, Corner::Radius(bubble_radius), ctx.theme.thick)
                .presence(shell_presence);
            shell.material.refraction = 24.0 * (1.0 - morph_t * 0.65);
            shell.material.blur = 8.0 * (1.0 - morph_t * 0.5);
            shell.material.rim = 1.05;
            shell.material.dispersion = 0.0;
            ctx.prepare_glass(Id::new("gear_morph_shell"), &mut shell, false);
            ctx.painter(shell_layer, Rect::EVERYTHING).glass(&shell);
        }
    }

    // Settings body ALWAYS lays out at its stable final width (ZERO text reflow/jitter while
    // the OS window smoothly expands/shrinks!), clipped cleanly to the live window sheet with
    // soft opacity crossfade & gentle upward float.
    let content_alpha = if in_stream_mode {
        1.0
    } else {
        smoothstep_f(0.22, 0.82, morph_t)
    };
    if content_alpha > 0.01 {
        let float_y = (1.0 - smoothstep_f(0.10, 1.0, morph_t)) * 24.0;
        let stable_w = if animating {
            (ui_state.settings_logical_size.0 - 32.0).max(ctx.screen.width() - 32.0)
        } else {
            ctx.screen.width() - 32.0
        };
        let cx = ctx.screen.center().x;
        let body_rect = Rect {
            min: vec2(cx - stable_w * 0.5, 50.0 + float_y),
            max: vec2(cx + stable_w * 0.5, ctx.screen.max.y - 4.0 + float_y),
        };
        let layer_id = Id::new(("region", Id::new("gear_scroll_region").0));
        let layer = ctx.layer(layer_id, Order::Content);
        let clip_sheet = full_sheet.intersect(bubble_rect);
        let mask_id = if animating {
            ctx.painter(layer, Rect::EVERYTHING).add_mask(
                clip_sheet,
                Corner::Radius(bubble_radius),
                false,
                rust_glass::paint::Feather { left: 4.0, top: 4.0, right: 4.0, bottom: 4.0 },
            )
        } else {
            0
        };
        let mut ui = Ui::new(ctx, layer, layer_id, body_rect);
        ui.mask = mask_id;
        ui.opacity = content_alpha;
        ui.enabled = morph_t > 0.75;
        let scroll_id = match ui_state.active_tab {
            GearTabId::Settings => match ui_state.settings_section {
                crate::ui::SettingsSection::Performance => "gear_scroll_settings_perf",
                crate::ui::SettingsSection::Appearance => "gear_scroll_settings_appear",
            },
            GearTabId::Guide => "gear_scroll_guide",
            GearTabId::System => "gear_scroll_system",
            GearTabId::About => "gear_scroll_about",
            GearTabId::Licenses => "gear_scroll_licenses",
        };
        ScrollArea::new()
            .id(scroll_id)
            .insets(10.0, 96.0)
            .show(&mut ui, |ui| match ui_state.active_tab {
                GearTabId::Settings => {
                    crate::ui::settings_tab::draw_settings_tab(ui, coord, ui_state, snap);
                }
                GearTabId::Guide => {
                    crate::ui::other_tabs::draw_guide_tab(ui, is_en);
                }
                GearTabId::System => {
                    crate::ui::other_tabs::draw_system_tab(ui, coord, snap);
                }
                GearTabId::About => {
                    crate::ui::other_tabs::draw_about_tab(ui, coord, ui_state, snap);
                }
                GearTabId::Licenses => {
                    crate::ui::other_tabs::draw_licenses_tab(ui, is_en);
                }
            });
    }

    // Bottom-center floating iPhone iOS 26 Liquid Glass TabBar glides smoothly up with choreographed stagger!
    let dock_t = if in_stream_mode {
        1.0
    } else {
        smoothstep_f(0.18, 1.0, morph_t)
    };
    if dock_t > 0.02 {
        let mut tab_idx = ui_state.active_tab as usize;
        let tabs: [(Icon, &str); 5] = if is_en {
            [
                (Icon::Sliders, "Settings"),
                (Icon::BookOpen, "Guide"),
                (Icon::Wrench, "System"),
                (Icon::Info, "About"),
                (Icon::Scale, "Licenses"),
            ]
        } else {
            [
                (Icon::Sliders, "ตั้งค่า"),
                (Icon::BookOpen, "วิธีใช้งาน"),
                (Icon::Wrench, "ระบบ"),
                (Icon::Info, "เกี่ยวกับ"),
                (Icon::Scale, "โอเพนซอร์ส"),
            ]
        };
        let max_bar_w = (ctx.screen.width() - 48.0).min(520.0);
        let pitch = (max_bar_w / 5.4).clamp(76.0, 94.0);
        let pill_w = (pitch * 1.10).clamp(84.0, 102.0);
        let dock_rise = (1.0 - dock_t) * 78.0;
        let dock_center = vec2(ctx.screen.center().x, ctx.screen.max.y - 46.0 + dock_rise);
        let size_t = (snap.settings.droplet_size as f32 / 100.0).clamp(0.0, 1.0);
        let blob_extra_w = 10.0 + size_t * 18.0;
        let blob_h = 63.0 + size_t * 16.0;
        if TabBar::new(&mut tab_idx, &tabs)
            .spacing(pitch, pill_w)
            .droplet_size(blob_extra_w, blob_h)
            .show_at(ctx, Id::new("castplay_ios_tabbar"), dock_center)
        {
            let next_tab = GearTabId::from_index(tab_idx);
            ui_state.active_tab = next_tab;
            coord.set_last_settings_tab(next_tab.as_name());
        }
    }
}
