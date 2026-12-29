//! CastPlay v1.7.5 Reorganized Settings Tab in Native Rust (`rust-glass`).
//! Clearly separates Settings into two dedicated categories:
//! - **Quality & Performance (`คุณภาพและประสิทธิภาพ`)**: Device/Network, Display/Monitor/Resolution/FPS,
//!   Smooth Buffer (Default) + Fast Realtime Mode toggle, HEVC, Security/PIN, Recording & Save Folder,
//!   Window/Startup, Notifications/Sound, and Recent Devices History.
//! - **Appearance & Customization (`การตกแต่งโปรแกรม`)**: Master Liquid Glass Effect Toggle,
//!   Window & App Animations Toggle, Live Windows Desktop / Wallpaper, 0–100% Glass Transparency
//!   (refined 100% Clear Slider-Pill finish), Material Style, Glass Tint, Independent Mini Glass
//!   Slider & Liquid Droplet Customization, Theme, Accent Color + Apply Accent to All Settings Icons,
//!   and Language.

use std::sync::Arc;

use rust_glass::context::Cursor;
use rust_glass::prelude::*;

use crate::coordinator::AppCoordinator;
use crate::models::{
    AirPlaySettings, AppLanguage, AppStateSnapshot, AppThemeMode, DisplayMode, DropletOptics,
    GlassMaterialStyle, MiniSliderOptics,
};
use crate::ui::{
    color_to_hex, format_date_full, format_duration, format_last_connected, format_time_full,
    parse_hex_color, tr, SettingsSection, UiState, ACCENT_PRESETS,
};
use crate::wallpaper::WALLPAPERS;

const RESOLUTIONS: [&str; 4] = ["1280x720", "1920x1080", "2560x1440", "3840x2160"];
const MATERIAL_STYLES: [GlassMaterialStyle; 4] = [
    GlassMaterialStyle::Clear,
    GlassMaterialStyle::Regular,
    GlassMaterialStyle::Frosted,
    GlassMaterialStyle::Tinted,
];

fn commit_settings(coord: &Arc<AppCoordinator>, next: AirPlaySettings) {
    let c = coord.clone();
    coord.spawn_bg(async move {
        let _ = c.update_settings(next).await;
    });
}

pub fn draw_settings_tab(
    ui: &mut Ui,
    coord: &Arc<AppCoordinator>,
    ui_state: &mut UiState,
    snap: &AppStateSnapshot,
) {
    let is_en = snap.effective_language == "en";
    let settings = &snap.settings;

    // Sync drafts when external settings change (e.g. startup load or reset),
    // never clobbering `device_name_draft` while the user is actively typing.
    if ui_state.last_synced_device_name != settings.device_name
        && !ui_state.device_name_dirty
        && !ui_state.device_name_was_focused
    {
        ui_state.device_name_draft = settings.device_name.clone();
        ui_state.last_synced_device_name = settings.device_name.clone();
    }
    if ui_state.last_synced_pin != settings.access_pin {
        ui_state.pin_draft = settings.access_pin.clone();
        ui_state.last_synced_pin = settings.access_pin.clone();
    }
    if ui_state.last_synced_accent != snap.effective_accent_color {
        ui_state.hex_draft = snap.effective_accent_color.clone();
        ui_state.custom_picker_color = parse_hex_color(&snap.effective_accent_color);
        ui_state.last_synced_accent = snap.effective_accent_color.clone();
    }

    // ==================== TOP CATEGORY SWITCHER ====================
    ui.card(|ui| {
        ui.spacing = 6.0;
        let mut sec_idx = ui_state.settings_section as usize;
        let sec_labels = if is_en {
            ["Quality & Performance", "Appearance & Customization"]
        } else {
            ["คุณภาพและประสิทธิภาพ", "การตกแต่งโปรแกรม"]
        };
        if ui
            .add(Segmented::new(&mut sec_idx, &sec_labels).width(ui.available_width()))
            .changed()
        {
            let next_sec = SettingsSection::from_index(sec_idx);
            ui_state.settings_section = next_sec;
            coord.set_last_settings_section(next_sec.as_name());
        }
        let desc = match ui_state.settings_section {
            SettingsSection::Performance => tr(
                is_en,
                "ตั้งค่าการเชื่อมต่อ, ความละเอียด, Fast Realtime Mode, บันทึกวิดีโอ และระบบการทำงาน",
                "Configure device, network, display resolution, Fast Realtime Mode, recording & system",
            ),
            SettingsSection::Appearance => tr(
                is_en,
                "ตกแต่งเอฟเฟกต์กระจก, อนิเมชั่น, แผ่นลากกระจกเล็ก, หยดน้ำ, สีเน้น, ธีม และภาษา",
                "Customize Liquid Glass effects, animations, mini glass slider, droplet, accent color, theme & language",
            ),
        };
        ui.caption(desc);
    });

    ui.space(10.0);

    match ui_state.settings_section {
        SettingsSection::Performance => {
            draw_performance_section(ui, coord, ui_state, snap);
        }
        SettingsSection::Appearance => {
            draw_appearance_section(ui, coord, ui_state, snap);
        }
    }
}

// ============================================================================
// CATEGORY 1: QUALITY & PERFORMANCE (คุณภาพและประสิทธิภาพ)
// ============================================================================

