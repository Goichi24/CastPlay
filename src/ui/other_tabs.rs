//! CastPlay v1.6.0 Tabs 2–5: Guide (`วิธีใช้งาน`), System (`ติดตั้งและระบบ`),
//! About (`เกี่ยวกับ`), and Licenses (`โอเพนซอร์ส`).

use std::sync::Arc;

use rust_glass::prelude::*;

use crate::coordinator::AppCoordinator;
use crate::models::AppStateSnapshot;
use crate::services::feedback::{
    self, FeedbackCategory, CONTACT_MAX_CHARS, FEEDBACK_MAX_CHARS, FEEDBACK_MIN_CHARS,
};
use crate::ui::{tr, UiState};

// ==================== TAB 2: GUIDE (วิธีใช้งาน) ====================

pub fn draw_guide_tab(ui: &mut Ui, is_en: bool) {
    ui.card(|ui| {
        ui.spacing = 4.0;
        ui.horizontal(|ui| {
            let accent = ui.ctx.theme.accent;
            let r = ui.allocate(vec2(20.0, 20.0));
            ui.painter().icon(r.center(), 18.0, Icon::BookOpen, accent);
            ui.strong(tr(is_en, "วิธีใช้งาน CastPlay", "How to Use CastPlay"));
        });
        ui.secondary(tr(
            is_en,
            "เชื่อมต่อ iPhone / iPad ขึ้นหน้าจอ Windows แบบไร้สายคุณภาพสูงภายในไม่กี่วินาที",
            "Wirelessly mirror your iPhone or iPad to Windows in seconds.",
        ));
    });

    ui.space(10.0);

    ui.card(|ui| {
        ui.spacing = 8.0;
        ui.strong(tr(is_en, "ขั้นตอนการเชื่อมต่อ", "Connection Steps"));
        let steps = if is_en {
            [
                ("1. Same Wi-Fi / LAN", "Connect your Windows PC and iPhone/iPad to the same Wi-Fi router or LAN."),
                ("2. Turn Receiver ON", "Click the crystal Power Orb on the Home screen until the badge shows ON."),
                ("3. Open Screen Mirroring", "Swipe down Control Center on iPhone/iPad and tap Screen Mirroring."),
                ("4. Pick Your PC Name", "Select your CastPlay AirPlay name — the Direct3D11 video stream opens automatically!"),
            ]
        } else {
            [
                ("1. เชื่อมต่อ Wi-Fi / LAN เดียวกัน", "ให้คอมพิวเตอร์ Windows และ iPhone / iPad อยู่วง Wi-Fi หรือเราเตอร์เดียวกัน"),
                ("2. กดปุ่ม Power Orb เป็น ON", "กดปุ่มกระจกวงกลมกลางหน้าหลักให้สถานะเปลี่ยนเป็น ON (พร้อมรับสัญญาณ)"),
                ("3. เปิดการสะท้อนหน้าจอ (Screen Mirroring)", "ปัด Control Center บน iPhone / iPad แล้วแตะไอคอน การสะท้อนหน้าจอ"),
                ("4. เลือกชื่อเครื่อง CastPlay", "เลือกชื่อคอมพิวเตอร์ของคุณ ภาพและเสียง 60 FPS จะเด้งขึ้นทันที!"),
            ]
        };
        for (title, desc) in steps {
            ui.separator();
            ui.strong(title);
            ui.secondary(desc);
        }
    });

    ui.space(10.0);

    ui.card(|ui| {
        ui.spacing = 8.0;
        ui.horizontal(|ui| {
            let accent = ui.ctx.theme.accent;
            let r = ui.allocate(vec2(18.0, 18.0));
            ui.painter().icon(r.center(), 16.0, Icon::Keyboard, accent);
            ui.strong(tr(is_en, "คีย์ลัดระหว่างสะท้อนหน้าจอ", "Stream Shortcuts & Controls"));
        });
        let keys = if is_en {
            [
                ("F11", "Toggle Full Screen / Windowed mode"),
                ("Space / P", "Freeze / resume current video frame"),
                ("S", "Auto-Crop Screenshot (removes black bars, saves to Downloads)"),
                ("M", "Mute / unmute AirPlay stream audio (WASAPI2)"),
                ("Esc", "Exit Full Screen or close Settings overlay"),
            ]
        } else {
            [
                ("F11", "สลับโหมดเต็มจอ (Full Screen) / หน้าต่าง (Windowed)"),
                ("Space / P", "หยุดภาพชั่วคราว (Freeze Frame) / เล่นต่อ"),
                ("S", "แคปภาพอัตโนมัติพร้อมตัดขอบดำ (บันทึกลง Downloads)"),
                ("M", "ปิดเสียง / เปิดเสียงสตรีม AirPlay ชั่วคราว (WASAPI2)"),
                ("Esc", "ออกจากเต็มจอ หรือปิดหน้าต่างตั้งค่า"),
            ]
        };
        for (k, desc) in keys {
            ui.separator();
            SettingsRow::new(desc).show(ui, |ui| {
                ui.strong(k);
            });
        }
    });

    ui.space(10.0);

    ui.card(|ui| {
        ui.spacing = 6.0;
        ui.strong(tr(is_en, "เคล็ดลับแก้ปัญหาเบื้องต้น", "Troubleshooting Tips"));
        let tips = if is_en {
            [
                "• If your iPhone cannot see CastPlay, click 'Configure Firewall' in the System tab.",
                "• Using a VPN? Select your real Wi-Fi/Ethernet adapter in Settings → Network Adapter.",
                "• Need to record CastPlay inside screen recording or screen-sharing apps? Toggle OFF 'Live Windows Desktop' in Settings.",
            ]
        } else {
            [
                "• หาก iPhone/iPad มองไม่เห็นชื่อเครื่อง ให้กดปุ่ม 'ตั้งค่า Firewall' ในแท็บ ติดตั้งและระบบ",
                "• หากเปิด VPN ไว้ ให้เลือกการ์ด Wi-Fi / LAN จริงในหน้า ตั้งค่า → การ์ดเครือข่าย",
                "• หากต้องการอัดหน้าต่าง CastPlay ด้วยโปรแกรมอัดหน้าจอหรือแชร์หน้าจอ ให้ปิดสวิตช์ 'พื้นหลังกระจกจริง' ชั่วคราว",
            ]
        };
        for tip in tips {
            ui.secondary(tip);
        }
    });
}

