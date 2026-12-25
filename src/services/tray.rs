//! Native Windows System Tray for CastPlay Native Rust (`tray-icon` + `muda`).
//! Opens the CastPlay Tray Menu on BOTH Left-Click and Right-Click, restores the window on
//! Double-Click, caches menu label updates (zero Win32 spam), and uses 100% event-driven
//! push callbacks (`set_event_handler`) — ZERO polling thread, ZERO idle CPU wakeups, and
//! instant response on click/double-click.

use std::sync::{Arc, Mutex, OnceLock};

use muda::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use rust_glass::Waker;
use tray_icon::{
    Icon as TrayIconImage, MouseButton, TrayIcon, TrayIconBuilder, TrayIconEvent,
};

use crate::models::ReceiverState;

/// Localized text for every System Tray menu item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrayMenuLabels {
    pub show: &'static str,
    pub toggle: &'static str,
    pub mute: &'static str,
    pub vol_100: &'static str,
    pub vol_50: &'static str,
    pub settings: &'static str,
    pub exit: &'static str,
}

/// Computes localized labels for all System Tray menu items (100% EN or 100% TH).
pub fn tray_menu_labels(is_running: bool, is_muted: bool, is_en: bool) -> TrayMenuLabels {
    TrayMenuLabels {
        show: if is_en {
            "Show CastPlay"
        } else {
            "เปิดหน้าต่าง CastPlay"
        },
        toggle: match (is_running, is_en) {
            (true, true) => "Stop AirPlay Receiver",
            (true, false) => "หยุดรับสัญญาณ AirPlay",
            (false, true) => "Start AirPlay Receiver",
            (false, false) => "เริ่มรับสัญญาณ AirPlay",
        },
        mute: match (is_muted, is_en) {
            (true, true) => "Unmute Stream Audio",
            (true, false) => "เปิดเสียงสตรีม",
            (false, true) => "Mute Stream Audio",
            (false, false) => "ปิดเสียงสตรีม (Mute)",
        },
        vol_100: if is_en {
            "Volume: 100%"
        } else {
            "ระดับเสียง: 100%"
        },
        vol_50: if is_en {
            "Volume: 50%"
        } else {
            "ระดับเสียง: 50%"
        },
        settings: if is_en {
            "Settings"
        } else {
            "ตั้งค่า (Settings)"
        },
        exit: if is_en {
            "Exit CastPlay"
        } else {
            "ออกจากโปรแกรม (Exit)"
        },
    }
}

