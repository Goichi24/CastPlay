//! CastPlay v1.6.0 Tabs 2–5: Guide (`วิธีใช้งาน`), System (`ติดตั้งและระบบ`),
//! About (`เกี่ยวกับ`), and Licenses (`โอเพนซอร์ส`).

use std::sync::Arc;

use rust_glass::prelude::*;

use crate::coordinator::AppCoordinator;
use crate::models::AppStateSnapshot;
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
        let net_desc = if diag.physical_mac_address.is_empty() {
            format!("IP: {} ({})", diag.local_ip_address, diag.network_interface_name)
        } else {
            format!(
                "IP: {} ({})  •  MAC: {}",
                diag.local_ip_address, diag.network_interface_name, diag.physical_mac_address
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
        ui.horizontal(|ui| {
            ui.strong(tr(is_en, "บันทึกการทำงานของ Engine (Live Logs)", "Live Engine Logs"));
            let sp = (ui.available_width() - 168.0).max(4.0);
            ui.space(sp);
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

    // Card 4: Architecture Stack
    ui.card(|ui| {
        ui.spacing = 6.0;
        ui.strong(tr(is_en, "สถาปัตยกรรมระบบ (Native Rust Stack)", "Native Rust Architecture"));
        ui.caption("• 100% Native Rust + wgpu + rust-glass — Zero WebView2 RAM overhead, real GPU optical refraction");
        ui.caption("• DXGI Desktop Duplication + WDA_EXCLUDEFROMCAPTURE — True realtime behind-window Windows glass");
        ui.caption("• UxPlay + GStreamer Direct3D11 + WASAPI2 — Native 60 FPS GPU video & per-app audio control");
        ui.caption("• Tokio Async + Rust mDNS + SHA-256 Auto-Updater — Zero orphan processes & 0% idle GPU");
    });

    ui.space(10.0);

    // Card 5: Release Notes
    ui.card(|ui| {
        ui.spacing = 5.0;
        ui.strong(tr(is_en, "บันทึกการเปลี่ยนแปลง (Release Notes v1.6.3 Native)", "Release Notes (v1.6.3 Native Rust)"));
        let notes = if is_en {
            [
                "• Eliminated cold-boot and tray-restore white window freeze by presenting & flushing the first complete GPU frame before revealing the window, using theme-matched DWM chrome and non-blocking async wallpaper/startup tasks",
                "• Introduced CastPlaySetup.exe — a lightweight ~2–4 MB Zero-Wizard, Zero-UAC One-Click Web Installer with Windows 11 rounded splash UI, strict SHA-256 verification, smart Media Engine caching, and Windows Installed Apps uninstall support",
                "• Removed accidental Maximize button from the titlebar while adding smooth 8-direction edge/corner resizing with directional cursors and free empty-area window dragging across Home & Settings",
                "• Refined Floating TabBar optical droplet proportions for a crisper, more compact iOS 26 feel and extended update-manifest.json for seamless Web Installer & Media Engine updates",
            ]
        } else {
            [
                "• แก้บั๊กเปิดเครื่องใหม่หรือเปิดจาก System Tray แล้วหน้าต่างค้างสีขาว โดยเรนเดอร์และ present เฟรม GPU เสร็จสมบูรณ์ก่อนแสดงหน้าต่าง พร้อมตั้งสี DWM ตามธีมและย้ายงานหนักออกจาก UI thread ตอน Cold Boot",
                "• เปิดตัว CastPlaySetup.exe — One-Click Web Installer ขนาดกะทัดรัด (~2–4 MB) แบบ Zero-Wizard / Zero-UAC หน้าต่าง Splash มุมโค้ง Windows 11 ตรวจ SHA-256 เข้มงวด แคช Media Engine อัตโนมัติ และถอนการติดตั้งจาก Windows Installed Apps ได้จริง",
                "• นำปุ่มขยายเต็มจอออกจาก Titlebar เพื่อป้องกันการกดพลาด พร้อมเพิ่มการลากปรับขนาดอิสระจากขอบ 4 ด้าน + มุม 4 มุม (เคอร์เซอร์ตามทิศทางจริง) และลากย้ายหน้าต่างจากพื้นที่ว่างด้านข้างได้ทั้งหน้า Home และ Settings",
                "• ปรับขนาดกระจกลากของ Floating TabBar ให้กระชับละมุนขึ้นสไตล์ iOS 26 และขยาย update-manifest.json ให้รองรับ Seamless Auto-Updater ร่วมกับ Web Installer และ Media Engine",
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