// ==================== TAB 3: SYSTEM (ติดตั้งและระบบ) ====================

pub fn draw_system_tab(
    ui: &mut Ui,
    coord: &Arc<AppCoordinator>,
    snap: &AppStateSnapshot,
) {
    let is_en = snap.effective_language == "en";
    let diag = &snap.diagnostics;

    // Card 1: AirPlay Engine (UxPlay)
    ui.card(|ui| {
        ui.spacing = 8.0;
        let status_tag = if diag.engine_found {
            tr(is_en, "พร้อมใช้งาน", "Ready")
        } else {
            tr(is_en, "ยังไม่พบไฟล์", "Missing")
        };
        SettingsRow::new(&format!(
            "{}  [{}]",
            tr(is_en, "AirPlay Engine (UxPlay)", "AirPlay Engine (UxPlay)"),
            status_tag
        ))
        .subtitle(if diag.engine_found {
            &diag.engine_path
        } else {
            tr(
                is_en,
                "กดดาวน์โหลดอัตโนมัติเพื่อติดตั้ง UxPlay + GStreamer D3D11",
                "Click Auto-Download to install UxPlay + GStreamer D3D11",
            )
        })
        .icon(Icon::Wrench, if diag.engine_found { Color::GREEN } else { Color::ORANGE })
        .show(ui, |ui| {
            ui.add_enabled(!snap.is_downloading_engine, |ui| {
                if ui
                    .add(
                        Button::new(tr(is_en, "ดาวน์โหลดอัตโนมัติ", "Auto-Download"))
                            .icon(Icon::Download)
                            .prominent()
                            .small(),
                    )
                    .clicked()
                {
                    let c = coord.clone();
                    coord.spawn_bg(async move {
                        let _ = c.download_engine().await;
                    });
                }
            });
        });

        if snap.is_downloading_engine {
            ui.add(ProgressBar::new((snap.download_progress / 100.0) as f32));
            ui.caption(&snap.download_status);
        }
    });

    ui.space(10.0);

    // Card 2: mDNS / Bonjour Discovery
    ui.card(|ui| {
        SettingsRow::new(tr(is_en, "ระบบค้นหาอุปกรณ์ mDNS / Bonjour", "mDNS / Bonjour Discovery"))
            .subtitle(if diag.bonjour_running {
                tr(
                    is_en,
                    "Apple Bonjour Service กำลังทำงานปกติ",
                    "Apple Bonjour Service is active and running",
                )
            } else {
                tr(
                    is_en,
                    "ใช้ตัวประกาศสัญญาณ mDNS ภายในตัวของ CastPlay อัตโนมัติ",
                    "Using CastPlay's built-in Rust mDNS broadcaster",
                )
            })
            .icon(Icon::Wifi, Color::GREEN)
            .show(ui, |ui| {
                if ui
                    .add(
                        Button::new(tr(is_en, "ดาวน์โหลด Bonjour", "Bonjour Page"))
                            .icon(Icon::ExternalLink)
                            .small(),
                    )
                    .clicked()
                {
                    ui.ctx
                        .host_commands
                        .push(rust_glass::context::HostCommand::OpenUrl(
                            "https://support.apple.com/en-us/106380".into(),
                        ));
                }
            });
    });

    ui.space(10.0);

    // Card 3: Windows Firewall & Network Info
    ui.card(|ui| {
        let ip_display = if diag.local_ip_address.trim().is_empty()
            || diag.local_ip_address == "ไม่พบการเชื่อมต่อเครือข่าย"
        {
            tr(is_en, "ไม่พบการเชื่อมต่อเครือข่าย", "No network connection")
        } else {
            diag.local_ip_address.as_str()
        };
        let net_desc = if diag.physical_mac_address.is_empty() {
            format!("IP: {ip_display} ({})", diag.network_interface_name)
        } else {
            format!(
                "IP: {ip_display} ({})  •  MAC: {}",
                diag.network_interface_name, diag.physical_mac_address
            )
        };
        SettingsRow::new(tr(is_en, "Windows Firewall และเครือข่าย", "Windows Firewall & Network"))
            .subtitle(&net_desc)
            .icon(Icon::Shield, Color::BLUE)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            Button::new(tr(is_en, "ตั้งค่า Firewall", "Configure Firewall"))
                                .icon(Icon::Shield)
                                .small(),
                        )
                        .clicked()
                    {
                        let c = coord.clone();
                        coord.spawn_bg(async move {
                            let _ = c.configure_firewall().await;
                        });
                    }
                    if ui
                        .add(
                            Button::new(tr(is_en, "รีเฟรช", "Refresh"))
                                .icon(Icon::Refresh)
                                .small(),
                        )
                        .clicked()
                    {
                        let c = coord.clone();
                        coord.spawn_bg(async move {
                            let _ = c.refresh_diagnostics().await;
                        });
                    }
                });
            });
    });

    ui.space(10.0);

    // Card 4: Live Engine Logs
    let logs = coord.get_logs();
    ui.card(|ui| {
        ui.spacing = 6.0;
        SettingsRow::new(tr(is_en, "บันทึกการทำงานของ Engine (Live Logs)", "Live Engine Logs"))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing = 6.0;
                    if ui
                        .add(Button::new(tr(is_en, "คัดลอก", "Copy")).icon(Icon::Copy).small())
                        .clicked()
                    {
                        ui.ctx.copy_text(logs.join("\n"));
                        ui.ctx.toast(
                            Some(Icon::Check),
                            tr(is_en, "คัดลอก Log แล้ว", "Logs copied to clipboard"),
                        );
                    }
                    if ui
                        .add(Button::new(tr(is_en, "ล้าง", "Clear")).icon(Icon::Trash).small())
                        .clicked()
                    {
                        coord.clear_logs();
                    }
                });
            });
        ui.separator();
        ScrollArea::new()
            .id("sys_logs_scroll")
            .height(190.0)
            .show(ui, |ui| {
                ui.spacing = 3.0;
                if logs.is_empty() {
                    ui.caption(tr(is_en, "ยังไม่มีบันทึกการทำงาน", "No logs recorded yet."));
                } else {
                    let start = logs.len().saturating_sub(120);
                    for line in &logs[start..] {
                        ui.caption(line);
                    }
                }
            });
    });
}