/// Formats the System Tray tooltip across all 5 receiver states in Thai or English.
pub fn format_tray_tooltip(
    state: ReceiverState,
    device_name: &str,
    connected_device_name: &str,
    is_en: bool,
) -> String {
    match (state, is_en) {
        (ReceiverState::Stopped, true) => "CastPlay — Receiver Off".to_string(),
        (ReceiverState::Stopped, false) => "CastPlay — ยังไม่เปิดรับสัญญาณ".to_string(),
        (ReceiverState::Starting, true) => "CastPlay — Starting...".to_string(),
        (ReceiverState::Starting, false) => "CastPlay — กำลังเริ่มต้น...".to_string(),
        (ReceiverState::WaitingForDevice, true) => format!("CastPlay — Ready: {device_name}"),
        (ReceiverState::WaitingForDevice, false) => {
            format!("CastPlay — พร้อมรับสัญญาณ: {device_name}")
        }
        (ReceiverState::Connected, true) => {
            if connected_device_name.is_empty() {
                "CastPlay — Connected".to_string()
            } else {
                format!("CastPlay — Connected to {connected_device_name}")
            }
        }
        (ReceiverState::Connected, false) => {
            if connected_device_name.is_empty() {
                "CastPlay — กำลังเชื่อมต่อ AirPlay".to_string()
            } else {
                format!("CastPlay — เชื่อมต่อกับ {connected_device_name}")
            }
        }
        (ReceiverState::Error, true) => "CastPlay — Error".to_string(),
        (ReceiverState::Error, false) => "CastPlay — เกิดข้อผิดพลาด".to_string(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    ShowMain,
    ToggleReceiver,
    ToggleMute,
    SetVolume(u8),
    OpenSettings,
    ExitApp,
}

struct TrayIconBridgeTarget {
    pending: Arc<Mutex<Vec<TrayAction>>>,
    waker: Waker,
}

static ACTIVE_TRAY_ICON_BRIDGE: OnceLock<Mutex<Option<TrayIconBridgeTarget>>> = OnceLock::new();
static TRAY_ICON_HANDLER_INSTALLED: OnceLock<()> = OnceLock::new();

fn active_tray_icon_slot() -> &'static Mutex<Option<TrayIconBridgeTarget>> {
    ACTIVE_TRAY_ICON_BRIDGE.get_or_init(|| Mutex::new(None))
}

fn ensure_tray_icon_handler_installed() {
    TRAY_ICON_HANDLER_INSTALLED.get_or_init(|| {
        TrayIconEvent::set_event_handler(Some(|ev| {
            if let TrayIconEvent::DoubleClick {
                button: MouseButton::Left,
                ..
            } = ev
            {
                let wake_copy = {
                    let guard = active_tray_icon_slot()
                        .lock()
                        .unwrap_or_else(|e| e.into_inner());
                    if let Some(target) = guard.as_ref() {
                        if let Ok(mut q) = target.pending.lock() {
                            q.push(TrayAction::ShowMain);
                        }
                        Some(target.waker.clone())
                    } else {
                        None
                    }
                };
                if let Some(waker) = wake_copy {
                    waker.wake();
                }
            }
        }));
    });
}

pub struct NativeTray {
    tray: TrayIcon,
    id_show: MenuId,
    id_toggle: MenuId,
    id_mute: MenuId,
    id_vol_100: MenuId,
    id_vol_50: MenuId,
    id_settings: MenuId,
    id_exit: MenuId,
    item_show: MenuItem,
    item_toggle: MenuItem,
    item_mute: MenuItem,
    item_vol_100: MenuItem,
    item_vol_50: MenuItem,
    item_settings: MenuItem,
    item_exit: MenuItem,
    last_tooltip: String,
    last_state: Option<(bool, bool, bool)>, // (is_running, is_muted, is_en)
    pending: Arc<Mutex<Vec<TrayAction>>>,
    bridge_installed: bool,
}

impl NativeTray {
    pub fn create(is_en: bool) -> Result<Self, String> {
        let icon = load_embedded_tray_icon()?;
        let labels = tray_menu_labels(false, false, is_en);

        let item_show = MenuItem::new(labels.show, true, None);
        let item_toggle = MenuItem::new(labels.toggle, true, None);
        let item_mute = MenuItem::new(labels.mute, true, None);
        let item_vol_100 = MenuItem::new(labels.vol_100, true, None);
        let item_vol_50 = MenuItem::new(labels.vol_50, true, None);
        let item_settings = MenuItem::new(labels.settings, true, None);
        let item_exit = MenuItem::new(labels.exit, true, None);

        let id_show = item_show.id().clone();
        let id_toggle = item_toggle.id().clone();
        let id_mute = item_mute.id().clone();
        let id_vol_100 = item_vol_100.id().clone();
        let id_vol_50 = item_vol_50.id().clone();
        let id_settings = item_settings.id().clone();
        let id_exit = item_exit.id().clone();

        let menu = Menu::new();
        let _ = menu.append(&item_show);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&item_toggle);
        let _ = menu.append(&item_mute);
        let _ = menu.append(&item_vol_100);
        let _ = menu.append(&item_vol_50);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&item_settings);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&item_exit);

        let tooltip = format_tray_tooltip(ReceiverState::Stopped, "", "", is_en);
        let tray = TrayIconBuilder::new()
            .with_id("castplay-native-tray")
            .with_icon(icon)
            .with_tooltip(&tooltip)
            .with_menu(Box::new(menu))
            // Show native menu on BOTH left-click and right-click so clicking the tray icon
            // ALWAYS opens quick controls immediately! Double-click restores the window directly.
            .with_menu_on_left_click(true)
            .with_menu_on_right_click(true)
            .build()
            .map_err(|e| format!("tray init failed: {e}"))?;

        let _ = tray.set_visible(true);

        Ok(Self {
            tray,
            id_show,
            id_toggle,
            id_mute,
            id_vol_100,
            id_vol_50,
            id_settings,
            id_exit,
            item_show,
            item_toggle,
            item_mute,
            item_vol_100,
            item_vol_50,
            item_settings,
            item_exit,
            last_tooltip: tooltip,
            last_state: Some((false, false, is_en)),
            pending: Arc::new(Mutex::new(Vec::new())),
            bridge_installed: false,
        })
    }

    pub fn is_registered_in_shell(&self) -> bool {
        self.tray.rect().is_some()
    }

    /// Installs 100% event-driven push callbacks for TrayIcon & Menu events.
    /// Eliminates background polling threads completely (0 idle CPU wakeups/sec) while
    /// delivering left-click, right-click, menu item, and double-click events immediately.
    pub fn start_event_bridge(&mut self, waker: Waker) {
        if self.bridge_installed {
            return;
        }
        self.bridge_installed = true;

        ensure_tray_icon_handler_installed();
        {
            let mut slot = active_tray_icon_slot()
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            *slot = Some(TrayIconBridgeTarget {
                pending: self.pending.clone(),
                waker: waker.clone(),
            });
        }

        let pending = self.pending.clone();
        let id_show = self.id_show.clone();
        let id_toggle = self.id_toggle.clone();
        let id_mute = self.id_mute.clone();
        let id_vol_100 = self.id_vol_100.clone();
        let id_vol_50 = self.id_vol_50.clone();
        let id_settings = self.id_settings.clone();
        let id_exit = self.id_exit.clone();

        MenuEvent::set_event_handler(Some(Arc::new(move |ev| {
            let act = if ev.id == id_show {
                Some(TrayAction::ShowMain)
            } else if ev.id == id_toggle {
                Some(TrayAction::ToggleReceiver)
            } else if ev.id == id_mute {
                Some(TrayAction::ToggleMute)
            } else if ev.id == id_vol_100 {
                Some(TrayAction::SetVolume(100))
            } else if ev.id == id_vol_50 {
                Some(TrayAction::SetVolume(50))
            } else if ev.id == id_settings {
                Some(TrayAction::OpenSettings)
            } else if ev.id == id_exit {
                Some(TrayAction::ExitApp)
            } else {
                None
            };
            if let Some(a) = act {
                if let Ok(mut q) = pending.lock() {
                    q.push(a);
                }
                waker.wake();
            }
        })));
    }

    pub fn update_status(&mut self, tooltip: &str, is_running: bool, is_muted: bool, is_en: bool) {
        if self.last_tooltip != tooltip {
            let _ = self.tray.set_tooltip(Some(tooltip));
            self.last_tooltip = tooltip.to_string();
        }
        let next_state = (is_running, is_muted, is_en);
        if self.last_state == Some(next_state) {
            return;
        }
        self.last_state = Some(next_state);
        let labels = tray_menu_labels(is_running, is_muted, is_en);

        self.item_show.set_text(labels.show);
        self.item_toggle.set_text(labels.toggle);
        self.item_mute.set_text(labels.mute);
        self.item_vol_100.set_text(labels.vol_100);
        self.item_vol_50.set_text(labels.vol_50);
        self.item_settings.set_text(labels.settings);
        self.item_exit.set_text(labels.exit);
    }

    /// Drains any pending tray actions queued by the event-driven callbacks.
    pub fn poll_actions(&self) -> Vec<TrayAction> {
        self.pending
            .lock()
            .map(|mut q| std::mem::take(&mut *q))
            .unwrap_or_default()
    }
}