fn draw_performance_section(
    ui: &mut Ui,
    coord: &Arc<AppCoordinator>,
    ui_state: &mut UiState,
    snap: &AppStateSnapshot,
) {
    let is_en = snap.effective_language == "en";
    let settings = &snap.settings;

    // ==================== CARD 1: Set Device Name & Network Adapter ====================
    ui.card(|ui| {
        ui.spacing = 10.0;
        let card_w = ui.available_width();
        let ctrl_w = (card_w * 0.42).clamp(150.0, 235.0);

        SettingsRow::new(tr(is_en, "ตั้งชื่ออุปกรณ์ (Set Device Name)", "Set Device Name"))
            .subtitle(tr(
                is_en,
                "ชื่อที่แสดงบน iPhone / iPad ในเมนู Screen Mirroring",
                "Name displayed on iPhone / iPad Screen Mirroring list",
            ))
            .icon(Icon::Wifi, Color::BLUE)
            .show(ui, |ui| {
                let r = ui.add(
                    TextEdit::new(&mut ui_state.device_name_draft)
                        .hint("CastPlay TV")
                        .width(ctrl_w),
                );
                if r.changed() {
                    ui_state.device_name_dirty = true;
                    ui_state.device_name_last_edit = Some(std::time::Instant::now());
                    ui.ctx
                        .request_repaint_after(std::time::Duration::from_millis(750));
                }
                let lost_focus = ui_state.device_name_was_focused && !r.focused;
                let debounce_elapsed = ui_state
                    .device_name_last_edit
                    .is_some_and(|t| t.elapsed() >= std::time::Duration::from_millis(700));
                ui_state.device_name_was_focused = r.focused;

                if ui_state.device_name_dirty && (lost_focus || debounce_elapsed) {
                    ui_state.device_name_dirty = false;
                    ui_state.device_name_last_edit = None;
                    let trimmed = ui_state.device_name_draft.trim().to_string();
                    if trimmed.is_empty() {
                        if lost_focus {
                            ui_state.device_name_draft = settings.device_name.clone();
                        }
                    } else if trimmed != settings.device_name {
                        let mut next = settings.clone();
                        next.device_name = trimmed.clone();
                        ui_state.device_name_draft = trimmed.clone();
                        ui_state.last_synced_device_name = trimmed;
                        commit_settings(coord, next);
                    }
                }
            });

        ui.separator();

        let mut net_labels: Vec<String> = vec![tr(
            is_en,
            "อัตโนมัติ (แนะนำ: Wi-Fi / LAN หลัก)",
            "Auto (Recommended: Primary LAN/Wi-Fi)",
        )
        .to_string()];
        for nic in &snap.diagnostics.available_networks {
            let tag = if nic.is_virtual { " [VPN]" } else { "" };
            net_labels.push(format!("{} ({}){tag}", nic.name, nic.ip_address));
        }
        let mut net_idx = if settings.preferred_network_interface.is_empty() {
            0
        } else {
            snap.diagnostics
                .available_networks
                .iter()
                .position(|n| n.name == settings.preferred_network_interface)
                .map(|i| i + 1)
                .unwrap_or(0)
        };
        let net_refs: Vec<&str> = net_labels.iter().map(String::as_str).collect();

        SettingsRow::new(tr(is_en, "การ์ดเครือข่าย (Network Adapter)", "Network Adapter"))
            .subtitle(tr(
                is_en,
                "เลือก Wi-Fi / LAN ที่ใช้เชื่อมต่อกับอุปกรณ์ Apple",
                "Select Wi-Fi / Ethernet shared with your Apple device",
            ))
            .icon(Icon::Globe, Color::TEAL)
            .show(ui, |ui| {
                if ComboBox::new(&mut net_idx, &net_refs).width(ctrl_w).show(ui) {
                    let mut next = settings.clone();
                    next.preferred_network_interface = if net_idx == 0 {
                        String::new()
                    } else {
                        snap.diagnostics
                            .available_networks
                            .get(net_idx - 1)
                            .map(|n| n.name.clone())
                            .unwrap_or_default()
                    };
                    commit_settings(coord, next);
                }
            });
    });

    ui.space(10.0);

    // ==================== CARD 2: Display Mode, Target Monitor, Resolution & FPS ====================
    ui.card(|ui| {
        ui.spacing = 10.0;
        let card_w = ui.available_width();
        let seg2_w = (card_w * 0.42).clamp(160.0, 236.0);
        let mon_w = (card_w * 0.44).clamp(150.0, 235.0);
        let res_w = (card_w * 0.30).clamp(124.0, 155.0);
        let fps_w = (card_w * 0.34).clamp(136.0, 192.0);

        let mut dm_idx = match settings.display_mode {
            DisplayMode::Windowed => 0,
            DisplayMode::FullScreen => 1,
        };
        SettingsRow::new(tr(is_en, "โหมดหน้าต่างวิดีโอ", "Display Mode"))
            .subtitle(tr(
                is_en,
                "แสดงผลแบบหน้าต่างย่อขยายได้ หรือเต็มจอไร้ขอบ (กด F11 สลับได้ทันที)",
                "Windowed resizable view or borderless Full Screen (toggle anytime with F11)",
            ))
            .icon(Icon::Monitor, Color::BLUE)
            .show(ui, |ui| {
                if ui
                    .add(Segmented::new(&mut dm_idx, &["Windowed", "Full Screen"]).width(seg2_w))
                    .changed()
                {
                    let mut next = settings.clone();
                    next.display_mode = if dm_idx == 1 {
                        DisplayMode::FullScreen
                    } else {
                        DisplayMode::Windowed
                    };
                    commit_settings(coord, next);
                }
            });

        ui.separator();

        let mut mon_labels: Vec<String> = vec![tr(is_en, "อัตโนมัติ (จอหลัก)", "Auto (Primary)").to_string()];
        for m in &snap.diagnostics.available_monitors {
            let ptag = if m.is_primary {
                if is_en { " • Primary" } else { " • จอหลัก" }
            } else {
                ""
            };
            let res_tag = format!("({}×{})", m.width, m.height);
            if m.name.contains(&res_tag) {
                mon_labels.push(format!("{}{ptag}", m.name));
            } else {
                mon_labels.push(format!("{} {res_tag}{ptag}", m.name));
            }
        }
        let mut mon_idx = if settings.target_monitor.is_empty() {
            0
        } else {
            snap.diagnostics
                .available_monitors
                .iter()
                .position(|m| m.id == settings.target_monitor)
                .map(|i| i + 1)
                .unwrap_or(0)
        };
        let mon_refs: Vec<&str> = mon_labels.iter().map(String::as_str).collect();

        SettingsRow::new(tr(is_en, "หน้าจอแสดงผลปลายทาง (Multi-Monitor)", "Target Monitor"))
            .subtitle(tr(
                is_en,
                "เลือกจอที่ต้องการเปิดหน้าต่าง Mirror อัตโนมัติ",
                "Choose which display opens the AirPlay mirror window",
            ))
            .icon(Icon::Window, Color::TEAL)
            .show(ui, |ui| {
                if ComboBox::new(&mut mon_idx, &mon_refs).width(mon_w).show(ui) {
                    let mut next = settings.clone();
                    next.target_monitor = if mon_idx == 0 {
                        String::new()
                    } else {
                        snap.diagnostics
                            .available_monitors
                            .get(mon_idx - 1)
                            .map(|m| m.id.clone())
                            .unwrap_or_default()
                    };
                    commit_settings(coord, next);
                }
            });

        ui.separator();

        let mut res_idx = RESOLUTIONS
            .iter()
            .position(|&r| r == settings.resolution)
            .unwrap_or(1);
        SettingsRow::new(tr(is_en, "ความละเอียดสูงสุด (Resolution)", "Max Resolution"))
            .subtitle(tr(
                is_en,
                "แนะนำ 1920x1080 เพื่อความลื่นไหล หรือ 4K สำหรับหน้าจอความละเอียดสูง",
                "1920x1080 recommended for smoothness, up to 4K for HiDPI displays",
            ))
            .icon(Icon::Sliders, Color::PURPLE)
            .show(ui, |ui| {
                if ComboBox::new(&mut res_idx, &RESOLUTIONS).width(res_w).show(ui) {
                    let mut next = settings.clone();
                    next.resolution = RESOLUTIONS[res_idx].to_string();
                    commit_settings(coord, next);
                }
            });

        ui.separator();

        let mut fps_idx = if settings.fps == 30 { 0 } else { 1 };
        SettingsRow::new(tr(is_en, "เฟรมเรต (Frame Rate)", "Target Frame Rate"))
            .subtitle(tr(
                is_en,
                "60 FPS ลื่นที่สุดสำหรับเล่นเกมและวิดีโอ",
                "60 FPS for silky smooth video & gaming",
            ))
            .icon(Icon::Flash, Color::ORANGE)
            .show(ui, |ui| {
                if ui
                    .add(Segmented::new(&mut fps_idx, &["30 FPS", "60 FPS"]).width(fps_w))
                    .changed()
                {
                    let mut next = settings.clone();
                    next.fps = if fps_idx == 0 { 30 } else { 60 };
                    commit_settings(coord, next);
                }
            });

        if snap.pending_engine_restart {
            ui.separator();
            ui.horizontal(|ui| {
                ui.caption(tr(
                    is_en,
                    "มีการเปลี่ยนความละเอียด/FPS — จะมีผลทันทีหลังจบการเชื่อมต่อ (ไม่ตัดสตรีมกลางคัน)",
                    "Video settings saved — will apply automatically after disconnect (no drop now)",
                ));
                if ui
                    .add(
                        Button::new(tr(is_en, "ใช้เลยตอนนี้", "Apply Now"))
                            .icon(Icon::Refresh)
                            .prominent()
                            .small(),
                    )
                    .clicked()
                {
                    coord.apply_pending_restart_now();
                }
            });
        }
    });

    ui.space(10.0);

    // ==================== CARD 3: Streaming Engine Mode & Codec ====================
    ui.card(|ui| {
        ui.spacing = 10.0;

        let mut fast_rt = settings.is_fast_realtime_mode();
        SettingsRow::new(tr(
            is_en,
            "Fast Realtime Mode (โหมดความหน่วงต่ำพิเศษ)",
            "Fast Realtime Mode (Ultra-Low Latency)",
        ))
        .subtitle(if fast_rt {
            tr(
                is_en,
                "เปิดอยู่ — ปิดการหน่วงซิงก์วิดีโอเพื่อตอบสนองไวสุดสำหรับเล่นเกม (พร้อมบัฟเฟอร์เสียงกันกระตุก)",
                "Active — zero-hold video latency for gaming with anti-stutter WASAPI2 audio buffer",
            )
        } else {
            tr(
                is_en,
                "โหมดหลักปัจจุบันคือ Smooth Buffer (นิ่งและลื่นที่สุด) — เปิดสวิตช์นี้หากต้องการความหน่วงต่ำพิเศษ",
                "Smooth Buffer is active as the default main mode — turn ON for ultra-low latency gaming",
            )
        })
        .icon(Icon::Flash, Color::ORANGE)
        .show(ui, |ui| {
            if ui.add(Toggle::new(&mut fast_rt)).changed() {
                let mut next = settings.clone();
                next.set_fast_realtime_mode(fast_rt);
                commit_settings(coord, next);
            }
        });

        ui.separator();

        let mut hevc = settings.enable_hevc;
        SettingsRow::new(tr(is_en, "เปิดใช้งาน HEVC / H.265 Codec", "Enable HEVC / H.265 Codec"))
            .subtitle(tr(
                is_en,
                "ภาพคมชัดขึ้นและรองรับ 4K (ต้องใช้ GPU รองรับถอดรหัส H.265)",
                "Higher sharpness & 4K efficiency (requires GPU H.265 decode)",
            ))
            .icon(Icon::Layers, Color::GREEN)
            .show(ui, |ui| {
                if ui.add(Toggle::new(&mut hevc)).changed() {
                    let mut next = settings.clone();
                    next.enable_hevc = hevc;
                    commit_settings(coord, next);
                }
            });
    });

    ui.space(10.0);

    // ==================== CARD 4: Smart Sleep, PIN Protection & MP4 Recording ====================
    ui.card(|ui| {
        ui.spacing = 10.0;

        let mut prevent_sleep = settings.prevent_screen_sleep;
        SettingsRow::new(tr(is_en, "ป้องกันหน้าจอดับขณะสะท้อนภาพ (Smart Sleep)", "Smart Power Sleep"))
            .subtitle(tr(
                is_en,
                "กันจอดับเฉพาะตอนกำลังเชื่อมต่อ AirPlay เท่านั้น",
                "Keeps display awake only while actively mirroring",
            ))
            .icon(Icon::Sun, Color::ORANGE)
            .show(ui, |ui| {
                if ui.add(Toggle::new(&mut prevent_sleep)).changed() {
                    let mut next = settings.clone();
                    next.prevent_screen_sleep = prevent_sleep;
                    commit_settings(coord, next);
                }
            });

        ui.separator();

        let mut pin_on = settings.enable_pin_protection;
        SettingsRow::new(tr(is_en, "รหัสผ่าน PIN 4 หลักก่อนเชื่อมต่อ", "4-Digit Access PIN"))
            .subtitle(tr(
                is_en,
                "ป้องกันคนอื่นใน Wi-Fi เดียวกันแอบส่งภาพขึ้นจอ",
                "Require a 4-digit PIN before Apple devices can mirror",
            ))
            .icon(Icon::Shield, Color::BLUE)
            .show(ui, |ui| {
                if ui.add(Toggle::new(&mut pin_on)).changed() {
                    let mut next = settings.clone();
                    next.enable_pin_protection = pin_on;
                    commit_settings(coord, next);
                }
            });

        if settings.enable_pin_protection {
            let pin_ok = AirPlaySettings::is_valid_pin(&ui_state.pin_draft);
            SettingsRow::new(tr(is_en, "รหัส PIN (0001–9999)", "PIN Code (0001–9999)"))
                .subtitle(if pin_ok {
                    tr(is_en, "รหัส PIN ใช้งานได้", "Valid 4-digit PIN")
                } else {
                    tr(is_en, "กรุณากรอกตัวเลข 4 หลัก (ห้าม 0000)", "Enter 4 digits (0001–9999)")
                })
                .show(ui, |ui| {
                    let pr = ui.add(
                        TextEdit::new(&mut ui_state.pin_draft)
                            .hint("1234")
                            .width(96.0),
                    );
                    if pr.changed() {
                        let digits: String = ui_state
                            .pin_draft
                            .chars()
                            .filter(|c| c.is_ascii_digit())
                            .take(4)
                            .collect();
                        ui_state.pin_draft = digits.clone();
                        if AirPlaySettings::is_valid_pin(&digits) && digits != settings.access_pin {
                            let mut next = settings.clone();
                            next.access_pin = digits.clone();
                            ui_state.last_synced_pin = digits;
                            commit_settings(coord, next);
                        }
                    }
                });

            let mut trust = settings.remember_trusted_devices;
            SettingsRow::new(tr(is_en, "จดจำอุปกรณ์ที่เคยใส่ PIN แล้ว", "Remember Trusted Devices"))
                .subtitle(tr(
                    is_en,
                    "ครั้งต่อไปเชื่อมต่อได้ทันทีไม่ต้องกรอก PIN ซ้ำ",
                    "Skip PIN prompt on previously trusted Apple devices",
                ))
                .show(ui, |ui| {
                    if ui.add(Toggle::new(&mut trust)).changed() {
                        let mut next = settings.clone();
                        next.remember_trusted_devices = trust;
                        commit_settings(coord, next);
                    }
                });
        }

        ui.separator();

        let has_custom_dir = !settings.custom_save_dir.trim().is_empty();
        let rec_subtitle = if has_custom_dir {
            if is_en {
                format!(
                    "Remuxes stream directly to {} with zero re-encoding",
                    settings.custom_save_dir
                )
            } else {
                format!("บันทึกไฟล์วิดีโอตรงจากสตรีมลง {}", settings.custom_save_dir)
            }
        } else {
            tr(
                is_en,
                "บันทึกไฟล์วิดีโอตรงจากสตรีมลงโฟลเดอร์ Videos\\CastPlay",
                "Remuxes stream directly to Videos\\CastPlay with zero re-encoding",
            )
            .to_string()
        };

        let mut mp4 = settings.enable_mp4_recording;
        SettingsRow::new(tr(is_en, "บันทึกวิดีโอ (Recording)", "Recording"))
            .subtitle(&rec_subtitle)
            .icon(Icon::Camera, Color::RED)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            Button::new(tr(is_en, "เปิดโฟลเดอร์", "Open Folder"))
                                .icon(Icon::Folder)
                                .small(),
                        )
                        .clicked()
                    {
                        coord.open_output_folder(true);
                    }
                    if ui.add(Toggle::new(&mut mp4)).changed() {
                        let mut next = settings.clone();
                        next.enable_mp4_recording = mp4;
                        commit_settings(coord, next);
                    }
                });
            });

        ui.separator();

        let save_dir_sub = if has_custom_dir {
            if is_en {
                format!("Custom folder: {}", settings.custom_save_dir)
            } else {
                format!("โฟลเดอร์ที่กำหนด: {}", settings.custom_save_dir)
            }
        } else {
            tr(
                is_en,
                "ค่าเริ่มต้น: Downloads (ภาพแคป) และ Videos\\CastPlay (วิดีโอ)",
                "Default: Downloads (Screenshots) and Videos\\CastPlay (Recordings)",
            )
            .to_string()
        };
        SettingsRow::new(tr(
            is_en,
            "โฟลเดอร์บันทึกภาพและวิดีโอ (Save Folder)",
            "Save Folder (Screenshots & Recordings)",
        ))
        .subtitle(&save_dir_sub)
        .icon(Icon::Folder, Color::BLUE)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing = 6.0;
                if ui
                    .add(
                        Button::new(tr(is_en, "เลือกโฟลเดอร์", "Choose Folder"))
                            .icon(Icon::Folder)
                            .prominent()
                            .small(),
                    )
                    .clicked()
                {
                    let c = coord.clone();
                    std::thread::spawn(move || {
                        if let Some(folder) = crate::ui::pick_folder_dialog(is_en) {
                            c.set_custom_save_dir(folder);
                        }
                    });
                }
                if ui
                    .add(
                        Button::new(tr(is_en, "เปิดโฟลเดอร์", "Open"))
                            .icon(Icon::ExternalLink)
                            .small(),
                    )
                    .clicked()
                {
                    coord.open_output_folder(false);
                }
                if has_custom_dir && ui.add(Button::icon_only(Icon::RotateCcw).small()).clicked() {
                    coord.set_custom_save_dir(String::new());
                }
            });
        });
    });

    ui.space(10.0);

    // ==================== CARD 5: Window, Ports, Startup & Notifications ====================
    ui.card(|ui| {
        ui.spacing = 10.0;

        let mut aot = settings.always_on_top;
        SettingsRow::new(tr(is_en, "ปักหมุดหน้าต่างให้อยู่บนสุดเสมอ", "Always on Top"))
            .subtitle(tr(
                is_en,
                "ตรึงหน้าต่างสตรีมให้อยู่เหนือโปรแกรมอื่นตลอดเวลา",
                "Pin the mirroring window above other windows",
            ))
            .icon(Icon::Pin, Color::BLUE)
            .show(ui, |ui| {
                if ui.add(Toggle::new(&mut aot)).changed() {
                    let mut next = settings.clone();
                    next.always_on_top = aot;
                    commit_settings(coord, next);
                }
            });

        ui.separator();

        let mut fixed = settings.use_fixed_ports;
        SettingsRow::new(tr(is_en, "ใช้พอร์ตคงที่ (7000–7100)", "Use Fixed Ports (7000–7100)"))
            .subtitle(tr(
                is_en,
                "ช่วยให้ผ่านกฎ Windows Firewall ได้เสถียรยิ่งขึ้น",
                "Improves reliability through Windows Firewall rules",
            ))
            .icon(Icon::Shield, Color::TEAL)
            .show(ui, |ui| {
                if ui.add(Toggle::new(&mut fixed)).changed() {
                    let mut next = settings.clone();
                    next.use_fixed_ports = fixed;
                    commit_settings(coord, next);
                }
            });

        ui.separator();

        let mut win_startup = snap.run_at_windows_startup;
        SettingsRow::new(tr(is_en, "เปิดโปรแกรมพร้อม Windows", "Start with Windows"))
            .subtitle(tr(
                is_en,
                "รัน CastPlay อัตโนมัติทันทีเมื่อเปิดเครื่อง",
                "Launch CastPlay automatically on Windows sign-in",
            ))
            .icon(Icon::Power, Color::GREEN)
            .show(ui, |ui| {
                if ui.add(Toggle::new(&mut win_startup)).changed() {
                    let c = coord.clone();
                    coord.spawn_bg(async move {
                        let _ = c.set_run_at_startup(win_startup).await;
                    });
                }
            });

        ui.separator();

        let mut auto_start = settings.auto_start_receiver;
        SettingsRow::new(tr(is_en, "เปิดรับสัญญาณ AirPlay อัตโนมัติ", "Auto-Start AirPlay Receiver"))
            .subtitle(tr(
                is_en,
                "เปิดโหมดพร้อมรับสัญญาณทันทีที่เปิดโปรแกรม",
                "Start AirPlay receiver immediately when CastPlay launches",
            ))
            .icon(Icon::Play, Color::BLUE)
            .show(ui, |ui| {
                if ui.add(Toggle::new(&mut auto_start)).changed() {
                    let mut next = settings.clone();
                    next.auto_start_receiver = auto_start;
                    commit_settings(coord, next);
                }
            });

        ui.separator();

        let mut notif = settings.enable_connection_notifications;
        SettingsRow::new(tr(is_en, "แจ้งเตือนเมื่อเชื่อมต่อ/ตัดการเชื่อมต่อ", "Connection Notifications"))
            .subtitle(tr(
                is_en,
                "แสดงแถบแจ้งเตือนเมื่อ iPhone / iPad เริ่มหรือหยุดสะท้อนหน้าจอ",
                "Show toast when an Apple device connects or disconnects",
            ))
            .icon(Icon::Bell, Color::BLUE)
            .show(ui, |ui| {
                if ui.add(Toggle::new(&mut notif)).changed() {
                    let mut next = settings.clone();
                    next.enable_connection_notifications = notif;
                    commit_settings(coord, next);
                }
            });

        ui.separator();

        let mut sound = settings.enable_connection_sound;
        SettingsRow::new(tr(is_en, "เสียงเสียบ/ถอดอุปกรณ์ Windows", "Windows Connect/Disconnect Sound"))
            .subtitle(tr(
                is_en,
                "เล่นเสียง DeviceConnect / DeviceDisconnect เมื่อเชื่อมต่อและตัดการเชื่อมต่อ",
                "Play native Windows DeviceConnect / DeviceDisconnect audio cues",
            ))
            .icon(Icon::Volume, Color::PURPLE)
            .show(ui, |ui| {
                if ui.add(Toggle::new(&mut sound)).changed() {
                    let mut next = settings.clone();
                    next.enable_connection_sound = sound;
                    commit_settings(coord, next);
                }
            });
    });

    ui.space(10.0);

    // ==================== CARD 6: Recent Devices History ====================
    ui.card(|ui| {
        ui.spacing = 8.0;

        SettingsRow::new(tr(
            is_en,
            "ประวัติอุปกรณ์ที่เคยเชื่อมต่อล่าสุด (Recent Devices)",
            "Recent Devices History",
        ))
        .subtitle(tr(
            is_en,
            "คลิกดูรายละเอียดรุ่นจริง เวลา พ.ศ./ค.ศ. และระยะเวลาเชื่อมต่อแต่ละครั้ง",
            "Click any device for real model name, timestamps & session duration history",
        ))
        .icon(Icon::Smartphone, Color::BLUE)
        .show(ui, |ui| {
            if !settings.recent_devices.is_empty()
                && ui
                    .add(
                        Button::new(tr(is_en, "ล้างประวัติ", "Clear History"))
                            .icon(Icon::Trash)
                            .small(),
                    )
                    .clicked()
            {
                let _ = coord.clear_recent_devices();
                ui_state.expanded_device_idx = None;
                ui.ctx.toast(
                    Some(Icon::Info),
                    tr(is_en, "ล้างประวัติอุปกรณ์แล้ว", "Recent devices cleared"),
                );
            }
        });

        if settings.recent_devices.is_empty() {
            ui.caption(tr(
                is_en,
                "ยังไม่มีประวัติอุปกรณ์ที่เคยเชื่อมต่อ — ลองเชื่อมต่อ iPhone หรือ iPad ผ่าน AirPlay",
                "No devices connected yet — mirror from an iPhone or iPad to record history.",
            ));
        } else {
            for (idx, dev) in settings.recent_devices.iter().enumerate() {
                ui.separator();
                let is_open = ui_state.expanded_device_idx == Some(idx);
                let title = if !dev.model.is_empty() && !dev.name.contains(&dev.model) {
                    format!("{} ({})", dev.name, dev.model)
                } else {
                    dev.name.clone()
                };
                let count_str = if is_en {
                    format!("{}x", dev.connection_count.max(1))
                } else {
                    format!("{} ครั้ง", dev.connection_count.max(1))
                };
                let last_str = format_last_connected(dev.last_connected_at_ms, is_en);

                let meta_txt = format!("{count_str}  •  {last_str}");
                SettingsRow::new(&title).subtitle(&meta_txt).show(ui, |ui| {
                    let chev = if is_open { Icon::ChevronUp } else { Icon::ChevronDown };
                    if ui.add(Button::new("").icon(chev).small()).clicked() {
                        ui_state.expanded_device_idx = if is_open { None } else { Some(idx) };
                    }
                });

                if is_open {
                    let model_txt = if !dev.model.is_empty() {
                        if !dev.model_id.is_empty() && dev.model_id != dev.model {
                            format!("{} ({})", dev.model, dev.model_id)
                        } else {
                            dev.model.clone()
                        }
                    } else {
                        tr(is_en, "ไม่ทราบรุ่น", "Unknown model").to_string()
                    };
                    let first_ms = if dev.first_connected_at_ms > 0 {
                        dev.first_connected_at_ms
                    } else {
                        dev.last_connected_at_ms
                    };
                    ui.caption(&format!(
                        "  {} {}  •  {} {}  •  {} {}",
                        tr(is_en, "รุ่น:", "Model:"),
                        model_txt,
                        tr(is_en, "ล่าสุด:", "Last:"),
                        format_duration(dev.last_duration_sec, is_en),
                        tr(is_en, "สะสม:", "Total:"),
                        format_duration(dev.total_duration_sec, is_en),
                    ));
                    ui.caption(&format!(
                        "  {} {} {}",
                        tr(is_en, "เชื่อมต่อครั้งแรก:", "First seen:"),
                        format_date_full(first_ms, is_en),
                        format_time_full(first_ms, is_en, true),
                    ));
                    for sess in &dev.sessions {
                        ui.caption(&format!(
                            "    • {} {}  —  {}",
                            format_date_full(sess.connected_at_ms, is_en),
                            format_time_full(sess.connected_at_ms, is_en, true),
                            format_duration(sess.duration_sec, is_en),
                        ));
                    }
                }
            }
        }
    });
}