// ==================== TAB 4: ABOUT (เกี่ยวกับ) ====================

pub fn draw_about_tab(
    ui: &mut Ui,
    coord: &Arc<AppCoordinator>,
    ui_state: &mut UiState,
    snap: &AppStateSnapshot,
) {
    let is_en = snap.effective_language == "en";

    // Card 1: CastPlay Logo + Version + Author
    ui.card(|ui| {
        let row_rect = ui.allocate(vec2(ui.available_width(), 68.0));
        if let Some(logo) = ui_state.logo_image {
            let lr = rect(row_rect.min.x, row_rect.min.y + 4.0, 60.0, 60.0);
            ui.painter()
                .image(lr, 14.0, logo, rect(0.0, 0.0, 1.0, 1.0), Color::WHITE);
        }
        let meta_rect = Rect {
            min: vec2(row_rect.min.x + 74.0, row_rect.min.y),
            max: row_rect.max,
        };
        ui.in_rect("about_brand_meta", meta_rect, |ui| {
            ui.spacing = 3.0;
            ui.horizontal(|ui| {
                ui.subheading("CastPlay");
                ui.strong(&format!("v{} (Native Rust)", snap.app_version));
            });
            ui.secondary(&format!(
                "{}  •  {} By.Goichi24",
                tr(
                    is_en,
                    "ตัวรับสัญญาณ AirPlay ระดับเรือธงสำหรับ Windows",
                    "Flagship AirPlay Receiver for Windows"
                ),
                tr(is_en, "พัฒนาโดย", "Created by")
            ));
            ui.caption(tr(
                is_en,
                "เขียนด้วย Rust แท้ทั้งระบบ + wgpu Liquid Glass + DXGI Desktop Duplication + Direct3D11",
                "100% Native Rust + wgpu Liquid Glass + DXGI Desktop Duplication + Direct3D11",
            ));
        });
    });

    ui.space(10.0);

    // Card 2: Seamless Zero-UAC Auto-Updater
    let upd = coord.update_ui_state();
    ui.card(|ui| {
        ui.spacing = 8.0;
        let status_desc = if upd.installing {
            upd.progress_status.clone()
        } else if let Some(err) = &upd.last_error {
            err.clone()
        } else if let Some(info) = &upd.available {
            if info.update_available {
                if is_en {
                    format!("New version v{} is available!", info.latest_version)
                } else {
                    format!("พบเวอร์ชันใหม่ v{} พร้อมติดตั้งแล้ว!", info.latest_version)
                }
            } else {
                tr(is_en, "คุณกำลังใช้งานเวอร์ชันล่าสุดแล้ว", "You are on the latest version.").to_string()
            }
        } else {
            tr(
                is_en,
                "ตรวจสอบและอัปเดตเวอร์ชันใหม่จาก GitHub Releases อัตโนมัติพร้อมตรวจ SHA-256",
                "Check & install updates from GitHub Releases with SHA-256 verification",
            )
            .to_string()
        };

        SettingsRow::new(tr(is_en, "อัปเดตอัตโนมัติ (Auto-Updater)", "Auto-Updater"))
            .subtitle(&status_desc)
            .icon(Icon::Download, Color::BLUE)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if let Some(info) = &upd.available {
                        if info.update_available && info.update_mode != "none" {
                            ui.add_enabled(!upd.installing, |ui| {
                                let install_lbl = format!(
                                    "{} (v{})",
                                    tr(is_en, "ติดตั้งเลย", "Install"),
                                    info.latest_version
                                );
                                if ui
                                    .add(
                                        Button::new(&install_lbl)
                                            .icon(Icon::Download)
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
                            });
                        }
                    }

                    ui.add_enabled(!upd.checking && !upd.installing, |ui| {
                        let lbl = if upd.checking {
                            tr(is_en, "กำลังตรวจ...", "Checking...")
                        } else {
                            tr(is_en, "ตรวจอัปเดต", "Check Updates")
                        };
                        if ui.add(Button::new(lbl).icon(Icon::Refresh).small()).clicked() {
                            let c = coord.clone();
                            coord.spawn_bg(async move {
                                let _ = c.check_for_updates(false).await;
                            });
                        }
                    });
                });
            });

        if upd.installing {
            ui.add(ProgressBar::new((upd.progress_percent / 100.0) as f32));
        }

        ui.separator();

        let mut auto_upd = snap.settings.auto_check_updates;
        SettingsRow::new(tr(is_en, "ตรวจสอบอัปเดตอัตโนมัติเมื่อเปิดโปรแกรม", "Auto-check for updates on startup"))
            .show(ui, |ui| {
                if ui.add(Toggle::new(&mut auto_upd)).changed() {
                    let mut next = snap.settings.clone();
                    next.auto_check_updates = auto_upd;
                    let c = coord.clone();
                    coord.spawn_bg(async move {
                        let _ = c.update_settings(next).await;
                    });
                }
            });
    });

    ui.space(10.0);

    // Card 3: Diagnostic Report & Expandable Logs
    ui.card(|ui| {
        ui.spacing = 8.0;
        SettingsRow::new(tr(is_en, "รายงานการวินิจฉัยระบบ (Diagnostic Report)", "Diagnostic Report"))
            .subtitle(tr(
                is_en,
                "คัดลอกข้อมูลระบบและ Log (ปิดบังรหัส PIN และชื่อโฟลเดอร์อัตโนมัติ)",
                "Copy sanitized diagnostics & logs (PIN & user paths auto-redacted)",
            ))
            .icon(Icon::Info, Color::TEAL)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            Button::new(tr(is_en, "คัดลอกรายงาน", "Copy Report"))
                                .icon(Icon::Copy)
                                .prominent()
                                .small(),
                        )
                        .clicked()
                    {
                        let report = coord.build_diagnostic_report();
                        ui.ctx.copy_text(report);
                        ui.ctx.toast(
                            Some(Icon::Check),
                            tr(is_en, "คัดลอกรายงานวินิจฉัยแล้ว", "Diagnostic report copied"),
                        );
                    }
                    let toggle_lbl = if ui_state.show_about_logs {
                        tr(is_en, "ซ่อน Log", "Hide Logs")
                    } else {
                        tr(is_en, "ดู Log", "Show Logs")
                    };
                    if ui.add(Button::new(toggle_lbl).small()).clicked() {
                        ui_state.show_about_logs = !ui_state.show_about_logs;
                    }
                });
            });

        if ui_state.show_about_logs {
            ui.separator();
            let logs = coord.get_logs();
            ScrollArea::new()
                .id("about_logs_scroll")
                .height(150.0)
                .show(ui, |ui| {
                    ui.spacing = 3.0;
                    if logs.is_empty() {
                        ui.caption(tr(is_en, "ยังไม่มีบันทึกการทำงาน", "No logs recorded yet."));
                    } else {
                        let start = logs.len().saturating_sub(80);
                        for line in &logs[start..] {
                            ui.caption(line);
                        }
                    }
                });
        }
    });

    ui.space(10.0);

    // Card 4: Send Feedback (Cloudflare Worker -> GitHub Issues)
    let fb = coord.feedback_ui_state();
    if fb.last_success_seq > ui_state.feedback_last_cleared_seq {
        ui_state.feedback_message.clear();
        ui_state.feedback_last_cleared_seq = fb.last_success_seq;
    }

    ui.card(|ui| {
        ui.spacing = 8.0;
        let card_w = ui.available_width();

        SettingsRow::new(tr(is_en, "ส่งข้อเสนอแนะ (Send Feedback)", "Send Feedback"))
            .subtitle(tr(
                is_en,
                "แจ้งบัค ขอฟีเจอร์ หรือส่งข้อเสนอแนะถึงผู้พัฒนาโดยตรง (ไม่ต้องล็อกอิน GitHub)",
                "Report bugs, request features, or share feedback directly — no GitHub login needed",
            ))
            .icon(Icon::Mail, Color::BLUE)
            .show(ui, |_| {});

        let cat_labels = if is_en {
            ["Bug Report", "Feature Request", "General"]
        } else {
            ["แจ้งบัค (Bug)", "ขอฟีเจอร์ (Feature)", "ทั่วไป (General)"]
        };
        ui.add(Segmented::new(&mut ui_state.feedback_category_idx, &cat_labels).width(card_w));

        ui.add(
            TextEdit::new(&mut ui_state.feedback_message)
                .rows(4)
                .width(card_w)
                .hint(tr(
                    is_en,
                    "อธิบายปัญหาที่พบ ขั้นตอนการเกิดบัค หรือฟีเจอร์ที่อยากให้เพิ่มใน CastPlay...",
                    "Describe the issue, steps to reproduce, or feature you'd love to see in CastPlay...",
                )),
        );

        // Enforce 2,000-char limit cleanly on UTF-8 boundaries
        let char_count = ui_state.feedback_message.chars().count();
        if char_count > FEEDBACK_MAX_CHARS {
            ui_state.feedback_message =
                feedback::truncate_chars(&ui_state.feedback_message, FEEDBACK_MAX_CHARS);
        }
        let char_count = ui_state.feedback_message.chars().count();
        let trimmed_count = ui_state.feedback_message.trim().chars().count();

        let counter_text = if trimmed_count > 0 && trimmed_count < FEEDBACK_MIN_CHARS {
            if is_en {
                format!("{char_count} / {FEEDBACK_MAX_CHARS}  •  Minimum {FEEDBACK_MIN_CHARS} characters")
            } else {
                format!("{char_count} / {FEEDBACK_MAX_CHARS}  •  อย่างน้อย {FEEDBACK_MIN_CHARS} ตัวอักษร")
            }
        } else {
            format!("{char_count} / {FEEDBACK_MAX_CHARS}")
        };
        ui.caption(&counter_text);

        let contact_w = (card_w * 0.48).clamp(160.0, 280.0);
        SettingsRow::new(tr(is_en, "ช่องทางติดต่อกลับ (ไม่บังคับ)", "Contact (Optional)"))
            .subtitle(tr(
                is_en,
                "อีเมล หรือชื่อติดต่อกลับ เผื่อผู้พัฒนาต้องการสอบถามเพิ่มเติม",
                "Email or handle if you'd like a follow-up reply",
            ))
            .show(ui, |ui| {
                ui.add(
                    TextEdit::new(&mut ui_state.feedback_contact)
                        .hint(tr(is_en, "เช่น email@example.com", "e.g. email@example.com"))
                        .width(contact_w),
                );
                if ui_state.feedback_contact.chars().count() > CONTACT_MAX_CHARS {
                    ui_state.feedback_contact =
                        feedback::truncate_chars(&ui_state.feedback_contact, CONTACT_MAX_CHARS);
                }
            });

        SettingsRow::new(tr(
            is_en,
            "แนบข้อมูลระบบ (เวอร์ชันแอป & Windows)",
            "Attach system info (App version & Windows)",
        ))
        .subtitle(tr(
            is_en,
            "ช่วยวิเคราะห์ปัญหาได้เร็วขึ้น (ปิดบังรหัส PIN และชื่อโฟลเดอร์ผู้ใช้อัตโนมัติ)",
            "Helps diagnose issues faster (PIN & user paths auto-redacted)",
        ))
        .show(ui, |ui| {
            ui.add(Toggle::new(&mut ui_state.feedback_include_sysinfo));
        });

        let category = FeedbackCategory::from_index(ui_state.feedback_category_idx);
        let can_send = !fb.sending && trimmed_count >= FEEDBACK_MIN_CHARS;
        ui.horizontal(|ui| {
            ui.spacing = 8.0;
            ui.add_enabled(can_send, |ui| {
                let send_lbl = if fb.sending {
                    tr(is_en, "กำลังส่ง...", "Sending...")
                } else {
                    tr(is_en, "ส่งข้อเสนอแนะ", "Send Feedback")
                };
                if ui
                    .add(Button::new(send_lbl).icon(Icon::Plane).prominent().small())
                    .clicked()
                {
                    let c = coord.clone();
                    let msg = ui_state.feedback_message.clone();
                    let contact = ui_state.feedback_contact.clone();
                    let inc_sys = ui_state.feedback_include_sysinfo;
                    coord.spawn_bg(async move {
                        c.submit_feedback(category, msg, contact, inc_sys).await;
                    });
                }
            });

            if ui
                .add(
                    Button::new("Report on GitHub")
                        .icon(Icon::ExternalLink)
                        .small(),
                )
                .clicked()
            {
                let os_info = feedback::collect_os_info();
                let diag = if ui_state.feedback_include_sysinfo {
                    Some(coord.build_feedback_diagnostics_summary())
                } else {
                    None
                };
                let url = feedback::build_github_issue_url(
                    category,
                    &ui_state.feedback_message,
                    &snap.app_version,
                    &os_info,
                    diag.as_deref(),
                );
                ui.ctx
                    .host_commands
                    .push(rust_glass::context::HostCommand::OpenUrl(url));
            }
        });

        if let Some(status_msg) = &fb.last_status_message {
            ui.caption(status_msg);
        }
    });

    ui.space(10.0);

    // Card 5: Architecture Stack
    ui.card(|ui| {
        ui.spacing = 6.0;
        ui.strong(tr(is_en, "สถาปัตยกรรมระบบ (Native Rust Stack)", "Native Rust Architecture"));
        ui.caption("• 100% Native Rust + wgpu + rust-glass — Zero WebView2 RAM overhead, real GPU optical refraction");
        ui.caption("• DXGI Desktop Duplication + WDA_EXCLUDEFROMCAPTURE — True realtime behind-window Windows glass");
        ui.caption("• UxPlay + GStreamer Direct3D11 + WASAPI2 — Native 60 FPS GPU video & per-app audio control");
        ui.caption("• Tokio Async + Rust mDNS + SHA-256 Auto-Updater — Zero orphan processes & 0% idle GPU");
    });

    ui.space(10.0);

    // Card 6: Release Notes
    ui.card(|ui| {
        ui.spacing = 5.0;
        let rn_title = if is_en {
            format!("Release Notes (v{} Native Rust)", snap.app_version)
        } else {
            format!("บันทึกการเปลี่ยนแปลง (Release Notes v{} Native)", snap.app_version)
        };
        ui.strong(&rn_title);
        let notes = if is_en {
            [
                "• Fixed Cold Boot Black Window: applies frameless style before show, invalidates tile damage, presents a visible frame, and commits DirectComposition cleanly on startup and tray restore",
                "• Fixed heavy audio stuttering (audio-only pipeline fix with zero video latency impact): removed stalling queue min-threshold, removed leaky drops & low-latency WASAPI2 underruns, and tuned stable ring-buffer/skew sync",
                "• Fixed Stream Mode Top Bar overflowing rounded corners & redesigned it as a sleek compact 32px concentric capsule bar",
                "• Restored smooth hardware animations for Open/Restore, Minimize, Close/Hide, and Stream Mode window expand/collapse, plus a dedicated Animations toggle",
                "• Fixed AirPlay Disconnect & Exit session leak: sends clean window-close teardown + mDNS Goodbye + cooldown so iPhone/iPad never stays stuck mirroring",
                "• Fixed 100% Clear ('Ultra-Clear') glass look with refined frosted shimmer & luminous specular rim matching the Liquid Glass Slider Pill",
                "• New in v1.7.5: Master Glass Effect toggle, separated Quality & Performance vs Appearance & Customization settings, Accent Color on All Settings Icons toggle, independent Mini Glass Slider & Liquid Droplet customization, and Smooth Buffer as default main mode with Fast Realtime Mode toggle",
            ]
        } else {
            [
                "• แก้ปัญหาหน้าต่างดำตอนเปิดเครื่องใหม่ (Cold Boot Black Window) ด้วยการตั้งค่าสไตล์ก่อนแสดงผล, ล้างแคชเฟรม และ Commit DirectComposition ให้สมบูรณ์ทุกครั้ง",
                "• แก้ปัญหาเสียงกระตุกหนักมาก (ปรับเฉพาะระบบบัฟเฟอร์เสียง WASAPI2 โดยไม่กระทบความหน่วงของวิดีโอแม้แต่น้อย)",
                "• แก้บัคแถบกระจกหน้า Stream ล้นขอบโค้ง พร้อมย่อขนาดแถบและปุ่มควบคุมด้านบนให้กะทัดรัดและสมส่วนรับกับมุมโค้ง 28px พอดี",
                "• คืนค่าอนิเมชั่นหน้าต่างให้ลื่นไหลครบทุกจังหวะ (เปิด/กู้คืน, ย่อหน้าต่าง, ปิดโปรแกรม และขยายหน้าต่างเข้าโหมด Stream) พร้อมสวิตช์เปิด-ปิดอนิเมชั่น",
                "• แก้บัคตัดการเชื่อมต่อไม่สมบูรณ์ตอนกด Disconnect หรือปิดโปรแกรม ให้ตัด AirPlay Session และส่ง mDNS Goodbye จนสมบูรณ์ทุกครั้งไม่ค้างบน iPhone/iPad",
                "• แก้บัคโหมดหน้าต่างใสสุด (100% Clear) ให้มีความใสเหลือบขุ่นและแสงสะท้อนขอบบางสวยงามสไตล์แผ่นลากกระจก",
                "• ฟีเจอร์ใหม่ v1.7.5: สวิตช์เปิด-ปิดเอฟเฟกต์กระจกอิสระ, แยกหมวดหมู่ตั้งค่า คุณภาพและประสิทธิภาพ / การตกแต่งโปรแกรม, ใช้สีเน้นกับไอคอนตั้งค่าทั้งหมด, ปรับแต่งลากกระจกเล็กและหยดน้ำแยกอิสระ, และตั้ง Smooth Buffer เป็นโหมดหลักพร้อมสวิตช์ Fast Realtime Mode",
            ]
        };
        for note in notes {
            ui.caption(note);
        }
    });
}