impl Drop for NativeTray {
    fn drop(&mut self) {
        if self.bridge_installed {
            if let Ok(mut slot) = active_tray_icon_slot().lock() {
                *slot = None;
            }
            let _ = MenuEvent::set_event_handler(None);
            self.bridge_installed = false;
        }
        // Explicitly hide/remove tray icon from Windows Shell immediately before Drop
        // so no ghost icon lingers in the notification area during exit or auto-update relaunch.
        let _ = self.tray.set_visible(false);
    }
}

fn load_embedded_tray_icon() -> Result<TrayIconImage, String> {
    let bytes = include_bytes!("../../assets/tray-32.png");
    let img = image::load_from_memory(bytes)
        .map_err(|e| format!("decode tray png: {e}"))?
        .to_rgba8();
    let (w, h) = img.dimensions();
    TrayIconImage::from_rgba(img.into_raw(), w, h).map_err(|e| format!("tray icon: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_tray_icon_decodes_cleanly() {
        assert!(load_embedded_tray_icon().is_ok());
    }

    #[test]
    fn native_tray_registers_in_windows_shell() {
        let mut tray = NativeTray::create(true).expect("NativeTray::create failed");
        assert!(
            tray.is_registered_in_shell(),
            "Tray icon did not report a valid Shell_NotifyIconGetRect on Windows"
        );
        tray.update_status("CastPlay — Ready: DeskTV", true, true, true);
        assert_eq!(tray.item_vol_100.text(), "Volume: 100%");
        assert_eq!(tray.item_vol_50.text(), "Volume: 50%");
        assert_eq!(tray.item_toggle.text(), "Stop AirPlay Receiver");
        assert_eq!(tray.item_mute.text(), "Unmute Stream Audio");

        tray.update_status("CastPlay — พร้อมรับสัญญาณ: DeskTV", false, false, false);
        assert_eq!(tray.item_vol_100.text(), "ระดับเสียง: 100%");
        assert_eq!(tray.item_vol_50.text(), "ระดับเสียง: 50%");
        assert_eq!(tray.item_toggle.text(), "เริ่มรับสัญญาณ AirPlay");
        assert_eq!(tray.item_mute.text(), "ปิดเสียงสตรีม (Mute)");
    }

    #[test]
    fn tray_menu_labels_are_fully_localized_with_no_thai_in_english_mode() {
        let has_thai = |s: &str| s.chars().any(|c| ('\u{0E00}'..='\u{0E7F}').contains(&c));

        for running in [false, true] {
            for muted in [false, true] {
                let en = tray_menu_labels(running, muted, true);
                assert_eq!(en.show, "Show CastPlay");
                assert_eq!(en.vol_100, "Volume: 100%");
                assert_eq!(en.vol_50, "Volume: 50%");
                assert_eq!(en.settings, "Settings");
                assert_eq!(en.exit, "Exit CastPlay");
                for text in [
                    en.show,
                    en.toggle,
                    en.mute,
                    en.vol_100,
                    en.vol_50,
                    en.settings,
                    en.exit,
                ] {
                    assert!(!has_thai(text), "English tray item leaked Thai: {text}");
                }

                let th = tray_menu_labels(running, muted, false);
                assert_eq!(th.vol_100, "ระดับเสียง: 100%");
                assert_eq!(th.vol_50, "ระดับเสียง: 50%");
                assert!(has_thai(th.show));
                assert!(has_thai(th.toggle));
                assert!(has_thai(th.mute));
                assert!(has_thai(th.settings));
                assert!(has_thai(th.exit));
            }
        }
    }

    #[test]
    fn tray_tooltips_translate_all_five_states_in_en_and_th() {
        let has_thai = |s: &str| s.chars().any(|c| ('\u{0E00}'..='\u{0E7F}').contains(&c));

        assert_eq!(
            format_tray_tooltip(ReceiverState::Stopped, "DeskTV", "", true),
            "CastPlay — Receiver Off"
        );
        assert_eq!(
            format_tray_tooltip(ReceiverState::Starting, "DeskTV", "", true),
            "CastPlay — Starting..."
        );
        assert_eq!(
            format_tray_tooltip(ReceiverState::WaitingForDevice, "DeskTV", "", true),
            "CastPlay — Ready: DeskTV"
        );
        assert_eq!(
            format_tray_tooltip(ReceiverState::Connected, "DeskTV", "iPhone 16 Pro", true),
            "CastPlay — Connected to iPhone 16 Pro"
        );
        assert_eq!(
            format_tray_tooltip(ReceiverState::Error, "DeskTV", "", true),
            "CastPlay — Error"
        );

        for state in [
            ReceiverState::Stopped,
            ReceiverState::Starting,
            ReceiverState::WaitingForDevice,
            ReceiverState::Connected,
            ReceiverState::Error,
        ] {
            let en = format_tray_tooltip(state, "DeskTV", "iPad", true);
            assert!(!has_thai(&en), "English tooltip leaked Thai: {en}");
            let th = format_tray_tooltip(state, "DeskTV", "iPad", false);
            assert!(has_thai(&th), "Thai tooltip missing Thai text: {th}");
        }
    }
}