// ============================================================================
// CATEGORY 2: APPEARANCE & CUSTOMIZATION (การตกแต่งโปรแกรม)
// ============================================================================

fn draw_appearance_section(
    ui: &mut Ui,
    coord: &Arc<AppCoordinator>,
    ui_state: &mut UiState,
    snap: &AppStateSnapshot,
) {
    let is_en = snap.effective_language == "en";
    let settings = &snap.settings;

    // ==================== CARD 1: Glass Master Toggle, Animations & Backdrop ====================
    ui.card(|ui| {
        ui.spacing = 10.0;
        let card_w = ui.available_width();
        let wp_ctrl_w = (card_w * 0.28).clamp(162.0, 174.0);

        // 1) Master Glass Effect Toggle (default ON)
        let mut glass_on = settings.enable_glass_effect;
        SettingsRow::new(tr(
            is_en,
            "เอฟเฟกต์กระจก Liquid Glass (Glass Effect)",
            "Liquid Glass Effects",
        ))
        .subtitle(if glass_on {
            tr(
                is_en,
                "เปิดใช้งานเอฟเฟกต์กระจกหักเหและเบลอทั้งหมด (ปิดได้หากต้องการความลื่นไหลสูงสุด 100%)",
                "GPU Liquid Glass refraction & blur active (turn OFF for maximum 100% framerate)",
            )
        } else {
            tr(
                is_en,
                "ปิดเอฟเฟกต์กระจกทั้งหมดแล้ว — โหมดลื่นไหลสูงสุด ใช้ GPU น้อยที่สุด",
                "All glass effects disabled — maximum smoothness mode with minimal GPU usage",
            )
        })
        .icon(Icon::Drop, Color::TEAL)
        .show(ui, |ui| {
            if ui.add(Toggle::new(&mut glass_on)).changed() {
                coord.set_glass_effect_enabled(glass_on);
            }
        });

        ui.separator();

        // 2) Window & Program Animations Toggle (default ON)
        let mut anim_on = settings.enable_animations;
        SettingsRow::new(tr(
            is_en,
            "อนิเมชั่นของโปรแกรมและหน้าต่าง (Animations)",
            "Window & App Animations",
        ))
        .subtitle(if anim_on {
            tr(
                is_en,
                "เปิดอนิเมชั่นการเปิดโปรแกรม ย่อ/ปิดหน้าต่าง และขยายหน้าต่างเข้าโหมดตั้งค่า/สตรีม",
                "Smooth open, minimize, close, and window expand/collapse transitions enabled",
            )
        } else {
            tr(
                is_en,
                "ปิดอนิเมชั่นหน้าต่างทั้งหมด — เปิด ปิด ย่อ และขยายหน้าต่างทันทีแบบไม่หน่วง",
                "Window animations disabled — instant open, minimize, close & resize transitions",
            )
        })
        .icon(Icon::Flash, Color::PURPLE)
        .show(ui, |ui| {
            if ui.add(Toggle::new(&mut anim_on)).changed() {
                coord.set_animations_enabled(anim_on);
            }
        });

        if settings.enable_glass_effect {
            ui.separator();

            // 3) Live Behind-Window Windows Desktop Refraction toggle
            let mut live_desktop = settings.live_desktop_refraction;
            SettingsRow::new(tr(
                is_en,
                "พื้นหลังกระจกจริง (Live Windows Desktop)",
                "Real Live Windows Desktop Refraction",
            ))
            .subtitle(if live_desktop {
                tr(
                    is_en,
                    "เห็นและหักเหพื้นหลัง Windows จริงแบบเรียลไทม์ (ปิดหากต้องการอัดหรือแชร์หน้าจอ)",
                    "Refracts real live Windows desktop behind CastPlay (turn OFF for screen recording/sharing)",
                )
            } else {
                tr(
                    is_en,
                    "โหมดวอลเปเปอร์ในตัว (Capture-Safe) — โปรแกรมอัดและแชร์หน้าจอจับภาพหน้าต่างได้ปกติ",
                    "Wallpaper Mode (Capture-Safe) — screen recording & sharing apps capture CastPlay normally",
                )
            })
            .icon(Icon::Window, Color::BLUE)
            .show(ui, |ui| {
                if ui.add(Toggle::new(&mut live_desktop)).changed() {
                    coord.set_live_desktop_refraction(live_desktop);
                }
            });
        }

        if !settings.enable_glass_effect || !settings.live_desktop_refraction {
            if !settings.enable_glass_effect {
                ui.separator();
            }
            let wp_names: Vec<&str> = WALLPAPERS.iter().map(|w| w.name).collect();
            let has_custom = !settings.custom_wallpaper_path.is_empty();
            let mut preset_idx = settings
                .wallpaper_preset_index
                .min(WALLPAPERS.len().saturating_sub(1));
            let custom_sub = if has_custom {
                let fname = std::path::Path::new(&settings.custom_wallpaper_path)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("Custom Image");
                if is_en {
                    format!("Custom image: {fname} (or drag & drop any PNG/JPEG onto CastPlay)")
                } else {
                    format!("รูปภาพที่เลือก: {fname} (หรือลากไฟล์ PNG/JPEG มาวางในหน้าต่างได้ทันที)")
                }
            } else {
                tr(
                    is_en,
                    "เลือกวอลเปเปอร์ในตัว หรืออัปโหลดรูป PNG / JPEG ได้อิสระ (ลากไฟล์มาวางในหน้าต่างได้ทันที)",
                    "Choose a built-in wallpaper or upload any PNG / JPEG image freely (drag & drop supported)",
                )
                .to_string()
            };

            SettingsRow::new(tr(
                is_en,
                "เปลี่ยนภาพพื้นหลัง (Change background wallpaper)",
                "Change background wallpaper",
            ))
            .subtitle(&custom_sub)
            .icon(Icon::Photo, Color::PURPLE)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing = 6.0;
                    if ComboBox::new(&mut preset_idx, &wp_names)
                        .width(wp_ctrl_w)
                        .show(ui)
                    {
                        ui_state.wallpaper_idx = preset_idx;
                        coord.set_wallpaper_preset(preset_idx);
                    }

                    if ui
                        .add(
                            Button::new(tr(is_en, "เลือกรูป PNG/JPG", "Upload PNG/JPG"))
                                .icon(Icon::Photo)
                                .prominent()
                                .width(wp_ctrl_w),
                        )
                        .clicked()
                    {
                        let c = coord.clone();
                        std::thread::spawn(move || {
                            if let Some(path) = crate::ui::pick_wallpaper_image_dialog(is_en) {
                                match crate::ui::load_custom_wallpaper_rgba(&path, is_en) {
                                    Ok(_) => c.set_custom_wallpaper_path(path),
                                    Err(err) => c.emit_toast(err, "error", None),
                                }
                            }
                        });
                    }

                    if has_custom && ui.add(Button::icon_only(Icon::RotateCcw)).clicked() {
                        coord.set_custom_wallpaper_path(String::new());
                    }
                });
            });
        }
    });

    // ==================== CARD 2 & 3: Glass Material, Mini Slider & Droplet (only when Glass ON) ====================
    if settings.enable_glass_effect {
        ui.space(10.0);

        ui.card(|ui| {
            ui.spacing = 10.0;
            let card_w = ui.available_width();
            let seg4_w = (card_w * 0.56).clamp(210.0, 348.0);
            let tint_slider_w = (card_w * 0.25).clamp(88.0, 160.0);

            // Glass Transparency 0–100% + 4 Presets
            let mut opacity_f = settings.glass_opacity as f32;
            SettingsRow::new(tr(is_en, "ความโปร่งใสกระจก (0–100%)", "Glass Transparency (0–100%)"))
                .subtitle(tr(
                    is_en,
                    "โหมดใสสุด (0%) ให้เนื้อกระจกใสเหลือบขุ่นและแสงสะท้อนขอบบางสไตล์แผ่นลากกระจก",
                    "Ultra-Clear (0%) renders crystal-clear glass with delicate frost sheen & luminous rim",
                ))
                .icon(Icon::Drop, Color::TEAL)
                .show(ui, |ui| {
                    ui.strong(&format!("{}%", settings.glass_opacity));
                });

            let sl_resp = ui.add(
                Slider::new(&mut opacity_f, 0.0..=100.0).width(ui.available_width()),
            );
            if sl_resp.changed() || sl_resp.released {
                let val = opacity_f.round().clamp(0.0, 100.0) as u8;
                coord.set_glass_style_live(
                    val,
                    settings.glass_material_style,
                    settings.glass_tint,
                    sl_resp.released,
                );
            }

            let mut preset_idx = if settings.glass_opacity <= 10 {
                0
            } else if settings.glass_opacity <= 50 {
                1
            } else if settings.glass_opacity <= 88 {
                2
            } else {
                3
            };
            let preset_labels = if is_en {
                ["Clear", "Normal", "Frosted", "Solid"]
            } else {
                ["ใสสุด", "ปกติ", "ขุ่น", "ทึบ"]
            };
            if ui
                .add(Segmented::new(&mut preset_idx, &preset_labels).width(ui.available_width()))
                .changed()
            {
                let target = [0u8, 33, 66, 100][preset_idx];
                coord.set_glass_style_live(target, settings.glass_material_style, settings.glass_tint, true);
            }

            ui.separator();

            // Liquid Glass Material Style (Clear / Regular / Frosted / Tinted)
            let mut style_idx = MATERIAL_STYLES
                .iter()
                .position(|&s| s == settings.glass_material_style)
                .unwrap_or(1);
            SettingsRow::new(tr(is_en, "รูปแบบวัสดุ Liquid Glass", "Liquid Glass Material"))
                .subtitle(tr(
                    is_en,
                    "เลือกคาแร็กเตอร์การหักเหและเนื้อกระจก",
                    "Choose optical refraction and glass surface finish",
                ))
                .icon(Icon::Layers, Color::PURPLE)
                .show(ui, |ui| {
                    if ui
                        .add(
                            Segmented::new(&mut style_idx, &["Clear", "Regular", "Frosted", "Tinted"])
                                .width(seg4_w),
                        )
                        .changed()
                    {
                        coord.set_glass_style_live(
                            settings.glass_opacity,
                            MATERIAL_STYLES[style_idx],
                            settings.glass_tint,
                            true,
                        );
                    }
                });

            ui.separator();

            // Glass Tint 0–100%
            let mut tint_f = settings.glass_tint as f32;
            SettingsRow::new(tr(is_en, "ความเข้มฟิล์มกระจก (Glass Tint)", "Glass Tint"))
                .subtitle(tr(
                    is_en,
                    "เพิ่มความขุ่นบางๆ ช่วยให้อ่านตัวอักษรคมชัดเหนือพื้นหลังสว่าง",
                    "Subtle glass film balance for sharp text legibility over bright backgrounds",
                ))
                .icon(Icon::Sun, Color::ORANGE)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let tr_resp = ui.add(Slider::new(&mut tint_f, 0.0..=100.0).width(tint_slider_w));
                        ui.caption(&format!("{:>3}%", settings.glass_tint));
                        if tr_resp.changed() || tr_resp.released {
                            coord.set_glass_style_live(
                                settings.glass_opacity,
                                settings.glass_material_style,
                                tint_f.round().clamp(0.0, 100.0) as u8,
                                tr_resp.released,
                            );
                        }
                    });
                });
        });

        ui.space(10.0);

        // ==================== CARD 3: Independent Mini Glass Slider & Liquid Droplet ====================
        ui.card(|ui| {
            ui.spacing = 10.0;

            // --- A) Independent Mini Glass Slider (Slider / Toggle / Segmented Pill) ---
            let mut ms_enabled = settings.mini_slider_enabled;
            SettingsRow::new(tr(
                is_en,
                "แผ่นลากกระจกเล็ก (Mini Glass Slider)",
                "Mini Glass Slider (Sliders, Toggles & Pills)",
            ))
            .subtitle(tr(
                is_en,
                "ปรับแต่งเลนส์กระจกเวลาแตะ/ลากสไลเดอร์ สวิตช์ และแถบเลือก แยกอิสระจากหยดน้ำด้านล่าง",
                "Customize the lifted glass lens on sliders, toggles & pills independently from the TabBar droplet",
            ))
            .icon(Icon::Sliders, Color::BLUE)
            .show(ui, |ui| {
                if ui.add(Toggle::new(&mut ms_enabled)).changed() {
                    coord.set_mini_slider_optics_live(settings.mini_slider_optics(), ms_enabled, true);
                }
            });

            if settings.mini_slider_enabled {
                Collapsing::new(tr(
                    is_en,
                    "ปรับแต่งลากกระจกเล็กแบบละเอียด (Mini Glass Slider Lab)",
                    "Customize Mini Glass Slider (7 Fine Controls + Live Test)",
                ))
                .show(ui, |ui| {
                    ui.spacing = 6.0;
                    let current_ms = settings.mini_slider_optics();
                    let ms_presets = [
                        MiniSliderOptics::ios26(),
                        MiniSliderOptics::crystal(),
                        MiniSliderOptics::prism(),
                        MiniSliderOptics::jelly(),
                    ];
                    let mut ms_preset_idx = ms_presets
                        .iter()
                        .position(|p| *p == current_ms)
                        .unwrap_or(0);
                    let ms_preset_labels = if is_en {
                        ["iOS 26", "Crystal", "Prism", "Jelly"]
                    } else {
                        ["iOS 26", "ใสบริสุทธิ์", "รุ้งปริซึม", "เยลลี่เด้ง"]
                    };
                    if ui
                        .add(
                            Segmented::new(&mut ms_preset_idx, &ms_preset_labels)
                                .width(ui.available_width()),
                        )
                        .changed()
                    {
                        coord.set_mini_slider_optics_live(ms_presets[ms_preset_idx], true, true);
                    }

                    // Live Interactive Mini Glass Slider test strip
                    ui.caption(tr(
                        is_en,
                        "ลองลากสไลเดอร์หรือปุ่มด้านล่างเพื่อทดสอบผลของลากกระจกเล็กแบบเรียลไทม์:",
                        "Drag the preview slider or pill below to test Mini Glass Slider optics live:",
                    ));
                    let full_w = ui.available_width();
                    ui.add(Slider::new(&mut ui_state.mini_slider_preview_val, 0.0..=100.0).width(full_w));
                    let preview_labels = if is_en {
                        ["Preview A", "Preview B", "Preview C"]
                    } else {
                        ["ทดสอบ A", "ทดสอบ B", "ทดสอบ C"]
                    };
                    ui.add(Segmented::new(&mut ui_state.mini_slider_preview_seg, &preview_labels).width(full_w));

                    let mut next = current_ms;
                    let mut changed_any = false;
                    let mut released_any = false;

                    let mut ms_slider = |ui: &mut Ui,
                                         title: &str,
                                         subtitle: &str,
                                         icon: Icon,
                                         color: Color,
                                         val: &mut u8,
                                         readout: String| {
                        let mut f = *val as f32;
                        SettingsRow::new(title)
                            .subtitle(subtitle)
                            .icon(icon, color)
                            .show(ui, |ui| {
                                ui.strong(&readout);
                            });
                        let r = ui.add(Slider::new(&mut f, 0.0..=100.0).width(full_w));
                        if r.changed() || r.released {
                            *val = f.round().clamp(0.0, 100.0) as u8;
                            changed_any |= r.changed();
                            released_any |= r.released;
                        }
                    };

                    ms_slider(
                        ui,
                        tr(is_en, "แรงหักเหขอบลากกระจก (Refraction)", "Lens Edge Refraction"),
                        tr(is_en, "ความโค้งหักเหของภาพพื้นหลังบริเวณขอบแผ่นลากกระจก", "Optical refraction along the mini glass thumb rim"),
                        Icon::Drop,
                        Color::BLUE,
                        &mut next.refraction,
                        format!("{}%", current_ms.refraction),
                    );

                    ms_slider(
                        ui,
                        tr(is_en, "แสงรุ้งปริซึม (Rainbow Prism)", "Rainbow Prism (Dispersion)"),
                        tr(is_en, "0% = ใสไร้รุ้ง • เพิ่มขึ้นเพื่อเพิ่มสีรุ้งที่ขอบแผ่นลาก", "0% = Pure crystal • raise for prismatic edge rainbow"),
                        Icon::Star,
                        Color::PURPLE,
                        &mut next.dispersion,
                        format!("{}%", current_ms.dispersion),
                    );

                    ms_slider(
                        ui,
                        tr(is_en, "แสงสะท้อนขอบบาง (Specular Rim)", "Specular Rim Glow"),
                        tr(is_en, "ความสว่างของเส้นแสงสะท้อนรอบขอบแผ่นลากกระจก", "Brightness of the crisp glass edge reflection"),
                        Icon::Sun,
                        Color::YELLOW,
                        &mut next.rim_glow,
                        format!("{}%", current_ms.rim_glow),
                    );

                    ms_slider(
                        ui,
                        tr(is_en, "เส้นขอบเงาตัดมิติ (Dark Contact Edge)", "Dark Contact Edge"),
                        tr(is_en, "ความชัดของเส้นขอบเงาบางๆ ช่วยให้แผ่นลากดูลอยมีมิติ", "Subtle contact edge depth for 3D lifted glass feel"),
                        Icon::Moon,
                        Color::TEAL,
                        &mut next.dark_edge,
                        format!("{}%", current_ms.dark_edge),
                    );

                    let frost_px = (next.frost_blur as f32 / 100.0) * 3.2;
                    ms_slider(
                        ui,
                        tr(is_en, "ความขุ่นในแผ่นลาก (Inner Frost)", "Inner Frost Blur"),
                        tr(is_en, "0% = ใสกริ๊ง 100% • เพิ่มขึ้นเพื่อให้เหลือบขุ่นนุ่มนวล", "0% = Crystal clear • raise for soft frosted sheen"),
                        Icon::Window,
                        Color::BLUE,
                        &mut next.frost_blur,
                        format!("{frost_px:.1}px"),
                    );

                    ms_slider(
                        ui,
                        tr(is_en, "ความเด้งยืดหยุ่น (Jelly Liquidity)", "Elastic Liquidity"),
                        tr(is_en, "แรงยืดหดและเด้งดึ๋งตอนลากสไลเดอร์หรือสวิตช์", "Elastic stretch & wobble while dragging thumbs"),
                        Icon::Flash,
                        Color::GREEN,
                        &mut next.liquidity,
                        format!("{}%", current_ms.liquidity),
                    );

                    let lift_x = 0.75 + (next.lift_scale as f32 / 100.0) * 0.50;
                    ms_slider(
                        ui,
                        tr(is_en, "ขนาดขยายตอนลาก (Lifted Scale)", "Lifted Size Scale"),
                        tr(is_en, "ปรับขนาดของแผ่นลากกระจกตอนกดค้าง/ลาก (1.00x = มาตรฐาน)", "Controls how large the glass pill grows when lifted (1.00x default)"),
                        Icon::Maximize,
                        Color::ORANGE,
                        &mut next.lift_scale,
                        format!("{lift_x:.2}x"),
                    );

                    if changed_any || released_any {
                        coord.set_mini_slider_optics_live(next, true, released_any);
                    }

                    if next != MiniSliderOptics::ios26() {
                        ui.space(4.0);
                        if ui
                            .add(
                                Button::new(tr(
                                    is_en,
                                    "รีเซ็ตลากกระจกเล็กเป็นค่าเริ่มต้น",
                                    "Reset Mini Glass Slider",
                                ))
                                .icon(Icon::RotateCcw),
                            )
                            .clicked()
                        {
                            coord.set_mini_slider_optics_live(MiniSliderOptics::ios26(), true, true);
                        }
                    }
                });
            }

            ui.separator();

            // --- B) Independent Floating TabBar Liquid Droplet ---
            let mut drop_enabled = settings.droplet_enabled;
            SettingsRow::new(tr(
                is_en,
                "เอฟเฟกต์หยดน้ำแถบแท็บ (Liquid Droplet)",
                "Liquid Droplet Effect (Floating TabBar)",
            ))
            .subtitle(tr(
                is_en,
                "ปรับแต่งหยดน้ำกระจกบนแถบแท็บด้านล่างได้อิสระโดยไม่กระทบแผ่นลากกระจกเล็ก",
                "Customize the floating TabBar water droplet independently from Mini Glass Sliders",
            ))
            .icon(Icon::Drop, Color::PURPLE)
            .show(ui, |ui| {
                if ui.add(Toggle::new(&mut drop_enabled)).changed() {
                    coord.set_droplet_enabled(drop_enabled);
                }
            });

            if settings.droplet_enabled {
                Collapsing::new(tr(
                    is_en,
                    "ปรับแต่งหยดน้ำแบบละเอียด (Liquid Glass Droplet Lab)",
                    "Customize Liquid Droplet (12 Fine-Grained Controls)",
                ))
                .show(ui, |ui| {
                    ui.spacing = 6.0;
                    ui.caption(tr(
                        is_en,
                        "ปรับละเอียดได้ครบทุกมิติของหยดน้ำกระจก — ลองลากแถบแท็บด้านล่างดูผลแบบเรียลไทม์!",
                        "Fine-tune every optical parameter of the glass droplet — drag the TabBar below for live preview!",
                    ));

                    let current_optics = settings.droplet_optics();
                    let presets = [
                        DropletOptics::ios26(),
                        DropletOptics::crystal(),
                        DropletOptics::prism(),
                        DropletOptics::jelly(),
                    ];
                    let mut lab_preset_idx = presets
                        .iter()
                        .position(|p| *p == current_optics)
                        .unwrap_or(0);
                    let lab_preset_labels = if is_en {
                        ["iOS 26", "Crystal", "Prism", "Jelly"]
                    } else {
                        ["iOS 26", "ใสบริสุทธิ์", "รุ้งปริซึม", "เยลลี่เด้ง"]
                    };
                    if ui
                        .add(
                            Segmented::new(&mut lab_preset_idx, &lab_preset_labels)
                                .width(ui.available_width()),
                        )
                        .changed()
                    {
                        coord.set_droplet_optics_live(presets[lab_preset_idx], true);
                    }

                    let mut next = current_optics;
                    let mut changed_any = false;
                    let mut released_any = false;
                    let full_w = ui.available_width();

                    let mut fine_slider = |ui: &mut Ui,
                                           title: &str,
                                           subtitle: &str,
                                           icon: Icon,
                                           color: Color,
                                           val: &mut u8,
                                           readout: String| {
                        let mut f = *val as f32;
                        SettingsRow::new(title)
                            .subtitle(subtitle)
                            .icon(icon, color)
                            .show(ui, |ui| {
                                ui.strong(&readout);
                            });
                        let r = ui.add(Slider::new(&mut f, 0.0..=100.0).width(full_w));
                        if r.changed() || r.released {
                            *val = f.round().clamp(0.0, 100.0) as u8;
                            changed_any |= r.changed();
                            released_any |= r.released;
                        }
                    };

                    ui.space(4.0);
                    ui.caption(tr(is_en, "— แสงสีและการหักเห (Optics & Prism) —", "— Optics & Prism —"));

                    fine_slider(
                        ui,
                        tr(is_en, "ความชัดของรุ้ง (Rainbow Prism)", "Rainbow Prism (Dispersion)"),
                        tr(
                            is_en,
                            "0% = ใสไร้รุ้ง • 50% = iOS 26 จริง • 100% = รุ้งจัดเต็ม",
                            "0% = Pure crystal • 50% = Real iOS 26 • 100% = Vivid prism",
                        ),
                        Icon::Star,
                        Color::PURPLE,
                        &mut next.dispersion,
                        format!("{}%", current_optics.dispersion),
                    );

                    fine_slider(
                        ui,
                        tr(is_en, "โฟกัสรุ้งตามมุมโค้ง (Corner Prism)", "Corner Prism Focus"),
                        tr(
                            is_en,
                            "0% = รุ้งสม่ำเสมอรอบขอบ • 100% = เน้นรุ้งเฉพาะ 4 มุมโค้ง",
                            "0% = Even around rim • 100% = Concentrated on curved corners",
                        ),
                        Icon::Sun,
                        Color::ORANGE,
                        &mut next.corner_dispersion,
                        format!("{}%", current_optics.corner_dispersion),
                    );

                    fine_slider(
                        ui,
                        tr(is_en, "แรงหักเหขอบกระจก (Edge Refraction)", "Edge Refraction"),
                        tr(
                            is_en,
                            "ความแรงในการดึงและโค้งภาพพื้นหลังบริเวณขอบเลนส์",
                            "Strength of optical backdrop bending near the glass rim",
                        ),
                        Icon::Drop,
                        Color::BLUE,
                        &mut next.refraction,
                        format!("{}%", current_optics.refraction),
                    );

                    let bezel_pt = 3.5 + (next.bezel_depth as f32 / 100.0) * 11.5;
                    fine_slider(
                        ui,
                        tr(is_en, "ความหนาขอบหักเห (Bezel Width)", "Refracting Bezel Width"),
                        tr(
                            is_en,
                            "ความกว้างของแนวขอบโค้งที่เกิดการหักเห (แคบ = กลางใสกว้างขึ้น)",
                            "Width of the curved refracting lip (narrower = wider clear center)",
                        ),
                        Icon::Layers,
                        Color::TEAL,
                        &mut next.bezel_depth,
                        format!("{bezel_pt:.1}pt"),
                    );

                    ui.separator();
                    ui.caption(tr(is_en, "— รูปทรงและเลนส์ (Meniscus & Lens) —", "— Meniscus & Lens —"));

                    fine_slider(
                        ui,
                        tr(is_en, "แรงดึงขอบบาร์บน–ล่าง (Meniscus Pinch)", "Top/Bottom Meniscus Pinch"),
                        tr(
                            is_en,
                            "ปรับระยะดึงขอบบาร์ด้านบนและล่างเข้ามาในหยดน้ำ TabBar",
                            "Controls how tightly the bar edges curve into the droplet rim",
                        ),
                        Icon::Sliders,
                        Color::TEAL,
                        &mut next.pinch,
                        format!("{}%", current_optics.pinch),
                    );

                    fine_slider(
                        ui,
                        tr(is_en, "แรงบิดไอคอนและข้อความ (Icon Rim Warp)", "Icon & Label Rim Warp"),
                        tr(
                            is_en,
                            "ปรับความโค้งบิดของไอคอนและตัวหนังสือตอนลากผ่านขอบหยดน้ำ",
                            "How strongly icons and labels bend along the curved glass wall",
                        ),
                        Icon::Eye,
                        Color::BLUE,
                        &mut next.icon_warp,
                        format!("{}%", current_optics.icon_warp),
                    );

                    let mag_x = 1.0 + (next.magnify as f32 / 100.0) * 0.15;
                    fine_slider(
                        ui,
                        tr(is_en, "กำลังขยายเลนส์นูน (Convex Magnify)", "Convex Lens Magnify"),
                        tr(
                            is_en,
                            "เอฟเฟกต์แว่นขยายหยดน้ำ (1.00x = iOS 26 • เพิ่มขึ้นเพื่อขยายแบบเลนส์นูน)",
                            "Water-droplet magnification (1.00x = iOS 26 • raise for convex zoom)",
                        ),
                        Icon::Search,
                        Color::ORANGE,
                        &mut next.magnify,
                        format!("{mag_x:.2}x"),
                    );

                    let drop_h = 63.0 + (next.size as f32 / 100.0) * 16.0;
                    fine_slider(
                        ui,
                        tr(is_en, "ขนาดหยดน้ำตอนลาก (Droplet Size)", "Lifted Droplet Size"),
                        tr(
                            is_en,
                            "ปรับขนาดความกว้างและความสูงที่ยื่นพ้นขอบ TabBar",
                            "Controls lifted droplet width and vertical protrusion above the bar",
                        ),
                        Icon::Maximize,
                        Color::PURPLE,
                        &mut next.size,
                        format!("{drop_h:.0}pt"),
                    );

                    ui.separator();
                    ui.caption(tr(is_en, "— ผิวกระจกและฟิสิกส์ (Surface & Physics) —", "— Surface & Physics —"));

                    fine_slider(
                        ui,
                        tr(is_en, "ความสว่างขอบแก้ว (Specular Rim)", "Specular Rim Glow"),
                        tr(
                            is_en,
                            "ความเงาและความคมของเส้นแสงสะท้อนรอบขอบหยดน้ำ",
                            "Brightness and sharpness of the glossy specular glass outline",
                        ),
                        Icon::Sun,
                        Color::YELLOW,
                        &mut next.rim_glow,
                        format!("{}%", current_optics.rim_glow),
                    );

                    fine_slider(
                        ui,
                        tr(is_en, "เส้นขอบดำตัดมิติ (Dark Contact Edge)", "Dark Contact Edge"),
                        tr(
                            is_en,
                            "เส้นเงาเข้มบางๆ ด้านในขอบ ช่วยให้หยดน้ำดูลอยมีมิติ 3D",
                            "Subtle dark refractive rim enhancing 3D floating depth",
                        ),
                        Icon::Moon,
                        Color::BLUE,
                        &mut next.dark_edge,
                        format!("{}%", current_optics.dark_edge),
                    );

                    let frost_px = (next.frost_blur as f32 / 100.0) * 4.0;
                    fine_slider(
                        ui,
                        tr(is_en, "ความขุ่นในหยดน้ำ (Inner Frost)", "Inner Droplet Frost"),
                        tr(
                            is_en,
                            "0% = ใสกริ๊ง 100% แบบ iOS 26 • เพิ่มขึ้นเพื่อทำเลนส์กระจกฝ้า",
                            "0% = 100% crystal clear iOS 26 • raise for frosted lens look",
                        ),
                        Icon::Window,
                        Color::TEAL,
                        &mut next.frost_blur,
                        format!("{frost_px:.1}px"),
                    );

                    fine_slider(
                        ui,
                        tr(is_en, "ความเด้งหยดน้ำ (Jelly Liquidity)", "Jelly Bounce (Liquidity)"),
                        tr(
                            is_en,
                            "ความยืดหยุ่นและแรงเหวี่ยงเด้งดึ๋งของหยดน้ำเวลาลากปล่อย",
                            "Elastic stretch and settle wobble when dragging and releasing",
                        ),
                        Icon::Flash,
                        Color::GREEN,
                        &mut next.liquidity,
                        format!("{}%", current_optics.liquidity),
                    );

                    if changed_any || released_any {
                        coord.set_droplet_optics_live(next, released_any);
                    }

                    if next != DropletOptics::ios26() {
                        ui.space(4.0);
                        ui.horizontal(|ui| {
                            ui.space(2.0);
                            if ui
                                .add(
                                    Button::new(tr(
                                        is_en,
                                        "รีเซ็ตค่ามาตรฐาน iOS 26",
                                        "Reset to iOS 26 Default",
                                    ))
                                    .icon(Icon::RotateCcw),
                                )
                                .clicked()
                            {
                                coord.set_droplet_optics_live(DropletOptics::ios26(), true);
                            }
                        });
                    }
                });
            }
        });
    }

    ui.space(10.0);

    // ==================== CARD 4: Theme, Accent Color (+ Accent Icons Toggle) & Language ====================
    ui.card(|ui| {
        ui.spacing = 10.0;
        let card_w = ui.available_width();
        let seg3_w = (card_w * 0.46).clamp(180.0, 258.0);

        // Theme Mode (System / Light / Dark)
        let mut theme_idx = match settings.theme {
            AppThemeMode::System => 0,
            AppThemeMode::Light => 1,
            AppThemeMode::Dark => 2,
        };
        SettingsRow::new(tr(is_en, "โหมดสีหน้าต่าง (Theme)", "Appearance Theme"))
            .subtitle(tr(
                is_en,
                "ปรับอัตโนมัติตาม Windows หรือบังคับสว่าง/มืด",
                "Follow Windows theme or force Light / Dark appearance",
            ))
            .icon(Icon::Moon, Color::BLUE)
            .show(ui, |ui| {
                if ui
                    .add(Segmented::new(&mut theme_idx, &["System", "Light", "Dark"]).width(seg3_w))
                    .changed()
                {
                    let mut next = settings.clone();
                    next.theme = match theme_idx {
                        1 => AppThemeMode::Light,
                        2 => AppThemeMode::Dark,
                        _ => AppThemeMode::System,
                    };
                    commit_settings(coord, next);
                }
            });

        ui.separator();

        // Accent Color: System button + 7 circular swatches + circular ColorPicker + Hex input + Copy
        let is_system_accent = settings.accent_color.is_empty();
        SettingsRow::new(tr(is_en, "สีเน้น (Accent Color)", "Accent Color"))
            .subtitle(tr(
                is_en,
                "เปลี่ยนสี Power Orb, ปุ่มหลัก, สไลเดอร์ และแท็บไฮไลต์ได้อิสระ",
                "Customize Power Orb, buttons, sliders, and highlights",
            ))
            .icon(Icon::Palette, parse_hex_color(&snap.effective_accent_color))
            .show(ui, |ui| {
                let badge = if is_system_accent {
                    format!("{} • {}", tr(is_en, "ตามระบบ", "System"), snap.effective_accent_color)
                } else {
                    snap.effective_accent_color.clone()
                };
                ui.caption(&badge);
            });

        let narrow_accent = card_w < 560.0;
        let draw_picker_controls = |ui: &mut Ui, ui_state: &mut UiState| {
            let cp = ui.add(ColorPicker::new(&mut ui_state.custom_picker_color).size(32.0));
            if cp.changed() {
                let hex = color_to_hex(ui_state.custom_picker_color);
                ui_state.hex_draft = hex.clone();
                ui_state.last_synced_accent = hex.clone();
                coord.set_accent_color_live(hex, true);
            }

            let hex_r = ui.add(
                TextEdit::new(&mut ui_state.hex_draft)
                    .hint("#38BDF8")
                    .width(88.0),
            );
            if hex_r.changed() {
                let digits = ui_state.hex_draft.trim().trim_start_matches('#');
                if digits.len() == 6 {
                    if let Some(norm) = AirPlaySettings::normalize_hex_color(&ui_state.hex_draft) {
                        ui_state.last_synced_accent = norm.clone();
                        ui_state.custom_picker_color = parse_hex_color(&norm);
                        coord.set_accent_color_live(norm, true);
                    }
                }
            }

            if ui.add(Button::new("").icon(Icon::Copy).small()).clicked() {
                ui.ctx.copy_text(&snap.effective_accent_color);
                ui.ctx.toast(
                    Some(Icon::Check),
                    if is_en {
                        format!("Copied {}", snap.effective_accent_color)
                    } else {
                        format!("คัดลอกสี {} แล้ว", snap.effective_accent_color)
                    },
                );
            }
        };

        ui.horizontal(|ui| {
            ui.spacing = 6.0;
            let sys_btn = if is_system_accent {
                Button::new(tr(is_en, "ตามระบบ", "System")).prominent().small()
            } else {
                Button::new(tr(is_en, "ตามระบบ", "System")).small()
            };
            if ui.add(sys_btn).clicked() {
                coord.set_accent_color_live(String::new(), true);
            }

            for &(hex, _, _) in ACCENT_PRESETS {
                let sw_col = parse_hex_color(hex);
                let selected =
                    !is_system_accent && snap.effective_accent_color.eq_ignore_ascii_case(hex);
                let r = ui.allocate_response(vec2(26.0, 26.0), Sense::Click);
                if r.hovered {
                    ui.ctx.cursor = Cursor::Pointer;
                }
                ui.painter().fill(r.rect, Corner::Capsule, sw_col);
                if selected {
                    ui.painter()
                        .stroke(r.rect.expand(2.0), Corner::Capsule, 2.0, Color::WHITE);
                    ui.painter()
                        .icon(r.rect.center(), 13.0, Icon::Check, Color::WHITE);
                }
                if r.clicked() {
                    coord.set_accent_color_live(hex.to_string(), true);
                }
            }

            if !narrow_accent {
                ui.space(12.0);
                draw_picker_controls(ui, ui_state);
            }
        });

        if narrow_accent {
            ui.space(4.0);
            ui.horizontal(|ui| {
                ui.spacing = 6.0;
                draw_picker_controls(ui, ui_state);
            });
        }

        ui.space(4.0);

        // Apply Accent Color to All Settings Icons toggle (Feature 3)
        let mut accent_icons = settings.accent_settings_icons;
        SettingsRow::new(tr(
            is_en,
            "ใช้สีเน้นกับไอคอนตั้งค่าทั้งหมด",
            "Apply Accent Color to All Settings Icons",
        ))
        .subtitle(tr(
            is_en,
            "เปลี่ยนสีพื้นหลังไอคอนในหน้าตั้งค่าทั้งหมดให้ตรงกับสีเน้นที่เลือก (ปิดเพื่อใช้สีไอคอนปกติ)",
            "Tint every Settings row icon with your Accent Color (turn OFF for default multi-color icons)",
        ))
        .icon(Icon::Star, parse_hex_color(&snap.effective_accent_color))
        .show(ui, |ui| {
            if ui.add(Toggle::new(&mut accent_icons)).changed() {
                coord.set_accent_settings_icons(accent_icons);
            }
        });

        ui.separator();

        // Language (Auto / ไทย / English)
        let mut lang_idx = match settings.language {
            AppLanguage::Auto => 0,
            AppLanguage::Th => 1,
            AppLanguage::En => 2,
        };
        SettingsRow::new(tr(is_en, "ภาษา (Language)", "Language"))
            .subtitle(tr(
                is_en,
                "อัตโนมัติจะเลือกไทย/อังกฤษตามภูมิภาค Windows (รวมรูปแบบ พ.ศ./AM-PM)",
                "Auto detects Windows region (including BE 24h / AD AM-PM formatting)",
            ))
            .icon(Icon::Globe, Color::BLUE)
            .show(ui, |ui| {
                let labels = [tr(is_en, "อัตโนมัติ", "Auto"), "ไทย", "English"];
                if ui.add(Segmented::new(&mut lang_idx, &labels).width(seg3_w)).changed() {
                    let mut next = settings.clone();
                    next.language = match lang_idx {
                        1 => AppLanguage::Th,
                        2 => AppLanguage::En,
                        _ => AppLanguage::Auto,
                    };
                    commit_settings(coord, next);
                }
            });
    });
}