// ==================== TAB 5: LICENSES (โอเพนซอร์ส) ====================

pub fn draw_licenses_tab(ui: &mut Ui, is_en: bool) {
    ui.card(|ui| {
        ui.spacing = 8.0;
        ui.strong(tr(is_en, "ซอฟต์แวร์โอเพนซอร์สที่ใช้ใน CastPlay", "Open-Source Licenses"));
        ui.secondary(tr(
            is_en,
            "CastPlay พัฒนาขึ้นโดยต่อยอดจากโครงการโอเพนซอร์สคุณภาพสูงดังต่อไปนี้",
            "CastPlay is built on top of the following open-source projects:",
        ));

        let licenses = [
            ("UxPlay", "GNU GPLv3", "Open-Source AirPlay mirroring & audio-streaming server (github.com/FDH2/UxPlay)"),
            ("GStreamer", "GNU LGPLv2.1+", "Multimedia Framework — Direct3D 11 hardware decode & WASAPI2 audio"),
            ("rust-glass", "MIT / Apache-2.0", "GPU-rendered Apple Liquid Glass immediate-mode UI framework (github.com/MasterKPG/rust-glass)"),
            ("wgpu, winit & cosmic-text", "MIT / Apache-2.0", "Cross-platform GPU graphics, windowing, and HarfBuzz/Thai text shaping"),
            ("Tokio, mdns-sd, windows-rs, tray-icon, serde, reqwest, image", "MIT / Apache-2.0", "Async runtime, mDNS broadcaster, Win32/DXGI/WASAPI2 bindings & auto-updater"),
        ];

        for (name, lic, desc) in licenses {
            ui.separator();
            ui.horizontal(|ui| {
                ui.strong(name);
                ui.caption(&format!("— {lic}"));
            });
            ui.secondary(desc);
        }
    });
}
